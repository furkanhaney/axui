//! The bench on Axui's own backend, without the window that shows it.
use super::{
    desktop, rect_of, Act, Did, Drawn, Driver, Guest, Layer, Mouse, Painted, Part, Picture, Seen,
    Values,
};
use crate::app::hosted::own::clipboard::Copied;
use crate::app::hosted::own::core::{Command, Output, Shot};
use crate::app::hosted::own::facets::Corner;
use crate::app::hosted::own::input::{Button, Event, Mods, Press};
use crate::app::hosted::own::list::{Item as Shown, Shape};
use crate::app::hosted::own::raster::{Area, Round};
use crate::app::hosted::own::still::Still;
use crate::app::hosted::own::tree::tree;
use crate::app::hosted::{App, By, Host, Image, Key, KeyMove, Registration, Shortcut};
use crate::app::runtime::{AppSpec, Harness};
use crate::components::menu::Item;
use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::theme::Theme;
use crate::design::typography::Token;
use crate::surface::Rect;
use egui::accesskit::{Action, ActionRequest, Affine, NodeId, Role, TreeUpdate};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::time::Duration;

struct Own<A> {
    page: Still<A>,
    /// It asked for a picture of itself, which it never gets.
    pictured: bool,
}
fn own<A: 'static>(page: Still<A>) -> Box<dyn Driver<A>> {
    let pictured = false;
    Box::new(Own { page, pictured })
}

pub(super) fn start<A: App + 'static>(
    saved: Values,
    window: Option<AppSpec>,
    make: impl FnOnce(&Host<'_>) -> A,
) -> Box<dyn Driver<A>> {
    own(Still::start(saved, window, make))
}

pub(super) fn open(
    saved: Values,
    registration: Registration,
    harness: Harness,
    args: Vec<OsString>,
) -> Result<Box<dyn Driver<Guest>>, String> {
    let still = Still::open(saved, registration, harness, args, Guest(()))?;
    Ok(own(still))
}

fn mods(held: Shortcut) -> Mods {
    use Shortcut as S;
    Mods {
        command: matches!(held, S::Command | S::CommandShift | S::CommandAlt),
        shift: matches!(held, S::Shift | S::CommandShift),
        alt: matches!(held, S::Alt | S::CommandAlt),
    }
}

fn strike(key: Key, down: bool, mods: Mods) -> Vec<Event> {
    let mac = cfg!(target_os = "macos");
    let mut events = vec![Event::Move(KeyMove {
        place: key,
        key,
        down,
        repeat: false,
        shift: mods.shift,
        alt: mods.alt,
        command: mods.command,
        ctrl: mods.command && !mac,
        meta: mods.command && mac,
    })];
    if down {
        let repeat = false;
        events.push(Event::Key(Press { key, mods, repeat }));
    }
    events
}

impl<A> Own<A> {
    /// Hands the page what happens to it. Answers what became of a wish to
    /// close the window.
    fn give(&mut self, act: Act, mods: Mods) -> Option<Did> {
        let ask = |action, own| ActionRequest {
            action,
            target: NodeId(own),
            data: None,
        };
        let events = match act {
            Act::Point(at) => vec![Event::Moved(at)],
            Act::Leave => vec![Event::Left],
            Act::Button(button, down) => {
                let side = |forward| Event::Side { forward, down };
                vec![match button {
                    Mouse::Main => Event::Button(Button::Primary, down),
                    Mouse::Other => Event::Button(Button::Secondary, down),
                    Mouse::Middle => Event::Button(Button::Middle, down),
                    Mouse::Back => side(false),
                    Mouse::Forward => side(true),
                }]
            }
            Act::Finger(at, true) => {
                let down = Event::Button(Button::Primary, true);
                vec![Event::Moved(at), Event::Finger(true), down]
            }
            Act::Finger(at, false) => {
                let up = Event::Button(Button::Primary, false);
                vec![Event::Moved(at), up, Event::Left, Event::Finger(false)]
            }
            Act::Wheel(x, y) => vec![Event::Turn(By::Points, x, y), Event::rolled(x, y, mods)],
            Act::Key(key, down) => strike(key, down, mods),
            Act::Text(text) => text.chars().map(Event::Text).collect(),
            Act::Paste(text) => {
                self.page.core.with(|s| s.clipboard.hold(text));
                let with = Mods {
                    command: true,
                    ..Mods::default()
                };
                [strike(Key::V, true, with), strike(Key::V, false, with)].concat()
            }
            Act::Pinch(factor) => vec![Event::Zoom(factor)],
            Act::Press(own) => {
                self.page.core.with(|s| s.ask(ask(Action::Click, own)));
                Vec::new()
            }
            Act::Fullscreen(on) => {
                self.page.core.with(|s| s.fullscreen = on);
                Vec::new()
            }
            Act::Reveal(own) => {
                self.page
                    .core
                    .with(|s| s.ask(ask(Action::ScrollIntoView, own)));
                Vec::new()
            }
            Act::Focus(own) => {
                self.page.core.with(|s| s.ask(ask(Action::Focus, own)));
                Vec::new()
            }
            Act::Drop(files) => {
                self.page.core.with(|s| {
                    s.dropped.extend(files);
                    s.files_over = 0;
                });
                Vec::new()
            }
            Act::Over(count) => {
                self.page.core.with(|s| s.files_over = count);
                Vec::new()
            }
            Act::Deactivate => vec![Event::Front(false)],
            Act::Activate => {
                self.page.activate();
                vec![Event::Front(true)]
            }
            // Known to whoever hands over what comes after it.
            Act::Hold(_) => Vec::new(),
            Act::AskToClose => return Some(self.close()),
        };
        self.page
            .core
            .with(|s| events.into_iter().for_each(|e| s.push(e)));
        None
    }
    fn close(&mut self) -> Did {
        if self.page.inside.may_close() {
            Did::Closed
        } else {
            Did::StayedOpen
        }
    }

    /// What the frame asked of its window and of the system, and the picture it
    /// copied.
    fn did(&mut self, out: &Output) -> (Vec<Did>, Option<Image>) {
        let (mut did, mut copied) = (Vec::new(), None);
        did.extend(match self.page.core.with(|s| s.clipboard.take_news()) {
            Some(Copied::Words(words)) => Some(Did::Copied(words)),
            Some(Copied::Picture(width, height, pixels)) => {
                copied = Image::new(width, height, pixels);
                Some(Did::CopiedImage(width, height))
            }
            None => None,
        });
        did.extend(out.links.iter().cloned().map(Did::Opened));
        did.extend((out.command == Some(Command::Drag)).then_some(Did::DraggedWindow));
        // A window that gets a size leaves the whole screen.
        let sized = out.size.map(|_| false);
        did.extend(out.fullscreen.or(sized).map(Did::Fullscreen));
        did.extend(out.title.clone().map(Did::Titled));
        did.extend(match (out.close, out.agreed) {
            (_, Some(false)) => Some(Did::StayedOpen),
            (true, Some(true)) => Some(Did::Closed),
            (true, None) => Some(self.close()),
            (false, _) => None,
        });
        (did, copied)
    }

    fn seen(&mut self, out: &Output) -> Seen {
        let (mut did, copied) = self.did(out);
        let due = self.page.core.with(|s| matches!(s.shot, Shot::Due(_)));
        if due && !std::mem::replace(&mut self.pictured, due) {
            did.push(Did::AskedForPicture);
        }
        self.page.core.with(|s| {
            // The window's name is no part of the page.
            let tree = flat(tree(s, ""));
            let waits = s.waiting() || out.unsettled;
            Seen {
                parts: parts(&tree),
                drawn: s.items.iter().filter_map(|i| drawn(i, s.scale)).collect(),
                painted: painted(&s.items, s.scale),
                pictures: pictures(&s.items, s.scale),
                copied,
                layers: s.items.iter().filter_map(|i| layer(i, s.scale)).collect(),
                tree: Some(tree),
                did,
                again: if waits {
                    Some(Duration::ZERO)
                } else {
                    out.again
                },
            }
        })
    }
}

impl<A> Driver<A> for Own<A> {
    fn frame(&mut self, acts: Vec<Act>, held: Shortcut, size: (f32, f32), now: f64) -> Seen {
        let mut mods = mods(held);
        let mac = cfg!(target_os = "macos");
        self.page.core.with(|s| {
            s.mods = mods;
            let command = mods.command;
            s.held_keys = [mods.shift, command && !mac, mods.alt, command && mac];
        });
        let mut closed = Vec::new();
        for act in acts {
            if let Act::Hold(held) = act {
                mods = self::mods(held);
            }
            closed.extend(self.give(act, mods));
        }
        let out = self.page.frame(size, now);
        let mut seen = self.seen(&out);
        seen.did.extend(closed);
        seen
    }
    fn behind(&mut self, size: (f32, f32), now: f64) -> Seen {
        let out = self.page.behind(size, now);
        self.seen(&out)
    }
    fn in_front(&mut self) {
        self.page.return_to();
    }
    fn exit(&mut self) {
        self.page.inside.exit();
    }
    fn wear(&mut self, theme: Theme) {
        palette::set_current_theme(theme.id());
    }
    fn app(&self) -> &A {
        self.page.inside.app()
    }
    fn app_mut(&mut self) -> &mut A {
        self.page.inside.app_mut()
    }
    fn save(&mut self) -> Values {
        self.page.save()
    }
    fn menu(&mut self, id: &str) {
        self.page.inside.menu(id);
    }
    fn dirty(&self) -> bool {
        self.page.inside.dirty()
    }
    fn mark(&self) -> Option<Icon> {
        self.page.inside.mark()
    }
    fn has_letter(&self, style: Token, letter: char) -> bool {
        self.page.has_letter(style, letter)
    }
    fn font_families(&self) -> BTreeMap<String, Vec<String>> {
        self.page.families()
    }
    fn menus(&self) -> Vec<String> {
        let menus = self.page.inside.menus();
        let items = menus.iter().flat_map(|menu| &menu.items);
        let named = items.filter_map(|item| match item {
            Item::Action { id, .. } | Item::Toggle { id, .. } => Some(id.to_string()),
            Item::Row(row) => Some(row.id.to_owned()),
            Item::Separator | Item::Heading(_) | Item::More(..) => None,
        });
        named.collect()
    }
}

fn place(area: Area, scale: f32) -> Rect {
    let sides = [area.left, area.top, area.right, area.bottom];
    let [left, top, right, bottom] = sides.map(|side| side as f32 / scale);
    rect_of(left, top, right - left, bottom - top)
}

/// The boxes of a list. One that is filled and then outlined is one box.
fn painted(items: &[Shown], scale: f32) -> Vec<Painted> {
    let mut boxes: Vec<Painted> = Vec::new();
    let mut before = None;
    for item in items {
        let (round, line) = match &item.shape {
            Shape::Fill(round) => (round, None),
            Shape::Edge(round, width) => (round, Some((item.paint, width / scale))),
            _ => {
                before = None;
                continue;
            }
        };
        let under = before.replace((*round, item.clip, item.paint));
        let filled = under.filter(|&(at, clip, _)| (at, clip) == (*round, item.clip));
        let fill = match line {
            None => Some(item.paint),
            Some(_) => filled.map(|(_, _, paint)| paint),
        };
        // A disc alone is a dot, as in a chart. With an edge it is a button.
        if line.is_none() && is_disc(round) {
            continue;
        }
        let last = boxes.last_mut().filter(|_| !is_disc(round));
        if let Some(last) = last.filter(|last| last.line.is_none() && line.is_some()) {
            if filled.is_some() {
                last.line = line;
                before = None;
                continue;
            }
        }
        before = before.filter(|_| line.is_none());
        boxes.push(Painted {
            rect: placed(round, scale),
            clip: place(item.clip, scale),
            fill,
            line,
        });
    }
    boxes
}

/// The images of a list, told apart by where their pixels are kept.
fn pictures(items: &[Shown], scale: f32) -> Vec<Picture> {
    let mut found = Vec::new();
    for (at, item) in items.iter().enumerate() {
        let (image, rect) = match &item.shape {
            Shape::Picture(image, round, _) => (image, placed(round, scale)),
            // A mesh that wears a picture.
            Shape::Facets(facets) => match &facets.picture {
                Some(image) => (image, around(&facets.corners, scale)),
                None => continue,
            },
            _ => continue,
        };
        found.push(Picture {
            own: std::sync::Arc::as_ptr(image) as usize as u64,
            rect,
            clip: place(item.clip, scale),
            crisp: image.crisp,
            above: painted(&items[..at], scale).len(),
        });
    }
    found
}
/// The room corners in pixels take.
fn around(corners: &[Corner], scale: f32) -> Rect {
    let mut points = corners.iter().map(|corner| corner.at);
    let first = points.next().unwrap_or_default();
    let (least, most) = points.fold((first, first), |(least, most), (x, y)| {
        let least: (f32, f32) = least;
        let most: (f32, f32) = most;
        (
            (least.0.min(x), least.1.min(y)),
            (most.0.max(x), most.1.max(y)),
        )
    });
    rect_of(
        least.0 / scale,
        least.1 / scale,
        (most.0 - least.0) / scale,
        (most.1 - least.1) / scale,
    )
}
fn placed(round: &Round, scale: f32) -> Rect {
    let (width, height) = (round.right - round.left, round.bottom - round.top);
    rect_of(
        round.left / scale,
        round.top / scale,
        width / scale,
        height / scale,
    )
}
fn is_disc(round: &Round) -> bool {
    let (width, height) = (round.right - round.left, round.bottom - round.top);
    width == height && round.radius * 2.0 >= width
}

/// The words of an item, if it is some. The list is in pixels.
fn drawn(item: &Shown, scale: f32) -> Option<Drawn> {
    let Shape::Text(mask, (x, y), words) = &item.shape else {
        return None;
    };
    Some(Drawn {
        words: words.to_string(),
        rect: place(mask.area(*x, *y), scale),
        clip: place(item.clip, scale),
    })
}

/// Where an item can be seen, if it can.
fn layer(item: &Shown, scale: f32) -> Option<Layer> {
    let visible = item.bounds();
    (!visible.is_empty()).then(|| Layer {
        rect: place(visible, scale),
        hollow: matches!(item.shape, Shape::Edge(..)),
    })
}

/// The rows that words stand in are for who reads letter by letter.
fn parts(tree: &TreeUpdate) -> Vec<Part> {
    let rows = tree.nodes.iter();
    let rows = rows.filter(|(_, node)| node.role() == Role::TextRun);
    let rows: BTreeSet<u64> = rows.map(|(id, _)| id.0).collect();
    let mut parts = desktop::parts(tree);
    parts.retain(|part| !rows.contains(&part.own));
    parts
}

/// The tree with every place in points of the window, as the checks of
/// `crate::testing::accessibility` read it. What holds rows of words has them,
/// and itself, from the corner of the words.
fn flat(mut tree: TreeUpdate) -> TreeUpdate {
    let mut moved: BTreeMap<NodeId, Affine> = BTreeMap::new();
    for (_, node) in &tree.nodes {
        // The window's own turns points into the screen's pixels.
        let root = node.role() == Role::Window;
        if let Some(&by) = node.transform().filter(|_| !root) {
            moved.extend(node.children().iter().map(|&row| (row, by)));
        }
    }
    for (id, node) in &mut tree.nodes {
        if node.role() == Role::Window {
            // It only has the keyboard while no part does, and no place marks
            // it as no part, as on the desktop.
            node.clear_bounds();
            node.clear_transform();
            node.clear_label();
            continue;
        }
        let own = node.transform().copied();
        if let Some(by) = own.or(moved.get(id).copied()) {
            if let Some(place) = node.bounds() {
                node.set_bounds(by.transform_rect_bbox(place));
            }
            node.clear_transform();
        }
    }
    tree
}
