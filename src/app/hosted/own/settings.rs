//! Settings: a switch in its forms, and a choice at the end of its line, to
//! the look of `components::settings`.
use super::brush::{Brush, MIDDLE};
use super::choices;
use super::controls::{answer, focus_ring, say, segments, warmth};
use super::core::{Id, Kind, Response};
use super::flow::{Flow, Way};
use super::pane::Pane;
use super::text::Face;
use crate::app::hosted::Row;
use crate::components::lerp_color;
use crate::design::geometry::Radius;
use crate::design::palette::{self, Color};
use crate::design::typography::Token;
use crate::surface::{Point, Rect};

const RADIUS: f32 = Radius::Surface.pt();
/// The space between a line's words and its control.
const APART: f32 = 16.0;

/// The track with its knob, which glides to the other end.
fn track(pane: &Pane<'_>, own: Id, middle: Point, on: bool) {
    const TRACK: (f32, f32) = (36.0, 20.0);
    const KNOB: f32 = 7.0;
    let k = pane
        .core
        .with(|s| s.glide(super::core::id(own, "knob"), on));
    let pal = palette::current();
    let rect = Rect::centered(middle, TRACK.0, TRACK.1);
    let brush = pane.brush();
    let ground = lerp_color(pal.edge, pal.accent, k);
    brush.fill(rect, TRACK.1 / 2.0, ground);
    let ends = TRACK.1 / 2.0;
    let knob = Point::new(rect.x + ends + k * (TRACK.0 - 2.0 * ends), middle.y);
    brush.disc(knob, KNOB, lerp_color(pal.fg, pal.on_accent, k));
}

/// Words over each other from `corner`, and how tall they are together.
struct Stacked {
    runs: Vec<(std::rc::Rc<super::text::Run>, Color)>,
    gap: f32,
}
impl Stacked {
    fn height(&self) -> f32 {
        let all: f32 = self.runs.iter().map(|(run, _)| run.height).sum();
        all + self.gap * self.runs.len().saturating_sub(1) as f32
    }
    fn draw(&self, brush: &Brush<'_>, mut corner: Point) {
        for (run, color) in &self.runs {
            brush.put(run, corner, *color);
            corner.y += run.height + self.gap;
        }
    }
}

/// A setting on a card of its own, as wide as its room.
pub fn setting(
    pane: &mut Pane<'_>,
    (label, about): (&str, &str),
    note: Option<(&str, bool)>,
    on: bool,
) -> Row {
    const LEFT: f32 = 14.0;
    const RIGHT: f32 = 66.0;
    const PAD: f32 = 12.0;
    let pal = palette::current();
    let brush = pane.brush();
    let width = pane.flow.left().width;
    let room = (width - LEFT - RIGHT).max(1.0);
    let lay = |token: Token, words: &str| brush.lay_out(Face::from(token), words, Some(room));
    let ink = if on { pal.fg } else { pal.fg_dim };
    let mut words = Stacked {
        runs: vec![
            (lay(Token::Control, label), ink),
            (lay(Token::Subtitle, about), pal.fg_faint),
        ],
        gap: 3.0,
    };
    if let Some((note, warns)) = note {
        let ink = if warns { pal.warn } else { pal.fg_faint };
        words.runs.push((lay(Token::Subtitle, note), ink));
    }
    let least = if note.is_some() { 84.0 } else { 72.0 };
    let height = (words.height() + 2.0 * PAD).max(least);
    let rect = pane.flow.place(width, height);
    let (own, response) = pane.sense(rect, Kind::Button, label, false);
    let t = warmth(pane, own, &response);
    let (fill, edge) = if on {
        let part = |strength| pal.accent.gamma_multiply(strength);
        (part(0.07 + 0.05 * t), part(0.45 + 0.25 * t))
    } else {
        (pal.panel.gamma_multiply(0.6 + 0.8 * t), pal.edge)
    };
    brush.fill(rect, RADIUS, fill);
    brush.outline(rect, RADIUS, 1.0, edge);
    focus_ring(&brush, rect, RADIUS, &response);
    words.draw(&brush, Point::new(rect.x + LEFT, rect.y + PAD));
    let middle = Point::new(rect.right() - 34.0, rect.center().y);
    track(pane, own, middle, on);
    answer(&response)
}

/// How tall a line of settings is.
fn tall(hint: Option<&str>) -> f32 {
    if hint.is_some() {
        54.0
    } else {
        40.0
    }
}

/// A line's words at the left of `rect`, in the middle of its height.
fn words(brush: &Brush<'_>, rect: Rect, label: &str, hint: Option<&str>) {
    let pal = palette::current();
    let width = rect.width.max(1.0);
    let lay = |token: Token, words: &str| brush.shortened(token.into(), words, width, 2).0;
    let mut runs = vec![(lay(Token::Control, label), pal.fg)];
    runs.extend(hint.map(|hint| (lay(Token::Subtitle, hint), pal.fg_faint)));
    let words = Stacked { runs, gap: 2.0 };
    let top = rect.center().y - words.height() / 2.0;
    words.draw(brush, Point::new(rect.x, top));
}

/// A line with a switch at its end, pressed anywhere.
pub fn switch_line(pane: &mut Pane<'_>, label: &str, hint: Option<&str>, on: bool) -> Row {
    let rect = pane.flow.place(pane.flow.left().width, tall(hint));
    let (own, response) = pane.sense(rect, Kind::Button, label, false);
    let t = warmth(pane, own, &response);
    let brush = pane.brush();
    let wide = Rect {
        x: rect.x - 6.0,
        width: rect.width + 12.0,
        ..rect
    };
    brush.fill(wide, RADIUS, palette::current().edge.gamma_multiply(t));
    let middle = Point::new(rect.right() - 18.0, rect.center().y);
    let room = Rect {
        width: middle.x - 18.0 - APART - rect.x,
        ..rect
    };
    words(&brush, room, label, hint);
    track(pane, own, middle, on);
    focus_ring(&brush, rect, RADIUS, &response);
    answer(&response)
}

/// A choice at the end of its line: side by side when they are few and
/// short, in a list otherwise.
pub fn choice_line(
    pane: &mut Pane<'_>,
    name: &str,
    label: &str,
    hint: Option<&str>,
    options: &[(&str, bool)],
) -> Option<usize> {
    /// The most of the line that choices side by side may take.
    const SHARE: f32 = 0.6;
    const WIDEST: f32 = 220.0;
    let brush = pane.brush();
    let wide = |words: &str| brush.lay_out(Token::Control.into(), words, None).width + 32.0;
    let strip: f32 = options.iter().map(|(words, _)| wide(words)).sum();
    let rect = pane.flow.place(pane.flow.left().width, tall(hint));
    let beside = options.len() <= 3 && strip <= rect.width * SHARE;
    let width = if beside {
        strip
    } else {
        WIDEST.min(rect.width)
    };
    let end = Rect {
        x: rect.right() - width,
        width,
        ..rect
    };
    let own = super::core::id(pane.id, ("choice line", name));
    let flow = Flow::new(end, Way::Across, false, &[rect.height]);
    let mut line = Pane::new(pane.core, own, flow, pane.enabled).clipped(pane.clip);
    let picked = if beside {
        segments(&mut line, options)
    } else {
        let names: Vec<&str> = options.iter().map(|(words, _)| *words).collect();
        let chosen = options.iter().position(|(_, on)| *on);
        choices::choice(&mut line, label, &names, chosen, "\u{2014}", WIDEST)
    };
    let room = Rect {
        width: end.x - APART - rect.x,
        ..rect
    };
    words(&brush, room, label, hint);
    picked
}

/// A word that is on or off.
pub fn switch(pane: &mut Pane<'_>, label: &str, tooltip: &str, on: bool) -> Row {
    const PAD: f32 = 4.0;
    let brush = pane.brush();
    let run = brush.lay_out(Token::Caption.into(), label, None);
    let rect = pane
        .flow
        .place(run.width + 2.0 * PAD, super::flow::ROW.max(run.height));
    let (own, response): (Id, Response) = pane.sense(rect, Kind::Button, label, false);
    let t = warmth(pane, own, &response);
    say(pane, rect, &response, tooltip);
    let pal = palette::current();
    let radius = Radius::Inset.pt();
    if on {
        brush.fill(rect, radius, pal.accent_soft);
    } else {
        brush.fill(rect, radius, pal.edge.gamma_multiply(t));
    }
    focus_ring(&brush, rect, radius, &response);
    let ink = Token::Caption.color(pal);
    brush.text(rect.center(), MIDDLE, Token::Caption, label, ink);
    answer(&response)
}
