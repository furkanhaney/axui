//! The product-owned title bar — one strip for every kit app that turns system decorations
//! off (Wayland's fallback frame is a blank slab): it takes over window drag,
//! double-click-to-maximize, and the three window controls, and it names the window.
//!
//! Extracted from Text's copy (the smallest of four: text, melody, system-monitor, files —
//! step 3 of the roof's unification plan) and reproduces it to the pixel on the kit's theme.
//! What the other three added is expressed as slot CONTENT, never as an option on the bar:
//! text's dirty dot is `dirty`, a sibling's own glyph is
//! [`Mark::Icon`] or [`Mark::Custom`], files' lab flask and page tabs are a [`trailing`]
//! slot with a declared width, and tabs beside the title go in `leading`.
//!
//! The bar is CLAMPED to its own width. Everything left of the window controls lays out
//! left to right from the wordmark, and a menu row neither wraps nor clips, so at phone
//! width Files and the Store were both photographed with File/View/Help running under the
//! window controls. The menus collapse instead ([`crate::components::menu::bar`], and
//! [`crate::components::menu::width_in`] for what the slots after them lay out from).
//!
//! Every viewport command the four copies sent is still sent here — the bar acts, then
//! reports which control was hit in [`TitlebarResponse`] so an app can also react (a close
//! guard, a settle-before-minimize). Geometry lives in the named constants below; ink comes
//! from the palette; type from the tokens. No consumer writes a literal.
//!
//! [`trailing`]: Titlebar::trailing
use crate::design::icons::Icon;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

mod layout;
pub use layout::LayoutState;

/// The bar's height. Apps that size a window or a harness shot against the chrome read
/// this rather than restating it.
pub const HEIGHT: f32 = 32.0;
/// Width of one window control (minimize, maximize-restore, close); three sit flush right.
pub const WINDOW_CONTROL_W: f32 = 36.0;
/// Width of the three window controls together — the right edge of everything else.
#[cfg(not(target_arch = "wasm32"))]
pub const WINDOW_CONTROLS_W: f32 = WINDOW_CONTROL_W * 3.0;
/// In a browser there is no window to minimize or maximize: one control, Close, which
/// leaves the app for the page above it (`../`, the family's home). Same right edge rule.
#[cfg(target_arch = "wasm32")]
pub const WINDOW_CONTROLS_W: f32 = WINDOW_CONTROL_W;

/// What sits in the mark square at the left of the bar.
#[derive(Default)]
pub enum Mark<'a> {
    /// The Rasat observation mark — the family default, painted by [`draw_rasat_mark`].
    #[default]
    Rasat,
    /// One of the kit's icons in the accent (Text's type-tool "T", Melody's audio glyph).
    Icon(Icon),
    /// An app's own drawing, handed the mark's rect and the live palette (Files' folder).
    #[cfg(feature = "egui")]
    Custom(&'a dyn Fn(&egui::Painter, egui::Rect, &crate::design::palette::Palette)),
    /// Never made: without egui nothing here borrows from the app.
    #[cfg(not(feature = "egui"))]
    #[doc(hidden)]
    Borrowed(std::convert::Infallible, std::marker::PhantomData<&'a ()>),
    /// The same for an app that does not name the toolkit.
    Drawn(fn(&mut dyn crate::surface::Canvas, crate::surface::Rect)),
}

/// An app-owned search field carried by the shared title bar. The value is owned
/// for one frame so the runner can gather it through [`crate::app::runtime::KitApp`]
/// without holding an immutable borrow of the app while delivering edits back.
pub struct Search<'a> {
    pub value: String,
    pub a11y: &'a str,
    /// Request keyboard focus on the next false-to-true edge (for example after Ctrl+F).
    ///
    /// The title bar consumes a retained request once. This lets an app keep the flag set
    /// until it next processes input without reclaiming focus after a person has used Tab,
    /// Shift+Tab, or Escape. Set it false for one rendered frame before requesting focus
    /// again.
    pub focus: bool,
}

/// A changed or submitted title-bar search value.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchResponse {
    pub hit: Option<crate::components::search::Hit>,
    pub value: String,
    pub submitted: bool,
}

/// A host panel behind the mark: see [`Titlebar::mark_panel`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkPanel<'a> {
    /// The panel is showing.
    pub open: bool,
    /// The mark's accessible name and hover help, in the host's language.
    pub label: &'a str,
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
