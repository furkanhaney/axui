//! The ring gauge — the whole dial CELL, not just the arc.
//!
//! Lived in `compute_system_topology_ui.rs` as `StudioApp::system_dial_metric` until
//! `source/system-monitor` — a second application on a frozen copy of the kit — needed a
//! ring and had to transcribe the arc maths by hand. What that transcription produced looked
//! right in a screenshot and had lost every decision that took iteration to find: the four
//! radius clamps, the label clearance and its assert, the capacity band. A stripped copy of a
//! designed component is worse than no copy, because the loss is invisible until a cell is
//! the wrong shape.
//!
//! So the cell moves whole. Label, ring, metric, bound, accessibility and the geometry that
//! keeps them from colliding are ONE component, because that is the unit the design was
//! iterated as. A caller supplies strings and a fraction; it does not get to place anything.
//!
//! The percentage a dial announces is rendered by [`crate::text::numerals`], not by the caller: how
//! a reading LOOKS is UI, and two applications that format it differently disagree about what
//! a measurement IS. The caller sets the convention once; the dial does the rest.

use crate::design::geometry::Scale;
use crate::design::typography::Token;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// The base ring at [`Scale::M`], in logical points. Every dial in every application starts
/// here and scales by its `Scale` step, so two products cannot paint different rings.
pub const DIAMETER: f32 = 90.0;
/// The base ring's stroke, scaled by the SAME step as [`DIAMETER`] — a ring that grew a step
/// in one dimension only is not a bigger ring, it is a different design.
pub const STROKE: f32 = 8.8;

/// What a dial paints when it has nothing to report. An em dash, not a zero.
const DASH: &str = "\u{2014}";

/// The reading above which the arc and its tick turn to danger ink.
pub(crate) const THRESHOLD: f32 = 0.9;
/// The gap at the bottom of the ring: a quarter turn, so the dial reads as having a start and
/// an end rather than as a hollow pie.
pub(crate) const GAP: f32 = std::f32::consts::FRAC_PI_2;
/// Segments in the full track. The fill uses the same density so its end lands on the track.
pub(crate) const SEGMENTS: usize = 48;
/// How far below the centre the bound sits, as a multiple of the radius.
pub(crate) const CAPACITY_OFFSET: f32 = 1.14;
/// 1.20 keeps the bound clearly legible while the live value stays the visual hero; at 1.40
/// the denominator competed with the number it bounds.
const CAPACITY_TEXT_SCALE: f32 = 1.20;

/// One dial cell's content. Every field is data; none of it is geometry.
pub struct Dial<'a> {
    /// Painted above the ring, and the first half of the accessible name.
    pub label: Option<&'a str>,
    /// Overrides `label` for accessibility when the visible text is not the full name.
    pub accessible_label: Option<&'a str>,
    /// The live reading, painted at the centre and scaled to fit inside the ring.
    pub primary: &'a str,
    /// The ceiling the reading is measured against, painted below the centre.
    pub capacity: Option<&'a str>,
    /// `None` paints the track, no fill, and an em dash in place of `primary` — a gauge with
    /// no reading is not a zero. A fraction of exactly `0.0` is treated the same way: see
    /// the note in [`dial`].
    pub fraction: Option<f32>,
    /// Reserve the bound's band even when this cell has none, so a row of dials whose
    /// bounds are ragged still paints its rings on one line.
    pub reserve_capacity_band: bool,
    pub size: Scale,
}

/// How much larger than its style the reading is, and the bound under it.
pub(crate) fn metric_scale() -> f32 {
    Token::CardTitle.spec().size / Token::Mono.spec().size
}
pub(crate) fn bound_scale() -> f32 {
    Token::Control.spec().size / Token::Mono.spec().size * CAPACITY_TEXT_SCALE
}

/// What a dial paints and announces for a reading: the primary string and its percentage.
///
/// A reading of nothing is painted as nothing. `None` is the obvious case; ZERO is the one
/// that had to be learned (owner, 2026-08-20, on a fleet row of idle accelerators): an empty
/// ring beside a precise "0.00%" reads as a measurement, when what it says is that there is
/// nothing to measure. Two decimal places of zero is false precision, and a column of them is
/// noise the eye has to filter before it can find the live machine.
///
/// Decided HERE rather than at the call sites so two applications cannot disagree — a caller
/// formatting its own zero is how this became two bugs instead of one. A caller's `primary`
/// is OVERRIDDEN when the reading is blank, deliberately: passing "0.00%" must not win.
pub(crate) fn reading(fraction: Option<f32>, primary: &str) -> (&str, String) {
    match fraction {
        Some(fraction) if fraction != 0.0 => (
            primary,
            crate::text::numerals::percent(f64::from(fraction) * 100.0, 2),
        ),
        _ => (DASH, DASH.to_owned()),
    }
}

#[cfg(all(test, feature = "egui"))]
#[path = "tests.rs"]
mod tests;
