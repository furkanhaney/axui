//! Many things in one place, such as the files of a folder: a ground they lie
//! on, pieces that are chosen, opened, carried and put down on one another,
//! and the edges that share the room out.
use super::{once, Row, Ui};
use crate::components::explorer::{Explorer, ExplorerResponse};
use crate::components::menu::Item;
use crate::surface::Rect;

/// What a person carries from one place to another. `kind` is the page's own
/// word, so that a place can tell what it could take.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Load {
    pub kind: String,
    pub ids: Vec<u64>,
}

/// One of many things, for [`Ui::piece`].
#[derive(Clone, Copy)]
pub struct Piece<'a> {
    /// Tells it from the others on this part of the page, wherever it moves.
    pub key: u64,
    pub rect: Rect,
    pub name: &'a str,
    pub chosen: bool,
    /// What the person carries when they drag it. Asked for once, as they
    /// start.
    pub load: Option<&'a dyn Fn() -> Load>,
}
impl<'a> Piece<'a> {
    pub fn new(key: u64, rect: Rect, name: &'a str) -> Self {
        Self {
            key,
            rect,
            name,
            chosen: false,
            load: None,
        }
    }
    /// Show it in the drawing; this only says it aloud.
    pub fn chosen(self, chosen: bool) -> Self {
        Self { chosen, ..self }
    }
    pub fn carries(self, load: &'a dyn Fn() -> Load) -> Self {
        Self {
            load: Some(load),
            ..self
        }
    }
}

/// What was done to a [`Ui::piece`] this frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    pub clicked: bool,
    /// The first click is also a click of its own.
    pub double_clicked: bool,
    /// The secondary button, which also opens the menu.
    pub other_clicked: bool,
    /// Held during the click.
    pub shift: bool,
    pub command: bool,
    /// The id of the menu row that was chosen.
    pub chosen: Option<String>,
    /// It is being carried.
    pub carried: bool,
}

/// What is over a [`Ui::landing`], and what was let go there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landing {
    pub over: Option<Load>,
    pub dropped: Option<Load>,
}

/// A rectangle being drawn over a [`Ui::ground`] to choose what it touches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sweep {
    pub rect: Rect,
    /// This is its first frame: remember here what was chosen before it.
    pub began: bool,
    /// The command key was held as it began, to add to that.
    pub command: bool,
}
impl Sweep {
    pub fn touches(&self, piece: Rect) -> bool {
        let at = self.rect;
        at.x <= piece.right()
            && piece.x <= at.right()
            && at.y <= piece.bottom()
            && piece.y <= at.bottom()
    }
}

/// What was done to the empty part of a [`Ui::ground`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ground {
    pub clicked: bool,
    pub other_clicked: bool,
    /// The id of the menu row that was chosen.
    pub chosen: Option<String>,
}

/// An edge the person drags, for [`Ui::split`] and [`Ui::divider`].
#[derive(Clone, Copy, Debug)]
pub struct Divider<'a> {
    pub id: &'a str,
    /// What a screen reader calls it.
    pub label: &'a str,
    /// It lies between two parts one above the other, not side by side.
    pub down: bool,
    /// The least and the most it leaves on its left, or above it.
    pub least: f32,
    pub most: f32,
}

impl Ui<'_> {
    /// One thing among many, drawn in its rectangle. Parts of its own that are
    /// pressed, such as a field to rename it in, are pressed instead of it.
    /// While it is carried its drawing goes with the pointer.
    pub fn piece(
        &mut self,
        piece: Piece<'_>,
        menu: &[Item<'_>],
        draw: impl FnOnce(&mut Ui<'_>, Row),
    ) -> Touched {
        let mut draw = Some(draw);
        self.0.piece(piece, menu, &mut |parts, row| {
            if let Some(draw) = draw.take() {
                draw(&mut Ui(parts), row);
            }
        })
    }
    /// A place that things carried can be put down in, over whatever is drawn
    /// there. The page says whether it takes them, and shows it.
    pub fn landing(&mut self, rect: Rect) -> Landing {
        self.0.landing(rect)
    }
    /// The room left, as the ground many pieces lie on. A drag that starts on
    /// none of them sweeps out a rectangle, which is shown over them.
    pub fn ground(
        &mut self,
        id: &str,
        menu: &[Item<'_>],
        draw: impl FnOnce(&mut Ui<'_>, Option<Sweep>),
    ) -> Ground {
        let mut draw = Some(draw);
        self.0.ground(id, menu, &mut |parts, sweep| {
            if let Some(draw) = draw.take() {
                draw(&mut Ui(parts), sweep);
            }
        })
    }
    /// Shares the room left between two parts, `size` of it to the first.
    /// `draw` gets each, and whether it is the second. Answers whether the
    /// person moved the edge.
    pub fn split(
        &mut self,
        divider: Divider<'_>,
        size: &mut f32,
        mut draw: impl FnMut(&mut Ui<'_>, bool),
    ) -> bool {
        self.0.split(divider, size, &mut |parts, second| {
            draw(&mut Ui(parts), second);
        })
    }
    /// The edge that ends `part`, such as a column's heading: its right side,
    /// or its foot. `size` is the part's. Nothing is drawn but the edge.
    pub fn divider(&mut self, part: Rect, divider: Divider<'_>, size: &mut f32) -> bool {
        self.0.divider(part, divider, size)
    }
    /// The room left, scrolling down from `offset`, which follows the person
    /// and which the page may also set. A drag inside does not scroll it.
    pub fn scroll_from(&mut self, id: &str, offset: &mut f32, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.scroll_from(id, offset, &mut once(draw));
    }
    /// A part as high as the room left, for content that may be wider than it.
    /// A drag inside does not scroll it.
    pub fn scroll_across(&mut self, id: &str, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.scroll_across(id, &mut once(draw));
    }
    /// An Explorer's tree alone, for a page that has its own sidebar.
    /// Everywhere else use [`super::Context::explorer`].
    pub fn explorer_tree(&mut self, explorer: &mut Explorer) -> ExplorerResponse {
        self.0.explorer_tree(explorer)
    }
}
