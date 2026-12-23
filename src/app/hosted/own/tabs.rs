//! The documents that are open, on a rail over the page: chosen, closed and
//! dragged to another place, to the look of `components::tabs`.
use super::brush::{MIDDLE, START};
use super::controls::{focus_ring, say, warmth};
use super::core::{id, Core, Id, Kind, ShownAt};
use super::flow::{Flow, Way};
use super::icons;
use super::menu;
use super::pane::Pane;
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::OpenTab;
use crate::app::hosted::Wall;
use crate::components::tabs::{
    tab_menu_items, HorizontalTab, HorizontalTabAction, TabCommand, TabMenu, TabRailResponse,
    CLOSE_SLOT, DIRTY_SLOT, HORIZONTAL_TAB_RAIL_HEIGHT as HEIGHT, MARK_SIZE, MARK_SLOT,
    TAB_MAX_WIDTH, TAB_MIN_WIDTH, TAB_PAD, TOP_ACCENT,
};
use crate::design::file_icons::FileMark;
use crate::design::icons::{no_icons, Icon};
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};

pub fn show(
    core: &Core,
    name: &str,
    tabs: &[OpenTab<'_>],
    add: Option<&str>,
    menu: TabMenu,
) -> TabRailResponse {
    let rail = core.take(Wall::Top, HEIGHT);
    core.ground(rail, Wall::Top, palette::current().panel);
    along(core, id(0, ("tabs", name)), rail, tabs, add, menu)
}

/// The tabs in a strip that is there already.
pub fn along(
    core: &Core,
    own: Id,
    rail: Rect,
    tabs: &[OpenTab<'_>],
    add: Option<&str>,
    menu: TabMenu,
) -> TabRailResponse {
    let mut pane = Pane::new(core, own, Flow::down(rail), true);
    let room = Rect {
        width: (rail.width - if add.is_some() { HEIGHT } else { 0.0 }).max(0.0),
        ..rail
    };
    let ways = Ways {
        across: true,
        down: false,
        bar: Bar::Floating,
        sticks: false,
    };
    let list = id(own, "all");
    let mut answer = TabRailResponse::default();
    let (wide, _) = scroll::show(&mut pane, list, room, ways, &mut |pane| {
        let at = pane.flow.room;
        let flow = Flow::new(at, Way::Across, false, &[HEIGHT]).spaced((0.0, 0.0));
        let mut row = Pane::new(core, id(own, "row"), flow, true).clipped(pane.clip);
        let mut rail = Rail {
            pane: &mut row,
            own,
            tabs,
            menu,
            answer: &mut answer,
        };
        let places = rail.draw();
        rail.reorder(&places);
        let (width, _) = row.flow.used();
        pane.flow.place(width, HEIGHT);
    });
    if let Some(add) = add {
        // Right after the last tab, or at the end once they need more room.
        let slot = Rect {
            x: (rail.x + wide).min(rail.right() - HEIGHT),
            width: HEIGHT,
            ..rail
        };
        if plus(&pane, id(own, "add"), slot, add) && answer.action.is_none() {
            answer.action = Some(HorizontalTabAction::Add);
        }
    }
    answer
}

/// The button that opens another.
fn plus(pane: &Pane<'_>, own: Id, slot: Rect, name: &str) -> bool {
    const ICON: f32 = 16.0;
    let response = pane.sense_as(own, slot, Kind::Button, name, false);
    let t = warmth(pane, own, &response);
    say(pane, slot, &response, name);
    let pal = palette::current();
    let brush = pane.brush();
    let button = slot.inset(6.0);
    let round = button.height / 2.0;
    brush.fill(button, round, pal.well.gamma_multiply(t));
    let hot = response.hover.is_some() || response.focused;
    let ink = if hot { pal.fg } else { pal.fg_dim };
    let place = Rect::centered(slot.center(), ICON, ICON);
    icons::draw(&brush, place, Icon::Plus, ink);
    focus_ring(&brush, slot, round, &response);
    response.activated()
}

struct Rail<'r, 'a> {
    pane: &'r mut Pane<'a>,
    own: Id,
    tabs: &'r [OpenTab<'r>],
    menu: TabMenu,
    answer: &'r mut TabRailResponse,
}

impl Rail<'_, '_> {
    /// Draws them all and answers where each is.
    fn draw(&mut self) -> Vec<Rect> {
        (0..self.tabs.len()).map(|index| self.tab(index)).collect()
    }

    fn tab(&mut self, index: usize) -> Rect {
        let core = self.pane.core;
        let tab = self.tabs[index];
        let own = id(self.own, index);
        let brush = self.pane.brush();
        let label = brush.lay_out(Token::Control.into(), tab.label, None);
        let fixed = 2.0 * TAB_PAD
            + if tab.mark.is_some() { MARK_SLOT } else { 0.0 }
            + if tab.dirty { DIRTY_SLOT } else { 0.0 }
            + CLOSE_SLOT;
        let width = (label.width + fixed).clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
        let rect = self.pane.flow.place(width, HEIGHT);
        let name = if tab.dirty {
            format!("{}, modified", tab.label)
        } else {
            tab.label.to_owned()
        };
        let response = self.pane.sense_as(own, rect, Kind::Button, &name, false);
        core.with(|s| {
            s.mark(Some(tab.selected));
            s.say(own, |said| said.menu = true);
            // One that was just chosen comes into sight.
            let now = f32::from(u8::from(tab.selected));
            if s.kept.insert(own, now) != Some(now) && tab.selected {
                (s.reveal, s.shown_at) = (Some(rect), ShownAt::Middle);
            }
        });
        let t = warmth(self.pane, own, &response);
        let pal = palette::current();
        if tab.selected {
            brush.fill(rect, 0.0, pal.bg);
            let top = Rect {
                height: TOP_ACCENT,
                ..rect
            };
            brush.fill(top, 0.0, pal.accent);
            for x in [rect.x, rect.right()] {
                let (from, to) = (Point::new(x, rect.y), Point::new(x, rect.bottom()));
                brush.line(from, to, 1.0, pal.edge);
            }
        } else {
            brush.fill(rect, 0.0, pal.well.gamma_multiply(t));
        }
        focus_ring(&brush, rect, 0.0, &response);

        let middle = rect.center().y;
        let mut x = rect.x + TAB_PAD;
        if let Some(mark) = tab.mark {
            let at = Point::new(x + MARK_SIZE / 2.0, middle);
            let place = Rect::centered(at, MARK_SIZE, MARK_SIZE);
            match mark.mark {
                // Letters are as large as the name here, larger than in a tree.
                FileMark::Badge(_) if no_icons() => {}
                FileMark::Badge(badge) => {
                    brush.text(at, MIDDLE, Token::Control, badge, mark.color(pal));
                }
                FileMark::Icon(icon) => icons::draw(&brush, place, icon, mark.color(pal)),
            }
            x += MARK_SLOT;
        }
        if tab.dirty {
            brush.disc(Point::new(x + 3.0, middle), 3.0, pal.accent);
            x += DIRTY_SLOT;
        }
        let room = (rect.right() - x - TAB_PAD - CLOSE_SLOT).max(0.0);
        let (words, cut) = brush.shortened(Token::Control.into(), tab.label, room, 1);
        let ink = if tab.selected { pal.fg } else { pal.fg_dim };
        brush.text(
            Point::new(x, middle),
            START,
            Token::Control,
            &words.words,
            ink,
        );
        if cut {
            say(self.pane, rect, &response, tab.label);
        }

        let closed = self.close(own, rect, tab.label);
        self.chosen(index, own, &response);
        let far = core.with(|s| s.went_far());
        let chosen = response.key || response.click.is_some() && !far;
        if self.answer.action.is_none() {
            if closed {
                self.answer.action = Some(HorizontalTabAction::Close(index));
            } else if chosen && !tab.selected {
                self.answer.action = Some(HorizontalTabAction::Select(index));
            }
        }
        if core.with(|s| s.dragged(own)).is_some() {
            let held = id(self.own, "held");
            core.with(|s| s.kept.insert(held, index as f32));
        }
        rect
    }

    /// The cross that closes it.
    fn close(&self, tab: Id, rect: Rect, label: &str) -> bool {
        const SIDE: f32 = 24.0;
        const ICON: f32 = 14.0;
        let own = id(tab, "close");
        let at = Point::new(rect.right() - TAB_PAD - 7.0, rect.center().y);
        let place = Rect::centered(at, SIDE, SIDE);
        let name = format!("Close {label}");
        let response = self.pane.sense_as(own, place, Kind::Button, &name, false);
        let t = warmth(self.pane, own, &response);
        say(self.pane, place, &response, &name);
        let pal = palette::current();
        let brush = self.pane.brush();
        let round = SIDE / 2.0 - 3.0;
        brush.fill(place.inset(3.0), round, pal.accent_soft.gamma_multiply(t));
        let hot = response.hover.is_some() || response.focused;
        let ink = if hot { pal.fg } else { pal.fg_faint };
        icons::draw(&brush, Rect::centered(at, ICON, ICON), Icon::Close, ink);
        focus_ring(&brush, place, round, &response);
        response.activated()
    }

    /// What was chosen in a tab's menu.
    fn chosen(&mut self, index: usize, own: Id, response: &super::core::Response) {
        let core = self.pane.core;
        let open = core.with(|s| s.context.is_some_and(|(on, _)| on == own));
        if !open && response.other_click.is_none() {
            return;
        }
        let rail: Vec<HorizontalTab<'_>> = self
            .tabs
            .iter()
            .map(|tab| HorizontalTab::new(tab.label, tab.selected).dirty(tab.dirty))
            .collect();
        let items = tab_menu_items(index, &rail, self.menu);
        let command = menu::context(core, own, response, &items);
        if let Some(command) = command.and_then(|id| TabCommand::named(&id)) {
            self.answer.command = Some((index, command));
        }
    }

    /// Shows where a dragged tab would go, and says so once it is let go.
    fn reorder(&mut self, places: &[Rect]) {
        let core = self.pane.core;
        let held = id(self.own, "held");
        let Some(from) = core.with(|s| s.kept.get(&held).map(|&index| index as usize)) else {
            return;
        };
        let (down, released, at) = core.with(|s| (s.stroke(), s.released, s.pointer()));
        if down.is_none() {
            core.with(|s| s.kept.remove(&held));
        }
        let clip = self.pane.clip;
        let Some(at) = at.filter(|&at| clip.contains(at)) else {
            return;
        };
        let before = |rect: &Rect| at.x < rect.center().x;
        let slot = places.iter().position(before).unwrap_or(places.len());
        if released {
            let to = if slot > from { slot - 1 } else { slot };
            if to != from {
                self.answer.action = Some(HorizontalTabAction::Reorder { from, to });
            }
        } else if let Some(last) = places.last() {
            let x = places.get(slot).map_or(last.right(), |place| place.x);
            let (from, to) = (
                Point::new(x, last.y + 4.0),
                Point::new(x, last.bottom() - 4.0),
            );
            self.pane
                .brush()
                .line(from, to, 2.0, palette::current().accent);
        }
    }
}
