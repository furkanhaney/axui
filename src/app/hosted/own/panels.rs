//! The parts a window is divided into. Each takes its strip from what the
//! ones before it left; the body gets the rest.
use super::brush::{overlap, Brush};
use super::core::{id, layer, Core, Id, Kind};
use super::flow::{Flow, Way};
use super::pane::Pane;
use super::said::Role;
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::backend::{Draw, Panel, Parts as _};
use crate::app::hosted::{Cursor, Edge, Place, Strip, Wall};
use crate::components::page::MARGIN;
use crate::components::BAND_CONTROL_H;
use crate::design::geometry::Pad;
use crate::design::palette::{self, Color};
use crate::surface::{Point, Rect};

const PANEL: (f32, f32) = (Pad::Panel.pt() as f32, Pad::Panel.pt() as f32);
const BAND: (f32, f32) = (Pad::Panel.pt() as f32, Pad::Snug.pt() as f32);
const ACTIONS: (f32, f32) = (16.0, 10.0);
/// Where the search of a row of actions ends, and how much follows it.
pub const SEARCHED: &str = "searched";

/// `rect` without `pad` at its sides, and above and below.
fn within(rect: Rect, pad: (f32, f32)) -> Rect {
    Rect {
        x: rect.x + pad.0,
        y: rect.y + pad.1,
        width: (rect.width - 2.0 * pad.0).max(0.0),
        height: (rect.height - 2.0 * pad.1).max(0.0),
    }
}

/// The width a floating part breaks its words to.
const FLOATING_WIDTH: f32 = 600.0;

impl Core {
    /// Takes a strip `size` wide or tall from the part of the window that is
    /// left.
    pub fn take(&self, wall: Wall, size: f32) -> Rect {
        self.with(|s| {
            let free = &mut s.free;
            let mut strip = *free;
            match wall {
                Wall::Top | Wall::Bottom => {
                    strip.height = size.min(free.height);
                    free.height -= strip.height;
                }
                Wall::Left | Wall::Right => {
                    strip.width = size.min(free.width);
                    free.width -= strip.width;
                }
            }
            match wall {
                Wall::Top => free.y += strip.height,
                Wall::Left => free.x += strip.width,
                Wall::Bottom => strip.y = free.bottom(),
                Wall::Right => strip.x = free.right(),
            }
            strip
        })
    }

    /// A strip as tall as its content was the last time, on `ground`.
    fn band(&self, own: Id, wall: Wall, ground: Color, pad: (f32, f32), draw: Draw<'_>) {
        let known = self.with(|s| s.measured(own).map(|sizes| sizes[0]));
        let rect = self.take(wall, known.unwrap_or(0.0));
        self.fill(rect, ground);
        let flow = Flow::down(within(rect, pad));
        let mut pane = Pane::new(self, own, flow, true).clipped(rect);
        draw(&mut pane);
        self.rule(rect, wall);
        let height = pane.flow.used().1 + 2.0 * pad.1;
        self.with(|s| s.measure(own, vec![height]));
        self.leave(wall, height - rect.height);
    }

    /// Takes as much more of the page as a strip turned out to need. An app
    /// may keep the size its page had the first time it was described.
    fn leave(&self, wall: Wall, more: f32) {
        self.take(wall, more.max(0.0));
    }

    /// The page's actions: one row, whose parts say how far apart they are.
    pub fn actions(&self, own: Id, draw: Draw<'_>) {
        let known = self.with(|s| s.measured(own).map(|sizes| sizes[0]));
        let one = BAND_CONTROL_H + 2.0 * ACTIONS.1;
        let rect = self.take(Wall::Top, known.unwrap_or(one));
        self.fill(rect, palette::current().bg);
        let flow = Flow::new(within(rect, ACTIONS), Way::Across, false, &[BAND_CONTROL_H]);
        let mut pane = Pane::new(self, own, flow, true).clipped(rect);
        draw(&mut pane);
        self.rule(rect, Wall::Top);
        let (across, down) = pane.flow.used();
        let height = down.max(BAND_CONTROL_H) + 2.0 * ACTIONS.1;
        self.with(|s| {
            s.measure(own, vec![height]);
            // The room the search left them, for the next time.
            if let Some(end) = s.kept.remove(&id(own, SEARCHED)) {
                let after = (rect.x + ACTIONS.0 + across - end).max(0.0);
                s.measure(id(own, SEARCHED), vec![after]);
            }
        });
        self.leave(Wall::Top, height - rect.height);
    }

    /// Fills a strip and draws the line between it and the page.
    pub fn ground(&self, rect: Rect, wall: Wall, ground: Color) {
        self.fill(rect, ground);
        self.rule(rect, wall);
    }
    fn fill(&self, rect: Rect, ground: Color) {
        Brush::new(self, rect).fill(rect, 0.0, ground);
    }
    /// The line between a strip and the page. It goes over the content, which
    /// may have painted the strip a ground of its own.
    fn rule(&self, rect: Rect, wall: Wall) {
        let (left, right) = (rect.x, rect.right());
        let (top, bottom) = (rect.y, rect.bottom());
        let (from, to) = match wall {
            Wall::Top => ((left, bottom - 0.5), (right, bottom - 0.5)),
            Wall::Bottom => ((left, top + 0.5), (right, top + 0.5)),
            Wall::Left => ((right - 0.5, top), (right - 0.5, bottom)),
            Wall::Right => ((left + 0.5, top), (left + 0.5, bottom)),
        };
        let at = |(x, y)| Point::new(x, y);
        let brush = Brush::new(self, rect);
        brush.line(at(from), at(to), 1.0, palette::current().edge);
    }

    /// A panel down a side whose content does not scroll.
    fn side(&self, own: Id, wall: Wall, width: f32, pad: (f32, f32), draw: Draw<'_>) {
        let rect = self.take(wall, width);
        self.fill(rect, palette::current().panel);
        let flow = Flow::down(within(rect, pad));
        self.group(own, Role::Pane, "", rect, || {
            draw(&mut Pane::new(self, own, flow, true).clipped(rect));
        });
        self.rule(rect, wall);
    }

    /// Places to go, on a well at the left.
    fn nav(&self, own: Id, width: f32, draw: Draw<'_>) {
        let rect = self.take(Wall::Left, width);
        self.fill(rect, palette::current().well);
        let pad = |pad: Pad| f32::from(pad.pt());
        let (left, top) = (pad(Pad::Dialog), pad(Pad::Snug));
        let room = Rect {
            x: rect.x + left,
            y: rect.y + top,
            width: (rect.width - left - pad(Pad::Card)).max(0.0),
            height: (rect.height - top - pad(Pad::Dialog)).max(0.0),
        };
        self.group(own, Role::Pane, "", rect, || {
            draw(&mut Pane::new(self, own, Flow::down(room), true).clipped(rect));
        });
        self.rule(rect, Wall::Left);
    }

    /// A panel down a side that scrolls and whose edge can be dragged.
    fn drawer(&self, own: Id, wall: Wall, width: f32, (least, most): (f32, f32), draw: Draw<'_>) {
        let kept = self.with(|s| s.panels.get(&own).copied());
        let width = kept.unwrap_or(width).clamp(least, most.max(least));
        let rect = self.take(wall, width);
        let pal = palette::current();
        let ground = if wall == Wall::Left {
            pal.well
        } else {
            pal.panel
        };
        self.fill(rect, ground);
        self.group(own, Role::Pane, "", rect, || {
            self.column(own, rect, None, true, draw);
        });
        self.rule(rect, wall);
        self.edge(own, rect, wall, (least, most));
    }

    /// A panel under the page, as tall as the person dragged it.
    fn foot(&self, own: Id, height: f32, (least, most): (f32, f32), draw: Draw<'_>) {
        let kept = self.with(|s| s.panels.get(&own).copied());
        let height = kept.unwrap_or(height).clamp(least, most.max(least));
        let rect = self.take(Wall::Bottom, height);
        self.fill(rect, palette::current().panel);
        let flow = Flow::down(within(rect, PANEL));
        draw(&mut Pane::new(self, own, flow, true).clipped(rect));
        self.rule(rect, Wall::Bottom);
        self.edge(own, rect, Wall::Bottom, (least, most));
    }

    /// The edge of a panel that can be dragged between two sizes. It keeps the
    /// one it was dragged to.
    fn edge(&self, own: Id, rect: Rect, wall: Wall, (least, most): (f32, f32)) {
        const HALF: f32 = 3.0;
        if least >= most {
            return;
        }
        let down = matches!(wall, Wall::Top | Wall::Bottom);
        let far = matches!(wall, Wall::Left | Wall::Top);
        let grab = if down {
            Rect {
                y: if far { rect.bottom() } else { rect.y } - HALF,
                height: 2.0 * HALF,
                ..rect
            }
        } else {
            Rect {
                x: if far { rect.right() } else { rect.x } - HALF,
                width: 2.0 * HALF,
                ..rect
            }
        };
        if let Some(wanted) = self.pull(own, rect, wall, grab) {
            let wanted = wanted.clamp(least, most);
            let size = if down { rect.height } else { rect.width };
            self.with(|s| {
                s.panels.insert(own, wanted);
                s.out.unsettled |= wanted != size;
            });
        }
    }

    /// The size the person is pulling a strip to by `grab`, a part at its edge.
    fn pull(&self, own: Id, rect: Rect, wall: Wall, grab: Rect) -> Option<f32> {
        let down = matches!(wall, Wall::Top | Wall::Bottom);
        let window = self.with(|s| s.window());
        let mut pane = Pane::new(self, id(own, "edge"), Flow::down(window), true);
        let (edge, response) = pane.sense(grab, Kind::Label, "Resize panel", false);
        pane.tell(edge, |said| said.role = Some(Role::Splitter));
        if response.hover.is_some() || response.drag.is_some() {
            let cursor = if down {
                Cursor::ResizeDown
            } else {
                Cursor::ResizeAcross
            };
            pane.show_cursor(grab, cursor);
        }
        let Some(at) = response.drag else {
            self.with(|s| s.kept.remove(&edge));
            return None;
        };
        let (reach, size) = match wall {
            Wall::Left => (at.x - rect.x, rect.width),
            Wall::Right => (rect.right() - at.x, rect.width),
            Wall::Top => (at.y - rect.y, rect.height),
            Wall::Bottom => (rect.bottom() - at.y, rect.height),
        };
        // The edge was seldom taken exactly where it is.
        let off = self.with(|s| *s.kept.entry(edge).or_insert(size - reach));
        Some((reach + off).max(0.0))
    }

    /// A strip whose size is the app's.
    pub fn pulled(&self, own: Id, strip: Strip, draw: Draw<'_>) -> Option<f32> {
        let wall = strip.wall;
        let rect = self.take(wall, strip.size.max(0.0));
        self.fill(rect, super::colors::of(strip.ground));
        self.group(own, Role::Pane, "", rect, || {
            draw(&mut Pane::new(self, own, Flow::down(rect), true).clipped(rect));
        });
        if strip.ruled {
            self.rule(rect, wall);
        }
        let grab = strip.grab(rect);
        // Over the page, which may have a part right beside a narrow strip.
        self.on_layer(layer::FLOATING, || self.pull(own, rect, wall, grab))
    }

    /// A page's scrolling column, in from the edges, with the bar at the far
    /// right.
    fn column(&self, own: Id, rect: Rect, widest: Option<f32>, enabled: bool, draw: Draw<'_>) {
        let mut pane = Pane::new(self, own, Flow::down(rect), enabled);
        let bar = Ways::down(Bar::Full);
        scroll::show(&mut pane, id(own, "scroll"), rect, bar, &mut |pane| {
            let full = pane.flow.room.width;
            let room = Rect {
                x: pane.flow.room.x + MARGIN,
                y: pane.flow.room.y + MARGIN,
                width: (full - 2.0 * MARGIN).clamp(0.0, widest.unwrap_or(f32::INFINITY)),
                ..pane.flow.room
            };
            let pad = (MARGIN, MARGIN);
            let used = pane.padded(pane.id, pad, Flow::down(room), &mut |parts| draw(parts));
            pane.flow.place(full, used.used().1 + 2.0 * MARGIN);
        });
    }

    /// A part over the page, as large as its content and inside `page`.
    pub fn floating(
        &self,
        own: Id,
        layer: u8,
        page: Rect,
        place: Place,
        draw: &mut dyn FnMut(&mut Pane<'_>),
    ) {
        let window = self.with(|s| s.window());
        let known = self.with(|s| s.measured(own).map(|m| (m[0], m[1])));
        let (width, height) = known.unwrap_or((0.0, 0.0));
        let (x, y) = match place {
            Place::BottomRight(x, y) => (page.right() - x - width, page.bottom() - y - height),
            Place::BottomLeft(x, y) => (page.x + x, page.bottom() - y - height),
            Place::TopLeft(x, y) => (page.x + x, page.y + y),
            Place::TopRight(x, y) => (page.right() - x - width, page.y + y),
            Place::Centred(p) => (p.x - width / 2.0, p.y - height / 2.0),
        };
        let rect = Rect {
            x: x.min(page.right() - width).max(page.x),
            y: y.min(page.bottom() - height).max(page.y),
            width,
            height,
        };
        self.on_layer(layer, || {
            let room = Rect {
                width: window.width.min(FLOATING_WIDTH),
                height: window.height,
                ..rect
            };
            let mut pane = Pane::new(self, own, Flow::down(room), true).clipped(window);
            // What is under it does not hear the pointer. It is no ground, as
            // the page does not wait on it and Tab may leave it.
            let seen = overlap(rect, window);
            pane.sense_as(own, seen, Kind::Label, "", false);
            self.inside(own, || draw(&mut pane));
            let (width, height) = pane.flow.used();
            self.with(|s| s.measure(own, vec![width, height]));
        });
    }

    /// A floating part whose rules, and what stands at the far end of its
    /// rows, go no further than the widest of the rest. For that it is laid
    /// out once without them, and again when its height changes.
    fn fitted(&self, own: Id, page: Rect, place: Place, draw: Draw<'_>) {
        let (sized, height) = (id(own, "width"), id(own, "height"));
        let width = self.with(|s| s.measured(sized).map(|m| m[0]));
        self.with(|s| s.sizing = width.is_none());
        self.floating(own, layer::FLOATING, page, place, &mut |pane| {
            if let Some(width) = width {
                pane.flow.room.width = width;
            }
            draw(pane);
        });
        self.with(|s| {
            s.sizing = false;
            let now = s.measured(own).map_or((0.0, 0.0), |m| (m[0], m[1]));
            s.measure(sized, vec![now.0]);
            if width.is_none() {
                s.kept.remove(&height);
            } else if s.kept.insert(height, now.1).is_some_and(|was| was != now.1) {
                s.forget(sized);
            }
        });
    }

    pub fn divide(&self, panel: Panel<'_>, draw: Draw<'_>) {
        let pal = palette::current();
        match panel {
            Panel::Band { id: name, edge } => {
                let wall = match edge {
                    Edge::Top => Wall::Top,
                    Edge::Bottom => Wall::Bottom,
                };
                let ground = palette::gray_tier(pal, 0x0f);
                self.band(id(0, ("band", name)), wall, ground, BAND, draw);
            }
            Panel::Actions { id: name } => self.actions(id(0, ("actions", name)), draw),
            Panel::Bottom { id: name, height } => {
                let own = id(0, ("bottom", name));
                match height {
                    None => self.band(own, Wall::Bottom, pal.panel, PANEL, draw),
                    Some((height, between)) => self.foot(own, height, between, draw),
                }
            }
            Panel::Side { id: name, width } => {
                self.side(id(0, ("side", name)), Wall::Right, width, PANEL, draw);
            }
            Panel::Rail { id: name, width } => {
                let pad = (f32::from(Pad::Tight.pt()), f32::from(Pad::Snug.pt()));
                self.side(id(0, ("rail", name)), Wall::Left, width, pad, draw);
            }
            Panel::Nav { id: name, width } => {
                self.nav(id(0, ("nav", name)), width, draw);
            }
            Panel::List {
                id: name,
                width,
                between,
            } => self.drawer(id(0, ("list", name)), Wall::Left, width, between, draw),
            Panel::Detail {
                id: name,
                width,
                between,
            } => self.drawer(id(0, ("detail", name)), Wall::Right, width, between, draw),
            Panel::Body { disabled } => {
                let rect = self.with(|s| s.free);
                Brush::new(self, rect).fill(rect, 0.0, pal.bg);
                let flow = Flow::down(rect);
                draw(&mut Pane::new(self, id(0, "body"), flow, !disabled));
            }
            Panel::Scroll {
                id: name,
                width,
                disabled,
            } => {
                let rect = self.with(|s| s.free);
                Brush::new(self, rect).fill(rect, 0.0, pal.bg);
                self.column(id(0, ("scroll", name)), rect, width, !disabled, draw);
            }
            Panel::Explorer(tree) => {
                super::explorer::in_its_place(self, tree, &mut |pane| draw(pane));
            }
            Panel::Floating { id: name, place } => {
                let own = id(0, ("floating", name));
                let page = self.with(|s| s.free);
                self.fitted(own, page, place, draw);
            }
        }
    }
}
