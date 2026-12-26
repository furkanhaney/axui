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
//! modes; clicking the hidden strip brings the sidebar back.

use std::path::PathBuf;

use crate::components::pane::{Pane, PaneMode, PaneSpec, Side};
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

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
}

#[cfg(all(test, feature = "egui"))]
mod tests;
