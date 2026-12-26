//! Pointer-faithful boundaries for columns and split panes.
//!
//! A splitter is a boundary, not a pair of independently resizing regions. While the primary
//! pointer is held, the boundary's displacement equals the pointer's displacement exactly,
//! subject only to the caller's declared limits. The one-point visible rule has a wider hit
//! corridor, but no animation or hidden detent can alter its geometry.

#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The direction in which the boundary moves.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SplitterAxis {
    /// Move on x; paint a vertical boundary.
    Horizontal,
    /// Move on y; paint a horizontal boundary.
    Vertical,
}

/// The full pointer target around a one-point splitter rule.
pub const SPLITTER_HIT_WIDTH: f32 = 12.0;

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
