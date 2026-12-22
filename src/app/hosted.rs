//! The app interface Axui owns, for pages in a window. Nothing here or in
//! `parts` names the toolkit underneath: every call goes through `backend`'s
//! traits, and `desktop` is the one that implements them today.
use crate::app::runtime::Harness;
use crate::components::menu::Menu;
use crate::components::DialogFooter;
use crate::design::icons::Icon;
use crate::design::{theme::Theme, typography::Token};
use crate::surface::{Canvas, Pictures, Pointer, Readout, Rect, Stroke, Surface, Tile};
use crate::text::strings::Lang;
use std::time::Duration;

mod backend;
mod desktop;
#[cfg(all(
    feature = "own-backend",
    not(any(target_os = "android", target_arch = "wasm32"))
))]
mod own;
mod parts;
use backend::{Control, Field, Nest, Page, Panel, Parts, Start, Words};
pub use desktop::{host, run, run_with_host};
pub use parts::{Place, Row, Waker};

pub trait App {
    fn frame(&mut self, ctx: &Context<'_>);
    fn menus(&self) -> Vec<Menu<'_>> {
        Vec::new()
    }
    fn on_menu(&mut self, _id: &str) {}
    /// The page came to the front, perhaps after a long time hidden.
    fn on_activate(&mut self, _ctx: &Context<'_>) {}
    /// The picture beside the menus; None is Rasat's own mark.
    fn mark(&self) -> Option<Icon> {
        None
    }
    /// Whether closing now would lose something. The host names the app when
    /// it asks.
    fn dirty(&self) -> bool {
        false
    }
    /// The app's own language; None follows the shared one.
    fn language(&self) -> Option<Lang> {
        None
    }
    /// The host is writing what the app wants kept between runs.
    fn save(&self, _saved: &mut Saved<'_>) {}
}

/// Where [`App::save`] puts values. Each app has its own keys, and reads them
/// back with [`Host::saved`]. A standalone app needs Axui's `storage`
/// feature for them to outlive the window.
pub struct Saved<'a>(Box<dyn FnMut(&str, String) + 'a>);
impl Saved<'_> {
    pub fn set(&mut self, key: &str, value: String) {
        (self.0)(key, value);
    }
}

/// What an app may ask of its host while it starts.
pub struct Host<'a>(&'a dyn Start);
impl Host<'_> {
    /// The value this app last saved under `key`.
    pub fn saved(&self, key: &str) -> Option<String> {
        self.0.saved(key)
    }
    /// Applies a theme before the first frame.
    pub fn set_theme(&self, theme: Theme) {
        self.0.set_theme(theme);
    }
}

/// The edge a [`Context::band`] is pinned to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

/// The page, while a frame is drawn.
pub struct Context<'a>(&'a dyn Page);
pub enum Shortcut {
    Command,
    CommandShift,
    Shift,
    Alt,
    Plain,
}
#[derive(Clone, Copy, PartialEq, Eq)]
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
    F1,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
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
    /// A strip across the page, as tall as its content. Draw bands before the
    /// body, which takes the room they leave.
    pub fn band(&self, id: &str, edge: Edge, draw: impl FnOnce(&mut Ui<'_>)) {
        self.panel(Panel::Band { id, edge }, draw);
    }
    pub fn close(&self) {
        self.0.close();
    }
    pub fn input(&self) -> Vec<Input> {
        self.0.input()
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
    pub fn capture(&self, h: &mut Harness) -> bool {
        self.0.capture(h, true)
    }
    /// [`Context::capture`] that waits until the page is worth looking at.
    pub fn capture_when(&self, h: &mut Harness, ready: bool) -> bool {
        self.0.capture(h, ready)
    }
}

/// The part of the page being drawn.
pub struct Ui<'a>(&'a mut dyn Parts);
pub struct FieldResponse {
    pub changed: bool,
    pub submitted: bool,
}
impl Ui<'_> {
    fn nest(&mut self, how: Nest<'_>, draw: impl FnOnce(&mut Ui<'_>)) {
        self.0.nest(how, &mut once(draw));
    }
    pub fn label(&mut self, s: impl AsRef<str>) {
        self.0.words(Words::Plain, s.as_ref());
    }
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
    /// Lays `draw` out in one row that does not wrap.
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
    pub fn separator(&mut self) {
        self.0.separator();
    }
    pub fn space(&mut self, points: f32) {
        self.0.space(points);
    }
    /// A toolbar button. `label` is also its accessible name.
    pub fn tool_button(&mut self, icon: Icon, label: &str, tooltip: &str) -> bool {
        let tool = Control::Tool {
            icon,
            label,
            tooltip,
        };
        self.0.press(tool).clicked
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
    /// A sheet's list of keys and what they do.
    pub fn shortcuts(&mut self, rows: &[(&str, &str)]) {
        self.0.shortcuts(rows);
    }
    pub fn chip(&mut self, label: &str, selected: bool) -> bool {
        self.0.press(Control::Chip { label, selected }).clicked
    }
    pub fn copy_text(&self, value: String) {
        self.0.copy_text(value);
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
    fn target(&mut self, rect: Rect, name: &str) -> Pointer {
        self.0.target(rect, name)
    }
    fn stroke_target(&mut self, rect: Rect, name: &str) -> Stroke {
        self.0.stroke_target(rect, name)
    }
    fn part(&mut self, rect: Rect, name: &str) {
        self.0.part(rect, name);
    }
    fn paint(&mut self, rect: Rect, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        self.0.paint(rect, paint);
    }
}
