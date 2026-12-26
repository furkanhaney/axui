//! Vector icon drawing for the dock + the Turing brand mark, recreated from the
//! monochrome SVGs in boxtest.html using egui's painter (so they scale crisply on
//! the 4K display without any raster assets).

#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

mod drawing;
#[cfg(all(test, feature = "egui"))]
pub(crate) use drawing::cubic;
pub use drawing::{trace, trace_mark, Pen};

include!("catalog.rs");

/// The no-icons switch (Developer plugin): when armed, [`draw_icon`] paints nothing and
/// every caller keeps its allocated rect. One of the mechanical strip switches — text,
/// numbers, icons, thumbnails — each removing exactly one channel so you can see what the
/// layout still says without it. A button that becomes an empty square when its glyph goes
/// is a button whose meaning lived entirely in the glyph.
///
/// Mirrored once per frame by the app shell, like the theme. `Relaxed` suffices: no
/// cross-thread ordering to protect, and the worst staleness is one frame.
static NO_ICONS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Arm or disarm the no-icons switch. Called by the app shell once per frame, never by
/// components.
pub fn set_no_icons(on: bool) {
    NO_ICONS.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the no-icons switch is armed.
pub fn no_icons() -> bool {
    NO_ICONS.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
