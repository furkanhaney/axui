//! Values moved along a line, to the look `components::controls` gives them.
use super::brush::{Brush, END, START};
use super::controls::{focus_ring, warmth};
use super::core::{id, Id, Kind, Response};
use super::pane::Pane;
use super::said::Number;
use super::text::Face;
use crate::app::hosted::backend::{Amount, Seek};
use crate::app::hosted::Slid;
use crate::app::hosted::{Key, Shortcut};
use crate::components::BAND_CONTROL_H;
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::{Canvas, Point, Rect};

const KNOB: f32 = 7.0;
const TRACK: f32 = 3.0;

/// Where the pointer puts the knob: where it was clicked, or is once a press
/// has gone far enough to be a drag. A press alone moves nothing.
fn put(pane: &Pane<'_>, own: Id, response: &Response) -> Option<f32> {
    /// How far a drag goes at least, as on the desktop.
    const FAR: f32 = 6.0;
    let part = id(own, "drag");
    pane.core.with(|s| {
        if let Some((_, began)) = response.began {
            s.kept.insert(part, began.x);
        }
        let Some(at) = response.drag else {
            s.kept.remove(&part);
            return response.click.map(|at| at.x);
        };
        let from = s.kept.get(&part).copied()?;
        if (at.x - from).abs() > FAR {
            s.kept.insert(part, f32::NEG_INFINITY);
        }
        let dragged = s.kept.get(&part) == Some(&f32::NEG_INFINITY);
        dragged.then_some(at.x)
    })
}

/// What the arrows, Home and End make of a value, or who asks for another.
fn typed(
    pane: &Pane<'_>,
    (own, response): (Id, &Response),
    value: f64,
    step: f64,
    ends: (f64, f64),
) -> f64 {
    if let Some(to) = pane.core.with(|s| s.asked_number(own, value, step)) {
        return to;
    }
    if !response.focused {
        return value;
    }
    let mut value = value;
    pane.core.with(|s| {
        let mut count = |key| s.take_keys(&Shortcut::Plain, key) as f64;
        let back = count(Key::ArrowLeft) + count(Key::ArrowDown);
        let on = count(Key::ArrowRight) + count(Key::ArrowUp);
        value += (on - back) * step;
        if count(Key::Home) > 0.0 {
            value = ends.0;
        }
        if count(Key::End) > 0.0 {
            value = ends.1;
        }
    });
    value
}

/// Says where a value is, for who hears it.
fn told(pane: &Pane<'_>, own: Id, number: Number, words: Option<String>) {
    pane.tell(own, |said| {
        said.number = Some(number);
        said.value = words;
    });
}

struct Line<'a> {
    label: &'a str,
    ends: (f64, f64),
    step: f64,
    /// It rests only on whole steps.
    whole: bool,
    shown: &'a dyn Fn(f64) -> String,
}

/// A track as wide as its room, and the value beside it. Answers what was done
/// to it, too.
fn reading(pane: &mut Pane<'_>, line: &Line<'_>, value: f64) -> (f64, Response) {
    const APART: f32 = 8.0;
    let (low, high) = line.ends;
    let rect = pane.flow.place(pane.flow.breadth(), BAND_CONTROL_H);
    let (own, response) = pane.sense(rect, Kind::Slider, line.label, false);
    let t = warmth(pane, own, &response);
    let brush = pane.brush();
    let wide = |value: f64| {
        let words = (line.shown)(value);
        brush.lay_out(Token::Control.into(), &words, None).width
    };
    // As wide as the ends need, so that the track holds still under the hand.
    let column = wide(low).max(wide(high));
    let left = rect.x + KNOB;
    let right = (rect.right() - column - APART - KNOB).max(left + 1.0);
    let span = high - low;

    let mut next = value;
    if let Some(x) = put(pane, own, &response) {
        let part = ((x - left) / (right - left)).clamp(0.0, 1.0);
        next = low + f64::from(part) * span;
    }
    next = typed(pane, (own, &response), next, line.step, line.ends);
    let (least, most) = (low.min(high), high.max(low));
    next = next.clamp(least, most);
    if line.whole {
        next = (low + ((next - low) / line.step).round() * line.step).round();
        next = next.clamp(least, most);
    }

    let number = Number {
        now: next,
        least,
        most,
        step: line.step,
    };
    told(pane, own, number, Some((line.shown)(next)));
    let part = if span == 0.0 {
        0.0
    } else {
        ((next - low) / span).clamp(0.0, 1.0)
    };
    let pal = palette::current();
    let y = rect.center().y;
    let knob = Point::new(left + part as f32 * (right - left), y);
    focus_ring(&brush, rect, Radius::Surface.pt(), &response);
    track(&brush, Point::new(left, y), right, knob.x);
    if t > 0.0 {
        brush.disc(knob, KNOB + 2.0 * t, pal.accent.gamma_multiply(0.18));
    }
    brush.disc(knob, KNOB, pal.accent);
    brush.disc(knob, 2.5, pal.on_accent);
    let end = Point::new(rect.right(), y);
    brush.text(end, END, Token::Control, &(line.shown)(next), pal.fg);
    (next, response)
}

/// The line from `from` to `right`, in the accent as far as `reached`.
fn track(brush: &Brush<'_>, from: Point, right: f32, reached: f32) {
    let pal = palette::current();
    brush.line(from, Point::new(right, from.y), TRACK, pal.edge);
    brush.line(from, Point::new(reached, from.y), TRACK, pal.accent);
}

fn whole(pane: &mut Pane<'_>, amount: &Amount<'_>, value: i32) -> (i32, Response) {
    let line = Line {
        label: amount.label,
        ends: (f64::from(amount.least), f64::from(amount.most)),
        step: f64::from(amount.step.max(1)),
        whole: true,
        shown: &|value| (amount.shown)(value as i32),
    };
    let (next, response) = reading(pane, &line, f64::from(value));
    (next as i32, response)
}

pub fn amount(pane: &mut Pane<'_>, amount: &Amount<'_>, value: &mut i32) -> bool {
    let (next, _) = whole(pane, amount, *value);
    std::mem::replace(value, next) != next
}

/// [`amount`], answering also what the person settles on: once it is let go, or
/// the keyboard goes elsewhere.
pub fn amount_slid(pane: &mut Pane<'_>, amount: &Amount<'_>, value: i32) -> Option<Slid> {
    let own = id(pane.id, ("once", amount.label));
    let held = pane.core.with(|s| s.settling.get(&own).copied());
    let now = held.map_or(value, |(value, _)| value);
    let (next, response) = whole(pane, amount, now);
    let drags = response.drag.is_some();
    let let_go = held.is_some_and(|(_, dragged)| !drags && (dragged || !response.focused));
    if response.click.is_some() || let_go {
        pane.core.with(|s| s.settling.remove(&own));
        let settled = Slid {
            value: next,
            settled: true,
        };
        return (held.is_some() || next != value).then_some(settled);
    }
    if next == now {
        return None;
    }
    pane.core.with(|s| s.settling.insert(own, (next, drags)));
    Some(Slid {
        value: next,
        settled: false,
    })
}

pub fn position(
    pane: &mut Pane<'_>,
    label: &str,
    value: &mut f64,
    most: f64,
    shown: &dyn Fn(f64) -> String,
) -> bool {
    let line = Line {
        label,
        ends: (0.0, most),
        step: most / 100.0,
        whole: false,
        shown,
    };
    let (next, _) = reading(pane, &line, *value);
    let changed = (next - *value).abs() > f64::EPSILON;
    if changed {
        *value = next;
    }
    changed
}

/// One of the steps from 0 to `last`.
fn of(step: usize, last: usize) -> Number {
    Number {
        now: step as f64,
        least: 0.0,
        most: last as f64,
        step: 1.0,
    }
}

/// The stop that stands for the nearest value.
fn nearest(stops: &[(f64, &str)], value: f64) -> usize {
    let away = |stop: &usize| (stops[*stop].0 - value).abs();
    let stops = 0..stops.len();
    stops
        .min_by(|a, b| away(a).total_cmp(&away(b)))
        .unwrap_or(0)
}

/// A line that rests only at its stops, with a word under each. Answers a
/// newly chosen one.
pub fn stops(
    pane: &mut Pane<'_>,
    label: &str,
    stops: &[(f64, &str)],
    chosen: usize,
) -> Option<usize> {
    const HEIGHT: f32 = 54.0;
    const INSET: f32 = 22.0;
    if stops.is_empty() {
        return None;
    }
    let last = stops.len() - 1;
    let chosen = chosen.min(last);
    let rect = pane.flow.place(pane.flow.breadth(), HEIGHT);
    let (own, response) = pane.sense(rect, Kind::Slider, label, false);
    warmth(pane, own, &response);
    let (left, right) = (rect.x + INSET, rect.right() - INSET);
    let y = rect.y + 15.0;
    let steps = last.max(1) as f32;
    let place = |stop: usize| left + (right - left) * stop as f32 / steps;

    let mut next = chosen as f64;
    if let Some(x) = put(pane, own, &response) {
        let part = ((x - left) / (right - left)).clamp(0.0, 1.0);
        next = f64::from((part * steps).round());
    }
    let next = match pane.core.with(|s| s.asked_value(own)) {
        Some(value) => nearest(stops, value) as f64,
        None => typed(pane, (own, &response), next, 1.0, (0.0, last as f64)),
    };
    let next = (next.clamp(0.0, last as f64) as usize).min(last);
    // Heard as what it stands for, not as which stop it is.
    let values = || stops.iter().map(|&(value, _)| value);
    let number = Number {
        now: stops[next].0,
        least: values().fold(f64::INFINITY, f64::min),
        most: values().fold(f64::NEG_INFINITY, f64::max),
        step: 1.0,
    };
    told(pane, own, number, Some(stops[next].1.to_owned()));

    let pal = palette::current();
    let brush = pane.brush();
    focus_ring(&brush, rect, Radius::Surface.pt(), &response);
    track(&brush, Point::new(left, y), right, place(next));
    let runs: Vec<_> = stops
        .iter()
        .map(|(_, word)| brush.lay_out(Token::Metadata.into(), word, None))
        .collect();
    let under = |stop: usize| {
        let middle = Point::new(place(stop), rect.y + 39.0);
        Rect::centered(middle, runs[stop].width, runs[stop].height)
    };
    for stop in seen(&(0..=last).map(under).collect::<Vec<_>>(), chosen) {
        let at = under(stop);
        let ink = if stop == next { pal.fg } else { pal.fg_dim };
        brush.put(&runs[stop], Point::new(at.x, at.y), ink);
    }
    for stop in 0..=last {
        let at = Point::new(place(stop), y);
        let ink = if stop <= next { pal.accent } else { pal.edge };
        if stop == next {
            brush.disc(at, 9.0, pal.accent.gamma_multiply(0.18));
            brush.disc(at, 5.5, ink);
            brush.disc(at, 2.0, pal.on_accent);
        } else {
            brush.disc(at, 4.0, ink);
        }
    }
    (next != chosen).then_some(next)
}

/// Which of the words have room: the chosen one, the ends, then the rest in
/// order.
fn seen(places: &[Rect], chosen: usize) -> Vec<usize> {
    const APART: f32 = 8.0;
    let mut found: Vec<usize> = Vec::new();
    let first = [chosen, 0, places.len() - 1];
    for stop in first.into_iter().chain(0..places.len()) {
        let at = places[stop];
        let clear = |&other: &usize| {
            let other = places[other];
            other.right() + APART < at.x || at.right() < other.x - APART
        };
        if !found.contains(&stop) && found.iter().all(clear) {
            found.push(stop);
        }
    }
    found
}

/// A place on a line of `last` + 1 steps, with its label after it.
pub fn places(pane: &mut Pane<'_>, label: &str, at: &mut usize, last: usize) -> bool {
    /// The desktop toolkit's own slider: its length, height and handle.
    const LONG: f32 = 100.0;
    const HEIGHT: f32 = 18.0;
    const RAIL: f32 = 4.0;
    const HANDLE: f32 = HEIGHT / 2.5;
    let words = pane.brush();
    let face = Face::plain(Token::Body.spec().size);
    let run = words.lay_out(face, label, None);
    let apart = if label.is_empty() {
        0.0
    } else {
        pane.flow.gap.0 + run.width
    };
    let whole = pane.flow.place(LONG + apart, HEIGHT.max(run.height));
    let rect = Rect::centered(
        Point::new(whole.x + LONG / 2.0, whole.center().y),
        LONG,
        HEIGHT,
    );
    let (own, response) = pane.sense(rect, Kind::Slider, label, false);
    warmth(pane, own, &response);
    let (left, right) = (rect.x + HANDLE, rect.right() - HANDLE);
    let mut next = *at as f64;
    if let Some(x) = put(pane, own, &response) {
        let part = ((x - left) / (right - left)).clamp(0.0, 1.0);
        next = (f64::from(part) * last as f64).round();
    }
    let next = typed(pane, (own, &response), next, 1.0, (0.0, last as f64));
    let next = (next.clamp(0.0, last as f64) as usize).min(last);
    told(pane, own, of(next, last), None);

    let pal = palette::current();
    let brush = pane.brush();
    let part = next as f32 / last.max(1) as f32;
    let y = rect.center().y;
    let knob = Point::new(left + part * (right - left), y);
    let rail = Rect::centered(rect.center(), LONG, RAIL * 2.0);
    let (ground, edge) = if response.drag.is_some() || response.focused {
        (pal.accent_soft, pal.accent)
    } else if response.hover.is_some() {
        (pal.well, pal.fg_dim)
    } else {
        (pal.edge, pal.fg_dim)
    };
    brush.fill(rail, RAIL, pal.edge);
    let handle = Rect::centered(knob, HANDLE * 1.5, HANDLE * 2.0);
    let round = Radius::Inset.pt();
    brush.fill(handle, round, ground);
    brush.outline(handle, round, 1.0, edge);
    focus_ring(&brush, rect, round, &response);
    if !label.is_empty() {
        let start = Point::new(rect.right() + pane.flow.gap.0, whole.center().y);
        brush.text(start, START, face, label, pal.fg_dim);
    }
    std::mem::replace(at, next) != next
}

/// A line of cells the page paints. Answers a newly chosen one.
pub fn seek_bar(
    pane: &mut Pane<'_>,
    seek: &Seek<'_>,
    paint: &mut dyn FnMut(&mut dyn Canvas, Rect, usize),
) -> Option<usize> {
    let rect = pane.flow.place(pane.flow.breadth(), seek.height);
    if seek.of == 0 {
        paint(&mut pane.brush().within(rect), rect, 0);
        return None;
    }
    let (own, response) = pane.sense(rect, Kind::Slider, seek.name, false);
    let last = seek.of - 1;
    let put = put(pane, own, &response).map_or(seek.at, |x| seek.under(x, rect));
    let ends = (0.0, last as f64);
    // Who hears it counts from 1.
    let asked = pane
        .core
        .with(|s| s.asked_number(own, put as f64 + 1.0, 1.0));
    let next = match asked {
        Some(to) => to - 1.0,
        None => typed(pane, (own, &response), put as f64, 1.0, ends),
    };
    let next = next.round().clamp(ends.0, ends.1) as usize;
    let number = Number {
        now: next as f64 + 1.0,
        least: 1.0,
        most: seek.of as f64,
        step: 1.0,
    };
    told(pane, own, number, Some((seek.shown)(next)));
    let brush = pane.brush();
    paint(&mut brush.within(rect), rect, next);
    focus_ring(&brush, rect, Radius::Inset.pt(), &response);
    if let Some(at) = response.hover {
        let tip = (seek.shown)(seek.under(at.x, rect));
        pane.core.with(|s| s.tip(rect, &tip));
    }
    (next != seek.at).then_some(next)
}
