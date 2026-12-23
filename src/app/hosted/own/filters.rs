//! A band over a page of data: what it is narrowed to, and a search. To the
//! look of `components::shell`.
use super::brush::Brush;
use super::controls::{chip, focus_ring, warmth};
use super::core::{id, layer, Core, Id, Kind};
use super::fields::{edit, line};
use super::flow::{Flow, Way};
use super::icons;
use super::pane::Pane;
use crate::app::hosted::Chip;
use crate::app::hosted::Wall;
use crate::app::hosted::{Key, Shortcut};
use crate::components::lerp_color;
use crate::components::shell::{
    Facet, ShellEvent, ShellState, CONTROL_H, HEIGHT, SHEET_MAX_W, SHEET_MIN_W, TIGHT_W,
    WELL_MAX_W, WELL_MIN_W, WELL_TIGHT_MIN_W,
};
use crate::design::geometry::{Pad, Radius};
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
use crate::text::numerals;
use crate::text::strings::Word;
use std::time::Duration;

const RADIUS: f32 = CONTROL_H / 2.0;

pub fn band(core: &Core, facets: &[Facet], state: &mut ShellState) -> ShellEvent {
    let own = id(0, "filter band");
    let rect = core.take(Wall::Top, HEIGHT);
    Brush::new(core, rect).fill(rect, 0.0, palette::current().panel);
    let mut pane = Pane::new(core, own, Flow::down(rect), true);
    let mut event = ShellEvent::None;
    let tight = rect.width < TIGHT_W;
    let mut x = rect.x + 16.0;
    if !facets.is_empty() {
        let pill = scope(&mut pane, rect, x, tight, facets, state);
        if state.scope_open {
            let picked = core.on_layer(layer::FLOATING, || sheet(core, own, pill, facets, state));
            if let Some((facet, option)) = picked {
                state.set_pick(facet, option);
                event = ShellEvent::Facet(facet, option);
            }
        }
        x = pill.right() + 14.0;
    }
    let least = if tight { WELL_TIGHT_MIN_W } else { WELL_MIN_W };
    let well = Rect {
        x,
        y: rect.center().y - CONTROL_H / 2.0,
        width: (rect.right() - 12.0 - 20.0 - x).clamp(least, WELL_MAX_W),
        height: CONTROL_H,
    };
    if search(&mut pane, well, state) {
        event = ShellEvent::Query;
    }
    event
}

/// What the page is narrowed to; it opens the sheet of all there is.
fn scope(
    pane: &mut Pane<'_>,
    band: Rect,
    x: f32,
    tight: bool,
    facets: &[Facet],
    state: &mut ShellState,
) -> Rect {
    const ICON: f32 = 14.0;
    let label = state.facet_label(facets);
    let narrowed = (0..facets.len()).any(|facet| state.pick(facet) != 0);
    let run = pane.brush().lay_out(Token::Control.into(), &label, None);
    let rect = Rect {
        x,
        y: band.center().y - CONTROL_H / 2.0,
        width: if tight {
            CONTROL_H + 8.0
        } else {
            run.width + 14.0 + 16.0 + 10.0 + 12.0
        },
        height: CONTROL_H,
    };
    let name = format!("Filters: {label}");
    let (own, response) = pane.sense(rect, Kind::Button, &name, false);
    pane.tell(own, |said| said.open = Some(state.scope_open));
    let t = warmth(pane, own, &response);
    let pal = palette::current();
    let brush = pane.brush();
    let (ground, edge) = if narrowed {
        (pal.accent_soft, pal.accent)
    } else {
        (pal.panel, pal.edge)
    };
    brush.fill(rect, RADIUS, lerp_color(ground, pal.well, t));
    brush.outline(rect, RADIUS, 1.0, edge);
    focus_ring(&brush, rect, RADIUS, &response);
    let middle = rect.center().y;
    if !tight {
        let corner = Point::new(rect.x + 14.0, middle - run.height / 2.0);
        brush.put(&run, corner, pal.fg);
    }
    let arrow = Rect::centered(Point::new(rect.right() - 18.0, middle), ICON, ICON);
    icons::draw(&brush, arrow, Icon::ArrowDown, pal.fg_dim);
    if response.activated() {
        state.scope_open = !state.scope_open;
        pane.core.with(|s| s.again(Duration::ZERO));
    }
    rect
}

/// Every choice of every facet, under the pill. It stays while more than one
/// is made, and a press elsewhere closes it. Answers a new choice.
fn sheet(
    core: &Core,
    band: Id,
    pill: Rect,
    facets: &[Facet],
    state: &mut ShellState,
) -> Option<(usize, usize)> {
    let own = id(band, "sheet");
    let pad = f32::from(Pad::Card.pt()) + 1.0;
    let window = core.with(|s| s.window());
    let known = core.with(|s| s.measured(own).map(|sizes| (sizes[0], sizes[1])));
    let (width, height) = known.unwrap_or((SHEET_MIN_W, 0.0));
    let rect = Rect {
        x: pill.x,
        y: pill.bottom() + 6.0,
        width: width.clamp(SHEET_MIN_W, SHEET_MAX_W) + 2.0 * pad,
        height: height + 2.0 * pad,
    };
    let rect = Rect {
        x: rect.x.min(window.width - rect.width).max(0.0),
        ..rect
    };
    let mut pane = Pane::new(core, own, Flow::down(window), true);
    let (ground, _) = pane.sense(rect, Kind::Ground, "Filters", false);
    let pal = palette::current();
    let brush = pane.brush();
    brush.fill(rect, Radius::Overlay.pt(), pal.panel);
    brush.outline(rect, Radius::Overlay.pt(), 1.0, pal.edge);
    let room = Rect {
        x: rect.x + pad,
        y: rect.y + pad,
        width: SHEET_MAX_W,
        height: f32::INFINITY,
    };
    let mut picked = None;
    let mut inside = Pane::new(core, id(own, "facets"), Flow::down(room), true);
    inside.clip = window;
    core.inside(ground, || {
        for (f, facet) in facets.iter().enumerate() {
            if f > 0 {
                inside.flow.space(10.0);
            }
            inside.write(Token::Overline.into(), facet.label, pal.fg_faint);
            inside.flow.space(4.0);
            let row = id(own, ("facet", f));
            let at = inside.flow.open((0.0, 0.0));
            let rows = inside.expected(row);
            let flow = Flow::new(at, Way::Across, true, &rows).spaced((6.0, 6.0));
            let mut chips = Pane::new(core, row, flow, true).clipped(window);
            for (i, option) in facet.options.iter().enumerate() {
                let count = facet.counts.get(i);
                let count = count.map(|&count| numerals::short_count(count as f64));
                let on = state.pick(f) == i;
                let count = count.as_deref();
                let named = Chip {
                    count,
                    ..Chip::new(option)
                };
                if chip(&mut chips, named, on).clicked && !on {
                    picked = Some((f, i));
                }
            }
            let used = chips.flow.used();
            core.with(|s| s.measure(row, chips.flow.rows().to_vec()));
            inside.flow.place(used.0, used.1);
        }
    });
    let used = inside.flow.used();
    core.with(|s| {
        s.measure(own, vec![used.0, used.1]);
        let beside = |at: Point| !rect.contains(at) && !pill.contains(at);
        if s.pressed_now() && s.stroke().is_some_and(beside) {
            state.scope_open = false;
            s.again(Duration::ZERO);
        }
    });
    picked
}

/// A search that says nothing but where its caret is. Answers whether what is
/// looked for changed.
fn search(pane: &mut Pane<'_>, rect: Rect, state: &mut ShellState) -> bool {
    const INSET: f32 = 14.0;
    let pal = palette::current();
    let brush = pane.brush();
    let (own, response) = pane.sense(rect, Kind::Field, Word::Search.text(), false);
    let asked = pane.core.with(|s| s.take_key(&Shortcut::Command, Key::K));
    if std::mem::take(&mut state.focus_well) || asked {
        pane.core.with(|s| s.focus_on(own));
    }
    brush.fill(rect, RADIUS, pal.panel);
    brush.outline(rect, RADIUS, 1.0, pal.edge);
    let mut cleared = false;
    if response.focused && !state.query.is_empty() {
        cleared = pane
            .core
            .with(|s| s.take_key(&Shortcut::Plain, Key::Escape));
        if cleared {
            state.query.clear();
            pane.core.with(|s| s.drop_focus());
        }
    }
    let mut style = line("");
    style.face = Token::Control.into();
    let tall = style.face.line.unwrap_or(CONTROL_H);
    let lane = Rect::centered(rect.center(), rect.width - 2.0 * INSET, tall);
    let edited = edit(pane, own, &response, lane, &style, &mut state.query);
    let focused = pane.core.with(|s| s.has_focus(own));
    state.focused = focused;
    focus_ring(&brush, rect, RADIUS, &response);
    if state.query.is_empty() && !focused {
        // The only mark it wears at rest, seen half of the time.
        let seen = pane.core.with(|s| {
            s.again(Duration::from_millis(500));
            s.now.rem_euclid(5.0) < 2.5
        });
        if seen {
            let (x, y) = (lane.x + 1.0, rect.center().y);
            let ink = pal.fg_dim.gamma_multiply(0.55);
            brush.line(Point::new(x, y - 8.0), Point::new(x, y + 8.0), 1.5, ink);
        }
    }
    edited.changed || cleared
}
