//! The design system's icons, for this backend's brush. `design::icons` draws
//! with egui's painter, so the few needed so far are repeated here; any other
//! shows as a crossed box, which is easy to see and to find.
use super::brush::Brush;
use crate::design::icons::{no_icons, Icon};
use crate::surface::{Point, Rect};
use egui::Color32;

/// Draws `icon` in the largest square in the middle of `rect`.
pub fn draw(brush: &Brush<'_>, rect: Rect, icon: Icon, color: Color32) {
    if no_icons() {
        return;
    }
    // Icons are drawn on a grid of 24 by 24, with lines 2 wide.
    let scale = rect.width.min(rect.height) / 24.0;
    let corner = rect.center().offset(-12.0 * scale, -12.0 * scale);
    let at = |(x, y): (f32, f32)| corner.offset(x * scale, y * scale);
    let path = |points: &[(f32, f32)], closed: bool| {
        let points: Vec<Point> = points.iter().map(|&p| at(p)).collect();
        brush.path(&points, closed, 2.0 * scale, color);
    };
    let line = |a, b| brush.line(at(a), at(b), 2.0 * scale, color);
    let dot = |p, radius: f32| brush.disc(at(p), radius * scale, color);
    match icon {
        Icon::Plus => {
            line((12.0, 5.0), (12.0, 19.0));
            line((5.0, 12.0), (19.0, 12.0));
        }
        Icon::Close => {
            line((5.0, 5.0), (19.0, 19.0));
            line((19.0, 5.0), (5.0, 19.0));
        }
        Icon::Polyline => {
            let points = [(3.0, 18.0), (9.0, 7.0), (15.0, 15.0), (21.0, 5.0)];
            path(&points, false);
            for p in points {
                dot(p, 1.7);
            }
        }
        _ => {
            path(&[(3.0, 3.0), (21.0, 3.0), (21.0, 21.0), (3.0, 21.0)], true);
            line((3.0, 3.0), (21.0, 21.0));
        }
    }
}
