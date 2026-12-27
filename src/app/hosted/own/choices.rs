//! One of a list that opens under its field, to the look of
//! `components::inputs::choice_field`.
use super::brush::{overlap, MIDDLE, START};
use super::controls::{focus_ring, refuse, say, warmth};
use super::core::{id, layer, Id, Kind};
use super::fields::{closed, search};
use super::flow::Flow;
use super::menu;
use super::pane::Pane;
use super::said::Role;
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::Choice;
use crate::app::hosted::Find;
use crate::components::controls::SearchSize;
use crate::components::BAND_CONTROL_H;
use crate::design::geometry::{Height, Pad, Radius};
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
use std::time::Duration;

/// The most a closed field takes across.
pub const WIDEST: f32 = 240.0;
const PAD: f32 = Pad::Tight.pt() as f32;
const ROW: f32 = Height::Chip.pt();
/// The space between two rows.
const GAP: f32 = 3.0;
/// How tall the list gets before it scrolls.
const TALLEST: f32 = 320.0;
const LIST_WIDEST: f32 = 420.0;
/// A longer list can be searched.
const MANY: usize = 12;

/// Answers a newly chosen one.
pub fn choice(pane: &mut Pane<'_>, choice: &Choice<'_>, widest: f32) -> Option<usize> {
    let (name, options, chosen) = (choice.label, choice.options, choice.chosen);
    let width = pane.flow.breadth().min(widest);
    let rect = pane.flow.place(width, BAND_CONTROL_H);
    let (own, response) = pane.sense(rect, Kind::Button, name, false);
    warmth(pane, own, &response);
    let known = chosen.and_then(|i| options.get(i));
    let words = known.copied().unwrap_or(choice.missing);
    closed(&pane.brush(), rect, &response, words, known.is_some());
    let core = pane.core;
    let open = core.with(|s| s.context.is_some_and(|(on, _)| on == own));
    pane.tell(own, |said| {
        said.role = Some(Role::ComboBox);
        said.value = Some(words.to_owned());
        said.open = Some(open);
    });
    if let Some(why) = choice.why {
        refuse(pane, own, rect, &response, why);
        return None;
    }
    if !open {
        say(pane, rect, &response, name);
        if response.activated() {
            core.with(|s| {
                s.context = Some((own, Point::new(rect.x, rect.bottom())));
                s.filter.clear();
                s.again(Duration::ZERO);
            });
        }
        return None;
    }
    let away = menu::walk(core);
    let picked = core.on_layer(layer::MENU, || list(pane, own, rect, choice));
    if !away && matches!(picked, Picked::Nothing) {
        return None;
    }
    core.with(|s| {
        s.context = None;
        s.again(Duration::ZERO);
    });
    match picked {
        Picked::Row(i) if chosen != Some(i) => Some(i),
        _ => None,
    }
}

enum Picked {
    Nothing,
    Away,
    Row(usize),
}

fn list(pane: &Pane<'_>, own: Id, field: Rect, choice: &Choice<'_>) -> Picked {
    let (name, options, chosen) = (choice.label, choice.options, choice.chosen);
    let core = pane.core;
    let window = core.with(|s| s.window());
    let own = id(own, "list");
    let mut outer = Pane::new(core, own, Flow::down(window), true);
    let (_, outside) = outer.sense(window, Kind::Ground, "", false);
    let mut picked = if outside.held.is_some() || outside.activated() {
        Picked::Away
    } else {
        Picked::Nothing
    };
    let searched = options.len() > MANY;
    let head = if searched { BAND_CONTROL_H + 4.0 } else { 0.0 };
    let filter = core.with(|s| s.filter.trim().to_lowercase());
    let found: Vec<usize> = (0..options.len())
        .filter(|&i| options[i].to_lowercase().contains(&filter))
        .collect();
    let rows = found.len().max(1) as f32;
    let wanted = (rows * (ROW + GAP) - GAP).min(TALLEST);
    // The edge is outside the padding.
    let around = 2.0 * (PAD + 1.0);
    // It shows its options whole, where its field had to shorten one.
    let width = |words: &&str| {
        let run = outer.brush().lay_out(Token::Body.into(), words, None);
        run.width + around + 16.0
    };
    let widest = options.iter().map(width).fold(field.width, f32::max);
    let field = Rect {
        width: widest.min(LIST_WIDEST.max(field.width)),
        ..field
    };
    let rect = place(field, wanted + head + around, window);
    let pal = palette::current();
    let brush = outer.brush();
    let (ground, _) = outer.sense(rect, Kind::Ground, name, false);
    outer.tell(ground, |said| said.role = Some(Role::ListBox));
    brush.fill(rect, Radius::Surface.pt(), pal.well);
    brush.outline(rect, Radius::Surface.pt(), 1.0, pal.edge);
    let inside = rect.inset(PAD + 1.0);
    if searched {
        let mut top = Pane::new(core, id(own, "top"), Flow::down(inside), true);
        let mut filter = core.with(|s| std::mem::take(&mut s.filter));
        let find = Find {
            hint: "Search\u{2026}",
            ..Find::new("Filter choices")
        };
        search(&mut top, inside.width, SearchSize::BAND, &find, &mut filter);
        core.with(|s| s.filter = filter);
    }
    let room = Rect {
        y: inside.y + head,
        height: (inside.height - head).max(0.0),
        ..inside
    };
    let mut body = Pane::new(core, id(own, "body"), Flow::down(room), true);
    let ways = Ways::down(Bar::Plain);
    let mut rows = |pane: &mut Pane<'_>| {
        if found.is_empty() {
            let at = Point::new(room.x, room.y + ROW / 2.0);
            let words = "No matching choices";
            pane.brush().text(at, START, Token::Body, words, pal.fg_dim);
        }
        for &i in &found {
            let rect = pane.flow.place(pane.flow.breadth(), ROW);
            // Named for the choice, which keeps it as others are filtered out.
            let part = id(own, ("row", i));
            let response = pane.sense_as(part, rect, Kind::Button, options[i], false);
            pane.core.with(|s| s.mark(Some(chosen == Some(i))));
            pane.tell(part, |said| said.role = Some(Role::ListBoxOption));
            if let Some(about) = choice.about.get(i) {
                say(pane, rect, &response, about);
            }
            let t = warmth(pane, part, &response);
            let brush = pane.brush();
            let radius = Radius::Inset.pt();
            if chosen == Some(i) {
                brush.fill(rect, radius, pal.accent_soft);
            } else {
                brush.fill(rect, radius, pal.edge.gamma_multiply(t));
            }
            focus_ring(&brush, rect, radius, &response);
            let words = brush.within(overlap(rect, pane.clip));
            let (run, _) = words.shortened(Token::Body.into(), options[i], rect.width - 8.0, 1);
            words.text(rect.center(), MIDDLE, Token::Body, &run.words, pal.fg);
            if response.activated() {
                picked = Picked::Row(i);
            }
        }
    };
    core.inside(ground, || {
        scroll::show(&mut body, id(own, "rows"), room, ways, &mut rows);
    });
    picked
}

/// Under the field, or over it when there is more room there.
fn place(field: Rect, height: f32, window: Rect) -> Rect {
    const APART: f32 = 4.0;
    let below = window.bottom() - field.bottom() - 2.0 * APART;
    let above = field.y - 2.0 * APART;
    let up = height > below && above > below;
    let height = height.min(if up { above } else { below }).max(0.0);
    Rect {
        y: if up {
            field.y - APART - height
        } else {
            field.bottom() + APART
        },
        height,
        ..field
    }
}
