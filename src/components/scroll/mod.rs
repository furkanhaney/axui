//! Scroll areas with explicit, persistent controls.
//!
//! A scrollbar is absent when the content fits. When it does not, it is a 20 pt
//! rail with four 20 pt end controls: jump to the beginning, step backward,
//! step forward, and jump to the end. The thumb remains draggable and the
//! content keeps egui's wheel, keyboard, and touch-drag behaviour.
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// Width of every visible Rasat scrollbar and size of each end control.
pub const BAR_WIDTH: f32 = 20.0;

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
