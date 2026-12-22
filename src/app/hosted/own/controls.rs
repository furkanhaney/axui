//! Buttons and the other small parts, to the look `components` gives them on
//! the desktop.
use super::brush::{Brush, MIDDLE, START};
use super::core::{Id, Kind, Response};
use super::flow::{Flow, Way, GAP};
use super::icons;
use super::pane::Pane;
use super::text::Face;
use crate::app::hosted::Row;
use crate::components::{lerp_color, DialogFooter};
use crate::design::geometry::Height;
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};

/// The mark of the keyboard's focus, inside a control's edge.
pub fn focus_ring(brush: &Brush<'_>, rect: Rect, radius: f32, response: &Response) {
    if response.focused {
        let accent = palette::current().accent;
        brush.outline(rect.inset(1.0), radius, 2.0, accent);
    }
}

fn warmth(pane: &Pane<'_>, id: Id, response: &Response) -> f32 {
    let over = response.hover.is_some();
    pane.core.with(|s| s.warmth(id, over))
}

fn answer(response: &Response) -> Row {
    Row {
        clicked: response.activated(),
        pointed: response.hover.is_some() || response.focused,
    }
}

pub fn button(pane: &mut Pane<'_>, width: f32, label: &str, primary: bool) -> Row {
    let rect = pane.flow.place(width, Height::Button.pt());
    let radius = rect.height / 2.0;
    let (id, response) = pane.sense(rect, Kind::Button, label, false);
    let t = warmth(pane, id, &response);
    let pal = palette::current();
    let (fill, edge, line) = if primary {
        let warm = pal.accent.gamma_multiply(0.55);
        (lerp_color(pal.accent_soft, warm, t * 0.6), pal.accent, 1.4)
    } else {
        (lerp_color(pal.well, pal.edge, t), pal.edge, 1.0)
    };
    let brush = pane.brush();
    brush.fill(rect, radius, fill);
    brush.outline(rect, radius, line, edge);
    focus_ring(&brush, rect, radius, &response);
    let words = brush.within(rect);
    words.text(rect.center(), MIDDLE, Token::Control, label, pal.fg);
    answer(&response)
}

/// A toolbar button: an icon and a word.
pub fn tool(pane: &mut Pane<'_>, icon: Icon, label: &str, tooltip: &str) -> Row {
    const ICON: f32 = 15.0;
    const PAD: f32 = 9.0;
    const SPACE: f32 = 7.0;
    let words = pane.brush().lay_out(Token::Control.into(), label, None);
    let width = 2.0 * PAD + ICON + SPACE + words.width;
    let rect = pane.flow.place(width, Height::Control.pt());
    let radius = rect.height / 2.0;
    let (id, response) = pane.sense(rect, Kind::Button, label, false);
    let t = warmth(pane, id, &response);
    if response.hover.is_some() {
        pane.core.with(|s| s.tip(rect, tooltip));
    }
    let pal = palette::current();
    let ink = lerp_color(pal.fg_dim, pal.fg, t);
    let brush = pane.brush();
    brush.fill(rect, radius, lerp_color(pal.panel, pal.edge, t));
    brush.outline(rect, radius, 1.0, pal.edge);
    focus_ring(&brush, rect, radius, &response);
    let middle = Point::new(rect.x + PAD + ICON / 2.0, rect.center().y);
    icons::draw(&brush, Rect::centered(middle, ICON, ICON), icon, ink);
    let at = middle.offset(ICON / 2.0 + SPACE, 0.0);
    brush.text(at, START, Token::Control, label, ink);
    answer(&response)
}

/// A dialog's closing buttons at its right, the main one outermost, each as
/// wide as its label asks.
pub fn footer(pane: &mut Pane<'_>, secondary: &str, primary: &str) -> DialogFooter {
    let height = Height::Button.pt();
    let left = pane.flow.left();
    let room = pane.flow.place(left.width, height);
    let id = pane.next_id();
    let flow = Flow::new(room, Way::Back, false, &[height]);
    let mut row = Pane::new(pane.core, id, flow, pane.enabled).clipped(pane.clip);
    let width = |label: &str, row: &Pane<'_>| {
        let words = row.brush().lay_out(Token::Control.into(), label, None);
        (words.width + 44.0).max(96.0)
    };
    let wide = width(primary, &row);
    let primary = button(&mut row, wide, primary, true);
    row.flow.space(GAP.0);
    let wide = width(secondary, &row);
    let secondary = button(&mut row, wide, secondary, false);
    DialogFooter {
        primary_clicked: primary.clicked,
        secondary_clicked: secondary.clicked,
    }
}

/// Keys and what they do: the keys in a column as wide as the widest, or over
/// what they do where there is no room for two columns.
pub fn shortcuts(pane: &mut Pane<'_>, rows: &[(&str, &str)]) {
    const COLUMN: f32 = 16.0;
    const LEAST: f32 = 140.0;
    let (mono, body) = (Face::from(Token::Mono), Face::from(Token::Body));
    let pal = palette::current();
    let brush = pane.brush();
    let keys = rows
        .iter()
        .map(|(keys, _)| brush.lay_out(mono, keys, None).width)
        .fold(0.0, f32::max);
    let room = pane.flow.left().width;
    let stacked = room < keys + COLUMN + LEAST;
    for (i, (chord, action)) in rows.iter().enumerate() {
        if i > 0 {
            pane.flow.space(if stacked { 8.0 } else { 4.0 });
        }
        if stacked {
            pane.write(mono, chord, Token::Mono.color(pal));
            pane.write(body, action, pal.fg_dim);
            continue;
        }
        let action_room = room - keys - COLUMN;
        let words = brush.lay_out(body, action, Some(action_room));
        let chord_run = brush.lay_out(mono, chord, None);
        let rect = pane.flow.place(room, words.height.max(chord_run.height));
        let name = format!("{chord}: {action}");
        pane.sense(rect, Kind::Label, &name, true);
        let corner = Point::new(rect.x, rect.y);
        brush.put(&chord_run, corner, Token::Mono.color(pal));
        brush.put(&words, corner.offset(keys + COLUMN, 0.0), pal.fg_dim);
    }
}
