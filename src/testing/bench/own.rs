//! The bench on Axui's own backend, without the window that shows it.
use super::{desktop, rect_of, Act, Did, Drawn, Driver, Guest, Mouse, Seen, Values};
use crate::app::hosted::own::clipboard::Copied;
use crate::app::hosted::own::core::Output;
use crate::app::hosted::own::input::{Button, Event, Mods, Press};
use crate::app::hosted::own::list::{Item as Painted, Shape};
use crate::app::hosted::own::raster::Area;
use crate::app::hosted::own::still::Still;
use crate::app::hosted::own::tree::tree;
use crate::app::hosted::{App, By, Host, Key, KeyMove, Registration, Shortcut};
use crate::app::runtime::{AppSpec, Harness};
use crate::components::menu::Item;
use egui::accesskit::{Action, ActionRequest, NodeId};
use std::ffi::OsString;
use std::time::Duration;

struct Own<A>(Still<A>);

pub(super) fn start<A: App + 'static>(
    saved: Values,
    window: Option<AppSpec>,
    make: impl FnOnce(&Host<'_>) -> A,
) -> Box<dyn Driver<A>> {
    Box::new(Own(Still::start(saved, window, make)))
}

pub(super) fn open(
    saved: Values,
    registration: Registration,
    harness: Harness,
    args: Vec<OsString>,
) -> Result<Box<dyn Driver<Guest>>, String> {
    let still = Still::open(saved, registration, harness, args, Guest(()))?;
    Ok(Box::new(Own(still)))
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
                let button = match button {
                    Mouse::Main => Button::Primary,
                    Mouse::Other => Button::Secondary,
                    Mouse::Middle => Button::Middle,
                };
                vec![Event::Button(button, down)]
            }
            Act::Wheel(x, y) => vec![Event::Turn(By::Points, x, y), Event::rolled(x, y, mods)],
            Act::Key(key, down) => strike(key, down, mods),
            Act::Text(text) => text.chars().map(Event::Text).collect(),
            Act::Paste(text) => {
                self.0.core.with(|s| s.clipboard.hold(text));
                let with = Mods {
                    command: true,
                    ..Mods::default()
                };
                [strike(Key::V, true, with), strike(Key::V, false, with)].concat()
            }
            Act::Reveal(own) => {
                self.0
                    .core
                    .with(|s| s.ask(ask(Action::ScrollIntoView, own)));
                Vec::new()
            }
            Act::Focus(own) => {
                self.0.core.with(|s| s.ask(ask(Action::Focus, own)));
                Vec::new()
            }
            Act::Drop(files) => {
                self.0.core.with(|s| s.dropped.extend(files));
                Vec::new()
            }
            Act::Activate => {
                self.0.activate();
                vec![Event::Front(true)]
            }
            Act::AskToClose => return Some(self.close()),
        };
        self.0
            .core
            .with(|s| events.into_iter().for_each(|e| s.push(e)));
        None
    }
    fn close(&mut self) -> Did {
        if self.0.inside.may_close() {
            Did::Closed
        } else {
            Did::StayedOpen
        }
    }

    /// What the frame asked of its window and of the system.
    fn did(&mut self, out: &Output) -> Vec<Did> {
        let mut did = Vec::new();
        did.extend(match self.0.core.with(|s| s.clipboard.take_news()) {
            Some(Copied::Words(words)) => Some(Did::Copied(words)),
            Some(Copied::Picture(width, height)) => Some(Did::CopiedImage(width, height)),
            None => None,
        });
        did.extend(out.links.iter().cloned().map(Did::Opened));
        did.extend(out.fullscreen.map(Did::Fullscreen));
        did.extend(out.title.clone().map(Did::Titled));
        did.extend(match (out.close, out.agreed) {
            (_, Some(false)) => Some(Did::StayedOpen),
            (true, Some(true)) => Some(Did::Closed),
            (true, None) => Some(self.close()),
            (false, _) => None,
        });
        did
    }
}

impl<A> Driver<A> for Own<A> {
    fn frame(&mut self, act: Option<Act>, held: Shortcut, size: (f32, f32), now: f64) -> Seen {
        let mods = mods(held);
        let mac = cfg!(target_os = "macos");
        self.0.core.with(|s| {
            s.mods = mods;
            let command = mods.command;
            s.held_keys = [mods.shift, command && !mac, mods.alt, command && mac];
        });
        let closed = act.and_then(|act| self.give(act, mods));
        let out = self.0.frame(size, now);
        let mut did = self.did(&out);
        did.extend(closed);
        self.0.core.with(|s| Seen {
            // The window's name is no part of the page.
            parts: desktop::parts(&tree(s, "")),
            drawn: s.items.iter().filter_map(|i| drawn(i, s.scale)).collect(),
            did,
            again: s.waiting() || out.unsettled || out.again == Some(Duration::ZERO),
        })
    }
    fn app(&self) -> &A {
        self.0.inside.app()
    }
    fn app_mut(&mut self) -> &mut A {
        self.0.inside.app_mut()
    }
    fn save(&mut self) -> Values {
        self.0.save()
    }
    fn menu(&mut self, id: &str) {
        self.0.inside.menu(id);
    }
    fn menus(&self) -> Vec<String> {
        let menus = self.0.inside.menus();
        let items = menus.iter().flat_map(|menu| &menu.items);
        let named = items.filter_map(|item| match item {
            Item::Action { id, .. } | Item::Toggle { id, .. } => Some(id.to_string()),
            Item::Separator => None,
        });
        named.collect()
    }
}

/// The words of an item, if it is some. The list is in pixels.
fn drawn(item: &Painted, scale: f32) -> Option<Drawn> {
    let Shape::Text(mask, (x, y), words) = &item.shape else {
        return None;
    };
    let place = |area: Area| {
        let [left, top, right, bottom] =
            [area.left, area.top, area.right, area.bottom].map(|side| side as f32 / scale);
        rect_of(left, top, right - left, bottom - top)
    };
    Some(Drawn {
        words: words.to_string(),
        rect: place(mask.area(*x, *y)),
        clip: place(item.clip),
    })
}
