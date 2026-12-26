//! The state one window keeps between frames, and what a frame collects.
//!
//! A page is described anew every frame. What has to outlive that is here:
//! which control has the focus, where a press began, and how large each part
//! turned out, which the next frame uses to lay it out.
//!
//! The pointer is matched against the regions of the frame before, the ones
//! the person was looking at when they pressed.
use super::brush::overlap;
use super::clipboard::Clipboard;
use super::editor::{Editor, Typing};
use super::input::{Button, Cursor, Event, Mods, Press, Side};
use super::list::Item;
use super::prose::Passage;
use super::said::{Role, Said};
use super::scroll::Scrolled;
use super::table::Memory;
use super::text::Text;
use crate::app::hosted::caught::caught;
use crate::app::hosted::{
    Given, Input, Key, KeyMove, Load, Pull, Shortcut, Taken, Trace, Typed, Waker,
};
use crate::components::pane::PaneDrag;
use crate::design::palette;
use crate::surface::{Point, Rect};
use accesskit::ActionRequest;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// Names a part of the page from one frame to the next.
pub type Id = u64;
/// The window itself, around every part.
pub const ROOT: Id = 0;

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
    /// What a page paints over everything of its own.
    pub const OVER: u8 = 240;
    pub const TIP: u8 = 250;
    pub const FRAME: u8 = 255;
}

/// What a region is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Button,
    /// A text field: a press gives it the keyboard.
    Field,
    /// Words that can be selected.
    Text,
    /// A text field in which Tab types.
    Document,
    /// A scroll bar.
    Bar,
    /// A value moved along a line, or by dragging.
    Slider,
    /// Rows walked with the arrows: Tab stops at them once.
    Tree,
    /// What everything the person does goes to once it is pressed.
    Capture,
    /// A capture in which Tab goes from cell to cell.
    Cells,
    /// A picture that takes the pointer. The keyboard points at no place in it,
    /// so the page hears every key while it has the focus.
    Target,
    Picture,
    Value,
    Label,
    /// The ground of a sheet or menu: it only keeps the pointer from what is
    /// under it.
    Ground,
    /// Parts that belong together, for who hears the page. The pointer and the
    /// focus know nothing of it.
    Group,
}

impl Kind {
    /// Whether what is typed goes into it.
    pub fn types(self) -> bool {
        matches!(self, Self::Field | Self::Document)
    }
    /// Whether Tab stops at it.
    pub fn stops(self) -> bool {
        self.types()
            || matches!(
                self,
                Self::Button
                    | Self::Bar
                    | Self::Slider
                    | Self::Tree
                    | Self::Capture
                    | Self::Cells
                    | Self::Target
            )
    }
}

/// A place on the page the pointer or the focus can be at.
#[derive(Clone, Debug)]
pub struct Region {
    pub id: Id,
    pub rect: Rect,
    pub layer: u8,
    pub kind: Kind,
    pub name: String,
    pub enabled: bool,
    pub focusable: bool,
    /// The pointer goes through it.
    pub clear: bool,
    /// Whether it is the chosen one, where it is one of a choice.
    pub chosen: Option<bool>,
    /// All of it, also what is scrolled out of sight.
    pub whole: Rect,
    /// The group it stands in.
    pub parent: Id,
    /// Its place in the order the page was drawn.
    pub place: usize,
    pub said: Said,
}

impl Region {
    /// Its tip as its description, where that is more than its name.
    fn describe(&mut self, words: &str) {
        if self.name != words && !words.is_empty() {
            self.said.about.get_or_insert_with(|| words.to_owned());
        }
    }
    /// Whether the pointer at `at` is on it. One scrolled out of sight has no
    /// size and is nowhere.
    fn holds(&self, at: Point) -> bool {
        self.rect.width > 0.0 && self.rect.height > 0.0 && self.rect.contains(at)
    }
}

/// What the person does to a region this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Response {
    pub hover: Option<Point>,
    pub held: Option<Point>,
    /// The press that began here this frame, wherever the pointer went since.
    pub began: Option<(Button, Point)>,
    pub click: Option<Point>,
    pub other_click: Option<Point>,
    /// The click is the second of two.
    pub double: bool,
    /// Where the pointer is while a button that went down here is held,
    /// even once it has left.
    pub drag: Option<Point>,
    pub focused: bool,
    /// Enter or Space, with the focus here.
    pub key: bool,
}
impl Response {
    pub fn activated(&self) -> bool {
        self.click.is_some() || self.key
    }
}

/// The most time between the two clicks of a double one, in seconds.
pub const DOUBLE: f64 = 0.3;
/// How long a finger stays before it is the secondary button, in seconds.
const LONG: f64 = 0.8;

/// How far the pointer goes from a press before it drags, as on the desktop.
const FAR: f32 = 6.0;

/// What was typed, in order. What takes a key takes it out of the list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    Key(Press),
    Text(char),
}

/// Where [`State::reveal`] is to be brought.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShownAt {
    /// Anywhere in sight.
    #[default]
    Near,
    /// To the middle, even if it is in sight already.
    Middle,
    /// To the top.
    Top,
    /// Only just in sight.
    Edge,
}

struct Held {
    /// None when the press landed on nothing.
    on: Option<Id>,
    button: Button,
    from: Point,
}

/// A screenshot a harness asked for.
#[derive(Default)]
pub enum Shot {
    #[default]
    None,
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
    /// What the app said if it was asked about closing before it drew this
    /// frame. `close` is only for one that agreed.
    pub agreed: Option<bool>,
    pub cursor: Cursor,
    pub command: Option<Command>,
    pub title: Option<String>,
    pub fullscreen: Option<bool>,
    /// The size the page wants its window to have, in points.
    pub size: Option<(f32, f32)>,
    /// Pages for the person's browser.
    pub links: Vec<String>,
    /// The field that takes what is typed.
    pub typing: Option<Typing>,
}
impl Output {
    /// This frame's, with what an earlier try at the same one asked for.
    fn after(self, before: Self) -> Self {
        let again = match (self.again, before.again.filter(|_| before.unsettled)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (one, other) => one.or(other),
        };
        Self {
            close: before.close || self.close,
            agreed: self.agreed.or(before.agreed),
            command: self.command.or(before.command),
            title: self.title.or(before.title),
            fullscreen: self.fullscreen.or(before.fullscreen),
            size: self.size.or(before.size),
            links: [before.links, self.links].concat(),
            again,
            ..self
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Minimize,
    Maximize,
    Drag,
    Resize(Side),
}

/// Runs something of an app. If it panicked, answers what it said instead of ending.
pub type Guard = fn(&mut dyn FnMut()) -> Option<String>;

/// How far the page was drawn, to go on from there without what came after.
#[derive(Clone, Copy)]
struct Drawn {
    port: Option<Point>,
    free: Rect,
    layer: u8,
    sheets: u8,
    sizing: bool,
    ghost: bool,
    items: usize,
    regions: usize,
    around: usize,
}

pub struct State {
    /// What keeps an app that fails from ending the others, where the machine has it.
    pub guard: Option<Guard>,
    pub text: Text,
    /// The graphics device, if an app in the window asks for one.
    #[cfg(feature = "wgpu")]
    pub scenes: Option<super::scenes::Scenes>,
    /// The screen's pixels in one point.
    pub scale: f32,
    /// How much larger than the system asks for everything is shown.
    pub times: f32,
    pub size: (f32, f32),
    /// Seconds since the window opened.
    pub now: f64,
    pub front: bool,
    /// The window came to the front in this frame.
    pub returned: bool,
    /// The modifiers held now.
    pub mods: Mods,
    pub maximized: bool,
    /// There is a screen and no window on it, so nothing to minimize or restore.
    pub only_screen: bool,
    pub fullscreen: bool,
    /// The far corner of what can be seen of the scrolled part being drawn,
    /// before it is scrolled.
    pub port: Option<Point>,
    /// The part of the window no panel has taken yet.
    pub free: Rect,
    pub layer: u8,
    /// The sheets drawn so far this frame.
    pub sheets: u8,
    /// What is laid out only shows how wide it is: nothing fills its room.
    pub sizing: bool,
    pub items: Vec<Item>,
    pub regions: Vec<Region>,
    pub out: Output,
    pub shot: Shot,
    pub tip: Option<(Rect, String)>,
    /// Where the target is that has the keyboard, and its layer.
    pub ring: Option<(u8, Rect)>,
    /// The picture under the words of the tip at a place, and its size.
    pub tip_shows: Option<(Rect, Arc<super::raster::Picture>, (f32, f32))>,

    /// What is left of this frame's wheel, across and down. The innermost
    /// part that can scroll takes it.
    pub wheel: (f32, f32),
    /// How far it turned down, whoever has taken it.
    pub rolled: f32,
    /// Whether the person did anything since the last frame.
    pub touched: bool,
    pub zoom: f32,
    /// How far the pointer went since the last frame.
    pub moved: (f32, f32),
    /// All it did on the way.
    pub trail: Vec<Trace>,
    pub key_moves: Vec<KeyMove>,
    /// The keys that are down.
    pub keys_held: Vec<Key>,
    /// The text and the presses of this frame, in one order.
    pub written: Vec<Typed>,
    /// How far the wheel turned down with the command key held.
    pub turned: f32,
    /// The keys, letters and presses, as they came.
    pub taken: Vec<Taken>,
    /// The same, and all the pointer did, for a part some other engine draws.
    pub given: Vec<Given>,
    /// The buttons that are down: primary, middle and secondary.
    pub buttons: [bool; 3],
    /// Shift, Ctrl, Alt and Command as they are held.
    pub held_keys: [bool; 4],
    pub dropped: Vec<PathBuf>,
    /// How many files are held over the window.
    pub files_over: usize,
    /// The part the keyboard's focus just came to, for what scrolls to show.
    pub reveal: Option<Rect>,
    pub shown_at: ShownAt,
    pub scrolls: HashMap<Id, Scrolled>,
    pub tables: HashMap<Id, Memory>,
    pub fields: HashMap<Id, Editor>,
    pub passages: HashMap<Id, Passage>,
    /// The part whose words were selected, and between which bytes.
    pub selected: Option<(Id, usize, usize)>,
    pub clipboard: Clipboard,
    /// What an input method has put together so far and may still change.
    pub preedit: String,
    pub heard: Vec<Heard>,
    /// How large the person dragged each panel.
    pub panels: HashMap<Id, f32>,
    /// What else a part keeps as one number.
    pub kept: HashMap<Id, f32>,
    /// The numbers a person has not settled on yet, and whether they drag.
    pub settling: HashMap<Id, (i32, bool)>,
    /// Where the pointer has dragged a number, before it was rounded.
    pub exact: HashMap<Id, f64>,
    /// The pane whose edge is dragged.
    pub pane_drag: Option<(Id, PaneDrag)>,
    /// What the person carries.
    pub carried: Option<Load>,
    /// The button that carries was let go this frame.
    pub released: bool,
    /// The ground a rectangle is drawn over, from where, and whether to add to
    /// what is chosen.
    pub sweep: Option<(Id, Point, bool)>,
    /// What is drawn is only a picture of a part that is elsewhere.
    pub ghost: bool,
    /// The part whose own menu or list is open, and where.
    pub context: Option<(Id, Point)>,
    /// What is open of the menu that is.
    pub path: super::menu::Path,
    /// What the open list is searched for.
    pub filter: String,
    /// Another place for the sidebar's file, for tests.
    pub sidebar_file: Option<PathBuf>,
    /// What the page called its window last.
    pub title: Option<String>,

    /// Someone hears the page, so what is said of it may cost something.
    pub heard_out: bool,
    /// Words that cannot be seen stay in the list, for a test to read.
    pub keeps_unseen: bool,
    /// The theme the last frame ended in.
    theme: u8,
    /// What assistive technology asks for, in order, and what of it this frame
    /// is to answer.
    pub asked: VecDeque<ActionRequest>,
    pub asking: Option<ActionRequest>,
    pub asked_choice: Option<(Id, usize, usize)>,
    /// The groups around the part being drawn, the innermost last.
    around: Vec<Id>,
    queue: Vec<Event>,
    last: Vec<Region>,
    pointer: Option<Point>,
    hovered: Option<Id>,
    hovered_since: f64,
    /// When the pointer last moved.
    moved_at: f64,
    /// A button went down since. What was pressed needs no explaining.
    pressed_here: bool,
    /// Whether a tooltip showed the frame before; it then stays as the
    /// pointer moves about on its part.
    tipped: bool,
    held: Option<Held>,
    /// When the last press began.
    pressed_at: f64,
    /// It is a finger that presses.
    finger: bool,
    /// The pointer went far enough from the last press for that to be a drag.
    far: bool,
    /// The press whose button came up this frame.
    ended: Option<Held>,
    turned_far: bool,
    pressed: Option<(Button, Point)>,
    clicked: Option<(Id, Button, Point)>,
    double: bool,
    /// The click before this one.
    before: Option<(Id, f64)>,
    focus: Option<Id>,
    focus_moved: bool,
    /// What Tab just took the keyboard from.
    pub tabbed_from: Option<Id>,
    /// The layer the focus is kept in and what had it before, for every
    /// sheet or menu that is open.
    under: Vec<(u8, Option<Id>)>,
    measured: HashMap<Id, Vec<f32>>,
    warmth: HashMap<Id, (f32, f64)>,
}

impl State {
    fn new(text: Text) -> Self {
        Self {
            guard: Some(caught),
            text,
            #[cfg(feature = "wgpu")]
            scenes: None,
            scale: 1.0,
            times: 1.0,
            size: (0.0, 0.0),
            now: 0.0,
            front: false,
            returned: false,
            mods: Mods::default(),
            maximized: false,
            only_screen: false,
            fullscreen: false,
            free: Rect {
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 0.0,
            },
            layer: layer::PAGE,
            sheets: 0,
            sizing: false,
            items: Vec::new(),
            regions: Vec::new(),
            out: Output::default(),
            shot: Shot::None,
            tip: None,
            ring: None,
            tip_shows: None,
            wheel: (0.0, 0.0),
            rolled: 0.0,
            touched: false,
            zoom: 1.0,
            moved: (0.0, 0.0),
            trail: Vec::new(),
            key_moves: Vec::new(),
            keys_held: Vec::new(),
            written: Vec::new(),
            turned: 0.0,
            taken: Vec::new(),
            given: Vec::new(),
            buttons: [false; 3],
            held_keys: [false; 4],
            dropped: Vec::new(),
            files_over: 0,
            reveal: None,
            port: None,
            shown_at: ShownAt::Near,
            scrolls: HashMap::new(),
            tables: HashMap::new(),
            fields: HashMap::new(),
            passages: HashMap::new(),
            selected: None,
            clipboard: Clipboard::default(),
            preedit: String::new(),
            heard: Vec::new(),
            panels: HashMap::new(),
            kept: HashMap::new(),
            settling: HashMap::new(),
            exact: HashMap::new(),
            pane_drag: None,
            carried: None,
            released: false,
            sweep: None,
            ghost: false,
            context: None,
            path: super::menu::Path::default(),
            filter: String::new(),
            sidebar_file: None,
            title: None,
            heard_out: false,
            keeps_unseen: false,
            theme: palette::current_theme(),
            asked: VecDeque::new(),
            asking: None,
            asked_choice: None,
            around: Vec::new(),
            queue: Vec::new(),
            last: Vec::new(),
            pointer: None,
            hovered: None,
            hovered_since: 0.0,
            moved_at: 0.0,
            pressed_here: false,
            tipped: false,
            held: None,
            pressed_at: 0.0,
            finger: false,
            far: false,
            ended: None,
            turned_far: false,
            pressed: None,
            clicked: None,
            double: false,
            before: None,
            focus: None,
            focus_moved: false,
            tabbed_from: None,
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
        !self.queue.is_empty() || !self.asked.is_empty()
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
        self.tipped = self.tip.take().is_some();
        self.tip_shows = None;
        self.reveal = None;
        self.shown_at = ShownAt::Near;
        self.text.next_frame(self.heard_out);
        self.keep_focus_in_front();
        self.take_events();
        self.take_ask();
    }

    /// Takes the events of one frame. A press and its release are never in
    /// the same one, and neither are two clicks, so none is lost however
    /// late the frame is.
    fn take_events(&mut self) {
        self.heard.clear();
        self.pressed = None;
        self.clicked = None;
        self.ended = None;
        self.double = false;
        self.released = false;
        self.returned = false;
        self.turned_far = false;
        self.focus_moved = false;
        self.tabbed_from = None;
        self.wheel = (0.0, 0.0);
        self.rolled = 0.0;
        self.zoom = 1.0;
        self.trail.clear();
        self.turned = 0.0;
        self.taken.clear();
        self.given.clear();
        self.key_moves.clear();
        self.written.clear();
        let from = self.pointer;
        let mut taken = 0;
        while let Some(&event) = self.queue.get(taken) {
            let button = matches!(event, Event::Button(..));
            let done = self.clicked.is_some() || self.ended.is_some();
            // A finger is gone as soon as it is up; what it did comes first.
            let ends = button || matches!(event, Event::Left);
            if ends && done || button && self.pressed.is_some() {
                break;
            }
            // The last of a drag is shown before it ends.
            let dragged = self.held.is_some() && self.pointer != from;
            if matches!(event, Event::Button(_, false)) && dragged {
                break;
            }
            // What was typed is for what had the keyboard then, not for what
            // this one gives it to.
            if self.moves_focus(event) && self.heard.iter().any(|heard| !self.leads_away(heard)) {
                break;
            }
            // Nor is what follows a key that ends the typing for this field.
            let ends = |p: Press| matches!(p.key, Key::Enter | Key::Escape);
            let ended = self.typing() && matches!(event, Event::Key(press) if ends(press));
            taken += 1;
            // An app may act on it late in its frame, past what it changes.
            self.again(Duration::ZERO);
            self.take(event);
            if ended {
                break;
            }
        }
        self.touched = taken > 0;
        self.queue.drain(..taken);
        self.stay_put();
        self.moved = match (from, self.pointer) {
            (Some(from), Some(to)) => (to.x - from.x, to.y - from.y),
            _ => (0.0, 0.0),
        };
        self.point();
    }

    /// A finger that stays where it went down is the secondary button, and
    /// does nothing more when it is taken away.
    fn stay_put(&mut self) {
        if !self.finger || self.far || self.held.is_none() {
            return;
        }
        let left = LONG - (self.now - self.pressed_at);
        if left >= 0.0 {
            // Just past it, or the frame then would still be too early.
            self.again(Duration::from_secs_f64(left + 0.001));
        } else {
            self.lift(Button::Secondary);
        }
    }
    /// What was held is let go, as a press of `button`.
    fn lift(&mut self, button: Button) {
        self.ended = self.held.take().map(|held| Held { button, ..held });
        let on = self.ended.as_ref().and_then(|held| held.on);
        let (Some(on), Some(at)) = (on, self.pointer) else {
            return;
        };
        if self.hit(at) != Some(on) {
            return;
        }
        self.clicked = Some((on, button, at));
        let first = self.before.replace((on, self.now));
        self.double = button == Button::Primary
            && first.is_some_and(|(was, then)| was == on && self.now - then < DOUBLE);
        if self.double {
            self.before = None;
        }
    }

    fn take(&mut self, event: Event) {
        self.note(event);
        match event {
            Event::Moved(at) => {
                self.pointer = Some(at);
                self.moved_at = self.now;
                self.pressed_here = false;
                let gone = |from: Point| (at.x - from.x).hypot(at.y - from.y);
                let far = |held: &Held| gone(held.from) > FAR;
                let was = self.far;
                self.far |= self.held.as_ref().is_some_and(far);
                self.turned_far |= self.far && !was;
                self.trail.push(Trace::Moved(at));
            }
            Event::Left => {
                self.pointer = None;
                self.trail.push(Trace::Gone);
            }
            Event::Front(front) => {
                self.front = front;
                self.returned |= front;
                if !front {
                    self.held = None;
                    self.keys_held.clear();
                    self.trail.push(Trace::Gone);
                }
            }
            Event::Button(button, true) => {
                self.pressed_here = true;
                let Some(at) = self.pointer else { return };
                let on = self.hit(at);
                let kind = |id| self.last.iter().find(|region| region.id == id);
                let takes = |region: &Region| {
                    region.kind.types() || matches!(region.kind, Kind::Capture | Kind::Cells)
                };
                // One that has the keyboard already keeps it.
                let had = |r: &Region| takes(r) || self.focus == Some(r.id);
                self.focus =
                    on.filter(|&id| kind(id).is_some_and(|r| r.enabled && r.focusable && had(r)));
                self.selected = self.selected.filter(|&(id, ..)| on == Some(id));
                self.trail.push(Trace::Pressed(at, button));
                self.far &= self.held.is_some();
                self.pressed = Some((button, at));
                // A second button does not take over the first one's press.
                if self.held.is_none() {
                    self.pressed_at = self.now;
                    self.held = Some(Held {
                        on,
                        button,
                        from: at,
                    });
                }
            }
            Event::Button(button, false) => {
                if let Some(at) = self.pointer {
                    self.trail.push(Trace::Released(at, button));
                }
                if self.held.as_ref().is_none_or(|held| held.button != button) {
                    return;
                }
                self.released |= button == Button::Primary;
                // It may be up before a frame could tell that it stayed.
                let long = self.finger && !self.far && self.now - self.pressed_at > LONG;
                self.lift(if long { Button::Secondary } else { button });
            }
            Event::Finger(on) => self.finger = on,
            Event::Key(press) => {
                if self.moves_focus(event) {
                    self.step_focus(press.mods.shift);
                }
                self.heard.push(Heard::Key(press));
            }
            Event::Text(c) => {
                self.heard.push(Heard::Text(c));
                // What an input method gives at once stays whole.
                match self.written.last_mut() {
                    Some(Typed::Text(words)) => words.push(c),
                    _ => self.written.push(Typed::Text(c.to_string())),
                }
            }
            Event::Move(key) => {
                self.key_moves.push(key);
                self.keys_held.retain(|held| *held != key.key);
                if key.down {
                    self.keys_held.push(key.key);
                }
                // A paste is not typing.
                let pastes = key.key == Key::V && key.command && !key.alt;
                if key.down && !pastes {
                    self.written.push(Typed::Press(key));
                }
            }
            Event::Wheel(across, down) => {
                self.wheel.0 += across;
                self.wheel.1 += down;
                self.rolled += down;
            }
            Event::Zoom(by) => self.zoom *= by,
            Event::Turn(_, _, down) if self.mods.command => self.turned += down,
            Event::Turn(..) | Event::Side { .. } => {}
        }
    }

    /// Keeps an event for a part that takes them all.
    fn note(&mut self, event: Event) {
        self.pass_on(event);
        match event {
            Event::Move(key) => self.taken.push(Taken::Key(key)),
            Event::Text(c) => self.taken.push(Taken::Text(c.to_string())),
            Event::Button(button, down) => {
                let place = match button {
                    Button::Primary => 0,
                    Button::Middle => 1,
                    Button::Secondary => 2,
                };
                self.buttons[place] = down;
                if let Some(at) = self.pointer {
                    self.taken.push(Taken::Button { at, button, down });
                }
            }
            // The system does not say what is let go elsewhere.
            Event::Front(false) => self.buttons = [false; 3],
            _ => {}
        }
    }

    /// Keeps an event for a part that some other engine draws.
    fn pass_on(&mut self, event: Event) {
        let at = self.pointer;
        self.given.extend(match event {
            Event::Moved(at) => Some(Given::Moved(at)),
            Event::Button(button, down) => at.map(|at| Given::Button { at, button, down }),
            Event::Side { forward, down } => at.map(|at| Given::Side { at, forward, down }),
            Event::Turn(by, across, down) => at.map(|at| Given::Wheel {
                at,
                by,
                across,
                down,
            }),
            Event::Text(c) => Some(Given::Text(c.to_string())),
            Event::Move(key) => Some(Given::Key(key)),
            _ => None,
        });
    }

    /// Whether an event takes the keyboard from what has it.
    fn moves_focus(&self, event: Event) -> bool {
        match event {
            Event::Button(_, down) => down,
            Event::Key(press) => {
                let tab = press.key == Key::Tab && !press.mods.command && !press.mods.alt;
                tab && !self.focus_is(Kind::Document) && !self.focus_is(Kind::Cells)
            }
            _ => false,
        }
    }

    /// Whether what was heard is itself what moved the focus.
    fn leads_away(&self, heard: &Heard) -> bool {
        matches!(heard, Heard::Key(press) if self.moves_focus(Event::Key(*press)))
    }

    /// The topmost region at `at`.
    fn hit(&self, at: Point) -> Option<Id> {
        self.last
            .iter()
            .filter(|region| !region.clear && region.holds(at))
            .max_by_key(|region| region.layer)
            .map(|region| region.id)
    }

    /// Where the pointer is on `rect`, unless a sheet, a menu or the like is
    /// over it there.
    pub fn over(&self, rect: Rect) -> Option<Point> {
        let at = self.pointer.filter(|&at| rect.contains(at))?;
        let top = self.last.iter().filter(|region| region.holds(at));
        let top = top.map(|region| region.layer).max();
        top.is_none_or(|top| top <= self.layer).then_some(at)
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
    pub fn front_layer(regions: &[Region]) -> u8 {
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

    /// Gives the keyboard's focus to a part. One on a sheet that only opens now
    /// has it from the start, and what had it before gets it back later.
    pub fn focus_on(&mut self, id: Id) {
        let kept = self.under.last().map_or(layer::PAGE, |&(layer, _)| layer);
        if (layer::SHEET..layer::OVER).contains(&self.layer) && self.layer > kept {
            self.under.push((self.layer, self.focus));
        }
        // Behind a sheet, perhaps one that closes just now, it is also what gets the
        // focus back.
        let own = self.layer;
        if let Some(over) = self.under.iter_mut().find(|(layer, _)| *layer > own) {
            over.1 = Some(id);
        }
        self.focus = Some(id);
        self.again(Duration::ZERO);
    }
    /// Gives a part the keyboard and brings it into sight, as Tab does.
    pub fn bring_focus(&mut self, id: Id) {
        self.focus = Some(id);
        self.focus_moved = true;
    }
    /// The page as it was drawn last.
    pub fn last(&self) -> &[Region] {
        &self.last
    }
    pub fn drop_focus(&mut self) {
        self.focus = None;
        self.again(Duration::ZERO);
    }
    pub fn has_focus(&self, id: Id) -> bool {
        self.focus == Some(id)
    }
    pub fn focus_is(&self, kind: Kind) -> bool {
        let has = |region: &Region| Some(region.id) == self.focus && region.kind == kind;
        self.last.iter().any(has)
    }
    pub fn focus_within(&self, rect: Rect) -> bool {
        let within = |r: &Region| Some(r.id) == self.focus && rect.contains(r.rect.center());
        self.last.iter().any(within)
    }
    fn is_field(&self, id: Id) -> bool {
        let field = |region: &Region| region.kind.types() && region.focusable;
        self.last
            .iter()
            .any(|region| region.id == id && field(region))
    }
    /// Whether a text field takes what is typed.
    pub fn typing(&self) -> bool {
        self.focus.is_some_and(|id| self.is_field(id))
    }
    pub fn focused(&self) -> bool {
        self.focus.is_some()
    }
    /// Whether a press became a drag in this frame.
    pub fn began_to_drag(&self) -> bool {
        self.turned_far
    }
    /// Whether no sheet or menu keeps the keyboard from this layer.
    pub fn in_front(&self) -> bool {
        Self::front_layer(&self.last) <= self.layer
    }
    pub fn menu_open(&self) -> bool {
        Self::front_layer(&self.last) >= layer::MENU
    }

    /// Whether a sheet or a dialog is over the page.
    pub fn modal_open(&self) -> bool {
        let over = layer::SHEET..layer::MENU;
        let sheet = |region: &Region| region.kind == Kind::Ground && over.contains(&region.layer);
        self.last.iter().any(sheet)
    }

    fn step_focus(&mut self, back: bool) {
        self.focus_moved = true;
        let front = Self::front_layer(&self.last);
        let mut stops: Vec<&Region> = self
            .last
            .iter()
            .filter(|region| region.focusable && region.layer >= front)
            .collect();
        stops.sort_by_key(|region| region.layer);
        let at = stops.iter().position(|r| Some(r.id) == self.focus);
        self.tabbed_from = self.focus;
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
        self.take_keys(wanted, key) > 0
    }
    /// How often it was, as a late frame may hear of several.
    pub fn take_keys(&mut self, wanted: &Shortcut, key: Key) -> usize {
        let before = self.heard.len();
        self.heard.retain(|heard| {
            !matches!(heard, Heard::Key(press) if press.key == key && press.mods.fit(wanted))
        });
        self.written.retain(|typed| {
            let Typed::Press(press) = typed else {
                return true;
            };
            let mods = Mods {
                command: press.command,
                shift: press.shift,
                alt: press.alt,
            };
            press.key != key || !mods.fit(wanted)
        });
        before - self.heard.len()
    }

    /// Says of the part put here last whether it is the chosen one.
    pub fn mark(&mut self, chosen: Option<bool>) {
        if let Some(region) = self.regions.last_mut() {
            region.chosen = chosen;
        }
    }

    /// Adds to what is said of a part already on the page.
    pub fn say(&mut self, id: Id, add: impl FnOnce(&mut Said)) {
        let found = self.regions.iter_mut().rev().find(|r| r.id == id);
        if let Some(region) = found {
            add(&mut region.said);
        }
    }
    /// Names a part whose name was not known when it was put on the page.
    pub fn call(&mut self, id: Id, name: &str) {
        if let Some(region) = self.regions.iter_mut().rev().find(|r| r.id == id) {
            name.clone_into(&mut region.name);
        }
    }
    /// Says of the part put on the page last what its tooltip does, where that
    /// is more than its name.
    pub fn about(&mut self, rect: Rect, words: &str) {
        if let Some(region) = self.regions.last_mut().filter(|r| r.whole == rect) {
            region.describe(words);
        }
    }
    /// Says a tip of the parts that came after the first `met`: of the only one,
    /// or of a group around them, which gets the id `own`.
    pub fn about_all(&mut self, met: usize, own: Id, rect: Rect, words: &str) {
        let since = self.regions.iter_mut().skip(met);
        let mut named = since.filter(|r| !r.name.is_empty());
        if let (Some(only), None) = (named.next(), named.next()) {
            only.describe(words);
            return;
        }
        let around = self.around.last().copied().unwrap_or(ROOT);
        let several = self.regions[met..].iter().any(|r| !r.name.is_empty());
        let Some(first) = self.regions.get(met).filter(|_| several).cloned() else {
            return;
        };
        for region in &mut self.regions[met..] {
            if region.parent == around {
                region.parent = own;
            }
        }
        // It comes where the first of them did.
        let mut said = Said::role(Role::Group);
        said.about = Some(words.to_owned());
        self.regions.push(Region {
            id: own,
            rect,
            whole: rect,
            kind: Kind::Group,
            name: String::new(),
            focusable: false,
            clear: true,
            chosen: None,
            parent: around,
            said,
            ..first
        });
    }
    /// Has the parts that came after the first `met` heard as one, and answers
    /// the room they take.
    pub fn as_one(&mut self, met: usize) -> Option<Rect> {
        let since = self.regions.iter_mut().skip(met);
        let places = since.map(|region| {
            region.said.unheard = true;
            region.whole
        });
        places.reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect {
                x,
                y,
                width: a.right().max(b.right()) - x,
                height: a.bottom().max(b.bottom()) - y,
            }
        })
    }
    /// The room the parts after the first `met` take together.
    pub fn room_since(&self, met: usize) -> Rect {
        let since = self.regions.iter().skip(met).map(|region| region.whole);
        let all = since.reduce(|a, b| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            Rect {
                x,
                y,
                width: a.right().max(b.right()) - x,
                height: a.bottom().max(b.bottom()) - y,
            }
        });
        all.unwrap_or_default()
    }
    /// Says a tip of the last part put at exactly `rect`.
    pub fn about_at(&mut self, rect: Rect, words: &str) {
        let there = |r: &&mut Region| r.whole == rect && !r.name.is_empty();
        if let Some(last) = self.regions.iter_mut().rev().find(there) {
            last.describe(words);
        }
    }
    /// The part the keyboard is at.
    pub fn focus(&self) -> Option<Id> {
        self.focus
    }

    /// Puts a region on the page, as much of it as `clip` shows, and says what
    /// is done to it.
    pub fn region(&mut self, region: Region, clip: Rect) -> Response {
        let (id, enabled, region_kind) = (region.id, region.enabled, region.kind);
        if self.ghost {
            return Response::default();
        }
        let whole = region.rect;
        let focusable = region.focusable && enabled;
        self.regions.push(Region {
            focusable,
            layer: self.layer,
            rect: overlap(whole, clip),
            whole,
            parent: self.around.last().copied().unwrap_or(ROOT),
            place: self.regions.len(),
            ..region
        });
        if !enabled {
            return Response::default();
        }
        let focused = focusable && self.focus == Some(id);
        if focused && self.focus_moved {
            self.reveal = Some(whole);
        }
        let over = self.pointer.filter(|_| self.hovered == Some(id));
        let held = self.held.as_ref().is_some_and(|held| held.on == Some(id));
        let click = |wanted| match self.clicked {
            Some((on, button, at)) if on == id && button == wanted => Some(at),
            _ => None,
        };
        let (primary, other) = (click(Button::Primary), click(Button::Secondary));
        let hears = region_kind.types() || matches!(region_kind, Kind::Tree | Kind::Target);
        let key = focused && !hears && self.activating();
        let mut response = Response {
            hover: over,
            held: over.filter(|_| held),
            began: self.pressed.filter(|_| held),
            click: primary,
            other_click: other,
            double: primary.is_some() && self.double,
            drag: self.pointer.filter(|_| held),
            focused,
            key,
        };
        self.answer_ask(id, whole, &mut response);
        response
    }

    /// Enter or Space, pressed anew: one held down does not press a button
    /// over and over.
    fn activating(&mut self) -> bool {
        let presses = |press: &Press| {
            let key = matches!(press.key, Key::Enter | Key::Space);
            key && press.mods.fit(&Shortcut::Plain)
        };
        let key = |heard: &Heard| match heard {
            Heard::Key(press) if presses(press) => Some(*press),
            _ => None,
        };
        let pressed = self.heard.iter().filter_map(key).any(|p| !p.repeat);
        self.heard.retain(|heard| key(heard).is_none());
        pressed
    }

    /// What the press on `id` drags, or the click it came to and where its button
    /// had gone down.
    pub fn pull(&self, id: Id) -> (Option<Pull>, Option<(Button, Point)>) {
        let on = |held: &&Held| held.on == Some(id);
        let held = self.held.as_ref().filter(on);
        let ended = self.ended.as_ref().filter(on);
        if !self.far {
            let clicked = self.clicked.as_ref().is_some_and(|(on, ..)| *on == id);
            let click = ended
                .filter(|_| clicked)
                .map(|held| (held.button, held.from));
            return (None, click);
        }
        let pull = held.or(ended).zip(self.pointer).map(|(press, at)| Pull {
            button: press.button,
            from: press.from,
            at,
            moved: if self.turned_far {
                (at.x - press.from.x, at.y - press.from.y)
            } else {
                self.moved
            },
            began: self.turned_far,
            let_go: held.is_none(),
        });
        (pull, None)
    }
    /// The button that went down on `id` and still is, and where it is now.
    pub fn holds(&self, id: Id) -> Option<(Button, Point)> {
        let held = self.held.as_ref().filter(|held| held.on == Some(id))?;
        Some((held.button, self.pointer?))
    }
    /// Where the press began that drags `id` with the primary button.
    pub fn dragged(&self, id: Id) -> Option<Point> {
        let held = self.held.as_ref().filter(|_| self.far)?;
        (held.on == Some(id) && held.button == Button::Primary).then_some(held.from)
    }
    /// Whether the last press became a drag.
    pub fn went_far(&self) -> bool {
        self.far
    }
    /// Forgets that the last press became a drag, for one that is no press.
    pub fn forget_drag(&mut self) {
        self.far &= self.held.is_some();
    }
    /// Puts a part's region over the ones that came after it.
    pub fn raise(&mut self, id: Id) {
        if let Some(at) = self.regions.iter().position(|region| region.id == id) {
            let region = self.regions.remove(at);
            self.regions.push(region);
        }
    }

    /// Where the pointer is while a button is down, wherever that is.
    pub fn stroke(&self) -> Option<Point> {
        self.pointer.filter(|_| self.held.is_some())
    }
    /// The pointer clicked something this frame.
    pub fn clicked_now(&self) -> bool {
        self.clicked.is_some()
    }
    pub fn pointer_moved(&self) -> bool {
        self.moved_at == self.now
    }
    pub fn pressed_now(&self) -> bool {
        self.pressed.is_some()
    }
    /// Forgets the press under way: the system took the pointer over and will
    /// not say when it is let go.
    pub fn let_go(&mut self) {
        self.held = None;
    }
    /// The part that has everything the person does, if that is `id`.
    pub fn captures(&self, id: Id) -> bool {
        self.focus == Some(id) && self.focus_is(Kind::Capture)
    }
    pub fn pointer(&self) -> Option<Point> {
        self.pointer
    }
    /// What was typed and nothing has taken yet.
    pub fn typed(&self) -> Vec<Input> {
        // Enter belongs to the control that has the focus. A target has no use
        // for it, and the page does.
        let enter = self.focus.is_none() || self.focus_is(Kind::Target);
        let input = |heard: &Heard| match heard {
            Heard::Text(c) => Some(Input::Character(*c)),
            Heard::Key(press) => match press.key {
                Key::Enter if !enter => None,
                key @ (Key::Enter | Key::Backspace | Key::Escape | Key::Delete) => {
                    Some(Input::Press(key))
                }
                _ => None,
            },
        };
        self.heard.iter().filter_map(input).collect()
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

    /// Has a part measured anew.
    pub fn forget(&mut self, id: Id) {
        self.out.unsettled = true;
        self.measured.remove(&id);
    }

    /// How far a control has warmed to the pointer, from 0 to 1.
    pub fn warmth(&mut self, id: Id, over: bool) -> f32 {
        if over {
            self.out.cursor = Cursor::Hand;
        }
        self.glide(id, over)
    }
    /// How far something is on its way between two states, from 0 to 1.
    pub fn glide(&mut self, id: Id, over: bool) -> f32 {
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
        warmth
    }

    /// Shows `words` at once, for what the person needs to know now.
    pub fn explain(&mut self, rect: Rect, words: &str) {
        self.tip = Some((rect, words.to_owned()));
    }
    /// Shows `words` once the pointer has rested on `rect` for a while.
    pub fn tip(&mut self, rect: Rect, words: &str) {
        const REST: f64 = 0.5;
        if self.pressed_here {
            return;
        }
        let since = if self.tipped {
            self.hovered_since
        } else {
            self.hovered_since.max(self.moved_at)
        };
        let rested = self.now - since;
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
        if self.held.is_none() {
            self.carried = None;
        }
        // A stable sort: within a layer, later still covers earlier.
        self.items.sort_by_key(|item| item.layer);
        // What was drawn before the theme changed has the old one. Most apps
        // set theirs every frame, which by itself is no reason for another.
        let theme = palette::current_theme();
        if std::mem::replace(&mut self.theme, theme) != theme {
            self.again(Duration::ZERO);
        }
        // What a sheet covered answers the pointer again, or no longer does.
        if Self::front_layer(&self.regions) != Self::front_layer(&self.last) {
            self.again(Duration::ZERO);
        }
        self.tidy();
        std::mem::take(&mut self.out)
    }
    /// Forgets what was typed in a field that is gone, and words that are.
    pub fn tidy(&mut self) {
        let regions = &self.regions;
        self.fields
            .retain(|id, field| field.stays || regions.iter().any(|region| region.id == *id));
        self.passages
            .retain(|id, _| regions.iter().any(|region| region.id == *id));
    }

    /// Changes places with what another page of this window remembers. Two
    /// pages name their parts alike, and each has its own.
    fn drawn(&self) -> Drawn {
        Drawn {
            port: self.port,
            free: self.free,
            layer: self.layer,
            sheets: self.sheets,
            sizing: self.sizing,
            ghost: self.ghost,
            items: self.items.len(),
            regions: self.regions.len(),
            around: self.around.len(),
        }
    }
    fn back_to(&mut self, drawn: Drawn) {
        (self.port, self.free) = (drawn.port, drawn.free);
        (self.layer, self.sheets) = (drawn.layer, drawn.sheets);
        (self.sizing, self.ghost) = (drawn.sizing, drawn.ghost);
        self.items.truncate(drawn.items);
        self.regions.truncate(drawn.regions);
        self.around.truncate(drawn.around);
        (self.tip, self.tip_shows, self.ring) = (None, None, None);
    }
    pub fn swap(&mut self, other: &mut Remembered) {
        use std::mem::swap;
        swap(&mut self.scrolls, &mut other.scrolls);
        swap(&mut self.tables, &mut other.tables);
        swap(&mut self.fields, &mut other.fields);
        swap(&mut self.passages, &mut other.passages);
        swap(&mut self.panels, &mut other.panels);
        swap(&mut self.kept, &mut other.kept);
        swap(&mut self.settling, &mut other.settling);
        swap(&mut self.exact, &mut other.exact);
        swap(&mut self.measured, &mut other.measured);
        swap(&mut self.warmth, &mut other.warmth);
    }
}

/// What the parts of one page keep between its frames.
#[derive(Default)]
pub struct Remembered {
    scrolls: HashMap<Id, Scrolled>,
    tables: HashMap<Id, Memory>,
    fields: HashMap<Id, Editor>,
    passages: HashMap<Id, Passage>,
    panels: HashMap<Id, f32>,
    kept: HashMap<Id, f32>,
    settling: HashMap<Id, (i32, bool)>,
    exact: HashMap<Id, f64>,
    measured: HashMap<Id, Vec<f32>>,
    warmth: HashMap<Id, (f32, f64)>,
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
    /// Runs `act`, something of an app. If it fails and the machine can go on, this
    /// takes back what it drew and answers what it said.
    pub fn guarded(&self, act: impl FnOnce()) -> Option<String> {
        let (guard, drawn) = self.with(|s| (s.guard, s.drawn()));
        let Some(guard) = guard else {
            act();
            return None;
        };
        let mut act = Some(act);
        let failed = guard(&mut || {
            if let Some(act) = act.take() {
                act();
            }
        });
        if failed.is_some() {
            self.with(|s| s.back_to(drawn));
        }
        failed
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
    /// Draws a frame of a window with this many pixels until its parts have the
    /// sizes they were laid out for, so a half-settled page is never shown.
    /// `screen` is the system's pixels in a point.
    pub fn settled(
        &self,
        pixels: (f32, f32),
        screen: f32,
        now: f64,
        mut draw: impl FnMut(&Self),
    ) -> Output {
        const TRIES: usize = 4;
        let mut asked = Output::default();
        for _ in 0..TRIES {
            let scale = screen * self.with(|s| s.times);
            let points = (pixels.0 / scale, pixels.1 / scale);
            asked = self.frame(points, scale, now, &mut draw).after(asked);
            if !asked.unsettled {
                break;
            }
        }
        asked
    }
    /// Runs `draw` with everything it draws on `layer`. What comes over the page
    /// is in no part of it.
    pub fn on_layer<R>(&self, layer: u8, draw: impl FnOnce() -> R) -> R {
        let (before, around) = self.with(|s| {
            let layer = std::mem::replace(&mut s.layer, layer);
            (layer, std::mem::take(&mut s.around))
        });
        let result = draw();
        self.with(|s| (s.layer, s.around) = (before, around));
        result
    }
    /// Runs `draw` with everything it draws in a group, for who hears the page.
    pub fn group<R>(
        &self,
        id: Id,
        role: Role,
        name: &str,
        rect: Rect,
        draw: impl FnOnce() -> R,
    ) -> R {
        let region = Region {
            id,
            rect,
            layer: 0,
            kind: Kind::Group,
            name: name.to_owned(),
            enabled: true,
            focusable: false,
            clear: true,
            chosen: None,
            whole: rect,
            parent: ROOT,
            place: 0,
            said: Said::role(role),
        };
        self.with(|s| s.region(region, rect));
        self.inside(id, draw)
    }
    /// Runs `draw` with everything it draws in a part that is on the page
    /// already, for who hears it.
    pub fn inside<R>(&self, id: Id, draw: impl FnOnce() -> R) -> R {
        self.with(|s| s.around.push(id));
        let result = draw();
        self.with(|s| s.around.pop());
        result
    }
}
