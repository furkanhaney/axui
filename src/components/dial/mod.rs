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
use egui::{Align2, Pos2, Rect, Sense, Stroke, Vec2};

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
const LABEL_CLEARANCE: f32 = 8.0;
/// How far below the centre the bound sits, as a multiple of the radius.
pub(crate) const CAPACITY_OFFSET: f32 = 1.14;
/// 1.20 keeps the bound clearly legible while the live value stays the visual hero; at 1.40
/// the denominator competed with the number it bounds.
const CAPACITY_TEXT_SCALE: f32 = 1.20;
/// Painter-owned: no caller can seat a bound closer to its cell's bottom edge than this, so
/// edge-kissing bounds are unrepresentable.
const BOTTOM_GUARD: f32 = 5.0;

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

/// Paint one dial cell across the full available width at `cell_height`.
///
/// The radius is CLAMPED four ways — by the requested diameter, by the cell's width, and by
/// the room left under the label and above the bound — so a dial in a cell too small for it
/// shrinks instead of overflowing into its neighbours.
pub fn dial(ui: &mut egui::Ui, cell_height: f32, spec: &Dial<'_>) -> egui::Response {
    let p = crate::design::palette::current();
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), cell_height), Sense::hover());

    let label_rect = spec.label.map_or_else(
        || Rect::from_min_size(rect.left_top(), Vec2::ZERO),
        |label| {
            let measured = Token::Control
                .layout_no_wrap(ui.painter(), label, p.fg)
                .size()
                .x;
            let scale = if measured > 0.0 {
                (rect.width() / measured).min(1.0)
            } else {
                1.0
            };
            Token::Control.paint_scaled(
                ui.painter(),
                rect.center_top(),
                Align2::CENTER_TOP,
                label,
                p.fg,
                scale,
            )
        },
    );

    let diameter = spec.size.of(DIAMETER);
    let stroke = spec.size.of(STROKE);
    let banded = spec.capacity.is_some() || spec.reserve_capacity_band;
    let clearance = if spec.label.is_some() {
        LABEL_CLEARANCE
    } else {
        0.0
    };
    let capacity_half = if banded {
        Token::Control.spec().line_height * CAPACITY_TEXT_SCALE * 0.5
    } else {
        0.0
    };
    let capacity_factor = if banded { 1.0 + CAPACITY_OFFSET } else { 2.0 };
    let width_radius = (rect.width() - stroke - 2.0).max(0.0) / 2.0;

    // A dial with no label and a reserved band is a fleet cell: it centres in its rect
    // instead of hanging from a label that is not there.
    let fleet_centered = spec.label.is_none() && spec.reserve_capacity_band;
    let radius = if fleet_centered {
        (diameter / 2.0)
            .min(width_radius)
            .min((rect.height() / 2.0 - stroke / 2.0).max(0.0))
            .min(((rect.height() / 2.0 - BOTTOM_GUARD - capacity_half) / CAPACITY_OFFSET).max(0.0))
    } else {
        (diameter / 2.0).min(width_radius).min(
            ((rect.bottom()
                - BOTTOM_GUARD
                - capacity_half
                - label_rect.bottom()
                - clearance
                - stroke / 2.0)
                / capacity_factor)
                .max(0.0),
        )
    };

    let center = if fleet_centered {
        rect.center()
    } else {
        Pos2::new(
            rect.center().x,
            label_rect.bottom() + clearance + stroke / 2.0 + radius,
        )
    };
    debug_assert!(
        center.y - radius - stroke / 2.0 >= label_rect.bottom() + clearance - 0.01,
        "painted gauge arc must retain the full label clearance"
    );

    let (primary, percent) = reading(spec.fraction, spec.primary);

    paint_ring(ui.painter(), center, radius, stroke, spec.fraction, p);
    paint_metric(ui.painter(), center, radius, stroke, primary, p);
    if let Some(capacity) = spec.capacity {
        paint_capacity(ui.painter(), center, radius, rect.width(), capacity, p);
    }

    let value = if primary == percent {
        primary.to_owned()
    } else {
        format!("{primary}, {percent}")
    };
    crate::components::a11y_label(
        &response,
        &spec
            .accessible_label
            .or(spec.label)
            .map_or_else(|| value.clone(), |label| format!("{label}, {value}")),
    );
    response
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

fn paint_ring(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke: f32,
    fraction: Option<f32>,
    p: &crate::design::palette::Palette,
) {
    let start = std::f32::consts::FRAC_PI_2 + GAP / 2.0;
    let sweep = std::f32::consts::TAU - GAP;
    let arc = |span: f32, steps: usize| -> Vec<Pos2> {
        (0..=steps)
            .map(|step| center + Vec2::angled(start + span * step as f32 / steps as f32) * radius)
            .collect()
    };

    painter.add(egui::Shape::line(
        arc(sweep, SEGMENTS),
        Stroke::new(stroke, p.edge),
    ));

    let hot = fraction.is_some_and(|fraction| fraction > THRESHOLD);
    let tick = Vec2::angled(start + sweep * THRESHOLD);
    painter.line_segment(
        [
            center + tick * (radius - stroke * 0.9),
            center + tick * (radius + stroke * 0.9),
        ],
        // The redline belongs to the scale, so it stays with no reading, but faint:
        // an empty dial should not draw the eye to a mark that measures nothing.
        Stroke::new(
            1.4,
            match fraction {
                _ if hot => p.danger,
                Some(f) if f != 0.0 => p.fg_dim,
                _ => p.fg_faint,
            },
        ),
    );

    if let Some(fraction) = fraction {
        let fraction = fraction.clamp(0.0, 1.0);
        if fraction > 0.0 {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a clamped 0..=1 fraction times the segment count is a small positive count"
            )]
            let steps = ((SEGMENTS as f32 * fraction).ceil() as usize).max(2);
            painter.add(egui::Shape::line(
                arc(sweep * fraction, steps),
                Stroke::new(stroke, if hot { p.danger } else { p.fg }),
            ));
        }
    }
}

/// The reading shrinks to fit INSIDE the ring rather than overflowing it, so a six-digit
/// value and a two-digit one sit in the same dial.
fn paint_metric(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    stroke: f32,
    primary: &str,
    p: &crate::design::palette::Palette,
) {
    let inner = (radius * 2.0 - stroke * 2.0 - 4.0).max(1.0);
    let base = metric_scale();
    let measured = Token::Mono
        .layout_no_wrap(painter, primary.to_owned(), p.fg)
        .size()
        .x;
    let scale = if measured > 0.0 {
        base.min(inner / measured)
    } else {
        base
    };
    Token::Mono.paint_scaled(painter, center, Align2::CENTER_CENTER, primary, p.fg, scale);
}

/// The bound's font size is one standard across every dial size: it is capped by the CELL,
/// never the ring, so a small dial keeps the same bound typography as a large one instead of
/// shrinking with its ring.
fn paint_capacity(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    cell_width: f32,
    capacity: &str,
    p: &crate::design::palette::Palette,
) {
    let width = (cell_width - 4.0).max(1.0);
    let base = bound_scale();
    let measured = Token::Mono
        .layout_no_wrap(painter, capacity.to_owned(), p.fg)
        .size()
        .x;
    let scale = if measured > 0.0 {
        base.min(width / measured)
    } else {
        base
    };
    Token::Mono.paint_scaled(
        painter,
        center + Vec2::new(0.0, radius * CAPACITY_OFFSET),
        Align2::CENTER_CENTER,
        capacity,
        p.fg,
        scale,
    );
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
