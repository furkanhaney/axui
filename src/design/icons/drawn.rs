//! What of `icons` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::surface::Point;
use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};

/// Draw an icon centred in `rect`, stroked in `color`: [`trace`] with egui's painter.
///
/// Draws nothing while [`no_icons`] is armed — the rect is already allocated by the caller,
/// so the layout holds and only the glyph goes.
pub fn draw_icon(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    trace(&PainterPen(p, color), logical(rect), icon);
}

pub(crate) fn logical(rect: Rect) -> crate::surface::Rect {
    crate::surface::Rect {
        x: rect.min.x,
        y: rect.min.y,
        width: rect.width(),
        height: rect.height(),
    }
}

pub(crate) struct PainterPen<'a>(pub &'a Painter, pub Color32);
impl PainterPen<'_> {
    fn color(&self, strength: f32) -> Color32 {
        if strength < 1.0 {
            self.1.gamma_multiply(strength)
        } else {
            self.1
        }
    }
    fn stroke(&self, width: f32, strength: f32) -> Stroke {
        Stroke::new(width, self.color(strength))
    }
}
impl Pen for PainterPen<'_> {
    fn line(&self, from: Point, to: Point, width: f32, strength: f32) {
        let ends = [pos(from), pos(to)];
        self.0.line_segment(ends, self.stroke(width, strength));
    }
    fn path(&self, points: &[Point], width: f32, strength: f32) {
        let points = points.iter().map(|&p| pos(p)).collect();
        let stroke = self.stroke(width, strength);
        self.0.add(egui::Shape::line(points, stroke));
    }
    fn ring(&self, center: Point, radius: f32, width: f32, strength: f32) {
        let stroke = self.stroke(width, strength);
        self.0.circle_stroke(pos(center), radius, stroke);
    }
    fn disc(&self, center: Point, radius: f32, strength: f32) {
        self.0
            .circle_filled(pos(center), radius, self.color(strength));
    }
    fn frame(&self, rect: crate::surface::Rect, radius: f32, width: f32, strength: f32) {
        let stroke = self.stroke(width, strength);
        let middle = egui::StrokeKind::Middle;
        self.0.rect_stroke(native(rect), radius, stroke, middle);
    }
    fn block(&self, rect: crate::surface::Rect, strength: f32) {
        self.0.rect_filled(native(rect), 0.0, self.color(strength));
    }
    fn area(&self, corners: &[Point], strength: f32) {
        let corners = corners.iter().map(|&p| pos(p)).collect();
        let color = self.color(strength);
        self.0
            .add(egui::Shape::convex_polygon(corners, color, Stroke::NONE));
    }
}
pub(super) fn pos(p: Point) -> Pos2 {
    Pos2::new(p.x, p.y)
}
pub(super) fn native(r: crate::surface::Rect) -> Rect {
    Rect::from_min_size(Pos2::new(r.x, r.y), Vec2::new(r.width, r.height))
}
