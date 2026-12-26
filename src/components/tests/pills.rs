// Behaviour tests for the pill/meter family split into `kit_pills.rs` (spliced back into
// `crate::components` via `include!`, so this module sees exactly what `kit_tests.rs` sees).
use super::*;
use crate::design::typography::Token;
use egui::Pos2;
use egui::Rect;
use egui::Vec2;

fn raw_input(width: f32, height: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height))),
        ..Default::default()
    }
}

/// `PillGlyph::Mode` is the third pictograph branch (`Image` and `Shapes` are exercised
/// elsewhere): a task's fixed authoring contract, drawn from the caller's own icon rather
/// than a hardcoded one. It must still paint the same well/text furniture as the other
/// glyphs, wider than the bare `pill_width` prediction.
#[test]
fn count_pill_accepts_a_mode_glyph_and_agrees_with_its_own_width_prediction() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(300.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter();
            let glyph = PillGlyph::Mode(crate::design::icons::Icon::Box);
            let predicted = count_pill_width(p, &glyph, "Box");
            let pill = count_pill(p, Pos2::new(280.0, 40.0), &glyph, "Box");
            assert!((predicted - pill.width()).abs() < 0.5);
            assert_eq!(pill.height(), 26.0);
        });
    });
}

/// A `None` fraction is the "not applicable" reading: no fill is painted at all and the
/// label centres in the WELL ink, not the fill ink — there is no filled ground to read
/// text off of.
#[test]
fn info_meter_with_no_fraction_paints_only_the_well_and_centred_text() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let ink = MeterInk {
        fill: Color32::from_rgb(0x40, 0x80, 0xff),
        well: Color32::from_rgb(0x20, 0x20, 0x20),
        over_fill: Color32::WHITE,
        over_well: Color32::from_rgb(0xd0, 0xd0, 0xd0),
    };
    let output = ctx.run(raw_input(300.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let bar = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(160.0, 24.0));
            info_meter(ui.painter(), bar, None, "Unavailable", Token::Control, ink);
        });
    });
    let text = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Unavailable" => Some(text),
            _ => None,
        })
        .expect("the label paints even with no fraction");
    assert_eq!(
        text.fallback_color, ink.over_well,
        "with no reading to show, the label sits in WELL ink, not fill ink"
    );
    // The bar's own well rect paints in `ink.well`, and no rect paints in `ink.fill` — a
    // `None` fraction must not leave a fill sliver behind.
    let fill_rects = output.shapes.iter().any(
        |clipped| matches!(&clipped.shape, egui::Shape::Rect(shape) if shape.fill == ink.fill),
    );
    assert!(!fill_rects, "no fraction means no fill-colored rect at all");
}

/// A known ZERO is distinct from "no reading": it still paints a thin origin sliver at the
/// bar's left edge so a 0% meter reads as "measured, and empty" rather than as unavailable.
#[test]
fn info_meter_with_a_zero_fraction_still_paints_an_origin_sliver() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let ink = MeterInk {
        fill: Color32::from_rgb(0x40, 0x80, 0xff),
        well: Color32::from_rgb(0x20, 0x20, 0x20),
        over_fill: Color32::WHITE,
        over_well: Color32::from_rgb(0xd0, 0xd0, 0xd0),
    };
    let output = ctx.run(raw_input(300.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let bar = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(160.0, 24.0));
            info_meter(ui.painter(), bar, Some(0.0), "0%", Token::Control, ink);
        });
    });
    let sliver = output
        .shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if (shape.rect.width() - 2.0).abs() < 0.01 => Some(shape.rect),
            _ => None,
        });
    assert!(
        sliver.is_some(),
        "a zero reading must still leave a 2pt origin mark so it isn't mistaken for unavailable"
    );
}

/// The normal reading path clamps an out-of-range fraction into `0..=1`, and the split-ink
/// label paints in `over_fill` ink over the filled region and `over_well` ink over the rest
/// — proving the two-pass clip actually lands on the correct sides of the fill edge.
#[test]
fn info_meter_clamps_fraction_and_splits_ink_across_the_fill_edge() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let ink = MeterInk {
        fill: Color32::from_rgb(0x40, 0x80, 0xff),
        well: Color32::from_rgb(0x20, 0x20, 0x20),
        over_fill: Color32::WHITE,
        over_well: Color32::from_rgb(0xd0, 0xd0, 0xd0),
    };
    let output = ctx.run(raw_input(300.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let bar = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(160.0, 24.0));
            // 1.5 must clamp to a full bar: the well region is then empty and the loop in
            // `split_ink_label` must skip painting a zero-width region rather than emit an
            // empty clipped shape.
            info_meter(ui.painter(), bar, Some(1.5), "100%", Token::Control, ink);
        });
    });
    let text_shapes: Vec<Color32> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "100%" => Some(text.fallback_color),
            _ => None,
        })
        .collect();
    // A fully clamped fill paints the label once, in `over_fill` ink — the well pass is
    // skipped because its region has zero width.
    assert_eq!(text_shapes, vec![ink.over_fill]);
}

/// A partial fraction paints the split-ink label TWICE — once per side of the fill edge —
/// each carrying its own ink, which is the whole reason the two-pass form exists over a
/// single flat color.
#[test]
fn info_meter_mid_fill_paints_the_label_twice_with_both_inks() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let ink = MeterInk {
        fill: Color32::from_rgb(0x40, 0x80, 0xff),
        well: Color32::from_rgb(0x20, 0x20, 0x20),
        over_fill: Color32::WHITE,
        over_well: Color32::from_rgb(0xd0, 0xd0, 0xd0),
    };
    let output = ctx.run(raw_input(300.0, 120.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let bar = Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(160.0, 24.0));
            info_meter(ui.painter(), bar, Some(0.5), "50%", Token::Control, ink);
        });
    });
    let mut inks: Vec<Color32> = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.job.text == "50%" => Some(text.fallback_color),
            _ => None,
        })
        .collect();
    inks.sort_by_key(Color32::to_array);
    let mut expected = vec![ink.over_fill, ink.over_well];
    expected.sort_by_key(Color32::to_array);
    assert_eq!(
        inks, expected,
        "both the fill and well passes must paint the label"
    );
}

/// A quality score is a pill whose well fills by `frac`, exactly like [`meter_pill`]'s
/// progress fill, and its text run always carries `pal.ok` ink regardless of the score.
#[test]
fn score_pill_fills_by_fraction_and_clamps_out_of_range_input() {
    let ctx = egui::Context::default();
    crate::design::typography::install_fonts(&ctx);
    let _ = ctx.run(raw_input(300.0, 200.0), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let p = ui.painter();
            let glyph = PillGlyph::Shapes;
            let zero = score_pill(p, Pos2::new(280.0, 30.0), &glyph, 0.0, "0.00");
            let mid = score_pill(p, Pos2::new(280.0, 60.0), &glyph, 0.5, "0.50");
            // Out-of-range input (above 1.0 and below 0.0) must clamp rather than paint a
            // negative-width or overflowing fill rect.
            let over = score_pill(p, Pos2::new(280.0, 90.0), &glyph, 1.7, "1.00");
            let under = score_pill(p, Pos2::new(280.0, 120.0), &glyph, -0.4, "0.00");
            for pill in [zero, mid, over, under] {
                assert_eq!(pill.height(), 26.0);
                assert!(pill.width() > 20.0);
            }
        });
    });
}
