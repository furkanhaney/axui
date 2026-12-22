//! A sheet over the page: a title with a Close button, and a body. Esc, the
//! button and a press outside all close it, and Tab stays inside.
use super::brush::{Brush, START};
use super::controls::focus_ring;
use super::core::{id, layer, Core, Id, Kind};
use super::flow::Flow;
use super::icons;
use super::pane::Pane;
use super::unbuilt::unbuilt;
use crate::app::hosted::backend::Draw;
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
    let (_, outside) = behind.sense(window, Kind::Ground, "", false);
    brush.fill(window, 0.0, palette::modal_scrim());

    // As tall as its body was the last time, within the window.
    let body_id = id(own, "body");
    let width = (window.width - 2.0 * MARGIN).clamp(120.0, WIDEST);
    let most = (window.height - 2.0 * MARGIN - HEADER - 2.0).max(40.0);
    let known = core.with(|s| s.measured(body_id).map(|sizes| sizes[0]));
    let wanted = known.unwrap_or(0.0);
    let rect = Rect {
        x: window.center().x - width / 2.0,
        y: MARGIN,
        width,
        height: HEADER + 2.0 + wanted.min(most),
    };
    let radius = Radius::Overlay.pt();
    brush.fill(rect, radius, pal.panel);
    brush.outline(rect, radius, 1.0, pal.edge);

    let mut frame = Pane::new(core, id(own, "frame"), Flow::down(rect), true);
    frame.sense(rect, Kind::Ground, title, false);
    let bar = Rect {
        height: HEADER,
        ..rect.inset(1.0)
    };
    let at = Point::new(bar.x + INSET, bar.center().y);
    brush.text(at, START, Token::CardTitle, title, pal.fg);
    let closed = close(&mut frame, bar);
    let under = Point::new(bar.x, bar.bottom() - 0.5);
    let end = Point::new(bar.right(), under.y);
    brush.line(under, end, 1.0, pal.edge);

    let room = Rect {
        y: bar.bottom(),
        height: rect.bottom() - 1.0 - bar.bottom(),
        ..bar
    };
    let mut flow_room = room.inset(INSET);
    flow_room.y = room.y + INSET;
    flow_room.height = most - 2.0 * INSET;
    let mut body = Pane::new(core, body_id, Flow::down(flow_room), true).clipped(room);
    draw(&mut body);
    let tall = body.flow.used().1 + 2.0 * INSET;
    core.with(|s| s.measure(body_id, vec![tall]));
    if wanted > most {
        let foot = Rect {
            y: room.bottom() - 26.0,
            height: 26.0,
            ..room
        };
        unbuilt(&brush, foot, "a sheet that scrolls");
    }
    let esc = core.with(|s| s.take_key(&Shortcut::Plain, Key::Escape));
    closed || esc || outside.click.is_some()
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
