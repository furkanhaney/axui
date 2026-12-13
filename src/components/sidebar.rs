//! The one app sidebar: a left rail of places (pages) that an app owns.
//!
//! Before this, about twenty apps each wrapped the shared nav rows in their own
//! `egui::SidePanel`, so widths, fills, top gaps and scrolling all drifted, and
//! none of them could collapse. The rows were shared; the container was not.
//!
//! A sidebar is a [`Pane`] of the "sidebar" role with one step of its own:
//! icons only, between open and hidden. Dragging the right edge changes the
//! width; past the narrowest width it snaps to icons, further to hidden, and
//! back out again. The width is shared by every app's sidebar, the mode is each
//! app's own; see [`crate::components::pane`] for where both are kept.
//! Right-clicking the edge, the strip or the empty part of the rail offers the
//! modes; double-clicking the hidden strip brings the sidebar back.

use std::path::PathBuf;

use egui::{Key, Modifiers, Sense};

use crate::components::pane::{Pane, PaneMode, PaneSpec, Side};
use crate::design::icons::Icon;

/// How a sidebar shows its rows: open (icons and labels), icons only, or hidden.
pub type SidebarMode = PaneMode;

/// The sidebar role.
pub const SIDEBAR: PaneSpec = PaneSpec {
    role: "sidebar",
    side: Side::Left,
    default_width: DEFAULT_WIDTH,
    min_width: MIN_WIDTH,
    max_width: MAX_WIDTH,
    icons_width: Some(ICONS_WIDTH),
    open_label: "Icons and Labels",
    hide_label: "Hide Sidebar",
};

/// The open width when nothing has been saved.
pub const DEFAULT_WIDTH: f32 = 220.0;
/// The narrowest and widest an open sidebar may be.
pub const MIN_WIDTH: f32 = 160.0;
pub const MAX_WIDTH: f32 = 360.0;
/// Icons mode is not resizable.
pub const ICONS_WIDTH: f32 = 56.0;
/// The hidden strip, wide enough to grab.
pub const HIDDEN_WIDTH: f32 = crate::components::pane::HIDDEN_WIDTH;

/// Where the shared sidebar file lives: `<config root>/_fleet/sidebar.toml`.
#[must_use]
pub fn sidebar_file() -> PathBuf {
    SIDEBAR.file()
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
        if self.mode != SidebarMode::Open {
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
        let shown = self
            .pane()
            .show(ctx, |ui, mode| self.contents(ui, mode, selected, rows));
        self.answer(shown)
    }

    /// The sidebar as a left panel inside a `Ui` (a gallery preview).
    pub fn show_inside<T: Copy + PartialEq>(
        self,
        ui: &mut egui::Ui,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> SidebarResponse<T> {
        let shown = self
            .pane()
            .show_inside(ui, |ui, mode| self.contents(ui, mode, selected, rows));
        self.answer(shown)
    }

    /// The mode this app's sidebar is in.
    #[must_use]
    pub fn mode(&self) -> SidebarMode {
        self.pane().mode()
    }

    /// Hide the sidebar, or bring it back in the mode it had before. For an
    /// app's own command and shortcut (a View menu item, Ctrl+B), which is also
    /// the keyboard's way to it. Answers the new mode.
    pub fn toggle_hidden(&self) -> SidebarMode {
        self.pane().toggle_hidden()
    }

    fn pane(&self) -> Pane<'_> {
        Pane::new(&SIDEBAR, self.key).file_option(self.file.clone())
    }

    fn answer<T>(
        &self,
        shown: crate::components::pane::PaneShown<(Option<T>, Option<SidebarMode>)>,
    ) -> SidebarResponse<T> {
        let (clicked, chosen) = shown.inner.unwrap_or((None, None));
        SidebarResponse {
            clicked,
            mode: chosen.unwrap_or(shown.mode),
        }
    }

    /// The rows, and the empty part of the rail, which also offers the modes.
    fn contents<T: Copy + PartialEq>(
        &self,
        ui: &mut egui::Ui,
        mode: SidebarMode,
        selected: T,
        rows: impl FnOnce(&mut SidebarRows<'_, T>),
    ) -> (Option<T>, Option<SidebarMode>) {
        // Registered first, so the rows and the edge sit above it.
        let background = ui.interact(
            ui.max_rect(),
            egui::Id::new(("kit.sidebar.background", self.key)),
            Sense::CLICK,
        );
        // A thin bar that floats over the rows and shows on hover, not a solid
        // track that narrows every row and clips its label.
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::floating();
        let clicked = egui::ScrollArea::vertical()
            .id_salt(("kit.sidebar.scroll", self.key))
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
        (clicked, self.pane().offer_modes(&background))
    }
}

#[cfg(test)]
mod tests;
