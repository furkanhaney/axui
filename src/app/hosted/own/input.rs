//! What a window tells the page, in words no windowing library owns.
use super::super::{Key, Shortcut};
use crate::surface::Point;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Primary,
    Other,
}

/// The hosted [`Key`]s and Tab, which moves the focus and which apps never see.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Tab,
    Of(Key),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    /// Ctrl, or Cmd on a Mac.
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}
impl Mods {
    /// Whether these are the keys `wanted` asks for. Shift and Alt may be
    /// held besides, since some keyboards need them to type the key at all.
    pub fn fit(self, wanted: &Shortcut) -> bool {
        let (command, shift, alt) = match wanted {
            Shortcut::Command => (true, false, false),
            Shortcut::CommandShift => (true, true, false),
            Shortcut::Shift => (false, true, false),
            Shortcut::Alt => (false, false, true),
            Shortcut::Plain => (false, false, false),
        };
        self.command == command && (self.shift || !shift) && (self.alt || !alt)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Press {
    pub code: Code,
    pub mods: Mods,
    /// The key was already down and is repeating.
    pub repeat: bool,
}

/// Positions are in points.
#[derive(Clone, Copy)]
pub enum Event {
    Moved(Point),
    Left,
    Button(Button, bool),
    Key(Press),
    Text(char),
    /// The window came to the front, or lost it.
    Front(bool),
}

/// What the pointer shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    Resize(Side),
}

/// A side or corner of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
    NorthWest,
}
