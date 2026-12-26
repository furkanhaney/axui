use super::{gray_tier, DARK, LIGHT};
#[cfg(feature = "egui")]
use egui::Color32;

fn contrast(a: Color32, b: Color32) -> f32 {
    let lin = |c: u8| {
        let v = f32::from(c) / 255.0;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let lum = |c: Color32| 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b());
    let (hi, lo) = {
        let (x, y) = (lum(a), lum(b));
        (x.max(y), x.min(y))
    };
    (hi + 0.05) / (lo + 0.05)
}

/// `gray_tier` is a ramp of SURFACES and INK in one function, and the boundary between
/// them is invisible at a call site: `0x5a` and `0x60` look like neighbouring shades and
/// are a border colour and a text colour respectively. `layers_ui`'s off-state layer name
/// asked for `0x5a`, got `edge`, and rendered at 1.11:1 on the Tab S7 — a layer nobody
/// could read, hence nobody could choose (owner, 0.54.0, 2026-08-13).
///
/// This pins the boundary in both themes so the next caller reaching for a "dim" tier is
/// told, by a failing test rather than by a tablet, where ink stops.
#[test]
fn ink_tiers_are_readable_and_surface_tiers_are_not() {
    for (name, p) in [("dark", &DARK), ("light", &LIGHT)] {
        for level in [0x60_u8, 0x86, 0x98, 0xd0, 0xff] {
            let ratio = contrast(gray_tier(p, level), p.panel);
            assert!(
                ratio >= 4.5,
                "{name}: gray_tier({level:#04x}) is an INK tier but renders {ratio:.2}:1 \
                 on panel — text at this tier would be unreadable",
            );
        }
        for level in [0x00_u8, 0x1c, 0x2c, 0x5f] {
            let ratio = contrast(gray_tier(p, level), p.panel);
            assert!(
                ratio < 4.5,
                "{name}: gray_tier({level:#04x}) is a SURFACE tier (borders, wells) yet \
                 reads {ratio:.2}:1 — if this is now ink, move the band boundary \
                 deliberately and say so here",
            );
        }
    }
}
