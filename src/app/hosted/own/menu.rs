//! A menu's rows, under the bar or where a part was right-clicked.
use super::brush::{END, START};
use super::controls::focus_ring;
use super::core::{id, layer, Core, Id, Kind, Response};
use super::flow::Flow;
use super::pane::Pane;
use super::said::Role;
use crate::app::hosted::{Key, Shortcut};
use crate::components::menu::Item;
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
use std::time::Duration;

const WIDTH: f32 = 212.0;
const PAD: f32 = 6.0;
const ROW: f32 = 24.0;
const RULE: f32 = 7.0;
/// A switch's box, and the space after it.
const BOX: f32 = 14.0;

pub enum Picked {
    Nothing,
    /// It was pressed beside.
    Away,
    Row(String),
}

/// Draws the rows with their corner at `corner`. A press on `around` that is
/// not on them puts the menu away.
pub fn rows(
    core: &Core,
    own: Id,
    name: &str,
    items: &[Item<'_>],
    corner: Point,
    around: Rect,
) -> Picked {
    core.on_layer(layer::MENU, || draw(core, own, name, items, corner, around))
}

fn draw(
    core: &Core,
    own: Id,
    name: &str,
    items: &[Item<'_>],
    corner: Point,
    around: Rect,
) -> Picked {
    let height = |item: &Item<'_>| match item {
        Item::Separator => RULE,
        _ => ROW,
    };
    let window = core.with(|s| s.window());
    let tall = items.iter().map(height).sum::<f32>() + 2.0 * PAD;
    let rect = Rect {
        x: corner.x.min(window.width - WIDTH - PAD).max(0.0),
        y: corner.y.min(window.height - tall - PAD).max(0.0),
        width: WIDTH,
        height: tall,
    };
    let mut pane = Pane::new(core, own, Flow::down(rect), true).clipped(window);
    let (_, outside) = pane.sense(around, Kind::Ground, "", false);
    let mut picked = if outside.held.is_some() || outside.activated() {
        Picked::Away
    } else {
        Picked::Nothing
    };
    let (ground, _) = pane.sense(rect, Kind::Ground, name, false);
    pane.tell(ground, |said| said.role = Some(Role::Menu));
    let pal = palette::current();
    let brush = pane.brush();
    let radius = Radius::Inset.pt();
    brush.fill(rect, radius, pal.well);
    brush.outline(rect, radius, 1.0, pal.edge);
    let mut y = rect.y + PAD;
    for item in items {
        let row = Rect {
            x: rect.x + PAD,
            y,
            width: WIDTH - 2.0 * PAD,
            height: height(item),
        };
        y = row.bottom();
        let (id, label, enabled) = match item {
            Item::Separator => {
                let middle = row.center().y;
                let (from, to) = (Point::new(row.x, middle), Point::new(row.right(), middle));
                brush.line(from, to, 1.0, pal.edge);
                continue;
            }
            Item::Action {
                id, label, enabled, ..
            } => (id, label, *enabled),
            Item::Toggle { id, label, .. } => (id, label, true),
        };
        pane.enabled = enabled;
        let (own, response) = core.inside(ground, || pane.sense(row, Kind::Button, label, false));
        let (role, on, keys) = match item {
            Item::Toggle { on, .. } => (Role::MenuItemCheckBox, Some(*on), None),
            Item::Action { shortcut, .. } => (Role::MenuItem, None, shortcut.as_deref()),
            Item::Separator => (Role::MenuItem, None, None),
        };
        core.with(|s| s.mark(on));
        pane.tell(own, |said| {
            said.role = Some(role);
            said.keys = keys.map(str::to_owned);
        });
        let brush = pane.brush();
        if response.hover.is_some() || response.focused {
            brush.fill(row, radius, pal.accent_soft);
        }
        focus_ring(&brush, row, radius, &response);
        let mut at = Point::new(row.x + PAD, row.center().y);
        match item {
            Item::Toggle { on, .. } => {
                let tick = Rect::centered(at.offset(BOX / 2.0, 0.0), BOX, BOX);
                brush.fill(tick, 2.0, pal.panel);
                brush.outline(tick, 2.0, 1.0, pal.edge);
                if *on {
                    let c = tick.center();
                    let path = [
                        c.offset(-3.5, 0.0),
                        c.offset(-0.5, 3.5),
                        c.offset(3.5, -3.5),
                    ];
                    brush.path(&path, false, 1.5, pal.fg);
                }
                at.x += BOX + 4.0;
            }
            Item::Action {
                shortcut: Some(keys),
                ..
            } => {
                let end = Point::new(row.right() - PAD, row.center().y);
                brush.text(end, END, Token::Control, keys, pal.fg_dim);
            }
            _ => {}
        }
        brush.text(at, START, Token::Control, label, pal.fg);
        if response.activated() {
            picked = Picked::Row((*id).to_owned());
        }
    }
    picked
}

/// The keys that walk a menu. Answers whether it was put away.
pub fn walk(core: &Core) -> bool {
    core.with(|s| {
        for _ in 0..s.take_keys(&Shortcut::Plain, Key::ArrowDown) {
            s.arrow(false);
        }
        for _ in 0..s.take_keys(&Shortcut::Plain, Key::ArrowUp) {
            s.arrow(true);
        }
        s.take_key(&Shortcut::Plain, Key::Escape)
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
    }
    let at = core.with(|s| s.context.filter(|(on, _)| *on == part))?.1;
    let window = core.with(|s| s.window());
    let away = walk(core);
    let picked = rows(core, id(part, "menu"), "", items, at, window);
    if !away && matches!(picked, Picked::Nothing) {
        return None;
    }
    core.with(|s| {
        s.context = None;
        s.again(Duration::ZERO);
    });
    match picked {
        Picked::Row(id) => Some(id),
        _ => None,
    }
}
