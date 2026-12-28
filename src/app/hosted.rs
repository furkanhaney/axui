//! The app interface Axui owns, for pages in a window. Nothing here or in
//! `parts` names the toolkit underneath: every call goes through `backend`'s
//! traits, and `desktop` is the one that implements them today.
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::runtime::Harness;
use crate::app::sharing::{Shared, Wanted};
use crate::app::store::{Cache, Media, Store};
use crate::components::menu::Menu;
use crate::components::search;
use crate::components::shell::{Facet, ShellEvent, ShellState};
use crate::components::tabs::TabRailResponse;
use crate::components::{DialogFooter, ToolbarActionKind};
use crate::design::icons::Icon;
use crate::design::{theme::Theme, typography::Token};
use crate::surface::{
    Canvas, Grab, Ink, Pictures, Point, Pointer, Readout, Rect, Stroke, Surface, Tile,
};
use crate::text::strings::Lang;
use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

mod backend;
mod caught;
#[cfg(feature = "egui")]
mod desktop;
mod gate;
mod gauges;
#[cfg(feature = "wgpu")]
mod gpu;
mod guests;
mod image;
mod listing;
mod mesh;
pub(in crate::app) mod names;
#[cfg(all(
    feature = "own-backend",
    not(any(target_os = "android", target_arch = "wasm32"))
))]
pub(crate) mod own;
#[cfg(all(
    feature = "own-backend",
    not(any(target_os = "android", target_arch = "wasm32"))
))]
pub use own::bare;
mod parts;
mod unseen;
pub use unseen::Unseen;
mod registration;
pub(crate) mod shelf;
mod start;
mod tools;
mod work;
use backend::{Control, Field, Keep, Nest, Page, Panel, Parts, Start, Window, Words};
#[cfg(feature = "egui")]
pub(crate) use desktop::paint_fitted;
#[cfg(all(target_os = "android", feature = "egui"))]
pub use desktop::run_android;
#[cfg(feature = "egui")]
pub use desktop::{host, Hosted};
#[cfg(feature = "egui")]
pub(in crate::app) use desktop::{listed, waker_of};
pub use gate::run_private;
pub(in crate::app) use gate::started;
#[cfg(feature = "wgpu")]
pub use gpu::{Gpu, GpuImage};
pub use guests::{application_ink, Guest, Offered, WindowTabs};
pub use image::{Image, Laid};
pub use listing::{Divider, Ground, Landing, Load, Piece, Sweep, Touched};
pub use mesh::{Corner, Mesh};
pub use parts::{
    Button, By, Captured, Caret, Charted, Colours, Cursor, Document, Embedded, Entry, Find, Frame,
    Given, Handled, Held, Notice, OpenTab, Passage, Place, Row, Slid, Span, Taken, Thing, Trace,
    Waker, Wording,
};
pub(in crate::app) use registration::Maker;
pub use registration::{Create, Registration};
pub(in crate::app) use shelf::Shelf;
pub use shelf::{Folder, Locker};
pub use start::{run, run_with_args, run_with_host};
pub use tools::{Chip, Choice, SplitPressed, SplitTool};
pub use work::{Opened, Pull, Work};

pub trait App {
    /// Describes the page and acts on what its parts answer. A page may be
    /// described several times for one frame shown, until its parts have the
    /// sizes they were laid out for. Each press or key is answered in only one
    /// of them, so act on an answer at once, and do not count frames.
    fn frame(&mut self, ctx: &Context<'_>);
    fn menus(&self) -> Vec<Menu<'_>> {
        Vec::new()
    }
    fn on_menu(&mut self, _id: &str) {}
    /// The page came to the front, perhaps after a long time hidden: its tab
    /// was chosen, or its window got the keyboard back. Take up what may have
    /// changed meanwhile, such as the theme. It may come when nothing has.
    fn on_activate(&mut self, _ctx: &Context<'_>) {}
    /// Runs before the title bar is drawn, for what the bar shows this frame.
    fn before_frame(&mut self, _ctx: &Context<'_>) {}
    /// The apps this one holds. They are saved after it, and end with it.
    fn guests(&mut self) -> Vec<&mut Guest> {
        Vec::new()
    }
    /// The window's own tabs, in its title bar. None has none.
    fn window_tabs(&self) -> Option<WindowTabs<'_>> {
        None
    }
    /// What was done on [`App::window_tabs`].
    fn on_window_tabs(&mut self, _ctx: &Context<'_>, _done: TabRailResponse) {}
    /// What the title bar's list of apps offers. None lists the desktop's
    /// windows.
    fn applications(&self) -> Option<Vec<Offered<'_>>> {
        None
    }
    fn on_application(&mut self, _id: u64) {}
    /// The width and the name of a panel that the mark opens, instead of that
    /// list.
    fn mark_panel(&self) -> Option<(f32, String)> {
        None
    }
    /// Draws the panel. Answers whether it closes.
    fn mark_panel_ui(&mut self, _ui: &mut Ui<'_>) -> bool {
        false
    }
    /// A mark of the app's own, in place of [`App::mark`]. It gets a square.
    fn draw_mark(&self) -> Option<fn(&mut dyn Canvas, Rect)> {
        None
    }
    /// The picture beside the menus; None is Rasat's own mark.
    fn mark(&self) -> Option<Icon> {
        None
    }
    /// Whether closing now would lose something. The host names the app when
    /// it asks.
    fn dirty(&self) -> bool {
        false
    }
    /// Whether the mark of unsaved work shows. An app that holds no others
    /// leaves this alone.
    fn shows_dirty(&self) -> bool {
        self.dirty()
    }
    /// The app's own language; None follows the shared one.
    fn language(&self) -> Option<Lang> {
        None
    }
    /// The window was asked to close. Answer false to keep it open, and show
    /// why, as with [`Context::close_question`]. Only a window of the app's own
    /// asks; a host uses [`App::dirty`].
    fn may_close(&mut self) -> bool {
        true
    }
    /// Its tab in a host was closed. The host keeps the app, and may show it
    /// again, so let go of what another program may want and be ready to start
    /// over.
    fn on_close(&mut self) {}
    /// Another app opened this one on these things, such as documents.
    fn open_args(&mut self, _args: Vec<OsString>) {}
    /// Work that goes on while the page is hidden behind another tab. Draw
    /// nothing here.
    fn background(&mut self, _ctx: &Context<'_>) {}
    /// The page is going away for good: let go of what outlives a frame, such
    /// as another program it started.
    fn on_exit(&mut self) {}
    /// The host is writing what the app wants kept between runs.
    fn save(&self, _saved: &mut Saved<'_>) {}
    /// Whether a window of the app's own keeps, between runs, where its pages
    /// were scrolled and how wide its panels were left. Answer false for an app
    /// that keeps such things itself.
    fn keeps_layout(&self) -> bool {
        true
    }
    /// How often a window of the app's own calls [`App::save`] while it is
    /// open. A host with several apps has its own pace.
    fn save_every(&self) -> Duration {
        Duration::from_secs(30)
    }
}

/// Where [`App::save`] puts values. Each app has its own keys, and reads them
/// back with [`Host::saved`]. A standalone app needs Axui's `storage`
/// feature for them to outlive the window.
pub struct Saved<'a>(Box<dyn Keep + 'a>);
impl Saved<'_> {
    pub fn set(&mut self, key: &str, value: String) {
        self.0.set(key, value);
    }
}

/// What an app may ask of its host while it starts.
pub struct Host<'a>(&'a dyn Start, Shelf);
impl<'a> Host<'a> {
    #[cfg(feature = "egui")]
    pub(in crate::app) fn with(start: &'a dyn Start, shelf: Shelf) -> Self {
        Self(start, shelf)
    }
    /// The value this app last saved under `key`.
    pub fn saved(&self, key: &str) -> Option<String> {
        self.0.saved(key)
    }
    /// Where the app keeps its work: see [`crate::app::store`]. The host waits
    /// for it when the page closes, and counts what is not saved yet in
    /// [`Guest::dirty`], so the app need not.
    pub fn store(&self) -> Store {
        self.1.store()
    }
    /// Where the app puts what it can make again. In a test, and on a page of
    /// made-up things, it starts empty.
    pub fn cache(&self) -> Cache {
        self.1.cache()
    }
    /// The shelf of large files called `name`, one of the app's
    /// [`AppSpec::media`](crate::app::runtime::AppSpec::media). In a test, and on a page of made-up things, it starts
    /// empty.
    pub fn media(&self, name: &str) -> Media {
        self.1.media(name)
    }
    /// A set another app offers, as far as the person lets this one read it: see
    /// [`crate::app::sharing`]. In a test, and on a page of made-up things, there is
    /// nothing to read.
    pub fn wants<T>(&self, wanted: Wanted) -> Shared<T>
    where
        T: serde::de::DeserializeOwned + Send + Sync + 'static,
    {
        self.1.wants(wanted)
    }
    /// The changes that commands ask for while the app is open: see
    /// [`commands::deliver`](crate::app::commands::deliver). In a test, and on a page
    /// of made-up things, none come.
    pub fn changes<T: serde::de::DeserializeOwned>(&self) -> crate::app::commands::Changes<T> {
        self.1.changes()
    }
    /// Locks the person's safe, for an app that offers it. Only an app that is
    /// private has one.
    pub fn locker(&self) -> Option<Locker> {
        self.1.locker()
    }
    /// The graphics device, if the window is drawn with one: for an app whose
    /// `AppSpec::renderer` asks for it.
    #[cfg(feature = "wgpu")]
    pub fn gpu(&self) -> Option<Gpu> {
        self.0.gpu()
    }
    /// Applies a theme before the first frame.
    pub fn set_theme(&self, theme: Theme) {
        self.0.set_theme(theme);
    }
    /// Starts another app as a page of this one's window. Give it a harness
    /// that takes no screenshot. It takes a [`Registration`], and the older
    /// `AppRegistration` too.
    pub fn admit(
        &self,
        registration: impl Into<Registration>,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Guest, String> {
        let registration = registration.into();
        let spec = registration.spec;
        let resident = self.0.admit(registration, harness, args)?;
        Ok(Guest { spec, resident })
    }
}

/// The edge a [`Context::band`] is pinned to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

/// A side of the page a [`Strip`] stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wall {
    Top,
    Bottom,
    Left,
    Right,
}

/// What a [`Context::strip`] looks like on this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub wall: Wall,
    /// Its width, or its height at the top or bottom.
    pub size: f32,
    pub ground: Ink,
    /// Whether a line parts it from the page.
    pub ruled: bool,
}

impl Strip {
    /// The part at the edge of a strip that stands on `rect` by which it is
    /// pulled. It lies mostly on the strip, to leave the page beside it alone,
    /// but a strip that is all but shut has no room for it.
    fn grab(self, rect: Rect) -> Rect {
        const PAGE: f32 = 3.0;
        const ALL: f32 = 10.0;
        let size = match self.wall {
            Wall::Top | Wall::Bottom => rect.height,
            Wall::Left | Wall::Right => rect.width,
        };
        let on = size.min(ALL - PAGE);
        let mut grab = rect;
        match self.wall {
            Wall::Top => (grab.y, grab.height) = (rect.bottom() - on, ALL),
            Wall::Bottom => (grab.y, grab.height) = (rect.y + on - ALL, ALL),
            Wall::Left => (grab.x, grab.width) = (rect.right() - on, ALL),
            Wall::Right => (grab.x, grab.width) = (rect.x + on - ALL, ALL),
        }
        grab
    }
}

/// The page, while a frame is drawn.
pub struct Context<'a>(&'a dyn Page, Option<&'a dyn Window>);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    Command,
    CommandShift,
    /// The command and Alt keys. Ask for it before [`Shortcut::Command`] with
    /// the same key, which takes the press whatever Alt does.
    CommandAlt,
    Shift,
    Alt,
    Plain,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Backspace,
    Escape,
    Delete,
    Equals,
    Period,
    Comma,
    Plus,
    Minus,
    Slash,
    Digit(u8),
    Space,
    Question,
    Colon,
    Exclamation,
    Pipe,
    OpenBrace,
    CloseBrace,
    F1,
    F5,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    Tab,
    Insert,
    PageUp,
    PageDown,
    F2,
    F3,
    F4,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Semicolon,
    Quote,
    OpenBracket,
    CloseBracket,
    Backslash,
    Backtick,
    Other,
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
}
pub enum Input {
    Character(char),
    Press(Key),
}
/// One thing typed, for a page that is itself the text: see [`Context::typed`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Often one letter, but a compose key or an input method may give several.
    Text(String),
    /// A key went down. One that writes is here too, beside its text.
    Press(KeyMove),
}
/// A key that went down or came up, for a page that plays the keyboard rather
/// than types on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyMove {
    /// The key at this place on a US keyboard, whatever the person's own
    /// layout prints on it.
    pub place: Key,
    /// What the person's layout makes of it.
    pub key: Key,
    pub down: bool,
    /// The system pressed it again because it is being held.
    pub repeat: bool,
    pub shift: bool,
    pub alt: bool,
    /// Ctrl, or Command on a Mac.
    pub command: bool,
    pub ctrl: bool,
    /// Command on a Mac. Other desktops keep this key to themselves.
    pub meta: bool,
}

/// A backend may call what it draws with more than once; the app's own
/// closures run once.
fn once<'f>(draw: impl FnOnce(&mut Ui<'_>) + 'f) -> impl FnMut(&mut dyn Parts) + 'f {
    let mut draw = Some(draw);
    move |parts| {
        if let Some(draw) = draw.take() {
            draw(&mut Ui(parts));
        }
    }
}

impl Context<'_> {
    fn panel(&self, panel: Panel<'_>, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.panel(panel, &mut once(draw));
    }
    /// Whether this shortcut was pressed; it is then nobody else's.
    /// [`Shortcut::Command`] with C, X or V is also the system's Copy, Cut or
    /// Paste. Let a text field have its own: see [`Context::typing`].
    pub fn consume(&self, modifier: Shortcut, key: Key) -> bool {
        self.0.consume(modifier, key)
    }
    /// Whether the window has the person's attention.
    pub fn focused(&self) -> bool {
        self.0.focused()
    }
    /// Asks for another frame after `delay`, or sooner if something happens.
    pub fn repaint_after(&self, delay: Duration) {
        self.0.repaint_after(delay);
    }
    pub fn set_theme(&self, theme: Theme) {
        self.0.set_theme(theme);
    }
    /// Wears one of the app's own palettes, by its number in
    /// [`AppSpec::host_palettes`](super::runtime::AppSpec::host_palettes).
    pub fn set_palette(&self, id: u8) {
        self.0.set_palette(id);
    }
    /// How much larger than the system asks for the window shows everything.
    /// It belongs to the window: a guest leaves it alone.
    pub fn zoom(&self) -> f32 {
        self.0.zoom()
    }
    pub fn set_zoom(&self, times: f32) {
        self.0.set_zoom(times);
    }
    /// The screen's pixels in one point, with the zoom counted in.
    pub fn density(&self) -> f32 {
        self.0.density()
    }
    /// Paints over the whole page, for something that floats up and is gone. It
    /// takes no clicks and says nothing to assistive technology.
    pub fn paint_over(&self, id: &str, mut paint: impl FnMut(&mut dyn Canvas)) {
        self.0.paint_over(id, &mut paint);
    }
    /// Whether a menu or a list of choices is open over the page.
    pub fn menu_open(&self) -> bool {
        self.0.menu_open()
    }
    /// Whether a sheet, a dialog or another part the person must answer first is
    /// over the page. The page's own keys should then keep out of it.
    pub fn modal_open(&self) -> bool {
        self.0.modal_open()
    }
    /// [`Ui::copy_text`] from outside the page, also while it is hidden.
    pub fn copy_text(&self, value: String) {
        self.0.copy_text(value);
    }
    /// Puts a picture on the clipboard. Some systems lose its opacity.
    pub fn copy_image(&self, image: &Image) {
        self.0.copy_image(image);
    }
    /// A strip across the page, as tall as its content. Draw bands before the
    /// body, which takes the room they leave.
    pub fn band(&self, id: &str, edge: Edge, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Band { id, edge }, draw);
    }
    /// A strip down or across a side of the page whose size is the app's to
    /// say, and whose edge the person can pull. It answers the size they are
    /// pulling it to for as long as they hold it, and stays as it is until the
    /// app gives it another: so an app can let it rest at some sizes, shut it
    /// when it is pushed small enough and open it again when it is pulled.
    /// `draw` gets all of it, without padding, and what does not fit is cut.
    pub fn strip(&self, id: &str, strip: Strip, draw: impl FnOnce(&mut Ui<'_>)) -> Option<f32> {
        let mut draw = Some(draw);
        self.0.strip(id, strip, &mut |parts| {
            if let Some(draw) = draw.take() {
                draw(&mut Ui(parts));
            }
        })
    }
    pub fn close(&self) {
        self.0.close();
    }
    /// Gives the app's own window the whole screen, or takes it back.
    pub fn set_fullscreen(&self, on: bool) {
        self.0.set_fullscreen(on);
    }
    /// Makes the TTF or OTF font in these bytes one that [`Ui::text_in_face`]
    /// can show. It never becomes the letters of this app or of another. Name it
    /// after its contents: a name is added once. False where they are no font.
    pub fn add_face(&self, name: &str, bytes: Vec<u8>) -> bool {
        self.0.add_face(name, bytes)
    }
    pub fn fullscreen(&self) -> bool {
        self.0.fullscreen()
    }
    /// Gives the app's own window this size, leaving full screen if need be.
    pub fn set_window_size(&self, width: f32, height: f32) {
        self.0.set_window_size(width, height);
    }
    /// Seconds on a clock that never goes back, the same through one frame. A
    /// game steps over the difference between two frames, up to a limit of its
    /// own for when the page was away.
    pub fn now(&self) -> f64 {
        self.0.now()
    }
    /// The keys held to change what others mean. Pressing one alone is not a
    /// [`KeyMove`].
    pub fn held(&self) -> Held {
        self.0.held()
    }
    /// Whether `key` is down now, for something that lasts while it is, such as
    /// a pan. It also is while a text field has the keyboard. None is once the
    /// window is no longer the one in front.
    pub fn key_held(&self, key: Key) -> bool {
        self.0.key_held(key)
    }
    /// How far the wheel turned this frame, in points: down is negative. This
    /// is all of it, wherever the pointer is and whoever has it, such as a part
    /// that scrolls or a grab target. Over one board, use what its stroke says.
    pub fn wheel(&self) -> f32 {
        self.0.wheel()
    }
    /// Whether the pointer is held down, wherever it is and whoever has it, for
    /// something that waits until a drag is over, such as saving.
    pub fn pointer_down(&self) -> bool {
        self.0.pointer_down()
    }
    /// Whether the person did anything at all since the last frame, for work
    /// that only runs while they are idle.
    pub fn touched(&self) -> bool {
        self.0.touched()
    }
    /// Names the app's own window, as the desktop lists it. A host keeps its
    /// own name.
    pub fn set_title(&self, title: &str) {
        self.0.set_title(title);
    }
    /// Files the person dropped on the page this frame.
    pub fn dropped_files(&self) -> Vec<PathBuf> {
        self.0.dropped_files()
    }
    /// How many files are held over the window and not dropped yet, for a page
    /// that shows it would take them.
    pub fn files_over(&self) -> usize {
        self.0.files_over()
    }
    /// Tells the person along the top when their work is not kept: see
    /// [`Kept::trouble`](crate::app::store::Kept::trouble). Draw it before the
    /// rest, each frame, with the state of the document or the records.
    pub fn kept(&self, state: &crate::app::store::Kept) {
        if let Some(trouble) = state.trouble() {
            self.band("store-trouble", Edge::Top, |ui| {
                ui.text_in(Token::Body, &trouble, Ink::DANGER);
            });
        }
    }
    /// A message over the page's corner that does not stop the person. Draw it
    /// each frame while it lasts. Answers whether they sent it away.
    pub fn notice(&self, notice: &Notice<'_>) -> bool {
        let one = std::slice::from_ref(notice);
        self.0.notices(notice.id, one).is_some()
    }
    /// Several of them in that corner, the last at the bottom. The words for
    /// "Error" and for sending one away are the same for all. Answers the index
    /// of the one that was sent away.
    pub fn notices(&self, notices: &[Notice<'_>]) -> Option<usize> {
        self.0.notices("", notices)
    }
    /// A band with a search and a sheet of filters, for a page of data.
    /// `facets` are the filters, `state` what is typed and picked, `search`
    /// what the search is about.
    pub fn filter_band(
        &self,
        mark: Icon,
        facets: &[Facet],
        state: &mut ShellState,
        search: &search::Context,
    ) -> ShellEvent {
        self.0.filter_band(mark, facets, state, search)
    }
    /// The card that asks what to do with unsaved work, over the page. Draw it
    /// each frame until it answers, then keep, discard or stay.
    pub fn close_question(&self, prompt: &ClosePrompt<'_>) -> Option<CloseChoice> {
        self.0.close_question(prompt)
    }
    pub fn input(&self) -> Vec<Input> {
        self.0.input()
    }
    /// The text written and the keys pressed this frame, in the order they
    /// came. A paste is neither.
    pub fn typed(&self) -> Vec<Typed> {
        self.0.typed()
    }
    /// The keys that went down or came up this frame, in order. A key let go
    /// while the window is not focused may never be reported up.
    pub fn key_moves(&self) -> Vec<KeyMove> {
        self.0.key_moves()
    }
    pub fn body(&self, disabled: bool, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Body { disabled }, draw);
    }
    pub fn scroll(&self, id: &str, disabled: bool, draw: impl FnOnce(&mut Ui<'_>)) {
        let width = None;
        self.panel(
            Panel::Scroll {
                id,
                width,
                disabled,
            },
            draw,
        );
    }
    pub fn sheet(&self, id: &str, title: &str, open: &mut bool, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.sheet(id, title, open, &mut once(draw));
    }
    /// A question the page waits on, `width` wide. Answers whether the person
    /// asked to leave it, with Escape or a press outside. It is heard by its
    /// `title`, which it does not draw.
    pub fn dialog(
        &self,
        id: &str,
        title: &str,
        width: f32,
        draw: impl FnOnce(&mut Ui<'_>),
    ) -> bool {
        self.0.dialog(id, title, width, &mut once(draw))
    }
    pub fn capture(&self, h: &mut Harness) -> bool {
        self.0.capture(h, true)
    }
    /// [`Context::capture`] that waits until the page is worth looking at.
    pub fn capture_when(&self, h: &mut Harness, ready: bool) -> bool {
        self.0.capture(h, ready)
    }
    /// Writes a film, one picture for each frame, when the harness was asked
    /// for one (`RASAT_RECORD`). `seek` puts the page at a time in seconds
    /// before the next is taken. Call it before drawing. True when it is done.
    pub fn record(&self, h: &mut Harness, mut seek: impl FnMut(f64)) -> bool {
        self.0.record(h, &mut seek)
    }
}

/// The part of the page being drawn.
pub struct Ui<'a>(&'a mut dyn Parts);
pub struct FieldResponse {
    pub changed: bool,
    /// Enter was pressed in it.
    pub submitted: bool,
    /// The keyboard went elsewhere this frame, by Enter, Tab or a click: the
    /// moment to check or keep what was typed.
    pub left: bool,
    /// The keyboard is in it.
    pub focused: bool,
    /// Where it stands, to hang something under it.
    pub rect: Rect,
}
impl Ui<'_> {
    fn nest(&mut self, how: Nest<'_>, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.nest(how, &mut once(draw));
    }
    pub fn label(&mut self, s: impl AsRef<str>) {
        self.0.words(Words::Plain, s.as_ref());
    }
    /// The name of a part of the page, in [`Token::SectionTitle`].
    pub fn heading(&mut self, s: &str) {
        self.0.words(Words::Heading, s);
    }
    pub fn guide_title(&mut self, s: &str) {
        self.0.words(Words::GuideTitle, s);
    }
    pub fn title(&mut self, s: &str) {
        self.0.words(Words::Title, s);
    }
    pub fn warning(&mut self, s: String) {
        self.0.words(Words::Warning, &s);
    }
    pub fn horizontal_wrapped(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Wrapped(None), draw);
    }
    /// Lays `draw` out in one row that does not wrap, each part on the middle
    /// of the row's height, whichever comes first. What is laid out down the
    /// page in it ([`Ui::stack`], [`Ui::column`]) starts at the row's top, so
    /// that its first line stands beside the row's.
    pub fn row(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Row, draw);
    }
    /// Lays `draw` out from the row's far end, so its first item is outermost.
    pub fn trailing(&mut self, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Trailing, draw);
    }
    /// Draws a part that cannot be used, and looks it, when `on` is false.
    pub fn enabled(&mut self, on: bool, draw: impl FnOnce(&mut Ui<'_>)) {
        self.nest(Nest::Enabled(on), draw);
    }
    /// A line of text in one of the design system's styles.
    pub fn text(&mut self, style: Token, s: impl Into<String>) {
        self.0.words(Words::Styled(style, None), &s.into());
    }
    /// A hairline across the page, or upright between a row's parts: there it is
    /// as tall as a line of words, and in a [`Ui::row_top`] as the row so far.
    pub fn separator(&mut self) {
        self.0.separator();
    }
    pub fn space(&mut self, points: f32) {
        self.0.space(points);
    }
    /// A toolbar button. `label` is also its accessible name.
    pub fn tool_button(&mut self, icon: Icon, label: &str, tooltip: &str) -> bool {
        self.tool(icon, label, tooltip, ToolbarActionKind::Neutral)
    }
    /// [`Ui::tool_button`] that stands out: the main action, or a dangerous one.
    pub fn tool(
        &mut self,
        icon: Icon,
        label: &str,
        tooltip: &str,
        kind: ToolbarActionKind,
    ) -> bool {
        self.tool_named(icon, label, label, tooltip, kind)
    }
    /// [`Ui::tool`] whose accessible `name` says more than its label, such as
    /// what an "Edit" beside each of many things edits. The label must be part
    /// of the name, so that it can be spoken to press the button.
    pub fn tool_named(
        &mut self,
        icon: Icon,
        label: &str,
        name: &str,
        tooltip: &str,
        kind: ToolbarActionKind,
    ) -> bool {
        let tool = Control::Tool {
            icon,
            label,
            name,
            tooltip,
            kind,
        };
        self.0.press(tool).clicked
    }
    /// [`Ui::tool_button`] that stays pressed while `on`.
    pub fn tool_toggle(&mut self, icon: Icon, label: &str, tooltip: &str, on: bool) -> bool {
        self.tool_toggle_named(icon, label, label, tooltip, on)
    }
    /// [`Ui::tool_toggle`] with a longer accessible name, as in
    /// [`Ui::tool_named`].
    pub fn tool_toggle_named(
        &mut self,
        icon: Icon,
        label: &str,
        name: &str,
        tooltip: &str,
        on: bool,
    ) -> bool {
        let toggle = Control::ToolToggle {
            icon,
            label,
            name,
            tooltip,
            on,
        };
        self.0.press(toggle).clicked
    }
    pub fn button(&mut self, width: f32, label: &str) -> bool {
        let primary = false;
        let button = Control::Button {
            width,
            label,
            primary,
        };
        self.0.press(button).clicked
    }
    /// A dialog's two closing buttons, in the shared order.
    pub fn footer(&mut self, secondary: &str, primary: &str) -> DialogFooter {
        self.0.footer(secondary, primary)
    }
    /// A sheet's list of keys and what they do. Each is heard as one text,
    /// "Ctrl+N: New".
    pub fn shortcuts(&mut self, rows: &[(&str, &str)]) {
        self.0.shortcuts(rows);
    }
    pub fn chip(&mut self, label: &str, selected: bool) -> bool {
        self.0
            .press(Control::Chip {
                chip: Chip::new(label),
                selected,
            })
            .clicked
    }
    pub fn copy_text(&self, value: String) {
        self.0.copy_text(value);
    }
    /// Opens an address in whatever program the person uses for it.
    pub fn open_url(&self, url: &str) {
        self.0.open_url(url);
    }
    pub fn field(&mut self, label: &str, text: &mut String, limit: usize) -> FieldResponse {
        self.0.field(Field::Labelled { label, limit }, text)
    }
}

impl Surface for Ui<'_> {
    fn bounds(&self) -> Rect {
        self.0.bounds()
    }
    fn readout(&mut self, rect: Rect, display: Readout<'_>) {
        self.0.readout(rect, display);
    }
    fn tile(&mut self, rect: Rect, tile: Tile<'_>) -> bool {
        self.0.tile(rect, tile)
    }
}
impl Pictures for Ui<'_> {
    fn picture(&mut self, rect: Rect, name: &str, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        self.0.picture(rect, name, paint);
    }
    fn hovering(&self, rect: Rect) -> Option<Point> {
        self.0.hovering(rect)
    }
    fn target(&mut self, rect: Rect, name: &str) -> Pointer {
        self.0.target(rect, name)
    }
    fn stroke_target(&mut self, rect: Rect, name: &str) -> Stroke {
        self.0.stroke_target(rect, name)
    }
    fn grab_target(&mut self, rect: Rect, name: &str) -> Grab {
        self.0.grab_target(rect, name)
    }
    fn part(&mut self, rect: Rect, name: &str) {
        self.0.part(rect, name);
    }
    fn paint(&mut self, rect: Rect, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        self.0.paint(rect, paint);
    }
}
