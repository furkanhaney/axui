//! The one app sidebar: a left rail of places (pages) that an app owns.
//!
//! Before this, about twenty apps each wrapped the shared nav rows in their own
//! `egui::SidePanel`, so widths, fills, top gaps and scrolling all drifted, and
//! none of them could collapse. The rows were shared; the container was not.
//!
//! A sidebar has three modes: [`SidebarMode::Labels`] (icon and label),
//! [`SidebarMode::Icons`] and [`SidebarMode::Hidden`] (a thin strip that can be
//! grabbed). Dragging the right edge changes the width; dragging past the
//! narrowest width snaps to icons, and further to hidden, and back out again.
//!
//! What is remembered, and where (owner, 2026-12-12):
//! - The **width** in Labels mode is one value shared by every app. Dragging it
//!   means the sidebar is too wide or too narrow in general, so it should not
//!   have to be done once per app.
//! - The **mode** belongs to each app: knowing an app well enough to drop its
//!   labels, or hiding its sidebar for room, is about that app.
//!
//! Both live in `<config root>/_fleet/sidebar.toml`, written only when a drag
//! ends or the edge menu is used. Right-clicking the edge (or the strip, or the
//! empty part of the rail) offers the three modes, so nothing needs a drag;
//! double-clicking the hidden strip brings the sidebar back.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use egui::{Id, Key, Modifiers, Pos2, Rect, Sense, Stroke};

use crate::components::menu::{self, Item};
use crate::design::icons::Icon;

/// How a sidebar shows its rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarMode {
    /// Icon and label, at the shared width.
    #[default]
    Labels,
    /// Icons only; the label becomes the tooltip and stays the accessible name.
    Icons,
    /// A thin strip, to be dragged or double-clicked back open.
    Hidden,
}

impl SidebarMode {
    pub const ALL: [Self; 3] = [Self::Labels, Self::Icons, Self::Hidden];

    /// The word stored in the sidebar file.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Labels => "labels",
            Self::Icons => "icons",
            Self::Hidden => "hidden",
        }
    }

    #[must_use]
    pub fn from_value(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.value() == value)
    }

    const fn menu_id(self) -> &'static str {
        match self {
            Self::Labels => "kit.sidebar.labels",
            Self::Icons => "kit.sidebar.icons",
            Self::Hidden => "kit.sidebar.hidden",
        }
    }

    const fn menu_label(self) -> &'static str {
        match self {
            Self::Labels => "Icons and Labels",
            Self::Icons => "Icons Only",
            Self::Hidden => "Hide Sidebar",
        }
    }
}

/// The width in Labels mode when nothing has been saved.
pub const DEFAULT_WIDTH: f32 = 220.0;
/// The narrowest and widest Labels mode allows.
pub const MIN_WIDTH: f32 = 160.0;
pub const MAX_WIDTH: f32 = 360.0;
/// Icons mode is not resizable.
pub const ICONS_WIDTH: f32 = 56.0;
/// The hidden strip, wide enough to grab.
pub const HIDDEN_WIDTH: f32 = 6.0;

// The snap points. Each pair leaves a gap, so an edge held near one does not
// flicker between two modes.
const LABELS_TO_ICONS: f32 = 120.0;
const ICONS_TO_LABELS: f32 = 140.0;
const ICONS_TO_HIDDEN: f32 = 20.0;
const HIDDEN_TO_ICONS: f32 = 40.0;

/// The grab zone along the right edge, inside the panel.
const HANDLE: f32 = 6.0;

/// What `sidebar.toml` holds: the shared width, and each app's mode.
#[derive(Clone, Debug, PartialEq)]
pub struct SidebarLayout {
    pub width: f32,
    modes: BTreeMap<String, SidebarMode>,
}

impl Default for SidebarLayout {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            modes: BTreeMap::new(),
        }
    }
}

impl SidebarLayout {
    /// The mode an app chose; Labels until it chooses.
    #[must_use]
    pub fn mode(&self, key: &str) -> SidebarMode {
        self.modes.get(key).copied().unwrap_or_default()
    }

    pub fn set_mode(&mut self, key: &str, mode: SidebarMode) {
        self.modes.insert(key.to_owned(), mode);
    }

    /// Read the file's text. Anything not understood is skipped, and a width
    /// out of range is clamped, so a hand-edited file cannot break a sidebar.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut layout = Self::default();
        let mut in_modes = false;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                in_modes = line == "[mode]";
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let (key, value) = (key.trim().trim_matches('"'), value.trim());
            if in_modes {
                if let Some(mode) = SidebarMode::from_value(value.trim_matches('"')) {
                    layout.modes.insert(key.to_owned(), mode);
                }
            } else if key == "width" {
                if let Ok(width) = value.parse::<f32>() {
                    if width.is_finite() {
                        layout.width = width.clamp(MIN_WIDTH, MAX_WIDTH);
                    }
                }
            }
        }
        layout
    }

    /// The file's text, in TOML.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut text = format!("width = {}\n", self.width.round());
        if !self.modes.is_empty() {
            text.push_str("\n[mode]\n");
            for (key, mode) in &self.modes {
                text.push_str(&format!("\"{key}\" = \"{}\"\n", mode.value()));
            }
        }
        text
    }
}

/// One drag of the edge, as a pure state machine: where the pointer wants the
/// edge (`desired`, measured from the panel's left), and what mode and shared
/// width that gives.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SidebarDrag {
    pub mode: SidebarMode,
    pub width: f32,
    /// Whether the edge follows the pointer. Coming out of Icons, Labels opens
    /// at the shared width and holds there until the pointer reaches it, so the
    /// shared width only changes when the person is actually resizing.
    tracking: bool,
    /// The shared width before the drag. A drag that snaps out of Labels puts
    /// it back: going to icons in one app must not narrow every other app.
    before: f32,
}

impl SidebarDrag {
    #[must_use]
    pub fn start(mode: SidebarMode, width: f32) -> Self {
        Self {
            mode,
            width,
            tracking: mode == SidebarMode::Labels,
            before: width,
        }
    }

    pub fn to(&mut self, desired: f32) {
        // A fast drag may cross two snap points in one frame.
        for _ in 0..3 {
            let before = self.mode;
            self.step(desired);
            if self.mode == before {
                break;
            }
        }
    }

    fn step(&mut self, desired: f32) {
        match self.mode {
            SidebarMode::Labels => {
                if desired < LABELS_TO_ICONS {
                    self.mode = SidebarMode::Icons;
                    self.tracking = false;
                    self.width = self.before;
                } else if self.tracking || desired >= self.width {
                    self.tracking = true;
                    self.width = desired.clamp(MIN_WIDTH, MAX_WIDTH);
                }
            }
            SidebarMode::Icons => {
                if desired < ICONS_TO_HIDDEN {
                    self.mode = SidebarMode::Hidden;
                } else if desired > ICONS_TO_LABELS {
                    self.mode = SidebarMode::Labels;
                    self.tracking = false;
                }
            }
            SidebarMode::Hidden => {
                if desired > HIDDEN_TO_ICONS {
                    self.mode = SidebarMode::Icons;
                }
            }
        }
    }

    /// How wide the panel is right now.
    #[must_use]
    pub fn panel_width(&self) -> f32 {
        panel_width(self.mode, self.width)
    }
}

fn panel_width(mode: SidebarMode, width: f32) -> f32 {
    match mode {
        SidebarMode::Labels => width,
        SidebarMode::Icons => ICONS_WIDTH,
        SidebarMode::Hidden => HIDDEN_WIDTH,
    }
}

/// The file, read at most once a second per path. Inside Mosaic every app
/// shares this cache, so a drag in one app shows in the next one opened.
struct Cached {
    layout: SidebarLayout,
    checked: f64,
    stamp: Option<std::time::SystemTime>,
}

static CACHE: Mutex<BTreeMap<PathBuf, Cached>> = Mutex::new(BTreeMap::new());

fn stamp(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn load(path: &Path, now: f64) -> SidebarLayout {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let fresh = |path: &Path| {
        let stamp = stamp(path);
        let layout = std::fs::read_to_string(path)
            .map(|text| SidebarLayout::parse(&text))
            .unwrap_or_default();
        (layout, stamp)
    };
    match cache.get_mut(path) {
        Some(entry) => {
            if now - entry.checked >= 1.0 || now < entry.checked {
                entry.checked = now;
                let current = stamp(path);
                if current != entry.stamp {
                    let (layout, stamp) = fresh(path);
                    entry.layout = layout;
                    entry.stamp = stamp;
                }
            }
            entry.layout.clone()
        }
        None => {
            let (layout, stamp) = fresh(path);
            cache.insert(
                path.to_owned(),
                Cached {
                    layout: layout.clone(),
                    checked: now,
                    stamp,
                },
            );
            layout
        }
    }
}

/// What each sidebar showed before it was hidden, so bringing it back returns
/// to icons when it was icons. Kept for the run only.
static BEFORE_HIDDEN: Mutex<BTreeMap<String, SidebarMode>> = Mutex::new(BTreeMap::new());

/// Change one app's mode and save it, remembering what a hidden sidebar was.
fn change_mode(path: &Path, layout: &mut SidebarLayout, key: &str, mode: SidebarMode) {
    let was = layout.mode(key);
    if mode == SidebarMode::Hidden && was != SidebarMode::Hidden {
        BEFORE_HIDDEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.to_owned(), was);
    }
    layout.set_mode(key, mode);
    store(path, layout, true);
}

/// The mode a hidden sidebar comes back in.
fn shown_again(key: &str) -> SidebarMode {
    BEFORE_HIDDEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(key)
        .copied()
        .unwrap_or(SidebarMode::Labels)
}

/// The layout as last read, without waiting for the once-a-second check.
fn current(path: &Path) -> SidebarLayout {
    let cached = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(path)
        .map(|entry| entry.layout.clone());
    cached.unwrap_or_else(|| load(path, 0.0))
}

fn store(path: &Path, layout: &SidebarLayout, write: bool) {
    if write {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(path, layout.to_text());
    }
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let entry = cache.entry(path.to_owned()).or_insert(Cached {
        layout: layout.clone(),
        checked: f64::NEG_INFINITY,
        stamp: None,
    });
    entry.layout = layout.clone();
    if write {
        entry.stamp = stamp(path);
    }
}

/// Where the shared sidebar file lives: `<config root>/_fleet/sidebar.toml`.
#[must_use]
pub fn sidebar_file() -> PathBuf {
    crate::app::prefs::config_dir(crate::design::theme::FLEET_APP).join("sidebar.toml")
}

/// What one frame of a sidebar answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidebarResponse<T> {
    /// The row chosen this frame, by click or by arrow key. It may be the row
    /// that is already selected; the app decides what that means.
    pub clicked: Option<T>,
    /// The mode after this frame.
    pub mode: SidebarMode,
}

/// The rows of a sidebar, filled by the app inside [`Sidebar::show`].
pub struct SidebarRows<'u, T> {
    ui: &'u mut egui::Ui,
    mode: SidebarMode,
    selected: T,
    clicked: Option<T>,
    rows: Vec<(T, egui::Response)>,
}

impl<T: Copy + PartialEq> SidebarRows<'_, T> {
    /// One place. Each row of a sidebar needs its own icon (debug builds check).
    /// Answers the row's response, for hover or a context menu; `None` while the
    /// sidebar is hidden and draws no rows.
    pub fn item(&mut self, value: T, label: &str, icon: Icon) -> Option<egui::Response> {
        if self.mode == SidebarMode::Hidden {
            return None;
        }
        let response = crate::components::nav_item_icon_collapsible_response(
            self.ui,
            label,
            Some(icon),
            self.selected == value,
            0.0,
            self.mode == SidebarMode::Icons,
        );
        if response.clicked() {
            self.clicked = Some(value);
        }
        self.rows.push((value, response.clone()));
        Some(response)
    }

    /// One of a list of like things (drives, documents), where an icon says
    /// what KIND a row is and may repeat, and `indent` (in points) nests a row
    /// under its parent. The distinct-icon rule of [`Self::item`] is for a
    /// rail of places, not for this.
    pub fn entry(
        &mut self,
        value: T,
        label: &str,
        icon: Icon,
        indent: f32,
    ) -> Option<egui::Response> {
        if self.mode == SidebarMode::Hidden {
            return None;
        }
        let icons = self.mode == SidebarMode::Icons;
        let response = super::row(
            self.ui,
            label,
            Some(icon),
            self.selected == value,
            if icons { 0.0 } else { indent },
            if icons {
                super::RowKind::CollapsedNav
            } else {
                super::RowKind::List
            },
        );
        if response.clicked() {
            self.clicked = Some(value);
        }
        self.rows.push((value, response.clone()));
        Some(response)
    }

    /// A quiet line where rows would be ("Reading devices…", "No devices
    /// match"). Shown with labels only.
    pub fn empty(&mut self, text: &str) {
        if self.mode != SidebarMode::Labels {
            return;
        }
        let pal = crate::design::palette::current();
        egui::Frame::NONE
            .inner_margin(egui::Margin::symmetric(12, 10))
            .show(self.ui, |ui| {
                ui.label(crate::design::typography::Token::Metadata.rich(text, pal));
            });
    }

    /// Up and Down (and Home, End) move between rows once one has keyboard
    /// focus, choosing the row they land on, as a list of tabs does.
    fn arrows(&mut self) {
        let Some(at) = self.rows.iter().position(|(_, r)| r.has_focus()) else {
            return;
        };
        let last = self.rows.len() - 1;
        let to = self.ui.input_mut(|input| {
            if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                Some((at + 1).min(last))
            } else if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                Some(at.saturating_sub(1))
            } else if input.consume_key(Modifiers::NONE, Key::Home) {
                Some(0)
            } else if input.consume_key(Modifiers::NONE, Key::End) {
                Some(last)
            } else {
                None
            }
        });
        if let Some(to) = to {
            let (value, response) = &self.rows[to];
            response.request_focus();
            self.clicked = Some(*value);
        }
    }
}

/// The standard app sidebar. `key` is the app's stable id (its `app_id`), and
/// names its mode in the shared file.
///
/// ```ignore
/// let nav = Sidebar::new("settings").show(ctx, self.page, |rows| {
///     rows.item(Page::Appearance, "Appearance", Icon::Paint);
///     rows.item(Page::Language, "Language", Icon::Tag);
/// });
/// if let Some(page) = nav.clicked {
///     self.page = page;
/// }
/// ```
pub struct Sidebar<'a> {
    key: &'a str,
    file: Option<PathBuf>,
}

impl<'a> Sidebar<'a> {
    #[must_use]
    pub fn new(key: &'a str) -> Self {
        Self { key, file: None }
    }

    /// Keep the layout in another file: for tests and previews, so they leave
    /// the person's own sidebar alone.
    #[must_use]
    pub fn file(mut self, path: impl Into<PathBuf>) -> Self {
        self.file = Some(path.into());
        self
    }

    /// The sidebar as a left panel of the whole context, as apps draw it.
    pub fn show<T: Copy + PartialEq>(
        self,
        ctx: &egui::Context,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> SidebarResponse<T> {
        let panel = self.panel(ctx);
        let mut body = None;
        panel.show(ctx, |ui| body = Some(self.body(ui, selected, rows)));
        body.expect("the panel always draws")
    }

    /// The sidebar as a left panel inside a `Ui` (a gallery preview, a pane).
    pub fn show_inside<T: Copy + PartialEq>(
        self,
        ui: &mut egui::Ui,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> SidebarResponse<T> {
        let panel = self.panel(ui.ctx());
        let mut body = None;
        panel.show_inside(ui, |ui| body = Some(self.body(ui, selected, rows)));
        body.expect("the panel always draws")
    }

    /// The mode this app's sidebar is in.
    #[must_use]
    pub fn mode(&self) -> SidebarMode {
        current(&self.path()).mode(self.key)
    }

    /// Hide the sidebar, or bring it back in the mode it had before. For an
    /// app's own command and shortcut (a View menu item, Ctrl+B), which is also
    /// the keyboard's way to it. Answers the new mode.
    pub fn toggle_hidden(&self) -> SidebarMode {
        let path = self.path();
        let mut layout = current(&path);
        let mode = if layout.mode(self.key) == SidebarMode::Hidden {
            shown_again(self.key)
        } else {
            SidebarMode::Hidden
        };
        change_mode(&path, &mut layout, self.key, mode);
        mode
    }

    fn id(&self) -> Id {
        Id::new(("kit.sidebar", self.key))
    }

    fn path(&self) -> PathBuf {
        self.file.clone().unwrap_or_else(sidebar_file)
    }

    fn panel(&self, ctx: &egui::Context) -> egui::SidePanel {
        let id = self.id();
        let now = ctx.input(|i| i.time);
        let layout = load(&self.path(), now);
        let drag: Option<SidebarDrag> = ctx.data(|d| d.get_temp(id.with("drag")));
        let (mode, width) = match drag {
            Some(drag) => (drag.mode, drag.width),
            None => (layout.mode(self.key), layout.width),
        };
        let target = panel_width(mode, width).round();
        // Only a change of mode seen happening eases: a snap during a drag, or
        // a choice from the menu. Everything else is shown at once: a pointer
        // resizing the edge, and above all a width changed while this sidebar
        // was out of sight (in another app). Coming back to an app must show it
        // at the width it now has, not stretch it there (owner, 2026-12-12).
        let pass = ctx.cumulative_pass_nr();
        let last: Option<(u64, SidebarMode)> = ctx.data(|d| d.get_temp(id.with("shown")));
        let ease = matches!(last, Some((at, was)) if at + 1 >= pass && was != mode);
        ctx.data_mut(|d| d.insert_temp(id.with("shown"), (pass, mode)));
        // With no ease, egui still answers the old value on the frame the target
        // changes; it is called anyway so a later ease starts from here.
        let eased =
            ctx.animate_value_with_time(id.with("width"), target, if ease { 0.12 } else { 0.0 });
        let shown = if ease { eased } else { target };
        let pal = crate::design::palette::current();
        egui::SidePanel::left(id)
            .resizable(false)
            .show_separator_line(false)
            .exact_width(shown)
            .frame(egui::Frame::NONE.fill(pal.bg))
    }

    fn body<T: Copy + PartialEq>(
        &self,
        ui: &mut egui::Ui,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> SidebarResponse<T> {
        let id = self.id();
        let path = self.path();
        let now = ui.input(|i| i.time);
        let mut layout = load(&path, now);
        let drag: Option<SidebarDrag> = ui.data(|d| d.get_temp(id.with("drag")));
        let mode = drag.map_or(layout.mode(self.key), |d| d.mode);
        let rect = ui.max_rect();
        let pal = crate::design::palette::current();

        // The empty part of the rail also opens the mode menu; registered
        // first, so rows and the edge sit above it.
        let background = ui.interact(rect, id.with("background"), Sense::CLICK);

        let mut clicked = None;
        if mode != SidebarMode::Hidden {
            // A thin bar that floats over the rows and shows on hover, not a
            // solid track that narrows every row and clips its label.
            ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
            clicked = egui::ScrollArea::vertical()
                .id_salt(id.with("scroll"))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let mut list = SidebarRows {
                        ui,
                        mode,
                        selected,
                        clicked: None,
                        rows: Vec::new(),
                    };
                    rows(&mut list);
                    list.arrows();
                    list.clicked
                })
                .inner;
        }

        // The divider, and the edge to grab.
        let edge = Rect::from_min_max(Pos2::new(rect.right() - HANDLE, rect.top()), rect.max);
        let handle = ui.interact(edge, id.with("edge"), Sense::CLICK | Sense::DRAG);
        let hot = handle.hovered() || handle.dragged();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let line = if hot { pal.accent } else { pal.edge };
        ui.painter().line_segment(
            [
                Pos2::new(rect.right() - 0.5, rect.top()),
                Pos2::new(rect.right() - 0.5, rect.bottom()),
            ],
            Stroke::new(if hot { 2.0 } else { 1.0 }, line),
        );
        crate::components::a11y_label(&handle, "Resize sidebar");
        let handle = if mode == SidebarMode::Hidden {
            crate::components::tooltip(handle, "Drag or double-click to show the sidebar")
        } else {
            handle
        };

        let mut mode_after = mode;
        if handle.drag_started() {
            let mut drag = SidebarDrag::start(mode, layout.width);
            if let Some(x) = handle.interact_pointer_pos() {
                drag.to(x.x - rect.left());
            }
            ui.data_mut(|d| d.insert_temp(id.with("drag"), drag));
        } else if handle.dragged() {
            if let (Some(mut drag), Some(x)) = (drag, handle.interact_pointer_pos()) {
                drag.to(x.x - rect.left());
                mode_after = drag.mode;
                ui.data_mut(|d| d.insert_temp(id.with("drag"), drag));
            }
        }
        if handle.drag_stopped() {
            if let Some(drag) = ui.data_mut(|d| d.remove_temp::<SidebarDrag>(id.with("drag"))) {
                mode_after = drag.mode;
                layout.width = drag.width;
                change_mode(&path, &mut layout, self.key, drag.mode);
            }
        }
        if mode == SidebarMode::Hidden && handle.double_clicked() {
            mode_after = shown_again(self.key);
            change_mode(&path, &mut layout, self.key, mode_after);
        }
        let items: Vec<Item<'_>> = SidebarMode::ALL
            .into_iter()
            .map(|m| Item::Toggle {
                id: m.menu_id(),
                label: m.menu_label(),
                on: m == mode,
            })
            .collect();
        let chosen = menu::context(&handle, &items).or_else(|| menu::context(&background, &items));
        if let Some(chosen) = chosen {
            if let Some(m) = SidebarMode::ALL.into_iter().find(|m| m.menu_id() == chosen) {
                mode_after = m;
                change_mode(&path, &mut layout, self.key, m);
            }
        }
        SidebarResponse {
            clicked,
            mode: mode_after,
        }
    }
}

#[cfg(test)]
mod tests;
