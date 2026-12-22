//! The state one window keeps between frames, and what a frame collects.
//!
//! A page is described anew every frame. What has to outlive that is here:
//! which control has the focus, where a press began, and how large each part
//! turned out, which the next frame uses to lay it out.
//!
//! The pointer is matched against the regions of the frame before, the ones
//! the person was looking at when they pressed.
use super::input::{Button, Code, Cursor, Event, Press, Side};
use super::list::Item;
use super::text::Text;
use crate::app::hosted::{Input, Key, Shortcut, Waker};
use crate::surface::{Point, Rect};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Duration;

/// Names a part of the page from one frame to the next.
pub type Id = u64;

pub fn id(parent: Id, part: impl Hash) -> Id {
    let mut hasher = std::hash::DefaultHasher::new();
    (parent, part).hash(&mut hasher);
    hasher.finish()
}

/// The layers of a window, from the ground up.
pub mod layer {
    pub const PAGE: u8 = 0;
    pub const FLOATING: u8 = 1;
    /// The first sheet; one opened over it is a layer higher.
    pub const SHEET: u8 = 2;
    pub const MENU: u8 = 200;
    pub const TIP: u8 = 250;
    pub const FRAME: u8 = 255;
}

/// What a region is, for tests now and an accessibility tree later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    Picture,
    Value,
    Label,
    /// The ground of a sheet or menu: it only keeps the pointer from what is
    /// under it.
    Ground,
}

/// A place on the page the pointer or the focus can be at.
#[derive(Clone, Debug)]
pub struct Region {
    pub id: Id,
    pub rect: Rect,
    pub layer: u8,
    pub kind: Kind,
    #[cfg_attr(not(test), allow(dead_code, reason = "for the accessibility tree"))]
    pub name: String,
    pub enabled: bool,
    pub focusable: bool,
    /// The pointer goes through it.
    pub clear: bool,
}

/// What the person does to a region this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Response {
    pub hover: Option<Point>,
    pub held: Option<Point>,
    pub click: Option<Point>,
    pub other_click: Option<Point>,
    pub focused: bool,
    /// Enter or Space, with the focus here.
    pub key: bool,
}
impl Response {
    pub fn activated(&self) -> bool {
        self.click.is_some() || self.key
    }
}

struct Held {
    /// None when the press landed on nothing.
    on: Option<Id>,
    button: Button,
}

/// A screenshot a harness asked for.
#[derive(Default)]
pub enum Shot {
    #[default]
    None,
    Waiting {
        frames: u32,
        unready: Option<std::time::Instant>,
    },
    /// Write the next picture here.
    Due(PathBuf),
    Written,
}

/// What the frame asks of the window.
#[derive(Default)]
pub struct Output {
    /// A part is not the size it was laid out for: draw again before showing.
    pub unsettled: bool,
    /// Draw again after this long, if nothing happens before.
    pub again: Option<Duration>,
    pub close: bool,
    pub cursor: Cursor,
    pub command: Option<Command>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Minimize,
    Maximize,
    Drag,
    Resize(Side),
}

pub struct State {
    pub text: Text,
    pub scale: f32,
    pub size: (f32, f32),
    /// Seconds since the window opened.
    pub now: f64,
    pub front: bool,
    pub maximized: bool,
    /// The part of the window no panel has taken yet.
    pub free: Rect,
    pub layer: u8,
    /// The sheets drawn so far this frame.
    pub sheets: u8,
    pub items: Vec<Item>,
    pub regions: Vec<Region>,
    pub out: Output,
    pub shot: Shot,
    pub tip: Option<(Rect, String)>,
    /// Parts asked for that this backend does not have and cannot draw a box
    /// for in place.
    pub missing: Vec<&'static str>,

    queue: Vec<Event>,
    last: Vec<Region>,
    keys: Vec<Press>,
    typed: Vec<Input>,
    pointer: Option<Point>,
    hovered: Option<Id>,
    hovered_since: f64,
    held: Option<Held>,
    pressed: Option<(Button, Point)>,
    clicked: Option<(Id, Button, Point)>,
    focus: Option<Id>,
    /// The layer the focus is kept in and what had it before, for every
    /// sheet or menu that is open.
    under: Vec<(u8, Option<Id>)>,
    measured: HashMap<Id, Vec<f32>>,
    warmth: HashMap<Id, (f32, f64)>,
}

impl State {
    fn new(text: Text) -> Self {
        Self {
            text,
            scale: 1.0,
            size: (0.0, 0.0),
            now: 0.0,
            front: false,
            maximized: false,
            free: Rect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
            layer: layer::PAGE,
            sheets: 0,
            items: Vec::new(),
            regions: Vec::new(),
            out: Output::default(),
            shot: Shot::None,
            tip: None,
            missing: Vec::new(),
            queue: Vec::new(),
            last: Vec::new(),
            keys: Vec::new(),
            typed: Vec::new(),
            pointer: None,
            hovered: None,
            hovered_since: 0.0,
            held: None,
            pressed: None,
            clicked: None,
            focus: None,
            under: Vec::new(),
            measured: HashMap::new(),
            warmth: HashMap::new(),
        }
    }

    pub fn window(&self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: self.size.0,
            height: self.size.1,
        }
    }

    pub fn push(&mut self, event: Event) {
        self.queue.push(event);
    }
    /// Whether events wait for a frame of their own.
    pub fn waiting(&self) -> bool {
        !self.queue.is_empty()
    }

    fn start(&mut self, size: (f32, f32), scale: f32, now: f64) {
        self.size = size;
        self.scale = scale;
        self.now = now;
        self.free = self.window();
        self.layer = layer::PAGE;
        self.sheets = 0;
        self.items.clear();
        self.last = std::mem::take(&mut self.regions);
        self.out = Output::default();
        self.tip = None;
        self.missing.clear();
        self.text.next_frame();
        self.keep_focus_in_front();
        self.take_events();
    }

    /// Takes the events of one frame. A press and its release are never in
    /// the same one, and neither are two clicks, so none is lost however
    /// late the frame is.
    fn take_events(&mut self) {
        self.keys.clear();
        self.typed.clear();
        self.pressed = None;
        self.clicked = None;
        let mut taken = 0;
        while let Some(&event) = self.queue.get(taken) {
            let button = matches!(event, Event::Button(..));
            if button && (self.pressed.is_some() || self.clicked.is_some()) {
                break;
            }
            taken += 1;
            // An app may act on it late in its frame, past what it changes.
            if !matches!(event, Event::Moved(_)) {
                self.again(Duration::ZERO);
            }
            self.take(event);
        }
        self.queue.drain(..taken);
        self.point();
    }

    fn take(&mut self, event: Event) {
        match event {
            Event::Moved(at) => self.pointer = Some(at),
            Event::Left => self.pointer = None,
            Event::Front(front) => {
                self.front = front;
                if !front {
                    self.held = None;
                }
            }
            Event::Button(button, true) => {
                let Some(at) = self.pointer else { return };
                self.focus = None;
                self.pressed = Some((button, at));
                // A second button does not take over the first one's press.
                if self.held.is_none() {
                    let on = self.hit(at);
                    self.held = Some(Held { on, button });
                }
            }
            Event::Button(button, false) => {
                if self.held.as_ref().is_none_or(|held| held.button != button) {
                    return;
                }
                let on = self.held.take().and_then(|held| held.on);
                if let (Some(on), Some(at)) = (on, self.pointer) {
                    if self.hit(at) == Some(on) {
                        self.clicked = Some((on, button, at));
                    }
                }
            }
            Event::Key(press) if press.code == Code::Tab => {
                if !press.mods.command && !press.mods.alt {
                    self.step_focus(press.mods.shift);
                }
            }
            Event::Key(press) => {
                self.keys.push(press);
                let Code::Of(key) = press.code else { return };
                let heard = matches!(key, Key::Enter | Key::Backspace | Key::Escape | Key::Delete);
                // Enter belongs to the control that has the focus.
                if heard && !(key == Key::Enter && self.focus.is_some()) {
                    self.typed.push(Input::Press(key));
                }
            }
            Event::Text(c) => self.typed.push(Input::Character(c)),
        }
    }

    /// The topmost region at `at`.
    fn hit(&self, at: Point) -> Option<Id> {
        self.last
            .iter()
            .filter(|region| !region.clear && region.rect.contains(at))
            .max_by_key(|region| region.layer)
            .map(|region| region.id)
    }

    fn point(&mut self) {
        let hit = self.pointer.and_then(|at| self.hit(at));
        // While a button is down nothing but what it went down on responds.
        let hovered = match &self.held {
            Some(held) => hit.filter(|&id| held.on == Some(id)),
            None => hit,
        };
        if hovered != self.hovered {
            self.hovered = hovered;
            self.hovered_since = self.now;
        }
    }

    /// The layer Tab stays in: that of the topmost sheet or menu.
    fn front_layer(regions: &[Region]) -> u8 {
        regions
            .iter()
            .filter(|region| region.kind == Kind::Ground && region.layer > layer::FLOATING)
            .map(|region| region.layer)
            .max()
            .unwrap_or(layer::PAGE)
    }

    /// A sheet that opens starts without a focus; what had it before gets it
    /// back when the sheet closes.
    fn keep_focus_in_front(&mut self) {
        let front = Self::front_layer(&self.last);
        while self.under.last().is_some_and(|&(layer, _)| layer > front) {
            self.focus = self.under.pop().and_then(|(_, focus)| focus);
        }
        let kept = self.under.last().map_or(layer::PAGE, |&(layer, _)| layer);
        if front > kept {
            self.under.push((front, self.focus.take()));
        }
        // A part that is gone cannot have the focus; one switched off for
        // now keeps it.
        if let Some(focus) = self.focus {
            if !self.last.iter().any(|region| region.id == focus) {
                self.focus = None;
            }
        }
    }

    fn step_focus(&mut self, back: bool) {
        let front = Self::front_layer(&self.last);
        let mut stops: Vec<&Region> = self
            .last
            .iter()
            .filter(|region| region.focusable && region.layer >= front)
            .collect();
        stops.sort_by_key(|region| region.layer);
        let at = stops.iter().position(|r| Some(r.id) == self.focus);
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => stops.len().saturating_sub(1),
            (Some(at), false) => (at + 1) % stops.len(),
            (Some(at), true) => (at + stops.len() - 1) % stops.len(),
        };
        self.focus = stops.get(next).map(|region| region.id);
    }

    /// Whether `key` was pressed. Nothing else hears of it after this.
    pub fn take_key(&mut self, wanted: &Shortcut, key: Key) -> bool {
        let before = self.keys.len();
        self.keys
            .retain(|press| press.code != Code::Of(key) || !press.mods.fit(wanted));
        self.keys.len() < before
    }

    /// Puts a region on the page and says what is done to it.
    pub fn region(&mut self, region: Region) -> Response {
        let (id, enabled) = (region.id, region.enabled);
        let focusable = region.focusable && enabled;
        self.regions.push(Region {
            focusable,
            layer: self.layer,
            ..region
        });
        if !enabled {
            return Response::default();
        }
        let focused = focusable && self.focus == Some(id);
        let over = self.pointer.filter(|_| self.hovered == Some(id));
        let held = self.held.as_ref().is_some_and(|held| held.on == Some(id));
        let click = |wanted| match self.clicked {
            Some((on, button, at)) if on == id && button == wanted => Some(at),
            _ => None,
        };
        let (primary, other) = (click(Button::Primary), click(Button::Other));
        let key = focused && self.activating();
        Response {
            hover: over,
            held: over.filter(|_| held),
            click: primary,
            other_click: other,
            focused,
            key,
        }
    }

    /// Enter or Space, pressed anew: one held down does not press a button
    /// over and over.
    fn activating(&mut self) -> bool {
        let presses = |press: &Press| {
            let key = matches!(press.code, Code::Of(Key::Enter | Key::Space));
            key && press.mods.fit(&Shortcut::Plain)
        };
        let pressed = self.keys.iter().any(|p| presses(p) && !p.repeat);
        self.keys.retain(|press| !presses(press));
        pressed
    }

    /// The press that began this frame, and where the pointer is while a
    /// button is down, wherever that is.
    pub fn stroke(&self) -> (Option<(Button, Point)>, Option<Point>) {
        let down = self.pointer.filter(|_| self.held.is_some());
        (self.pressed, down)
    }
    /// Forgets the press under way: the system took the pointer over and will
    /// not say when it is let go.
    pub fn let_go(&mut self) {
        self.held = None;
    }
    pub fn typed(&mut self) -> Vec<Input> {
        std::mem::take(&mut self.typed)
    }
    /// Moves the focus as Tab does, for the arrows of a menu.
    pub fn arrow(&mut self, back: bool) {
        self.step_focus(back);
    }

    /// What `id` measured last time, if it was there.
    pub fn measured(&self, id: Id) -> Option<&[f32]> {
        self.measured.get(&id).map(Vec::as_slice)
    }
    pub fn measure(&mut self, id: Id, sizes: Vec<f32>) {
        let same = self.measured.get(&id).is_some_and(|old| {
            old.len() == sizes.len() && old.iter().zip(&sizes).all(|(a, b)| (a - b).abs() < 0.1)
        });
        if !same {
            self.out.unsettled = true;
            self.measured.insert(id, sizes);
        }
    }

    /// How far a control has warmed to the pointer, from 0 to 1.
    pub fn warmth(&mut self, id: Id, over: bool) -> f32 {
        const SECONDS: f64 = 0.14;
        let goal = f32::from(u8::from(over));
        let (was, then) = *self.warmth.get(&id).unwrap_or(&(goal, self.now));
        let step = ((self.now - then) / SECONDS) as f32;
        let warmth = if goal > was {
            (was + step).min(goal)
        } else {
            (was - step).max(goal)
        };
        self.warmth.insert(id, (warmth, self.now));
        if warmth != goal {
            self.again(Duration::ZERO);
        }
        if over {
            self.out.cursor = Cursor::Hand;
        }
        warmth
    }

    /// Shows `words` once the pointer has rested on `rect` for a while.
    pub fn tip(&mut self, rect: Rect, words: &str) {
        const REST: f64 = 0.5;
        let rested = self.now - self.hovered_since;
        if rested < REST {
            self.again(Duration::from_secs_f64(REST - rested));
        } else if self.held.is_none() {
            self.tip = Some((rect, words.to_owned()));
        }
    }

    pub fn again(&mut self, delay: Duration) {
        let sooner = self.out.again.is_none_or(|before| delay < before);
        if sooner {
            self.out.again = Some(delay);
        }
    }

    fn finish(&mut self) -> Output {
        // A stable sort: within a layer, later still covers earlier.
        self.items.sort_by_key(|item| item.layer);
        // What a sheet covered answers the pointer again, or no longer does.
        if Self::front_layer(&self.regions) != Self::front_layer(&self.last) {
            self.again(Duration::ZERO);
        }
        std::mem::take(&mut self.out)
    }
}

/// [`State`] behind a shared reference, which is how the page is handed to an
/// app. Each use is short and never spans a call into the app.
pub struct Core {
    state: RefCell<State>,
    pub waker: Waker,
}
impl Core {
    pub fn new(text: Text, waker: Waker) -> Self {
        Self {
            state: RefCell::new(State::new(text)),
            waker,
        }
    }
    pub fn with<R>(&self, act: impl FnOnce(&mut State) -> R) -> R {
        act(&mut self.state.borrow_mut())
    }
    /// Draws one frame of a window `size` points large.
    pub fn frame(
        &self,
        size: (f32, f32),
        scale: f32,
        now: f64,
        draw: impl FnOnce(&Self),
    ) -> Output {
        self.with(|s| s.start(size, scale, now));
        draw(self);
        self.with(State::finish)
    }
    /// Runs `draw` with everything it draws on `layer`.
    pub fn on_layer<R>(&self, layer: u8, draw: impl FnOnce() -> R) -> R {
        let before = self.with(|s| std::mem::replace(&mut s.layer, layer));
        let result = draw();
        self.with(|s| s.layer = before);
        result
    }
}
