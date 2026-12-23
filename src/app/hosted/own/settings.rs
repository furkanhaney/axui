//! Settings: a switch in its forms, and a choice at the end of its line, to
//! the look of `components::settings`.
use super::brush::{Brush, MIDDLE, START};
use super::choices;
use super::controls::{answer, focus_ring, say, segments, warmth};
use super::core::{Id, Kind, Response};
use super::flow::{Flow, Way};
use super::icons;
use super::pane::Pane;
use super::said::Role;
use super::text::Face;
use crate::app::hosted::backend::{Draw, Words};
use crate::app::hosted::{Choice, Row};
use crate::components::settings::{LINE_PAD, LINE_ROWS};
use crate::components::{lerp_color, BAND_CONTROL_H};
use crate::design::geometry::Radius;
use crate::design::icons::Icon;
use crate::design::palette::{self, Color};
use crate::design::typography::Token;
use crate::surface::{Ink, Point, Rect};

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
    let width = pane.flow.breadth();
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
    pane.core.with(|s| s.mark(Some(on)));
    let more = note.map_or(about.to_owned(), |(note, _)| format!("{about}\n{note}"));
    checks(pane, own, Some(&more));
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

/// It is ticked or not, and `about` says more than its name.
fn checks(pane: &Pane<'_>, own: Id, about: Option<&str>) {
    pane.tell(own, |said| {
        said.role = Some(Role::CheckBox);
        said.about = about.map(str::to_owned);
    });
}

/// How tall a line of settings is.
fn tall(hint: Option<&str>) -> f32 {
    if hint.is_some() {
        54.0
    } else {
        40.0
    }
}

/// How tall it is once its words have `width`: it grows with them.
fn grown(brush: &Brush<'_>, width: f32, label: &str, hint: Option<&str>) -> f32 {
    let ink = palette::current().fg;
    let words = stacked(brush, width, label, hint, ink).height();
    tall(hint).max(words + LINE_PAD)
}

/// A line's words at the left of `rect`, in the middle of its height.
fn words(brush: &Brush<'_>, rect: Rect, label: &str, hint: Option<&str>) {
    words_in(brush, rect, label, hint, palette::current().fg);
}
fn stacked(brush: &Brush<'_>, width: f32, label: &str, hint: Option<&str>, ink: Color) -> Stacked {
    let faint = palette::current().fg_faint;
    let width = width.max(1.0);
    let lay = |token: Token, words: &str| brush.shortened(token.into(), words, width, LINE_ROWS).0;
    let mut runs = vec![(lay(Token::Control, label), ink)];
    runs.extend(hint.map(|hint| (lay(Token::Subtitle, hint), faint)));
    Stacked { runs, gap: 2.0 }
}
fn words_in(brush: &Brush<'_>, rect: Rect, label: &str, hint: Option<&str>, ink: Color) {
    let words = stacked(brush, rect.width, label, hint, ink);
    let top = rect.center().y - words.height() / 2.0;
    words.draw(brush, Point::new(rect.x, top));
}

/// The ground of a line that is pressed, a little past its words.
fn widened(rect: Rect) -> Rect {
    Rect {
        x: rect.x - 6.0,
        width: rect.width + 12.0,
        ..rect
    }
}

/// Draws the control of a line, in a group with the line's name and what is
/// said of it.
fn named<R>(
    pane: &Pane<'_>,
    line: Id,
    rect: Rect,
    (label, hint): (&str, Option<&str>),
    draw: impl FnOnce() -> R,
) -> R {
    let group = super::core::id(line, "group");
    pane.core.group(group, Role::Group, label, rect, || {
        pane.tell(group, |said| said.about = hint.map(str::to_owned));
        draw()
    })
}

/// A line with a control at its end, which is drawn first: the words have what
/// it leaves.
pub fn line(pane: &mut Pane<'_>, label: &str, hint: Option<&str>, draw: Draw<'_>) {
    let own = pane.next_id();
    let kept = pane.core.with(|s| s.measured(own).map(|sizes| sizes[0]));
    let height = kept.unwrap_or_else(|| tall(hint));
    let rect = pane.flow.place(pane.flow.breadth(), height);
    let flow = Flow::new(rect, Way::Back, false, &[height]).spaced(pane.flow.gap);
    let used = named(pane, own, rect, (label, hint), || {
        pane.inner(own, flow, draw).used().0
    });
    let room = Rect {
        width: (rect.width - used - APART).max(0.0),
        ..rect
    };
    let needed = grown(&pane.brush(), room.width, label, hint);
    pane.core.with(|s| s.measure(own, vec![needed]));
    words(&pane.brush(), room, label, hint);
}

/// One of a list where one is chosen. Answers whether it was newly chosen.
pub fn radio_line(pane: &mut Pane<'_>, label: &str, hint: Option<&str>, chosen: bool) -> bool {
    const TICK: f32 = 16.0;
    let width = pane.flow.breadth();
    // Its words stand 4 points in, and end before the 20 of its tick.
    let height = grown(&pane.brush(), width - 24.0 - APART, label, hint);
    let rect = pane.flow.place(width, height);
    let (own, response) = pane.sense(rect, Kind::Button, label, false);
    pane.core.with(|s| s.mark(Some(chosen)));
    pane.tell(own, |said| said.about = hint.map(str::to_owned));
    let t = warmth(pane, own, &response);
    let pal = palette::current();
    let brush = pane.brush();
    let ground = if chosen {
        pal.accent_soft
    } else {
        pal.edge.gamma_multiply(t)
    };
    brush.fill(widened(rect), RADIUS, ground);
    let tick = Rect::centered(Point::new(rect.right() - 12.0, rect.center().y), TICK, TICK);
    if chosen {
        icons::draw(&brush, tick, Icon::Complete, pal.accent);
    }
    let from = rect.x + 4.0;
    let room = Rect {
        x: from,
        width: tick.x - APART - from,
        ..rect
    };
    let ink = if chosen { pal.fg } else { pal.fg_dim };
    words_in(&brush, room, label, hint, ink);
    focus_ring(&brush, rect, RADIUS, &response);
    response.activated() && !chosen
}

/// A setting with a few stops: where it is at the right, the stops below.
pub fn slider_line(
    pane: &mut Pane<'_>,
    label: &str,
    stops: &[(f64, &str)],
    chosen: usize,
) -> Option<usize> {
    let now = stops.get(chosen).map_or("", |stop| stop.1);
    line(pane, label, None, &mut |parts| {
        let faint = Words::Styled(Token::Body, Some(Ink::FAINT));
        parts.words(faint, now);
    });
    super::sliders::stops(pane, label, stops, chosen)
}

/// A small switch that says its own name.
pub fn toggle_chip(pane: &mut Pane<'_>, label: &str, on: bool) -> bool {
    const PAD: f32 = 12.0;
    const DOT: f32 = 6.0;
    const APART: f32 = 6.0;
    let brush = pane.brush();
    let run = brush.lay_out(Token::Control.into(), label, None);
    let width = 2.0 * PAD + DOT + APART + run.width;
    let rect = pane.flow.place(width, BAND_CONTROL_H);
    let (own, response) = pane.sense(rect, Kind::Button, label, false);
    pane.core.with(|s| s.mark(Some(on)));
    checks(pane, own, None);
    let t = warmth(pane, own, &response);
    let pal = palette::current();
    let round = rect.height / 2.0;
    let (ground, edge, width) = if on {
        (pal.accent_soft, pal.accent, 1.4)
    } else {
        let edge = lerp_color(pal.edge, pal.accent.gamma_multiply(0.5), t);
        (lerp_color(pal.panel, pal.edge, t), edge, 1.0)
    };
    brush.fill(rect, round, ground);
    // Half of it goes outside.
    let around = rect.inset(-width / 2.0);
    brush.outline(around, round + width / 2.0, width, edge);
    let middle = rect.center().y;
    let dot = Point::new(rect.x + PAD + DOT / 2.0, middle);
    brush.disc(dot, DOT / 2.0, if on { pal.accent } else { pal.fg_faint });
    let at = Point::new(rect.x + PAD + DOT + APART, middle);
    let ink = if on { pal.fg } else { pal.fg_dim };
    brush.text(at, START, Token::Control, label, ink);
    focus_ring(&brush, rect, round, &response);
    response.activated()
}

/// A line with a switch at its end, pressed anywhere.
pub fn switch_line(pane: &mut Pane<'_>, label: &str, hint: Option<&str>, on: bool) -> Row {
    let width = pane.flow.breadth();
    let height = grown(&pane.brush(), width - 36.0 - APART, label, hint);
    let rect = pane.flow.place(width, height);
    let (own, response) = pane.sense(rect, Kind::Button, label, false);
    pane.core.with(|s| s.mark(Some(on)));
    checks(pane, own, hint);
    let t = warmth(pane, own, &response);
    let brush = pane.brush();
    brush.fill(
        widened(rect),
        RADIUS,
        palette::current().edge.gamma_multiply(t),
    );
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
    let whole = pane.flow.breadth();
    let beside = options.len() <= 3 && strip <= whole * SHARE;
    let width = if beside { strip } else { WIDEST.min(whole) };
    let height = grown(&brush, whole - width - APART, label, hint);
    let rect = pane.flow.place(whole, height);
    let end = Rect {
        x: rect.right() - width,
        width,
        ..rect
    };
    let own = super::core::id(pane.id, ("choice line", name));
    let flow = Flow::new(end, Way::Across, false, &[rect.height]);
    let mut line = Pane::new(pane.core, own, flow, pane.enabled).clipped(pane.clip);
    let picked = named(pane, own, rect, (label, hint), || {
        if beside {
            segments(&mut line, options)
        } else {
            let names: Vec<&str> = options.iter().map(|(words, _)| *words).collect();
            let chosen = options.iter().position(|(_, on)| *on);
            let choice = Choice::new(label, &names, chosen).missing("\u{2014}");
            choices::choice(&mut line, &choice, WIDEST)
        }
    });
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
    pane.core.with(|s| s.mark(Some(on)));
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
