//! What one frame draws, in order. Keeping the list rather than drawing at
//! once lets a frame be compared with the one before it, so only the pixels
//! that changed are drawn again, and lets tests read what was drawn.
use super::facets::Facets;
use super::raster::{around, Area, Mask, Paint, Picture, Pixels, Round};
use std::rc::Rc;
use std::sync::Arc;

/// Shapes in physical pixels.
#[derive(Clone, Debug)]
pub enum Shape {
    Fill(Round),
    Edge(Round, f32),
    Line((f32, f32), (f32, f32), f32),
    Path(Vec<(f32, f32)>, bool, f32),
    Convex(Vec<(f32, f32)>),
    Triangles(Vec<[(f32, f32); 3]>),
    /// A picture, its place, and the part of it shown: its left, top, right
    /// and bottom as fractions of its size.
    Picture(Arc<Picture>, Round, [f32; 4]),
    /// Triangles with a colour at each corner, or wearing a picture.
    Facets(Arc<Facets>),
    /// A mask and its top left corner. The words are for a bench.
    Text(
        Rc<Mask>,
        (i32, i32),
        #[cfg_attr(
            not(any(test, feature = "accesskit")),
            allow(dead_code, reason = "read by a bench")
        )]
        Rc<str>,
    ),
}
impl PartialEq for Shape {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Fill(a), Self::Fill(b)) => a == b,
            (Self::Edge(a, v), Self::Edge(b, w)) => a == b && v == w,
            (Self::Line(a, b, v), Self::Line(c, d, w)) => a == c && b == d && v == w,
            (Self::Path(a, c, v), Self::Path(b, d, w)) => a == b && c == d && v == w,
            (Self::Convex(a), Self::Convex(b)) => a == b,
            (Self::Triangles(a), Self::Triangles(b)) => a == b,
            (Self::Picture(a, p, c), Self::Picture(b, q, d)) => {
                Arc::ptr_eq(a, b) && p == q && c == d
            }
            (Self::Facets(a), Self::Facets(b)) => Facets::same(a, b),
            // Masks are cached, so the same text is the same mask.
            (Self::Text(a, p, _), Self::Text(b, q, _)) => Rc::ptr_eq(a, b) && p == q,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Higher layers are drawn over lower ones, whichever came first.
    pub layer: u8,
    pub clip: Area,
    pub paint: Paint,
    pub shape: Shape,
}
impl Item {
    pub fn bounds(&self) -> Area {
        let shape = match &self.shape {
            Shape::Fill(round) | Shape::Edge(round, _) => round.bounds(),
            Shape::Line(a, b, width) => around(&[*a, *b], width / 2.0 + 1.0),
            Shape::Path(points, _, width) => around(points, width / 2.0 + 1.0),
            Shape::Convex(points) => around(points, 1.0),
            Shape::Triangles(corners) => around(corners.as_flattened(), 1.0),
            Shape::Picture(_, place, _) => place.bounds(),
            Shape::Facets(facets) => facets.bounds,
            Shape::Text(mask, (x, y), _) => mask.area(*x, *y),
        };
        shape.and(self.clip)
    }
    fn draw(&self, pixels: &mut Pixels, area: Area) {
        let (clip, paint) = (self.clip.and(area), self.paint);
        match &self.shape {
            Shape::Fill(round) => pixels.fill(clip, *round, paint),
            Shape::Edge(round, width) => pixels.edge(clip, *round, *width, paint),
            Shape::Line(a, b, width) => pixels.line(clip, *a, *b, *width, paint),
            Shape::Path(points, closed, width) => {
                pixels.path(clip, points, *closed, *width, paint);
            }
            Shape::Convex(points) => pixels.convex(clip, points, paint),
            Shape::Triangles(corners) => pixels.triangles(clip, corners, paint),
            Shape::Picture(picture, place, part) => {
                pixels.picture(clip, *place, picture, *part, paint[3]);
            }
            Shape::Facets(facets) => facets.draw(pixels, clip, paint[3]),
            Shape::Text(mask, at, _) => pixels.mask(clip, *at, mask, paint),
        }
    }
}

/// Draws the part of `items` inside `area`.
pub fn draw(items: &[Item], pixels: &mut Pixels, area: Area) {
    for item in items {
        if !item.bounds().and(area).is_empty() {
            item.draw(pixels, area);
        }
    }
}

/// The area that looks different once `new` replaces `old`; empty when
/// nothing does. What both lists share at their start and end is left out.
pub fn changed(old: &[Item], new: &[Item]) -> Area {
    let start = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[start..], &new[start..]);
    let end = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (old, new) = (&old[..old.len() - end], &new[..new.len() - end]);
    old.iter()
        .chain(new)
        .fold(Area::default(), |area, item| area.around(item.bounds()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(left: f32, paint: Paint) -> Item {
        Item {
            layer: 0,
            clip: Area::new(0, 0, 60, 40),
            paint,
            shape: Shape::Fill(Round {
                left,
                top: 5.0,
                right: left + 10.0,
                bottom: 15.0,
                radius: 3.0,
            }),
        }
    }

    #[test]
    fn redrawing_only_what_changed_gives_the_same_picture() {
        let ground = |paint| Item {
            shape: Shape::Fill(Round {
                left: 0.0,
                top: 0.0,
                right: 60.0,
                bottom: 40.0,
                radius: 0.0,
            }),
            ..square(0.0, paint)
        };
        let veil = square(18.0, [0, 0, 255, 90]);
        let base = ground([9, 9, 9, 255]);
        let old = [base.clone(), square(10.0, [255, 0, 0, 255]), veil.clone()];
        let new = [
            base,
            square(14.0, [255, 0, 0, 255]),
            square(30.0, [0, 255, 0, 255]),
            veil,
        ];
        let area = changed(&old, &new);
        assert!(area.left >= 9 && area.right <= 41 && area.bottom <= 16);
        let mut patched = Pixels::new(60, 40);
        let all = patched.area();
        draw(&old, &mut patched, all);
        draw(&new, &mut patched, area);
        let mut fresh = Pixels::new(60, 40);
        draw(&new, &mut fresh, all);
        assert!(patched.data == fresh.data);
    }

    #[test]
    fn the_same_list_changes_nothing() {
        let list = [square(1.0, [1; 4]), square(20.0, [2; 4])];
        assert!(changed(&list, &list.clone()).is_empty());
        assert!(!changed(&list, &list[..1]).is_empty());
        assert!(!changed(&[], &list).is_empty());
    }
}
