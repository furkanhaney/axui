//! What of `pixels` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::{Color32, ColorImage, Vec2};

/// Group RGBA bytes straight into premultiplied [`Color32`]s — valid ONLY when every pixel
/// is a fixed point of premultiplication (`a == 255`, or all channels 0).
pub(super) fn regroup(w: usize, h: usize, rgba: &[u8]) -> ColorImage {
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

/// Whether every pixel is opaque or all zero, and so the same premultiplied.
///
/// Branchless, not `.all(…)`: the early exit defeats the vectorizer and turns a ~4 ms
/// sweep into a scalar per-pixel loop. A buffer that is neither pays one full sweep before
/// the exact path, which is acceptable because photographs and masks are the common case.
pub(super) fn keeps_its_bytes(rgba: &[u8]) -> bool {
    rgba.chunks_exact(4).fold(true, |all, c| {
        let pixel = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        all & (pixel >= 0xff00_0000 || pixel == 0)
    })
}
