//! Draws in points and palette colours onto the frame's list, clipped and
//! snapped to whole pixels.
use super::colors;
use super::core::Core;
use super::facets::Facets;
use super::list::{Item, Shape};
use super::raster::{Area, Mask, Picture, Round, View};
use super::text::{self, Face, Run, Setting};
use crate::design::palette::{self, Color};
use crate::surface::{Point, Rect, Side};
use crate::text::unicode::graphemes;
use std::rc::Rc;
use std::sync::Arc;

/// Which point of a line of text is put at the point given: 0 is its left or
/// top, 1 its right or bottom.
pub type Anchor = (f32, f32);
pub const MIDDLE: Anchor = (0.5, 0.5);
pub const START: Anchor = (0.0, 0.5);
pub const END: Anchor = (1.0, 0.5);

#[derive(Clone, Copy)]
pub struct Brush<'a> {
    pub core: &'a Core,
    pub clip: Rect,
    /// How opaque everything is, from 0 to 1; a switched off part is paler.
    pub strength: f32,
    /// Which side of their width wrapped rows stand on.
    pub side: Side,
    /// The ink letters are weighed for, where it is not the page's usual one.
    pub letters: Option<Color>,
}

/// The part of both rectangles, or an empty one between them.
pub fn overlap(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect {
        x,
        y,
        width: (a.right().min(b.right()) - x).max(0.0),
        height: (a.bottom().min(b.bottom()) - y).max(0.0),
    }
}

impl<'a> Brush<'a> {
    pub fn new(core: &'a Core, clip: Rect) -> Self {
        Self {
            core,
            clip,
            strength: 1.0,
            side: Side::Start,
            letters: None,
        }
    }
    pub fn within(self, clip: Rect) -> Self {
        Self {
            clip: overlap(self.clip, clip),
            ..self
        }
    }

    fn add(&self, color: Color, shape: impl FnOnce(f32) -> Shape) {
        let mut paint = colors::paint(color);
        paint[3] = (f32::from(paint[3]) * self.strength).round() as u8;
        if paint[3] == 0 {
            return;
        }
        let clip = self.clip;
        self.core.with(|s| {
            let item = Item {
                layer: s.layer,
                clip: around(clip, s.scale),
                paint,
                shape: shape(s.scale),
            };
            let words = matches!(item.shape, Shape::Text(..));
            if !item.bounds().is_empty() || words && s.keeps_unseen {
                s.items.push(item);
            }
        });
    }

    pub fn fill(&self, rect: Rect, radius: f32, color: Color) {
        self.add(color, |scale| Shape::Fill(snapped(rect, radius, scale)));
    }
    /// A border inside `rect`.
    pub fn outline(&self, rect: Rect, radius: f32, width: f32, color: Color) {
        self.add(color, |scale| {
            Shape::Edge(snapped(rect, radius, scale), width * scale)
        });
    }
    pub fn disc(&self, center: Point, radius: f32, color: Color) {
        self.add(color, |scale| Shape::Fill(disc(center, radius, scale)));
    }
    /// A circle's edge, half of it on each side of `radius`.
    pub fn ring(&self, center: Point, radius: f32, width: f32, color: Color) {
        self.add(color, |scale| {
            Shape::Edge(disc(center, radius + width / 2.0, scale), width * scale)
        });
    }
    pub fn line(&self, from: Point, to: Point, width: f32, color: Color) {
        self.add(color, |scale| {
            let (mut a, mut b) = (pixel(from, scale), pixel(to, scale));
            let width = width * scale;
            // A level or upright line is put on whole pixels, so a hairline
            // is one sharp pixel and not two faint ones.
            let snap = |v: f32| (v - width / 2.0).round() + width / 2.0;
            if a.1 == b.1 {
                a.1 = snap(a.1);
                b.1 = a.1;
            } else if a.0 == b.0 {
                a.0 = snap(a.0);
                b.0 = a.0;
            }
            Shape::Line(a, b, width)
        });
    }
    pub fn path(&self, points: &[Point], closed: bool, width: f32, color: Color) {
        self.add(color, |scale| {
            Shape::Path(pixels(points, scale), closed, width * scale)
        });
    }
    pub fn shape(&self, corners: &[Point], color: Color) {
        self.add(color, |scale| Shape::Convex(pixels(corners, scale)));
    }

    /// Triangles that cover what they share as if they were one shape.
    pub fn triangles(&self, corners: &[[Point; 3]], color: Color) {
        self.add(color, |scale| {
            let corners = corners.iter().map(|c| c.map(|p| pixel(p, scale)));
            Shape::Triangles(corners.collect())
        });
    }
    /// `part` of a picture, as fractions of its size, stretched over `rect`.
    pub fn picture(&self, rect: Rect, picture: Arc<Picture>, part: Rect, radius: f32) {
        let view = View::part([part.x, part.y, part.right(), part.bottom()]);
        self.viewed(rect, picture, view, radius);
    }
    /// What `view` shows of a picture, stretched over `rect`.
    pub fn viewed(&self, rect: Rect, picture: Arc<Picture>, view: View, radius: f32) {
        self.add(palette::color([255; 3]), |scale| {
            Shape::Picture(picture, snapped(rect, radius, scale), view)
        });
    }

    /// What the app drew on the graphics device, stretched over `rect`.
    #[cfg(feature = "wgpu")]
    pub fn scene(&self, rect: Rect, id: u64) {
        self.add(palette::color([255; 3]), |scale| {
            Shape::Scene(id, snapped(rect, 0.0, scale))
        });
    }

    /// Triangles with colours of their own, already in pixels.
    pub fn facets(&self, facets: Arc<Facets>) {
        self.add(palette::color([255; 3]), |_| Shape::Facets(facets));
    }

    /// Runs `draw` and puts what it draws under everything drawn since the
    /// list was `mark` long: a ground whose size only its content knows.
    pub fn behind(&self, mark: usize, draw: impl FnOnce()) {
        let end = self.core.with(|s| s.items.len());
        draw();
        self.core.with(|s| s.items[mark..].rotate_left(end - mark));
    }
    /// How long the list is, for [`Brush::behind`].
    pub fn mark(&self) -> usize {
        self.core.with(|s| s.items.len())
    }

    pub fn lay_out(&self, face: Face, words: &str, wrap: Option<f32>) -> Rc<Run> {
        self.lay_out_in("", face, words, wrap)
    }
    /// [`Brush::lay_out`] in an added face, or the interface's own when `own`
    /// is empty.
    pub fn lay_out_in(&self, own: &str, face: Face, words: &str, wrap: Option<f32>) -> Rc<Run> {
        let usual = || palette::current().is_light;
        let setting = Setting {
            own,
            wrap,
            side: self.side,
            light: self.letters.map_or_else(usual, text::dark),
        };
        self.core
            .with(|s| s.text.set(words, face, setting, s.scale))
    }
    /// `words` wrapped to `width` and cut with an ellipsis after `lines`.
    /// Answers whether they were cut, too.
    pub fn shortened(&self, face: Face, words: &str, width: f32, lines: usize) -> (Rc<Run>, bool) {
        let one = self.lay_out(face, "", None).height;
        let fit = |words: &str| {
            if lines == 1 {
                let run = self.lay_out(face, words, None);
                return (run.width <= width + 0.01).then_some(run);
            }
            let run = self.lay_out(face, words, Some(width));
            (run.height <= one * (lines as f32 + 0.5)).then_some(run)
        };
        if let Some(run) = fit(words) {
            return (run, false);
        }
        let ends: Vec<usize> = graphemes(words).map(|part| part.start).collect();
        let cut = |keep: usize| format!("{}\u{2026}", words[..ends[keep]].trim_end());
        // The most letters that still fit; none may not fit either.
        let (mut least, mut most) = (0, ends.len().saturating_sub(1));
        while least < most {
            let middle = (least + most).div_ceil(2);
            if fit(&cut(middle)).is_some() {
                least = middle;
            } else {
                most = middle - 1;
            }
        }
        let wrap = (lines > 1).then_some(width);
        (self.lay_out(face, &cut(least), wrap), true)
    }
    pub fn put(&self, run: &Run, corner: Point, color: Color) {
        let clip = self.clip;
        let (mask, at) = self.core.with(|s| {
            let (x, y) = (corner.x * s.scale, corner.y * s.scale);
            let reach = run.reach(x, y, s.scale);
            if around(clip, s.scale).and(reach).is_empty() {
                // Nobody sees it, so only its box is known, to a bench.
                let box_of = |v: f32| (v * s.scale).ceil() as usize;
                let mask = Mask::blank(box_of(run.width), box_of(run.height));
                return (Arc::new(mask), (x.round() as i32, y.round() as i32));
            }
            let letters = s.text.letters(run);
            (letters.mask.clone(), run.place(letters, x, y))
        });
        self.add(color, |_| Shape::Text(mask, at, run.words.clone()));
    }
    /// A mask with its corner at a point, on whole pixels.
    pub fn stamp(&self, mask: &Arc<Mask>, corner: Point, words: Arc<str>, color: Color) {
        self.add(color, |scale| {
            let (x, y) = pixel(corner, scale);
            Shape::Text(mask.clone(), (x.round() as i32, y.round() as i32), words)
        });
    }
    /// Writes one line and answers its place.
    pub fn text(
        &self,
        at: Point,
        anchor: Anchor,
        face: impl Into<Face>,
        words: &str,
        color: Color,
    ) -> Rect {
        let run = self.lay_out(face.into(), words, None);
        let place = run.around(at, anchor);
        self.put(&run, Point::new(place.x, place.y), color);
        place
    }
}

/// The whole pixels of a rectangle.
fn around(rect: Rect, scale: f32) -> Area {
    let px = |v: f32| (v * scale).round() as i32;
    Area::new(px(rect.x), px(rect.y), px(rect.right()), px(rect.bottom()))
}
fn pixel(p: Point, scale: f32) -> (f32, f32) {
    (p.x * scale, p.y * scale)
}
fn pixels(points: &[Point], scale: f32) -> Vec<(f32, f32)> {
    points.iter().map(|&p| pixel(p, scale)).collect()
}
fn snapped(rect: Rect, radius: f32, scale: f32) -> Round {
    Round {
        left: (rect.x * scale).round(),
        top: (rect.y * scale).round(),
        right: (rect.right() * scale).round(),
        bottom: (rect.bottom() * scale).round(),
        radius: radius * scale,
    }
}
fn disc(center: Point, radius: f32, scale: f32) -> Round {
    let ((x, y), radius) = (pixel(center, scale), radius * scale);
    Round {
        left: x - radius,
        top: y - radius,
        right: x + radius,
        bottom: y + radius,
        radius,
    }
}
