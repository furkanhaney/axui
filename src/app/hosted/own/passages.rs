//! Text in any script, kept to one side of its room.
use super::brush::Brush;
use super::core::Kind;
use super::pane::Pane;
use super::prose::{self, Piece};
use super::text::{Face, Run};
use crate::app::hosted::Passage;
use crate::surface::{Point, Rect, Side};
use std::rc::Rc;

fn laid(pane: &Pane<'_>, passage: &Passage<'_>, width: f32) -> (Rc<Run>, bool) {
    let face = Face::scaled(passage.style, passage.scale.max(0.1));
    // Each row keeps to the passage's side of the room.
    let brush = Brush {
        side: passage.side,
        letters: Some(super::colors::of(passage.ink)),
        ..pane.brush()
    };
    if passage.lines == usize::MAX {
        return (brush.lay_out(face, passage.text, Some(width)), false);
    }
    // One line is wrapped, too: only so is what does not fit known by words.
    brush.shortened(face, passage.text, width, passage.lines.max(1))
}
/// Where a run starts. Rows that wrap have their side within it already; one
/// line on its own is only as wide as its words.
fn aside(room: Rect, width: f32, side: Side) -> f32 {
    let spare = room.width - width;
    room.x
        + match side {
            Side::Start => 0.0,
            Side::Middle => spare / 2.0,
            Side::End => spare,
        }
}

pub fn passage(pane: &mut Pane<'_>, passage: &Passage<'_>) {
    let ink = super::colors::of(passage.ink);
    let width = pane.flow.left().width;
    let (run, _) = laid(pane, passage, width);
    if run.cut {
        let face = Face::scaled(passage.style, passage.scale.max(0.1));
        let words = [Piece::plain(passage.text, ink)];
        prose::show_on(pane, face, passage.side, &words, false);
        return;
    }
    let rect = pane.flow.place(width, run.height);
    pane.sense(rect, Kind::Label, passage.text, true);
    let x = aside(rect, run.width, passage.side);
    pane.brush().put(&run, Point::new(x, rect.y), ink);
}

/// In the middle of `rect`'s height. Answers whether it was cut.
pub fn passage_at(pane: &mut Pane<'_>, rect: Rect, passage: &Passage<'_>) -> bool {
    let (run, cut) = laid(pane, passage, rect.width);
    let x = aside(rect, run.width, passage.side);
    let y = rect.center().y - run.height / 2.0;
    let ink = super::colors::of(passage.ink);
    pane.brush().put(&run, Point::new(x, y), ink);
    cut || run.cut
}
