//! The mark a title bar starts with: the app's picture, and what a press on it
//! opens. That is a panel of the app's own, the apps it offers, or else the
//! windows open on the desktop.
use super::brush::{Brush, START};
use super::controls::{focus_ring, say, warmth};
use super::core::{id, layer, Core, Id, Kind};
use super::flow::Flow;
use super::icons;
use super::menu;
use super::pane::Pane;
use super::scroll::{self, Bar, Ways};
use super::switcher::{Offer, Switcher};
use crate::app::hosted::{App, Ui};
use crate::design::geometry::Radius;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};
use std::time::Duration;

const LIST: f32 = 240.0;
const ROW: f32 = 36.0;
/// How far in the content of an app's own panel is.
const INSET: f32 = 16.0;
const CORNER: f32 = 8.0;

#[derive(Default)]
pub struct Mark {
    open: bool,
    desktop: Switcher,
}

impl Mark {
    pub fn close(&mut self) {
        self.open = false;
    }

    /// Draws the mark in `place`, a square on the title bar that `pane` is, and
    /// what it opened under the bar.
    pub fn show(&mut self, pane: &mut Pane<'_>, place: Rect, app: &mut impl App, app_id: &str) {
        let core = pane.core;
        let bar = pane.flow.room;
        let panel = app.mark_panel();
        let name = panel.as_ref().map_or("Switch app", |(_, name)| name);
        let hit = place.inset(-8.0);
        let (own, response) = pane.sense(hit, Kind::Button, name, false);
        if response.activated() {
            self.open = !self.open;
            if self.open && panel.is_none() && app.applications().is_none() {
                self.desktop.look(&core.waker);
            }
            core.with(|s| s.again(Duration::ZERO));
        }
        pane.tell(own, |said| said.open = Some(self.open));
        let t = warmth(pane, own, &response);
        let pal = palette::current();
        let brush = pane.brush();
        let radius = Radius::Inset.pt();
        if self.open {
            // One surface with what hangs from it.
            let attached = Rect {
                height: bar.bottom() - hit.y,
                ..hit
            };
            brush.fill(attached, radius, pal.well);
            let foot = Rect {
                y: attached.center().y,
                height: attached.bottom() - attached.center().y,
                ..attached
            };
            brush.fill(foot, 0.0, pal.well);
        } else {
            say(pane, hit, &response, name);
            brush.fill(hit, radius, pal.accent_soft.gamma_multiply(t));
        }
        focus_ring(&brush, hit, radius, &response);
        match (app.draw_mark(), app.mark()) {
            (Some(paint), _) => paint(&mut brush.within(place), place),
            (None, Some(icon)) => icons::draw(&brush, place, icon, pal.accent),
            (None, None) => icons::mark(&brush, place, pal.accent, pal.panel),
        }
        if !self.open {
            return;
        }
        let corner = Point::new(hit.x, bar.bottom());
        let done = core.on_layer(layer::MENU, || match panel {
            Some((width, _)) => hung(core, own, corner, width, app),
            None => self.list(core, own, corner, app, app_id),
        });
        if done {
            self.open = false;
            core.with(|s| s.again(Duration::ZERO));
        }
    }

    /// The apps to go to. Answers whether the list is done with.
    fn list(
        &mut self,
        core: &Core,
        own: Id,
        corner: Point,
        app: &mut impl App,
        app_id: &str,
    ) -> bool {
        let offered = app.applications().map(|offered| {
            let offer = offered.iter().map(|app| Offer {
                id: app.id,
                label: app.label.to_owned(),
                title: String::new(),
                icon: app.icon,
                picture: None,
                current: app.current,
            });
            offer.collect::<Vec<_>>()
        });
        let theirs = offered.is_some();
        if !theirs {
            self.desktop.poll(app_id);
        }
        let status = self.desktop.status.filter(|_| !theirs);
        let offers = offered.as_ref().unwrap_or(&self.desktop.offers);

        let window = core.with(|s| s.window());
        let line = f32::from(u8::from(status.is_some())) * ROW;
        let most = (window.height - corner.y - CORNER).max(ROW);
        let rect = Rect {
            x: corner.x,
            y: corner.y,
            width: LIST,
            height: (line + offers.len() as f32 * ROW).min(most),
        };
        let away = surface(core, own, "", rect);
        if let Some(status) = status {
            let at = Point::new(rect.x + 10.0, rect.y + ROW / 2.0);
            let ink = palette::current().fg_dim;
            Brush::new(core, rect).text(at, START, Token::Body, status, ink);
        }
        let room = Rect {
            y: rect.y + line,
            height: (rect.height - line).max(0.0),
            ..rect
        };
        let mut chosen = None;
        let mut pane = Pane::new(core, id(own, "list"), Flow::down(room), true);
        let list = id(own, "apps");
        scroll::show(&mut pane, list, room, Ways::down(Bar::Plain), &mut |pane| {
            pane.flow.gap = (0.0, 0.0);
            for offer in offers {
                if row(pane, id(list, offer.id), offer) {
                    chosen = Some(offer.id);
                }
            }
        });
        if let Some(id) = chosen {
            if theirs {
                app.on_application(id);
            } else {
                self.desktop.go(id, &core.waker);
            }
        }
        menu::walk(core) || away || chosen.is_some()
    }
}

/// The ground of what hangs from the mark. Answers whether a press beside it
/// puts it away; one on the title bar is for what it is on.
fn surface(core: &Core, own: Id, name: &str, rect: Rect) -> bool {
    let window = core.with(|s| s.window());
    let page = Rect {
        y: rect.y,
        height: (window.height - rect.y).max(0.0),
        ..window
    };
    let mut pane = Pane::new(core, id(own, "ground"), Flow::down(window), true);
    let (_, outside) = pane.sense(page, Kind::Ground, "", false);
    pane.sense(rect, Kind::Ground, name, false);
    let well = palette::current().well;
    let brush = pane.brush();
    brush.fill(rect, CORNER, well);
    let corner = Rect {
        width: CORNER,
        height: CORNER.min(rect.height),
        ..rect
    };
    brush.fill(corner, 0.0, well);
    outside.held.is_some() || outside.activated()
}

/// The app's own panel. Answers whether it is done with.
fn hung(core: &Core, own: Id, corner: Point, width: f32, app: &mut impl App) -> bool {
    let body = id(own, "panel");
    let known = core.with(|s| s.measured(body).map(|sizes| sizes[0]));
    let rect = Rect {
        x: corner.x,
        y: corner.y,
        width: width + 2.0 * INSET,
        height: known.unwrap_or(0.0) + 2.0 * INSET,
    };
    let away = surface(core, own, "", rect);
    let mut pane = Pane::new(core, body, Flow::down(rect.inset(INSET)), true).clipped(rect);
    let done = app.mark_panel_ui(&mut Ui(&mut pane));
    let height = pane.flow.used().1;
    core.with(|s| s.measure(body, vec![height]));
    menu::walk(core) || away || done
}

fn row(pane: &mut Pane<'_>, own: Id, offer: &Offer) -> bool {
    const ICON: f32 = 22.0;
    let rect = pane.flow.place(LIST, ROW);
    let rect = Rect {
        width: rect.width.min(pane.flow.room.width),
        ..rect
    };
    let response = pane.sense_as(own, rect, Kind::Button, &offer.label, false);
    pane.core.with(|s| s.mark(Some(offer.current)));
    say(pane, rect, &response, &offer.title);
    let pal = palette::current();
    let brush = pane.brush().within(rect);
    if response.hover.is_some() || response.focused {
        brush.fill(rect, 0.0, pal.accent_soft);
    }
    focus_ring(&brush, rect, 3.0, &response);
    let middle = rect.center().y;
    let place = Rect::centered(Point::new(rect.x + 20.0, middle), ICON, ICON);
    match &offer.picture {
        Some(picture) => brush.picture(place, picture.clone(), super::pictures::WHOLE, 0.0),
        None => {
            let ink = palette::application_icon_ink(&offer.label);
            icons::draw(&brush, place, offer.icon, ink);
        }
    }
    let ink = if offer.current { pal.accent } else { pal.fg };
    if offer.current {
        brush.disc(Point::new(rect.right() - 10.0, middle), 3.0, ink);
    }
    let room = (rect.width - 64.0).max(0.0);
    let (words, _) = brush.shortened(Token::Body.into(), &offer.label, room, 1);
    let top = middle - words.height / 2.0;
    brush.put(&words, Point::new(rect.x + 40.0, top), ink);
    response.activated()
}
