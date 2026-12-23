//! What a part of the page is to someone who hears it instead of seeing it,
//! besides its name: its role, what it holds and whether it is on. `tree` hands
//! all of it to the system.
use crate::text::unicode::Row;
pub use accesskit::Role;
use std::rc::Rc;

/// A number that has two ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub now: f64,
    pub least: f64,
    pub most: f64,
    /// How far an arrow key moves it; 0 for one that only shows.
    pub step: f64,
}

/// How far content is scrolled, and the most it can be, across and down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroll {
    pub at: (f32, f32),
    pub most: (f32, f32),
}

/// The words of a part row by row, for who moves about in them.
#[derive(Clone, Debug, PartialEq)]
pub struct Script {
    /// Where they stand counts from the corner of the whole text, so that
    /// they stay the same while it moves.
    pub rows: Rc<Vec<Row>>,
    /// That corner, in the window.
    pub corner: (f32, f32),
    /// Where the chosen words begin and where the caret is, as bytes of what
    /// is shown.
    pub chosen: Option<(usize, usize)>,
    /// Whether words of it can be chosen.
    pub chooses: bool,
}
impl Script {
    /// The row and the letter in it for a byte.
    pub fn at(&self, byte: usize) -> (usize, usize) {
        let row = self.rows.partition_point(|row| row.from <= byte);
        let row = row.saturating_sub(1);
        let letter = self.rows.get(row).map_or(0, |row| row.letter(byte));
        (row, letter)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    /// None for the one its kind has anyway.
    pub role: Option<Role>,
    /// It is another piece of a part that is heard already.
    pub unheard: bool,
    /// What it holds, in words.
    pub value: Option<String>,
    pub number: Option<Number>,
    pub script: Option<Script>,
    /// What an empty field shows.
    pub hint: Option<String>,
    /// More about it than its name.
    pub about: Option<String>,
    /// The keys that do the same.
    pub keys: Option<String>,
    /// Whether what it opens is open.
    pub open: Option<bool>,
    /// It is there and cannot be used now, though the page is not switched off.
    pub off: bool,
    /// It can be pressed, though it is no button.
    pub presses: bool,
    /// It has a menu of its own.
    pub menu: bool,
    /// Its words can be chosen, not changed.
    pub fixed: bool,
    /// What comes into it is said at once.
    pub live: bool,
    /// The page behind it waits until it is gone.
    pub modal: bool,
    pub scroll: Option<Scroll>,
    /// How deep it is in a tree, from 1.
    pub level: Option<usize>,
    /// The part of it the arrows are at, where they walk its parts and it has
    /// the keyboard for them all.
    pub at: Option<super::core::Id>,
    /// The part that has the keyboard for it, as a tree has for its rows.
    pub of: Option<super::core::Id>,
    /// The row of a table, and the column in it.
    pub cell: Option<(usize, Option<usize>)>,
    /// The rows and columns of a table.
    pub table: Option<(usize, usize)>,
}
impl Said {
    pub fn role(role: Role) -> Self {
        Self {
            role: Some(role),
            ..Self::default()
        }
    }
}
