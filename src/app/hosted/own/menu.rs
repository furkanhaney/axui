//! A menu's rows, under the bar or a button, or where a part was right-clicked.
use super::brush::Brush;
use super::core::{id, layer, Core, Id, Kind, Response};
use super::flow::Flow;
use super::menu_rows::Open;
use super::pane::Pane;
use crate::app::hosted::backend::Parts;
use crate::app::hosted::{Key, Opened, Shortcut};
use crate::components::menu::Item;
use crate::design::{geometry::Radius, palette};
use crate::surface::{Point, Rect};
use std::time::Duration;

/// Between a menu's edge and its rows, and around what is in a row.
pub const PAD: f32 = 6.0;

pub enum Picked {
    Nothing,
    /// It was pressed beside.
    Away,
    Row(String),
}

/// The rows, among them those that open a menu of their own, that lead to
/// what is open of a menu.
#[derive(Default)]
pub struct Path {
    menu: Id,
    pub rows: Vec<usize>,
    /// The menu that opened by the keyboard, which goes to its first row.
    pub enter: Option<Id>,
}

/// Draws the rows under `from`, or over it where there is more room. A press on
/// `around` that is not on them puts the menu away.
pub fn rows(
    core: &Core,
    own: Id,
    name: &str,
    items: &[Item<'_>],
    from: Rect,
    around: Rect,
) -> Picked {
    let path = core.with(|s| {
        if s.path.menu != own {
            s.path.menu = own;
            s.path.rows.clear();
        }
        s.path.rows.clone()
    });
    let mut menu = Open {
        core,
        picked: Picked::Nothing,
        path,
    };
    core.on_layer(layer::MENU, || {
        let pane = Pane::new(core, id(own, "around"), Flow::down(around), true);
        let outside = pane.sense_as(id(own, "beside"), around, Kind::Ground, "", false);
        if outside.held.is_some() || outside.activated() {
            menu.picked = Picked::Away;
        }
    });
    let window = core.with(|s| s.window());
    let place = |(width, height): (f32, f32)| {
        let below = from.bottom() + height + PAD <= window.height;
        let y = if below || from.y < height {
            from.bottom().min(window.height - height - PAD)
        } else {
            from.y - height
        };
        Point::new(from.x.min(window.width - width - PAD).max(0.0), y.max(0.0))
    };
    menu.level(own, 0, name, items, &place);
    let done = !matches!(menu.picked, Picked::Nothing);
    core.with(|s| {
        if done {
            menu.path.clear();
        }
        if s.path.rows != menu.path {
            s.path.rows = std::mem::take(&mut menu.path);
            s.again(Duration::ZERO);
        }
    });
    menu.picked
}

/// The keys that walk a menu. Answers whether it was put away: from a menu's own
/// menu they lead back to it first.
pub fn walk(core: &Core) -> bool {
    core.with(|s| {
        for _ in 0..s.take_keys(&Shortcut::Plain, Key::ArrowDown) {
            s.arrow(false);
        }
        for _ in 0..s.take_keys(&Shortcut::Plain, Key::ArrowUp) {
            s.arrow(true);
        }
        let deeper = |layer| layer > layer::MENU && layer < layer::OVER;
        let inner = s.last().iter().any(|region| deeper(region.layer));
        if inner && s.take_key(&Shortcut::Plain, Key::ArrowLeft) {
            s.path.rows.pop();
        }
        let escape = s.take_key(&Shortcut::Plain, Key::Escape);
        if escape && inner {
            s.path.rows.pop();
        }
        escape && !inner
    })
}

/// The menu that `response`'s part opens with the secondary button. Answers
/// the id of a chosen row.
pub fn context(core: &Core, part: Id, response: &Response, items: &[Item<'_>]) -> Option<String> {
    if items.is_empty() {
        return None;
    }
    core.with(|s| s.say(part, |said| said.menu = true));
    if let Some(at) = response.other_click {
        core.with(|s| s.context = Some((part, at)));
        opened(core, part);
    }
    let at = core.with(|s| s.context.filter(|(on, _)| *on == part))?.1;
    let from = Rect {
        x: at.x,
        y: at.y,
        width: 0.0,
        height: 0.0,
    };
    shown(core, part, from, items)
}

/// The menu that opens at a point of the page once `at` says where.
pub fn dropped_at(core: &Core, own: Id, at: Option<Point>, items: &[Item<'_>]) -> Opened {
    if let Some(at) = at.filter(|_| !items.is_empty()) {
        core.with(|s| {
            s.context = Some((own, at));
            s.again(Duration::ZERO);
        });
        opened(core, own);
    }
    let mine = || core.with(|s| s.context.filter(|(on, _)| *on == own));
    let Some((_, from)) = mine() else {
        return Opened::default();
    };
    let from = Rect {
        x: from.x,
        y: from.y,
        width: 0.0,
        height: 0.0,
    };
    let chosen = shown(core, own, from, items);
    let open = mine().is_some();
    Opened { open, chosen }
}

/// The menu under the part at `opener`, which opens it when it is `pressed`, or
/// puts it away.
pub fn dropped(
    core: &Core,
    own: Id,
    pressed: bool,
    opener: Option<(Id, Rect)>,
    items: &[Item<'_>],
) -> Option<String> {
    let below = below(core, own, pressed, opener)?;
    if pressed {
        opened(core, own);
    }
    shown(core, own, below, items)
}

/// What a menu drops from: the first thing that can be pressed among those
/// drawn after `known` of them.
pub fn opener(core: &Core, known: usize) -> Option<(Id, Rect)> {
    core.with(|s| {
        let mut new = s.regions.iter().skip(known);
        let found = new.find(|region| region.kind == Kind::Button);
        found.map(|region| (region.id, region.whole))
    })
}

/// Where `own` drops from, if it is open once the button was `pressed` or not.
fn below(core: &Core, own: Id, pressed: bool, opener: Option<(Id, Rect)>) -> Option<Rect> {
    let (part, rect) = opener?;
    let was = core.with(|s| s.context.is_some_and(|(on, _)| on == own));
    let open = was != pressed;
    core.with(|s| {
        s.say(part, |said| said.open = Some(open));
        if pressed {
            s.context = open.then_some((own, Point::new(rect.x, rect.bottom())));
            s.again(Duration::ZERO);
        }
    });
    let height = rect.height + 2.0;
    open.then_some(Rect { height, ..rect })
}

/// A box under the part at `opener` for what `draw` shows until it answers to put
/// the box away. Answers whether it is open.
pub fn dropped_box(
    core: &Core,
    own: Id,
    pressed: bool,
    opener: Option<(Id, Rect)>,
    width: f32,
    draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
) -> bool {
    let Some(from) = below(core, own, pressed, opener) else {
        return false;
    };
    let window = core.with(|s| s.window());
    let mut done = false;
    core.on_layer(layer::MENU, || {
        let pane = Pane::new(core, own, Flow::down(window), true);
        let beside = pane.sense_as(id(own, "beside"), window, Kind::Ground, "", false);
        // The press that opened it is not one beside it.
        done = !pressed && (beside.held.is_some() || beside.activated());
        let known = core.with(|s| s.measured(own).map(|sizes| sizes[0]));
        let height = known.unwrap_or(0.0);
        let width = width + 2.0 * PAD;
        let under = from.bottom() + height + PAD <= window.height || from.y < height;
        let rect = Rect {
            x: from.x.min(window.width - width - PAD).max(0.0),
            y: if under {
                from.bottom()
            } else {
                from.y - height
            },
            width,
            height,
        };
        pane.sense_as(id(own, "ground"), rect, Kind::Ground, "", false);
        let (brush, pal) = (Brush::new(core, window), palette::current());
        let radius = Radius::Inset.pt();
        brush.fill(rect, radius, pal.well);
        brush.outline(rect, radius, 1.0, pal.edge);
        let room = Rect {
            height: f32::INFINITY,
            ..rect.inset(PAD)
        };
        let first = core.with(|s| s.regions.len());
        let content = pane.inner(id(own, "content"), Flow::down(room), &mut |parts| {
            done |= draw(parts);
        });
        core.with(|s| {
            s.measure(own, vec![content.used().1 + 2.0 * PAD]);
            if pressed && !s.clicked_now() {
                let mut new = s.regions.iter().skip(first);
                let stop = new.find(|region| region.kind != Kind::Ground);
                if let Some(stop) = stop.map(|region| region.id) {
                    s.focus_on(stop);
                }
            }
        });
    });
    done |= core.with(|s| s.take_key(&Shortcut::Plain, Key::Escape));
    if done {
        core.with(|s| {
            s.context = None;
            s.again(Duration::ZERO);
        });
    }
    !done
}

/// Unless it was the pointer that opened the menu of `part`, the keyboard goes
/// to its first row.
fn opened(core: &Core, part: Id) {
    core.with(|s| {
        s.path.rows.clear();
        s.path.enter = (!s.clicked_now()).then(|| id(part, "menu"));
    });
}

fn shown(core: &Core, part: Id, from: Rect, items: &[Item<'_>]) -> Option<String> {
    let window = core.with(|s| s.window());
    let away = walk(core);
    let picked = rows(core, id(part, "menu"), "", items, from, window);
    if !away && matches!(picked, Picked::Nothing) {
        return None;
    }
    core.with(|s| {
        s.context = None;
        s.path.rows.clear();
        s.again(Duration::ZERO);
    });
    match picked {
        Picked::Row(id) => Some(id),
        _ => None,
    }
}
