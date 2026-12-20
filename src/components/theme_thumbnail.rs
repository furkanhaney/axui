//! A theme drawn as a tiny window: what a theme picker shows for each choice.
//! Settings' theme grid and the Themes app's library both draw these.

use crate::design::geometry::Radius;
use crate::design::palette::Palette;

/// A thumbnail's height for its width: about a laptop screen's shape.
pub const ASPECT: f32 = 0.62;

/// A window in the theme, in shapes alone (text at this size would be noise): a tab strip
/// with the accent tab, a sidebar with the chosen row, a heading and its line, a card with
/// a switch and a progress bar, and the primary and secondary buttons.
pub fn paint(painter: &egui::Painter, rect: egui::Rect, p: &Palette) {
    use egui::{pos2, vec2, CornerRadius, Rect, Stroke};
    let s = rect.width() / 200.0;
    let r = Radius::Surface.pt() as u8;
    let bar = |x: f32, y: f32, w: f32, h: f32, color| {
        painter.rect_filled(
            Rect::from_min_size(pos2(x, y), vec2(w * s, h * s)),
            (h * s) / 2.0,
            color,
        );
    };
    painter.rect_filled(rect, CornerRadius::same(r), p.bg);

    // Tab strip.
    let strip = Rect::from_min_size(rect.min, vec2(rect.width(), 16.0 * s));
    painter.rect_filled(
        strip,
        CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        },
        p.panel,
    );
    painter.circle_filled(
        pos2(strip.left() + 9.0 * s, strip.center().y),
        3.5 * s,
        p.accent,
    );
    let tab = Rect::from_min_size(
        pos2(strip.left() + 18.0 * s, strip.top()),
        vec2(46.0 * s, strip.height()),
    );
    painter.rect_filled(tab, 0.0, p.bg);
    painter.rect_filled(
        Rect::from_min_size(tab.min, vec2(tab.width(), 1.5 * s)),
        0.0,
        p.accent,
    );
    bar(
        tab.left() + 7.0 * s,
        tab.center().y - 1.5 * s,
        28.0,
        3.0,
        p.fg_dim,
    );
    bar(
        tab.right() + 8.0 * s,
        strip.center().y - 1.5 * s,
        22.0,
        3.0,
        p.fg_faint,
    );

    // Sidebar.
    let side = Rect::from_min_max(
        pos2(rect.left(), strip.bottom()),
        pos2(rect.left() + 52.0 * s, rect.bottom()),
    );
    painter.rect_filled(
        side,
        CornerRadius {
            nw: 0,
            ne: 0,
            sw: r,
            se: 0,
        },
        p.panel,
    );
    painter.line_segment(
        [side.right_top(), side.right_bottom()],
        Stroke::new(1.0, p.edge),
    );
    for row in 0..4 {
        let y = side.top() + 10.0 * s + row as f32 * 13.0 * s;
        if row == 0 {
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(side.left() + 4.0 * s, y - 4.0 * s),
                    vec2(44.0 * s, 11.0 * s),
                ),
                3.0 * s,
                p.well,
            );
        }
        bar(
            side.left() + 9.0 * s,
            y,
            if row == 0 {
                30.0
            } else {
                26.0 - row as f32 * 3.0
            },
            3.0,
            if row == 0 { p.accent } else { p.fg_faint },
        );
    }

    // Page.
    let left = side.right() + 10.0 * s;
    let right = rect.right() - 10.0 * s;
    bar(left, side.top() + 9.0 * s, 70.0, 6.0, p.fg);
    bar(left, side.top() + 19.0 * s, 52.0, 3.0, p.fg_dim);
    let card = Rect::from_min_max(
        pos2(left, side.top() + 28.0 * s),
        pos2(right, side.top() + 58.0 * s),
    );
    painter.rect_filled(card, 4.0 * s, p.panel);
    painter.rect_stroke(
        card,
        4.0 * s,
        Stroke::new(1.0, p.edge),
        egui::StrokeKind::Inside,
    );
    bar(card.left() + 7.0 * s, card.top() + 7.0 * s, 40.0, 3.5, p.fg);
    let switch = Rect::from_center_size(
        pos2(card.right() - 13.0 * s, card.top() + 9.0 * s),
        vec2(14.0 * s, 8.0 * s),
    );
    painter.rect_filled(switch, 4.0 * s, p.accent);
    painter.circle_filled(
        pos2(switch.right() - 4.0 * s, switch.center().y),
        2.8 * s,
        if p.is_light { p.panel } else { p.on_accent },
    );
    let track = Rect::from_min_size(
        pos2(card.left() + 7.0 * s, card.bottom() - 9.0 * s),
        vec2(card.width() - 14.0 * s, 3.0 * s),
    );
    painter.rect_filled(track, 1.5 * s, p.well);
    painter.rect_filled(
        Rect::from_min_size(track.min, vec2(track.width() * 0.62, track.height())),
        1.5 * s,
        p.accent,
    );
    let base = rect.bottom() - 15.0 * s;
    let primary = Rect::from_min_size(pos2(left, base), vec2(36.0 * s, 10.0 * s));
    painter.rect_filled(primary, 5.0 * s, p.accent);
    let secondary = Rect::from_min_size(
        pos2(primary.right() + 5.0 * s, base),
        vec2(28.0 * s, 10.0 * s),
    );
    painter.rect_stroke(
        secondary,
        5.0 * s,
        Stroke::new(1.0, p.edge),
        egui::StrokeKind::Inside,
    );
    painter.circle_filled(pos2(right - 3.0 * s, base + 5.0 * s), 2.5 * s, p.ok);

    painter.rect_stroke(
        rect,
        CornerRadius::same(r),
        Stroke::new(1.0, p.edge),
        egui::StrokeKind::Inside,
    );
}
