//! Fast RGBA → [`ColorImage`] construction for the frame-transition hot path.
//!
//! `ColorImage::from_rgba_unmultiplied` alpha-multiplies every pixel (three integer
//! multiplies + rounding each). On a 5312×2988 frame that measured **~111 ms mean, 1.4 s
//! max on the UI thread** (`ATLAS_NAV_TIMING`, 2026-08-14) — the single largest UI-thread
//! cost of showing the next frame. But the buffers Studio actually uploads are almost never
//! *using* alpha: a decoded photograph is opaque, and a class-mask buffer is
//! all-zero-or-opaque by construction. For any pixel with `a == 255`, or with all four
//! channels zero, premultiplication is the identity — so the conversion is a plain
//! reinterpretation of the bytes, and the copy vectorizes to memcpy class.
//!
//! Three entry points, because the caller's *knowledge* differs:
//!
//! - [`premultiplied_pixel`] — reinterprets one already-premultiplied RGBA sample exactly,
//!   without applying alpha a second time. For measured pixels and view transforms whose
//!   channel bytes are themselves the data.
//! - [`color_image_auto`] — scans the alpha channel (cheap, vectorizes) and takes the fast
//!   path only when every pixel is opaque; anything else falls back to the exact
//!   `from_rgba_unmultiplied`. For buffers of unknown provenance (decoded task images —
//!   a PNG frame with real alpha still displays correctly, just at the old speed).
//! - [`color_image_opaque_or_zero`] — no scan; the CALLER guarantees every pixel is either
//!   fully opaque or fully zero. For mask/guide buffers built by `Mask::to_rgba` /
//!   `base_rgba`, which write exactly that. Debug builds verify the contract.
use crate::design::palette::Color32;
#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// Pack one already-premultiplied RGBA sample without changing any channel byte.
///
/// This is the single-pixel counterpart to the fast image regrouping below. It is deliberately
/// distinct from [`crate::components::color::to_color32`], whose input is straight RGBA and therefore
/// must be premultiplied during conversion. Use this only when the caller's bytes already obey
/// the premultiplied contract (`r`, `g`, and `b` are each no greater than `a`).
#[must_use]
#[inline]
pub fn premultiplied_pixel(rgba: [u8; 4]) -> Color32 {
    Color32::from_rgba_premultiplied(rgba[0], rgba[1], rgba[2], rgba[3])
}

#[cfg(all(test, feature = "egui"))]
mod pixels_tests {
    use super::*;
    use egui::ColorImage;

    /// Measured pixels and view transforms already carry premultiplied channels. The boundary
    /// must preserve those bytes at the two alpha endpoints, the smallest nonzero alpha, and a
    /// representative intermediate alpha rather than applying premultiplication again.
    #[test]
    fn premultiplied_pixel_preserves_every_channel_byte_exactly() {
        for rgba in [
            [0, 0, 0, 0],
            [0, 1, 1, 1],
            [0x20, 0x40, 0x60, 0x80],
            [0x17, 0x63, 0xc9, 0xff],
        ] {
            assert_eq!(premultiplied_pixel(rgba).to_array(), rgba);
        }
    }

    /// The fast path and the exact path agree on an opaque buffer — the identity claim
    /// the whole module rests on, checked instead of asserted.
    #[test]
    fn opaque_fast_path_matches_from_rgba_unmultiplied() {
        let rgba: Vec<u8> = (0..16u8 * 4)
            .map(|i| if i % 4 == 3 { 255 } else { i })
            .collect();
        let fast = color_image_auto(4, 4, &rgba);
        let exact = ColorImage::from_rgba_unmultiplied([4, 4], &rgba);
        assert_eq!(fast.pixels, exact.pixels);
        assert_eq!(fast.size, exact.size);
        let regrouped_bytes: Vec<u8> = fast.pixels.iter().flat_map(Color32::to_array).collect();
        assert_eq!(regrouped_bytes, rgba);
    }

    /// A single semi-transparent pixel routes the whole buffer to the exact path.
    #[test]
    fn semi_alpha_falls_back_to_exact() {
        let mut rgba = vec![255u8; 4 * 4 * 4];
        rgba[7] = 128; // second pixel: a=128
        let auto = color_image_auto(4, 4, &rgba);
        let exact = ColorImage::from_rgba_unmultiplied([4, 4], &rgba);
        assert_eq!(auto.pixels, exact.pixels);
    }

    /// The reclaiming path produces byte-identical pixels to the exact conversion, and
    /// the capacity/alpha guards route every non-reclaimable buffer to the fallback.
    #[test]
    fn owned_vec_path_matches_exact_and_guards_fall_back() {
        let rgba: Vec<u8> = (0..8u8 * 4)
            .map(|i| if i % 4 == 3 { 255 } else { i.wrapping_mul(7) })
            .collect();
        let exact = ColorImage::from_rgba_unmultiplied([4, 2], &rgba);
        let fast = color_image_from_opaque_rgba_vec(4, 2, rgba.clone());
        assert_eq!(fast.pixels, exact.pixels);

        let mut semi = rgba;
        semi[3] = 9; // first pixel semi-transparent → fallback path
        let exact = ColorImage::from_rgba_unmultiplied([4, 2], &semi);
        let fell_back = color_image_from_opaque_rgba_vec(4, 2, semi);
        assert_eq!(fell_back.pixels, exact.pixels);
    }

    /// Zero pixels are fixed points too: an all-zero-or-opaque mask buffer converts
    /// identically through the contract path.
    #[test]
    fn opaque_or_zero_matches_exact_on_mask_shaped_buffers() {
        let mut rgba = vec![0u8; 4 * 4 * 4];
        for px in rgba.chunks_exact_mut(4).step_by(2) {
            px.copy_from_slice(&[10, 200, 30, 255]);
        }
        let fast = color_image_opaque_or_zero(4, 4, &rgba);
        let exact = ColorImage::from_rgba_unmultiplied([4, 4], &rgba);
        assert_eq!(fast.pixels, exact.pixels);
        assert!(keeps_its_bytes(&rgba));
        assert_eq!(color_image_auto(4, 4, &rgba).pixels, exact.pixels);
        // Clear, but not zero: its colour has to go.
        rgba[4] = 9;
        assert!(!keeps_its_bytes(&rgba));
    }
}
