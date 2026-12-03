//! Display policy never changes the authoritative UTF-8 document.
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Presentation {
    #[default]
    Paragraphs,
    /// Render hard separators as spaces on one visual line.
    SingleLine,
    /// Render one bullet per extended grapheme cluster on one visual line.
    Password,
}
impl Presentation {
    /// Explicit single-line input policy. Existing documents are not rewritten.
    /// CR and LF each become one space, retaining the shared fields' paste behavior.
    pub fn prepare_input(self, text: &str) -> Cow<'_, str> {
        if self != Self::Paragraphs && text.contains(hard_separator) {
            Cow::Owned(
                text.chars()
                    .map(|c| if hard_separator(c) { ' ' } else { c })
                    .collect(),
            )
        } else {
            Cow::Borrowed(text)
        }
    }
}
fn hard_separator(c: char) -> bool {
    matches!(
        c,
        '\r' | '\n' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

#[derive(Clone)]
pub(crate) struct Presented {
    pub text: String,
    // (source byte, displayed byte), including the end boundary.
    boundaries: Vec<(usize, usize)>,
}
impl Presented {
    pub fn new(source: &str, mode: Presentation) -> Self {
        let mut result = Self {
            text: String::new(),
            boundaries: Vec::new(),
        };
        if mode == Presentation::Paragraphs {
            result.text = source.into();
            return result;
        }
        match mode {
            Presentation::Password => {
                for range in crate::text::unicode::graphemes(source) {
                    result.boundaries.push((range.start, result.text.len()));
                    result.text.push('•');
                }
            }
            _ => {
                for (byte, c) in source.char_indices() {
                    result.boundaries.push((byte, result.text.len()));
                    result.text.push(if hard_separator(c) { ' ' } else { c });
                }
            }
        }
        result.boundaries.push((source.len(), result.text.len()));
        result
    }
    pub fn display_byte(&self, source: usize) -> usize {
        if self.boundaries.is_empty() {
            return source;
        }
        self.boundaries[self
            .boundaries
            .partition_point(|&(s, _)| s <= source)
            .saturating_sub(1)]
        .1
    }
    pub fn source_byte(&self, display: usize) -> usize {
        if self.boundaries.is_empty() {
            return display;
        }
        self.boundaries[self
            .boundaries
            .partition_point(|&(_, d)| d <= display)
            .saturating_sub(1)]
        .0
    }
}
