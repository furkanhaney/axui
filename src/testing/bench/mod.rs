//! An app on a bench: run without a window, pressed and typed at, and asked
//! what it shows, what a screen reader hears and what it did.
//!
//! Nothing here names the toolkit underneath, so a suite written to it keeps
//! working whatever draws the app.
//!
//! ```no_run
//! # use axui::app::hosted::{App, Context};
//! # struct Notes;
//! # impl App for Notes { fn frame(&mut self, _: &Context<'_>) {} }
//! use axui::testing::bench::Setup;
//! let mut bench = Setup::new().size(800.0, 600.0).start(|_host| Notes);
//! bench.press("New note");
//! bench.focus("Title");
//! bench.type_text("Milk");
//! assert!(bench.shows("Milk"));
//! ```
//!
//! With the feature `own-backend` it runs on Axui's own backend, as an app
//! does, unless `AXUI_BACKEND=egui` says otherwise.
#[cfg(test)]
mod alike_tests;
#[cfg(feature = "egui")]
mod desktop;
mod heard;
#[cfg(test)]
mod list_tests;
#[cfg(feature = "own-backend")]
mod own;
mod part;
#[cfg(test)]
mod store_tests;
#[cfg(test)]
mod strip_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod work_tests;

use crate::app::hosted::shelf::on_a_bench;
use crate::app::hosted::{App, Context, Host, Image, Key, Registration, Shortcut};
use crate::app::runtime::{AppSpec, Harness};
use crate::app::store::Store;
use crate::design::icons::Icon;
use crate::design::theme::Theme;
use crate::design::typography::Token;
use crate::surface::{Point, Rect};
pub use crate::testing::accessibility::TreeUpdate;
pub use part::{Kind, Painted, Part, Picture};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

/// What an app saved, by its keys.
pub type Values = BTreeMap<String, String>;

/// The buttons of a mouse a page can tell apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    Main,
    /// The one that opens a menu.
    Other,
    Middle,
    /// The ones at the side.
    Back,
    Forward,
}

/// What the app asked of its window or of the system.
#[derive(Clone, Debug, PartialEq)]
pub enum Did {
    Copied(String),
    /// A picture of this many pixels, across and down.
    CopiedImage(usize, usize),
    /// An address for the person's browser.
    Opened(String),
    /// The window is to close.
    Closed,
    /// It was asked to close and stays.
    StayedOpen,
    Fullscreen(bool),
    /// The person has hold of the window and moves it.
    DraggedWindow,
    Titled(String),
    /// It wants a picture of itself, for a file.
    AskedForPicture,
}

/// Words as they were drawn, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub words: String,
    pub rect: Rect,
    /// The part of the page that could show them. They are cut off outside it.
    pub clip: Rect,
}
impl Drawn {
    /// Whether any of it can be seen.
    pub fn seen(&self) -> bool {
        let (a, b) = (self.rect, self.clip);
        a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
    }
}

/// Why the person cannot tell which part has the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusFault {
    /// There is no ring around it.
    NoRing,
    /// Nothing of it can be seen on the page.
    OffPage,
    /// Something much larger was painted over it.
    Covered,
}

/// Anything that was painted, as far as it can be seen.
#[derive(Clone, Copy)]
struct Layer {
    rect: Rect,
    /// Only an outline, which hides nothing behind it.
    hollow: bool,
}

/// One thing that happens to the app.
#[derive(Clone, Debug)]
enum Act {
    Point(Point),
    /// The pointer left the window.
    Leave,
    Button(Mouse, bool),
    /// A finger comes down here, or is taken away.
    Finger(Point, bool),
    /// In points, the way the content moves.
    Wheel(f32, f32),
    Key(Key, bool),
    Text(String),
    Paste(String),
    /// Two fingers that move apart, by this factor.
    Pinch(f32),
    /// Presses the part of this number, as a screen reader does.
    Press(u64),
    /// Brings the part of this number into view.
    Reveal(u64),
    Focus(u64),
    Drop(Vec<PathBuf>),
    /// This many files are held over the window.
    Over(usize),
    /// The window got the keyboard.
    Activate,
    /// Another window got it.
    Deactivate,
    AskToClose,
    Fullscreen(bool),
    /// These keys are down from here on in this frame.
    Hold(Shortcut),
}

/// What a frame left behind.
#[derive(Default)]
struct Seen {
    parts: Vec<Part>,
    drawn: Vec<Drawn>,
    painted: Vec<Painted>,
    pictures: Vec<Picture>,
    copied: Option<Image>,
    /// From the back to the front.
    layers: Vec<Layer>,
    /// The page as it is handed to a screen reader.
    tree: Option<TreeUpdate>,
    did: Vec<Did>,
    /// How soon it asked to be drawn again, if at all.
    again: Option<Duration>,
}

/// What runs the app: one for each backend.
trait Driver<A> {
    fn frame(&mut self, acts: Vec<Act>, held: Shortcut, size: (f32, f32), now: f64) -> Seen;
    /// A frame of the window while another page is in front of this one.
    fn behind(&mut self, size: (f32, f32), now: f64) -> Seen;
    /// The host brings the page back to the front.
    fn in_front(&mut self);
    fn wear(&mut self, theme: Theme);
    fn exit(&mut self);
    fn app(&self) -> &A;
    fn app_mut(&mut self) -> &mut A;
    fn save(&mut self) -> Values;
    fn menu(&mut self, id: &str);
    fn menus(&self) -> Vec<String>;
    fn dirty(&self) -> bool;
    fn mark(&self) -> Option<Icon>;
    fn has_letter(&self, style: Token, letter: char) -> bool;
    fn font_families(&self) -> BTreeMap<String, Vec<String>>;
}

/// How a [`Bench`] is set up. Say what the app needs, then start it.
#[derive(Default)]
pub struct Setup {
    size: Option<(f32, f32)>,
    saved: Values,
    window: Option<AppSpec>,
    store: Option<Store>,
    /// Runs it on Axui's own backend, not on the desktop's.
    #[cfg(feature = "own-backend")]
    own: bool,
}
impl Setup {
    pub fn new() -> Self {
        Self {
            #[cfg(feature = "own-backend")]
            own: crate::app::hosted::own::wanted(),
            ..Self::default()
        }
    }
    /// The window's size in points. It is 1000 by 700 if nothing says so.
    pub fn size(self, width: f32, height: f32) -> Self {
        let size = Some((width, height));
        Self { size, ..self }
    }
    /// What an earlier run saved: see [`Bench::save`].
    pub fn saved(self, saved: Values) -> Self {
        Self { saved, ..self }
    }
    /// What the app finds in its store. Keep a copy to look at it, or to have
    /// saves fail. Without this it is empty; it never reaches the person's.
    pub fn store(self, store: Store) -> Self {
        let store = Some(store);
        Self { store, ..self }
    }
    /// Puts Axui's title bar and menus around the app, as [`run`] does. Without
    /// it only the page is there. The bar follows no settings of the person's.
    ///
    /// [`run`]: crate::app::hosted::run
    pub fn window(self, spec: AppSpec) -> Self {
        let window = Some(spec);
        Self { window, ..self }
    }
    /// Starts the app and draws it until it has settled.
    pub fn start<A: App + 'static>(self, make: impl FnOnce(&Host<'_>) -> A) -> Bench<A> {
        on_a_bench(self.store);
        #[cfg(feature = "own-backend")]
        if self.own || cfg!(not(feature = "egui")) {
            return Bench::running(own::start(self.saved, self.window, make), self.size);
        }
        #[cfg(feature = "egui")]
        return Bench::running(
            Box::new(desktop::start(self.saved, self.window, make)),
            self.size,
        );
        #[cfg(not(feature = "egui"))]
        unreachable!("without the desktop's toolkit, a bench runs on Axui's own backend");
    }
    /// Starts what an app enters in a host's list, as a host does: as a guest,
    /// with `args` to open.
    pub fn open(
        self,
        registration: impl Into<Registration>,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Bench<Guest>, String> {
        on_a_bench(self.store);
        #[cfg(feature = "own-backend")]
        if self.own || cfg!(not(feature = "egui")) {
            let driver = own::open(self.saved, registration.into(), harness, args)?;
            return Ok(Bench::running(driver, self.size));
        }
        #[cfg(feature = "egui")]
        return desktop::open(self.saved, registration.into(), harness, args)
            .map(|driver| Bench::running(Box::new(driver), self.size));
        #[cfg(not(feature = "egui"))]
        unreachable!("without the desktop's toolkit, a bench runs on Axui's own backend");
    }
    /// A page of its own around a part that is tested alone. `state` is what
    /// it changes: see [`Page`].
    pub fn page<S: 'static>(self, state: S, draw: fn(&mut S, &Context<'_>)) -> Bench<Page<S>> {
        self.start(|_| Page { state, draw })
    }
}

/// An app that only its registration knows, so a test sees it from outside.
#[derive(Debug)]
pub struct Guest(());

/// The app of [`Setup::page`].
pub struct Page<S> {
    pub state: S,
    draw: fn(&mut S, &Context<'_>),
}
impl<S> App for Page<S> {
    fn frame(&mut self, ctx: &Context<'_>) {
        (self.draw)(&mut self.state, ctx);
    }
}

fn rect_of(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn shared(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (right, bottom) = (a.right().min(b.right()), a.bottom().min(b.bottom()));
    rect_of(x, y, (right - x).max(0.0), (bottom - y).max(0.0))
}

fn area(rect: Rect) -> f32 {
    rect.width * rect.height
}

fn focus_faults(rect: Rect, seen: &Seen, size: (f32, f32)) -> Vec<FocusFault> {
    let accent = crate::design::palette::current().accent;
    let accent = accent.to_srgba_unmultiplied();
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let around = |r: Rect| r.x <= x && x <= r.right() && r.y <= y && y <= r.bottom();
    let ringed = seen.painted.iter().any(|painted| {
        let ring = |(color, width)| color == accent && width >= 2.0 - f32::EPSILON;
        painted.line.is_some_and(ring) && around(painted.rect)
    });
    let mut faults = Vec::new();
    if !ringed {
        faults.push(FocusFault::NoRing);
    }
    // What is much larger is not its own paint: a card, or the page's ground.
    let foreign = |layer: &&Layer| area(layer.rect) >= 4.0 * area(rect).max(1.0);
    let over = seen
        .layers
        .iter()
        .filter(|layer| area(shared(layer.rect, rect)) > 0.0 && !(layer.hollow && foreign(layer)));
    let on_page = shared(rect, rect_of(0.0, 0.0, size.0, size.1));
    match over.last() {
        Some(_) if area(on_page) <= 0.0 => faults.push(FocusFault::OffPage),
        Some(top) if foreign(&top) => faults.push(FocusFault::Covered),
        Some(_) => {}
        None => faults.push(FocusFault::OffPage),
    }
    faults
}

/// How long one frame lasts for the app, in seconds. Two clicks some frames
/// apart are two clicks, and what glides has arrived when it has settled.
const PACE: f64 = 0.25;
/// The fewest and the most frames for the page to settle in. One that always
/// moves never does.
const SETTLE: (usize, usize) = (3, 8);

/// An app without a window. See the [module](self).
pub struct Bench<A> {
    driver: Box<dyn Driver<A>>,
    size: (f32, f32),
    held: Shortcut,
    now: f64,
    seen: Seen,
    did: Vec<Did>,
    copied: Option<Image>,
    /// What has happened so far in a frame of [`Bench::at_once`].
    gathered: Option<Vec<Act>>,
    hidden: bool,
}

impl<A> Bench<A> {
    fn running(driver: Box<dyn Driver<A>>, size: Option<(f32, f32)>) -> Self {
        let mut bench = Self {
            driver,
            size: size.unwrap_or((1000.0, 700.0)),
            held: Shortcut::Plain,
            now: 0.0,
            seen: Seen::default(),
            did: Vec::new(),
            copied: None,
            gathered: None,
            hidden: false,
        };
        bench.settle();
        bench
    }
    pub fn app(&self) -> &A {
        self.driver.app()
    }
    /// The app, to change by hand. Draw a frame for the change to show.
    pub fn app_mut(&mut self) -> &mut A {
        self.driver.app_mut()
    }

    /// Draws one frame.
    pub fn step(&mut self) {
        self.show(Vec::new());
    }
    /// Draws one frame that comes this long after the last, in seconds: for a
    /// page that moves by the clock. Other frames are a quarter second apart.
    pub fn step_after(&mut self, seconds: f64) {
        self.now += seconds - PACE;
        self.step();
    }
    /// Draws `count` frames.
    pub fn steps(&mut self, count: usize) {
        for _ in 0..count {
            self.step();
        }
    }
    /// Draws until the page stops asking for more frames, within reason.
    /// Everything that acts on the page ends with this.
    pub fn settle(&mut self) {
        if self.gathered.is_some() {
            return;
        }
        let (least, most) = SETTLE;
        for count in 1..=most {
            self.step();
            if count >= least && self.settled() {
                break;
            }
        }
    }
    /// Draws and waits until `done`, for work on another thread. Panics after
    /// about ten seconds; `what` says what was waited for.
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        for _ in 0..2000 {
            self.step();
            if done(self) {
                self.settle();
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("waited in vain for {what}");
    }
    /// All that `act` does happens within one frame, as when the person is
    /// faster than the screen. Nothing it does can be seen before it ends.
    pub fn at_once(&mut self, act: impl FnOnce(&mut Self)) {
        self.gathered = Some(Vec::new());
        act(self);
        let acts = self.gathered.take().unwrap_or_default();
        self.show(acts);
        self.settle();
    }
    fn act(&mut self, act: Act) {
        match &mut self.gathered {
            Some(acts) => acts.push(act),
            None => self.show(vec![act]),
        }
    }
    fn show(&mut self, acts: Vec<Act>) {
        self.now += PACE;
        let mut seen = if self.hidden {
            assert!(acts.is_empty(), "a hidden page cannot be used: {acts:?}");
            self.driver.behind(self.size, self.now)
        } else {
            self.driver.frame(acts, self.held, self.size, self.now)
        };
        self.did.append(&mut seen.did);
        self.copied = seen.copied.take().or(self.copied.take());
        self.seen = seen;
    }
    fn acts(&mut self, acts: impl IntoIterator<Item = Act>) {
        for act in acts {
            self.act(act);
        }
        self.settle();
    }

    /// Every part a screen reader hears, in the page's order.
    pub fn parts(&self) -> &[Part] {
        &self.seen.parts
    }
    /// The parts called exactly `name`.
    pub fn named(&self, name: &str) -> Vec<Part> {
        let named = self.parts().iter().filter(|part| part.name == name);
        named.cloned().collect()
    }
    /// The parts whose name has `words` in it.
    pub fn containing(&self, words: &str) -> Vec<Part> {
        let some = self.parts().iter().filter(|part| part.name.contains(words));
        some.cloned().collect()
    }
    /// The one part called `name`. Words that only stand beside a control and
    /// name it do not count as another. Panics if there is none, or several.
    /// A dialog gives way to what it is named after, such as its button.
    #[track_caller]
    pub fn part(&self, name: &str) -> Part {
        let mut named = self.named(name);
        if named.iter().any(|part| part.kind != Kind::Words) {
            named.retain(|part| part.kind != Kind::Words);
        }
        if named.len() > 1 {
            named.retain(|part| part.kind != Kind::Dialog);
        }
        match named.len() {
            1 => named.remove(0),
            0 => panic!("nothing is called {name:?}. There is: {}", self.roll()),
            _ => panic!("more than one is called {name:?}: {named:#?}"),
        }
    }
    /// Whether anything is called exactly `name`.
    pub fn has(&self, name: &str) -> bool {
        self.parts().iter().any(|part| part.name == name)
    }
    /// The part with the keyboard. None if the page itself has it.
    pub fn focused(&self) -> Option<&Part> {
        self.parts().iter().find(|part| part.focused)
    }
    fn roll(&self) -> String {
        let names = self.parts().iter().map(|part| part.name.as_str());
        let names: Vec<_> = names.filter(|name| !name.is_empty()).collect();
        names.join(" | ")
    }

    /// Everything written on the page, in the order it was drawn.
    pub fn drawn(&self) -> &[Drawn] {
        &self.seen.drawn
    }
    /// Every box painted on the page, from the back to the front.
    pub fn painted(&self) -> &[Painted] {
        &self.seen.painted
    }
    /// Every [`Image`] on the page, from the back to the front.
    pub fn pictures(&self) -> &[Picture] {
        &self.seen.pictures
    }
    /// The page as a screen reader gets it, for the checks in
    /// [`accessibility`](crate::testing::accessibility).
    pub fn tree(&self) -> &TreeUpdate {
        self.seen
            .tree
            .as_ref()
            .expect("every frame describes itself")
    }
    /// Why the person cannot tell that the part with the keyboard has it, as
    /// WCAG 2.4.7 and 2.4.11 ask. Panics if no part has it.
    pub fn focus_faults(&self) -> Vec<FocusFault> {
        let part = self.focused().expect("no part has the keyboard");
        focus_faults(part.rect, &self.seen, self.size)
    }
    /// What a person cannot reach or read on a page of this size: controls and
    /// words that leave it, controls over each other or without a name. A page
    /// that scrolls has some.
    pub fn fit_faults(&self) -> Vec<String> {
        heard::fit_faults(self.tree(), self.size)
    }
    /// Whether `words` can be seen somewhere, in one run of text.
    pub fn shows(&self, words: &str) -> bool {
        let mut seen = self.drawn().iter().filter(|drawn| drawn.seen());
        seen.any(|drawn| drawn.words.contains(words))
    }

    /// Clicks the one part called `name`.
    #[track_caller]
    pub fn press(&mut self, name: &str) {
        let part = self.part(name);
        self.press_part(&part);
    }
    /// Clicks a part that was looked up, for one of several with a name.
    pub fn press_part(&mut self, part: &Part) {
        let at = self.at_hand(part).rect.center();
        self.click(at);
    }
    /// Opens the menu of the part called `name` with the other button.
    #[track_caller]
    pub fn press_other(&mut self, name: &str) {
        let part = self.part(name);
        let at = self.at_hand(&part).rect.center();
        self.click_with(Mouse::Other, at);
    }
    /// Gives the part called `name` the keyboard.
    #[track_caller]
    pub fn focus(&mut self, name: &str) {
        let part = self.part(name);
        self.focus_part(&part);
    }
    /// Gives a part that was looked up the keyboard.
    /// Presses a part as a screen reader does, without the pointer.
    pub fn press_aloud(&mut self, part: &Part) {
        self.acts([Act::Press(part.own)]);
    }
    pub fn focus_part(&mut self, part: &Part) {
        self.acts([Act::Focus(part.own)]);
    }
    /// Scrolls the part called `name` into view.
    #[track_caller]
    pub fn reveal(&mut self, name: &str) {
        let own = self.part(name).own;
        self.acts([Act::Reveal(own)]);
    }
    /// The part, scrolled into the window if it is outside it.
    fn at_hand(&mut self, part: &Part) -> Part {
        let window = rect_of(0.0, 0.0, self.size.0, self.size.1);
        if window.contains(part.rect.center()) {
            return part.clone();
        }
        self.acts([Act::Reveal(part.own)]);
        let now = self.parts().iter().find(|now| now.own == part.own);
        now.unwrap_or(part).clone()
    }

    pub fn click(&mut self, at: Point) {
        self.click_with(Mouse::Main, at);
    }
    pub fn click_with(&mut self, button: Mouse, at: Point) {
        self.acts([
            Act::Point(at),
            Act::Button(button, true),
            Act::Button(button, false),
        ]);
    }
    /// Two clicks as one.
    pub fn double_click(&mut self, at: Point) {
        self.act(Act::Point(at));
        // As fast as a person's, whatever a frame lasts.
        for down in [true, false, true, false] {
            self.now -= PACE * 0.9;
            self.act(Act::Button(Mouse::Main, down));
        }
        self.settle();
    }
    /// Touches the screen and takes the finger away after so many seconds. One
    /// that stays put a while is the secondary button.
    pub fn touch(&mut self, at: Point, seconds: f64) {
        self.act(Act::Finger(at, true));
        // As often as a page is drawn that waits for it.
        for _ in 0..(seconds / 0.1).round() as usize {
            self.step_after(0.1);
        }
        self.acts([Act::Finger(at, false)]);
    }
    /// Puts a finger on the screen and leaves it there.
    #[cfg(test)]
    fn touch_down(&mut self, at: Point) {
        self.act(Act::Finger(at, true));
    }
    /// A long touch on a machine too busy to draw meanwhile.
    #[cfg(test)]
    fn touch_late(&mut self, at: Point) {
        self.touch_down(at);
        self.now += 2.0;
        self.acts([Act::Finger(at, false)]);
    }
    /// Rests the pointer at a place.
    pub fn point_at(&mut self, at: Point) {
        self.acts([Act::Point(at)]);
    }
    /// Takes the pointer out of the window.
    pub fn leave(&mut self) {
        self.acts([Act::Leave]);
    }
    /// Presses a button where the pointer is and holds it.
    pub fn hold(&mut self, button: Mouse) {
        self.acts([Act::Button(button, true)]);
    }
    pub fn let_go(&mut self, button: Mouse) {
        self.acts([Act::Button(button, false)]);
    }
    /// Drags from one place to another, by way of some between.
    pub fn drag(&mut self, from: Point, to: Point) {
        self.act(Act::Point(from));
        self.act(Act::Button(Mouse::Main, true));
        for step in 1..=4 {
            let part = step as f32 / 4.0;
            let (x, y) = (to.x - from.x, to.y - from.y);
            let at = Point::new(from.x + x * part, from.y + y * part);
            self.act(Act::Point(at));
        }
        self.acts([Act::Button(Mouse::Main, false)]);
    }
    /// Turns the wheel where the pointer is. The content moves by `x` and `y`
    /// points, so a negative `y` shows what is further down.
    pub fn wheel(&mut self, x: f32, y: f32) {
        self.acts([Act::Wheel(x, y)]);
    }

    /// Presses a key and lets it go. It types nothing: see [`Self::type_text`].
    /// Moves two fingers apart where the pointer is, or together when `factor`
    /// is less than 1.
    pub fn pinch(&mut self, factor: f32) {
        self.acts([Act::Pinch(factor)]);
    }
    /// A key goes down and stays down, until [`Self::key_up`].
    pub fn key_down(&mut self, key: Key) {
        self.acts([Act::Key(key, true)]);
    }
    pub fn key_up(&mut self, key: Key) {
        self.acts([Act::Key(key, false)]);
    }
    pub fn key(&mut self, held: Shortcut, key: Key) {
        self.holding(held, |bench| {
            bench.acts([Act::Key(key, true), Act::Key(key, false)]);
        });
    }
    /// Keeps Shift, Command or Alt down while `act` happens, such as a click.
    pub fn holding(&mut self, held: Shortcut, act: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.held, held);
        if let Some(acts) = &mut self.gathered {
            acts.push(Act::Hold(held));
        }
        act(self);
        self.held = before;
        if let Some(acts) = &mut self.gathered {
            acts.push(Act::Hold(before));
        }
    }
    /// Types into whatever has the keyboard.
    pub fn type_text(&mut self, text: &str) {
        self.acts([Act::Text(text.to_owned())]);
    }
    /// Clicks the field called `name`, chooses all of it and types `text`.
    #[track_caller]
    pub fn fill(&mut self, name: &str, text: &str) {
        self.press(name);
        self.key(Shortcut::Command, Key::A);
        self.key(Shortcut::Plain, Key::Delete);
        self.type_text(text);
    }
    pub fn paste(&mut self, text: &str) {
        self.acts([Act::Paste(text.to_owned())]);
    }
    /// Drops files where the pointer is.
    pub fn drop_files(&mut self, files: Vec<PathBuf>) {
        self.acts([Act::Drop(files)]);
    }
    /// Holds this many files over the window, to drop there or, with 0, to
    /// take away again.
    pub fn hold_files(&mut self, count: usize) {
        self.acts([Act::Over(count)]);
    }

    /// The window comes to the front.
    pub fn activate(&mut self) {
        self.acts([Act::Activate]);
    }
    /// Another window comes to the front. This one is still drawn.
    pub fn deactivate(&mut self) {
        self.acts([Act::Deactivate]);
    }
    /// Another page comes in front of this one, as in a host with tabs: only
    /// its work in the background goes on. It shows nothing until
    /// [`Self::unhide`].
    pub fn hide(&mut self) {
        self.hidden = true;
        self.settle();
    }
    pub fn unhide(&mut self) {
        self.hidden = false;
        self.driver.in_front();
        self.settle();
    }
    /// Puts another theme on, as when the person changes it in the settings.
    pub fn wear(&mut self, theme: Theme) {
        self.driver.wear(theme);
        self.settle();
    }
    /// Whether the page stopped asking for frames, or [`Self::settle`] gave up.
    pub fn settled(&self) -> bool {
        self.seen.again != Some(Duration::ZERO)
    }
    /// How soon the page wants its next frame, if nothing happens before.
    pub fn next_frame(&self) -> Option<Duration> {
        self.seen.again
    }
    /// The person closes the window. [`Self::did`] says what came of it.
    pub fn ask_to_close(&mut self) {
        self.acts([Act::AskToClose]);
    }
    /// The window is made to fill the screen, or no longer does.
    pub fn fullscreen(&mut self, on: bool) {
        self.acts([Act::Fullscreen(on)]);
    }
    pub fn resize(&mut self, width: f32, height: f32) {
        self.size = (width, height);
        self.settle();
    }
    /// What the app asked for since this was last asked.
    pub fn did(&mut self) -> Vec<Did> {
        std::mem::take(&mut self.did)
    }
    /// What was copied last, if anything since [`Self::did`] was asked.
    pub fn copied(&self) -> Option<&str> {
        self.did.iter().rev().find_map(|did| match did {
            Did::Copied(text) => Some(text.as_str()),
            _ => None,
        })
    }
    /// The picture that was copied last, for its pixels.
    pub fn copied_image(&self) -> Option<&Image> {
        self.copied.as_ref()
    }
    /// The window ends, and the app with it: what it does last is done.
    pub fn exit(mut self) {
        self.driver.exit();
    }
    /// Has the app save, and gives what it saved: see [`Setup::saved`].
    pub fn save(&mut self) -> Values {
        self.driver.save()
    }
    /// The names of what the app has in its menus, or their labels where they
    /// have no name.
    pub fn menus(&self) -> Vec<String> {
        self.driver.menus()
    }
    /// The letters of `text` that no font at hand can draw in this style.
    pub fn missing_letters(&self, style: Token, text: &str) -> Vec<char> {
        let letters = text.chars().filter(|letter| !letter.is_whitespace());
        let missing = letters.filter(|letter| !self.driver.has_letter(style, *letter));
        missing.collect()
    }
    /// The fonts at hand by the name of their family, in the order they are
    /// tried for a letter.
    pub fn font_families(&self) -> BTreeMap<String, Vec<String>> {
        self.driver.font_families()
    }
    /// Whether a host would say that closing the app loses something.
    pub fn dirty(&self) -> bool {
        self.driver.dirty()
    }
    /// The picture beside the menus, if the app has its own.
    pub fn mark(&self) -> Option<Icon> {
        self.driver.mark()
    }
    /// Chooses from the app's menus by the name it goes by, not by its label.
    pub fn choose(&mut self, id: &str) {
        self.driver.menu(id);
        self.settle();
    }
}
