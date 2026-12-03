//! Single-line LTR Indic text, shaped before rasterization.
//!
//! egui 0.33 lays out Unicode characters independently. Supplying a font alone
//! cannot reorder matras or form conjuncts. This opt-in path applies OpenType
//! substitutions/positioning with rustybuzz, then rasterizes those exact glyph
//! IDs with fontdue. It is not a bidi paragraph or editable-text implementation.
//!
//! Use the same [`ShapedRun`](crate::design::typography::shaped::ShapedRun) for measurement and painting. The original UTF-8
//! text and each glyph's cluster range survive shaping; no transliteration,
//! replacement characters, or synthetic timing boundaries enter the string.

use egui::{
    Color32, ColorImage, Context, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2,
};
use std::{
    collections::VecDeque,
    ops::Range,
    sync::{Arc, OnceLock},
};

const DEVANAGARI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-devanagari"));
const TAMIL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-tamil"));
const GURMUKHI: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/noto-sans-gurmukhi"));
const CACHE_LIMIT: usize = 128;
const CACHE_PIXELS: usize = 4_194_304;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Face {
    Latin,
    Devanagari,
    Tamil,
    Gurmukhi,
}
impl Face {
    fn index(self) -> usize {
        self as usize
    }
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Latin => super::INTER_REGULAR_BYTES,
            Self::Devanagari => DEVANAGARI,
            Self::Tamil => TAMIL,
            Self::Gurmukhi => GURMUKHI,
        }
    }
    fn font(self) -> &'static fontdue::Font {
        static FONTS: OnceLock<[fontdue::Font; 4]> = OnceLock::new();
        &FONTS.get_or_init(|| {
            [Self::Latin, Self::Devanagari, Self::Tamil, Self::Gurmukhi].map(|f| {
                fontdue::Font::from_bytes(f.bytes(), fontdue::FontSettings::default())
                    .expect("bundled static font is valid")
            })
        })[self.index()]
    }
}

fn script(c: char) -> Option<Face> {
    match c as u32 {
        0x0900..=0x097f | 0xa8e0..=0xa8ff => Some(Face::Devanagari),
        0x0b80..=0x0bff => Some(Face::Tamil),
        0x0a00..=0x0a7f => Some(Face::Gurmukhi),
        _ => None,
    }
}

/// Whether this string contains a script handled by this opt-in renderer.
pub fn needs_shaping(text: &str) -> bool {
    text.chars().any(|c| script(c).is_some())
}

/// A measured, rasterized run. Painting uses this exact layout and texture.
///
/// The cache is per egui context and bounded to 128 recently used runs and 16 MiB of RGBA texels. Keeping
/// an `Arc` alive also keeps its texture alive even after cache eviction.
pub struct ShapedRun {
    text: Arc<str>,
    size: Vec2,
    baseline: f32,
    advance: f32,
    ink_bounds: Rect,
    clusters: Vec<Range<usize>>,
    texture: TextureHandle,
}
impl ShapedRun {
    /// Original, unmodified UTF-8 input.
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Layout and paint extent in egui points, including glyph overhangs.
    pub fn size(&self) -> Vec2 {
        self.size
    }
    /// Distance from top edge to the common baseline, in egui points.
    pub fn baseline(&self) -> f32 {
        self.baseline
    }
    /// Horizontal pen advance, before adding ink overhangs, in egui points.
    pub fn advance(&self) -> f32 {
        self.advance
    }
    /// Nonempty glyph ink bounds relative to the measured top-left.
    /// `size()` also includes font ascent/descent and horizontal advance.
    pub fn ink_bounds(&self) -> Rect {
        self.ink_bounds
    }
    /// Original UTF-8 byte range for each shaped glyph, in visual order.
    /// Multiple glyphs can share one cluster; conjuncts need not map one-to-one
    /// to characters. These ranges are not syllable or timing boundaries.
    pub fn clusters(&self) -> &[Range<usize>] {
        &self.clusters
    }
    /// Paint at the measured top-left with the supplied text color.
    pub fn paint(&self, painter: &Painter, top_left: Pos2, color: Color32) {
        painter.image(
            self.texture.id(),
            Rect::from_min_size(top_left, self.size),
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    }
}

#[derive(Clone, PartialEq)]
struct Key {
    text: String,
    size: u32,
    scale: u32,
}
#[derive(Clone, Default)]
struct Cache(VecDeque<(Key, Arc<ShapedRun>)>);

/// Shape a single LTR Indic line at `font_size` egui points.
///
/// Returns `None` for text without these scripts, unsupported glyphs, multiline
/// text, invalid dimensions, or a run exceeding the bounded raster budget.
/// Callers retain their ordinary egui path for `None`. This API does not claim
/// to shape Arabic, bidirectional paragraphs, or arbitrary mixed-script text.
/// Latin segments use the kit's bundled Inter; Indic segments use Noto.
pub fn layout(ctx: &Context, text: &str, font_size: f32) -> Option<Arc<ShapedRun>> {
    if !needs_shaping(text) || text.len() > 4096 || text.contains(['\n', '\r']) {
        return None;
    }
    let scale = ctx.pixels_per_point();
    if !font_size.is_finite()
        || !scale.is_finite()
        || font_size <= 0.0
        || scale <= 0.0
        || font_size * scale > 512.0
    {
        return None;
    }
    let key = Key {
        text: text.to_owned(),
        size: font_size.to_bits(),
        scale: scale.to_bits(),
    };
    let cache_id = Id::new("atlas-kit-shaped-text-v1");
    if let Some(hit) = ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<Cache>(cache_id);
        let i = cache.0.iter().position(|(k, _)| k == &key)?;
        let entry = cache.0.remove(i)?;
        let hit = entry.1.clone();
        cache.0.push_back(entry);
        Some(hit)
    }) {
        return Some(hit);
    }
    let raster = rasterize(text, font_size * scale)?;
    let size = Vec2::new(raster.width as f32 / scale, raster.height as f32 / scale);
    let pixels = raster
        .alpha
        .into_iter()
        .map(Color32::from_white_alpha)
        .collect();
    let texture = ctx.load_texture(
        "kit-shaped-text",
        ColorImage::new([raster.width, raster.height], pixels),
        TextureOptions::LINEAR,
    );
    let run = Arc::new(ShapedRun {
        text: Arc::from(text),
        size,
        baseline: raster.baseline / scale,
        advance: raster.advance / scale,
        ink_bounds: Rect::from_min_max(
            raster.ink_bounds.min / scale,
            raster.ink_bounds.max / scale,
        ),
        clusters: raster.clusters,
        texture,
    });
    ctx.data_mut(|d| {
        let cache = d.get_temp_mut_or_default::<Cache>(cache_id);
        while cache.0.len() >= CACHE_LIMIT
            || cache
                .0
                .iter()
                .map(|(_, r)| {
                    let [w, h] = r.texture.size();
                    w * h
                })
                .sum::<usize>()
                + raster.width * raster.height
                > CACHE_PIXELS
        {
            cache.0.pop_front();
        }
        cache.0.push_back((key, run.clone()));
    });
    Some(run)
}

struct Glyph {
    face: Face,
    id: u16,
    x: f32,
    y: f32,
    cluster: Range<usize>,
}
struct Geometry {
    glyphs: Vec<Glyph>,
    advance: f32,
    ascent: f32,
    descent: f32,
}

// Script changes select a face; combining marks/joiners stay with the preceding
// face. Common spaces and punctuation can safely stay in the current run.
fn segments(text: &str) -> Vec<(Face, Range<usize>)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut current = Face::Latin;
    for (i, c) in text.char_indices() {
        let face = script(c).unwrap_or_else(|| {
            if c.is_ascii_alphabetic()
                || (c.is_alphabetic() && !(0x0300..=0x036f).contains(&(c as u32)))
            {
                Face::Latin
            } else {
                current
            }
        });
        if face != current {
            if start < i {
                out.push((current, start..i));
            }
            start = i;
            current = face;
        }
    }
    if start < text.len() {
        out.push((current, start..text.len()));
    }
    out
}

fn shape(text: &str, pixels: f32) -> Option<Geometry> {
    let mut result = Geometry {
        glyphs: Vec::new(),
        advance: 0.0,
        ascent: 0.0,
        descent: 0.0,
    };
    for (font, range) in segments(text) {
        let face = rustybuzz::Face::from_slice(font.bytes(), 0)?;
        let unit = pixels / face.units_per_em() as f32;
        result.ascent = result.ascent.max(f32::from(face.ascender()) * unit);
        result.descent = result.descent.max(-f32::from(face.descender()) * unit);
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(&text[range.clone()]);
        buffer.guess_segment_properties();
        if buffer.direction() != rustybuzz::Direction::LeftToRight {
            return None;
        }
        let shaped = rustybuzz::shape(&face, &[], buffer);
        let mut boundaries: Vec<usize> = shaped
            .glyph_infos()
            .iter()
            .map(|g| g.cluster as usize)
            .collect();
        boundaries.push(range.len());
        boundaries.sort_unstable();
        boundaries.dedup();
        for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            if info.glyph_id == 0 {
                return None;
            }
            let start = info.cluster as usize;
            let end = *boundaries.iter().find(|&&b| b > start)?;
            let cluster = range.start + start..range.start + end;
            if !text.is_char_boundary(cluster.start) || !text.is_char_boundary(cluster.end) {
                return None;
            }
            result.glyphs.push(Glyph {
                face: font,
                id: u16::try_from(info.glyph_id).ok()?,
                x: result.advance + pos.x_offset as f32 * unit,
                y: -(pos.y_offset as f32) * unit,
                cluster,
            });
            result.advance += pos.x_advance as f32 * unit;
        }
    }
    Some(result)
}

struct Raster {
    width: usize,
    height: usize,
    baseline: f32,
    alpha: Vec<u8>,
    advance: f32,
    ink_bounds: Rect,
    clusters: Vec<Range<usize>>,
}
fn rasterize(text: &str, pixels: f32) -> Option<Raster> {
    let shape = shape(text, pixels)?;
    let mut bitmaps = Vec::new();
    let mut ink_bounds = Rect::NOTHING;
    let mut min_x = 0;
    let mut max_x = shape.advance.ceil() as i32;
    let mut min_y = -shape.ascent.ceil() as i32;
    let mut max_y = shape.descent.ceil() as i32;
    for glyph in &shape.glyphs {
        let (metrics, bitmap) = glyph.face.font().rasterize_indexed(glyph.id, pixels);
        let x = glyph.x.round() as i32 + metrics.xmin;
        let y = glyph.y.round() as i32 - metrics.ymin - metrics.height as i32;
        if metrics.width > 0 && metrics.height > 0 {
            ink_bounds = ink_bounds.union(Rect::from_min_size(
                Pos2::new(x as f32, y as f32),
                Vec2::new(metrics.width as f32, metrics.height as f32),
            ));
        }
        min_x = min_x.min(x);
        max_x = max_x.max(x + metrics.width as i32);
        min_y = min_y.min(y);
        max_y = max_y.max(y + metrics.height as i32);
        bitmaps.push((x, y, metrics.width, metrics.height, bitmap));
    }
    let width = usize::try_from(max_x - min_x).ok()?.max(1);
    let height = usize::try_from(max_y - min_y).ok()?.max(1);
    if width > 4096 || height > 1024 || width * height > 2_097_152 {
        return None;
    }
    let mut alpha = vec![0u8; width * height];
    for (x, y, w, h, bitmap) in bitmaps {
        for row in 0..h {
            for col in 0..w {
                let at = (y - min_y) as usize * width + row * width + (x - min_x) as usize + col;
                let old = u16::from(alpha[at]);
                let add = u16::from(bitmap[row * w + col]);
                alpha[at] = (add + old * (255 - add) / 255) as u8;
            }
        }
    }
    Some(Raster {
        width,
        height,
        baseline: -min_y as f32,
        alpha,
        advance: shape.advance,
        ink_bounds: ink_bounds.translate(Vec2::new(-min_x as f32, -min_y as f32)),
        clusters: shape.glyphs.into_iter().map(|g| g.cluster).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reorders_prebase_matra_and_forms_conjuncts() {
        for (text, font, consonant) in [
            ("कि", Face::Devanagari, 'क'),
            ("கொ", Face::Tamil, 'க'),
            ("ਕਿ", Face::Gurmukhi, 'ਕ'),
        ] {
            let shaped = shape(text, 54.0).unwrap();
            let face = rustybuzz::Face::from_slice(font.bytes(), 0).unwrap();
            assert_ne!(
                shaped.glyphs[0].id,
                face.glyph_index(consonant).unwrap().0,
                "prebase vowel must paint before consonant: {text}"
            );
            assert!(shaped.glyphs.iter().all(|g| g.cluster == (0..text.len())));
        }
        let conjunct = shape("क्ष", 54.0).unwrap();
        assert!(conjunct.glyphs.len() < "क्ष".chars().count());
    }
    #[test]
    fn original_clusters_and_pixels_survive_mixed_latin_indic() {
        for text in [
            "कि क्षमा हिन्दी दोस्ती",
            "தமிழ் காதல் கி கொ",
            "ਪੰਜਾਬੀ ਪਿਆਰ ਕਿ",
            "Love दोस्ती 42",
        ] {
            let r = rasterize(text, 54.0).unwrap();
            assert!(r.alpha.iter().any(|&x| x > 0));
            assert!(r.clusters.iter().all(|c| text.get(c.clone()).is_some()));
            let mut bytes = vec![false; text.len()];
            for c in r.clusters {
                for i in c {
                    bytes[i] = true;
                }
            }
            assert!(bytes.into_iter().all(|v| v));
        }
    }
    #[test]
    fn measurement_painting_cache_and_scale_share_one_layout() {
        let ctx = Context::default();
        let a = layout(&ctx, "हिन्दी", 24.0).unwrap();
        let b = layout(&ctx, "हिन्दी", 24.0).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(a.text(), "हिन्दी");
        let raster = rasterize(a.text(), 24.0 * ctx.pixels_per_point()).unwrap();
        assert_eq!(
            a.size() * ctx.pixels_per_point(),
            Vec2::new(raster.width as f32, raster.height as f32)
        );
        assert!(a.baseline() > 0.0 && a.baseline() < a.size().y);
        assert!(layout(&ctx, "ordinary Latin", 24.0).is_none());
        assert!(layout(&ctx, "हिन्दी\n", 24.0).is_none());
        assert!(layout(&ctx, "हिन्दी", f32::NAN).is_none());
        assert!(layout(&ctx, "हिन्दी مرحبا", 24.0).is_none());
    }
}

#[cfg(test)]
mod geometry_tests {
    use super::*;
    #[test]
    fn paint_extent_matches_measurement_at_multiple_pixel_densities() {
        for scale in [1.0, 1.5, 2.0] {
            let ctx = Context::default();
            ctx.set_pixels_per_point(scale);
            let run = layout(&ctx, "कि क्षमा दोस्ती", 24.0).unwrap();
            let origin = Pos2::new(11.0, 17.0);
            let output = ctx.run(egui::RawInput::default(), |ctx| {
                run.paint(&ctx.debug_painter(), origin, Color32::BLACK);
            });
            let expected = Rect::from_min_size(origin, run.size());
            let bounds = output
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Mesh(mesh) => Some(mesh.calc_bounds()),
                    _ => None,
                })
                .unwrap();
            assert_eq!(bounds, expected);
            assert!(Rect::from_min_size(Pos2::ZERO, run.size()).contains_rect(run.ink_bounds()));
            assert!(run.advance() > 0.0 && run.advance() <= run.size().x);
        }
    }
    #[test]
    fn cache_evicts_without_invalidating_a_retained_run() {
        let ctx = Context::default();
        let retained = layout(&ctx, "कि", 20.0).unwrap();
        for i in 0..140 {
            layout(&ctx, &format!("कि {i}"), 20.0).unwrap();
        }
        ctx.data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<Cache>(Id::new("atlas-kit-shaped-text-v1"));
            assert!(cache.0.len() <= CACHE_LIMIT);
            assert!(
                cache
                    .0
                    .iter()
                    .map(|(_, r)| {
                        let [w, h] = r.texture.size();
                        w * h
                    })
                    .sum::<usize>()
                    <= CACHE_PIXELS
            );
        });
        assert_eq!(retained.text(), "कि");
        assert!(retained.texture.size()[0] > 0);
    }
}
