//! Long texts: an edit that shapes only the paragraphs it touched, a place in
//! a text of which only a part is shaped, and where a stretch of it is.
use super::{apart, cosmic_text, paragraphs, Layout, LayoutOptions, Look, TextSystem};
use crate::text::unicode::Presentation;
use cosmic_text::{
    Attrs, AttrsList, BufferLine, CacheKeyFlags, Color, Family, LineEnding, Metrics, Scroll,
    Shaping, Weight,
};
use std::ops::Range;
use std::sync::Arc;

pub(super) fn line(content: &str, attrs: AttrsList) -> BufferLine {
    BufferLine::new(content, LineEnding::None, attrs, Shaping::Advanced)
}

/// `attrs` for a paragraph that starts at byte `start`, in the looks of the
/// whole text. `height` is that of its rows.
pub(super) fn inked(
    attrs: &Attrs<'_>,
    height: f32,
    start: usize,
    content: &str,
    looks: &[Look],
) -> AttrsList {
    let mut list = AttrsList::new(attrs);
    let mut from = 0;
    for look in looks {
        let part = from.max(start)..look.to.min(start + content.len());
        if part.start < part.end {
            let [r, g, b] = look.ink;
            let mut own = attrs.clone().color(Color::rgb(r, g, b));
            if let Some(size) = look.mono {
                let metrics = Metrics::new(size, height);
                own = own
                    .family(Family::Monospace)
                    .font_features(apart())
                    .metrics(metrics);
            } else if look.strong {
                own = own.weight(Weight::SEMIBOLD);
            }
            if look.italic {
                // No face here slopes, so the upright one is slanted.
                own = own.cache_key_flags(CacheKeyFlags::FAKE_ITALIC);
            }
            list.add_span(part.start - start..part.end - start, &own);
        }
        from = look.to;
    }
    list
}

#[cfg_attr(
    not(feature = "own-backend"),
    allow(dead_code, reason = "the desktop's toolkit has its own documents")
)]
impl Layout {
    /// Shows `text` instead, keeping its place and the shape of every
    /// paragraph that is the same at its start or its end.
    pub(crate) fn change(&mut self, system: &mut TextSystem, text: &str) {
        if self.options.presentation != Presentation::Paragraphs {
            *self = Self::new(system, text, self.options);
            return;
        }
        let (old, new) = (self.text.as_bytes(), text.as_bytes());
        let same = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let rest = old.len().min(new.len()) - same;
        let tail = old.iter().rev().zip(new.iter().rev());
        let tail = tail.take(rest).take_while(|(a, b)| a == b).count();
        // Whole paragraphs, and one more each way: what ends one may join
        // with what begins the next.
        let holding = |byte: usize| self.starts.partition_point(|&s| s <= byte) - 1;
        let first = holding(same).saturating_sub(1);
        let after = holding(old.len() - tail) + 2;
        let from = self.starts[first];
        let (after, end) = match self.starts.get(after) {
            Some(&start) => (after, start),
            None => (self.starts.len(), old.len()),
        };
        // Bytes in both texts, on the starts of paragraphs.
        let new_end = text.len() - (self.text.len() - end);
        let mut middle = paragraphs(&text[from..new_end]);
        if after < self.starts.len() {
            // The break before a paragraph that stays is no end of the text.
            middle.pop();
        }
        let attrs = system.attrs(&self.options);
        let lines = middle
            .iter()
            .map(|(_, content)| line(content, AttrsList::new(&attrs)));
        let starts: Vec<usize> = middle.iter().map(|(start, _)| from + start).collect();
        let buffer = Arc::make_mut(&mut self.buffer);
        buffer.lines.splice(first..after, lines);
        let moved = |start: &usize| start - end + new_end;
        let later: Vec<usize> = self.starts[after..].iter().map(moved).collect();
        self.starts.truncate(first);
        self.starts.extend(starts);
        self.starts.extend(later);
        self.text = text.into();
        self.presented =
            crate::text::unicode::presentation::Presented::new(text, self.options.presentation);
        let mut scroll = buffer.scroll();
        scroll.line = scroll.line.min(buffer.lines.len() - 1);
        buffer.set_scroll(scroll);
        buffer.shape_until_scroll(&mut system.fonts, false);
        self.revision += 1;
    }

    /// Colours the letters anew, whose looks may differ only in their ink. What
    /// is past the last one is plain. Only the paragraphs that change are
    /// shaped again.
    pub(crate) fn tint(&mut self, system: &mut TextSystem, looks: &[Look]) {
        let attrs = system.attrs(&self.options);
        let height = self.options.line_height;
        let buffer = Arc::make_mut(&mut self.buffer);
        let mut first = 0;
        let mut changed = false;
        for (line, &start) in buffer.lines.iter_mut().zip(&self.starts) {
            while looks.get(first).is_some_and(|look| look.to <= start) {
                first += 1;
            }
            // The looks this paragraph has a part in.
            let end = start + line.text().len();
            let count = looks[first..].partition_point(|look| look.to < end) + 1;
            let own = &looks[first..looks.len().min(first + count)];
            let own = inked(&attrs, height, start, line.text(), own);
            changed |= line.set_attrs_list(own);
        }
        if changed {
            buffer.set_redraw(true);
            buffer.shape_until_scroll(&mut system.fonts, false);
            self.revision += 1;
        }
    }

    pub(crate) fn options(&self) -> LayoutOptions {
        self.options
    }
    /// Breaks its lines at another width, keeping the shapes of its letters.
    pub(crate) fn rewrap(&mut self, system: &mut TextSystem, width: f32) {
        self.options.width = width;
        let height = self.options.height;
        let buffer = Arc::make_mut(&mut self.buffer);
        buffer.set_size(&mut system.fonts, Some(width), Some(height));
        self.revision += 1;
    }
    /// Scrolls to the paragraph `before` was at, for the same text in a room of
    /// another size.
    pub(crate) fn keep_place(&mut self, system: &mut TextSystem, before: &Self) {
        let mut scroll = before.buffer.scroll();
        if scroll.line >= self.buffer.lines.len() || self.text != before.text {
            return;
        }
        if self.options.width != before.options.width {
            (scroll.vertical, scroll.horizontal) = (0.0, 0.0);
        }
        let buffer = Arc::make_mut(&mut self.buffer);
        buffer.set_scroll(scroll);
        buffer.shape_until_scroll(&mut system.fonts, false);
    }

    /// How tall a paragraph is, near enough while it has not been shaped:
    /// `advance` is how wide a letter usually is.
    pub(super) fn height_of(&self, line: &BufferLine, advance: f32) -> f32 {
        let rows = match line.layout_opt() {
            Some(rows) => rows.len(),
            None if self.options.wrap => {
                let wide = line.text().len() as f32 * advance;
                (wide / self.options.width).ceil().max(1.0) as usize
            }
            None => 1,
        };
        rows as f32 * self.options.line_height
    }
    /// The size of the whole text, near enough while parts of it have not been
    /// shaped. [`Self::total_size`] shapes them all.
    pub(crate) fn extent(&self, advance: f32) -> [f32; 2] {
        let mut size = [0.0_f32; 2];
        for line in &self.buffer.lines {
            size[1] += self.height_of(line, advance);
            let wide = match line.layout_opt() {
                Some(rows) => rows.iter().map(|row| row.w).fold(0.0, f32::max),
                None => line.text().len() as f32 * advance,
            };
            size[0] = size[0].max(wide);
        }
        size
    }
    /// How far it is scrolled, across and down.
    pub(crate) fn offset(&self, advance: f32) -> [f32; 2] {
        let scroll = self.buffer.scroll();
        let above = &self.buffer.lines[..scroll.line.min(self.buffer.lines.len())];
        let above: f32 = above.iter().map(|line| self.height_of(line, advance)).sum();
        [scroll.horizontal, above + scroll.vertical]
    }
    pub(crate) fn go_to(&mut self, system: &mut TextSystem, [x, y]: [f32; 2], advance: f32) {
        let (mut line, mut down) = (0, y.max(0.0));
        while line + 1 < self.buffer.lines.len() {
            let height = self.height_of(&self.buffer.lines[line], advance);
            if down < height {
                break;
            }
            down -= height;
            line += 1;
        }
        let old = self.buffer.scroll();
        let buffer = Arc::make_mut(&mut self.buffer);
        buffer.set_scroll(Scroll {
            line,
            vertical: down,
            horizontal: x.max(0.0),
        });
        buffer.shape_until_scroll(&mut system.fonts, false);
        if old != buffer.scroll() {
            self.revision += 1;
        }
    }

    /// Where the bytes of `range` are: x, y, width and height for each row,
    /// from the corner of the whole text. All of it has to be shaped, which
    /// [`Self::total_size`] does.
    pub(crate) fn stretches(&self, range: &Range<usize>) -> Vec<[f32; 4]> {
        let height = self.options.line_height;
        let shown = |byte| self.presented.display_byte(byte);
        let (from, to) = (shown(range.start), shown(range.end));
        let mut found: Vec<[f32; 4]> = Vec::new();
        let mut y = 0.0;
        for (line, &start) in self.buffer.lines.iter().zip(&self.starts) {
            for row in line.layout_opt().into_iter().flatten() {
                let mut whole: Option<[f32; 4]> = None;
                for glyph in &row.glyphs {
                    if start + glyph.start >= to || start + glyph.end <= from {
                        continue;
                    }
                    match &mut whole {
                        Some(last) if (last[0] + last[2] - glyph.x).abs() < 0.5 => {
                            last[2] = glyph.x + glyph.w - last[0];
                        }
                        _ => found.extend(whole.replace([glyph.x, y, glyph.w, height])),
                    }
                }
                found.extend(whole);
                y += height;
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Layout, LayoutOptions, TextSystem};
    use crate::text::unicode::Presentation;

    const OPTIONS: LayoutOptions = LayoutOptions {
        width: 200.0,
        height: 60.0,
        font_size: 14.0,
        line_height: 20.0,
        weight: 400,
        tracking: 0.0,
        monospace: true,
        wrap: true,
        presentation: Presentation::Paragraphs,
    };
    fn system() -> TextSystem {
        TextSystem::new(crate::text::controls::bundled_fonts())
    }

    #[test]
    fn a_changed_text_is_laid_out_as_a_new_one_is() {
        let mut system = system();
        let texts = [
            "",
            "one",
            "one\n",
            "one\ntwo\nthree",
            "one\n\ntwo\nthree\n",
            "one\r",
            "one\r\ntwo",
            "one\rtwo",
            "x\ntwo\nthree",
            "two words that wrap over the edge of it\nthree",
            "\n\n\n",
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd}\none\u{2028}two",
        ];
        for old in texts {
            for new in texts {
                let mut changed = Layout::new(&mut system, old, OPTIONS);
                changed.change(&mut system, new);
                let mut fresh = Layout::new(&mut system, new, OPTIONS);
                assert_eq!(changed.starts, fresh.starts, "{old:?} to {new:?}");
                let size = changed.total_size(&mut system);
                assert_eq!(size, fresh.total_size(&mut system), "{old:?} to {new:?}");
            }
        }
    }

    #[test]
    fn a_change_keeps_its_place_and_shapes_only_what_it_touched() {
        let mut system = system();
        let text: String = (0..5000).map(|i| format!("line {i}\n")).collect();
        let mut layout = Layout::new(&mut system, &text, OPTIONS);
        layout.go_to(&mut system, [0.0, 40_000.0], 8.4);
        assert_eq!(layout.offset(8.4), [0.0, 40_000.0]);
        layout.change(&mut system, &text.replace("line 2001", "line two"));
        assert_eq!(layout.offset(8.4), [0.0, 40_000.0]);
        let shaped = layout.buffer.lines.iter();
        let shaped = shaped.filter(|line| line.layout_opt().is_some());
        assert!(shaped.count() < 40);
        assert_eq!(layout.extent(8.4)[1], 5001.0 * 20.0);
    }

    #[test]
    fn a_stretch_has_a_place_on_every_row_it_is_on() {
        let mut system = system();
        let mut layout = Layout::new(&mut system, "one\ntwo", OPTIONS);
        layout.total_size(&mut system);
        let found = layout.stretches(&(1..6));
        assert_eq!(found.len(), 2);
        assert!((found[0][0] - 8.4).abs() < 0.1 && found[0][1] == 0.0);
        assert!(found[1][0] == 0.0 && found[1][1] == 20.0);
        assert!((found[1][2] - 16.8).abs() < 0.1);
        assert!(layout.stretches(&(3..3)).is_empty());
    }
}
