//! The mark of a part this backend does not have yet.
use super::brush::{Brush, START};
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};

pub const HEIGHT: f32 = 26.0;

/// Draws a box that says `part` is missing. Every gap in the backend comes
/// through here, so a screenshot shows it and a search for this name lists
/// what is left to build.
pub fn unbuilt(brush: &Brush<'_>, rect: Rect, part: &str) {
    let pal = palette::current();
    brush.fill(rect, 5.0, pal.danger_wash);
    brush.outline(rect, 5.0, 1.0, pal.danger);
    let at = Point::new(rect.x + 8.0, rect.y + HEIGHT / 2.0);
    let words = format!("not built yet: {part}");
    let brush = brush.within(rect);
    brush.text(at, START, Token::Metadata, &words, pal.fg);
}
