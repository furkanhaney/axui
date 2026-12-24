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

use egui::{Color32, ColorImage, Vec2};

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

/// Group RGBA bytes straight into premultiplied [`Color32`]s — valid ONLY when every pixel
/// is a fixed point of premultiplication (`a == 255`, or all channels 0).
fn regroup(w: usize, h: usize, rgba: &[u8]) -> ColorImage {
    debug_assert_eq!(rgba.len(), w * h * 4);
    let pixels: Vec<Color32> = rgba
        .chunks_exact(4)
        .map(|pixel| premultiplied_pixel([pixel[0], pixel[1], pixel[2], pixel[3]]))
        .collect();
    ColorImage {
        size: [w, h],
        source_size: Vec2::new(w as f32, h as f32),
        pixels,
    }
}

/// Whether every pixel is opaque or all zero, and so the same premultiplied.
///
/// Branchless, not `.all(…)`: the early exit defeats the vectorizer and turns a ~4 ms
/// sweep into a scalar per-pixel loop. A buffer that is neither pays one full sweep before
/// the exact path, which is acceptable because photographs and masks are the common case.
fn keeps_its_bytes(rgba: &[u8]) -> bool {
    rgba.chunks_exact(4).fold(true, |all, c| {
        let pixel = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        all & (pixel >= 0xff00_0000 || pixel == 0)
    })
}

/// Build a [`ColorImage`], taking the zero-math path when the buffer is fully opaque, or
/// opaque in some places and all zero in the others, as a mask is.
///
/// Exact for every input: semi-transparent buffers fall back to
/// `ColorImage::from_rgba_unmultiplied` unchanged. The opacity scan touches one byte in
/// four and is an order of magnitude cheaper than the conversion it avoids.
#[must_use]
/// Convert an RGBA buffer to a [`ColorImage`], taking the fast path when every pixel is
/// opaque.
///
/// Opacity is detected with a branchless AND-reduce over the alpha bytes rather than
/// `.all(|c| c[3] == 255)`. The early-exit form defeats the vectorizer and turns a ~4 ms
/// sweep into a scalar per-pixel loop — the kind of regression that never shows up in a
/// unit test and shows up immediately in a frame budget. A buffer that turns out not to be
/// opaque pays one full sweep before taking the exact path, which is the right trade here
/// because opaque is overwhelmingly the common case.
pub fn color_image_auto(w: usize, h: usize, rgba: &[u8]) -> ColorImage {
    if keeps_its_bytes(rgba) {
        regroup(w, h, rgba)
    } else {
        ColorImage::from_rgba_unmultiplied([w, h], rgba)
    }
}

/// Build a [`ColorImage`] from a buffer the caller GUARANTEES is all-opaque-or-all-zero
/// per pixel (mask and guide buffers are, by construction). No scan, no per-pixel math.
///
/// Passing a buffer with genuine partial alpha here displays wrong (darker fringes) —
/// that is why the contract is asserted in debug builds rather than trusted silently.
#[must_use]
/// [`color_image_auto`] for a caller that already knows every pixel is either fully opaque
/// or entirely zero — a mask, a rendered tile — skipping the detection sweep.
///
/// The contract is checked by `debug_assert!`, so a buffer that breaks it fails loudly in
/// tests and is simply wrong in release. Use [`color_image_auto`] when unsure; the sweep is
/// cheaper than a wrong image.
pub fn color_image_opaque_or_zero(w: usize, h: usize, rgba: &[u8]) -> ColorImage {
    debug_assert!(
        rgba.chunks_exact(4)
            .all(|c| c[3] == 255 || c.iter().all(|&b| b == 0)),
        "color_image_opaque_or_zero: buffer breaks the opaque-or-zero contract"
    );
    regroup(w, h, rgba)
}

/// Build a [`ColorImage`] by RECLAIMING an owned opaque RGBA buffer — no allocation, no
/// copy, just the opacity scan.
///
/// This exists because the conversion cost is not the loop, it is the fresh 63 MB
/// allocation: an isolated micro-benchmark on the workstation put a plain 63 MB
/// `Vec` clone at ~36 ms (page-fault floor), which is where the "fast" copying path's
/// time actually went. Reusing the decode's own buffer removes the allocation entirely,
/// leaving the ~5 ms alpha scan as the whole cost.
///
/// Falls back to the exact copying path when the buffer has real alpha or its capacity
/// is not reclaimable in place.
#[must_use]
#[allow(
    unsafe_code,
    reason = "the one Vec reinterpretation that removes the 63 MB per-frame allocation; \
              the SAFETY comment inside carries the full layout argument"
)]
/// [`color_image_auto`] that reuses the caller's allocation instead of copying it, when the
/// buffer is fully opaque and its length and capacity both divide by four.
///
/// Saves a full-image copy on the hot path — a large tile is megabytes. Any buffer failing
/// the preconditions falls back to [`color_image_auto`], so the fast path is an
/// optimisation and never a contract the caller has to prove.
pub fn color_image_from_opaque_rgba_vec(w: usize, h: usize, rgba: Vec<u8>) -> ColorImage {
    debug_assert_eq!(rgba.len(), w * h * 4);
    if !keeps_its_bytes(&rgba) || rgba.len() != w * h * 4 || !rgba.capacity().is_multiple_of(4) {
        return color_image_auto(w, h, &rgba);
    }
    let mut rgba = std::mem::ManuallyDrop::new(rgba);
    let (ptr, len, cap) = (rgba.as_mut_ptr(), rgba.len(), rgba.capacity());
    // SAFETY: `Color32` is `#[repr(C)]` over `[u8; 4]` — size 4, align 1 — so:
    // - the pointer cast cannot misalign (align 1 accepts any address);
    // - `len` and `cap` are both multiples of 4 (checked above), so `len/4` elements fit
    //   exactly and the reclaimed capacity covers the same bytes;
    // - the allocation layout is unchanged: `cap` u8s (size `cap`, align 1) vs `cap/4`
    //   Color32s (size `cap`, align 1) — identical, so the eventual dealloc is valid;
    // - every pixel was verified `a == 255` or all zero, for which unmultiplied and premultiplied
    //   RGBA are the same bytes, so reinterpreting is the exact conversion.
    let pixels = unsafe { Vec::from_raw_parts(ptr.cast::<Color32>(), len / 4, cap / 4) };
    ColorImage {
        size: [w, h],
        source_size: Vec2::new(w as f32, h as f32),
        pixels,
    }
}

#[cfg(test)]
mod pixels_tests {
    use super::*;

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
        let regrouped_bytes: Vec<u8> = fast
            .pixels
            .iter()
            .flat_map(egui::Color32::to_array)
            .collect();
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
