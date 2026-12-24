//! The rows of a menu: where they stand, how they look and what is done to them.
use super::brush::{Brush, END, START};
use super::controls::{focus_ring, refuse, say};
use super::core::{id, layer, Core, Id, Kind, Response};
use super::flow::Flow;
use super::menu::{Picked, PAD};
use super::pane::Pane;
use super::said::Role;
use super::scroll::{self, Bar, Ways};
use super::{colors, icons, pictures};
use crate::app::hosted::{Key, Shortcut};
use crate::components::menu::{Item, MenuRow, RowMark};
use crate::design::geometry::Radius;
use crate::design::palette::{self, Color};
use crate::design::typography::Token;
use crate::surface::{Canvas, Point, Rect};
use std::time::Duration;

/// The least it is wide.
const WIDTH: f32 = 212.0;
/// How tall it grows before it scrolls.
const TALLEST: f32 = 420.0;
const ROW: f32 = 24.0;
const RULE: f32 = 7.0;
/// A switch's box, a row's picture, and the space after either.
const BOX: f32 = 14.0;
const MARK: f32 = 18.0;
const AFTER: f32 = 4.0;
/// The least between a label and its keys.
const APART: f32 = 24.0;

/// A menu while it is drawn.
pub struct Open<'a> {
    pub core: &'a Core,
    pub picked: Picked,
    /// The rows that lead to what is open of it.
    pub path: Vec<usize>,
}

impl Open<'_> {
    /// One menu, `deep` in the others, and what is open of its own.
    pub fn level(
        &mut self,
        own: Id,
        deep: usize,
        name: &str,
        items: &[Item<'_>],
        place: &dyn Fn((f32, f32)) -> Point,
    ) {
        let core = self.core;
        let mut opened = None;
        // One more keeps to the last layer there is for menus.
        let over = u8::try_from(deep).map_or(u8::MAX, |deep| layer::MENU.saturating_add(deep));
        core.on_layer(over.min(layer::OVER - 1), || {
            opened = self.listed(own, deep, name, items, place);
        });
        let Some((at, row)) = opened else { return };
        let Some(Item::More(label, inner)) = items.get(at) else {
            return;
        };
        let window = core.with(|s| s.window());
        let beside = |(width, height): (f32, f32)| {
            let after = row.right() + PAD;
            let x = if after + width <= window.width {
                after
            } else if row.x >= PAD + width {
                row.x - PAD - width
            } else {
                // Over the row, but as little of it as there is no room for.
                (window.width - width).max(0.0)
            };
            let y = (row.y - PAD).min(window.height - height - PAD);
            Point::new(x, y.max(0.0))
        };
        self.level(id(own, ("more", at)), deep + 1, label, inner, &beside);
    }

    /// Draws one menu's rows. Answers which of them has its own menu open, and
    /// where that row is.
    fn listed(
        &mut self,
        own: Id,
        deep: usize,
        name: &str,
        items: &[Item<'_>],
        place: &dyn Fn((f32, f32)) -> Point,
    ) -> Option<(usize, Rect)> {
        let core = self.core;
        let window = core.with(|s| s.window());
        let brush = Brush::new(core, window);
        let widest = items.iter().map(|item| wide(&brush, item));
        let width = widest.fold(WIDTH, f32::max).min(window.width);
        let all = items.iter().map(tall).sum::<f32>() + 2.0 * PAD;
        let most = TALLEST.min(window.height - 40.0).max(ROW + 2.0 * PAD);
        // Half a row at its end says that there are more.
        let rows = ((most - 2.0 * PAD) / ROW - 0.5).floor() + 0.5;
        let height = if all > most {
            rows * ROW + 2.0 * PAD
        } else {
            all
        };
        let size = (width, height);
        let corner = place(size);
        let rect = Rect {
            x: corner.x,
            y: corner.y,
            width: size.0,
            height: size.1,
        };
        let pal = palette::current();
        let radius = Radius::Inset.pt();
        let pane = Pane::new(core, own, Flow::down(rect), true);
        let ground = id(own, "ground");
        pane.sense_as(ground, rect, Kind::Ground, name, false);
        pane.tell(ground, |said| said.role = Some(Role::Menu));
        brush.fill(rect, radius, pal.well);
        brush.outline(rect, radius, 1.0, pal.edge);

        let room = Rect {
            y: rect.y + PAD,
            height: rect.height - 2.0 * PAD,
            ..rect
        };
        let mut enters = core.with(|s| s.path.enter.take_if(|menu| *menu == own).is_some());
        let mut opened = None;
        let mut draw = |pane: &mut Pane<'_>| {
            for (at, item) in items.iter().enumerate() {
                let place = pane.flow.place(pane.flow.breadth(), tall(item));
                let row = Rect {
                    x: place.x + PAD,
                    width: place.width - 2.0 * PAD,
                    ..place
                };
                let Some((part, response)) = self.row(pane, own, (deep, at), item, row) else {
                    continue;
                };
                if std::mem::take(&mut enters) {
                    core.with(|s| s.focus_on(part));
                }
                if response.hover.is_some() && core.with(|s| s.pointer_moved()) {
                    self.path.truncate(deep);
                    if matches!(item, Item::More(..)) {
                        self.path.push(at);
                    }
                }
                if self.path.get(deep) == Some(&at) {
                    opened = Some((at, row));
                }
            }
        };
        let flow = Flow::down(room).spaced((0.0, 0.0));
        let mut body = Pane::new(core, id(own, "body"), flow, true);
        core.inside(ground, || {
            let ways = Ways::down(Bar::Floating);
            scroll::show(&mut body, id(own, "rows"), room, ways, &mut draw);
        });
        opened
    }

    /// Draws one row, and answers it if the person can be at it.
    fn row(
        &mut self,
        pane: &mut Pane<'_>,
        own: Id,
        (deep, at): (usize, usize),
        item: &Item<'_>,
        row: Rect,
    ) -> Option<(Id, Response)> {
        let core = self.core;
        let pal = palette::current();
        let left = Point::new(row.x + PAD, row.center().y);
        let (label, enabled) = match item {
            Item::Separator => {
                let (from, to) = (row.x, row.right());
                let line = |x| Point::new(x, left.y);
                pane.brush().line(line(from), line(to), 1.0, pal.edge);
                return None;
            }
            Item::Heading(words) => {
                let brush = pane.brush();
                brush.text(left, START, Token::Overline, words, pal.fg_dim);
                let part = id(own, ("row", at));
                pane.sense_as(part, row, Kind::Label, words, true);
                return None;
            }
            Item::Action { label, enabled, .. } => (*label, *enabled),
            Item::Toggle { label, .. } | Item::More(label, _) => (*label, true),
            Item::Row(line) => (line.label, true),
        };
        let was = pane.enabled;
        pane.enabled = was && enabled;
        let part = id(own, ("row", at));
        let heard = match item {
            Item::Row(line) => line.heard(),
            _ => label,
        };
        let response = pane.sense_as(part, row, Kind::Button, heard, false);
        let open = self.path.get(deep) == Some(&at);
        self.say(pane, part, item, open);
        let line = match item {
            Item::Row(line) => Some(line),
            _ => None,
        };
        let radius = Radius::Inset.pt();
        let brush = pane.brush();
        let chosen = line.is_some_and(|line| line.chosen == Some(true));
        if response.hover.is_some() || response.focused || chosen || open {
            brush.fill(row, radius, pal.accent_soft);
        }
        focus_ring(&brush, row, radius, &response);
        let ink = match line {
            Some(line) if line.grave => pal.danger,
            _ => pal.fg,
        };
        let x = left.x + before(&brush, item, left, ink);
        brush.text(Point::new(x, left.y), START, Token::Control, label, ink);
        let end = Point::new(row.right() - PAD, left.y);
        if let Some(keys) = keys(item) {
            brush.text(end, END, Token::Control, keys, pal.fg_dim);
        }
        pane.enabled = was;
        if let Item::Row(MenuRow {
            about: Some(about),
            why: None,
            ..
        }) = item
        {
            say(pane, row, &response, about);
        }
        match item {
            Item::More(..) => {
                let head = [end.offset(-4.0, -4.0), end, end.offset(-4.0, 4.0)];
                brush.path(&head, false, 1.5, pal.fg_dim);
                self.opens(own, (deep, at), &response);
            }
            Item::Row(MenuRow { why: Some(why), .. }) => refuse(pane, part, row, &response, why),
            Item::Action { id, .. } | Item::Toggle { id, .. } | Item::Row(MenuRow { id, .. })
                if response.activated() =>
            {
                self.picked = Picked::Row((*id).to_owned());
                core.with(|s| s.again(Duration::ZERO));
            }
            _ => {}
        }
        Some((part, response))
    }

    fn say(&self, pane: &Pane<'_>, part: Id, item: &Item<'_>, open: bool) {
        let (role, on) = match item {
            Item::Toggle { on, .. } => (Role::MenuItemCheckBox, Some(*on)),
            Item::Row(line) if line.ticked().is_some() => (Role::MenuItemCheckBox, line.ticked()),
            Item::Row(line) if line.chosen.is_some() => (Role::MenuItemRadio, line.chosen),
            _ => (Role::MenuItem, None),
        };
        self.core.with(|s| s.mark(on));
        pane.tell(part, |said| {
            said.role = Some(role);
            said.keys = keys(item).map(str::to_owned);
            said.open = matches!(item, Item::More(..)).then_some(open);
        });
    }

    /// What is done to a row that opens a menu of its own.
    fn opens(&mut self, own: Id, (deep, at): (usize, usize), response: &Response) {
        let right = || {
            self.core
                .with(|s| s.take_key(&Shortcut::Plain, Key::ArrowRight))
        };
        let asked = response.activated() || response.focused && right();
        if !asked {
            return;
        }
        let open = self.path.get(deep) == Some(&at);
        let by_pointer = response.hover.is_some() && !response.key;
        self.path.truncate(deep);
        // The pointer opened it by coming here, so its press leaves it open.
        if by_pointer || !open {
            self.path.push(at);
        }
        if !by_pointer {
            let inner = id(own, ("more", at));
            self.core.with(|s| s.path.enter = Some(inner));
        }
    }
}

fn tall(item: &Item<'_>) -> f32 {
    match item {
        Item::Separator => RULE,
        _ => ROW,
    }
}

fn keys<'a>(item: &Item<'a>) -> Option<&'a str> {
    match item {
        Item::Action { shortcut, .. } => *shortcut,
        Item::Row(line) => line.keys,
        _ => None,
    }
}

/// How wide a menu must be to show the row whole.
fn wide(brush: &Brush<'_>, item: &Item<'_>) -> f32 {
    let words = |style: Token, words: &str| brush.lay_out(style.into(), words, None).width;
    let control = |label| words(Token::Control, label);
    let inner = match item {
        Item::Separator => 0.0,
        Item::Heading(label) => words(Token::Overline, label),
        Item::Action { label, .. } => control(label),
        Item::Toggle { label, .. } => BOX + AFTER + control(label),
        Item::More(label, _) => control(label) + APART,
        Item::Row(line) => {
            let mark = line.mark.map_or(0.0, |_| MARK + AFTER);
            mark + control(line.label)
        }
    };
    let keys = keys(item).map_or(0.0, |keys| APART + control(keys));
    (inner + keys + 4.0 * PAD).ceil()
}

/// The box of a switch.
fn tick(brush: &Brush<'_>, middle: Point, on: bool) {
    let pal = palette::current();
    let rect = Rect::centered(middle, BOX, BOX);
    brush.fill(rect, 2.0, pal.panel);
    brush.outline(rect, 2.0, 1.0, pal.edge);
    if on {
        let path = [(-3.5, 0.0), (-0.5, 3.5), (3.5, -3.5)].map(|(x, y)| middle.offset(x, y));
        brush.path(&path, false, 1.5, pal.fg);
    }
}

/// Draws what stands before a row's label. Answers how much room it took.
fn before(brush: &Brush<'_>, item: &Item<'_>, left: Point, ink: Color) -> f32 {
    match item {
        Item::Toggle { on, .. } => {
            tick(brush, left.offset(BOX / 2.0, 0.0), *on);
            BOX + AFTER
        }
        Item::Row(MenuRow {
            mark: Some(mark), ..
        }) => {
            let rect = Rect::centered(left.offset(MARK / 2.0, 0.0), MARK, MARK);
            match mark {
                RowMark::Icon(icon) => icons::draw(brush, rect, *icon, ink),
                RowMark::Tick(on) => tick(brush, rect.center(), *on),
                RowMark::Dot(ink) => brush.disc(rect.center(), MARK * 0.25, colors::of(*ink)),
                RowMark::Picture(image) => pictures::whole(brush, rect, image),
                RowMark::Drawn(paint) => {
                    let mut canvas = Brush::within(*brush, rect);
                    let canvas: &mut dyn Canvas = &mut canvas;
                    paint(canvas, rect);
                }
            }
            MARK + AFTER
        }
        _ => 0.0,
    }
}
