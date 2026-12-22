//! A side pane: a panel on the left or right edge that can be resized by
//! dragging its edge and collapsed to a thin strip. It knows nothing about what
//! it holds. [`Sidebar`](crate::components::Sidebar) and the Explorer are panes
//! with content; a details pane is one with anything in it.
//!
//! Dragging the edge resizes within the role's range. Past the narrowest width
//! it snaps shut to a strip (a sidebar first snaps to icons only), and dragging
//! back out reopens it. Right-clicking the edge or strip offers the modes;
//! the strip shows an arrow, and clicking it reopens the pane; an app can bind a command to
//! [`Pane::toggle_hidden`].
//!
//! What is remembered (owner, 2026-12-12):
//! - The **width** belongs to the role ("sidebar", "explorer") and is shared by
//!   every app: dragging it says the role is too wide or narrow in general.
//! - The **mode** belongs to each app: hiding one app's pane is about that app.
//!
//! Each role keeps both in `<config root>/_fleet/<role>.toml`, written only when
//! a drag ends or a mode is chosen.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use egui::{Id, Pos2, Rect, Sense, Stroke};

use crate::components::menu::{self, Item};

/// Which edge a pane stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// What a role is: its name, edge and widths. The width a person drags is
/// shared by every pane of the same role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneSpec {
    /// Names the role's file and appears in its labels ("Resize sidebar").
    pub role: &'static str,
    pub side: Side,
    pub default_width: f32,
    pub min_width: f32,
    pub max_width: f32,
    /// The icons-only step between open and hidden; `None` for a pane whose
    /// contents mean nothing as a column of icons (an explorer).
    pub icons_width: Option<f32>,
    /// The menu's words for the open mode ("Icons and Labels", "Show Explorer").
    pub open_label: &'static str,
    /// The menu's words for the hidden mode ("Hide Sidebar").
    pub hide_label: &'static str,
}

/// How a pane is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaneMode {
    /// Open at the role's shared width.
    #[default]
    Open,
    /// Icons only, for a role that has that step.
    Icons,
    /// A thin strip, to be dragged or double-clicked back open.
    Hidden,
}

impl PaneMode {
    pub const ALL: [Self; 3] = [Self::Open, Self::Icons, Self::Hidden];

    /// The word stored in the role's file.
    #[must_use]
    pub const fn value(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Icons => "icons",
            Self::Hidden => "hidden",
        }
    }

    /// The inverse. "labels" is what a sidebar's open mode was first stored as.
    #[must_use]
    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "labels" => Some(Self::Open),
            _ => Self::ALL.into_iter().find(|mode| mode.value() == value),
        }
    }

    pub(crate) const fn menu_id(self) -> &'static str {
        match self {
            Self::Open => "kit.pane.open",
            Self::Icons => "kit.pane.icons",
            Self::Hidden => "kit.pane.hidden",
        }
    }
}

/// The hidden strip: wide enough to see and grab, with an arrow saying it opens.
pub const HIDDEN_WIDTH: f32 = 14.0;
/// The grab zone along the inner edge, inside the panel.
pub(crate) const HANDLE: f32 = 6.0;
// Snap points from icons to hidden and back. Each pair leaves a gap, so an
// edge held near one does not flicker between two modes.
const ICONS_TO_HIDDEN: f32 = 20.0;
const HIDDEN_TO_ICONS: f32 = 40.0;

impl PaneSpec {
    /// Below this, an open pane snaps to its next step.
    fn close_below(&self) -> f32 {
        self.min_width - 40.0
    }

    /// Above this, a pane opens again.
    fn open_above(&self) -> f32 {
        self.min_width - 20.0
    }

    pub(crate) fn modes(&self) -> Vec<PaneMode> {
        PaneMode::ALL
            .into_iter()
            .filter(|m| *m != PaneMode::Icons || self.icons_width.is_some())
            .collect()
    }

    pub(crate) fn label(&self, mode: PaneMode) -> &'static str {
        match mode {
            PaneMode::Open => self.open_label,
            PaneMode::Icons => "Icons Only",
            PaneMode::Hidden => self.hide_label,
        }
    }

    pub(crate) fn panel_width(&self, mode: PaneMode, width: f32) -> f32 {
        match mode {
            PaneMode::Open => width,
            PaneMode::Icons => self.icons_width.unwrap_or(width),
            PaneMode::Hidden => HIDDEN_WIDTH,
        }
    }

    /// Where the role's file lives: `<config root>/_fleet/<role>.toml`.
    #[must_use]
    pub fn file(&self) -> PathBuf {
        crate::app::prefs::config_dir(crate::design::theme::FLEET_APP)
            .join(format!("{}.toml", self.role))
    }
}

/// What a role's file holds: the shared width, and each app's mode.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneLayout {
    pub width: f32,
    modes: BTreeMap<String, PaneMode>,
}

impl PaneLayout {
    /// A fresh layout at the role's default width.
    #[must_use]
    pub fn new(spec: &PaneSpec) -> Self {
        Self {
            width: spec.default_width,
            modes: BTreeMap::new(),
        }
    }

    /// The mode an app chose; open until it chooses.
    #[must_use]
    pub fn mode(&self, key: &str) -> PaneMode {
        self.modes.get(key).copied().unwrap_or_default()
    }

    pub fn set_mode(&mut self, key: &str, mode: PaneMode) {
        self.modes.insert(key.to_owned(), mode);
    }

    /// Read the file's text. Anything not understood is skipped, and a width
    /// out of range is clamped, so a hand-edited file cannot break a pane.
    #[must_use]
    pub fn parse(spec: &PaneSpec, text: &str) -> Self {
        let mut layout = Self::new(spec);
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
                if let Some(mode) = PaneMode::from_value(value.trim_matches('"')) {
                    layout.modes.insert(key.to_owned(), mode);
                }
            } else if key == "width" {
                if let Ok(width) = value.parse::<f32>() {
                    if width.is_finite() {
                        layout.width = width.clamp(spec.min_width, spec.max_width);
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
/// edge (`desired`, measured from the pane's outer edge), and what mode and
/// shared width that gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneDrag {
    spec: PaneSpec,
    pub mode: PaneMode,
    pub width: f32,
    /// Whether the edge follows the pointer. Reopening, a pane opens at the
    /// shared width and holds there until the pointer reaches it, so the shared
    /// width only changes when the person is actually resizing.
    tracking: bool,
    /// The shared width before the drag. A drag that snaps a pane shut puts it
    /// back: closing one app's pane must not narrow every other app's.
    before: f32,
}

impl PaneDrag {
    #[must_use]
    pub fn start(spec: &PaneSpec, mode: PaneMode, width: f32) -> Self {
        Self {
            spec: *spec,
            mode,
            width,
            tracking: mode == PaneMode::Open,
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
        let spec = self.spec;
        let shut = if spec.icons_width.is_some() {
            PaneMode::Icons
        } else {
            PaneMode::Hidden
        };
        match self.mode {
            PaneMode::Open => {
                if desired < spec.close_below() {
                    self.mode = shut;
                    self.tracking = false;
                    self.width = self.before;
                } else if self.tracking || desired >= self.width {
                    self.tracking = true;
                    self.width = desired.clamp(spec.min_width, spec.max_width);
                }
            }
            PaneMode::Icons => {
                if desired < ICONS_TO_HIDDEN {
                    self.mode = PaneMode::Hidden;
                } else if desired > spec.open_above() {
                    self.mode = PaneMode::Open;
                    self.tracking = false;
                }
            }
            PaneMode::Hidden => {
                if spec.icons_width.is_some() {
                    if desired > HIDDEN_TO_ICONS {
                        self.mode = PaneMode::Icons;
                    }
                } else if desired > spec.open_above() {
                    self.mode = PaneMode::Open;
                    self.tracking = false;
                }
            }
        }
    }

    /// How wide the panel is right now.
    #[must_use]
    pub fn panel_width(&self) -> f32 {
        self.spec.panel_width(self.mode, self.width)
    }
}

/// A file, read at most once a second per path. Inside Mosaic every app shares
/// this cache, so a drag in one app shows in the next one opened.
struct Cached {
    layout: PaneLayout,
    checked: f64,
    stamp: Option<std::time::SystemTime>,
}

static CACHE: Mutex<BTreeMap<PathBuf, Cached>> = Mutex::new(BTreeMap::new());

fn stamp(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn read(spec: &PaneSpec, path: &Path) -> (PaneLayout, Option<std::time::SystemTime>) {
    let layout = std::fs::read_to_string(path)
        .map(|text| PaneLayout::parse(spec, &text))
        .unwrap_or_else(|_| PaneLayout::new(spec));
    (layout, stamp(path))
}

pub(crate) fn load(spec: &PaneSpec, path: &Path, now: f64) -> PaneLayout {
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    match cache.get_mut(path) {
        Some(entry) => {
            if now - entry.checked >= 1.0 || now < entry.checked {
                entry.checked = now;
                if stamp(path) != entry.stamp {
                    let (layout, stamp) = read(spec, path);
                    entry.layout = layout;
                    entry.stamp = stamp;
                }
            }
            entry.layout.clone()
        }
        None => {
            let (layout, stamp) = read(spec, path);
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

/// The layout as last read, without waiting for the once-a-second check.
pub(crate) fn current(spec: &PaneSpec, path: &Path) -> PaneLayout {
    let cached = CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(path)
        .map(|entry| entry.layout.clone());
    cached.unwrap_or_else(|| load(spec, path, 0.0))
}

pub(crate) fn store(path: &Path, layout: &PaneLayout, write: bool) {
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

/// What each pane showed before it was hidden, so reopening returns to icons
/// when it was icons. Kept for the run only.
static BEFORE_HIDDEN: Mutex<BTreeMap<(PathBuf, String), PaneMode>> = Mutex::new(BTreeMap::new());

/// Change one app's mode and save it, remembering what a hidden pane was.
pub(crate) fn change_mode(path: &Path, layout: &mut PaneLayout, key: &str, mode: PaneMode) {
    let was = layout.mode(key);
    if mode == PaneMode::Hidden && was != PaneMode::Hidden {
        BEFORE_HIDDEN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert((path.to_owned(), key.to_owned()), was);
    }
    layout.set_mode(key, mode);
    store(path, layout, true);
}

pub(crate) fn shown_again(path: &Path, key: &str) -> PaneMode {
    BEFORE_HIDDEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&(path.to_owned(), key.to_owned()))
        .copied()
        .unwrap_or(PaneMode::Open)
}

/// What one frame of a pane answers.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneShown<R> {
    /// What the contents answered; `None` while hidden, when they are not drawn.
    pub inner: Option<R>,
    /// The mode after this frame.
    pub mode: PaneMode,
}

/// A side pane of one role, for one app (`key`, its `app_id`).
pub struct Pane<'a> {
    spec: &'a PaneSpec,
    key: &'a str,
    file: Option<PathBuf>,
}

impl<'a> Pane<'a> {
    #[must_use]
    pub fn new(spec: &'a PaneSpec, key: &'a str) -> Self {
        Self {
            spec,
            key,
            file: None,
        }
    }

    /// Keep the layout in another file: for tests and previews, so they leave
    /// the person's own panes alone.
    #[must_use]
    pub fn file(mut self, path: impl Into<PathBuf>) -> Self {
        self.file = Some(path.into());
        self
    }

    pub(crate) fn file_option(mut self, path: Option<PathBuf>) -> Self {
        self.file = path;
        self
    }

    /// The pane as a panel of the whole context, as apps draw it. The contents
    /// are drawn unless the pane is hidden, and are told the mode.
    pub fn show<R>(
        self,
        ctx: &egui::Context,
        contents: impl FnOnce(&mut egui::Ui, PaneMode) -> R,
    ) -> PaneShown<R> {
        let panel = self.panel(ctx);
        panel.show(ctx, |ui| self.body(ui, contents)).inner
    }

    /// The pane as a panel inside a `Ui` (a gallery preview).
    pub fn show_inside<R>(
        self,
        ui: &mut egui::Ui,
        contents: impl FnOnce(&mut egui::Ui, PaneMode) -> R,
    ) -> PaneShown<R> {
        let panel = self.panel(ui.ctx());
        panel.show_inside(ui, |ui| self.body(ui, contents)).inner
    }

    /// The mode this app's pane is in.
    #[must_use]
    pub fn mode(&self) -> PaneMode {
        current(self.spec, &self.path()).mode(self.key)
    }

    /// Hide the pane, or bring it back in the mode it had before. For an app's
    /// own command and shortcut (a View menu item, Ctrl+B), which is also the
    /// keyboard's way to it. Answers the new mode.
    pub fn toggle_hidden(&self) -> PaneMode {
        let path = self.path();
        let mut layout = current(self.spec, &path);
        let mode = if layout.mode(self.key) == PaneMode::Hidden {
            shown_again(&path, self.key)
        } else {
            PaneMode::Hidden
        };
        change_mode(&path, &mut layout, self.key, mode);
        mode
    }

    /// Offer the role's modes as a right-click menu on `response` (the pane
    /// offers it on its own edge and strip). Answers the mode chosen, if any.
    pub fn offer_modes(&self, response: &egui::Response) -> Option<PaneMode> {
        let path = self.path();
        let mut layout = current(self.spec, &path);
        let now = layout.mode(self.key);
        let modes = self.spec.modes();
        let items: Vec<Item<'_>> = modes
            .iter()
            .map(|m| Item::Toggle {
                id: m.menu_id(),
                label: self.spec.label(*m),
                on: *m == now,
            })
            .collect();
        let chosen = menu::context(response, &items)?;
        let mode = modes.into_iter().find(|m| m.menu_id() == chosen)?;
        change_mode(&path, &mut layout, self.key, mode);
        Some(mode)
    }

    fn id(&self) -> Id {
        Id::new(("kit.pane", self.spec.role, self.key))
    }

    fn path(&self) -> PathBuf {
        self.file.clone().unwrap_or_else(|| self.spec.file())
    }

    fn panel(&self, ctx: &egui::Context) -> egui::SidePanel {
        let id = self.id();
        let layout = load(self.spec, &self.path(), ctx.input(|i| i.time));
        let drag: Option<PaneDrag> = ctx.data(|d| d.get_temp(id.with("drag")));
        let (mode, width) = match drag {
            Some(drag) => (drag.mode, drag.width),
            None => (layout.mode(self.key), layout.width),
        };
        let target = self.spec.panel_width(mode, width).round();
        // Only a change of mode seen happening eases: a snap during a drag, or
        // a choice from the menu. Everything else is shown at once: a pointer
        // resizing the edge, and above all a width changed while this pane was
        // out of sight (in another app). Coming back to an app must show it at
        // the width it now has, not stretch it there (owner, 2026-12-12).
        let pass = ctx.cumulative_pass_nr();
        let last: Option<(u64, PaneMode)> = ctx.data(|d| d.get_temp(id.with("shown")));
        let ease = matches!(last, Some((at, was)) if at + 1 >= pass && was != mode);
        ctx.data_mut(|d| d.insert_temp(id.with("shown"), (pass, mode)));
        // With no ease, egui still answers the old value on the frame the target
        // changes; it is called anyway so a later ease starts from here.
        let eased =
            ctx.animate_value_with_time(id.with("width"), target, if ease { 0.12 } else { 0.0 });
        let shown = if ease { eased } else { target };
        let pal = crate::design::palette::current();
        let panel = match self.spec.side {
            Side::Left => egui::SidePanel::left(id),
            Side::Right => egui::SidePanel::right(id),
        };
        panel
            .resizable(false)
            .show_separator_line(false)
            .exact_width(shown)
            .frame(egui::Frame::NONE.fill(pal.bg))
    }

    fn body<R>(
        &self,
        ui: &mut egui::Ui,
        contents: impl FnOnce(&mut egui::Ui, PaneMode) -> R,
    ) -> PaneShown<R> {
        let id = self.id();
        let path = self.path();
        let mut layout = load(self.spec, &path, ui.input(|i| i.time));
        let drag: Option<PaneDrag> = ui.data(|d| d.get_temp(id.with("drag")));
        let mode = drag.map_or(layout.mode(self.key), |d| d.mode);
        let rect = ui.max_rect();
        let pal = crate::design::palette::current();

        let inner = (mode != PaneMode::Hidden).then(|| contents(ui, mode));

        // The divider, and the edge to grab: the inner edge, toward the content.
        let (edge_x, grab) = match self.spec.side {
            Side::Left => (
                rect.right(),
                Rect::from_min_max(Pos2::new(rect.right() - HANDLE, rect.top()), rect.max),
            ),
            Side::Right => (
                rect.left(),
                Rect::from_min_max(rect.min, Pos2::new(rect.left() + HANDLE, rect.bottom())),
            ),
        };
        // Hidden, the whole strip is the handle.
        let grab = if mode == PaneMode::Hidden { rect } else { grab };
        let handle = ui.interact(grab, id.with("edge"), Sense::CLICK | Sense::DRAG);
        let hot = handle.hovered() || handle.dragged();
        if hot {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        let line_x = match self.spec.side {
            Side::Left => edge_x - 0.5,
            Side::Right => edge_x + 0.5,
        };
        ui.painter().line_segment(
            [
                Pos2::new(line_x, rect.top()),
                Pos2::new(line_x, rect.bottom()),
            ],
            Stroke::new(
                if hot { 2.0 } else { 1.0 },
                if hot { pal.accent } else { pal.edge },
            ),
        );
        if mode == PaneMode::Hidden && !crate::design::icons::no_icons() {
            // An arrow pointing the way the pane comes out.
            let c = rect.center();
            let s = 3.5;
            let toward = match self.spec.side {
                Side::Left => 1.0,
                Side::Right => -1.0,
            };
            let tip = c + egui::vec2(toward * s / 2.0, 0.0);
            let back = c - egui::vec2(toward * s / 2.0, 0.0);
            ui.painter().add(egui::Shape::line(
                vec![back + egui::vec2(0.0, -s), tip, back + egui::vec2(0.0, s)],
                Stroke::new(1.5, if hot { pal.accent } else { pal.fg_dim }),
            ));
        }
        crate::components::a11y_label(&handle, &format!("Resize {}", self.spec.role));
        let handle = if mode == PaneMode::Hidden {
            crate::components::tooltip(
                handle,
                &format!("Click or drag to show the {}", self.spec.role),
            )
        } else {
            handle
        };

        // Where the pointer wants the edge, measured from the outer edge.
        let desired = |pos: Pos2| match self.spec.side {
            Side::Left => pos.x - rect.left(),
            Side::Right => rect.right() - pos.x,
        };
        let mut mode_after = mode;
        if handle.drag_started() {
            let mut drag = PaneDrag::start(self.spec, mode, layout.width);
            if let Some(pos) = handle.interact_pointer_pos() {
                drag.to(desired(pos));
            }
            ui.data_mut(|d| d.insert_temp(id.with("drag"), drag));
        } else if handle.dragged() {
            if let (Some(mut drag), Some(pos)) = (drag, handle.interact_pointer_pos()) {
                drag.to(desired(pos));
                mode_after = drag.mode;
                ui.data_mut(|d| d.insert_temp(id.with("drag"), drag));
            }
        }
        if handle.drag_stopped() {
            if let Some(drag) = drag {
                ui.data_mut(|d| d.remove::<PaneDrag>(id.with("drag")));
                mode_after = drag.mode;
                layout.width = drag.width;
                change_mode(&path, &mut layout, self.key, drag.mode);
            }
        }
        if mode == PaneMode::Hidden && handle.clicked() {
            mode_after = shown_again(&path, self.key);
            change_mode(&path, &mut layout, self.key, mode_after);
        }
        if let Some(chosen) = self.offer_modes(&handle) {
            mode_after = chosen;
        }
        PaneShown {
            inner,
            mode: mode_after,
        }
    }
}

#[cfg(test)]
mod tests;
