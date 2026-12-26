use super::instance_accent;
use egui::Color32;

#[test]
fn index_zero_is_exactly_the_base_color() {
    let base = Color32::from_rgb(0xd2, 0x3a, 0x2b);
    assert_eq!(instance_accent(base, 0), base);
}

#[test]
fn deterministic_same_input_same_output() {
    let base = Color32::from_rgb(0x40, 0x90, 0xc0);
    assert_eq!(instance_accent(base, 3), instance_accent(base, 3));
    assert_eq!(instance_accent(base, 7), instance_accent(base, 7));
}

#[test]
fn bounded_deviation_from_the_class_color() {
    let base = Color32::from_rgb(0x80, 0x40, 0x40);
    let base_hsva = egui::ecolor::Hsva::from(base);
    for index in 1..64 {
        let accented = instance_accent(base, index);
        let hsva = egui::ecolor::Hsva::from(accented);
        assert!(
            (hsva.v - base_hsva.v).abs() <= 0.10 + 1e-4,
            "index {index}: value drifted {} beyond the ±10% band",
            (hsva.v - base_hsva.v).abs()
        );
        // hue is untouched — class identity stays obvious
        assert!((hsva.h - base_hsva.h).abs() < 1e-4 || base_hsva.s < 1e-4);
    }
}

#[test]
fn distinct_indices_mostly_separate() {
    let base = Color32::from_rgb(0x60, 0x60, 0x60);
    let c1 = instance_accent(base, 1);
    let c2 = instance_accent(base, 2);
    assert_ne!(c1, c2, "index 1 and 2 must not collide");
}

/// `bounded_deviation_from_the_class_color` only pins an UPPER bound (`<= 0.10 + eps`), so a
/// specimen that shrinks the actual band (e.g. hardcodes a much smaller swing) trivially stays
/// under that ceiling and is never caught by it. Likewise nothing else in this file checks the
/// saturation channel's magnitude, only that value stays in range — so a specimen that dropped
/// the documented "half-strength on saturation" factor (moving saturation the SAME amount as
/// value, not half) changes real output with no test noticing.
///
/// This derives the expected value/saturation shift from the constants the doc comment
/// actually publishes — a ±10% band and the golden-ratio conjugate `(sqrt(5) - 1) / 2` used to
/// spread indices — computed independently in `f64` here, never copied from `palette.rs`'s own
/// `BAND`/`GOLDEN_CONJUGATE` literals or from a value read off `instance_accent`'s output. Hue
/// is left untouched by construction (only `v`/`s` are perturbed), matching the "hue is
/// untouched" comment on `bounded_deviation_from_the_class_color`.
#[test]
fn deviation_matches_the_published_band_and_golden_ratio_closed_form() {
    let band: f64 = 0.10; // the doc comment's "small ±10% band" on value
    let golden_conjugate: f64 = (5.0_f64.sqrt() - 1.0) / 2.0; // the golden-ratio conjugate

    for base in [
        Color32::from_rgb(0x80, 0x40, 0x40),
        Color32::from_rgb(0x20, 0xa0, 0xd0),
        Color32::from_rgb(0xe0, 0xe0, 0xe0),
    ] {
        let base_hsva = egui::ecolor::Hsva::from(base);
        for index in 1..48usize {
            let t = (index as f64 * golden_conjugate).fract();
            let delta = (t - 0.5) * 2.0 * band;
            let expected_v = (f64::from(base_hsva.v) + delta).clamp(0.0, 1.0) as f32;
            // Half-strength: saturation moves at HALF the value delta, per the doc comment.
            let expected_s = (f64::from(base_hsva.s) + delta * 0.5).clamp(0.0, 1.0) as f32;

            let actual = instance_accent(base, index);
            let actual_hsva = egui::ecolor::Hsva::from(actual);

            assert!(
                (actual_hsva.v - expected_v).abs() < 0.01,
                "base {base:?} index {index}: value {} != closed-form {expected_v} \
                 (the band width or the golden-ratio spreading constant drifted)",
                actual_hsva.v
            );
            assert!(
                (actual_hsva.s - expected_s).abs() < 0.01,
                "base {base:?} index {index}: saturation {} != closed-form {expected_s} \
                 (the half-strength-on-saturation formula drifted)",
                actual_hsva.s
            );
        }
    }
}

/// The same as egui's own arithmetic, greys and black included.
#[test]
fn it_is_what_egui_would_make() {
    for base in [
        [0x80, 0x40, 0x40],
        [0x40, 0x90, 0xc0],
        [0x60; 3],
        [0; 3],
        [255; 3],
        [5, 0, 200],
    ] {
        let base = Color32::from_rgb(base[0], base[1], base[2]);
        for index in 1..40 {
            let delta = ((index as f32 * 0.618_034).fract() - 0.5) * 0.2;
            let mut hsva = egui::ecolor::Hsva::from(base);
            hsva.v = (hsva.v + delta).clamp(0.0, 1.0);
            hsva.s = (hsva.s + delta * 0.5).clamp(0.0, 1.0);
            let own = instance_accent(base, index).to_array();
            let theirs = Color32::from(hsva).to_array();
            let near = own.iter().zip(theirs).all(|(a, b)| a.abs_diff(b) <= 1);
            assert!(near, "{base:?} {index}: {own:?} against {theirs:?}");
        }
    }
}
