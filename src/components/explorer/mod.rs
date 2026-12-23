//! The Explorer: a folder's tree on the left of a document app.
//!
//! It is a [`Pane`] with role "explorer" (one width for every app, hidden or
//! shown per app), filled with the files and folders under one root. The app
//! owns an [`Explorer`] value and draws it each frame; it decides which
//! entries show ([`Show`]) and what opening a file means. Everything a
//! person expects of a file tree is standard here, so it behaves the same in
//! every app:
//!
//! - Click a folder to open or close it; click a file to open it (or
//!   double-click, see [`OpenOn`]). Open folders are remembered per root.
//! - Up/Down move, Left/Right close and open, Enter opens, typing jumps to a
//!   name, F2 renames, Delete moves to the Trash, Ctrl+C/X/V copy, cut and
//!   paste, Ctrl+Z undoes the last move, rename or trash.
//! - Right-click for the file, folder or empty-space menu.
//! - Drag a row onto a folder to move it there; hold Ctrl to copy. Hovering
//!   a closed folder opens it; Esc cancels.
//! - A filter (from the page's ActionBar) narrows the tree to matching names
//!   and the folders that hold them.
//!
//! Nothing is ever deleted for good: the Trash is the only way out.

mod ops;

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use egui::{Align2, Event, EventFilter, Id, Key, Modifiers, Rect, Sense, Stroke, Ui, Vec2};

use crate::components::menu::{self, Item};
use crate::components::pane::{Pane, PaneMode, PaneSpec, Side};
use crate::design::file_icons::FileIcon;
use crate::design::geometry::Radius;
use crate::design::palette;
use crate::design::typography::Token;

pub use ops::{copy_path, free_name, move_path, name_problem, Change, Ops};

/// The Explorer's pane: on the left, 280 wide by default, no icons step.
pub const EXPLORER: PaneSpec = PaneSpec {
    role: "explorer",
    side: Side::Left,
    default_width: 280.0,
    min_width: 180.0,
    max_width: 520.0,
    icons_width: None,
    open_label: "Show Explorer",
    hide_label: "Hide Explorer",
};

// Rows run 8% larger than a list's: a tree is read for long stretches beside
// a document, and at list size it looked small next to the rest (owner,
// 2026-12-12, which made it 20%), but at 20% it looked large beside the rest
// of the desktop (owner, 2026-12-22: 10% smaller). Row, indent and icons
// shrink with the text.
pub(crate) const SCALE: f32 = 1.08;
pub const ROW_HEIGHT: f32 = 31.0;
pub(crate) const INDENT: f32 = 17.0;
pub(crate) const PAD: f32 = 8.0;
pub(crate) const CHEVRON: f32 = 17.0;
pub(crate) const ICON_SLOT: f32 = 26.0;
pub(crate) const ICON: f32 = 20.0;
const TYPE_AHEAD_RESET: f64 = 0.8;
const HOVER_OPENS: f64 = 0.7;
pub(crate) const EDGE_SCROLL: f32 = 28.0;
const RELIST_EVERY: f64 = 1.0;
const ERROR_SHOWS: f64 = 6.0;
/// The filter looks at no more entries than this, so a filter over `/`
/// stays quick.
const FILTER_LIMIT: usize = 20_000;

/// Whether an entry appears: as usual, greyed (shown but not the app's
/// kind of file), or not at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    Shown,
    Dimmed,
    Hidden,
}

/// What opens a file: one click (documents, the default) or two (Files,
/// where one click only selects).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenOn {
    #[default]
    Click,
    DoubleClick,
}

/// One file or folder, as the app's rules see it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
}

/// What happened this frame.
#[derive(Debug, Default)]
pub struct ExplorerResponse {
    /// A file the person opened. The app decides what that means.
    pub opened: Option<PathBuf>,
    /// The selection moved to this entry (by click or key).
    pub selected: Option<PathBuf>,
    /// Changes made on disk, in order, so open documents can follow them.
    pub changes: Vec<Change>,
    /// "Show in Files" was chosen (offered only with
    /// [`Explorer::show_in_files`]).
    pub show_in_files: Option<PathBuf>,
    /// One of the app's own file actions ([`Explorer::file_action`]) was chosen.
    pub action: Option<(String, PathBuf)>,
    pub mode: PaneMode,
}

type ShowRule = Box<dyn Fn(&Entry) -> Show + Send + Sync>;
type IconRule = Box<dyn Fn(&Entry) -> Option<FileIcon> + Send + Sync>;
type LabelRule = Box<dyn Fn(&Entry) -> Option<String> + Send + Sync>;

/// Cut or copied, shared by every Explorer in the process, so a file cut in
/// one app pastes in another.
struct Clip {
    path: PathBuf,
    cut: bool,
}

static CLIPBOARD: Mutex<Option<Clip>> = Mutex::new(None);

fn clip() -> Option<(PathBuf, bool)> {
    let clip = CLIPBOARD.lock().ok()?;
    clip.as_ref().map(|c| (c.path.clone(), c.cut))
}

fn set_clip(value: Option<Clip>) {
    if let Ok(mut clip) = CLIPBOARD.lock() {
        *clip = value;
    }
}

struct Listing {
    entries: Vec<Entry>,
    error: Option<String>,
    modified: Option<SystemTime>,
    checked: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NewKind {
    File,
    Folder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Naming {
    Existing(PathBuf),
    New { dir: PathBuf, kind: NewKind },
}

/// A name being typed.
pub(crate) struct Rename {
    naming: Naming,
    pub(crate) text: String,
    /// Kept after what is typed: the extension, when names are shown without one.
    suffix: String,
    /// Focus the field and select the name's stem on the next draw.
    pub(crate) fresh: bool,
}

impl Rename {
    fn dir(&self) -> PathBuf {
        match &self.naming {
            Naming::Existing(path) => path.parent().map(Path::to_path_buf).unwrap_or_default(),
            Naming::New { dir, .. } => dir.clone(),
        }
    }

    /// Why it can't be the name, once there is something to say about it.
    pub(crate) fn complaint(&self) -> Option<String> {
        let speaks = !self.text.is_empty() || matches!(self.naming, Naming::Existing(_));
        self.problem().filter(|_| speaks)
    }

    /// How many letters come before the extension, which are chosen at first.
    pub(crate) fn stem(&self) -> usize {
        match self.text.rfind('.') {
            Some(dot)
                if dot > 0
                    && self.suffix.is_empty()
                    && matches!(self.naming, Naming::Existing(_)) =>
            {
                self.text[..dot].chars().count()
            }
            _ => self.text.chars().count(),
        }
    }

    pub(crate) fn problem(&self) -> Option<String> {
        let current = match &self.naming {
            Naming::Existing(path) => Some(path.as_path()),
            Naming::New { .. } => None,
        };
        name_problem(&self.dir(), &self.full_name(), current)
    }

    fn full_name(&self) -> String {
        format!("{}{}", self.text, self.suffix)
    }
}

/// A row being dragged.
pub(crate) struct Drag {
    from: PathBuf,
    /// The folder it would land in, when that is allowed.
    pub(crate) target: Option<PathBuf>,
    /// A closed folder under the pointer, and since when.
    hover: Option<(PathBuf, f64)>,
}

#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
    pub(crate) is_dir: bool,
    pub(crate) depth: usize,
    show: Show,
    pub(crate) open: bool,
    header: bool,
    /// A line of text in place of entries: a folder that can't be read.
    pub(crate) note: bool,
    naming: Option<NewKind>,
}

/// What the person pressed in the tree, for [`Explorer::press`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TreeKey {
    Down,
    Up,
    Home,
    End,
    Right,
    Left,
    Enter,
    Rename,
    Trash,
    Undo,
    Copy,
    Cut,
    Paste,
}

/// What an [`Act`] asks of whoever draws the tree.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    /// Give the tree the keyboard.
    pub(crate) focus: bool,
    pub(crate) copy: Option<String>,
}

/// Something a row or key asked for, applied after drawing.
pub(crate) enum Act {
    Select(PathBuf),
    Toggle(PathBuf),
    Open(PathBuf),
    Menu(PathBuf, bool, String),
    StartDrag(PathBuf),
    Commit,
    Cancel,
}

/// A folder tree the app keeps and draws every frame.
pub struct Explorer {
    pub(crate) key: String,
    root: PathBuf,
    open: BTreeSet<PathBuf>,
    selected: Option<PathBuf>,
    filter: String,
    show: ShowRule,
    icon: Option<IconRule>,
    open_on: OpenOn,
    offers_files: bool,
    hide_extensions: bool,
    label: Option<LabelRule>,
    new_file: (&'static str, Option<&'static str>),
    actions: Vec<(&'static str, &'static str)>,
    ops: Ops,
    pub(crate) pane_file: Option<PathBuf>,
    memory: Option<PathBuf>,
    listings: HashMap<PathBuf, Listing>,
    filtered: Option<(String, BTreeSet<PathBuf>)>,
    pub(crate) rename: Option<Rename>,
    undo: Vec<Change>,
    pub(crate) drag: Option<Drag>,
    typed: (String, f64),
    reveal: bool,
    error: Option<(String, f64)>,
    now: f64,
}

impl Explorer {
    /// An Explorer for the app `key` (its `app_id`) over `root`.
    pub fn new(key: impl Into<String>, root: impl Into<PathBuf>) -> Self {
        let mut explorer = Self {
            key: key.into(),
            root: root.into(),
            open: BTreeSet::new(),
            selected: None,
            filter: String::new(),
            show: Box::new(|_| Show::Shown),
            icon: None,
            open_on: OpenOn::Click,
            offers_files: false,
            hide_extensions: false,
            label: None,
            new_file: ("New File", None),
            actions: Vec::new(),
            ops: Ops::default(),
            pane_file: None,
            memory: None,
            listings: HashMap::new(),
            filtered: None,
            rename: None,
            undo: Vec::new(),
            drag: None,
            typed: (String::new(), 0.0),
            reveal: false,
            error: None,
            now: 0.0,
        };
        explorer.recall();
        explorer
    }

    /// Which entries show. Hidden folders are not entered.
    #[must_use]
    pub fn show_when(mut self, rule: impl Fn(&Entry) -> Show + Send + Sync + 'static) -> Self {
        self.show = Box::new(rule);
        self.listings.clear();
        self
    }

    /// Change which entries show, after the Explorer was made (the rule
    /// depends on something that changed, say).
    pub fn set_show_when(&mut self, rule: impl Fn(&Entry) -> Show + Send + Sync + 'static) {
        self.show = Box::new(rule);
        self.refresh();
    }

    /// The app's own picture for some entries; `None` falls back to
    /// [`FileIcon::for_path`].
    #[must_use]
    pub fn icons(
        mut self,
        rule: impl Fn(&Entry) -> Option<FileIcon> + Send + Sync + 'static,
    ) -> Self {
        self.icon = Some(Box::new(rule));
        self
    }

    #[must_use]
    pub fn open_on(mut self, open_on: OpenOn) -> Self {
        self.open_on = open_on;
        self
    }

    /// Offer "Show in Files" in the menus; the app handles it through
    /// [`ExplorerResponse::show_in_files`].
    #[must_use]
    pub fn show_in_files(mut self) -> Self {
        self.offers_files = true;
        self
    }

    /// Show file names without their extension (the icon already says what a file
    /// is). Renaming then edits the name and keeps the extension.
    #[must_use]
    pub fn hide_extensions(mut self) -> Self {
        self.hide_extensions = true;
        self
    }

    /// The app's own name for some entries (a document's title, say); `None`
    /// shows the file name. Renaming still renames the file.
    #[must_use]
    pub fn labels(
        mut self,
        rule: impl Fn(&Entry) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.label = Some(Box::new(rule));
        self
    }

    /// Change the labels after the Explorer was made (the titles were read again).
    pub fn set_labels(&mut self, rule: impl Fn(&Entry) -> Option<String> + Send + Sync + 'static) {
        self.label = Some(Box::new(rule));
        self.refresh();
    }

    /// What "New File" is called and the extension its name gets: Reader's
    /// "New Document" makes `.md` files.
    #[must_use]
    pub fn new_file_as(mut self, label: &'static str, extension: &'static str) -> Self {
        self.new_file = (label, Some(extension));
        self
    }

    /// An action of the app's own in a file's menu, after Open. Choosing it
    /// reports `(id, path)` in [`ExplorerResponse::action`].
    #[must_use]
    pub fn file_action(mut self, id: &'static str, label: &'static str) -> Self {
        self.actions.push((id, label));
        self
    }

    /// Keep the pane's width and mode in this file instead of the shared one.
    #[must_use]
    pub fn pane_file(mut self, path: impl Into<PathBuf>) -> Self {
        self.pane_file = Some(path.into());
        self
    }

    /// Remember open folders in this file instead of the app's own.
    #[must_use]
    pub fn memory(mut self, path: impl Into<PathBuf>) -> Self {
        self.memory = Some(path.into());
        self.open.clear();
        self.recall();
        self
    }

    /// Trash into this folder instead of the user's Trash (for tests).
    #[must_use]
    pub fn trash(mut self, dir: impl Into<PathBuf>) -> Self {
        self.ops.trash = Some(dir.into());
        self
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Show another folder. Its open folders come back as they were left.
    pub fn set_root(&mut self, root: impl Into<PathBuf>) {
        let root = root.into();
        if root == self.root {
            return;
        }
        self.root = root;
        self.open.clear();
        self.listings.clear();
        self.filtered = None;
        self.selected = None;
        self.rename = None;
        self.drag = None;
        self.recall();
    }

    pub fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    /// Mark an entry as the current one (the open document, say) without
    /// scrolling to it.
    pub fn select(&mut self, path: Option<&Path>) {
        self.selected = path.map(Path::to_path_buf);
    }

    /// Open every folder above `path`, select it and scroll it into view.
    pub fn reveal(&mut self, path: &Path) {
        if !path.starts_with(&self.root) {
            return;
        }
        let mut changed = false;
        for ancestor in path.ancestors().skip(1) {
            if !ancestor.starts_with(&self.root) || ancestor == self.root {
                break;
            }
            changed |= self.open.insert(ancestor.to_path_buf());
        }
        if changed {
            self.remember();
        }
        self.selected = Some(path.to_path_buf());
        self.reveal = true;
    }

    /// Narrow the tree to names containing `text` (any case).
    pub fn set_filter(&mut self, text: &str) {
        if self.filter != text {
            self.filter = text.to_owned();
        }
    }

    pub fn is_open(&self, folder: &Path) -> bool {
        folder == self.root || self.open.contains(folder)
    }

    /// Open or close a folder.
    pub fn toggle(&mut self, folder: &Path) {
        if folder == self.root {
            return;
        }
        if !self.open.remove(folder) {
            self.open.insert(folder.to_path_buf());
        }
        self.remember();
    }

    /// Read the disk again on the next frame.
    pub fn refresh(&mut self) {
        self.listings.clear();
        self.filtered = None;
    }

    /// Whether the pane is open or hidden in this app.
    pub fn mode(&self) -> PaneMode {
        self.pane().mode()
    }

    /// Hide the pane, or bring it back (a View menu command).
    pub fn toggle_hidden(&self) {
        self.pane().toggle_hidden();
    }

    pub(crate) fn pane(&self) -> Pane<'_> {
        Pane::new(&EXPLORER, &self.key).file_option(self.pane_file.clone())
    }

    /// Draw the Explorer as a side panel of the window.
    pub fn show(&mut self, ctx: &egui::Context) -> ExplorerResponse {
        let key = self.key.clone();
        let file = self.pane_file.clone();
        let mut response = ExplorerResponse::default();
        let shown = Pane::new(&EXPLORER, &key)
            .file_option(file)
            .show(ctx, |ui, _| self.contents(ui, &mut response));
        response.mode = shown.mode;
        response
    }

    /// Draw the Explorer as a side panel inside `ui`.
    pub fn show_inside(&mut self, ui: &mut Ui) -> ExplorerResponse {
        let key = self.key.clone();
        let file = self.pane_file.clone();
        let mut response = ExplorerResponse::default();
        let shown = Pane::new(&EXPLORER, &key)
            .file_option(file)
            .show_inside(ui, |ui, _| self.contents(ui, &mut response));
        response.mode = shown.mode;
        response
    }

    /// Draw only the tree, filling `ui`: for an app whose own side panel holds it
    /// (Files keeps its sidebar's width and splitter). Prefer [`Explorer::show`].
    pub fn show_tree(&mut self, ui: &mut Ui) -> ExplorerResponse {
        let mut response = ExplorerResponse::default();
        self.contents(ui, &mut response);
        response
    }

    fn id(&self) -> Id {
        Id::new(("kit.explorer", &self.key))
    }

    fn contents(&mut self, ui: &mut Ui, response: &mut ExplorerResponse) {
        self.now = ui.input(|i| i.time);
        let id = self.id();
        // Registered first, so the rows sit above it: empty space takes
        // focus and the root's menu.
        let background = ui.interact(ui.max_rect(), id, Sense::click());
        if background.clicked() || background.secondary_clicked() {
            background.request_focus();
        }
        let spoken = self.spoken();
        background
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Other, true, &spoken));
        let focused = background.has_focus();
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    id,
                    EventFilter {
                        tab: false,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
            });
        }

        self.prepare();
        let mut rows = self.rows();
        let mut acts = Vec::new();
        if self.drag.is_some() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.drag = None;
        }
        if focused && self.rename.is_none() {
            self.keys(ui, &rows, &mut acts);
        }

        if let Some(chosen) = menu::context(&background, &self.root_menu()) {
            acts.push(self.chosen_for_root(chosen));
        }

        // Rows that changed with this frame's keys come in before drawing.
        if !acts.is_empty() {
            self.apply(std::mem::take(&mut acts), response).give(ui, id);
            rows = self.rows();
        }

        let scroll_to = self.scroll_to(&rows);

        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
        let mut area = egui::ScrollArea::vertical()
            .id_salt(id.with("scroll"))
            .auto_shrink([false, false]);
        if let Some(index) = scroll_to {
            let offset: f32 = ui
                .ctx()
                .data(|d| d.get_temp(id.with("offset")))
                .unwrap_or(0.0);
            let view = ui.available_height();
            let top = index as f32 * ROW_HEIGHT;
            if top < offset {
                area = area.vertical_scroll_offset(top);
            } else if top + ROW_HEIGHT > offset + view {
                area = area.vertical_scroll_offset(top + ROW_HEIGHT - view);
            }
        }
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let mut over_row = false;
        let output = area.show_rows(ui, ROW_HEIGHT, rows.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &rows[range] {
                over_row |= self.row(ui, row, focused, &mut acts);
            }
            if self.drag.is_some() {
                if let Some(pointer) = pointer {
                    let view = ui.clip_rect();
                    if view.x_range().contains(pointer.x) {
                        let speed = if pointer.y < view.top() + EDGE_SCROLL {
                            8.0
                        } else if pointer.y > view.bottom() - EDGE_SCROLL {
                            -8.0
                        } else {
                            0.0
                        };
                        if speed != 0.0 {
                            ui.scroll_with_delta(Vec2::new(0.0, speed));
                            ui.ctx().request_repaint();
                        }
                    }
                }
            }
        });
        ui.ctx()
            .data_mut(|d| d.insert_temp(id.with("offset"), output.state.offset.y));

        // Below the last row the root is the target.
        if let Some(pointer) = pointer {
            self.dragged_past(over_row, output.inner_rect.contains(pointer));
        }

        self.apply(acts, response).give(ui, id);
        self.dragging(ui, response);
        self.paint_error(ui);
    }

    /// One row; returns whether the pointer is over it.
    fn row(&mut self, ui: &mut Ui, row: &Row, focused: bool, acts: &mut Vec<Act>) -> bool {
        let pal = palette::current();
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_HEIGHT), Sense::hover());
        let row_id = self.id().with(("row", &row.path, row.naming.is_some()));
        // Clicks and drags, never focus: the tree is one Tab stop, walked with arrows.
        let response = ui.interact(rect, row_id, Sense::CLICK | Sense::DRAG);
        let label = if row.header {
            format!("Folder {}", row.name)
        } else {
            row.name.clone()
        };
        let selected = self.is_selected(row);
        response.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &label)
        });
        let pointer_here = ui
            .input(|i| i.pointer.latest_pos())
            .is_some_and(|p| rect.contains(p) && ui.clip_rect().contains(p));

        // Ground: drop target, selection, hover.
        let target = self.lands_on(row);
        let ground = rect.shrink2(Vec2::new(4.0, 1.0));
        if target {
            ui.painter()
                .rect_filled(ground, Radius::Inset.pt(), pal.accent_soft);
            ui.painter().rect_stroke(
                ground,
                Radius::Inset.pt(),
                Stroke::new(1.0, pal.accent),
                egui::StrokeKind::Inside,
            );
        } else if selected {
            ui.painter()
                .rect_filled(ground, Radius::Inset.pt(), pal.selected_ground());
            if focused {
                ui.painter().rect_stroke(
                    ground,
                    Radius::Inset.pt(),
                    Stroke::new(1.0, pal.accent.gamma_multiply(0.6)),
                    egui::StrokeKind::Inside,
                );
            }
        } else if response.hovered() && self.drag.is_none() {
            ui.painter()
                .rect_filled(ground, Radius::Inset.pt(), pal.hover_ground());
        }

        let mut x = rect.left() + PAD;
        if row.note {
            Token::Metadata.paint_scaled(
                ui.painter(),
                egui::pos2(
                    x + (row.depth - 1) as f32 * INDENT + CHEVRON,
                    rect.center().y,
                ),
                Align2::LEFT_CENTER,
                &row.name,
                pal.fg_faint,
                SCALE,
            );
            return pointer_here;
        }
        if row.header {
            Token::Control.paint(
                ui.painter(),
                egui::pos2(x + 4.0, rect.center().y),
                Align2::LEFT_CENTER,
                &row.name,
                pal.fg_dim,
            );
        } else {
            // Indent guides, one per enclosing folder below the root.
            for level in 1..row.depth {
                let gx = rect.left() + PAD + (level - 1) as f32 * INDENT + CHEVRON / 2.0;
                ui.painter().line_segment(
                    [egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())],
                    Stroke::new(1.0, pal.fg_faint.gamma_multiply(0.35)),
                );
            }
            x += (row.depth - 1) as f32 * INDENT;
            let chevron =
                Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(CHEVRON, ROW_HEIGHT));
            if row.is_dir {
                paint_chevron(ui, chevron, row.open, pal.fg_dim);
            }
            x += CHEVRON;
            let (icon, pale) = self.picture(row);
            let slot =
                Rect::from_min_size(egui::pos2(x, rect.top()), Vec2::new(ICON_SLOT, ROW_HEIGHT));
            let mut color = icon.color(pal);
            if pale {
                color = color.gamma_multiply(0.45);
            }
            icon.paint_in(
                ui.painter(),
                Rect::from_center_size(slot.center(), Vec2::splat(ICON)),
                color,
            );
            x += ICON_SLOT + 4.0;

            if self.names(row) {
                self.name_field(
                    ui,
                    Rect::from_min_max(
                        egui::pos2(x, rect.top() + 3.0),
                        egui::pos2(rect.right() - 6.0, rect.bottom() - 3.0),
                    ),
                    acts,
                );
            } else {
                let text = if pale {
                    pal.fg_faint
                } else if selected {
                    pal.fg
                } else {
                    pal.fg_dim
                };
                Token::Body.paint_scaled(
                    ui.painter(),
                    egui::pos2(x, rect.center().y),
                    Align2::LEFT_CENTER,
                    &row.name,
                    text,
                    SCALE,
                );
            }
        }

        if row.naming.is_some() {
            return pointer_here;
        }
        let entry_row = !row.header;
        if response.clicked() || response.secondary_clicked() {
            ui.memory_mut(|m| m.request_focus(self.id()));
        }
        if response.clicked() && entry_row {
            let on_chevron = ui.input(|i| i.pointer.interact_pos()).is_some_and(|p| {
                p.x < rect.left() + PAD + (row.depth - 1) as f32 * INDENT + CHEVRON
            });
            self.clicked(row, on_chevron, response.double_clicked(), acts);
        }
        if response.secondary_clicked() && entry_row {
            acts.push(Act::Select(row.path.clone()));
        }
        let items = self.row_menu(row);
        if let Some(chosen) = menu::context(&response, &items) {
            acts.push(Act::Menu(
                row.path.clone(),
                row.is_dir || row.header,
                chosen,
            ));
        }
        if response.drag_started() && entry_row && self.rename.is_none() {
            acts.push(Act::StartDrag(row.path.clone()));
        }

        // While dragging, this row says where a drop would land.
        if pointer_here {
            if self.dragged_over(row) {
                ui.ctx().request_repaint();
            }
        }
        pointer_here
    }

    fn name_field(&mut self, ui: &mut Ui, rect: Rect, acts: &mut Vec<Act>) {
        let pal = palette::current();
        let field_id = self.id().with("name");
        let Some(rename) = &mut self.rename else {
            return;
        };
        let (problem, complaint) = (rename.problem(), rename.complaint());
        let fresh = std::mem::take(&mut rename.fresh);
        let mut font = Token::Body.font_id();
        font.size *= SCALE;
        let edit = egui::TextEdit::singleline(&mut rename.text)
            .id(field_id)
            .font(font)
            .margin(Vec2::new(4.0, 2.0))
            .desired_width(rect.width());
        let response = ui.put(rect, edit);
        if fresh {
            response.request_focus();
            let stem = rename.stem();
            if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), field_id) {
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(stem),
                    )));
                state.store(ui.ctx(), field_id);
            } else {
                let mut state = egui::text_edit::TextEditState::default();
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        egui::text::CCursor::new(stem),
                    )));
                state.store(ui.ctx(), field_id);
            }
            return;
        }
        if let Some(problem) = &complaint {
            ui.painter().rect_stroke(
                rect,
                Radius::Inset.pt(),
                Stroke::new(1.0, pal.danger),
                egui::StrokeKind::Outside,
            );
            egui::Area::new(field_id.with("problem"))
                .sense(egui::Sense::hover())
                .order(egui::Order::Tooltip)
                .fixed_pos(rect.left_bottom() + Vec2::new(0.0, 4.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.label(Token::Metadata.rich(problem, pal).color(pal.danger));
                    });
                });
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            acts.push(Act::Cancel);
        } else if response.lost_focus() {
            if ui.input(|i| i.key_pressed(Key::Enter)) {
                if problem.is_none() {
                    acts.push(Act::Commit);
                } else {
                    response.request_focus();
                }
            } else if problem.is_none() {
                acts.push(Act::Commit);
            } else {
                acts.push(Act::Cancel);
            }
        }
    }

    /// Takes from the toolkit what is typed for the tree.
    fn keys(&mut self, ui: &mut Ui, rows: &[Row], acts: &mut Vec<Act>) {
        let keys = [
            (Key::ArrowDown, TreeKey::Down),
            (Key::ArrowUp, TreeKey::Up),
            (Key::Home, TreeKey::Home),
            (Key::End, TreeKey::End),
            (Key::ArrowRight, TreeKey::Right),
            (Key::ArrowLeft, TreeKey::Left),
            (Key::Enter, TreeKey::Enter),
            (Key::F2, TreeKey::Rename),
            (Key::Delete, TreeKey::Trash),
        ];
        let took = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let pressed = keys.into_iter().find(|(key, _)| took(*key));
        let mut heard: Vec<TreeKey> = pressed.map(|(_, key)| key).into_iter().collect();
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            heard.push(TreeKey::Undo);
        }

        // Ctrl+C/X/V reach egui as clipboard events, sometimes as keys too.
        let (events, typed_mods) = ui.input(|i| (i.events.clone(), i.modifiers));
        let mut copy = false;
        let mut cut = false;
        let mut paste = false;
        let mut text = String::new();
        for event in &events {
            match event {
                Event::Copy => copy = true,
                Event::Cut => cut = true,
                Event::Paste(_) => paste = true,
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if modifiers.command => match key {
                    Key::C => copy = true,
                    Key::X => cut = true,
                    Key::V => paste = true,
                    _ => {}
                },
                Event::Text(t) if !typed_mods.command => text.push_str(t),
                _ => {}
            }
        }
        if copy {
            heard.push(TreeKey::Copy);
        } else if cut {
            heard.push(TreeKey::Cut);
        } else if paste {
            heard.push(TreeKey::Paste);
        }
        self.press(&heard, &text, rows, acts);
    }

    /// Whether the name of this row is being typed.
    pub(crate) fn names(&self, row: &Row) -> bool {
        match self.rename.as_ref().map(|r| &r.naming) {
            Some(Naming::Existing(path)) => path == &row.path && row.naming.is_none(),
            Some(Naming::New { .. }) => row.naming.is_some(),
            None => false,
        }
    }

    /// Whether the row stands for an entry that is there.
    #[cfg_attr(not(feature = "own-backend"), allow(dead_code))]
    pub(crate) fn is_entry(row: &Row) -> bool {
        !row.note && row.naming.is_none()
    }

    pub(crate) fn is_selected(&self, row: &Row) -> bool {
        !row.header && self.selected.as_ref() == Some(&row.path)
    }

    /// Whether what is dragged would land in this row's folder.
    pub(crate) fn lands_on(&self, row: &Row) -> bool {
        let target = self.drag.as_ref().and_then(|d| d.target.as_ref());
        target.is_some_and(|t| t == &row.path && (row.is_dir || row.header))
    }

    /// A row's picture, and whether it is paler than the others.
    pub(crate) fn picture(&self, row: &Row) -> (FileIcon, bool) {
        let entry = Entry {
            path: row.path.clone(),
            name: row.name.clone(),
            is_dir: row.is_dir,
        };
        let own = self.icon.as_ref().and_then(|rule| rule(&entry));
        let icon = own.unwrap_or_else(|| FileIcon::for_path(&row.path, row.is_dir));
        let cut = clip().is_some_and(|(path, cut)| cut && path == row.path);
        (icon, row.show == Show::Dimmed || cut)
    }

    /// What a click on a row asks for. `twice` is whether it was the second.
    pub(crate) fn clicked(&self, row: &Row, on_chevron: bool, twice: bool, acts: &mut Vec<Act>) {
        acts.push(Act::Select(row.path.clone()));
        if row.is_dir {
            acts.push(Act::Toggle(row.path.clone()));
        } else if self.open_on == OpenOn::Click && !on_chevron
            || self.open_on == OpenOn::DoubleClick && twice
        {
            acts.push(Act::Open(row.path.clone()));
        }
    }

    /// What is dragged is over this row, which says where it would land.
    /// Answers whether to look again soon: a closed folder opens after a while.
    pub(crate) fn dragged_over(&mut self, row: &Row) -> bool {
        let Some(drag) = &mut self.drag else {
            return false;
        };
        let folder = if row.header || row.is_dir {
            row.path.clone()
        } else {
            row.path.parent().map(Path::to_path_buf).unwrap_or_default()
        };
        drag.target = allowed_target(&drag.from, &folder);
        if !row.is_dir || row.open || row.header || drag.target.is_none() {
            drag.hover = None;
            return false;
        }
        match &drag.hover {
            Some((path, since)) if path == &row.path => {
                if self.now - since <= HOVER_OPENS {
                    return true;
                }
                self.open.insert(row.path.clone());
                drag.hover = None;
                self.remember();
            }
            _ => drag.hover = Some((row.path.clone(), self.now)),
        }
        false
    }

    /// What is dragged is over none of the rows, or not over the tree at all.
    /// Below the last row the root is the target.
    pub(crate) fn dragged_past(&mut self, over_row: bool, inside: bool) {
        let Some(drag) = &mut self.drag else { return };
        if !over_row && inside {
            drag.target = allowed_target(&drag.from, &self.root);
            drag.hover = None;
        } else if !inside {
            drag.target = None;
        }
    }

    /// What is dragged was let go.
    pub(crate) fn drop_here(&mut self, copy: bool, response: &mut ExplorerResponse) {
        let Some(drag) = self.drag.take() else { return };
        if let Some(target) = drag.target {
            self.place(&drag.from, &target, copy, response);
        }
    }

    /// What is said beside the pointer while a row is dragged.
    pub(crate) fn dragging_words(&self, copy: bool) -> Option<String> {
        let name = ops::display_name(&self.drag.as_ref()?.from);
        let verb = if copy { "Copy" } else { "Move" };
        Some(format!("{verb} {name}"))
    }

    /// What went wrong, for as long as it is shown.
    pub(crate) fn failure(&mut self) -> Option<&str> {
        let now = self.now;
        self.error.take_if(|(_, at)| now - *at > ERROR_SHOWS);
        self.error.as_ref().map(|(message, _)| message.as_str())
    }

    /// The tree's name for a screen reader.
    pub(crate) fn spoken(&self) -> String {
        let root = ops::display_name(&self.root);
        match &self.selected {
            Some(path) => format!("Explorer: {root}, {}", ops::display_name(path)),
            None => format!("Explorer: {root}"),
        }
    }

    /// Reads what is on the disk now, ahead of [`Explorer::rows`].
    pub(crate) fn prepare(&mut self) {
        // A new entry's folder opens to show the name being typed.
        if let Some(Rename {
            naming: Naming::New { dir, .. },
            ..
        }) = &self.rename
        {
            let dir = dir.clone();
            let mut changed = false;
            for folder in dir.ancestors() {
                if !folder.starts_with(&self.root) || folder == self.root {
                    break;
                }
                changed |= self.open.insert(folder.to_path_buf());
            }
            if changed {
                self.remember();
            }
        }
        self.refresh_listings();
    }

    /// The row to bring into sight, once.
    pub(crate) fn scroll_to(&mut self, rows: &[Row]) -> Option<usize> {
        if !std::mem::take(&mut self.reveal) {
            return None;
        }
        let selected = self.selected.as_ref()?;
        rows.iter().position(|row| &row.path == selected)
    }

    /// The time of the frame being drawn, in seconds.
    #[cfg_attr(not(feature = "own-backend"), allow(dead_code))]
    pub(crate) fn at_time(&mut self, now: f64) {
        self.now = now;
    }

    /// The menu of the folder itself, on the empty space below the rows.
    pub(crate) fn root_menu(&self) -> Vec<Item<'static>> {
        self.menu_items(&self.root, true, true)
    }
    pub(crate) fn chosen_for_root(&self, id: String) -> Act {
        Act::Menu(self.root.clone(), true, id)
    }

    /// What the keys pressed on the tree ask for, and what was typed there.
    pub(crate) fn press(
        &mut self,
        keys: &[TreeKey],
        text: &str,
        rows: &[Row],
        acts: &mut Vec<Act>,
    ) {
        let entries: Vec<&Row> = rows.iter().filter(|r| !r.header && !r.note).collect();
        let at = self
            .selected
            .as_ref()
            .and_then(|s| entries.iter().position(|r| &r.path == s));
        let current = at.map(|i| entries[i]);
        let select = |index: usize, acts: &mut Vec<Act>| {
            if let Some(row) = entries.get(index) {
                acts.push(Act::Select(row.path.clone()));
            }
        };
        let last = entries.len().saturating_sub(1);
        let menu = |row: &Row, id: &str| Act::Menu(row.path.clone(), row.is_dir, id.into());
        for key in keys {
            match (key, current) {
                (TreeKey::Down, _) => select(at.map_or(0, |i| (i + 1).min(last)), acts),
                (TreeKey::Up, _) => select(at.map_or(0, |i| i.saturating_sub(1)), acts),
                (TreeKey::Home, _) => select(0, acts),
                (TreeKey::End, _) => select(last, acts),
                (TreeKey::Right, Some(row)) if row.is_dir => {
                    let next = at.map_or(0, |i| i + 1);
                    if !row.open {
                        acts.push(Act::Toggle(row.path.clone()));
                    } else if entries.get(next).is_some_and(|n| n.depth > row.depth) {
                        select(next, acts);
                    }
                }
                (TreeKey::Left, Some(row)) => {
                    if row.is_dir && row.open {
                        acts.push(Act::Toggle(row.path.clone()));
                    } else if let Some(parent) = row.path.parent() {
                        if parent != self.root {
                            acts.push(Act::Select(parent.to_path_buf()));
                        }
                    }
                }
                (TreeKey::Enter, Some(row)) => acts.push(if row.is_dir {
                    Act::Toggle(row.path.clone())
                } else {
                    Act::Open(row.path.clone())
                }),
                (TreeKey::Rename, Some(row)) => acts.push(menu(row, "kit.explorer.rename")),
                (TreeKey::Trash, Some(row)) => acts.push(menu(row, "kit.explorer.trash")),
                (TreeKey::Copy, Some(row)) => acts.push(menu(row, "kit.explorer.copy")),
                (TreeKey::Cut, Some(row)) => acts.push(menu(row, "kit.explorer.cut")),
                (TreeKey::Paste, Some(row)) => acts.push(menu(row, "kit.explorer.paste")),
                (TreeKey::Paste, None) => {
                    acts.push(self.chosen_for_root("kit.explorer.paste".into()));
                }
                (TreeKey::Undo, _) => acts.push(self.chosen_for_root("kit.explorer.undo".into())),
                _ => {}
            }
        }

        // Type-ahead: jump to the next name starting with what was typed.
        let text = text.trim_start_matches(' ').to_lowercase();
        if !text.is_empty() {
            if self.now - self.typed.1 > TYPE_AHEAD_RESET {
                self.typed.0.clear();
            }
            self.typed.0.push_str(&text);
            self.typed.1 = self.now;
            let needle = self.typed.0.clone();
            let start = if needle.chars().count() == 1 {
                at.map_or(0, |i| i + 1)
            } else {
                at.unwrap_or(0)
            };
            let n = entries.len();
            if let Some(found) = (0..n)
                .map(|k| (start + k) % n.max(1))
                .find(|&k| entries[k].name.to_lowercase().starts_with(&needle))
            {
                select(found, acts);
            }
        }
    }

    /// A row's menu.
    pub(crate) fn row_menu(&self, row: &Row) -> Vec<Item<'static>> {
        self.menu_items(&row.path, row.is_dir, row.header)
    }

    fn menu_items(&self, path: &Path, is_dir: bool, root: bool) -> Vec<Item<'static>> {
        let can_paste = clip().is_some();
        let paste = Item::Action {
            id: "kit.explorer.paste",
            label: "Paste",
            shortcut: Some("Ctrl+V"),
            enabled: can_paste,
        };
        let new_file = Item::action("kit.explorer.new_file", self.new_file.0);
        if root || path == self.root {
            return vec![
                new_file,
                Item::action("kit.explorer.new_folder", "New Folder"),
                Item::Separator,
                paste,
            ];
        }
        let mut items = if is_dir {
            vec![
                new_file,
                Item::action("kit.explorer.new_folder", "New Folder"),
            ]
        } else {
            let mut items = vec![Item::keyed("kit.explorer.open", "Open", "Enter")];
            items.extend(
                self.actions
                    .iter()
                    .map(|(id, label)| Item::action(id, label)),
            );
            items
        };
        items.extend([
            Item::Separator,
            Item::keyed("kit.explorer.cut", "Cut", "Ctrl+X"),
            Item::keyed("kit.explorer.copy", "Copy", "Ctrl+C"),
            paste,
            Item::Separator,
            Item::keyed("kit.explorer.rename", "Rename", "F2"),
            Item::keyed("kit.explorer.trash", "Move to Trash", "Del"),
            Item::Separator,
            Item::action("kit.explorer.copy_path", "Copy Path"),
        ]);
        if self.offers_files {
            items.push(Item::action("kit.explorer.show_in_files", "Show in Files"));
        }
        items
    }

    /// Does what was asked for, and answers what is left for the host to do.
    pub(crate) fn apply(&mut self, acts: Vec<Act>, response: &mut ExplorerResponse) -> Asked {
        let mut asked = Asked::default();
        for act in acts {
            match act {
                Act::Select(path) => {
                    if self.selected.as_ref() != Some(&path) {
                        self.selected = Some(path.clone());
                        response.selected = Some(path);
                    }
                    self.reveal = true;
                }
                Act::Toggle(path) => self.toggle(&path),
                Act::Open(path) => response.opened = Some(path),
                Act::StartDrag(path) => {
                    self.drag = Some(Drag {
                        from: path,
                        target: None,
                        hover: None,
                    });
                }
                Act::Commit => self.commit(&mut asked, response),
                Act::Cancel => {
                    self.rename = None;
                    asked.focus = true;
                }
                Act::Menu(path, is_dir, id) => {
                    self.command(&mut asked, &path, is_dir, &id, response);
                }
            }
        }
        asked
    }

    fn command(
        &mut self,
        asked: &mut Asked,
        path: &Path,
        is_dir: bool,
        id: &str,
        response: &mut ExplorerResponse,
    ) {
        let folder = if is_dir {
            path.to_path_buf()
        } else {
            path.parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| self.root.clone())
        };
        match id {
            "kit.explorer.open" => response.opened = Some(path.to_path_buf()),
            "kit.explorer.new_file" | "kit.explorer.new_folder" => {
                if folder != self.root {
                    self.open.insert(folder.clone());
                    self.remember();
                }
                self.rename = Some(Rename {
                    naming: Naming::New {
                        dir: folder,
                        kind: if id == "kit.explorer.new_file" {
                            NewKind::File
                        } else {
                            NewKind::Folder
                        },
                    },
                    text: String::new(),
                    suffix: match (id == "kit.explorer.new_file", self.new_file.1) {
                        (true, Some(extension)) => format!(".{extension}"),
                        _ => String::new(),
                    },
                    fresh: true,
                });
            }
            "kit.explorer.rename" => {
                if path != self.root {
                    let name = ops::display_name(path);
                    let (text, suffix) = match split_extension(&name) {
                        Some((stem, extension)) if self.hide_extensions && !is_dir => {
                            (stem.to_owned(), extension.to_owned())
                        }
                        _ => (name, String::new()),
                    };
                    self.rename = Some(Rename {
                        naming: Naming::Existing(path.to_path_buf()),
                        text,
                        suffix,
                        fresh: true,
                    });
                }
            }
            "kit.explorer.cut" | "kit.explorer.copy" => {
                set_clip(Some(Clip {
                    path: path.to_path_buf(),
                    cut: id == "kit.explorer.cut",
                }));
                asked.copy = Some(path.display().to_string());
            }
            "kit.explorer.paste" => {
                if let Some((from, cut)) = clip() {
                    if self.place(&from, &folder, !cut, response) && cut {
                        set_clip(None);
                    }
                }
            }
            "kit.explorer.trash" => {
                if path == self.root {
                    return;
                }
                match self.ops.trash(path) {
                    Ok(kept) => {
                        if self
                            .selected
                            .as_deref()
                            .is_some_and(|s| s.starts_with(path))
                        {
                            self.selected = path
                                .parent()
                                .filter(|p| *p != self.root)
                                .map(Path::to_path_buf);
                        }
                        self.record(
                            Change::Trashed {
                                from: path.to_path_buf(),
                                kept,
                            },
                            response,
                        );
                    }
                    Err(error) => self.fail(error.to_string()),
                }
            }
            "kit.explorer.copy_path" => asked.copy = Some(path.display().to_string()),
            "kit.explorer.show_in_files" => response.show_in_files = Some(path.to_path_buf()),
            "kit.explorer.undo" => self.undo_last(response),
            other if !other.starts_with("kit.explorer.") => {
                response.action = Some((other.to_owned(), path.to_path_buf()));
            }
            _ => {}
        }
    }

    /// Move or copy `from` into `folder`, naming around any clash.
    fn place(
        &mut self,
        from: &Path,
        folder: &Path,
        copy: bool,
        response: &mut ExplorerResponse,
    ) -> bool {
        if folder.starts_with(from) {
            self.fail(format!(
                "Can't {} a folder into itself",
                if copy { "copy" } else { "move" }
            ));
            return false;
        }
        if !copy && from.parent() == Some(folder) {
            return false;
        }
        let to = free_name(folder, &ops::display_name(from));
        let result = if copy {
            copy_path(from, &to)
        } else {
            move_path(from, &to)
        };
        match result {
            Ok(()) => {
                if folder != self.root {
                    self.open.insert(folder.to_path_buf());
                    self.remember();
                }
                self.selected = Some(to.clone());
                self.reveal = true;
                let from = from.to_path_buf();
                self.record(
                    if copy {
                        Change::Copied { from, to }
                    } else {
                        Change::Moved { from, to }
                    },
                    response,
                );
                true
            }
            Err(error) => {
                self.fail(error.to_string());
                false
            }
        }
    }

    fn commit(&mut self, asked: &mut Asked, response: &mut ExplorerResponse) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        asked.focus = true;
        if rename.problem().is_some() {
            return;
        }
        let to = rename.dir().join(rename.full_name());
        match rename.naming {
            Naming::Existing(from) => {
                if from == to {
                    return;
                }
                match std::fs::rename(&from, &to) {
                    Ok(()) => {
                        if self.selected.as_ref() == Some(&from) {
                            self.selected = Some(to.clone());
                        }
                        // Open folders inside follow the rename.
                        let moved: Vec<PathBuf> = self
                            .open
                            .iter()
                            .filter(|p| p.starts_with(&from))
                            .cloned()
                            .collect();
                        for path in moved {
                            self.open.remove(&path);
                            if let Ok(rest) = path.strip_prefix(&from) {
                                self.open.insert(to.join(rest));
                            }
                        }
                        self.remember();
                        self.record(Change::Renamed { from, to }, response);
                    }
                    Err(error) => self.fail(error.to_string()),
                }
            }
            Naming::New { kind, .. } => {
                let made = match kind {
                    NewKind::File => std::fs::File::create_new(&to).map(|_| ()),
                    NewKind::Folder => std::fs::create_dir(&to),
                };
                match made {
                    Ok(()) => {
                        self.selected = Some(to.clone());
                        self.reveal = true;
                        if kind == NewKind::File {
                            response.opened = Some(to.clone());
                        }
                        self.record(Change::Created(to), response);
                    }
                    Err(error) => self.fail(error.to_string()),
                }
            }
        }
    }

    fn record(&mut self, change: Change, response: &mut ExplorerResponse) {
        if change.undoable() {
            self.undo.push(change.clone());
            if self.undo.len() > 50 {
                self.undo.remove(0);
            }
        }
        response.changes.push(change);
        self.error = None;
        self.refresh();
    }

    fn undo_last(&mut self, response: &mut ExplorerResponse) {
        let Some(change) = self.undo.pop() else {
            return;
        };
        match change.undo(&self.ops) {
            Ok(reverse) => {
                if let Change::Renamed { to, .. } | Change::Moved { to, .. } = &reverse {
                    self.selected = Some(to.clone());
                    self.reveal = true;
                }
                response.changes.push(reverse);
                self.error = None;
                self.refresh();
            }
            Err(error) => self.fail(format!("Couldn't undo: {error}")),
        }
    }

    fn fail(&mut self, message: String) {
        self.error = Some((message, self.now));
    }

    /// The drag ghost, and the drop when the button comes up.
    fn dragging(&mut self, ui: &mut Ui, response: &mut ExplorerResponse) {
        if self.drag.is_none() {
            return;
        }
        let (released, down, copy, pointer) = ui.input(|i| {
            (
                i.pointer.any_released(),
                i.pointer.any_down(),
                i.modifiers.command || i.modifiers.ctrl,
                i.pointer.latest_pos(),
            )
        });
        if released {
            self.drop_here(copy, response);
            return;
        }
        if !down {
            self.drag = None;
            return;
        }
        if let (Some(pointer), Some(text)) = (pointer, self.dragging_words(copy)) {
            let pal = palette::current();
            let painter = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                self.id().with("ghost"),
            ));
            let galley = painter.layout_no_wrap(text, egui::FontId::proportional(13.0), pal.fg);
            let rect = Rect::from_min_size(
                pointer + Vec2::new(14.0, 10.0),
                galley.size() + Vec2::new(16.0, 8.0),
            );
            painter.rect_filled(rect, Radius::Inset.pt(), pal.panel);
            painter.rect_stroke(
                rect,
                Radius::Inset.pt(),
                Stroke::new(1.0, pal.edge),
                egui::StrokeKind::Inside,
            );
            painter.galley(rect.min + Vec2::new(8.0, 4.0), galley, pal.fg);
        }
        ui.ctx().request_repaint();
    }

    fn paint_error(&mut self, ui: &mut Ui) {
        let Some(message) = self.failure() else {
            return;
        };
        let pal = palette::current();
        let area = ui.max_rect();
        let strip = Rect::from_min_max(
            egui::pos2(area.left(), area.bottom() - ROW_HEIGHT),
            area.max,
        );
        ui.painter().rect_filled(strip, 0.0, pal.danger_wash);
        Token::Metadata.paint(
            ui.painter(),
            egui::pos2(strip.left() + PAD, strip.center().y),
            Align2::LEFT_CENTER,
            message,
            pal.danger,
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }

    // ---- the tree ----

    /// What a row says: the app's label, else the name (without its extension
    /// when those are hidden).
    fn display(&self, entry: &Entry) -> String {
        if let Some(label) = self.label.as_ref().and_then(|rule| rule(entry)) {
            return label;
        }
        if self.hide_extensions && !entry.is_dir {
            if let Some((stem, _)) = split_extension(&entry.name) {
                return stem.to_owned();
            }
        }
        entry.name.clone()
    }

    fn needed_folders(&self) -> Vec<PathBuf> {
        let mut folders = vec![self.root.clone()];
        folders.extend(
            self.open
                .iter()
                .filter(|p| p.starts_with(&self.root))
                .cloned(),
        );
        if let Some(Rename {
            naming: Naming::New { dir, .. },
            ..
        }) = &self.rename
        {
            folders.push(dir.clone());
        }
        folders
    }

    fn refresh_listings(&mut self) {
        let now = self.now;
        for folder in self.needed_folders() {
            let stale = match self.listings.get(&folder) {
                None => true,
                Some(listing) if now - listing.checked < RELIST_EVERY => false,
                Some(listing) => modified(&folder) != listing.modified,
            };
            if stale {
                let listing = self.read(&folder);
                self.listings.insert(folder, listing);
                self.filtered = None;
            } else if let Some(listing) = self.listings.get_mut(&folder) {
                if now - listing.checked >= RELIST_EVERY {
                    listing.checked = now;
                }
            }
        }
    }

    fn read(&self, folder: &Path) -> Listing {
        let modified_at = modified(folder);
        let (entries, error) = match read_entries(folder, &self.show) {
            Ok(entries) => (entries, None),
            Err(error) => (Vec::new(), Some(error.to_string())),
        };
        Listing {
            entries,
            error,
            modified: modified_at,
            checked: self.now,
        }
    }

    fn filter_keep(&mut self) -> Option<BTreeSet<PathBuf>> {
        let needle = self.filter.trim().to_lowercase();
        if needle.is_empty() {
            return None;
        }
        if let Some((cached, keep)) = &self.filtered {
            if *cached == needle {
                return Some(keep.clone());
            }
        }
        let mut keep = BTreeSet::new();
        let mut queue = std::collections::VecDeque::from([self.root.clone()]);
        let mut seen = 0usize;
        while let Some(folder) = queue.pop_front() {
            let Ok(entries) = read_entries(&folder, &self.show) else {
                continue;
            };
            for entry in entries {
                seen += 1;
                if entry.name.to_lowercase().contains(&needle)
                    || self.display(&entry).to_lowercase().contains(&needle)
                {
                    for ancestor in entry.path.ancestors() {
                        if ancestor == self.root || !keep.insert(ancestor.to_path_buf()) {
                            break;
                        }
                    }
                }
                if entry.is_dir && !is_link(&entry.path) {
                    queue.push_back(entry.path);
                }
            }
            if seen > FILTER_LIMIT {
                break;
            }
        }
        self.filtered = Some((needle, keep.clone()));
        Some(keep)
    }

    /// The lines of the tree as it is now.
    pub(crate) fn rows(&mut self) -> Vec<Row> {
        let keep = self.filter_keep();
        // No line for the root itself: the app's own title says where the tree is,
        // and the root's menu and drops live on the empty space (owner, 2026-12-12).
        let mut rows = Vec::new();
        let root = self.root.clone();
        self.push_children(&root, 1, keep.as_ref(), &mut rows);
        if rows.is_empty() {
            let name = if keep.is_some() {
                "No matches"
            } else {
                "Empty folder"
            };
            rows.push(Row {
                path: root.join("\u{0}note"),
                name: name.to_owned(),
                is_dir: false,
                depth: 1,
                show: Show::Dimmed,
                open: false,
                header: false,
                note: true,
                naming: None,
            });
        }
        rows
    }

    fn push_children(
        &mut self,
        folder: &Path,
        depth: usize,
        keep: Option<&BTreeSet<PathBuf>>,
        rows: &mut Vec<Row>,
    ) {
        let entries = match self.listings.get(folder) {
            Some(Listing {
                error: Some(error), ..
            }) => {
                rows.push(Row {
                    path: folder.join("\u{0}note"),
                    name: format!("Can't read this folder: {error}"),
                    is_dir: false,
                    depth,
                    show: Show::Dimmed,
                    open: false,
                    header: false,
                    note: true,
                    naming: None,
                });
                return;
            }
            Some(listing) => listing.entries.clone(),
            None => {
                let listing = self.read(folder);
                self.listings.insert(folder.to_path_buf(), listing);
                return self.push_children(folder, depth, keep, rows);
            }
        };
        let new_here = match &self.rename {
            Some(Rename {
                naming: Naming::New { dir, kind },
                ..
            }) if dir == folder => Some(*kind),
            _ => None,
        };
        if let Some(kind) = new_here {
            rows.push(Row {
                path: folder.join("\u{0}new"),
                name: String::new(),
                is_dir: kind == NewKind::Folder,
                depth,
                show: Show::Shown,
                open: false,
                header: false,
                note: false,
                naming: Some(kind),
            });
        }
        for entry in entries {
            if let Some(keep) = keep {
                if !keep.contains(&entry.path) {
                    continue;
                }
            }
            // While filtering, folders holding matches are open.
            let open = entry.is_dir
                && (self.open.contains(&entry.path)
                    || keep.is_some_and(|k| {
                        k.iter()
                            .any(|p| p != &entry.path && p.starts_with(&entry.path))
                    }));
            let show = (self.show)(&entry);
            let path = entry.path.clone();
            rows.push(Row {
                name: self.display(&entry),
                path: entry.path,
                is_dir: entry.is_dir,
                depth,
                show,
                open,
                header: false,
                note: false,
                naming: None,
            });
            if open {
                self.push_children(&path, depth + 1, keep, rows);
            }
        }
    }

    // ---- open folders, remembered per root ----

    fn memory_path(&self) -> PathBuf {
        self.memory.clone().unwrap_or_else(|| {
            crate::app::prefs::config_dir("_fleet")
                .join("explorer")
                .join(format!("{}.txt", self.key))
        })
    }

    fn recall(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.memory_path()) else {
            return;
        };
        self.open = parse_memory(&text)
            .remove(&self.root)
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.starts_with(&self.root) && p.is_dir())
            .collect();
    }

    fn remember(&self) {
        let path = self.memory_path();
        let mut all = std::fs::read_to_string(&path)
            .map(|text| parse_memory(&text))
            .unwrap_or_default();
        all.insert(self.root.clone(), self.open.iter().cloned().collect());
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, memory_text(&all));
    }
}

impl Asked {
    /// Does it here: `tree` is the id of the tree.
    fn give(self, ui: &Ui, tree: Id) {
        if self.focus {
            ui.memory_mut(|m| m.request_focus(tree));
        }
        if let Some(text) = self.copy {
            ui.ctx().copy_text(text);
        }
    }
}

/// `folder` as a drop target for `from`, unless that is pointless (its own
/// folder) or impossible (itself or inside itself).
fn allowed_target(from: &Path, folder: &Path) -> Option<PathBuf> {
    if folder.starts_with(from) || from.parent() == Some(folder) {
        None
    } else {
        Some(folder.to_path_buf())
    }
}

/// `("notes", ".md")` for "notes.md"; `None` without an extension or for a
/// hidden file's leading dot.
fn split_extension(name: &str) -> Option<(&str, &str)> {
    match name.rfind('.') {
        Some(dot) if dot > 0 && dot + 1 < name.len() => Some(name.split_at(dot)),
        _ => None,
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

fn is_link(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|m| m.file_type().is_symlink())
}

fn read_entries(folder: &Path, show: &ShowRule) -> std::io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = std::fs::read_dir(folder)?
        .filter_map(Result::ok)
        .map(|entry| {
            let path = entry.path();
            Entry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir: path.is_dir(),
                path,
            }
        })
        .filter(|entry| show(entry) != Show::Hidden)
        .collect();
    entries.sort_by_cached_key(|e| (!e.is_dir, e.name.to_lowercase(), e.name.clone()));
    Ok(entries)
}

fn paint_chevron(ui: &Ui, rect: Rect, open: bool, color: egui::Color32) {
    if crate::design::icons::no_icons() {
        return;
    }
    let c = rect.center();
    let s = 3.5;
    let points = if open {
        [
            c + Vec2::new(-s, -s / 2.0),
            c + Vec2::new(0.0, s / 2.0),
            c + Vec2::new(s, -s / 2.0),
        ]
    } else {
        [
            c + Vec2::new(-s / 2.0, -s),
            c + Vec2::new(s / 2.0, 0.0),
            c + Vec2::new(-s / 2.0, s),
        ]
    };
    ui.painter()
        .add(egui::Shape::line(points.to_vec(), Stroke::new(1.4, color)));
}

fn parse_memory(text: &str) -> HashMap<PathBuf, Vec<PathBuf>> {
    let mut all: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    let mut root: Option<PathBuf> = None;
    for line in text.lines() {
        match line.split_once('\t') {
            Some(("root", path)) => {
                let path = PathBuf::from(path);
                all.entry(path.clone()).or_default();
                root = Some(path);
            }
            Some(("open", path)) => {
                if let Some(root) = &root {
                    all.entry(root.clone())
                        .or_default()
                        .push(PathBuf::from(path));
                }
            }
            _ => {}
        }
    }
    all
}

fn memory_text(all: &HashMap<PathBuf, Vec<PathBuf>>) -> String {
    let mut roots: Vec<_> = all.iter().collect();
    roots.sort();
    let mut text = String::from("# Explorer: the open folders under each root\n");
    for (root, open) in roots {
        text.push_str(&format!("root\t{}\n", root.display()));
        for path in open {
            text.push_str(&format!("open\t{}\n", path.display()));
        }
    }
    text
}

#[cfg(test)]
mod tests;
