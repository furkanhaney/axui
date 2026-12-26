//! Nonmodal feedback over a page or pane: bounded, dismissible notification stacks.
//!
//! The app owns the queue and expiry clock. This component owns placement, styling,
//! wrapping, scrolling and the repaint deadline. It never dims the page, takes focus,
//! consumes Escape, or treats an outside click as dismissal.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

#[derive(Clone, Copy, Debug)]
pub enum Corner {
    TopRight,
    BottomRight,
}

/// Caller-localized visible and accessible wording; the component has no language policy.
#[derive(Clone, Copy)]
pub struct Labels<'a> {
    pub dismiss: crate::components::labels::Secondary<'a>,
    pub error: &'a str,
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
