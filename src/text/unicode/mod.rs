//! Unicode 16.0 normalization and bidi, Unicode 17.0 segmentation. Original strings are never implicitly normalized.
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;
use unicode_segmentation::UnicodeSegmentation;

pub use unicode_bidi::{BidiInfo, Level};

/// Version of the UCD used for normalization and bidi.
pub const VERSION: (u8, u8, u8) = (16, 0, 0);

/// Version of the UCD used for grapheme and word segmentation. Moved from
/// 16.0 on 2026-09-22 because Servo (the Web app's engine) requires the
/// 1.13 line of `unicode-segmentation`, and an exact pin in the kit is
/// resolved once for every consumer.
pub const SEGMENTATION_VERSION: (u8, u8, u8) = (17, 0, 0);

/// Explicit normalization policy; never applied to storage or editing implicitly.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Normalization {
    Nfc,
    Nfd,
    Nfkc,
    Nfkd,
}

/// Normalize a comparison key or another value whose contract requests this form.
#[must_use]
pub fn normalize(text: &str, form: Normalization) -> String {
    match form {
        Normalization::Nfc => text.nfc().collect(),
        Normalization::Nfd => text.nfd().collect(),
        Normalization::Nfkc => text.nfkc().collect(),
        Normalization::Nfkd => text.nfkd().collect(),
    }
}

/// Extended grapheme clusters as UTF-8 byte ranges (UAX #29, default rules).
pub fn graphemes(text: &str) -> impl DoubleEndedIterator<Item = Range<usize>> + '_ {
    text.grapheme_indices(true)
        .map(|(start, s)| start..start + s.len())
}

/// All word-boundary segments, including whitespace and punctuation (UAX #29).
pub fn word_segments(text: &str) -> impl Iterator<Item = Range<usize>> + '_ {
    text.split_word_bound_indices()
        .map(|(start, s)| start..start + s.len())
}

/// Whether an offset is a permitted extended-grapheme caret position.
#[must_use]
pub fn is_boundary(text: &str, byte: usize) -> bool {
    byte == text.len() || graphemes(text).any(|range| range.start == byte)
}

mod document;
pub(crate) use document::wipe;
pub use document::Document;
mod presentation;
pub use presentation::Presentation;
pub(crate) mod keys;
#[cfg(feature = "egui")]
pub(crate) use keys::press;
pub(crate) use keys::{Did, EditKey, EditMods};
mod layout;
pub use layout::{FittedText, Layout, LayoutOptions, Motion, Raster, TextImage, TextSystem};
#[cfg(feature = "own-backend")]
pub(crate) use layout::{Look, Row};

/// Default UAX #14 opportunities, shared with the layout engine.
pub use uax14_linebreak::{linebreaks, BreakOpportunity};
pub const LINE_BREAK_VERSION: (u8, u8, u8) = uax14_linebreak::UNICODE_VERSION;
