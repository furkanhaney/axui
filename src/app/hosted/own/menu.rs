//! A menu's rows, under the bar or a button, or where a part was right-clicked.
use super::core::{id, layer, Core, Id, Kind, Response};
use super::flow::Flow;
use super::menu_rows::Open;
use super::pane::Pane;
use crate::app::hosted::{Key, Shortcut};
use crate::components::menu::Item;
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

/// The menu under the part at `opener`, which opens it when it is `pressed`, or
/// puts it away.
pub fn dropped(
    core: &Core,
    own: Id,
    pressed: bool,
    opener: Option<(Id, Rect)>,
    items: &[Item<'_>],
) -> Option<String> {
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
    if pressed && open {
        opened(core, own);
    }
    if !open {
        return None;
    }
    let below = Rect {
        height: rect.height + 2.0,
        ..rect
    };
    shown(core, own, below, items)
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
