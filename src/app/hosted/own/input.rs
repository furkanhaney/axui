//! What a window tells the page, in words no windowing library owns.
pub use super::super::Button;
use super::super::{By, Key, KeyMove, Shortcut};
use crate::surface::Point;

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
            Shortcut::CommandAlt => (true, false, true),
            Shortcut::Shift => (false, true, false),
            Shortcut::Alt => (false, false, true),
            Shortcut::Plain => (false, false, false),
        };
        self.command == command && (self.shift || !shift) && (self.alt || !alt)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Press {
    pub key: Key,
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
    /// From here on it is a finger that presses, or no longer. It is where
    /// the pointer is, and presses the primary button.
    Finger(bool),
    Key(Press),
    /// A key went down or came up, for a page that plays the keyboard.
    Move(KeyMove),
    Text(char),
    /// The wheel turned this far across and down, in points: down is negative.
    Wheel(f32, f32),
    /// What the wheel's turn came as, before the event that says what it does.
    Turn(By, f32, f32),
    /// The button at the side of the pointer that goes back, or forward.
    Side {
        forward: bool,
        down: bool,
    },
    /// A pinch, or the wheel with Ctrl, asks to zoom by this factor.
    Zoom(f32),
    /// The window came to the front, or lost it.
    Front(bool),
}

impl Event {
    /// What the wheel's turn does with these keys held.
    pub fn rolled(across: f32, down: f32, mods: Mods) -> Self {
        if mods.command {
            Self::Zoom((down / 200.0).exp())
        } else if mods.shift {
            Self::Wheel(across + down, 0.0)
        } else {
            Self::Wheel(across, down)
        }
    }
}

/// What the pointer shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cursor {
    #[default]
    Arrow,
    Hand,
    /// Words can be chosen or typed here.
    Text,
    /// What a page asked for by name.
    Named(super::super::Cursor),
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
