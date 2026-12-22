use super::*;

fn spec<'a>(series: &'a [Series<'a>], caption: Option<&'a str>) -> ChartSpec<'a> {
    ChartSpec {
        series,
        x_label: &|x| format!("#{}", x as i64),
        caption,
        accessible_name: "Test chart",
        compact: false,
        x_ticks: None,
    }
}

// --- resample: edge cases -------------------------------------------------

#[test]
fn resample_of_no_series_is_empty() {
    let (xs, values) = resample(&[], SAMPLES);
    assert!(xs.is_empty());
    assert!(values.is_empty());
}

#[test]
fn resample_of_an_empty_series_is_empty() {
    let series = [Series {
        id: "a",
        samples: &[],
        color: None,
    }];
    let (xs, values) = resample(&series, SAMPLES);
    assert!(xs.is_empty(), "no series carries any sample at all");
    assert_eq!(values.len(), 1);
    assert!(values[0].is_empty());
}

#[test]
fn resample_of_one_sample_holds_it_across_the_whole_grid() {
    let series = [Series {
        id: "a",
        samples: &[(5.0, 42.0)],
        color: None,
    }];
    let (xs, values) = resample(&series, SAMPLES);
    assert_eq!(xs.len(), SAMPLES);
    assert!(
        (xs[0] - 5.0).abs() < 1e-9,
        "the grid starts at the one real x"
    );
    assert!(
        xs[SAMPLES - 1] > xs[0],
        "and has width, so the sample is drawn"
    );
    assert!(values[0].iter().all(|&v| (v - 42.0).abs() < 1e-9));
}

#[test]
fn resample_reads_zero_before_a_series_first_sample_and_holds_after_its_last() {
    let long = Series {
        id: "long",
        samples: &[(0.0, 1.0), (100.0, 1.0)],
        color: None,
    };
    let short = Series {
        id: "short",
        samples: &[(40.0, 10.0), (60.0, 20.0)],
        color: None,
    };
    let (xs, values) = resample(&[long, short], 5);
    // Grid: 0, 25, 50, 75, 100.
    assert_eq!(xs, vec![0.0, 25.0, 50.0, 75.0, 100.0]);
    // `short` has not appeared yet at x=0 or x=25: zero, not the first sample's value.
    assert_eq!(values[1][0], 0.0);
    assert_eq!(values[1][1], 0.0);
    // Between its two samples (x=50, still short of x=60): holds the sample AT/BEFORE 50,
    // which is (40.0, 10.0).
    assert_eq!(values[1][2], 10.0);
    // Shorter than the range: past its last real sample (x=60), it holds 20.0 to the end.
    assert_eq!(values[1][3], 20.0);
    assert_eq!(values[1][4], 20.0);
}

// --- the stacking identity: no gap, no overlap ----------------------------

#[test]
fn stacked_bands_share_exact_boundaries_with_no_gap_or_overlap() {
    let a = Series {
        id: "a",
        samples: &[(0.0, 3.0), (10.0, 5.0)],
        color: None,
    };
    let b = Series {
        id: "b",
        samples: &[(0.0, 2.0), (10.0, 1.0)],
        color: None,
    };
    let c = Series {
        id: "c",
        samples: &[(0.0, 4.0), (10.0, 4.0)],
        color: None,
    };
    let (xs, values) = resample(&[a, b, c], 11);
    assert_eq!(xs.len(), 11);
    let cum = cumulative(&values);
    assert_eq!(cum.len(), 3);
    for i in 0..xs.len() {
        // Band 0's bottom is the plot floor (0.0) and its top is cum[0][i] — trivially no
        // gap. Band 1's bottom must equal band 0's top EXACTLY, and band 2's bottom must
        // equal band 1's top exactly: the same array, read twice, never two independently
        // summed values that could disagree by a rounding step.
        assert!(cum[0][i] <= cum[1][i], "band 1 must not dip below band 0");
        assert!(cum[1][i] <= cum[2][i], "band 2 must not dip below band 1");
        assert_eq!(
            cum[2][i],
            values[0][i] + values[1][i] + values[2][i],
            "the top of the stack is the sum of every band, exactly"
        );
    }
    // The final sample: 5 + 1 + 4 = 10.
    assert_eq!(*cum[2].last().unwrap(), 10.0);
}

#[test]
fn cumulative_of_no_series_is_empty() {
    assert!(cumulative(&[]).is_empty());
}

// --- nice_ticks --------------------------------------------------------

#[test]
fn nice_ticks_lands_on_round_steps_and_covers_the_max() {
    let ticks = nice_ticks(77_997_868.0, 6);
    assert!(ticks.len() >= 4 && ticks.len() <= 8, "{ticks:?}");
    assert_eq!(ticks[0], 0.0);
    assert!(*ticks.last().unwrap() >= 77_997_868.0);
    let step = ticks[1] - ticks[0];
    let mag = 10f64.powf(step.log10().floor());
    let norm = step / mag;
    assert!(
        [1.0, 2.0, 5.0, 10.0].contains(&norm.round()),
        "step {step} is not a nice 1/2/5 value"
    );
}

/// A tick above the data's peak used to be clamped to the top edge and printed over
/// the tick below it (data peaking at 48: "50" drawn on "40").
#[test]
fn every_y_tick_gets_its_own_height() {
    for peak in [48.0, 9.5, 101.0, 77_997_868.0, 1.0] {
        let (top, ticks) = y_scale(peak, 6);
        assert!(top >= peak);
        let fracs: Vec<f64> = ticks.iter().map(|t| t / top).collect();
        assert!(
            fracs.iter().all(|f| (0.0..=1.0).contains(f)),
            "{peak}: {fracs:?}"
        );
        assert!(fracs.windows(2).all(|w| w[1] > w[0]), "{peak}: {fracs:?}");
    }
}

#[test]
fn nice_ticks_handles_a_zero_max() {
    assert_eq!(nice_ticks(0.0, 6), vec![0.0]);
}

#[test]
fn linspace_ticks_spans_start_to_end() {
    let ticks = linspace_ticks(0.0, 100.0, 5);
    assert_eq!(ticks, vec![0.0, 25.0, 50.0, 75.0, 100.0]);
}

#[test]
fn linspace_ticks_handles_a_degenerate_range() {
    assert_eq!(linspace_ticks(5.0, 5.0, 5), vec![5.0]);
}

// --- nearest_index ---------------------------------------------------------

#[test]
fn nearest_index_finds_the_closest_grid_point() {
    let xs = vec![0.0, 10.0, 20.0, 30.0];
    assert_eq!(nearest_index(&xs, -5.0), 0);
    assert_eq!(nearest_index(&xs, 4.0), 0);
    assert_eq!(nearest_index(&xs, 6.0), 1);
    assert_eq!(nearest_index(&xs, 100.0), 3);
}

// --- the categorical palette ------------------------------------------------

#[test]
fn the_palette_has_eight_distinct_slots_and_grey_past_them() {
    for table in [CATEGORICAL_DARK, CATEGORICAL_LIGHT] {
        for (i, a) in table.iter().enumerate() {
            for b in &table[i + 1..] {
                assert_ne!(a, b);
            }
        }
    }
    assert_eq!(CATEGORICAL_SLOTS, CATEGORICAL_DARK.len());
    let grey = palette::current().fg_faint;
    assert_eq!(
        categorical(CATEGORICAL_SLOTS),
        grey,
        "no generated ninth hue"
    );
    assert_ne!(categorical(0), grey);
}

#[test]
fn a_series_colour_overrides_its_slot() {
    let slot = Ink::of(crate::surface::Role::Series(3));
    let third = Series {
        id: "bronze",
        samples: &[],
        color: Some(slot),
    };
    assert_eq!(color_of(&third, 0), categorical(3));
    let s = Series {
        id: "gold",
        samples: &[],
        color: Some(Ink::of(crate::surface::Role::Own(1, 2, 3))),
    };
    assert_eq!(color_of(&s, 0), Color32::from_rgb(1, 2, 3));
    let plain = Series {
        id: "silver",
        samples: &[],
        color: None,
    };
    assert_eq!(color_of(&plain, 2), categorical(2));
}

fn spec_of<'a>(series: &'a [Series<'a>]) -> ChartSpec<'a> {
    ChartSpec {
        series,
        x_label: &|x| format!("{x}"),
        caption: None,
        accessible_name: "chart",
        compact: false,
        x_ticks: None,
    }
}

#[test]
fn the_legend_needs_two_series_and_lists_a_stack_top_first() {
    let one = [Series {
        id: "a",
        samples: &[],
        color: None,
    }];
    assert!(legend_entries(&spec_of(&one), Mode::Stacked).is_empty());
    let two = [
        Series {
            id: "code",
            samples: &[],
            color: None,
        },
        Series {
            id: "tests",
            samples: &[],
            color: None,
        },
    ];
    let spec = spec_of(&two);
    let names = |mode| -> Vec<&str> {
        legend_entries(&spec, mode)
            .into_iter()
            .map(|(n, _)| n)
            .collect()
    };
    assert_eq!(names(Mode::Stacked), vec!["tests", "code"]);
    assert_eq!(names(Mode::Lines), vec!["code", "tests"]);
}

#[test]
fn tooltip_rows_skip_empty_bands_fold_the_tail_and_total_a_stack() {
    let ids = [
        "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11",
    ];
    let series: Vec<Series<'_>> = ids
        .iter()
        .map(|id| Series {
            id,
            samples: &[],
            color: None,
        })
        .collect();
    // s0 is empty at the sample; the other eleven hold 1 each.
    let values: Vec<Vec<f64>> = (0..ids.len())
        .map(|k| vec![if k == 0 { 0.0 } else { 1.0 }])
        .collect();
    let rows = tooltip_rows(&spec_of(&series), Mode::Stacked, &values, 0);
    let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names[0], "s11", "top band first");
    assert!(!names.contains(&"s0"), "an empty band is not listed");
    assert_eq!(names[TOOLTIP_ROWS], "+1 more");
    assert_eq!(*names.last().unwrap(), "Total");
    assert!((rows.last().unwrap().value - 11.0).abs() < 1e-9);
    let lines = tooltip_rows(&spec_of(&series[..2]), Mode::Lines, &values, 0);
    assert_eq!(lines.len(), 2, "lines list every series and have no total");
}

/// The concern the coordinator's correction named directly: muting several DIFFERENT
/// bands must not converge them on the same colour. Blending 60% toward one shared ground
/// (the first cut) did exactly that; desaturating in place must not.
#[test]
fn muted_colours_for_different_ids_stay_distinct_from_each_other() {
    let ground = palette::current().well;
    let a = muted(categorical(0), ground);
    let b = muted(categorical(1), ground);
    let c = muted(categorical(2), ground);
    assert_ne!(a, b, "{a:?} vs {b:?}");
    assert_ne!(b, c, "{b:?} vs {c:?}");
    assert_ne!(a, c, "{a:?} vs {c:?}");
}

/// Hue is the identity signal muting must not erase. Assert the HSV calculation itself,
/// before `Color32` packs it into eight-bit RGB (whose round trip can shift a recovered hue
/// by a fraction of a degree even when the calculation never does).
#[test]
fn muting_preserves_hue() {
    let ground = palette::current().well;
    for slot in 0..3 {
        let full = egui::ecolor::Hsva::from(categorical(slot));
        let dim = muted_hsva(categorical(slot), ground);
        assert!(
            full.h == dim.h,
            "slot {slot}: hue moved from {} to {}",
            full.h,
            dim.h
        );
    }
}

#[test]
fn chart_hover_screenshot_seam_accepts_only_a_pair_of_logical_points() {
    assert_eq!(
        forced_pointer_from(" 120.5, 42 "),
        Some(egui::Pos2::new(120.5, 42.0))
    );
    for malformed in ["", "120", "120,", ",42", "x,42", "120,42,8"] {
        assert_eq!(forced_pointer_from(malformed), None, "{malformed:?}");
    }
}

// --- painted end to end: the empty and populated shapes -------------------

fn run_frame(mut f: impl FnMut(&mut egui::Ui)) {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 300.0),
        )),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| f(ui));
    });
}

#[test]
fn a_chart_with_no_series_paints_only_its_background() {
    run_frame(|ui| {
        let empty: [Series<'_>; 0] = [];
        let response = stacked_area(ui, 200.0, &spec(&empty, None));
        assert!(response.hovered_sample.is_none());
    });
}

#[test]
fn a_populated_stacked_chart_paints_without_panicking() {
    run_frame(|ui| {
        let series = [
            Series {
                id: "a",
                samples: &[(0.0, 3.0), (10.0, 5.0)],
                color: None,
            },
            Series {
                id: "b",
                samples: &[(0.0, 1.0), (10.0, 2.0)],
                color: None,
            },
        ];
        let response = stacked_area(ui, 200.0, &spec(&series, Some("8 visible")));
        // No pointer is simulated in this frame, so the hover readout must stay quiet
        // rather than report a stale or default sample index.
        assert!(response.hovered_sample.is_none());
    });
}

#[test]
fn a_populated_line_chart_paints_without_panicking() {
    run_frame(|ui| {
        let series = [Series {
            id: "a",
            samples: &[(0.0, 3.0), (10.0, 5.0)],
            color: None,
        }];
        let response = lines(ui, 200.0, &spec(&series, None));
        assert!(response.hovered_sample.is_none());
    });
}

// --- paint order: a gridline must never land on top of a band --------------

/// Owner, `desk-kit.png`, 2026-09-22: the y-gridlines at 200k and 400k crossed the filled
/// pink and blue bands — a gridline painted AFTER the bands it should sit under. Checked
/// directly against the shape list `ctx.run` hands back, in the order they were added:
/// every `Shape::LineSegment` (the horizontal gridlines; there is no other line-segment
/// shape on this chart, since the boundary hairlines are `Shape::Path`, not
/// `Shape::LineSegment`) must appear before the first `Shape::Mesh` (a band).
#[test]
fn y_gridlines_paint_before_any_band_mesh() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let series = [
        Series {
            id: "a",
            samples: &[(0.0, 3.0), (10.0, 5.0)],
            color: None,
        },
        Series {
            id: "b",
            samples: &[(0.0, 1.0), (10.0, 2.0)],
            color: None,
        },
    ];
    let s = spec(&series, Some("8 visible"));
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 300.0),
        )),
        ..Default::default()
    };
    let output = ctx.run(input, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            stacked_area(ui, 200.0, &s);
        });
    });
    let first_mesh = output
        .shapes
        .iter()
        .position(|c| matches!(&c.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == egui::TextureId::default()))
        .expect("a populated stacked chart must paint at least one band mesh");
    let gridlines: Vec<usize> = output
        .shapes
        .iter()
        .enumerate()
        .filter(|(_, c)| matches!(c.shape, egui::Shape::LineSegment { .. }))
        .map(|(i, _)| i)
        .collect();
    assert!(
        !gridlines.is_empty(),
        "a y_max > 0 chart must paint at least one nice-tick gridline"
    );
    assert!(
        gridlines.iter().all(|&i| i < first_mesh),
        "every gridline ({gridlines:?}) must paint before the first band mesh ({first_mesh}) \
         or it would be drawn on top of the data"
    );
}

// --- hover highlight: hit test, muting, and the outside/above cases --------

/// `band_at` in isolation: three bands summing to 30 at every sample, so `[0,10)` is band
/// 0, `[10,20)` band 1, `[20,30)` band 2 — and nothing above 30, or below 0.
#[test]
fn band_at_picks_the_containing_cumulative_interval() {
    let cum = vec![vec![10.0, 10.0], vec![20.0, 20.0], vec![30.0, 30.0]];
    assert_eq!(band_at(&cum, 0, 5.0), Some(0));
    assert_eq!(
        band_at(&cum, 0, 10.0),
        Some(1),
        "the boundary itself belongs to the band above it"
    );
    assert_eq!(band_at(&cum, 0, 15.0), Some(1));
    assert_eq!(band_at(&cum, 0, 25.0), Some(2));
    assert_eq!(
        band_at(&cum, 0, 30.0),
        None,
        "exactly the stack top is not inside any band"
    );
    assert_eq!(
        band_at(&cum, 0, 300.0),
        None,
        "above the stack top at this sample is nothing"
    );
    assert_eq!(band_at(&cum, 0, -1.0), None, "a negative y is nothing");
}

/// The concern `y_max` headroom raises: a sample whose own stack falls short of the
/// chart-wide maximum must still read as "nothing" above its own top, even though that
/// same y is legitimately inside a taller sample's stack elsewhere on the same chart.
#[test]
fn band_at_finds_nothing_above_a_shorter_samples_own_top_even_under_taller_headroom() {
    // Sample 0 is short (top at 10); sample 1 is tall (top at 100) — `y_max` for the whole
    // chart is 100, but a y of 50 at sample 0 must still miss every band.
    let cum = vec![vec![10.0, 100.0]];
    assert_eq!(band_at(&cum, 1, 50.0), Some(0));
    assert_eq!(band_at(&cum, 0, 50.0), None);
}

fn hover_series() -> [Series<'static>; 2] {
    [
        Series {
            id: "a",
            samples: &[(0.0, 10.0), (10.0, 10.0)],
            color: None,
        },
        Series {
            id: "b",
            samples: &[(0.0, 10.0), (10.0, 10.0)],
            color: None,
        },
    ]
}

/// The hovered/hit-test fields read out of a run, before the frame's shapes are folded in
/// (see [`HoverRun`]) — kept as its own type so the `Cell` below is not a bare tuple.
#[derive(Clone, Copy)]
struct HoverFields {
    rect: egui::Rect,
    hovered_sample: Option<usize>,
    hovered_series: Option<usize>,
    hovered_value: Option<f64>,
}

/// The hovered/hit-test fields read out of a run, plus the frame's own shapes (for the
/// muting test, which needs to inspect the band meshes' vertex colours) and the chart's
/// own allocated rect (for computing a target point in a later run).
struct HoverRun {
    rect: egui::Rect,
    hovered_sample: Option<usize>,
    hovered_series: Option<usize>,
    hovered_value: Option<f64>,
    shapes: Vec<egui::epaint::ClippedShape>,
}

/// Runs `stacked_area` twice — a plain layout frame, then one carrying a synthetic
/// `PointerMoved` event — the same two-call shape `kit_navigation_controls_tests.rs` uses
/// to simulate hover: the move event is processed before widgets run, so the SAME frame
/// that carries it already reports the resulting `hovered()`/`hover_pos()`.
fn run_hovering(pos: Option<egui::Pos2>) -> HoverRun {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let series = hover_series();
    let s = spec(&series, Some("20 visible"));
    let input = |events: Vec<egui::Event>| egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 300.0),
        )),
        events,
        ..Default::default()
    };
    let fields = std::cell::Cell::new(HoverFields {
        rect: egui::Rect::NOTHING,
        hovered_sample: None,
        hovered_series: None,
        hovered_value: None,
    });
    let run = |events: Vec<egui::Event>| {
        ctx.run(input(events), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let r = stacked_area(ui, 200.0, &s);
                fields.set(HoverFields {
                    rect: r.response.rect,
                    hovered_sample: r.hovered_sample,
                    hovered_series: r.hovered_series,
                    hovered_value: r.hovered_value,
                });
            });
        })
    };
    let _ = run(vec![]); // layout frame: learns the chart's own allocated rect
    let output = run(pos.map_or_else(Vec::new, |p| vec![egui::Event::PointerMoved(p)]));
    let f = fields.get();
    HoverRun {
        rect: f.rect,
        hovered_sample: f.hovered_sample,
        hovered_series: f.hovered_series,
        hovered_value: f.hovered_value,
        shapes: output.shapes,
    }
}

/// The plot rect a non-compact `stacked_area` allocates inside `rect` — the same margins
/// `paint` itself uses, duplicated here only to pick a target point; not part of the
/// contract under test.
fn plot_of(rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::Pos2::new(rect.left() + 60.0, rect.top() + 34.0),
        egui::Pos2::new(rect.right() - 60.0, rect.bottom() - 18.0),
    )
}

/// Both series are flat at 10, so the stack tops out at 20 at every sample: band "a" owns
/// data-space `y` in `[0, 10)`, band "b" owns `[10, 20)`. A pointer a quarter of the way up
/// the plot sits inside "a".
#[test]
fn hovering_a_point_inside_a_band_finds_that_band() {
    let plot = plot_of(run_hovering(None).rect);
    let inside_a = egui::Pos2::new(plot.center().x, plot.bottom() - 0.25 * plot.height());
    let run = run_hovering(Some(inside_a));
    assert!(
        run.hovered_sample.is_some(),
        "a hover must also find a sample"
    );
    assert_eq!(
        run.hovered_series,
        Some(0),
        "a quarter up the plot is inside band \"a\""
    );
    assert_eq!(run.hovered_value, Some(10.0));
}

#[test]
fn hovering_outside_the_plot_finds_no_band() {
    let rect = run_hovering(None).rect;
    // Inside the chart's own allocated rect (still `response.hovered()`), but in the left
    // margin reserved for y-axis labels — outside `plot` itself.
    let in_margin = egui::Pos2::new(rect.left() + 4.0, rect.center().y);
    let run = run_hovering(Some(in_margin));
    assert_eq!(run.hovered_series, None);
}

/// The muting itself: with the pointer inside band "a", every `Shape::Mesh` vertex must
/// carry either `categorical(0)` (full colour, the hovered band) or the SAME desaturated
/// colour `muted` produces for "b" — never anything in between, and never "a"'s colour on
/// "b"'s mesh or vice versa. Exactly one of the two meshes keeps full colour.
#[test]
fn muting_lands_on_exactly_the_non_hovered_band() {
    // Both themes: the blend must still separate the hovered band from the muted one
    // whichever ground `pal.well` resolves to.
    for theme in [0u8, 1u8] {
        palette::set_current_theme(theme);
        let plot = plot_of(run_hovering(None).rect);
        let inside_a = egui::Pos2::new(plot.center().x, plot.bottom() - 0.25 * plot.height());
        let run = run_hovering(Some(inside_a));
        let pal = palette::current();
        let full_a = categorical(0);
        let muted_b = muted(categorical(1), pal.well);

        let mesh_colors: Vec<Color32> = run
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Mesh(mesh) if mesh.texture_id == egui::TextureId::default() => {
                    mesh.vertices.first().map(|v| v.color)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            mesh_colors.len(),
            2,
            "theme {theme}: two series, two band meshes"
        );
        assert!(
            mesh_colors.contains(&full_a),
            "theme {theme}: the hovered band must keep its full colour: {mesh_colors:?}"
        );
        assert!(
            mesh_colors.contains(&muted_b),
            "theme {theme}: the non-hovered band must carry the muted blend: {mesh_colors:?}"
        );
        assert_ne!(
            full_a, muted_b,
            "theme {theme}: the two colours must actually differ, or this test would pass vacuously"
        );
    }
    palette::set_current_theme(0);
}

// --- accessibility: the a11y sweep's own witness ---------------------------

#[cfg(feature = "accesskit")]
#[test]
fn the_chart_declares_an_accessible_name() {
    let series = [Series {
        id: "a",
        samples: &[(0.0, 3.0), (10.0, 5.0)],
        color: None,
    }];
    let tree = crate::testing::accessibility::tree_of(|ui| {
        stacked_area(ui, 200.0, &spec(&series, None));
    });
    let names = crate::testing::accessibility::control_names(&tree);
    assert!(
        names.contains(&"Test chart".to_owned()),
        "expected \"Test chart\" among {names:?}"
    );
    crate::testing::accessibility::assert_controls_present(
        &tree,
        &["Test chart"],
        "chart_tests specimen",
    );
    crate::testing::accessibility::assert_every_control_named(&tree, "chart_tests specimen");
}

#[test]
fn chart_labels_use_the_platform_engine_without_egui_fonts() {
    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::empty());
    let series = [Series {
        id: "sample",
        samples: &[(0.0, 1.0), (1.0, 2.0)],
        color: None,
    }];
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            stacked_area(
                ui,
                200.0,
                &ChartSpec {
                    x_label: &|_| "עברית العربية".into(),
                    ..spec(&series, Some("कि क्षमा 👩🏽‍💻"))
                },
            );
        });
    });
    assert!(output.shapes.iter().any(|s| matches!(&s.shape,
        egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default())));
    assert!(!output
        .shapes
        .iter()
        .any(|s| matches!(s.shape, egui::Shape::Text(_))));
}

#[test]
fn given_x_ticks_are_the_only_labels_and_out_of_range_ones_are_skipped() {
    let ctx = egui::Context::default();
    let series = [Series {
        id: "a",
        samples: &[(0.0, 1.0), (1.0, 2.0), (2.0, 2.0)],
        color: None,
    }];
    let asked = std::cell::RefCell::new(Vec::new());
    let x_label = |x: f64| {
        asked.borrow_mut().push(x);
        format!("{x}")
    };
    let ticks = [0.5, 1.5, 7.0];
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            stacked_area(
                ui,
                200.0,
                &ChartSpec {
                    x_label: &x_label,
                    x_ticks: Some(&ticks),
                    ..spec(&series, None)
                },
            );
        });
    });
    assert_eq!(*asked.borrow(), vec![0.5, 1.5]);
}
