//! Renderer-independent shaping, bidi layout, hit testing and RGBA output.
//! No installed font discovery: hosts supply the exact font bytes they ship.
use crate::text::backend as cosmic_text;
use cosmic_text::{
    Attrs, Buffer, Color, Cursor, Edit, Editor, Family, FeatureTag, FontFeatures, FontSystem,
    Metrics, Selection, SwashCache, Wrap,
};
use std::{ops::Range, sync::Arc};

mod long;
#[cfg_attr(
    not(feature = "own-backend"),
    allow(dead_code, reason = "the desktop's toolkit reads its own texts out")
)]
mod rows;
#[cfg(feature = "own-backend")]
pub(crate) use rows::Row;

/// Shared font database and bounded-at-frame-boundaries raster cache.
pub struct TextSystem {
    generation: u64,
    fonts: FontSystem,
    cache: SwashCache,
    /// The one face of a system made to show it: words are matched to it
    /// whatever they ask for.
    only: Option<Only>,
    /// How many spaces apart the places are that Tab goes to.
    /// Whether code may join letters into one shape, `!=` into one sign.
    joined: bool,
    /// How far apart the places are that a tab goes to, in spaces.
    tabs: u16,
}
#[derive(Clone, Copy)]
struct Only {
    weight: cosmic_text::Weight,
    style: cosmic_text::Style,
    stretch: cosmic_text::Stretch,
}
impl TextSystem {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }
    pub fn new(fonts: impl IntoIterator<Item = Vec<u8>>) -> Self {
        let mut db = cosmic_text::fontdb::Database::new();
        for font in fonts {
            db.load_font_data(font);
        }
        db.set_sans_serif_family("Inter");
        db.set_monospace_family("JetBrains Mono");
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self {
            generation: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            fonts: FontSystem::new_with_locale_and_db("en-US".into(), db),
            cache: SwashCache::new(),
            only: None,
            tabs: 4,
            joined: true,
        }
    }
    #[cfg_attr(
        not(feature = "own-backend"),
        allow(dead_code, reason = "the desktop's toolkit shows faces itself")
    )]
    /// A system that sets everything in the one face of `font`. None where
    /// there is none in it.
    pub(crate) fn of_face(font: Vec<u8>) -> Option<Self> {
        let mut system = Self::new([font]);
        let face = system.fonts.db().faces().next()?.clone();
        let (family, _) = face.families.first()?.clone();
        let db = system.fonts.db_mut();
        db.set_sans_serif_family(&family);
        db.set_monospace_family(&family);
        system.only = Some(Only {
            weight: face.weight,
            style: face.style,
            stretch: face.stretch,
        });
        Some(system)
    }

    #[cfg_attr(
        not(feature = "own-backend"),
        allow(dead_code, reason = "the desktop's toolkit joins none")
    )]
    /// Shows every letter of code by itself, as it is typed.
    pub(crate) fn unjoined(mut self) -> Self {
        self.joined = false;
        self
    }

    /// How words with these options are matched to a face and set in it.
    fn attrs(&self, options: &LayoutOptions) -> Attrs<'static> {
        let family = if options.monospace {
            Family::Monospace
        } else {
            Family::SansSerif
        };
        let attrs = Attrs::new()
            .weight(cosmic_text::Weight(options.weight))
            .letter_spacing(options.tracking / options.font_size)
            .family(family)
            .font_features(if options.monospace && !self.joined {
                apart()
            } else {
                FontFeatures::new()
            });
        match self.only {
            Some(only) => attrs
                .weight(only.weight)
                .style(only.style)
                .stretch(only.stretch),
            None => attrs,
        }
    }
}

/// No joining of letters.
fn apart() -> FontFeatures {
    let mut features = FontFeatures::new();
    features
        .disable(FeatureTag::CONTEXTUAL_ALTERNATES)
        .disable(FeatureTag::STANDARD_LIGATURES);
    features
}

/// How the letters up to a byte are drawn, from where the ones before ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Look {
    pub to: usize,
    pub ink: [u8; 3],
    pub strong: bool,
    pub italic: bool,
    /// Set in the fixed-width face, this large.
    pub mono: Option<f32>,
}

/// Physical-pixel layout bounds. Text is retained even outside the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutOptions {
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub line_height: f32,
    pub weight: u16,
    pub tracking: f32,
    pub monospace: bool,
    pub wrap: bool,
    pub presentation: crate::text::unicode::Presentation,
}

/// The displayed paragraphs of `text`: where each starts, and what it holds
/// without its end. There is always one, and one more after a final break.
fn paragraphs(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut start = 0;
    for (end, kind) in crate::text::unicode::linebreaks(text) {
        if kind != crate::text::unicode::BreakOpportunity::Mandatory {
            continue;
        }
        let paragraph = &text[start..end];
        let content = if let Some(content) = paragraph.strip_suffix("\r\n") {
            content
        } else {
            paragraph.trim_end_matches([
                '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
            ])
        };
        found.push((start, content));
        start = end;
        if end == text.len() && content.len() < paragraph.len() {
            found.push((end, ""));
        }
    }
    // The empty document still has one insertion position.
    if found.is_empty() {
        found.push((0, ""));
    }
    found
}

/// Visual movement independent of the host's key names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    LeftWord,
    RightWord,
}

/// One layout used for measurement, painting, navigation and pointer hit testing.
#[derive(Clone)]
pub struct Layout {
    buffer: Arc<Buffer>,
    text: String,
    presented: crate::text::unicode::presentation::Presented,
    starts: Vec<usize>,
    options: LayoutOptions,
    preferred_x: Option<i32>,
    revision: u64,
}

impl Layout {
    pub fn new(system: &mut TextSystem, text: &str, options: LayoutOptions) -> Self {
        Self::inked(system, text, options, &[])
    }
    /// [`Self::new`] whose letters have looks of their own.
    pub(crate) fn inked(
        system: &mut TextSystem,
        text: &str,
        options: LayoutOptions,
        looks: &[Look],
    ) -> Self {
        assert!(options.width.is_finite() && options.width > 0.0 && options.width <= 4096.0);
        assert!(options.height.is_finite() && options.height > 0.0 && options.height <= 4096.0);
        assert!(options.font_size.is_finite() && options.font_size > 0.0);
        assert!(options.line_height.is_finite() && options.line_height > 0.0);
        let presented =
            crate::text::unicode::presentation::Presented::new(text, options.presentation);
        let source = text;
        let text = presented.text.as_str();
        let mut buffer = Buffer::new(
            &mut system.fonts,
            Metrics::new(options.font_size, options.line_height),
        );
        buffer.set_size(&mut system.fonts, Some(options.width), Some(options.height));
        buffer.set_wrap(
            &mut system.fonts,
            if options.wrap
                && options.presentation == crate::text::unicode::Presentation::Paragraphs
            {
                Wrap::WordOrGlyph
            } else {
                Wrap::None
            },
        );
        buffer.set_tab_width(&mut system.fonts, system.tabs);
        let attrs = system.attrs(&options);
        // Paragraph boundaries belong to the platform. The backend recognizes only
        // CR/LF, coalesces LF CR, and ignores mandatory Unicode separators.
        // Its BufferLine ending is deliberately empty: `starts` indexes displayed
        // paragraphs, and `presented` maps them back to untouched source bytes.
        buffer.lines.clear();
        let mut starts = Vec::new();
        for (start, content) in paragraphs(text) {
            starts.push(start);
            buffer.lines.push(long::line(
                content,
                long::inked(&attrs, options.line_height, start, content, looks),
            ));
        }
        buffer.shape_until_scroll(&mut system.fonts, false);
        Self {
            buffer: Arc::new(buffer),
            text: source.into(),
            presented,
            starts,
            options,
            preferred_x: None,
            revision: 0,
        }
    }
    /// Fit interface text to a row budget, truncating only at extended-grapheme
    /// boundaries. The returned layout owns the displayed prefix and ellipsis;
    /// callers retain their original source for accessibility and storage.
    pub fn fitted(
        system: &mut TextSystem,
        text: &str,
        mut options: LayoutOptions,
        max_rows: usize,
    ) -> FittedText {
        options.height = 2048.0;
        let max_rows = max_rows.min((options.height / options.line_height).floor() as usize);
        let original = Self::new(system, text, options);
        if max_rows > 0 && original.fits_rows(max_rows) {
            return FittedText {
                layout: original,
                retained_bytes: text.len(),
                truncated: false,
            };
        }
        let ellipsis = Self::new(system, "…", options);
        if max_rows == 0 || !ellipsis.fits_rows(max_rows) {
            return FittedText {
                layout: Self::new(system, "", options),
                retained_bytes: 0,
                truncated: !text.is_empty(),
            };
        }
        let boundaries: Vec<usize> = std::iter::once(0)
            .chain(crate::text::unicode::graphemes(text).map(|range| range.end))
            .collect();
        let mut low = 0;
        let mut high = boundaries.len();
        let mut best = ellipsis;
        // Every accepted candidate is shaped and checked. Contextual shaping can
        // make widths non-monotonic; the contract is a fitting prefix, not the
        // longest possible prefix under every font's contextual substitutions.
        while low + 1 < high {
            let middle = low + (high - low) / 2;
            let candidate = format!("{}…", &text[..boundaries[middle]]);
            let layout = Self::new(system, &candidate, options);
            if layout.fits_rows(max_rows) {
                low = middle;
                best = layout;
            } else {
                high = middle;
            }
        }
        FittedText {
            layout: best,
            retained_bytes: boundaries[low],
            truncated: true,
        }
    }

    fn fits_rows(&self, max_rows: usize) -> bool {
        let mut rows = 0usize;
        for line in &self.buffer.lines {
            let Some(layout) = line.layout_opt() else {
                return false;
            };
            rows = rows.saturating_add(layout.len());
            if rows > max_rows || layout.iter().any(|row| row.w > self.options.width + 0.01) {
                return false;
            }
        }
        true
    }

    /// Align visual rows to the left edge without changing their wrapping width.
    /// Label hosts can anchor the resulting natural-size image themselves, including
    /// for RTL paragraphs. Editors keep their default paragraph-direction alignment.
    pub fn align_left(&mut self, system: &mut TextSystem) {
        self.align(system, cosmic_text::Align::Left);
    }

    /// Put every visual row on one side of the wrapping width, or in its middle.
    pub(crate) fn align(&mut self, system: &mut TextSystem, side: cosmic_text::Align) {
        let buffer = Arc::make_mut(&mut self.buffer);
        for line in &mut buffer.lines {
            line.set_align(Some(side));
        }
        buffer.shape_until_scroll(&mut system.fonts, false);
        self.revision = self.revision.wrapping_add(1);
    }

    /// Displayed UTF-8, without normalization or visual-order rewriting.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Number of shaped visual rows, including empty paragraphs.
    pub fn row_count(&self) -> usize {
        self.buffer
            .lines
            .iter()
            .filter_map(|line| line.layout_opt())
            .map(Vec::len)
            .sum()
    }

    fn cursor(&self, byte: usize) -> Cursor {
        let byte = self.presented.display_byte(byte.min(self.text.len()));
        let line = self
            .starts
            .partition_point(|&s| s <= byte)
            .saturating_sub(1);
        let index = (byte - self.starts[line]).min(self.buffer.lines[line].text().len());
        Cursor::new(line, index)
    }
    fn byte(&self, cursor: Cursor) -> usize {
        self.presented
            .source_byte(self.starts[cursor.line] + cursor.index)
    }
    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        self.buffer
            .hit(x + self.buffer.scroll().horizontal, y)
            .map(|c| self.byte(c))
    }
    pub fn move_caret(&mut self, system: &mut TextSystem, byte: usize, motion: Motion) -> usize {
        let vertical = matches!(
            motion,
            Motion::Up | Motion::Down | Motion::PageUp | Motion::PageDown
        );
        if !vertical {
            self.preferred_x = None;
        }
        let horizontal = match motion {
            Motion::Left | Motion::Right | Motion::LeftWord | Motion::RightWord => {
                self.horizontal_stop(byte, motion)
            }
            _ => None,
        };
        if let Some(next) = horizontal {
            return next;
        }
        let motion = match motion {
            Motion::Left => cosmic_text::Motion::Left,
            Motion::Right => cosmic_text::Motion::Right,
            Motion::Up => cosmic_text::Motion::Up,
            Motion::Down => cosmic_text::Motion::Down,
            Motion::Home => cosmic_text::Motion::Home,
            Motion::End => cosmic_text::Motion::End,
            Motion::PageUp => cosmic_text::Motion::PageUp,
            Motion::PageDown => cosmic_text::Motion::PageDown,
            Motion::LeftWord => cosmic_text::Motion::LeftWord,
            Motion::RightWord => cosmic_text::Motion::RightWord,
        };
        let current = self.cursor(byte);
        if let Some((cursor, x)) = Arc::make_mut(&mut self.buffer).cursor_motion(
            &mut system.fonts,
            current,
            self.preferred_x,
            motion,
        ) {
            self.preferred_x = x;
            self.byte(cursor)
        } else {
            byte
        }
    }
    // The backend's Left/Right use paragraph direction, which is wrong inside
    // an opposite-direction run. Choose adjacent *painted* grapheme positions.
    // Enumerate only visible lines, so a long document does not grow arrow cost.
    fn horizontal_stop(&self, byte: usize, motion: Motion) -> Option<usize> {
        let [x, y, _, _] = self.caret_rect(byte)?;
        let left = matches!(motion, Motion::Left | Motion::LeftWord);
        let words = matches!(motion, Motion::LeftWord | Motion::RightWord);
        let mut offsets = std::collections::BTreeSet::new();
        let mut word_line = None;
        let mut word_stops = std::collections::BTreeSet::new();
        for run in self.buffer.layout_runs() {
            let base = self.starts[run.line_i];
            let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
            let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
            if words && word_line != Some(run.line_i) {
                word_stops.clear();
                for range in crate::text::unicode::word_segments(run.text) {
                    word_stops.insert(range.start);
                    word_stops.insert(range.end);
                }
                word_line = Some(run.line_i);
            }
            for range in crate::text::unicode::graphemes(&run.text[start..end]) {
                let offset = start + range.start;
                if !words || word_stops.contains(&offset) {
                    offsets.insert(self.presented.source_byte(base + offset));
                }
            }
            if !words || word_stops.contains(&end) {
                offsets.insert(self.presented.source_byte(base + end));
            }
        }
        offsets
            .into_iter()
            .filter_map(|offset| {
                let [other_x, other_y, _, _] = self.caret_rect(offset)?;
                let distance = if left { x - other_x } else { other_x - x };
                (other_y == y && distance > 0.0).then_some((offset, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(offset, _)| offset)
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn reveal(&mut self, system: &mut TextSystem, byte: usize) {
        let old = self.buffer.scroll();
        let cursor = self.cursor(byte);
        Arc::make_mut(&mut self.buffer).shape_until_cursor(&mut system.fonts, cursor, false);
        // The backend records horizontal scroll but its draw/hit/caret methods
        // use unscrolled coordinates. Keep the actual insertion point visible,
        // including the final pixel, then apply this offset at every boundary.
        let mut editor = Editor::new(self.buffer.clone());
        editor.set_cursor(cursor);
        if let Some((x, _)) = editor.cursor_position() {
            let mut scroll = self.buffer.scroll();
            scroll.horizontal = scroll
                .horizontal
                .min(x as f32)
                .max(x as f32 - self.options.width + 1.0);
            Arc::make_mut(&mut self.buffer).set_scroll(scroll);
        }
        if old != self.buffer.scroll() {
            self.revision += 1;
        }
    }
    pub fn scroll(&mut self, system: &mut TextSystem, pixels: f32) {
        self.revision += 1;
        let mut scroll = self.buffer.scroll();
        scroll.vertical += pixels;
        let buffer = Arc::make_mut(&mut self.buffer);
        buffer.set_scroll(scroll);
        buffer.shape_until_scroll(&mut system.fonts, false);
    }
    /// Viewport-relative physical pixel rectangle of the insertion caret.
    pub fn caret_rect(&self, byte: usize) -> Option<[f32; 4]> {
        let mut editor = Editor::new(self.buffer.clone());
        editor.set_cursor(self.cursor(byte));
        editor.cursor_position().map(|(x, y)| {
            [
                x as f32 - self.buffer.scroll().horizontal,
                y as f32,
                1.0,
                self.options.line_height,
            ]
        })
    }
    /// Exact number of visible .notdef glyphs. Glyph coverage is distinct from UCD conformance.
    pub fn missing_glyphs(&self) -> usize {
        self.buffer
            .layout_runs()
            .flat_map(|r| r.glyphs)
            .filter(|g| g.glyph_id == 0)
            .count()
    }
    /// The letters in sight that no font has a picture for.
    #[cfg(feature = "own-backend")]
    pub(crate) fn unknown(&self) -> Vec<char> {
        let runs = self.buffer.layout_runs();
        let found = runs.flat_map(|run| {
            let none = run.glyphs.iter().filter(|glyph| glyph.glyph_id == 0);
            none.flat_map(move |glyph| run.text[glyph.start..glyph.end].chars())
        });
        found.collect()
    }
    pub fn content_size(&self) -> [f32; 2] {
        self.buffer.layout_runs().fold([0.0, 0.0], |a, r| {
            [a[0].max(r.line_w), a[1].max(r.line_top + r.line_height)]
        })
    }
    /// Measure every visual row, including content outside the raster viewport.
    /// Shaped rows are retained so a scrolling host does not re-shape the document.
    pub fn total_size(&mut self, system: &mut TextSystem) -> [f32; 2] {
        let buffer = Arc::make_mut(&mut self.buffer);
        let mut size = [0.0_f32; 2];
        for index in 0..buffer.lines.len() {
            if let Some(rows) = buffer.line_layout(&mut system.fonts, index) {
                for row in rows {
                    size[0] = size[0].max(row.w);
                    size[1] += row.line_height_opt.unwrap_or(self.options.line_height);
                }
            }
        }
        size
    }

    /// Set an absolute vertical viewport into the retained layout. The host can
    /// allocate the full measured height while rasterizing only the visible slice.
    pub fn viewport(&mut self, system: &mut TextSystem, height: f32, offset: f32) {
        assert!(height.is_finite() && height > 0.0 && height <= 4096.0);
        assert!(offset.is_finite() && offset >= 0.0);
        let old_scroll = self.buffer.scroll();
        let old_height = self.options.height;
        self.options.height = height;
        let buffer = Arc::make_mut(&mut self.buffer);
        buffer.set_size(&mut system.fonts, Some(self.options.width), Some(height));
        buffer.set_scroll(cosmic_text::Scroll {
            line: 0,
            vertical: offset,
            horizontal: 0.0,
        });
        buffer.shape_until_scroll(&mut system.fonts, false);
        if old_height != height || old_scroll != buffer.scroll() {
            self.revision = self.revision.wrapping_add(1);
        }
    }

    /// Rasterize visible text including ink overhang, without editor decorations.
    /// The origin is relative to the layout's advance box. The image is bounded
    /// to 4096 x 2048 pixels; `clipped` reports any larger ink/advance extent.
    pub fn text_image(&self, system: &mut TextSystem, ink: [u8; 4]) -> TextImage {
        if system.cache.image_cache.len() > 4096 {
            system.cache = SwashCache::new();
        }
        let size = self.content_size();
        let mut bounds = [0_i32, 0_i32, size[0].ceil() as i32, size[1].ceil() as i32];
        self.buffer.draw(
            &mut system.fonts,
            &mut system.cache,
            Color::rgba(ink[0], ink[1], ink[2], ink[3]),
            |x, y, w, h, color| {
                if color.a() == 0 {
                    return;
                }
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x.saturating_add(w as i32));
                bounds[3] = bounds[3].max(y.saturating_add(h as i32));
            },
        );
        let wanted_width = bounds[2].saturating_sub(bounds[0]).max(1) as usize;
        let wanted_height = bounds[3].saturating_sub(bounds[1]).max(1) as usize;
        let width = wanted_width.min(4096);
        let height = wanted_height.min(2048);
        let mut pixels = vec![0; width * height * 4];
        self.buffer.draw(
            &mut system.fonts,
            &mut system.cache,
            Color::rgba(ink[0], ink[1], ink[2], ink[3]),
            |x, y, w, h, color| {
                let x = x - bounds[0];
                let y = y - bounds[1];
                for py in y.max(0)..y.saturating_add(h as i32).min(height as i32) {
                    for px in x.max(0)..x.saturating_add(w as i32).min(width as i32) {
                        let at = (py as usize * width + px as usize) * 4;
                        over(&mut pixels[at..at + 4], strengthened(color.as_rgba(), ink));
                    }
                }
            },
        );
        TextImage {
            raster: Raster {
                width,
                height,
                pixels,
            },
            origin: [bounds[0] as f32, bounds[1] as f32],
            bounds: [
                bounds[0] as f32,
                bounds[1] as f32,
                bounds[2] as f32,
                bounds[3] as f32,
            ],
            clipped: wanted_width > width || wanted_height > height,
        }
    }
    /// Straight-alpha RGBA pixels, clipped to the viewport. Selection remains logical UTF-8.
    pub fn raster(
        &self,
        system: &mut TextSystem,
        selection: Range<usize>,
        caret: Option<usize>,
        ink: [u8; 4],
        highlight: [u8; 4],
    ) -> Raster {
        let width = self.options.width.ceil() as usize;
        let height = self.options.height.ceil() as usize;
        let mut pixels = vec![0; width * height * 4];
        let mut editor = Editor::new(self.buffer.clone());
        editor.set_cursor(self.cursor(caret.unwrap_or(selection.end)));
        if !selection.is_empty() {
            editor.set_cursor(self.cursor(selection.end));
            editor.set_selection(Selection::Normal(self.cursor(selection.start)));
        }
        let color = |c: [u8; 4]| Color::rgba(c[0], c[1], c[2], c[3]);
        // Swash caches rasterizations across frames. A fixed glyph-count cap prevents a
        // long-running editor from retaining every character it ever displayed.
        if system.cache.image_cache.len() > 4096 {
            system.cache = SwashCache::new();
        }
        editor.draw(
            &mut system.fonts,
            &mut system.cache,
            color(ink),
            color([0; 4]),
            color(highlight),
            color(ink),
            |x, y, w, h, c| {
                let x = x - self.buffer.scroll().horizontal.round() as i32;
                let drawn = strengthened(c.as_rgba(), ink);
                for py in y.max(0)..(y.saturating_add(h as i32)).min(height as i32) {
                    for px in x.max(0)..(x.saturating_add(w as i32)).min(width as i32) {
                        let at = (py as usize * width + px as usize) * 4;
                        over(&mut pixels[at..at + 4], drawn);
                    }
                }
            },
        );
        if let Some([x, y, _, h]) = caret.and_then(|byte| self.caret_rect(byte)) {
            let x = x as i32;
            if x >= 0 && x < width as i32 {
                for py in (y as i32).max(0)..((y + h) as i32).min(height as i32) {
                    let at = (py as usize * width + x as usize) * 4;
                    over(&mut pixels[at..at + 4], ink);
                }
            }
        }
        Raster {
            width,
            height,
            pixels,
        }
    }
}

pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}
/// Light letters on a dark ground look thinner than they are, so their soft
/// edges are drawn stronger: twice the coverage less its square, as a canvas
/// letters them. Dark ink, a highlight and a colored glyph stay as they are.
fn strengthened(drawn: [u8; 4], ink: [u8; 4]) -> [u8; 4] {
    let light = ink[..3].iter().map(|&part| u32::from(part)).sum::<u32>() > 3 * 127;
    if !light || drawn[3] == 0 || drawn[..3] != ink[..3] || ink[3] == 0 {
        return drawn;
    }
    let covered = (f32::from(drawn[3]) / f32::from(ink[3])).min(1.0);
    let alpha = (2.0 * covered - covered * covered) * f32::from(ink[3]);
    [drawn[0], drawn[1], drawn[2], alpha.round() as u8]
}
fn over(dst: &mut [u8], src: [u8; 4]) {
    let a = u32::from(src[3]);
    let da = u32::from(dst[3]);
    // Most pixels of a letter are one of these, and need no sum.
    if a == 0 {
        return;
    }
    if da == 0 {
        dst.copy_from_slice(&src);
        return;
    }
    let out = a * 255 + da * (255 - a);
    if out == 0 {
        return;
    }
    for channel in 0..3 {
        dst[channel] = ((u32::from(src[channel]) * a * 255
            + u32::from(dst[channel]) * da * (255 - a)
            + out / 2)
            / out) as u8;
    }
    dst[3] = ((out + 127) / 255) as u8;
}

/// A bounded image plus its unclipped physical-pixel ink/advance bounds.
pub struct TextImage {
    pub raster: Raster,
    pub origin: [f32; 2],
    pub bounds: [f32; 4],
    pub clipped: bool,
}

/// A grapheme-safe fitted label. `retained_bytes` indexes the caller's source,
/// while `layout.text()` includes the visible ellipsis when truncated.
pub struct FittedText {
    pub layout: Layout,
    pub retained_bytes: usize,
    pub truncated: bool,
}

#[cfg(test)]
mod ink_tests {
    use super::*;

    #[test]
    fn only_the_soft_edges_of_light_letters_are_strengthened() {
        let half = |ink: [u8; 4]| strengthened([ink[0], ink[1], ink[2], 128], ink)[3];
        assert_eq!(half([255; 4]), 192);
        assert_eq!(half([20, 20, 20, 255]), 128);
        assert_eq!(strengthened([255; 4], [255; 4]), [255; 4]);
        let highlight = [40, 90, 200, 128];
        assert_eq!(strengthened(highlight, [255; 4]), highlight);
    }

    #[test]
    fn a_centred_row_starts_as_far_in_as_it_ends() {
        let font = include_bytes!(concat!(env!("OUT_DIR"), "/inter-regular")).to_vec();
        let mut system = TextSystem::new([font]);
        let options = LayoutOptions {
            width: 100.0,
            height: 100.0,
            font_size: 14.0,
            line_height: 18.0,
            weight: 400,
            tracking: 0.0,
            monospace: false,
            wrap: true,
            presentation: crate::text::unicode::Presentation::Paragraphs,
        };
        let mut layout = Layout::new(&mut system, "a wide enough row then it", options);
        layout.align(&mut system, cosmic_text::Align::Center);
        let raster = layout.text_image(&mut system, [255; 4]).raster;
        let mut rows = 0;
        for band in raster.pixels.chunks(raster.width * 4 * 18) {
            let inked: Vec<usize> = band
                .chunks(4)
                .enumerate()
                .filter(|(_, pixel)| pixel[3] > 0)
                .map(|(at, _)| at % raster.width)
                .collect();
            let (Some(first), Some(last)) = (inked.iter().min(), inked.iter().max()) else {
                continue;
            };
            rows += 1;
            let middle = (first + last) as f32 / 2.0;
            assert!((middle - 50.0).abs() < 3.0, "row {rows} is around {middle}");
        }
        assert!(rows > 1);
    }
}
