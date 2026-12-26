//! Settings-page components ported from the web design mock (`web/studio.html` /
//! `web/styles/studio.css`, the `settings` tab): section cards (`.panel`/`.sec-head`), the
//! theme segmented control (`.seg`), and the canvas-defaults toggle chips (`.togglegrid .tg`).
//!
//! Kept in its own file (not `kit.rs`) because another lane owns `kit.rs`/`controls.rs` while
//! this ships — see the settings-parity work item. Wired in with one `pub mod settings_kit;`
//! line in `lib.rs`.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// [`seg_pick`]'s fixed row height — public so a caller wrapping it in a fixed-height lane
/// (`kit::control_row`, `PanelBudget` rows) can size that lane from the same constant instead
/// of a copied magic number that can silently drift out of sync.
pub const SEG_PICK_HEIGHT: f32 = crate::design::geometry::Height::Control.pt();

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;

/// One settings line's height, without a hint under its label.
pub const LINE_H: f32 = 40.0;
/// How many rows its words may take before they are cut. A line grows with them.
pub(crate) const LINE_ROWS: usize = 6;
/// Room kept above and below words that take more rows than usual, together.
pub(crate) const LINE_PAD: f32 = 8.0;
