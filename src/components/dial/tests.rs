use super::*;
use egui::Align2;
use egui::Pos2;
use egui::Rect;
use egui::Stroke;
use egui::Vec2;

/// The base ring is the ladder's anchor and the two dimensions scale TOGETHER. A ring that
/// grew a step in one dimension only is not a bigger ring, it is a different design — the
/// invariant `geometry::Scale` exists to hold, asserted at the one component that uses it.
#[test]
fn diameter_and_stroke_scale_by_the_same_step() {
    let ratio = DIAMETER / STROKE;
    for size in [Scale::M, Scale::L, Scale::Xl] {
        let scaled = size.of(DIAMETER) / size.of(STROKE);
        assert!(
            (scaled - ratio).abs() < 1e-4,
            "{size:?} changed the ring's stroke-to-diameter ratio"
        );
    }
}

/// The design constants are values, not suggestions. They were found by iteration and a
/// silent retune is exactly the loss this component moved into the kit to prevent.
#[test]
fn design_constants_hold() {
    assert!((DIAMETER - 90.0).abs() < f32::EPSILON);
    assert!((STROKE - 8.8).abs() < f32::EPSILON);
    assert!((THRESHOLD - 0.9).abs() < f32::EPSILON, "danger crossover");
    assert!(
        (CAPACITY_OFFSET - 1.14).abs() < f32::EPSILON,
        "the bound's seat below centre"
    );
    assert!(
        (CAPACITY_TEXT_SCALE - 1.20).abs() < f32::EPSILON,
        "1.40 let the denominator compete with the number it bounds"
    );
    assert!(
        (GAP - std::f32::consts::FRAC_PI_2).abs() < f32::EPSILON,
        "a quarter turn: the dial has a start and an end"
    );
}

/// A dial in a cell too small for it SHRINKS. The four clamps are the difference between the
/// designed component and a transcription of its arc maths, and a cell one third the ring's
/// height must still paint inside its own bounds.
#[test]
fn a_cramped_cell_shrinks_the_ring_instead_of_overflowing() {
    for (width, height) in [(300.0_f32, 140.0_f32), (60.0, 140.0), (300.0, 40.0)] {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                // `dial` spans its available width by design, so the CELL is what constrains
                // it — `set_max_width` does not narrow `available_width` in a bare panel.
                let response = ui
                    .allocate_ui_with_layout(
                        egui::Vec2::new(width, height),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            dial(
                                ui,
                                height,
                                &Dial {
                                    label: Some("Usage"),
                                    accessible_label: None,
                                    primary: "70.07%",
                                    capacity: Some("12.30 TB"),
                                    fraction: Some(0.7007),
                                    reserve_capacity_band: false,
                                    size: Scale::L,
                                },
                            )
                        },
                    )
                    .inner;
                assert!(
                    response.rect.width() <= width + 0.5 && response.rect.height() <= height + 0.5,
                    "a {width}x{height} cell painted a {:?} dial",
                    response.rect.size()
                );
            });
        });
    }
}

/// A dial with no reading paints a track and announces an em dash — a missing measurement is
/// not a zero, and a full-looking ring at 0% is a lie either way.
#[test]
fn a_missing_reading_is_not_a_zero() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let response = dial(
                ui,
                140.0,
                &Dial {
                    label: None,
                    accessible_label: Some("Read"),
                    primary: "\u{2014}",
                    capacity: None,
                    fraction: None,
                    reserve_capacity_band: true,
                    size: Scale::M,
                },
            );
            assert!(response.rect.height() > 0.0);
        });
    });
}

/// A reading of nothing is painted as nothing, and ZERO counts as nothing. An empty ring
/// beside a precise "0.00%" reads as a measurement; what it says is that there was none.
/// Decided by the dial rather than by callers, so two applications cannot disagree — and a
/// caller that formats its own zero must not win.
#[test]
fn a_zero_reading_reads_as_a_dash_not_a_precise_zero() {
    crate::text::numerals::set_convention(crate::text::numerals::Convention::DotDecimal);
    assert_eq!(reading(None, "0.00%"), ("\u{2014}", "\u{2014}".to_owned()));
    assert_eq!(
        reading(Some(0.0), "0.00%"),
        ("\u{2014}", "\u{2014}".to_owned())
    );
    assert_eq!(
        reading(Some(0.0), "0 B/s"),
        ("\u{2014}", "\u{2014}".to_owned()),
        "a rate of zero is the same statement as a utilization of zero"
    );
    // A live reading is untouched, however small.
    assert_eq!(
        reading(Some(0.5), "50.00%"),
        ("50.00%", "50.00%".to_owned())
    );
    assert_eq!(
        reading(Some(0.0001), "0.01%"),
        ("0.01%", "0.01%".to_owned()),
        "a small reading is a reading; only exact zero is an absence"
    );
}

/// Empty strings are not "no label" — a caller can hand a dial `Some("")`, and every
/// scale-to-fit computation then divides by a measured width of zero. Each of the three
/// (label, reading, capacity) falls back to its unscaled size rather than producing an
/// infinity that paints as a vanished glyph.
#[test]
fn empty_strings_fall_back_to_unscaled_text_instead_of_dividing_by_zero() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let response = dial(
                ui,
                140.0,
                &Dial {
                    label: Some(""),
                    accessible_label: Some("Empty"),
                    primary: "",
                    capacity: Some(""),
                    fraction: Some(0.5),
                    reserve_capacity_band: true,
                    size: Scale::M,
                },
            );
            assert!(
                response.rect.is_positive(),
                "the cell still occupies its lane"
            );
        });
    });
}

/// A dial announces "reading, percentage" when the two differ, and says it once when they
/// are the same string. A blank reading collapses both to the dash, which is the case the
/// row of idle machines produces — "—, —" would be noise read aloud twice.
#[cfg(feature = "accesskit")]
#[test]
fn the_spoken_reading_joins_value_and_percentage_only_when_they_differ() {
    for (label, primary, fraction, expected) in [
        ("Memory", "4.0 GB", Some(0.25), "Memory, 4.0 GB, 25.00%"),
        ("Idle", "0.00%", None, "Idle, —"),
        ("Accelerator", "0.00%", Some(0.0), "Accelerator, —"),
        ("CPU", "25.00%", Some(0.25), "CPU, 25.00%"),
    ] {
        let tree = crate::testing::accessibility::tree_of(|ui| {
            dial(
                ui,
                140.0,
                &Dial {
                    label: Some(label),
                    accessible_label: None,
                    primary,
                    capacity: None,
                    fraction,
                    reserve_capacity_band: false,
                    size: Scale::M,
                },
            );
        });
        let labels: Vec<_> = tree
            .nodes
            .iter()
            .filter_map(|(_, node)| node.label())
            .collect();
        assert_eq!(
            labels,
            [expected],
            "{label} must announce its complete reading exactly once"
        );
    }
}

// ---------------------------------------------------------------------------------------
// Geometry oracles below. `paint_ring`/`paint_metric`/`paint_capacity` paint and return
// nothing, and `dial()`'s own radius/centre are local variables with no public getter — the
// only way to catch an arithmetic mutant in any of them is to look at what actually landed
// on the painter and compare it to a hand value computed by an INDEPENDENT copy of the same
// formula, written once here and never touched by `cargo mutants` (which only mutates
// dial.rs). When a copy below looks identical to a block in dial.rs, that is the point: it
// is the oracle the mutated code is judged against, not a restatement for its own sake.

fn close(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

fn close_pos(a: Pos2, b: Pos2, eps: f32) -> bool {
    close(a.x, b.x, eps) && close(a.y, b.y, eps)
}

fn install_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    ctx
}

/// Runs `paint` against a real painter inside one pass and returns every shape it queued, in
/// painting order.
fn painted_shapes(ctx: &egui::Context, paint: impl Fn(&egui::Painter)) -> Vec<egui::Shape> {
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            paint(ui.painter());
        });
    });
    output.shapes.into_iter().map(|cs| cs.shape).collect()
}

fn paths(shapes: &[egui::Shape]) -> Vec<&egui::epaint::PathShape> {
    shapes
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Path(p) => Some(p),
            _ => None,
        })
        .collect()
}

fn segments(shapes: &[egui::Shape]) -> Vec<([Pos2; 2], Stroke)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            egui::Shape::LineSegment { points, stroke } => Some((*points, *stroke)),
            _ => None,
        })
        .collect()
}

fn texts(shapes: &[egui::Shape]) -> Vec<egui::epaint::TextShape> {
    shapes
        .iter()
        .filter_map(|s| match s {
            egui::Shape::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}

/// Independent copy of `paint_ring`'s arc closure (line ~209): every point the real ring
/// traces is `center + angled(start + span * step/steps) * radius`.
fn arc_points_ref(start: f32, span: f32, steps: usize, center: Pos2, radius: f32) -> Vec<Pos2> {
    (0..=steps)
        .map(|step| center + Vec2::angled(start + span * step as f32 / steps as f32) * radius)
        .collect()
}

/// The full track's arc geometry (start angle, sweep, and every one of its `SEGMENTS + 1`
/// points) must match `arc_points_ref` exactly, and painting must stop being a no-op —
/// covers dial.rs:205-209 (start/sweep/the arc closure itself) and the whole-function mutant
/// at 205:5.
#[test]
fn paint_ring_track_matches_the_arc_formula() {
    let center = Pos2::new(200.0, 150.0);
    let radius = 40.0_f32;
    let stroke = 6.0_f32;
    let p = crate::design::palette::current();
    let ctx = install_ctx();
    let shapes = painted_shapes(&ctx, |painter| {
        paint_ring(painter, center, radius, stroke, Some(0.3), p);
    });

    let start = std::f32::consts::FRAC_PI_2 + GAP / 2.0;
    let sweep = std::f32::consts::TAU - GAP;

    let track = paths(&shapes)
        .into_iter()
        .find(|pa| pa.points.len() == SEGMENTS + 1)
        .expect("paint_ring must paint the full track");
    let expected_track = arc_points_ref(start, sweep, SEGMENTS, center, radius);
    for (i, (actual, expected)) in track.points.iter().zip(expected_track.iter()).enumerate() {
        assert!(
            close_pos(*actual, *expected, 1e-2),
            "track point {i}: {actual:?} != {expected:?}"
        );
    }
}

/// The fill arc only exists for a positive fraction (dial.rs:230), its step count follows
/// `ceil(SEGMENTS * fraction).max(2)` (line 236), and its span is `sweep * fraction` (line
/// 238) — three fraction values with non-integral `SEGMENTS * fraction` pin all three.
#[test]
fn paint_ring_fill_arc_presence_step_count_and_span() {
    let center = Pos2::new(10.0, 10.0);
    let radius = 25.0_f32;
    let stroke = 4.0_f32;
    let p = crate::design::palette::current();
    let start = std::f32::consts::FRAC_PI_2 + GAP / 2.0;
    let sweep = std::f32::consts::TAU - GAP;
    let ctx = install_ctx();

    // Exactly zero: no fill arc at all, only the track.
    let shapes_zero = painted_shapes(&ctx, |painter| {
        paint_ring(painter, center, radius, stroke, Some(0.0), p);
    });
    assert_eq!(
        paths(&shapes_zero).len(),
        1,
        "a fraction of exactly zero must not paint a fill arc"
    );

    for fraction in [0.05_f32, 0.3, 0.95] {
        let shapes = painted_shapes(&ctx, |painter| {
            paint_ring(painter, center, radius, stroke, Some(fraction), p);
        });
        let expected_steps = ((SEGMENTS as f32 * fraction).ceil() as usize).max(2);
        let fill = paths(&shapes)
            .into_iter()
            .find(|pa| pa.points.len() == expected_steps + 1)
            .unwrap_or_else(|| {
                panic!(
                    "no fill arc with {} points for fraction {fraction} (steps must be \
                     ceil(SEGMENTS*fraction).max(2))",
                    expected_steps + 1
                )
            });
        let expected_points =
            arc_points_ref(start, sweep * fraction, expected_steps, center, radius);
        for (i, (actual, expected)) in fill.points.iter().zip(expected_points.iter()).enumerate() {
            assert!(
                close_pos(*actual, *expected, 1e-2),
                "fraction {fraction}, fill point {i}: {actual:?} != {expected:?}"
            );
        }
    }
}

/// The danger tick sits at `angled(start + sweep * THRESHOLD)` and spans radii `radius -
/// stroke*0.9` to `radius + stroke*0.9` (lines 219, 222, 223), and it turns danger-colored
/// only once the fraction is STRICTLY above THRESHOLD, never at THRESHOLD itself (line 218).
#[test]
fn paint_ring_tick_geometry_and_danger_threshold() {
    let center = Pos2::new(50.0, 80.0);
    let radius = 30.0_f32;
    let stroke = 5.0_f32;
    let p = crate::design::palette::current();
    let start = std::f32::consts::FRAC_PI_2 + GAP / 2.0;
    let sweep = std::f32::consts::TAU - GAP;
    let tick_dir = Vec2::angled(start + sweep * THRESHOLD);
    let expected_a = center + tick_dir * (radius - stroke * 0.9);
    let expected_b = center + tick_dir * (radius + stroke * 0.9);
    let ctx = install_ctx();

    for (fraction, want_hot) in [
        (Some(0.5_f32), false),
        (Some(THRESHOLD), false), // exactly at the line is NOT past it
        (Some(0.95_f32), true),
        (None, false),
        (Some(0.0_f32), false),
    ] {
        let shapes = painted_shapes(&ctx, |painter| {
            paint_ring(painter, center, radius, stroke, fraction, p);
        });
        let (points, tick_stroke) = segments(&shapes)
            .into_iter()
            .next()
            .expect("paint_ring must paint the tick as a line segment");
        assert!(
            close_pos(points[0], expected_a, 1e-2),
            "fraction {fraction:?}: tick inner point {:?} != {expected_a:?}",
            points[0]
        );
        assert!(
            close_pos(points[1], expected_b, 1e-2),
            "fraction {fraction:?}: tick outer point {:?} != {expected_b:?}",
            points[1]
        );
        // No reading (None, or exactly zero) keeps the redline but in the faint ink.
        let empty = fraction.is_none_or(|f| f == 0.0);
        let expected_color = if want_hot {
            p.danger
        } else if empty {
            p.fg_faint
        } else {
            p.fg_dim
        };
        assert_eq!(
            tick_stroke.color, expected_color,
            "fraction {fraction:?}: hot should be {want_hot}"
        );
    }
}

/// `paint_metric`'s scale is `base.min(inner/measured)` (or `base` alone for empty text),
/// with `inner = radius*2 - stroke*2 - 4` and `base = CardTitle.size / Mono.size` (lines
/// 255-262). One scenario makes `inner/measured` the bind (a long reading), one makes `base`
/// the bind (a short one) — between them every operator on those two lines is exercised, and
/// the whole-function mutant at 255:5 is caught by there being no text shape at all.
#[test]
fn paint_metric_scale_matches_the_fit_formula() {
    let center = Pos2::new(120.0, 60.0);
    let radius = 30.0_f32;
    let stroke = 6.0_f32;
    let p = crate::design::palette::current();
    let ctx = install_ctx();

    for primary in ["1", "12345678"] {
        let expected_scale = std::cell::Cell::new(0.0_f32);
        let shapes = painted_shapes(&ctx, |painter| {
            let measured = Token::Mono
                .layout_no_wrap(painter, primary.to_owned(), p.fg)
                .size()
                .x;
            let inner = (radius * 2.0 - stroke * 2.0 - 4.0).max(1.0);
            let base = Token::CardTitle.spec().size / Token::Mono.spec().size;
            expected_scale.set(if measured > 0.0 {
                base.min(inner / measured)
            } else {
                base
            });
            paint_metric(painter, center, radius, stroke, primary, p);
        });

        let text = texts(&shapes)
            .into_iter()
            .next()
            .expect("paint_metric must paint the reading as text");
        let actual_size = text.galley.job.sections[0].format.font_id.size;
        let expected_size = Token::Mono.spec().size * expected_scale.get();
        assert!(
            close(actual_size, expected_size, 1e-2),
            "primary {primary:?}: font size {actual_size} != {expected_size} \
             (scale {})",
            expected_scale.get()
        );
    }
}

/// `paint_capacity`'s scale is `base.min(width/measured)` with `width = cell_width - 4` and
/// `base = Control.size/Mono.size*CAPACITY_TEXT_SCALE` (lines 280-287), and it is seated at
/// `center + (0, radius*CAPACITY_OFFSET)` (line 293). A short bound in a wide cell makes
/// `base` bind; a long bound in a narrow cell makes `width/measured` bind. The
/// whole-function mutant at 280:5 is caught by there being no text shape at all.
#[test]
fn paint_capacity_scale_and_seat_match_the_formula() {
    let center = Pos2::new(80.0, 40.0);
    let radius = 22.0_f32;
    let p = crate::design::palette::current();
    let ctx = install_ctx();
    let expected_anchor = center + Vec2::new(0.0, radius * CAPACITY_OFFSET);

    for (capacity, cell_width) in [("1", 400.0_f32), ("123456789012345", 40.0_f32)] {
        let expected_scale = std::cell::Cell::new(0.0_f32);
        let shapes = painted_shapes(&ctx, |painter| {
            let measured = Token::Mono
                .layout_no_wrap(painter, capacity.to_owned(), p.fg)
                .size()
                .x;
            let width = (cell_width - 4.0).max(1.0);
            let base = Token::Control.spec().size / Token::Mono.spec().size * CAPACITY_TEXT_SCALE;
            expected_scale.set(if measured > 0.0 {
                base.min(width / measured)
            } else {
                base
            });
            paint_capacity(painter, center, radius, cell_width, capacity, p);
        });

        let text = texts(&shapes)
            .into_iter()
            .next()
            .expect("paint_capacity must paint the bound as text");
        let actual_size = text.galley.job.sections[0].format.font_id.size;
        let expected_size = Token::Mono.spec().size * expected_scale.get();
        assert!(
            close(actual_size, expected_size, 1e-2),
            "capacity {capacity:?}: font size {actual_size} != {expected_size}"
        );

        let actual_anchor = text.pos + text.galley.size() / 2.0;
        assert!(
            close_pos(actual_anchor, expected_anchor, 1e-2),
            "capacity {capacity:?}: anchor {actual_anchor:?} != {expected_anchor:?}"
        );
    }
}

/// Independent copy of `dial()`'s own placement (lines ~80-147): the label's scale-to-fit,
/// the four radius clamps (fleet-centered and labeled), and the centre. It calls the SAME
/// real typography functions `dial()` calls, so it is correct however dial.rs's own copy of
/// the arithmetic is mutated — only the comparison in each test below can catch a mutant.
fn expected_center_and_radius(
    painter: &egui::Painter,
    rect: Rect,
    spec: &Dial<'_>,
    p: &crate::design::palette::Palette,
) -> (Pos2, f32) {
    let label_bottom = spec.label.map_or(rect.top(), |label| {
        let measured = Token::Control.layout_no_wrap(painter, label, p.fg).size().x;
        let scale = if measured > 0.0 {
            (rect.width() / measured).min(1.0)
        } else {
            1.0
        };
        Token::Control
            .paint_scaled(
                painter,
                rect.center_top(),
                Align2::CENTER_TOP,
                label,
                p.fg,
                scale,
            )
            .bottom()
    });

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
                - label_bottom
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
            label_bottom + clearance + stroke / 2.0 + radius,
        )
    };
    (center, radius)
}

/// Recovers the ACTUAL (center, radius) `dial()` used from the two points its ring track
/// paints at known angles (start, and start + half the sweep) — valid whenever `paint_ring`
/// itself is not the thing being mutated, which is exactly the case in every test that calls
/// this to check `dial()`'s OWN placement arithmetic.
fn ring_center_and_radius(shapes: &[egui::Shape]) -> (Pos2, f32) {
    let track = paths(shapes)
        .into_iter()
        .find(|pa| pa.points.len() == SEGMENTS + 1)
        .expect("dial() must paint the ring's full track");
    let start = std::f32::consts::FRAC_PI_2 + GAP / 2.0;
    let sweep = std::f32::consts::TAU - GAP;
    let a0 = start;
    let a1 = start + sweep / 2.0;
    let p0 = track.points[0];
    let p1 = track.points[SEGMENTS / 2];
    let radius =
        ((p1.x - p0.x) / (a1.cos() - a0.cos()) + (p1.y - p0.y) / (a1.sin() - a0.sin())) / 2.0;
    let center = Pos2::new(p0.x - radius * a0.cos(), p0.y - radius * a0.sin());
    (center, radius)
}

/// Runs `dial()` in a `width`x`height` cell and returns `(actual_center, actual_radius,
/// expected_center, expected_radius)` — the actual pair recovered from the painted ring, the
/// expected pair from the independent formula above, both derived from the SAME real
/// `response.rect`.
fn dial_actual_and_expected(width: f32, height: f32, spec: &Dial<'_>) -> (Pos2, f32, Pos2, f32) {
    let ctx = install_ctx();
    let p = crate::design::palette::current();
    let mut expected = None;
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let response = ui
                .allocate_ui_with_layout(
                    egui::Vec2::new(width, height),
                    egui::Layout::top_down(egui::Align::Center),
                    |ui| dial(ui, height, spec),
                )
                .inner;
            expected = Some(expected_center_and_radius(
                ui.painter(),
                response.rect,
                spec,
                p,
            ));
        });
    });
    let shapes: Vec<egui::Shape> = output.shapes.into_iter().map(|cs| cs.shape).collect();
    let (actual_center, actual_radius) = ring_center_and_radius(&shapes);
    let (expected_center, expected_radius) =
        expected.expect("the closure above always runs inside ctx.run");
    (
        actual_center,
        actual_radius,
        expected_center,
        expected_radius,
    )
}

/// A fleet cell (no label, a reserved band, generous room) is bounded by the DIAMETER clamp
/// — covers dial.rs:123 (the fleet branch's own `diameter / 2.0`).
#[test]
fn dial_fleet_centered_radius_bounded_by_diameter_in_a_generous_cell() {
    let spec = Dial {
        label: None,
        accessible_label: Some("Fleet"),
        primary: "—",
        capacity: None,
        fraction: None,
        reserve_capacity_band: true,
        size: Scale::M,
    };
    let (ac, ar, ec, er) = dial_actual_and_expected(600.0, 600.0, &spec);
    assert!(close(ar, er, 0.05), "radius {ar} != {er}");
    assert!(close_pos(ac, ec, 0.05), "center {ac:?} != {ec:?}");
}

/// The same fleet cell shrunk in height is bounded by the CAPACITY band clamp instead —
/// covers dial.rs:105 (`banded`'s `||`), 112 (`capacity_half`'s two `*`), and 126 (the fleet
/// branch's capacity-bound term, all four operators).
#[test]
fn dial_fleet_centered_radius_bounded_by_capacity_band_in_a_short_cell() {
    let spec = Dial {
        label: None,
        accessible_label: Some("Fleet"),
        primary: "—",
        capacity: None,
        fraction: None,
        reserve_capacity_band: true,
        size: Scale::M,
    };
    let (ac, ar, ec, er) = dial_actual_and_expected(600.0, 60.0, &spec);
    assert!(close(ar, er, 0.05), "radius {ar} != {er}");
    assert!(close_pos(ac, ec, 0.05), "center {ac:?} != {ec:?}");
}

/// The same fleet cell narrowed in width is bounded by the WIDTH clamp instead — covers
/// dial.rs:117 (`width_radius`'s two `-` and one `/`), shared by both branches.
#[test]
fn dial_radius_bounded_by_cell_width_when_narrow() {
    let spec = Dial {
        label: None,
        accessible_label: Some("Fleet"),
        primary: "—",
        capacity: None,
        fraction: None,
        reserve_capacity_band: true,
        size: Scale::M,
    };
    let (ac, ar, ec, er) = dial_actual_and_expected(40.0, 600.0, &spec);
    assert!(close(ar, er, 0.05), "radius {ar} != {er}");
    assert!(close_pos(ac, ec, 0.05), "center {ac:?} != {ec:?}");
}

/// A labeled (non-fleet) dial in a generous cell is bounded by the DIAMETER clamp — covers
/// dial.rs:128 (the labeled branch's own `diameter / 2.0`).
#[test]
fn dial_labeled_radius_bounded_by_diameter_in_a_generous_cell() {
    let spec = Dial {
        label: Some("Usage"),
        accessible_label: None,
        primary: "—",
        capacity: None,
        fraction: None,
        reserve_capacity_band: false,
        size: Scale::M,
    };
    let (ac, ar, ec, er) = dial_actual_and_expected(600.0, 600.0, &spec);
    assert!(close(ar, er, 0.05), "radius {ar} != {er}");
    assert!(close_pos(ac, ec, 0.05), "center {ac:?} != {ec:?}");
}

/// The same labeled dial shrunk in height, WITH a capacity bound, is bounded instead by the
/// room left under the label and above the bound — covers dial.rs:116 (`capacity_factor`'s
/// `+`), 130-134 (every subtraction in that room: `BOTTOM_GUARD`, `capacity_half`,
/// `label_rect.bottom()`, clearance, stroke/2), 135 (`/capacity_factor`), and 145 (the
/// centre's own `stroke / 2.0`).
#[test]
fn dial_labeled_radius_bounded_by_room_under_label_and_bound_in_a_short_cell() {
    let spec = Dial {
        label: Some("Usage"),
        accessible_label: None,
        primary: "—",
        capacity: Some("12.30 TB"),
        fraction: None,
        reserve_capacity_band: false,
        size: Scale::M,
    };
    let (ac, ar, ec, er) = dial_actual_and_expected(600.0, 100.0, &spec);
    assert!(close(ar, er, 0.05), "radius {ar} != {er}");
    assert!(close_pos(ac, ec, 0.05), "center {ac:?} != {ec:?}");
}

/// A label too long for its cell is shrunk to fit (line 87's `measured > 0.0` gate and line
/// 88's `rect.width() / measured` ratio) — a cell narrow enough that the label MUST shrink,
/// but still wide enough and tall enough that the room-under-the-label term keeps binding
/// the radius regardless of exactly how much the label shrinks, so any wrong scale changes
/// the observed radius/centre.
#[test]
fn dial_label_too_wide_for_its_cell_shrinks_and_changes_the_room_below_it() {
    let spec = Dial {
        label: Some("A very long label that will definitely not fit in this narrow cell"),
        accessible_label: None,
        primary: "—",
        capacity: None,
        fraction: None,
        reserve_capacity_band: false,
        size: Scale::M,
    };
    let (ac, ar, ec, er) = dial_actual_and_expected(300.0, 100.0, &spec);
    assert!(close(ar, er, 0.05), "radius {ar} != {er}");
    assert!(close_pos(ac, ec, 0.05), "center {ac:?} != {ec:?}");
}

/// The accessible value is `primary` alone when it equals the spoken percent, and
/// `"{primary}, {percent}"` when it does not (line 161's `primary == percent`) — read back
/// from egui's own accessibility-widget registry rather than inferred from painted pixels.
#[test]
fn dial_accessible_value_joins_reading_and_percent_only_when_they_differ() {
    crate::text::numerals::set_convention(crate::text::numerals::Convention::DotDecimal);
    let ctx = install_ctx();
    #[cfg(debug_assertions)]
    ctx.style_mut(|s| s.debug.show_interactive_widgets = true);

    let cases = [
        (
            Dial {
                label: None,
                accessible_label: None,
                primary: "4.0 GB",
                capacity: None,
                fraction: Some(0.25),
                reserve_capacity_band: false,
                size: Scale::M,
            },
            "4.0 GB, 25.00%",
        ),
        (
            Dial {
                label: None,
                accessible_label: None,
                primary: "50.00%",
                capacity: None,
                fraction: Some(0.5),
                reserve_capacity_band: false,
                size: Scale::M,
            },
            "50.00%",
        ),
    ];

    for (spec, expected_value) in &cases {
        let mut widget_id = None;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = dial(ui, 140.0, spec);
                widget_id = Some(response.id);
            });
        });
        let label = ctx.viewport(|vp| {
            vp.prev_pass
                .widgets
                .info(widget_id.expect("dial() ran inside the closure"))
                .and_then(|info| info.label.clone())
        });
        assert_eq!(
            label.as_deref(),
            Some(*expected_value),
            "accessible value for primary {:?}",
            spec.primary
        );
    }
}
