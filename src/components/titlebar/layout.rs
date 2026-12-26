//! Shared layout controls: the host owns panel contents and persistence.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub(super) use drawn::{show, WIDTH};

/// Visibility of the three app-owned layout regions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutState {
    pub left_sidebar: bool,
    pub bottom_panel: bool,
    pub right_sidebar: bool,
}
