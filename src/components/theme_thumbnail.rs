//! A theme drawn as a tiny window: what a theme picker shows for each choice.
//! Settings' theme grid and the Themes app's library both draw these.

use crate::design::geometry::Radius;
use crate::design::palette::{Color, Palette};
use crate::surface::{Canvas, Ink, Point, Rect, Role};

/// A thumbnail's height for its width: about a laptop screen's shape.
pub const ASPECT: f32 = 0.62;

/// A window in the theme, in shapes alone (text at this size would be noise): a tab strip
/// with the accent tab, a sidebar with the chosen row, a heading and its line, a card with
/// a switch and a progress bar, and the primary and secondary buttons.
pub fn paint(painter: &egui::Painter, rect: egui::Rect, p: &Palette) {
    let size = rect.size();
    let place = area(rect.left(), rect.top(), size.x, size.y);
    paint_on(
        &mut crate::components::painting::Painting(painter.clone()),
        place,
        p,
    );
}

/// A colour of the theme shown, which is not the one the page is in.
fn ink(color: Color) -> Ink {
    let [r, g, b, alpha] = color.to_srgba_unmultiplied();
    Ink::of(Role::Own(r, g, b)).at(alpha)
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// [`paint`] on any host's canvas.
pub(crate) fn paint_on(canvas: &mut dyn Canvas, rect: Rect, p: &Palette) {
    let s = rect.width / 200.0;
    let r = Radius::Surface.pt();

    // The strip and the sidebar are one ground with the window's corners, and
    // the page lies on it: only its lower right corner is the window's too.
    let strip = area(rect.x, rect.y, rect.width, 16.0 * s);
    let side = area(
        rect.x,
        strip.bottom(),
        52.0 * s,
        rect.bottom() - strip.bottom(),
    );
    canvas.fill(rect, r, ink(p.panel));
    let page = area(
        side.right(),
        side.y,
        rect.right() - side.right(),
        side.height,
    );
    canvas.fill(page, r, ink(p.bg));
    canvas.fill(
        area(page.x, page.y, page.width, page.height - r),
        0.0,
        ink(p.bg),
    );
    canvas.fill(
        area(page.x, page.y, page.width - r, page.height),
        0.0,
        ink(p.bg),
    );

    let mut bar = |x: f32, y: f32, w: f32, h: f32, color| {
        canvas.fill(area(x, y, w * s, h * s), h * s / 2.0, ink(color));
    };

    // Sidebar.
    let row = |row: usize| side.y + 10.0 * s + row as f32 * 13.0 * s;
    for i in 1..4 {
        let long = 26.0 - i as f32 * 3.0;
        bar(side.x + 9.0 * s, row(i), long, 3.0, p.fg_faint);
    }
    // Page.
    let left = side.right() + 10.0 * s;
    let right = rect.right() - 10.0 * s;
    bar(left, side.y + 9.0 * s, 70.0, 6.0, p.fg);
    bar(left, side.y + 19.0 * s, 52.0, 3.0, p.fg_dim);
    let base = rect.bottom() - 15.0 * s;
    bar(left, base, 36.0, 10.0, p.accent);

    let chosen = area(side.x + 4.0 * s, row(0) - 4.0 * s, 44.0 * s, 11.0 * s);
    canvas.fill(chosen, 3.0 * s, ink(p.well));
    let word = area(side.x + 9.0 * s, row(0), 30.0 * s, 3.0 * s);
    canvas.fill(word, 1.5 * s, ink(p.accent));
    canvas.line(
        Point::new(side.right(), side.y),
        Point::new(side.right(), side.bottom()),
        1.0,
        ink(p.edge),
    );

    tabs(canvas, strip, s, p);
    let top = side.y + 28.0 * s;
    card(canvas, area(left, top, right - left, 30.0 * s), s, p);
    let secondary = area(left + 41.0 * s, base, 28.0 * s, 10.0 * s);
    canvas.outline(secondary, 5.0 * s, 1.0, ink(p.edge));
    canvas.disc(
        Point::new(right - 3.0 * s, base + 5.0 * s),
        2.5 * s,
        ink(p.ok),
    );
    canvas.outline(rect, r, 1.0, ink(p.edge));
}

fn tabs(canvas: &mut dyn Canvas, strip: Rect, s: f32, p: &Palette) {
    let middle = strip.center().y;
    canvas.disc(
        Point::new(strip.x + 9.0 * s, middle),
        3.5 * s,
        ink(p.accent),
    );
    let tab = area(strip.x + 18.0 * s, strip.y, 46.0 * s, strip.height);
    canvas.fill(tab, 0.0, ink(p.bg));
    canvas.fill(area(tab.x, tab.y, tab.width, 1.5 * s), 0.0, ink(p.accent));
    let word = |x: f32, long: f32| area(x, middle - 1.5 * s, long * s, 3.0 * s);
    canvas.fill(word(tab.x + 7.0 * s, 28.0), 1.5 * s, ink(p.fg_dim));
    canvas.fill(word(tab.right() + 8.0 * s, 22.0), 1.5 * s, ink(p.fg_faint));
}

/// A card with a word, a switch that is on, and how far something is.
fn card(canvas: &mut dyn Canvas, card: Rect, s: f32, p: &Palette) {
    canvas.fill(card, 4.0 * s, ink(p.panel));
    canvas.outline(card, 4.0 * s, 1.0, ink(p.edge));
    let word = area(card.x + 7.0 * s, card.y + 7.0 * s, 40.0 * s, 3.5 * s);
    canvas.fill(word, 1.75 * s, ink(p.fg));
    let middle = Point::new(card.right() - 13.0 * s, card.y + 9.0 * s);
    let switch = Rect::centered(middle, 14.0 * s, 8.0 * s);
    canvas.fill(switch, 4.0 * s, ink(p.accent));
    let knob = if p.is_light { p.panel } else { p.on_accent };
    let at = Point::new(switch.right() - 4.0 * s, middle.y);
    canvas.disc(at, 2.8 * s, ink(knob));
    let track = area(
        card.x + 7.0 * s,
        card.bottom() - 9.0 * s,
        card.width - 14.0 * s,
        3.0 * s,
    );
    canvas.fill(track, 1.5 * s, ink(p.well));
    let done = area(track.x, track.y, track.width * 0.62, track.height);
    canvas.fill(done, 1.5 * s, ink(p.accent));
}
