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

use std::path::PathBuf;

#[cfg(feature = "egui")]
mod drawn;

mod layout;
#[cfg(all(test, feature = "egui"))]
pub(crate) use layout::store;
#[cfg(feature = "own-backend")]
pub(crate) use layout::toggle_hidden;
pub(crate) use layout::{change_mode, current, load, shown_again, HANDLE};
pub use layout::{PaneDrag, PaneLayout, PaneMode, PaneSpec, Side, HIDDEN_WIDTH};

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

    /// The mode this app's pane is in.
    #[must_use]
    pub fn mode(&self) -> PaneMode {
        current(self.spec, &self.path()).mode(self.key)
    }

    /// Hide the pane, or bring it back in the mode it had before. For an app's
    /// own command and shortcut (a View menu item, Ctrl+B), which is also the
    /// keyboard's way to it. Answers the new mode.
    pub fn toggle_hidden(&self) -> PaneMode {
        layout::toggle_hidden(self.spec, &self.path(), self.key)
    }

    fn path(&self) -> PathBuf {
        self.file.clone().unwrap_or_else(|| self.spec.file())
    }
}

#[cfg(all(test, feature = "egui"))]
mod tests;
