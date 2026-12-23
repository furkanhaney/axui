//! A text as the rows it is laid out in, letter by letter, for who has it read
//! out or moves about in it without seeing it.
use super::{cosmic_text, Layout};
use crate::text::unicode::{graphemes, word_segments};
use cosmic_text::LayoutGlyph;

/// The most bytes in a letter, and letters in a word, that can be told of.
const MOST: usize = u8::MAX as usize;

/// One row, or a whole paragraph that has not been laid out yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Row {
    /// What it shows, with the break that ends its paragraph.
    pub words: String,
    /// Where that starts in the whole text as it is shown.
    pub from: usize,
    /// x, y, width and height from the corner of the whole text.
    pub place: [f32; 4],
    /// The bytes of each letter.
    pub letters: Vec<u8>,
    /// The letters of each word, with what follows it up to the next.
    pub runs: Vec<u8>,
    /// Where each letter starts and how wide it is, from the row's start; none
    /// where that is not known.
    pub spots: Option<(Vec<f32>, Vec<f32>)>,
    /// It starts at the right.
    pub back: bool,
}

impl Row {
    /// A row of which only the words and the place are known.
    pub fn plain(words: &str, from: usize, place: [f32; 4]) -> Self {
        Self {
            words: words.to_owned(),
            from,
            place,
            letters: letters(words),
            runs: runs(words),
            spots: None,
            back: false,
        }
    }

    /// It in points, of which each is `scale` pixels.
    pub fn in_points(mut self, scale: f32) -> Self {
        self.place = self.place.map(|side| side / scale);
        if let Some((starts, widths)) = &mut self.spots {
            for side in starts.iter_mut().chain(widths) {
                *side /= scale;
            }
        }
        self
    }

    /// Whether it says the same at the same place, wherever in the whole text.
    pub fn sounds_like(&self, other: &Self) -> bool {
        let Self {
            words,
            from: _,
            place,
            letters,
            runs,
            spots,
            back,
        } = self;
        let looks = *place == other.place && *back == other.back && *spots == other.spots;
        looks && *words == other.words && *letters == other.letters && *runs == other.runs
    }

    /// The byte before its letter `at`, in the whole text.
    pub fn byte(&self, at: usize) -> usize {
        let before = self.letters.iter().take(at);
        self.from + before.map(|&length| usize::from(length)).sum::<usize>()
    }
    /// The letter that starts at a byte of the whole text, or holds it.
    pub fn letter(&self, byte: usize) -> usize {
        let mut end = self.from;
        let ends = self.letters.iter().map(|&length| {
            end += usize::from(length);
            end
        });
        ends.take_while(|&end| end <= byte).count()
    }
}

/// The bytes of each letter. One that is longer than can be told is several.
fn letters(words: &str) -> Vec<u8> {
    let mut found = Vec::with_capacity(words.len());
    for range in graphemes(words) {
        if range.len() <= MOST {
            found.push(range.len() as u8);
        } else {
            found.extend(words[range].chars().map(|c| c.len_utf8() as u8));
        }
    }
    found
}

/// How many letters each word has. What stands between two belongs to the
/// first, and what stands before all of them is one of its own.
fn runs(words: &str) -> Vec<u8> {
    let mut starts = Vec::new();
    for range in word_segments(words) {
        let word = words[range.clone()].chars().any(char::is_alphanumeric);
        if word || range.start == 0 {
            starts.push(range.start);
        }
    }
    let mut found = Vec::with_capacity(starts.len());
    let mut starts = starts.into_iter().skip(1).peekable();
    let (mut byte, mut count) = (0, 0_usize);
    for length in letters(words) {
        if starts.next_if(|&start| start <= byte).is_some() || count == MOST {
            found.push(count as u8);
            count = 0;
        }
        byte += usize::from(length);
        count += 1;
    }
    if count > 0 {
        found.push(count as u8);
    }
    found
}

/// Where each letter of `words` is, whose first byte is `from` in the
/// paragraph. A shape that joins several is shared out among them.
fn spots(words: &str, from: usize, glyphs: &[LayoutGlyph], row: Extent) -> (Vec<f32>, Vec<f32>) {
    let mut order: Vec<&LayoutGlyph> = glyphs.iter().collect();
    order.sort_by_key(|glyph| glyph.start);
    let (mut starts, mut widths) = (Vec::new(), Vec::new());
    // Where the letters so far have ended; what has no shape is there.
    let mut end = 0.0;
    let mut byte = from;
    for length in letters(words) {
        let next = byte + usize::from(length);
        let first = order.partition_point(|glyph| glyph.end <= byte);
        let on = order[first..].iter().take_while(|glyph| glyph.start < next);
        let mut whole: Option<(f32, f32)> = None;
        for glyph in on {
            let long = (glyph.end - glyph.start).max(1) as f32;
            let part = |at: usize| (at.clamp(glyph.start, glyph.end) - glyph.start) as f32 / long;
            let (mut a, mut b) = (part(byte), part(next));
            if glyph.level.is_rtl() {
                (a, b) = (1.0 - b, 1.0 - a);
            }
            let (a, b) = (glyph.x + a * glyph.w, glyph.x + b * glyph.w);
            let known = whole.unwrap_or((a, b));
            whole = Some((known.0.min(a), known.1.max(b)));
        }
        let (start, width) = match whole {
            Some((a, b)) if row.back => (row.x + row.width - b, b - a),
            Some((a, b)) => (a - row.x, b - a),
            None => (end, 0.0),
        };
        end = start + width;
        starts.push(start);
        widths.push(width);
        byte = next;
    }
    (starts, widths)
}

#[derive(Clone, Copy)]
struct Extent {
    x: f32,
    width: f32,
    back: bool,
}
impl Extent {
    fn of(glyphs: &[LayoutGlyph], back: bool) -> Self {
        let least = glyphs.iter().map(|glyph| glyph.x).reduce(f32::min);
        let most = glyphs.iter().map(|glyph| glyph.x + glyph.w);
        let x = least.unwrap_or(0.0);
        let width = most.reduce(f32::max).unwrap_or(x) - x;
        Self { x, width, back }
    }
}

#[cfg_attr(
    not(feature = "own-backend"),
    allow(dead_code, reason = "the desktop's toolkit reads its own texts out")
)]
impl Layout {
    /// Every row there is, or of a text with more than `most` bytes only the
    /// ones laid out, which those in sight are. `advance` is how wide a letter
    /// usually is.
    pub(crate) fn rows(&self, advance: f32, most: usize) -> Vec<Row> {
        let shown = self.presented.text.as_str();
        let every = shown.len() <= most;
        let height = self.options.line_height;
        let mut found = Vec::new();
        let mut y = 0.0;
        for (at, (line, &start)) in self.buffer.lines.iter().zip(&self.starts).enumerate() {
            let next = self.starts.get(at + 1).copied().unwrap_or(shown.len());
            // With its break, which the paragraph itself does without.
            let whole = &shown[start..next];
            let Some(rows) = line.layout_opt() else {
                let tall = self.height_of(line, advance);
                if every {
                    let wide = whole.len() as f32 * advance;
                    let place = [0.0, y, wide.min(self.options.width), tall];
                    found.push(Row::plain(whole, start, place));
                }
                y += tall;
                continue;
            };
            let back = line.shape_opt().is_some_and(|shape| shape.rtl);
            let begins = |row: usize| {
                let glyphs = rows.get(row).map(|row| &row.glyphs);
                glyphs.and_then(|all| all.iter().map(|glyph| glyph.start).min())
            };
            let mut from = 0;
            for (row, laid) in rows.iter().enumerate() {
                let to = begins(row + 1).unwrap_or(whole.len()).max(from);
                let words = &whole[from..to];
                let extent = Extent::of(&laid.glyphs, back);
                found.push(Row {
                    spots: Some(spots(words, from, &laid.glyphs, extent)),
                    back,
                    ..Row::plain(words, start + from, [extent.x, y, extent.width, height])
                });
                from = to;
                y += height;
            }
        }
        found
    }

    /// How many paragraphs are laid out: of the others, [`Self::rows`] has
    /// only a guess.
    pub(crate) fn laid_out(&self) -> usize {
        let laid = |line: &&cosmic_text::BufferLine| line.layout_opt().is_some();
        self.buffer.lines.iter().filter(laid).count()
    }

    /// The byte of the text for one of what is shown.
    pub(crate) fn source(&self, shown: usize) -> usize {
        self.presented.source_byte(shown)
    }
    pub(crate) fn shown(&self, source: usize) -> usize {
        self.presented.display_byte(source)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Layout, LayoutOptions, TextSystem};
    use super::{letters, runs, Row};
    use crate::text::unicode::Presentation;

    fn rows(text: &str, presentation: Presentation) -> Vec<Row> {
        let mut system = TextSystem::new(crate::text::controls::bundled_fonts());
        let options = LayoutOptions {
            width: 100.0,
            height: 200.0,
            font_size: 14.0,
            line_height: 20.0,
            weight: 400,
            tracking: 0.0,
            monospace: true,
            wrap: true,
            presentation,
        };
        Layout::new(&mut system, text, options).rows(8.4, usize::MAX)
    }

    #[test]
    fn the_rows_are_the_whole_text_and_every_letter_has_a_place() {
        let texts = [
            "",
            "one",
            "one two three four\n\nfive",
            "one\r\ntwo\n",
            "e\u{301}a \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} b",
            "\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd} one two",
        ];
        for text in texts {
            let rows = rows(text, Presentation::Paragraphs);
            let all: String = rows.iter().map(|row| row.words.as_str()).collect();
            assert_eq!(all, text);
            for row in &rows {
                let bytes: usize = row.letters.iter().map(|&n| usize::from(n)).sum();
                let count: usize = row.runs.iter().map(|&n| usize::from(n)).sum();
                assert_eq!((bytes, count), (row.words.len(), row.letters.len()));
                let (starts, widths) = row.spots.as_ref().expect("places");
                assert_eq!((starts.len(), widths.len()), (count, count));
                for (start, width) in starts.iter().zip(widths) {
                    let end = start + width;
                    assert!(
                        *start > -0.1 && end < row.place[2] + 0.1,
                        "{text:?} {row:?}"
                    );
                }
                for at in 0..=count {
                    assert_eq!(row.letter(row.byte(at)), at);
                }
            }
        }
    }

    #[test]
    fn a_letter_is_where_it_is_drawn() {
        let found = rows("ab cd", Presentation::Paragraphs);
        let (starts, widths) = found[0].spots.as_ref().expect("places");
        assert!((starts[3] - 25.2).abs() < 0.2 && (widths[3] - 8.4).abs() < 0.1);
        // One that reads from the right starts there.
        let found = rows("\u{5d0}\u{5d1}", Presentation::Paragraphs);
        assert!(found[0].back);
        let (starts, _) = found[0].spots.as_ref().expect("places");
        assert!(starts[0].abs() < 0.1 && starts[1] > 1.0, "{starts:?}");
    }

    #[test]
    fn a_word_has_what_follows_it() {
        assert_eq!(runs("one, two  three"), [5, 5, 5]);
        assert_eq!(runs("  one"), [2, 3]);
        assert_eq!(letters("e\u{301}\r\n"), [3, 2]);
        let long = "x".repeat(300);
        assert_eq!(runs(&long), [255, 45]);
    }

    #[test]
    fn a_secret_is_only_dots() {
        let found = rows("abc", Presentation::Password);
        assert_eq!(found[0].words, "\u{2022}\u{2022}\u{2022}");
    }
}
