//! The design system's icons and mark, with this backend's brush as the pen.
use super::brush::Brush;
use crate::design::icons::{trace, trace_mark, Icon, Pen};
use crate::design::palette::Color;
use crate::surface::{Point, Rect};

struct Inked<'b, 'a>(&'b Brush<'a>, Color);
impl Inked<'_, '_> {
    fn at(&self, strength: f32) -> Color {
        if strength < 1.0 {
            self.1.gamma_multiply(strength)
        } else {
            self.1
        }
    }
}
impl Pen for Inked<'_, '_> {
    fn line(&self, from: Point, to: Point, width: f32, strength: f32) {
        self.0.line(from, to, width, self.at(strength));
    }
    fn path(&self, points: &[Point], width: f32, strength: f32) {
        self.0.path(points, false, width, self.at(strength));
    }
    fn ring(&self, center: Point, radius: f32, width: f32, strength: f32) {
        self.0.ring(center, radius, width, self.at(strength));
    }
    fn disc(&self, center: Point, radius: f32, strength: f32) {
        self.0.disc(center, radius, self.at(strength));
    }
    fn frame(&self, rect: Rect, radius: f32, width: f32, strength: f32) {
        // Half of it goes outside; the brush draws all of it inside.
        let (outer, round) = (rect.inset(-width / 2.0), radius + width / 2.0);
        self.0.outline(outer, round, width, self.at(strength));
    }
    fn block(&self, rect: Rect, strength: f32) {
        self.0.fill(rect, 0.0, self.at(strength));
    }
    fn area(&self, corners: &[Point], strength: f32) {
        self.0.shape(corners, self.at(strength));
    }
}

/// Draws `icon` in the largest square in the middle of `rect`.
pub fn draw(brush: &Brush<'_>, rect: Rect, icon: Icon, color: Color) {
    trace(&Inked(brush, color), rect, icon);
}
/// Rasat's eye, for an app with no icon of its own.
pub fn mark(brush: &Brush<'_>, rect: Rect, color: Color, ground: Color) {
    trace_mark(&Inked(brush, color), &Inked(brush, ground), rect);
}
