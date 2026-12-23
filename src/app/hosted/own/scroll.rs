//! Parts larger than their room: a window over the content, moved by the
//! wheel, a bar, the keyboard, and the focus coming to something out of sight.
use super::brush::Brush;
use super::controls::focus_ring;
use super::core::{id, Id, Kind, ShownAt, State};
use super::flow::Flow;
use super::pane::Pane;
use super::said::{Number, Role, Scroll};
use crate::app::hosted::{Key, Shortcut};
use crate::components::lerp_color;
use crate::components::scroll::BAR_WIDTH;
use crate::design::palette;
use crate::surface::{Point, Rect};

/// How far a button or an arrow key goes.
const STEP: f32 = 48.0;
/// The shortest a thumb gets.
const LEAST: f32 = 12.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    /// With buttons to go a step or all the way at its ends.
    Full,
    Plain,
    /// Over the content, while the pointer is there.
    Floating,
    /// None: the wheel and the focus still scroll.
    Hidden,
}
#[derive(Clone, Copy)]
pub struct Ways {
    pub across: bool,
    pub down: bool,
    pub bar: Bar,
    /// It stays at its end while more is added there.
    pub sticks: bool,
}
impl Ways {
    pub const fn down(bar: Bar) -> Self {
        Self {
            across: false,
            down: true,
            bar,
            sticks: false,
        }
    }
}

/// Where a part is scrolled to.
#[derive(Clone, Copy, Default)]
pub struct Scrolled {
    pub at: (f32, f32),
    /// The furthest it could go down the last time.
    most: f32,
    /// Where it was when the app last closed, until its content is there to be
    /// scrolled so far.
    wanted: Option<(f32, f32)>,
}
impl Scrolled {
    /// What is kept between runs, if it was scrolled at all.
    pub fn kept(&self) -> Option<[f32; 3]> {
        let at = self.wanted.unwrap_or(self.at);
        (at != (0.0, 0.0)).then_some([at.0, at.1, self.most])
    }
    pub fn from_kept([across, down, most]: [f32; 3]) -> Self {
        Self {
            at: (across, down),
            most,
            wanted: Some((across, down)),
        }
    }
}

/// Draws `draw` in `room`, scrolled. Its flow has no end in the directions it
/// scrolls. Answers the size of the content.
pub fn show(
    pane: &mut Pane<'_>,
    own: Id,
    room: Rect,
    ways: Ways,
    draw: &mut dyn FnMut(&mut Pane<'_>),
) -> (f32, f32) {
    let core = pane.core;
    let (known, was) = core.with(|s| {
        let known = s.measured(own).map_or((0.0, 0.0), |m| (m[0], m[1]));
        (known, s.scrolls.get(&own).copied().unwrap_or_default())
    });
    let bar = match ways.bar {
        Bar::Hidden | Bar::Floating => 0.0,
        Bar::Full | Bar::Plain => BAR_WIDTH,
    };
    let down = ways.down && known.1 > room.height + 0.5;
    let across = ways.across && known.0 > room.width - if down { bar } else { 0.0 } + 0.5;
    let inner = Rect {
        width: (room.width - if down { bar } else { 0.0 }).max(0.0),
        height: (room.height - if across { bar } else { 0.0 }).max(0.0),
        ..room
    };
    let most = (
        if across { known.0 - inner.width } else { 0.0 }.max(0.0),
        if down { known.1 - inner.height } else { 0.0 }.max(0.0),
    );
    let mut at = (was.at.0.clamp(0.0, most.0), was.at.1.clamp(0.0, most.1));
    if ways.sticks && was.at.1 >= was.most - 1.0 {
        at.1 = most.1;
    }

    let endless = |on: bool, size: f32| if on { f32::INFINITY } else { size };
    let content = Rect {
        x: inner.x - at.0,
        y: inner.y - at.1,
        width: endless(ways.across, inner.width),
        height: endless(ways.down, inner.height),
    };
    // What takes the focus inside is this part's to show, not one's before it.
    let earlier = core.with(|s| s.reveal.take());
    let ends = core.with(|s| {
        let window = Point::new(s.size.0, s.size.1);
        let around = s.port.unwrap_or(window);
        let end = |on, inside, around| if on { inside } else { around };
        s.port.replace(Point::new(
            end(ways.across, content.x + inner.width, around.x),
            end(ways.down, content.y + inner.height, around.y),
        ))
    });
    let flow = Flow::down(content).spaced(pane.flow.gap);
    let mut inside = Pane::new(core, id(own, "content"), flow, pane.enabled);
    inside.clip = super::brush::overlap(inner, pane.clip);
    let group = id(own, "seen");
    core.group(group, Role::ScrollView, "", inner, || {
        pane.tell(group, |said| said.scroll = Some(Scroll { at, most }));
        draw(&mut inside);
    });
    core.with(|s| s.port = ends);
    let size = inside.flow.used();

    let mut next = at;
    // What was added just now can be scrolled to as well.
    let most = (
        if ways.across {
            most.0.max(size.0 - inner.width)
        } else {
            0.0
        },
        if ways.down {
            most.1.max(size.1 - inner.height)
        } else {
            0.0
        },
    );
    core.with(|s| {
        s.measure(own, vec![size.0, size.1]);
        match s.reveal.take() {
            Some(shown) => {
                let (across, down) = match s.shown_at {
                    ShownAt::Near => (past as Goal, past as Goal),
                    ShownAt::Middle => (middle as Goal, middle as Goal),
                    ShownAt::Top => (past as Goal, first as Goal),
                    ShownAt::Edge => (past as Goal, just as Goal),
                };
                next.0 +=
                    across(shown.x, shown.width, inner.x, inner.width).clamp(-at.0, most.0 - at.0);
                next.1 +=
                    down(shown.y, shown.height, inner.y, inner.height).clamp(-at.1, most.1 - at.1);
                s.reveal = Some(Rect {
                    x: shown.x + at.0 - next.0,
                    y: shown.y + at.1 - next.1,
                    ..shown
                });
            }
            None => s.reveal = earlier,
        }
        wheel(s, super::brush::overlap(room, pane.clip), most, &mut next);
        let (across, down) = s.asked_scroll(group);
        next.0 += across * inner.width;
        next.1 += down * inner.height;
    });
    if bar > 0.0 {
        let corner = if across { bar } else { 0.0 };
        if down {
            let rail = Rect {
                x: inner.right(),
                width: bar,
                height: room.height - corner,
                ..room
            };
            next.1 = rails(
                pane,
                own,
                rail,
                true,
                ways.bar,
                most.1,
                inner.height,
                next.1,
            );
        }
        if across {
            let rail = Rect {
                y: inner.bottom(),
                width: inner.width,
                height: bar,
                ..room
            };
            next.0 = rails(
                pane,
                own,
                rail,
                false,
                ways.bar,
                most.0,
                inner.width,
                next.0,
            );
        }
    }
    if ways.bar == Bar::Floating {
        /// How near the edge the pointer has it.
        const NEAR: f32 = 10.0;
        let side = Rect {
            x: inner.right() - NEAR,
            width: NEAR,
            ..room
        };
        let foot = Rect {
            y: inner.bottom() - NEAR,
            height: NEAR,
            ..room
        };
        let bar = ways.bar;
        if down {
            next.1 = rails(pane, own, side, true, bar, most.1, inner.height, next.1);
        }
        if across {
            next.0 = rails(pane, own, foot, false, bar, most.0, inner.width, next.0);
        }
    }
    // Its content has the size it had before, so this is all there is of it.
    let there = (size.0 - known.0).abs().max((size.1 - known.1).abs()) < 0.1;
    if let Some(wanted) = was.wanted {
        next = wanted;
    }
    let next = (next.0.clamp(0.0, most.0), next.1.clamp(0.0, most.1));
    core.with(|s| {
        // Shown where it now is, not where it was: the page is laid out again.
        s.out.unsettled |= next != at;
        let now = Scrolled {
            at: next,
            most: most.1,
            wanted: was.wanted.filter(|_| !there),
        };
        s.scrolls.insert(own, now);
    });
    size
}

/// How far to go for a part `size` long at `from` to be where it is wanted in
/// `room` from `start`.
type Goal = fn(f32, f32, f32, f32) -> f32;

fn first(from: f32, _: f32, start: f32, _: f32) -> f32 {
    from - start
}

/// No further than needed.
fn just(from: f32, size: f32, start: f32, room: f32) -> f32 {
    let (over, under) = (from - start, from + size - start - room);
    if over < 0.0 {
        over
    } else {
        under.max(0.0)
    }
}

/// How far to go for a part to be seen: to the middle when it is not.
fn past(from: f32, size: f32, start: f32, room: f32) -> f32 {
    if from >= start && from + size <= start + room {
        0.0
    } else {
        middle(from, size, start, room)
    }
}

fn middle(from: f32, size: f32, start: f32, room: f32) -> f32 {
    from + size / 2.0 - start - room / 2.0
}

/// Takes what the wheel turned, in the directions there is somewhere to go.
fn wheel(s: &mut State, room: Rect, most: (f32, f32), next: &mut (f32, f32)) {
    if s.wheel == (0.0, 0.0) || s.over(room).is_none() {
        return;
    }
    let turn = |by: &mut f32, at: &mut f32, most: f32| {
        let to = (*at - *by).clamp(0.0, most);
        if to != *at {
            *at = to;
            *by = 0.0;
        }
    };
    turn(&mut s.wheel.0, &mut next.0, most.0);
    turn(&mut s.wheel.1, &mut next.1, most.1);
}

/// One bar. Answers where it scrolls to.
#[allow(clippy::too_many_arguments, reason = "all of them numbers of one bar")]
pub fn rails(
    pane: &mut Pane<'_>,
    own: Id,
    rail: Rect,
    down: bool,
    bar: Bar,
    most: f32,
    view: f32,
    at: f32,
) -> f32 {
    let mut to = at;
    let long = if down { rail.height } else { rail.width };
    let slot = |from: f32, length: f32| {
        if down {
            Rect {
                y: rail.y + from,
                height: length,
                ..rail
            }
        } else {
            Rect {
                x: rail.x + from,
                width: length,
                ..rail
            }
        }
    };
    let full = bar == Bar::Full && long >= 4.0 * BAR_WIDTH;
    let ends = if full { 2.0 * BAR_WIDTH } else { 0.0 };
    let track = long - 2.0 * ends;
    let thumb = (track * view / (view + most)).clamp(LEAST.min(track), track);
    let play = (track - thumb).max(0.001);

    let name = if down {
        "Vertical scrollbar"
    } else {
        "Horizontal scrollbar"
    };
    let bar_id = id(own, name);
    // The keys move what it is over already.
    let floats = bar == Bar::Floating;
    let kind = if floats { Kind::Label } else { Kind::Bar };
    let response = pane.sense_as(bar_id, slot(ends, track), kind, name, false);
    pane.tell(bar_id, |said| {
        said.role = Some(Role::ScrollBar);
        said.number = Some(Number {
            now: f64::from(at),
            least: 0.0,
            most: f64::from(most),
            step: f64::from(STEP),
        });
    });
    let before = if down { rail.y } else { rail.x } + ends;
    let top = before + play * at / most.max(0.001);
    if let Some(pointer) = response.drag {
        let along = if down { pointer.y } else { pointer.x };
        let hold = pane.core.with(|s| {
            let began = s.pressed_now();
            let on = (along - top).clamp(0.0, thumb);
            // A press beside the thumb brings its middle there.
            let hold = if on == along - top { on } else { thumb / 2.0 };
            if began {
                s.kept.insert(bar_id, hold);
            }
            s.kept.get(&bar_id).copied().unwrap_or(hold)
        });
        to = (along - hold - before) / play * most;
    }
    if let Some(asked) = pane
        .core
        .with(|s| s.asked_number(bar_id, f64::from(at), f64::from(STEP)))
    {
        to = asked as f32;
    }
    if response.focused {
        to = keys(pane, down, to, most, view);
    }
    let pal = palette::current();
    let brush = pane.brush();
    if full {
        brush.fill(slot(ends, track), 0.0, pal.panel);
    }
    let ink = if response.drag.is_some() {
        pal.accent
    } else if response.hover.is_some() {
        pal.fg_dim
    } else if full {
        pal.fg_faint
    } else {
        palette::gray_tier(pal, 0x3c)
    };
    let from = ends + play * at / most.max(0.001);
    if floats {
        let hot = response.drag.is_some() || response.hover.is_some();
        if hot || pane.core.with(|s| s.over(pane.clip)).is_some() {
            let near = if down { rail.width } else { rail.height };
            let wide = if hot { near - 2.0 } else { 2.0 };
            let mut place = slot(from, thumb);
            if down {
                (place.x, place.width) = (rail.right() - wide, wide);
            } else {
                (place.y, place.height) = (rail.bottom() - wide, wide);
            }
            brush.fill(place, wide / 2.0, ink.gamma_multiply(0.6));
        }
        return to;
    }
    brush.fill(slot(from, thumb), 2.0, ink);
    focus_ring(&brush, slot(ends, track), 0.0, &response);

    if full {
        let names = if down {
            [
                "Scroll to top",
                "Scroll up",
                "Scroll down",
                "Scroll to bottom",
            ]
        } else {
            [
                "Scroll to start",
                "Scroll left",
                "Scroll right",
                "Scroll to end",
            ]
        };
        let places = [0.0, BAR_WIDTH, long - 2.0 * BAR_WIDTH, long - BAR_WIDTH];
        let goes = [0.0, to - STEP, to + STEP, most];
        for i in 0..4 {
            if end(
                pane,
                id(own, names[i]),
                slot(places[i], BAR_WIDTH),
                names[i],
                i,
                down,
            ) {
                to = goes[i];
            }
        }
    }
    to
}

fn keys(pane: &Pane<'_>, down: bool, at: f32, most: f32, view: f32) -> f32 {
    let (back, on) = if down {
        (Key::ArrowUp, Key::ArrowDown)
    } else {
        (Key::ArrowLeft, Key::ArrowRight)
    };
    let ways = [
        (back, at - STEP),
        (on, at + STEP),
        (Key::PageUp, at - view),
        (Key::PageDown, at + view),
        (Key::Home, 0.0),
        (Key::End, most),
    ];
    let took = |&(key, _): &(Key, f32)| pane.core.with(|s| s.take_key(&Shortcut::Plain, key));
    ways.into_iter().find(took).map_or(at, |(_, to)| to)
}

/// A button at a bar's end: 0 goes all the way back, 1 a step, 2 a step on,
/// 3 all the way on.
fn end(pane: &mut Pane<'_>, own: Id, rect: Rect, name: &str, which: usize, down: bool) -> bool {
    let response = pane.sense_as(own, rect, Kind::Button, name, false);
    let warm = pane
        .core
        .with(|s| s.warmth(own, response.hover.is_some() || response.focused));
    let pal = palette::current();
    let brush = pane.brush();
    brush.fill(rect, 0.0, lerp_color(pal.panel, pal.accent_soft, warm));
    brush.outline(rect, 0.0, 1.0, pal.edge);
    focus_ring(&brush, rect, 0.0, &response);
    glyph(&brush, rect.inset(5.0), which >= 2, which % 3 == 0, down);
    response.activated()
}

/// A triangle that points back or on, with a line at its tip for all the way.
fn glyph(brush: &Brush<'_>, rect: Rect, on: bool, all: bool, down: bool) {
    let ink = palette::current().fg;
    // Along the bar, then across it, each from 0 to 1.
    let at = |along: f32, across: f32| {
        let along = if on { along } else { 1.0 - along };
        let (x, y) = if down {
            (across, along)
        } else {
            (along, across)
        };
        Point::new(rect.x + x * rect.width, rect.y + y * rect.height)
    };
    brush.shape(&[at(0.0, 0.0), at(1.0, 0.5), at(0.0, 1.0)], ink);
    if all {
        brush.line(at(1.0, 0.0), at(1.0, 1.0), 2.0, ink);
    }
}
