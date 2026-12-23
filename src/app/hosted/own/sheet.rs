//! A sheet over the page: a title with a Close button, and a body. Esc, the
//! button and a press outside all close it, and Tab stays inside.
use super::brush::{Brush, START};
use super::controls::focus_ring;
use super::core::{id, layer, Core, Id, Kind};
use super::flow::{Flow, GAP};
use super::icons;
use super::pane::Pane;
use super::said::Role;
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::backend::{Draw, FirstWords};
use crate::app::hosted::{Key, Shortcut};
use crate::design::geometry::{Height, Pad, Radius};
use crate::design::{icons::Icon, palette, typography::Token};
use crate::surface::{Point, Rect};
use std::time::Duration;

const HEADER: f32 = crate::components::sheet::HEADER_H;
const CLOSE: f32 = Height::Control.pt();
/// The gap between the sheet and the window's edge.
const MARGIN: f32 = Pad::Panel.pt() as f32;
/// The inset of the title and of the body.
const INSET: f32 = Pad::Dialog.pt() as f32;
const WIDEST: f32 = 560.0;

pub fn show(core: &Core, name: &str, title: &str, open: &mut bool, draw: Draw<'_>) {
    if !*open {
        return;
    }
    let own = id(0, ("sheet", name));
    let layer = core.with(|s| {
        s.sheets += 1;
        layer::SHEET + s.sheets - 1
    });
    let closed = core.on_layer(layer, || sheet(core, own, title, draw));
    if closed {
        *open = false;
        core.with(|s| s.again(Duration::ZERO));
    }
}

fn sheet(core: &Core, own: Id, title: &str, draw: Draw<'_>) -> bool {
    let window = core.with(|s| s.window());
    let pal = palette::current();
    let brush = Brush::new(core, window);
    let mut behind = Pane::new(core, id(own, "behind"), Flow::down(window), true);
    let outside = beside(&mut behind, window);

    // As tall as its body was the last time, within the window.
    let body_id = id(own, "body");
    let width = (window.width - 2.0 * MARGIN).clamp(120.0, WIDEST);
    let most = (window.height - 2.0 * MARGIN - HEADER - 2.0 - GAP.1).max(40.0);
    let known = core.with(|s| s.measured(body_id).map(|sizes| sizes[1]));
    let wanted = known.unwrap_or(0.0);
    let rect = Rect {
        x: window.center().x - width / 2.0,
        y: MARGIN,
        width,
        height: HEADER + 2.0 + GAP.1 + wanted.min(most),
    };
    let radius = Radius::Overlay.pt();
    brush.fill(rect, radius, pal.panel);
    brush.outline(rect, radius, 1.0, pal.edge);

    let mut frame = Pane::new(core, id(own, "frame"), Flow::down(rect), true);
    let (ground, _) = frame.sense(rect, Kind::Ground, title, false);
    waits(&frame, ground);
    let bar = Rect {
        height: HEADER,
        ..rect.inset(1.0)
    };
    let at = Point::new(bar.x + INSET, bar.center().y);
    brush.text(at, START, Token::CardTitle, title, pal.fg);
    let closed = core.inside(ground, || close(&mut frame, bar));
    let under = Point::new(bar.x, bar.bottom() + 0.5);
    let end = Point::new(bar.right(), under.y);
    brush.line(under, end, 1.0, pal.edge);

    let room = Rect {
        y: bar.bottom() + GAP.1,
        height: rect.bottom() - 1.0 - bar.bottom() - GAP.1,
        ..bar
    };
    let mut body = Pane::new(core, body_id, Flow::down(room), true);
    let bar = Ways::down(Bar::Full);
    let mut all = |pane: &mut Pane<'_>| {
        let all = pane.flow.room;
        let inside = Rect {
            x: all.x + INSET,
            y: all.y + INSET,
            width: (all.width - 2.0 * INSET).max(0.0),
            ..all
        };
        let pad = (INSET, INSET);
        let used = pane.padded(pane.id, pad, Flow::down(inside), &mut |parts| draw(parts));
        pane.flow.place(all.width, used.used().1 + 2.0 * INSET);
    };
    core.inside(ground, || {
        scroll::show(&mut body, body_id, room, bar, &mut all);
    });
    let esc = core.with(|s| s.take_key(&Shortcut::Plain, Key::Escape));
    closed || esc || outside
}

/// The page around a sheet or a dialog. A press there puts it away, which who
/// hears the page can ask for by name.
fn beside(pane: &mut Pane<'_>, window: Rect) -> bool {
    // The ground keeps the keyboard here, and the button is one of its stops.
    pane.sense(window, Kind::Ground, "", false);
    let (_, response) = pane.sense(window, Kind::Button, "Dismiss", false);
    let brush = pane.brush();
    brush.fill(window, 0.0, palette::modal_scrim());
    focus_ring(&brush, window, 0.0, &response);
    response.activated()
}

/// Says of the ground of a sheet that the page waits on it.
pub fn waits(pane: &Pane<'_>, ground: Id) {
    pane.tell(ground, |said| {
        said.role = Some(Role::Dialog);
        said.modal = true;
    });
}

/// A card in the middle of the page that it waits on. Answers whether the
/// person pressed Escape or beside it.
pub fn dialog(core: &Core, key: &str, name: Option<&str>, width: f32, draw: Draw<'_>) -> bool {
    let own = id(0, ("dialog", key));
    let layer = core.with(|s| {
        s.sheets += 1;
        layer::SHEET + s.sheets - 1
    });
    core.on_layer(layer, || {
        let window = core.with(|s| s.window());
        let brush = Brush::new(core, window);
        let mut pane = Pane::new(core, own, Flow::down(window), true);
        let outside = beside(&mut pane, window);
        let known = core.with(|s| s.measured(own).map(|sizes| sizes[0]));
        let width = width.min(window.width - 2.0 * MARGIN);
        let rect = Rect::centered(window.center(), width, known.unwrap_or(0.0));
        let (ground, _) = pane.sense(rect, Kind::Ground, name.unwrap_or_default(), false);
        waits(&pane, ground);
        let pal = palette::current();
        let radius = Radius::Overlay.pt();
        brush.fill(rect, radius, pal.panel);
        brush.outline(rect, radius, 1.0, pal.edge);
        let room = Rect {
            height: f32::INFINITY,
            ..rect.inset(INSET)
        };
        let inner = || pane.inner(id(own, "content"), Flow::down(room), draw);
        let begins = |words| core.with(|s| std::mem::replace(&mut s.first_words, words));
        let outer = begins(FirstWords::Awaited);
        let used = core.inside(ground, inner).used();
        let heading = begins(outer).heading();
        if let Some(heading) = heading.filter(|_| name.is_none()) {
            core.with(|s| s.call(ground, &heading));
        }
        core.with(|s| s.measure(own, vec![used.1 + 2.0 * INSET]));
        outside || core.with(|s| s.take_key(&Shortcut::Plain, Key::Escape))
    })
}

fn close(frame: &mut Pane<'_>, bar: Rect) -> bool {
    let middle = Point::new(bar.right() - 8.0 - CLOSE / 2.0, bar.center().y);
    let rect = Rect::centered(middle, CLOSE, CLOSE);
    let (id, response) = frame.sense(rect, Kind::Button, "Close", false);
    let over = response.hover.is_some();
    let t = frame.core.with(|s| s.warmth(id, over));
    let pal = palette::current();
    let brush = frame.brush();
    let radius = Radius::Surface.pt();
    brush.fill(rect, radius, pal.well.gamma_multiply(t));
    focus_ring(&brush, rect, radius, &response);
    icons::draw(&brush, rect.inset(8.0), Icon::Close, pal.fg);
    response.activated()
}
