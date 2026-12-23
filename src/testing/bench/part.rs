//! A part of the page as a screen reader hears it.
use crate::surface::Rect;

/// What sort of part it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    /// One of several, of which one is chosen.
    Choice,
    /// On or off by itself.
    Check,
    Link,
    /// Takes text.
    Field,
    /// Opens a list to choose from.
    Picker,
    Slider,
    Number,
    Tab,
    /// An entry of a list or a tree.
    Entry,
    MenuItem,
    /// Written words.
    Words,
    Heading,
    Image,
    /// Shows how much there is of something.
    Meter,
    Row,
    Cell,
    Table,
    Dialog,
    /// It only holds others, or is something rarer.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub(super) own: u64,
    pub kind: Kind,
    /// What it is called. For written words, the words.
    pub name: String,
    /// What it holds, such as a field's text or a slider's place.
    pub value: Option<String>,
    /// The number it holds, if it holds one.
    pub number: Option<f64>,
    /// More about it than its name.
    pub about: Option<String>,
    /// The keys that do the same.
    pub keys: Option<String>,
    pub rect: Rect,
    /// Whether it is on or chosen, if it can be.
    pub on: Option<bool>,
    /// Whether what it opens is open.
    pub open: Option<bool>,
    pub focused: bool,
    /// It is there and cannot be used now.
    pub off: bool,
    /// The page behind it waits until it is gone.
    pub modal: bool,
    /// How deep it is in a tree, from 1.
    pub level: Option<usize>,
}
impl Part {
    /// Whether `other` is this part, seen in another frame perhaps, when it may
    /// look or be called differently.
    pub fn is(&self, other: &Part) -> bool {
        self.own == other.own
    }
}

/// A box as it was painted, such as a card or the ring around what has the
/// keyboard. Its colours are red, green, blue and how little shows through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Painted {
    pub rect: Rect,
    /// The part of the page that could show it. It is cut off outside it.
    pub clip: Rect,
    pub fill: Option<[u8; 4]>,
    /// Its outline, and how wide that is.
    pub line: Option<([u8; 4], f32)>,
}

/// An image as it was painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub(super) own: u64,
    pub rect: Rect,
    /// The part of the page that could show it. It is cut off outside it.
    pub clip: Rect,
    /// Its pixels stay squares when it is enlarged.
    pub crisp: bool,
    /// How many of the page's painted boxes lie behind it.
    pub above: usize,
}
impl Picture {
    /// Whether `other` shows the same image, elsewhere or in another frame.
    pub fn is(&self, other: &Picture) -> bool {
        self.own == other.own
    }
}
