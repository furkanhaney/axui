//! Many things in one place: the ground they lie on, the pieces that are
//! carried and put down, and the edges that share the room out.
use super::brush::overlap;
use super::controls::{answer, focus_ring};
use super::core::{id, layer, Id, Kind};
use super::flow::{Flow, Way};
use super::menu;
use super::pane::Pane;
use super::said::{Number, Role};
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::backend::{Draw, Parts};
use crate::app::hosted::{Cursor, Divider, Ground, Landing, Piece, Row, Sweep, Touched};
use crate::components::menu::Item;
use crate::components::splitter::SPLITTER_HIT_WIDTH;
use crate::design::geometry::Radius;
use crate::design::palette;
use crate::surface::{Point, Rect};
use std::time::Duration;

/// `rect` moved so that its middle is at `to`.
fn moved(rect: Rect, to: Point) -> Rect {
    Rect::centered(to, rect.width, rect.height)
}

pub fn piece(
    pane: &mut Pane<'_>,
    piece: &Piece<'_>,
    menu: &[Item<'_>],
    draw: &mut dyn FnMut(&mut dyn Parts, Row),
) -> Touched {
    let core = pane.core;
    let own = id(pane.id, ("piece", piece.key));
    // Its own controls come after it, so they are the ones pressed.
    let mut response = pane.sense_as(own, piece.rect, Kind::Button, piece.name, false);
    core.with(|s| s.mark(Some(piece.chosen)));
    let dragged = core.with(|s| s.dragged(own)).is_some();
    if let Some(load) = piece.load {
        if dragged && core.with(|s| s.began_to_drag()) {
            let load = load();
            core.with(|s| s.carried = Some(load));
        }
        // What was carried away and back was not clicked.
        if core.with(|s| s.went_far()) {
            (response.click, response.double) = (None, false);
        }
    }
    let carried = dragged && core.with(|s| s.carried.is_some());
    let chosen = menu::context(core, own, &response, menu);
    let row = answer(&response);
    let across = |rect: Rect| Flow::new(rect, Way::Across, false, &[rect.height]);
    let part = id(own, "on it");
    match core.with(|s| s.pointer()).filter(|_| carried) {
        Some(at) => core.on_layer(layer::TIP, || {
            let window = core.with(|s| {
                s.ghost = true;
                s.window()
            });
            let flow = across(moved(piece.rect, at)).spaced(pane.flow.gap);
            draw(
                &mut Pane::new(core, part, flow, pane.enabled).clipped(window),
                row,
            );
            core.with(|s| s.ghost = false);
        }),
        None => {
            let flow = across(piece.rect).spaced(pane.flow.gap);
            pane.inner(part, flow, &mut |parts| draw(parts, row));
            focus_ring(&pane.brush(), piece.rect, Radius::Inset.pt(), &response);
        }
    }
    let mods = core.with(|s| s.mods);
    Touched {
        clicked: response.activated(),
        double_clicked: response.double,
        other_clicked: response.other_click.is_some(),
        shift: mods.shift,
        command: mods.command,
        chosen,
        carried,
    }
}

pub fn landing(pane: &Pane<'_>, rect: Rect) -> Landing {
    let seen = overlap(rect, pane.clip);
    pane.core.with(|s| {
        let over = pane.enabled && s.over(seen).is_some();
        let load = s.carried.clone().filter(|_| over);
        let dropped = if load.is_some() && s.released {
            s.carried.take()
        } else {
            None
        };
        Landing {
            over: load,
            dropped,
        }
    })
}

pub fn ground(
    pane: &mut Pane<'_>,
    name: &str,
    menu: &[Item<'_>],
    draw: &mut dyn FnMut(&mut dyn Parts, Option<Sweep>),
) -> Ground {
    let core = pane.core;
    let rect = pane.left();
    let own = id(pane.id, ("ground", name));
    // No stop for the Tab key: there is nothing to see there.
    let mut response = pane.sense_as(own, rect, Kind::Label, "", false);
    if core.with(|s| s.went_far()) {
        response.click = None;
    }
    let sweep = core.with(|s| {
        let mut began = false;
        if let Some(from) = s.dragged(own) {
            if s.sweep.is_none_or(|(on, ..)| on != own) {
                began = true;
                s.sweep = Some((own, from, s.mods.command));
            }
        }
        let (_, from, command) = s.sweep.filter(|(on, ..)| *on == own)?;
        let to = s.pointer()?;
        let rect = Rect {
            x: from.x.min(to.x),
            y: from.y.min(to.y),
            width: (to.x - from.x).abs(),
            height: (to.y - from.y).abs(),
        };
        Some(Sweep {
            rect,
            began,
            command,
        })
    });
    let flow = Flow::down(rect).spaced(pane.flow.gap);
    let inside = Pane::new(core, id(own, "on it"), flow, pane.enabled);
    draw(&mut inside.clipped(overlap(rect, pane.clip)), sweep);
    pane.flow.place(rect.width, rect.height);
    if let Some(sweep) = sweep {
        let pal = palette::current();
        let brush = pane.brush().within(rect);
        brush.fill(sweep.rect, 0.0, pal.accent_soft.gamma_multiply(0.5));
        brush.outline(sweep.rect, 0.0, 1.0, pal.accent);
    }
    core.with(|s| {
        if s.sweep.is_some_and(|(on, ..)| on == own) && s.dragged(own).is_none() {
            s.sweep = None;
            s.again(Duration::ZERO);
        }
    });
    Ground {
        clicked: response.click.is_some(),
        other_clicked: response.other_click.is_some(),
        chosen: menu::context(core, own, &response, menu),
    }
}

/// Lets the person move the edge of `part`. Answers its region, and what to
/// draw there once what is beside it has been.
fn edge(pane: &Pane<'_>, part: Rect, divider: Divider<'_>, size: &mut f32) -> Edge {
    let own = id(pane.id, ("divider", divider.id));
    let (from, half) = (
        if divider.down { part.y } else { part.x },
        SPLITTER_HIT_WIDTH / 2.0,
    );
    let before = *size;
    let ends = (divider.least, divider.most.max(divider.least));
    // The clamp also sets one that is no number.
    *size = if size.is_nan() { ends.0 } else { *size }.clamp(ends.0, ends.1);
    if let Some(to) = pane
        .core
        .with(|s| s.asked_number(own, f64::from(*size), 0.0))
    {
        *size = (to as f32).clamp(ends.0, ends.1);
    }
    let at = |size: f32, half: f32| {
        if divider.down {
            Rect {
                y: from + size - half,
                height: 2.0 * half,
                ..part
            }
        } else {
            Rect {
                x: from + size - half,
                width: 2.0 * half,
                ..part
            }
        }
    };
    let response = pane.sense_as(own, at(*size, half), Kind::Label, divider.label, false);
    let along = |p: Point| if divider.down { p.y } else { p.x };
    pane.core.with(|s| {
        if let Some((_, began)) = response.began {
            s.kept.insert(own, along(began) - *size);
        }
        let Some(to) = response.drag else {
            s.kept.remove(&own);
            return;
        };
        let hold = s.kept.get(&own).copied().unwrap_or(along(to) - *size);
        *size = (along(to) - hold).clamp(ends.0, ends.1);
        // Past an end it is held anew, and so follows as soon as the pointer
        // turns back.
        s.kept.insert(own, along(to) - *size);
        if *size != before {
            s.again(Duration::ZERO);
        }
    });
    pane.tell(own, |said| {
        said.role = Some(Role::Slider);
        said.number = Some(Number {
            now: f64::from(*size),
            least: f64::from(ends.0),
            most: f64::from(ends.1),
            step: 0.0,
        });
    });
    let held = response.drag.is_some();
    let hot = held || response.hover.is_some();
    if hot {
        let cursor = if divider.down {
            Cursor::ResizeDown
        } else {
            Cursor::ResizeAcross
        };
        pane.core
            .with(|s| s.out.cursor = super::input::Cursor::Named(cursor));
    }
    Edge {
        own,
        at: at(*size, 0.0),
        held,
        hot,
        changed: *size != before,
    }
}

struct Edge {
    own: Id,
    at: Rect,
    held: bool,
    hot: bool,
    changed: bool,
}
impl Edge {
    fn draw(&self, pane: &Pane<'_>) {
        let pal = palette::current();
        let (ink, width) = if self.held {
            (pal.accent, 2.0)
        } else if self.hot {
            (pal.fg_faint, 1.0)
        } else {
            (pal.edge, 1.0)
        };
        let (from, to) = (
            Point::new(self.at.x, self.at.y),
            Point::new(self.at.right(), self.at.bottom()),
        );
        pane.brush().line(from, to, width, ink);
    }
}

pub fn divider(pane: &mut Pane<'_>, part: Rect, divider: Divider<'_>, size: &mut f32) -> bool {
    let edge = edge(pane, part, divider, size);
    edge.draw(pane);
    // On the desktop it is a part without a size, so it takes a gap.
    pane.flow.place(0.0, 0.0);
    edge.changed
}

pub fn split(
    pane: &mut Pane<'_>,
    divider: Divider<'_>,
    size: &mut f32,
    draw: &mut dyn FnMut(&mut dyn Parts, bool),
) -> bool {
    let room = pane.left();
    let edge = edge(pane, room, divider, size);
    let (mut first, mut second) = (room, room);
    if divider.down {
        first.height = size.min(room.height);
        second.y += first.height;
        second.height -= first.height;
    } else {
        first.width = size.min(room.width);
        second.x += first.width;
        second.width -= first.width;
    }
    for (part, last) in [(first, false), (second, true)] {
        let flow = Flow::down(part).spaced(pane.flow.gap);
        let own = id(edge.own, last);
        let inside = Pane::new(pane.core, own, flow, pane.enabled);
        draw(&mut inside.clipped(overlap(part, pane.clip)), last);
    }
    pane.flow.place(room.width, room.height);
    // The parts reach under the edge, which is over them.
    pane.core.with(|s| s.raise(edge.own));
    edge.draw(pane);
    edge.changed
}

pub fn scroll_from(pane: &mut Pane<'_>, name: &str, offset: &mut f32, draw: Draw<'_>) {
    let own = id(pane.id, ("scroll from", name));
    // How far it can go is known only once it has been laid out.
    let known = pane.core.with(|s| {
        let kept = s.scrolls.entry(own).or_default();
        if (kept.at.1 - *offset).abs() > 0.5 {
            kept.at.1 = offset.max(0.0);
        }
        s.measured(own).is_some()
    });
    let room = pane.left();
    let ways = Ways::down(Bar::Plain);
    scroll::show(pane, own, room, ways, &mut |pane| draw(pane));
    pane.flow.place(room.width, room.height);
    if known {
        *offset = pane
            .core
            .with(|s| s.scrolls.get(&own).map_or(0.0, |s| s.at.1));
    }
}

pub fn scroll_across(pane: &mut Pane<'_>, name: &str, draw: Draw<'_>) {
    let own = id(pane.id, ("scroll across", name));
    let room = pane.left();
    let ways = Ways {
        across: true,
        down: false,
        bar: Bar::Plain,
        sticks: false,
    };
    scroll::show(pane, own, room, ways, &mut |pane| draw(pane));
    pane.flow.place(room.width, room.height);
}
