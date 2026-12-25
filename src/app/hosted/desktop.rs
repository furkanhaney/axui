//! Hosted apps over egui and eframe. Everything that ties
//! [`super`] to a toolkit is in this file.
use super::backend::{
    Amount, Control, Draw, Field, Keep, Look, Nest, Page, Panel, Parts, Quantity, Reading,
    Resident, Said, Seek, Spot, Start, Window, Words,
};
use super::{
    App, Button, By, Captured, Caret, Charted, Choice, Colours, Context, Cursor, Divider, Document,
    Edge, Embedded, Entry, FieldResponse, Given, Ground, Handled, Held, Host, Image, Input, Key,
    KeyMove, Laid, Landing, Load, Mesh, Notice, OpenTab, Opened, Passage, Piece, Place, Row, Saved,
    Shelf, Shortcut, Span, Strip, Sweep, Taken, Thing, Touched, Trace, Typed, Ui, Waker, Work,
};
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::runtime::hosting::{is_guest, HostContext, HostedApp};
use crate::app::runtime::{self, Harness, KitApp};
use crate::components::chart::ChartSpec;
use crate::components::controls::ToolbarSplitSegment;
use crate::components::explorer::{Explorer, ExplorerResponse};
use crate::components::labels::{
    A11y, ClearLabel, Desc, Id, Placeholder, Primary, Secondary, Tooltip,
};
use crate::components::level::{self, Level};
use crate::components::painting::{at, color, native, Painting};
use crate::components::search;
use crate::components::selection::Marquee;
use crate::components::shell::{Facet, ShellEvent, ShellState};
use crate::components::splitter::{Splitter, SplitterAxis};
use crate::components::stat::{self, Stat};
use crate::components::table::{SortValue, Table, TableResponse};
use crate::components::tabs::{
    horizontal_tabs_with_menu, HorizontalTab, HorizontalTabAction, TabCommand, TabMark, TabMenu,
    TabRailResponse, HORIZONTAL_TAB_RAIL_HEIGHT,
};
use crate::components::{
    self,
    menu::{Item, Menu},
    titlebar::{AppIcon, Mark, OpenApp},
};
use crate::components::{ActionBar, DialogFooter, Sidebar, ToolbarActionKind};
use crate::design::file_icons::FileMark;
use crate::design::geometry::{Pad, Radius};
use crate::design::icons::{self, logical, Icon};
use crate::design::pixels;
use crate::design::{palette, theme::Theme, typography, typography::Token};
use crate::surface::{Canvas, Grab, Ink, Pictures, Point, Pointer, Press, Readout, Rect};
use crate::surface::{Side, Stroke, Surface, Tile, Tone};
use crate::text::strings::Lang;
use egui::emath::GuiRounding;
use egui::{Margin, Sense, Vec2, WidgetInfo, WidgetType};
use std::borrow::Cow;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

mod layout;
mod nests;
#[cfg(feature = "wgpu")]
mod scene;
mod seeking;
mod strip;
mod target;
mod wheel;
mod work;
use layout::with_tabs;

/// How far a drawing may reach past its room, for a border around it.
const BLEED: f32 = 2.;

// ---- Starting and saving ----

impl<'a> From<&'a mut dyn eframe::Storage> for Saved<'a> {
    fn from(storage: &'a mut dyn eframe::Storage) -> Self {
        Self(Box::new(Storage(storage)))
    }
}
struct Storage<'a>(&'a mut dyn eframe::Storage);
impl Keep for Storage<'_> {
    fn get(&self, key: &str) -> Option<String> {
        self.0.get_string(key)
    }
    fn set(&mut self, key: &str, value: String) {
        self.0.set_string(key, value);
    }
}
impl Start for HostContext<'_, '_> {
    fn saved(&self, key: &str) -> Option<String> {
        self.storage.and_then(|s| s.get_string(key))
    }
    #[cfg(feature = "wgpu")]
    fn gpu(&self) -> Option<super::Gpu> {
        let state = self.creation.wgpu_render_state.as_ref()?;
        Some(scene::gpu(&self.creation.egui_ctx, state))
    }
    fn set_theme(&self, theme: Theme) {
        theme.apply(&self.creation.egui_ctx);
    }
    fn admit(
        &self,
        registration: super::Registration,
        harness: Harness,
        args: Vec<OsString>,
    ) -> Result<Box<dyn Resident>, String> {
        let ctx = self.creation.egui_ctx.clone();
        let mut data = egui::util::IdTypeMap::default();
        let app = apart(&ctx, &mut data, || {
            HostedApp::create(registration, self.creation, harness, args)
        })?;
        Ok(Box::new(Lodger { app, data, ctx }))
    }
}
impl<'a> From<&'a HostContext<'_, '_>> for Host<'a> {
    fn from(host: &'a HostContext<'_, '_>) -> Self {
        Self(host, Shelf::in_memory())
    }
}
/// A page Start can be asked of without a window, for tests.
impl Start for egui::Context {
    fn saved(&self, _key: &str) -> Option<String> {
        None
    }
    fn set_theme(&self, theme: Theme) {
        theme.apply(self);
    }
}
impl<'a> From<&'a egui::Context> for Host<'a> {
    fn from(ctx: &'a egui::Context) -> Self {
        Self(ctx, Shelf::in_memory())
    }
}
/// Runs `f` with what the toolkit remembers between frames swapped for `data`.
fn apart<R>(ctx: &egui::Context, data: &mut egui::util::IdTypeMap, f: impl FnOnce() -> R) -> R {
    ctx.memory_mut(|m| std::mem::swap(&mut m.data, data));
    let result = f();
    ctx.memory_mut(|m| std::mem::swap(&mut m.data, data));
    result
}

struct Lodger {
    app: HostedApp,
    data: egui::util::IdTypeMap,
    ctx: egui::Context,
}
impl Resident for Lodger {
    fn show(&mut self, window: &mut dyn std::any::Any) {
        if let Some(frame) = window.downcast_mut::<eframe::Frame>() {
            let Self { app, data, ctx } = self;
            apart(ctx, data, || eframe::App::update(app, ctx, frame));
        }
    }
    fn dirty(&self) -> bool {
        self.app.dirty()
    }
    fn language(&self) -> Option<Lang> {
        self.app.language()
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.app.menus()
    }
    fn on_menu(&mut self, id: &str) {
        self.app.on_menu(id);
    }
    fn on_activate(&mut self) {
        let Self { app, data, ctx } = self;
        apart(ctx, data, || app.on_activate(ctx));
    }
    fn on_close(&mut self) {
        let Self { app, data, ctx } = self;
        apart(ctx, data, || app.on_close(ctx));
    }
    fn background(&mut self) {
        let Self { app, data, ctx } = self;
        apart(ctx, data, || app.background_tick(ctx));
    }
    fn open_args(&mut self, args: Vec<OsString>) {
        let Self { app, data, ctx } = self;
        apart(ctx, data, || app.open_args(args));
    }
    fn save(&mut self, saved: &mut Saved<'_>) {
        eframe::App::save(&mut self.app, &mut Through(saved));
    }
    fn on_exit(&mut self) {
        eframe::App::on_exit(&mut self.app, None);
    }
}
/// A guest's storage inside its host's.
pub(super) struct Through<'a, 'b>(pub(super) &'a mut Saved<'b>);
impl eframe::Storage for Through<'_, '_> {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0 .0.get(key)
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.set(key, value);
    }
    fn flush(&mut self) {}
}

struct Framed<'a>(std::cell::RefCell<&'a mut eframe::Frame>);
impl Window for Framed<'_> {
    fn lend(&self, show: &mut dyn FnMut(&mut dyn std::any::Any)) {
        // A guest that holds guests lends a frame of its own.
        if let Ok(mut frame) = self.0.try_borrow_mut() {
            show(&mut **frame);
        }
    }
}

/// The app as eframe runs it. A test harness for eframe apps takes one too.
pub struct Hosted<A>(pub A, Shelf);
impl<A: App> Hosted<A> {
    pub fn new(app: A) -> Self {
        Self(app, Shelf::in_memory())
    }
    /// Makes the app, with the store that is its own.
    pub(crate) fn start(
        context: &HostContext<'_, '_>,
        spec: &runtime::AppSpec,
        harness: Harness,
        args: Vec<OsString>,
        build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A,
    ) -> Self {
        let shelf = Shelf::of(spec, &harness, waker_of(&context.creation.egui_ctx));
        let app = build(&Host(context, shelf.clone()), harness, args);
        Self(app, shelf)
    }
}
/// What [`Hosted`] runs: an app, or one whose kind only its registration knows.
pub trait Holds {
    fn app(&self) -> &dyn App;
    fn app_mut(&mut self) -> &mut dyn App;
}
impl<A: App> Holds for A {
    fn app(&self) -> &dyn App {
        self
    }
    fn app_mut(&mut self) -> &mut dyn App {
        self
    }
}
struct Listed(Box<dyn App>);
impl Holds for Listed {
    fn app(&self) -> &dyn App {
        &*self.0
    }
    fn app_mut(&mut self) -> &mut dyn App {
        &mut *self.0
    }
}
impl<A: Holds> eframe::App for Hosted<A> {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let back = |e: &egui::Event| matches!(e, egui::Event::WindowFocused(true));
        if ctx.input(|i| i.events.iter().any(back)) {
            self.0.app_mut().on_activate(&Context(ctx, None));
        }
        // Asked before the page is drawn, so its question is there this frame.
        // A press on the title bar's own button comes during the frame and is
        // only a command until the window hears it, so look again after.
        let asked = self.hear_close(ctx);
        let window = Framed(frame.into());
        self.0.app_mut().frame(&Context(ctx, Some(&window)));
        self.1.ask(&Context(ctx, None));
        if !asked {
            self.hear_close(ctx);
        }
    }
    /// `RASAT_HOVER=x,y` rests the pointer there for a screenshot of what a
    /// page shows under it.
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if std::env::var_os("RASAT_SHOT").is_none() {
            return;
        }
        let place = std::env::var("RASAT_HOVER").ok().and_then(|s| {
            let (x, y) = s.split_once(',')?;
            Some(egui::pos2(x.trim().parse().ok()?, y.trim().parse().ok()?))
        });
        if let Some(place) = place {
            input.events.push(egui::Event::PointerMoved(place));
        }
    }
    fn persist_egui_memory(&self) -> bool {
        self.0.app().keeps_layout()
    }
    fn auto_save_interval(&self) -> Duration {
        self.0.app().save_every()
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        let mut saved = Saved::from(storage);
        self.0.app_mut().save(&mut saved);
        for guest in self.0.app_mut().guests() {
            guest.save(&mut saved);
        }
        self.1.finish();
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        for guest in self.0.app_mut().guests() {
            guest.on_exit();
        }
        self.0.app_mut().on_exit();
        self.1.finish();
    }
}
impl<A: Holds> Hosted<A> {
    /// Put a request to close the window to the app, and stay open if it says
    /// no. True when there was a request. The window is not a guest's to keep.
    fn hear_close(&mut self, ctx: &egui::Context) -> bool {
        if is_guest(ctx) {
            return false;
        }
        let closing = ctx.input(|i| i.viewport().close_requested())
            || ctx.viewport(|v| v.commands.contains(&egui::ViewportCommand::Close));
        if closing && !(self.0.app_mut().may_close() && self.1.may_close()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        closing
    }
}
impl<A: Holds + 'static> KitApp for Hosted<A> {
    fn neutral(&mut self) -> Option<&mut dyn App> {
        Some(self.0.app_mut())
    }
    fn held(&self) -> Option<&dyn std::any::Any> {
        Some(&self.0)
    }
    fn held_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(&mut self.0)
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        self.0.app().menus()
    }
    fn on_menu(&mut self, id: &str) {
        self.0.app_mut().on_menu(id);
    }
    fn on_activate(&mut self, ctx: &egui::Context) {
        self.0.app_mut().on_activate(&Context(ctx, None));
    }
    fn open_args(&mut self, args: Vec<OsString>) {
        self.0.app_mut().open_args(args);
    }
    fn background_tick(&mut self, ctx: &egui::Context) {
        self.0.app_mut().background(&Context(ctx, None));
    }
    fn mark(&self) -> Mark<'_> {
        match self.0.app().draw_mark() {
            Some(paint) => Mark::Drawn(paint),
            None => self.0.app().mark().map_or(Mark::Rasat, Mark::Icon),
        }
    }
    fn before_titlebar(&mut self, ctx: &egui::Context) {
        self.0.app_mut().before_frame(&Context(ctx, None));
    }
    fn work_tabs(&self) -> Option<Vec<HorizontalTab<'_>>> {
        Some(on_rail(&self.0.app().window_tabs()?.tabs))
    }
    fn work_tab_add(&self) -> Option<String> {
        self.0.app().window_tabs()?.add.map(str::to_owned)
    }
    fn work_tab_menu(&self) -> Option<TabMenu> {
        Some(self.0.app().window_tabs()?.menu)
    }
    fn on_work_tab(&mut self, ctx: &egui::Context, action: HorizontalTabAction) {
        let done = TabRailResponse {
            action: Some(action),
            ..Default::default()
        };
        self.0.app_mut().on_window_tabs(&Context(ctx, None), done);
    }
    fn on_work_tab_command(&mut self, ctx: &egui::Context, index: usize, command: TabCommand) {
        let done = TabRailResponse {
            command: Some((index, command)),
            ..Default::default()
        };
        self.0.app_mut().on_window_tabs(&Context(ctx, None), done);
    }
    fn applications(&self) -> Option<Vec<OpenApp<'_>>> {
        let mut shown = Vec::new();
        for app in self.0.app().applications()? {
            shown.push(OpenApp {
                id: app.id,
                label: app.label,
                current: app.current,
                icon: AppIcon::Vector(app.icon),
                window_title: "",
            });
        }
        Some(shown)
    }
    fn on_application(&mut self, id: u64) {
        self.0.app_mut().on_application(id);
    }
    fn mark_panel(&self) -> Option<(f32, String)> {
        self.0.app().mark_panel()
    }
    fn mark_panel_ui(&mut self, ui: &mut egui::Ui) -> bool {
        self.0.app_mut().mark_panel_ui(&mut Ui(ui))
    }
    fn language(&self) -> Option<Lang> {
        self.0.app().language()
    }
    fn dirty(&self) -> bool {
        self.0.app().dirty() || self.1.unsaved()
    }
}
pub(in crate::app) fn waker_of(ctx: &egui::Context) -> Waker {
    let ctx = ctx.clone();
    Waker(Arc::new(move || ctx.request_repaint()))
}
/// The app as a host's catalogue wants it.
pub fn host(app: impl App + 'static) -> Box<dyn KitApp> {
    Box::new(Hosted::new(app))
}
/// [`host`] for the app a [`super::Registration`] made.
pub(in crate::app) fn listed(app: Box<dyn App>) -> Box<dyn KitApp> {
    Box::new(Hosted(Listed(app), Shelf::in_memory()))
}
/// Opens the app in a window of its own.
pub fn run<A: App + 'static>(
    spec: runtime::AppSpec,
    build: impl FnOnce(Harness) -> A + 'static,
) -> Result<(), String> {
    run_with_host(spec, move |_, harness| build(harness))
}
/// [`run`] for an app that reads what it saved or sets its theme on start.
pub fn run_with_host<A: App + 'static>(
    spec: runtime::AppSpec,
    build: impl FnOnce(&Host<'_>, Harness) -> A + 'static,
) -> Result<(), String> {
    run_with_args(spec, move |host, harness, _| build(host, harness))
}
/// [`run_with_host`] for an app that opens what the command line names.
pub fn run_with_args<A: App + 'static>(
    spec: runtime::AppSpec,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
) -> Result<(), String> {
    if spec.private.is_some() {
        return Err(format!(
            "{} is private: start it with run_private",
            spec.name
        ));
    }
    run_any(spec, build)
}
pub(super) fn run_any<A: App + 'static>(
    spec: runtime::AppSpec,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
) -> Result<(), String> {
    #[cfg(all(
        feature = "own-backend",
        not(any(target_os = "android", target_arch = "wasm32"))
    ))]
    if super::own::chosen(&spec) {
        return super::own::run(spec, build);
    }
    runtime::run(spec, move |creation, harness, args| {
        let context = HostContext {
            creation,
            storage: creation.storage,
        };
        Box::new(Hosted::start(&context, &spec, harness, args, build))
    })
    .map_err(|e| e.to_string())
}

/// [`run_with_args`] on Android, from the wrapper crate's `android_main`. A
/// phone names nothing to open, so the arguments are empty.
#[cfg(target_os = "android")]
pub fn run_android<A: App + 'static>(
    spec: runtime::AppSpec,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
    phone: runtime::AndroidApp,
) {
    let start = move |creation: &eframe::CreationContext<'_>, harness, args| {
        let context = HostContext {
            creation,
            storage: creation.storage,
        };
        Box::new(Hosted::start(&context, &spec, harness, args, build))
    };
    runtime::run_android(spec, start, phone);
}

// ---- The page ----

impl<'a> From<&'a egui::Context> for Context<'a> {
    fn from(ctx: &'a egui::Context) -> Self {
        Self(ctx, None)
    }
}
impl From<egui::Key> for Key {
    fn from(k: egui::Key) -> Self {
        use egui::Key as K;
        match k {
            K::Enter => Self::Enter,
            K::Backspace => Self::Backspace,
            K::Escape => Self::Escape,
            K::Delete => Self::Delete,
            K::Equals => Self::Equals,
            K::Comma => Self::Comma,
            K::Period => Self::Period,
            K::Plus => Self::Plus,
            K::Minus => Self::Minus,
            K::Slash => Self::Slash,
            K::Space => Self::Space,
            K::Questionmark => Self::Question,
            K::Colon => Self::Colon,
            K::Exclamationmark => Self::Exclamation,
            K::Pipe => Self::Pipe,
            K::OpenCurlyBracket => Self::OpenBrace,
            K::CloseCurlyBracket => Self::CloseBrace,
            K::A => Self::A,
            K::B => Self::B,
            K::C => Self::C,
            K::D => Self::D,
            K::E => Self::E,
            K::F => Self::F,
            K::G => Self::G,
            K::H => Self::H,
            K::I => Self::I,
            K::J => Self::J,
            K::K => Self::K,
            K::L => Self::L,
            K::M => Self::M,
            K::N => Self::N,
            K::O => Self::O,
            K::P => Self::P,
            K::Q => Self::Q,
            K::R => Self::R,
            K::S => Self::S,
            K::T => Self::T,
            K::U => Self::U,
            K::V => Self::V,
            K::W => Self::W,
            K::X => Self::X,
            K::Y => Self::Y,
            K::Z => Self::Z,
            K::F1 => Self::F1,
            K::F5 => Self::F5,
            K::ArrowUp => Self::ArrowUp,
            K::ArrowDown => Self::ArrowDown,
            K::ArrowLeft => Self::ArrowLeft,
            K::ArrowRight => Self::ArrowRight,
            K::Home => Self::Home,
            K::End => Self::End,
            K::Tab => Self::Tab,
            K::Insert => Self::Insert,
            K::PageUp => Self::PageUp,
            K::PageDown => Self::PageDown,
            K::F2 => Self::F2,
            K::F3 => Self::F3,
            K::F4 => Self::F4,
            K::F6 => Self::F6,
            K::F7 => Self::F7,
            K::F8 => Self::F8,
            K::F9 => Self::F9,
            K::F10 => Self::F10,
            K::F11 => Self::F11,
            K::F12 => Self::F12,
            K::Semicolon => Self::Semicolon,
            K::Quote => Self::Quote,
            K::OpenBracket => Self::OpenBracket,
            K::CloseBracket => Self::CloseBracket,
            K::Backslash => Self::Backslash,
            K::Backtick => Self::Backtick,
            K::Num0 => Self::Digit(0),
            K::Num1 => Self::Digit(1),
            K::Num2 => Self::Digit(2),
            K::Num3 => Self::Digit(3),
            K::Num4 => Self::Digit(4),
            K::Num5 => Self::Digit(5),
            K::Num6 => Self::Digit(6),
            K::Num7 => Self::Digit(7),
            K::Num8 => Self::Digit(8),
            K::Num9 => Self::Digit(9),
            _ => Self::Other,
        }
    }
}

fn key_move(event: &egui::Event) -> Option<KeyMove> {
    let egui::Event::Key {
        key,
        physical_key,
        pressed,
        repeat,
        modifiers,
    } = event
    else {
        return None;
    };
    Some(KeyMove {
        place: physical_key.unwrap_or(*key).into(),
        key: (*key).into(),
        down: *pressed,
        repeat: *repeat,
        shift: modifiers.shift,
        alt: modifiers.alt,
        command: modifiers.command,
        ctrl: modifiers.ctrl,
        meta: modifiers.mac_cmd,
    })
}

/// The toolkit turns the keys for copy and cut into events of their own, which
/// a far side must get as the keys they were.
fn taken(event: &egui::Event, modifiers: egui::Modifiers) -> Vec<Taken> {
    let key = match event {
        egui::Event::Copy => egui::Key::C,
        egui::Event::Cut => egui::Key::X,
        event => return taken_as_is(event).into_iter().collect(),
    };
    let press = |pressed| egui::Event::Key {
        key,
        physical_key: Some(key),
        pressed,
        repeat: false,
        modifiers,
    };
    [true, false]
        .into_iter()
        .filter_map(|down| taken_as_is(&press(down)))
        .collect()
}
fn taken_as_is(event: &egui::Event) -> Option<Taken> {
    match event {
        egui::Event::Text(text) | egui::Event::Paste(text) => Some(Taken::Text(text.clone())),
        egui::Event::PointerButton {
            pos,
            button,
            pressed,
            ..
        } => Some(Taken::Button {
            at: Point::new(pos.x, pos.y),
            button: match button {
                egui::PointerButton::Primary => Button::Primary,
                egui::PointerButton::Middle => Button::Middle,
                egui::PointerButton::Secondary => Button::Secondary,
                _ => return None,
            },
            down: *pressed,
        }),
        event => key_move(event).map(Taken::Key),
    }
}

fn panel_frame() -> egui::Frame {
    egui::Frame::NONE
        .fill(palette::current().panel)
        .inner_margin(Pad::by(Pad::Panel, Pad::Panel))
}
/// Whole points, which is all the toolkit's frames take.
#[allow(clippy::cast_possible_truncation, reason = "paddings are small")]
fn margin(x: f32, y: f32) -> Margin {
    Margin::symmetric(x.round() as i8, y.round() as i8)
}
fn unless(disabled: bool, ui: &mut egui::Ui, draw: Draw<'_>) {
    if disabled {
        ui.disable();
    }
    draw(ui);
}

impl Page for egui::Context {
    fn width(&self) -> f32 {
        self.content_rect().width()
    }
    fn image_side(&self) -> usize {
        self.input(|i| i.max_texture_side)
    }
    fn focused(&self) -> bool {
        self.input(|i| i.focused)
    }
    fn menu_open(&self) -> bool {
        egui::Popup::is_any_open(self)
    }
    fn modal_open(&self) -> bool {
        let dialog = self.memory(|m| m.top_modal_layer().is_some());
        dialog || components::sheet::over_the_page(self)
    }
    fn copy_text(&self, value: String) {
        egui::Context::copy_text(self, value);
    }
    fn copy_image(&self, image: &Image) {
        // One that was handed over has none.
        if !image.pixels().is_empty() {
            egui::Context::copy_image(self, color_image(image));
        }
    }
    fn typing(&self) -> bool {
        self.memory(egui::Memory::focused)
            .is_some_and(|id| crate::text::controls::edits(self, id))
    }
    fn release_keyboard(&self) {
        self.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }
    fn control_focused(&self) -> bool {
        let focused = self.memory(egui::Memory::focused).is_some();
        focused && !Page::typing(self) && !target::focused(self)
    }
    fn consume(&self, modifier: Shortcut, key: Key) -> bool {
        use egui::Modifiers as M;
        let m = match modifier {
            Shortcut::Command => M::COMMAND,
            Shortcut::CommandShift => M::COMMAND | M::SHIFT,
            Shortcut::CommandAlt => M::COMMAND | M::ALT,
            Shortcut::Shift => M::SHIFT,
            Shortcut::Alt => M::ALT,
            Shortcut::Plain => M::NONE,
        };
        if key == Key::Other {
            return false;
        }
        // The window's toolkit reports these three as what they mean.
        let meant = |e: &egui::Event| {
            matches!(
                (key, e),
                (Key::C, egui::Event::Copy)
                    | (Key::X, egui::Event::Cut)
                    | (Key::V, egui::Event::Paste(_))
            )
        };
        let system = matches!(modifier, Shortcut::Command)
            && self.input_mut(|i| {
                let found = i.events.iter().position(meant);
                found.map(|at| i.events.remove(at)).is_some()
            });
        if system {
            return true;
        }
        egui::Key::ALL
            .iter()
            .find(|&&k| Key::from(k) == key)
            .is_some_and(|&k| self.input_mut(|i| i.consume_key(m, k)))
    }
    fn input(&self) -> Vec<Input> {
        // Enter belongs to the control that has the focus. A target has no use
        // for it, and the page does.
        let focused = self.memory(|m| m.focused().is_some()) && !target::focused(self);
        self.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Text(s) if s.chars().count() == 1 => {
                        s.chars().next().map(Input::Character)
                    }
                    egui::Event::Key {
                        key, pressed: true, ..
                    } => match Key::from(*key) {
                        Key::Enter if focused => None,
                        k @ (Key::Enter | Key::Backspace | Key::Escape | Key::Delete) => {
                            Some(Input::Press(k))
                        }
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        })
    }
    fn typed(&self) -> Vec<Typed> {
        self.input(|i| {
            let one = |event: &egui::Event| match event {
                egui::Event::Text(text) => Some(Typed::Text(text.clone())),
                event => key_move(event).filter(|k| k.down).map(Typed::Press),
            };
            i.events.iter().filter_map(one).collect()
        })
    }
    fn key_moves(&self) -> Vec<KeyMove> {
        self.input(|i| i.events.iter().filter_map(key_move).collect())
    }
    fn repaint_after(&self, delay: Duration) {
        self.request_repaint_after(delay);
    }
    fn waker(&self) -> Waker {
        let ctx = self.clone();
        Waker(Arc::new(move || ctx.request_repaint()))
    }
    fn set_theme(&self, theme: Theme) {
        theme.apply(self);
    }
    fn set_palette(&self, id: u8) {
        palette::set_current_theme(id);
        self.set_visuals(palette::visuals(id));
    }
    fn zoom(&self) -> f32 {
        self.zoom_factor()
    }
    fn set_zoom(&self, times: f32) {
        self.set_zoom_factor(times);
    }
    fn density(&self) -> f32 {
        self.pixels_per_point()
    }
    fn paint_over(&self, id: &str, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new(id));
        paint(&mut Painting(self.layer_painter(layer)));
    }
    fn close(&self) {
        self.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    fn notices(&self, id: &str, notices: &[Notice<'_>]) -> Option<usize> {
        use crate::components::notification::{show, Corner, Labels, Toast};
        let key = |id: &str| egui::Id::new(("axui-notice", id));
        let labels = Labels {
            dismiss: Secondary(notices.first()?.dismiss),
            error: notices.iter().find_map(|n| n.error).unwrap_or_default(),
        };
        let toasts = notices.iter().map(|notice| Toast {
            id: key(notice.id),
            message: notice.message,
            error: notice.error.is_some(),
            remaining: notice.remaining,
        });
        let toasts: Vec<_> = toasts.collect();
        let page = self.available_rect();
        let page = if page.is_positive() {
            page
        } else {
            self.content_rect()
        };
        let done = show(self, key(id), page, Corner::BottomRight, labels, &toasts);
        let away = done.dismissed.first()?;
        toasts.iter().position(|toast| toast.id == *away)
    }
    fn filter_band(
        &self,
        mark: Icon,
        facets: &[Facet],
        state: &mut ShellState,
        search: &search::Context,
    ) -> ShellEvent {
        use crate::components::shell;
        let panel = egui::TopBottomPanel::top("axui.filter-band")
            .exact_height(shell::HEIGHT)
            .frame(egui::Frame::NONE.fill(palette::current().panel));
        let band = panel.show(self, |ui| {
            shell::band(ui, (mark, ""), facets, &[], state, None, search)
        });
        band.inner
    }
    fn set_fullscreen(&self, on: bool) {
        self.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }
    fn add_face(&self, name: &str, bytes: Vec<u8>) -> bool {
        if ttf_parser::Face::parse(&bytes, 0).is_err() {
            return false;
        }
        use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
        // A family of its own, holding only this face, leaves everyone else's
        // letters alone.
        let own = InsertFontFamily {
            family: egui::FontFamily::Name(name.into()),
            priority: FontPriority::Highest,
        };
        let data = egui::FontData::from_owned(bytes);
        self.add_font(FontInsert::new(name, data, vec![own]));
        self.request_repaint();
        true
    }
    fn fullscreen(&self) -> bool {
        self.input(|i| i.viewport().fullscreen.unwrap_or(false))
    }
    fn set_window_size(&self, width: f32, height: f32) {
        use egui::ViewportCommand as Command;
        self.send_viewport_cmd(Command::Fullscreen(false));
        self.send_viewport_cmd(Command::Maximized(false));
        self.send_viewport_cmd(Command::InnerSize(Vec2::new(width, height)));
    }
    fn now(&self) -> f64 {
        self.input(|i| i.time)
    }
    fn held(&self) -> Held {
        let keys = self.input(|i| i.modifiers);
        Held {
            shift: keys.shift,
            command: keys.command,
            alt: keys.alt,
        }
    }
    fn key_held(&self, key: Key) -> bool {
        key != Key::Other && self.input(|i| i.keys_down.iter().any(|&k| Key::from(k) == key))
    }
    fn wheel(&self) -> f32 {
        wheel::turned(self)
    }
    fn set_title(&self, title: &str) {
        let id = egui::Id::new("axui-window-title");
        let known = self.data(|d| d.get_temp::<String>(id));
        if known.as_deref() != Some(title) {
            self.data_mut(|d| d.insert_temp(id, title.to_owned()));
            self.send_viewport_cmd(egui::ViewportCommand::Title(title.to_owned()));
        }
    }
    fn dropped_files(&self) -> Vec<PathBuf> {
        self.input(|i| {
            let files = i.raw.dropped_files.iter();
            files.filter_map(|f| f.path.clone()).collect()
        })
    }
    fn files_over(&self) -> usize {
        self.input(|i| i.raw.hovered_files.len())
    }
    fn close_question(&self, prompt: &ClosePrompt<'_>) -> Option<CloseChoice> {
        crate::app::close_guard::close_guard_card(self, prompt)
    }
    fn capture(&self, harness: &mut Harness, ready: bool) -> bool {
        harness.capture_when(self, ready)
    }
    fn record(&self, harness: &mut Harness, seek: &mut dyn FnMut(f64)) -> bool {
        harness.record(self, seek)
    }
    fn floating(&self, id: &str, place: Place, draw: Draw<'_>) -> Rect {
        let area = egui::Area::new(egui::Id::new(id))
            .sense(egui::Sense::hover())
            .order(egui::Order::Middle)
            .constrain_to(self.available_rect());
        let (up, down) = (egui::Align2::LEFT_BOTTOM, egui::Align2::LEFT_TOP);
        let area = match place {
            Place::BottomRight(x, y) => area.anchor(egui::Align2::RIGHT_BOTTOM, [-x, -y]),
            Place::TopLeft(x, y) => area.anchor(down, [x, y]),
            Place::BottomLeft(x, y) => area.anchor(up, [x, -y]),
            Place::TopRight(x, y) => area.anchor(egui::Align2::RIGHT_TOP, [-x, y]),
            Place::Centred(p) => area
                .pivot(egui::Align2::CENTER_CENTER)
                .fixed_pos([p.x, p.y]),
            Place::Under(p) => area.pivot(down).fixed_pos([p.x, p.y]),
            Place::Over(p) => area.pivot(up).fixed_pos([p.x, p.y]),
        };
        let rect = area.show(self, |ui| draw(ui)).response.rect;
        Rect {
            x: rect.left(),
            y: rect.top(),
            width: rect.width(),
            height: rect.height(),
        }
    }
    fn strip(&self, id: &str, strip: Strip, draw: Draw<'_>) -> Option<f32> {
        strip::show(self, id, strip, draw)
    }
    fn panel(&self, panel: Panel<'_>, draw: Draw<'_>) {
        match panel {
            Panel::Band { id, edge } => {
                let id = id.to_owned();
                let panel = match edge {
                    Edge::Top => egui::TopBottomPanel::top(id),
                    Edge::Bottom => egui::TopBottomPanel::bottom(id),
                };
                let frame = egui::Frame::NONE
                    .fill(palette::gray_tier(palette::current(), 0x0f))
                    .inner_margin(Pad::by(Pad::Panel, Pad::Snug));
                panel.frame(frame).show(self, |ui| draw(ui));
            }
            Panel::Body { disabled } => {
                let ground = egui::Frame::NONE.fill(palette::current().bg);
                components::page::body_framed(self, ground, |ui| unless(disabled, ui, draw));
            }
            Panel::Scroll {
                id,
                width,
                disabled,
            } => {
                components::page::scroll_body(self, id, width, |ui| unless(disabled, ui, draw));
            }
            Panel::Actions { id } => {
                ActionBar::new(id).show(self, |bar| {
                    let ui = bar.ui();
                    ui.spacing_mut().item_spacing.x = components::action_bar::GAP;
                    draw(ui);
                });
            }
            Panel::Side { id, width } => {
                egui::SidePanel::right(id.to_owned())
                    .exact_width(width)
                    .resizable(false)
                    .frame(panel_frame())
                    .show(self, |ui| draw(ui));
            }
            Panel::Bottom { id, height } => {
                let panel = egui::TopBottomPanel::bottom(id.to_owned()).frame(panel_frame());
                let panel = match height {
                    None => panel.resizable(false),
                    Some((height, (least, most))) => panel
                        .resizable(true)
                        .default_height(height)
                        .height_range(least..=most),
                };
                panel.show(self, |ui| {
                    if height.is_some() {
                        // It keeps the height it was dragged to.
                        ui.take_available_height();
                    }
                    draw(ui);
                });
            }
            Panel::Nav { id, width } => {
                egui::SidePanel::left(id.to_owned())
                    .resizable(false)
                    .default_width(width)
                    .frame(components::panel::nav_panel(false))
                    .show(self, |ui| draw(ui));
            }
            Panel::Rail { id, width } => {
                egui::SidePanel::left(id.to_owned())
                    .resizable(false)
                    .exact_width(width)
                    .frame(
                        egui::Frame::NONE
                            .fill(palette::current().panel)
                            .inner_margin(Pad::by(Pad::Tight, Pad::Snug)),
                    )
                    .show(self, |ui| draw(ui));
            }
            Panel::List { id, width, between } => {
                egui::SidePanel::left(id.to_owned())
                    .resizable(true)
                    .default_width(width)
                    .width_range(between.0..=between.1)
                    .frame(egui::Frame::NONE.fill(palette::current().well))
                    .show(self, |ui| {
                        components::page::scroll_column(ui, id, None, |ui| draw(ui));
                    });
            }
            Panel::Detail { id, width, between } => {
                egui::SidePanel::right(id.to_owned())
                    .resizable(between.0 < between.1)
                    .default_width(width)
                    .width_range(between.0..=between.1)
                    .frame(egui::Frame::NONE.fill(palette::current().panel))
                    .show(self, |ui| {
                        components::page::scroll_column(ui, id, None, |ui| draw(ui));
                    });
            }
            Panel::Explorer(explorer) => {
                explorer.pane().show(self, |ui, _| draw(ui));
            }
        }
    }
    fn sheet(&self, id: &str, title: &str, open: &mut bool, draw: Draw<'_>) {
        components::sheet::show(self, id, title, open, |ui| {
            layout::of_set_width(ui, |ui| draw(ui));
        });
    }
    fn dialog(&self, id: &str, title: &str, width: f32, draw: Draw<'_>) -> bool {
        let modal = components::panel::modal(id, width).heard_as(title);
        modal
            .show(self, |ui| layout::of_set_width(ui, |ui| draw(ui)))
            .dismissed
    }
    fn search_bar(&self, id: &str, query: &mut String, label: &str) {
        ActionBar::new(id).show(self, |bar| {
            bar.search(query, label);
        });
    }
    fn sidebar(
        &self,
        app_id: &str,
        current: Option<usize>,
        places: &[(&str, Icon)],
    ) -> Option<usize> {
        sidebar_of(self, app_id)
            .show(self, current, |rows| {
                for (i, &(label, icon)) in places.iter().enumerate() {
                    rows.item(Some(i), label, icon);
                }
            })
            .clicked
            .flatten()
    }
    fn sidebar_things(
        &self,
        app_id: &str,
        current: Option<usize>,
        things: &[Thing<'_>],
        empty: &str,
    ) -> Option<usize> {
        sidebar_of(self, app_id)
            .show(self, current, |rows| {
                for (i, thing) in things.iter().enumerate() {
                    let indent = f32::from(thing.depth) * 18.0;
                    rows.entry(Some(i), thing.label, thing.icon, indent);
                }
                if things.is_empty() {
                    rows.empty(empty);
                }
            })
            .clicked
            .flatten()
    }
    fn toggle_sidebar(&self, app_id: &str) -> bool {
        self.request_repaint();
        sidebar_of(self, app_id).toggle_hidden() != components::SidebarMode::Hidden
    }
    fn sidebar_file(&self, path: &std::path::Path) {
        self.data_mut(|d| d.insert_temp(sidebar_file_id(), path.to_path_buf()));
    }
    fn document_tabs(
        &self,
        id: &str,
        tabs: &[OpenTab<'_>],
        add: Option<&str>,
        menu: TabMenu,
    ) -> TabRailResponse {
        let (pal, rail) = (palette::current(), on_rail(tabs));
        let band = components::page::Band::top(id)
            .height(HORIZONTAL_TAB_RAIL_HEIGHT)
            .frame(egui::Frame::NONE.fill(pal.panel));
        let rail = band.show(self, |ui| {
            horizontal_tabs_with_menu(ui, id, &rail, add, menu)
        });
        rail.inner
    }
    fn explorer(&self, explorer: &mut Explorer) -> ExplorerResponse {
        explorer.show(self)
    }
}

fn on_rail<'a>(tabs: &[OpenTab<'a>]) -> Vec<HorizontalTab<'a>> {
    let pal = palette::current();
    let shown = |tab: &OpenTab<'a>| {
        let shown = HorizontalTab::new(tab.label, tab.selected).dirty(tab.dirty);
        tab.mark.map_or(shown, |icon| {
            let mark = match icon.mark {
                FileMark::Icon(icon) => TabMark::Icon(icon),
                FileMark::Badge(text) => TabMark::Badge(text),
            };
            shown.mark(mark, icon.color(pal))
        })
    };
    tabs.iter().map(shown).collect()
}

/// The toolkit's own copy of an image, made or renewed if need be.
fn color_image(image: &Image) -> egui::ColorImage {
    let (width, height) = image.size();
    pixels::color_image_auto(width, height, image.pixels())
}
/// The size `image` has when all of it is as large as fits in `room`.
fn fitted(image: &Image, room: Vec2) -> Vec2 {
    let (width, height) = image.size();
    let size = Vec2::new(width as f32, height as f32);
    size * (room.x / size.x).min(room.y / size.y)
}

/// All of `image` in the middle of `room`, as large as fits.
pub(crate) fn paint_fitted(painter: &egui::Painter, room: egui::Rect, image: &Image, radius: f32) {
    let place = egui::Rect::from_center_size(room.center(), fitted(image, room.size()));
    let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
    let texture = texture_of(painter.ctx(), image);
    let shape = egui::epaint::RectShape::filled(place, radius, egui::Color32::WHITE);
    painter.add(shape.with_texture(texture.id(), whole));
}

fn texture_of(ctx: &egui::Context, image: &Image) -> egui::TextureHandle {
    let mut kept = image.kept();
    let texture = kept
        .as_ref()
        .and_then(|(version, texture)| {
            let texture = texture.downcast_ref::<egui::TextureHandle>()?;
            Some((*version, texture.clone()))
        })
        .filter(|(version, _)| *version == image.version());
    match texture {
        Some((_, texture)) => texture,
        None => {
            let most = ctx.input(|i| i.max_texture_side);
            let ([width, height], pixels) = image.within(most);
            let pixels = match pixels {
                Cow::Owned(own) => pixels::color_image_from_opaque_rgba_vec(width, height, own),
                Cow::Borrowed(app) => pixels::color_image_auto(width, height, app),
            };
            let options = if image.is_crisp() {
                egui::TextureOptions {
                    magnification: egui::TextureFilter::Nearest,
                    ..egui::TextureOptions::LINEAR
                }
            } else if image.is_reduced() {
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear))
            } else {
                egui::TextureOptions::LINEAR
            };
            let old = kept.take().map(|(_, old)| old.downcast());
            let texture = if let Some(Ok(old)) = old {
                let mut old: egui::TextureHandle = *old;
                old.set(pixels, options);
                old
            } else {
                ctx.load_texture("axui-image", pixels, options)
            };
            *kept = Some((image.version(), Box::new(texture.clone())));
            texture
        }
    }
}

fn sidebar_file_id() -> egui::Id {
    egui::Id::new("axui.hosted.sidebar.file")
}

/// The app's sidebar, kept where [`Page::sidebar_file`] said, if it did.
fn sidebar_of<'a>(ctx: &egui::Context, app_id: &'a str) -> Sidebar<'a> {
    let bar = Sidebar::new(app_id);
    match ctx.data(|d| d.get_temp::<std::path::PathBuf>(sidebar_file_id())) {
        Some(file) => bar.file(file),
        None => bar,
    }
}

// ---- Parts of the page ----

impl<'a> From<&'a mut egui::Ui> for Ui<'a> {
    fn from(ui: &'a mut egui::Ui) -> Self {
        Self(ui)
    }
}
/// Paints a drawing in `rect`, which it may pass by [`BLEED`].
fn bleeding(p: &egui::Painter, rect: egui::Rect, paint: impl FnOnce(&mut dyn Canvas, Rect)) {
    let clip = rect.expand(BLEED).intersect(p.clip_rect());
    paint(&mut Painting(p.with_clip_rect(clip)), logical(rect));
}
fn answer(r: &egui::Response) -> Row {
    Row {
        clicked: r.clicked(),
        double_clicked: r.double_clicked(),
        pointed: r.hovered() || r.has_focus(),
    }
}

fn plain_field(ui: &mut egui::Ui, entry: Entry<'_>, text: &mut String) -> egui::Response {
    let (name, hint) = (A11y(entry.label), Placeholder(entry.hint));
    let r = if let Some(lines) = entry.lines {
        components::controls::prose_field_with(
            ui,
            text,
            (entry.width, lines),
            name,
            hint,
            entry.tabs,
        )
    } else if entry.bare || entry.prompt.is_some() {
        let mut font = match entry.prompt {
            Some(_) => Token::Mono.font_id(),
            None if entry.title => Token::CardTitle.font_id(),
            None => Token::Control.font_id(),
        };
        font.size *= entry.prompt.unwrap_or(1.0);
        let edit = egui::TextEdit::singleline(text)
            .font(font)
            .hint_text(entry.hint)
            .frame(false)
            .margin(egui::Margin::symmetric(if entry.title { 0 } else { 4 }, 2))
            .desired_width(entry.width);
        let mut r = ui.add(edit);
        components::a11y_text_field(ui, &mut r, entry.label, text);
        r
    } else if entry.secret {
        components::password_field(ui, text, entry.width, name, hint)
    } else if entry.revealed {
        components::controls::revealed_field(ui, text, entry.width, name, hint)
    } else if entry.mono {
        components::monospace_field(ui, text, entry.width, name, hint)
    } else {
        components::text_field(ui, text, entry.width, name, hint)
    };
    // One that the person just left with Tab is not taken back at once.
    if entry.focus && !r.has_focus() && !r.lost_focus() {
        r.request_focus();
    }
    r
}

/// What [`Parts::landing`] and [`Parts::piece`] pass along.
fn carried(ctx: &egui::Context) -> Option<Load> {
    egui::DragAndDrop::payload::<Load>(ctx).map(|load| (*load).clone())
}

fn splitter(part: egui::Rect, divider: Divider<'_>) -> Splitter {
    let (axis, from, span) = if divider.down {
        (SplitterAxis::Vertical, part.top(), part.x_range())
    } else {
        (SplitterAxis::Horizontal, part.left(), part.y_range())
    };
    Splitter::new(axis, from, span, divider.least..=divider.most)
}

/// Scrolls by its bar and the wheel, and leaves a drag to what is in it.
const NO_DRAG: egui::scroll_area::ScrollSource = egui::scroll_area::ScrollSource {
    scroll_bar: true,
    drag: false,
    mouse_wheel: true,
};

impl Parts for egui::Ui {
    fn room(&self) -> Rect {
        logical(self.available_rect_before_wrap())
    }
    fn left(&self) -> (f32, f32) {
        let below = layout::end_below(self).map(|end| end - self.max_rect().top());
        let height = below.unwrap_or_else(|| self.available_height());
        (self.available_width(), height.max(0.))
    }
    fn visible(&self) -> Rect {
        logical(self.clip_rect())
    }
    fn gap(&self) -> f32 {
        self.spacing().item_spacing.x
    }
    fn row_gap(&self) -> f32 {
        self.spacing().item_spacing.y
    }
    fn density(&self) -> f32 {
        self.pixels_per_point()
    }
    fn now(&self) -> f64 {
        self.input(|i| i.time)
    }
    fn repaint_after(&self, delay: Duration) {
        self.ctx().request_repaint_after(delay);
    }
    fn waker(&self) -> Waker {
        Page::waker(self.ctx())
    }
    fn copy_text(&self, value: String) {
        self.ctx().copy_text(value);
    }
    fn open_url(&self, url: &str) {
        self.ctx().open_url(egui::OpenUrl::same_tab(url));
    }
    fn capture_input(&mut self, r: Rect, name: &str) -> Captured {
        let on = self.is_enabled();
        let resp = self.allocate_rect(native(r), egui::Sense::click_and_drag());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Image, on, name));
        if resp.is_pointer_button_down_on() || resp.clicked() {
            resp.request_focus();
        }
        let elsewhere = self.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.any_pressed() && at.is_some_and(|p| !resp.rect.contains(p))
        });
        if !resp.has_focus() || !on || elsewhere || egui::Popup::is_any_open(self.ctx()) {
            if resp.has_focus() {
                resp.surrender_focus();
            }
            return Captured::default();
        }
        let filter = egui::EventFilter {
            tab: false,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        self.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        let activated = resp.clicked();
        self.input(|i| {
            let (m, p) = (i.modifiers, &i.pointer);
            Captured {
                held: true,
                activated,
                events: i.events.iter().flat_map(|e| taken(e, m)).collect(),
                modifiers: [m.shift, m.ctrl, m.alt, m.mac_cmd],
                buttons: [p.primary_down(), p.middle_down(), p.secondary_down()],
                pointer: p.hover_pos().map(|p| Point::new(p.x, p.y)),
                wheel: i.raw_scroll_delta.y,
            }
        })
    }
    fn work_target(&mut self, r: Rect, name: &str) -> Work {
        work::target(self, r, name)
    }
    fn embed(&mut self, r: Rect, name: &str) -> Embedded {
        let on = self.is_enabled();
        let resp = self.allocate_rect(native(r), egui::Sense::click_and_drag());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Other, on, name));
        if resp.clicked() || resp.drag_started() {
            resp.request_focus();
        }
        let filter = egui::EventFilter {
            tab: false,
            horizontal_arrows: true,
            vertical_arrows: true,
            escape: true,
        };
        self.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        let (focused, hovered) = (resp.has_focus(), resp.hovered());
        let inside = |p: &egui::Pos2| resp.rect.contains(*p);
        let point = |p: egui::Pos2| Point::new(p.x, p.y);
        self.input(|i| {
            let m = i.modifiers;
            let given = |e: &egui::Event| match e {
                egui::Event::PointerMoved(p) => inside(p).then(|| Given::Moved(point(*p))),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } if inside(pos) => {
                    let forward = *button == egui::PointerButton::Extra2;
                    Some(match taken_as_is(e) {
                        Some(Taken::Button { at, button, down }) => {
                            Given::Button { at, button, down }
                        }
                        _ => Given::Side {
                            at: point(*pos),
                            forward,
                            down: *pressed,
                        },
                    })
                }
                egui::Event::MouseWheel { unit, delta, .. } if hovered => Some(Given::Wheel {
                    at: point(i.pointer.hover_pos().unwrap_or(resp.rect.center())),
                    by: match unit {
                        egui::MouseWheelUnit::Point => By::Points,
                        egui::MouseWheelUnit::Line => By::Lines,
                        egui::MouseWheelUnit::Page => By::Pages,
                    },
                    across: delta.x,
                    down: delta.y,
                }),
                _ if !focused => None,
                egui::Event::Copy => Some(Given::Copy),
                egui::Event::Cut => Some(Given::Cut),
                egui::Event::Paste(text) => Some(Given::Paste(text.clone())),
                egui::Event::Text(text) => Some(Given::Text(text.clone())),
                e => key_move(e).map(Given::Key),
            };
            Embedded {
                hovered,
                focused,
                modifiers: [m.shift, m.ctrl, m.alt, m.mac_cmd],
                events: match on {
                    true => i.events.iter().filter_map(given).collect(),
                    false => Vec::new(),
                },
            }
        })
    }
    fn trail(&self) -> Vec<Trace> {
        let trace = |e: &egui::Event| match e {
            egui::Event::PointerMoved(p) => Some(Trace::Moved(Point::new(p.x, p.y))),
            egui::Event::PointerGone | egui::Event::WindowFocused(false) => Some(Trace::Gone),
            event => match taken_as_is(event) {
                Some(Taken::Button { at, button, down }) if down => {
                    Some(Trace::Pressed(at, button))
                }
                Some(Taken::Button { at, button, .. }) => Some(Trace::Released(at, button)),
                _ => None,
            },
        };
        self.input(|i| i.events.iter().filter_map(trace).collect())
    }
    fn show_cursor(&mut self, rect: Rect, cursor: Cursor) {
        use egui::CursorIcon as C;
        if !self.rect_contains_pointer(native(rect)) {
            return;
        }
        self.ctx().set_cursor_icon(match cursor {
            Cursor::Arrow => C::Default,
            Cursor::Hand => C::PointingHand,
            Cursor::Crosshair => C::Crosshair,
            Cursor::Cell => C::Cell,
            Cursor::Grab => C::Grab,
            Cursor::Grabbing => C::Grabbing,
            Cursor::ResizeAcross => C::ResizeHorizontal,
            Cursor::ResizeDown => C::ResizeVertical,
            Cursor::Hidden => C::None,
            Cursor::Text => C::Text,
            Cursor::TextDown => C::VerticalText,
            Cursor::Help => C::Help,
            Cursor::Menu => C::ContextMenu,
            Cursor::Working => C::Progress,
            Cursor::Wait => C::Wait,
            Cursor::Link => C::Alias,
            Cursor::Copy => C::Copy,
            Cursor::Move => C::Move,
            Cursor::Refused => C::NotAllowed,
            Cursor::PanAnywhere => C::AllScroll,
            Cursor::ZoomIn => C::ZoomIn,
            Cursor::ZoomOut => C::ZoomOut,
            Cursor::ResizeRising => C::ResizeNeSw,
            Cursor::ResizeFalling => C::ResizeNwSe,
            Cursor::ResizeColumn => C::ResizeColumn,
            Cursor::ResizeRow => C::ResizeRow,
        });
    }
    fn nest(&mut self, how: Nest<'_>, draw: Draw<'_>) {
        nests::nest(self, how, draw);
    }
    fn columns(&mut self, count: usize, draw: &mut dyn FnMut(&mut dyn Parts, usize)) {
        layout::contained(self, |ui| {
            ui.columns(count, |columns| {
                for (i, column) in columns.iter_mut().enumerate() {
                    // A column justifies its content, which spreads a line's
                    // words; `vertical` lays them out plainly.
                    column.vertical(|ui| draw(ui, i));
                }
            });
        });
    }
    fn rows(
        &mut self,
        height: f32,
        gap: f32,
        count: usize,
        draw: &mut dyn FnMut(&mut dyn Parts, usize),
    ) {
        self.scope(|ui| {
            ui.spacing_mut().item_spacing.y = gap;
            let view = ui.clip_rect();
            components::page::rows_in_view(ui, view, height, count, |ui, range| {
                // Each at its own place and height, whatever is in it.
                let top = ui.cursor().left_top();
                let size = Vec2::new(ui.available_width(), height);
                for (place, row) in range.enumerate() {
                    let down = place as f32 * (height + gap);
                    let room = egui::Rect::from_min_size(top + Vec2::new(0., down), size);
                    let room = egui::UiBuilder::new().id_salt(row).max_rect(room);
                    draw(&mut ui.new_child(room), row);
                }
            });
        });
    }
    fn next_row(&mut self) {
        self.end_row();
    }
    fn space(&mut self, points: f32) {
        self.add_space(points);
    }
    fn fill_width(&mut self) {
        self.set_width(self.available_width());
    }
    fn set_height(&mut self, height: f32) {
        self.set_height(height);
    }
    fn words(&mut self, kind: Words, text: &str) {
        let pal = palette::current();
        match kind {
            Words::Plain => {
                self.colored_label(pal.fg_dim, text);
            }
            Words::Heading => {
                self.label(Token::SectionTitle.rich(text, pal));
            }
            Words::GuideTitle => self
                .label(Token::SectionTitle.rich(text, pal))
                .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text)),
            Words::Title => {
                self.label(
                    egui::RichText::new(text)
                        .font(Token::ScreenTitle.font_id())
                        .color(pal.fg),
                );
            }
            Words::Written(style) => {
                crate::text::controls::label(self, text, style);
            }
            Words::Warning => {
                self.colored_label(pal.warn, text);
            }
            Words::Styled(style, None) => {
                self.label(style.rich(text, pal));
            }
            Words::Styled(style, Some(ink)) => {
                self.label(style.rich(text, pal).color(color(ink)));
            }
            Words::Section => {
                components::section_header(self, text);
            }
            Words::LongSection => {
                self.horizontal_top(|ui| {
                    let (bar, _) = ui.allocate_exact_size(Vec2::new(3., 13.), Sense::hover());
                    ui.painter().rect_filled(bar, 1., pal.accent);
                    ui.add(egui::Label::new(Token::Overline.rich(text, pal)).wrap());
                });
            }
        }
    }
    fn text_in_face(&mut self, face: &str, style: Token, text: &str) {
        let family = egui::FontFamily::Name(face.into());
        // Laying text out in a family the toolkit does not have yet panics.
        let there = self
            .ctx()
            .fonts(|f| f.definitions().families.contains_key(&family));
        if there {
            let font = egui::FontId::new(style.spec().size, family);
            let text = egui::RichText::new(text).font(font);
            self.label(text.color(palette::current().fg));
        }
    }
    fn text_at(&mut self, rect: Rect, style: Token, s: &str, ink: Ink, lines: usize, middle: bool) {
        let (rect, ink) = (native(rect), color(ink));
        let galley = style.layout_wrapped(self.painter(), s, ink, rect.width(), lines);
        let mut at = egui::Rect::from_min_size(rect.min, galley.size());
        if middle {
            at = at.translate(Vec2::new(0., (rect.height() - at.height()) / 2.));
        }
        self.painter().galley(at.min, galley, ink);
        let place = ("text_at", rect.min.x as i32, rect.min.y as i32);
        let id = self.id().with(place);
        self.interact(at, id, Sense::hover())
            .widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, s));
    }
    fn prose(&mut self, style: Token, spans: &[Span<'_>], reveal: bool) -> Option<usize> {
        let (response, clicked) = prose(self, style, spans);
        if reveal {
            response.scroll_to_me(Some(egui::Align::Center));
        }
        clicked
    }
    fn prose_width(&mut self, style: Token, spans: &[Span<'_>]) -> f32 {
        let galley = self.painter().layout_job(prose_job(style, spans));
        galley.size().x
    }
    fn output(&mut self, scale: f32, spans: &[Span<'_>]) {
        let mut font = Token::Mono.font_id();
        font.size *= scale;
        let mut job = egui::text::LayoutJob::default();
        for span in spans {
            let ink = color(span.ink);
            let mut format = egui::TextFormat::simple(font.clone(), ink);
            format.background = span.ground.map_or(egui::Color32::TRANSPARENT, color);
            if span.underline {
                format.underline = egui::Stroke::new(1., ink);
            }
            job.append(&typography::veil(span.text.to_owned()), 0., format);
        }
        self.add(egui::Label::new(job).wrap());
    }
    fn icon_at(&mut self, rect: Rect, icon: Icon, ink: Ink) {
        icons::draw_icon(self.painter(), native(rect), icon, color(ink));
    }
    fn image_at(&mut self, rect: Rect, image: &Image, part: Rect, radius: f32) {
        let texture = texture_of(self.ctx(), image);
        let tint = egui::Color32::WHITE;
        let shape = egui::epaint::RectShape::filled(native(rect), radius, tint);
        self.painter()
            .add(shape.with_texture(texture.id(), native(part)));
    }
    fn image_laid_at(&mut self, rect: Rect, image: &Image, laid: Laid) {
        let texture = texture_of(self.ctx(), image);
        // On whole pixels, as the toolkit puts a rectangle.
        let place = native(rect).round_to_pixels(self.pixels_per_point());
        let mut mesh = egui::Mesh::with_texture(texture.id());
        let opacity = laid.opacity;
        for corner in [(0., 0.), (1., 0.), (1., 1.), (0., 1.)] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: place.lerp_inside(egui::Vec2::from(corner)),
                uv: laid.shows(corner).into(),
                color: egui::Color32::from_white_alpha(opacity),
            });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        self.painter().add(mesh);
    }
    fn reveal(&mut self, rect: Rect) {
        self.scroll_to_rect(native(rect), Some(egui::Align::Center));
    }
    fn reveal_first(&mut self, rect: Rect) {
        self.scroll_to_rect(native(rect), Some(egui::Align::TOP));
    }
    fn checkbox(&mut self, label: &str, why: Option<&str>, on: &mut bool) -> bool {
        let mut shown = *on;
        let tick = egui::Ui::checkbox(self, &mut shown, label);
        let tick = ringed(self, tick);
        let Some(reason) = why else {
            *on = shown;
            return tick.changed();
        };
        let state = components::Availability::Blocked(components::Blocked {
            reason,
            remediation: None,
        });
        components::gate_widget(self, &tick, label, &state, WidgetType::Checkbox);
        // The gate does not know whether it is ticked.
        tick.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, false, *on, label));
        false
    }
    fn spinner(&mut self, label: &str) {
        let r = egui::Ui::spinner(self);
        r.widget_info(|| WidgetInfo::labeled(WidgetType::ProgressIndicator, true, label));
    }
    fn fold(&mut self, title: &str, status: Option<&str>, open: &mut bool) -> bool {
        components::fold_header(self, open, title, status.map(str::to_owned))
    }
    fn text_height(&self, style: Token, text: &str, width: f32) -> f32 {
        let ink = egui::Color32::PLACEHOLDER;
        let galley = style.layout_wrapped(self.painter(), text, ink, width, usize::MAX);
        galley.size().y
    }
    fn passage(&mut self, passage: &Passage<'_>) {
        let width = self.available_width();
        let (run, ink) = shaped(self.painter(), passage, width);
        let size = Vec2::new(width, run.size().y);
        let (rect, r) = self.allocate_exact_size(size, Sense::hover());
        r.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, passage.text));
        run.paint(self.painter(), aside(rect, run.size(), passage.side), ink);
    }
    fn passage_at(&mut self, rect: Rect, passage: &Passage<'_>) -> bool {
        let rect = native(rect);
        let (run, ink) = shaped(self.painter(), passage, rect.width());
        let mut at = aside(rect, run.size(), passage.side);
        at.y = rect.center().y - run.size().y / 2.;
        run.paint(self.painter(), at, ink);
        run.truncated()
    }
    fn read_out(&mut self, reading: &Reading<'_>) {
        let rect = native(reading.rect);
        let id = self.make_persistent_id(("read out", reading.name, rect.min.to_string()));
        let response = self.interact(rect, id, Sense::hover());
        let on = self.is_enabled();
        let Some((value, full, about)) = reading.measured else {
            response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, on, reading.name));
            #[cfg(feature = "accesskit")]
            self.ctx()
                .accesskit_node_builder(id, |node| node.set_label(reading.name));
            return;
        };
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(WidgetType::ProgressIndicator, on, reading.name);
            info.value = Some(value);
            info
        });
        #[cfg(feature = "accesskit")]
        self.ctx().accesskit_node_builder(id, |node| {
            node.set_role(egui::accesskit::Role::Meter);
            node.set_min_numeric_value(0.);
            node.set_max_numeric_value(full);
            node.set_description(about);
        });
        #[cfg(not(feature = "accesskit"))]
        let _ = full;
        response.on_hover_text(about);
    }
    fn tip_at(&mut self, rect: Rect, tip: &str) {
        if tip.is_empty() {
            return;
        }
        let rect = native(rect);
        let id = self.make_persistent_id(("tip at", rect.min.to_string()));
        components::told::describe_at(self, rect, tip);
        self.interact(rect, id, Sense::hover()).on_hover_text(tip);
    }
    fn tip_picture(&mut self, rect: Rect, title: &str, image: &Image, side: f32) {
        let rect = native(rect);
        let id = self.make_persistent_id(("tip picture", rect.min.to_string()));
        let over = self.interact(rect, id, Sense::hover());
        over.on_hover_ui(|ui| {
            ui.set_max_width(side);
            if !title.is_empty() {
                ui.label(title);
            }
            let size = fitted(image, Vec2::splat(side));
            let (room, _) = ui.allocate_exact_size(size, Sense::hover());
            paint_fitted(ui.painter(), room, image, Radius::Inset.pt());
        });
    }
    fn text_size(&self, points: f32, text: &str) -> (f32, f32) {
        let (font, ink) = (egui::FontId::proportional(points), egui::Color32::WHITE);
        let galley = self.painter().layout_no_wrap(text.to_owned(), font, ink);
        galley.size().into()
    }
    fn mesh(&mut self, within: Rect, mesh: &Mesh, wearing: Option<&Image>) {
        type Ready = (u8, egui::TextureId, Arc<egui::Mesh>);
        let texture = wearing.map_or_else(egui::TextureId::default, |image| {
            texture_of(self.ctx(), image).id()
        });
        let theme = palette::current_theme();
        let mut kept = mesh.kept();
        let ready = kept
            .as_ref()
            .and_then(|kept| kept.downcast_ref::<Ready>())
            .filter(|ready| (ready.0, ready.1) == (theme, texture))
            .map(|ready| Arc::clone(&ready.2));
        let ready = ready.unwrap_or_else(|| {
            let mut made = egui::Mesh::with_texture(texture);
            made.indices = mesh.triangles().concat();
            made.vertices = mesh
                .corners()
                .iter()
                .map(|corner| egui::epaint::Vertex {
                    pos: at(corner.at),
                    uv: match wearing {
                        Some(_) => at(corner.on),
                        None => egui::epaint::WHITE_UV,
                    },
                    color: color(corner.ink),
                })
                .collect();
            let made = Arc::new(made);
            *kept = Some(Box::new((theme, texture, Arc::clone(&made))));
            made
        });
        self.painter_at(native(within))
            .add(egui::Shape::Mesh(ready));
    }
    fn fact(&mut self, label: &str, value: &str) {
        components::told::as_one(self, &format!("{label}: {value}"), |ui| {
            components::label_value_row(ui, label, value);
        });
    }
    fn separator(&mut self) {
        let centred = self.layout().vertical_align() == egui::Align::Center;
        if !self.layout().is_horizontal() || !centred {
            self.separator();
            return;
        }
        // As tall as a line of words, not as the row so far: that would hold
        // the row at the height it once had.
        let size = Vec2::new(6., self.spacing().interact_size.y);
        let (rect, _) = self.allocate_exact_size(size, Sense::hover());
        let line = self.visuals().widgets.noninteractive.bg_stroke;
        self.painter().vline(rect.center().x, rect.y_range(), line);
    }
    fn group_rule(&mut self) {
        // As far from its neighbours whatever the row's own gap.
        let gap = self.spacing().item_spacing.x;
        components::rule_apart(self, (10.0 - gap).max(0.0));
    }
    fn shortcuts(&mut self, rows: &[(&str, &str)]) {
        components::sheet::shortcut_list(self, rows);
    }
    fn chart(&mut self, height: f32, stacked: bool, chart: &ChartSpec<'_>) -> Charted {
        let shown = if stacked {
            components::chart::stacked_area(self, height, chart)
        } else {
            components::chart::lines(self, height, chart)
        };
        Charted {
            room: logical(shown.response.rect),
            sample: shown.hovered_sample,
            series: shown.hovered_series,
            value: shown.hovered_value,
        }
    }
    fn stats(&mut self, stats: &[Stat<'_>]) {
        stat::strip(self, stats);
    }
    fn press(&mut self, control: Control<'_>) -> Row {
        let quiet = ToolbarActionKind::Neutral;
        let r = match control {
            Control::Refusing { look, label, why } => {
                let r = match look {
                    Look::Primary(width) => components::button_primary(self, width, label),
                    Look::Act(kind) => components::chip(self, label, kind),
                };
                let state = components::Availability::Blocked(components::Blocked {
                    reason: why,
                    remediation: None,
                });
                components::gate(self, &r, label, &state);
                r
            }
            Control::Tool {
                icon,
                label,
                name,
                tooltip,
                kind,
            } => components::toolbar_action(self, icon, label, A11y(name), Tooltip(tooltip), kind),
            Control::Icon {
                icon,
                label,
                tooltip,
                on: None,
            } => components::toolbar_icon_action(self, icon, A11y(label), Tooltip(tooltip), quiet),
            Control::IconAct {
                icon,
                label,
                tooltip,
                kind,
            } => components::toolbar_icon_action(self, icon, A11y(label), Tooltip(tooltip), kind),
            Control::ToolToggle {
                icon,
                label,
                name,
                tooltip,
                on,
            } => components::toolbar_toggle(self, icon, label, A11y(name), Tooltip(tooltip), on),
            Control::Over {
                at: corner,
                icon,
                label,
                tooltip,
            } => components::icon_button_at(
                self,
                at(corner),
                ("over", label),
                icon,
                label,
                Tooltip(tooltip),
                &components::IconButtonKind::Secondary,
            ),
            Control::Link { label, url } => {
                let link = self.hyperlink_to(label, url);
                link.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, label));
                components::told::describe_control(&link, url);
                ringed(self, link)
            }
            Control::Tab { label, selected } => {
                return Row {
                    clicked: components::segmented_tab(self, label, selected),
                    ..Row::default()
                }
            }
            Control::Icon {
                icon,
                label,
                tooltip,
                on: Some(on),
            } => components::toolbar_icon_toggle(self, icon, A11y(label), Tooltip(tooltip), on),
            Control::Button {
                width,
                label,
                primary: true,
            } => components::button_primary(self, width, label),
            Control::Button {
                width,
                label,
                primary: false,
            } => components::button_secondary(self, width, label),
            Control::SwitchLine { label, hint, on } => {
                return Row {
                    clicked: components::settings::switch_line(self, label, hint, on),
                    ..Row::default()
                };
            }
            Control::Act { label, name, kind } => {
                components::chip_named(self, label, A11y(name), kind)
            }
            Control::Place {
                icon,
                label,
                selected,
                folded,
            } => components::nav_item_icon_collapsible_response(
                self,
                label,
                Some(icon),
                selected,
                0.,
                folded,
            ),
            Control::ListRow {
                icon,
                label,
                note,
                selected,
            } => {
                let r = components::list_item_icon(self, label, icon, selected, 0.);
                if !note.is_empty() {
                    let end = r.rect.right_center() - Vec2::new(12., 0.);
                    let (side, dim) = (egui::Align2::RIGHT_CENTER, palette::current().fg_dim);
                    Token::Caption.paint(self.painter(), end, side, note, dim);
                    components::told::describe_control(&r, note);
                }
                r
            }
            Control::Setting {
                label,
                about,
                note,
                on,
            } => {
                return Row {
                    clicked: components::switch_row(self, on, label, Desc(about), note),
                    ..Row::default()
                }
            }
            Control::Chip { chip, selected } => components::band_chip_of(
                self,
                chip.label,
                chip.count.map(components::labels::Count),
                &chip.heard(),
                selected,
            ),
            Control::Switch {
                label,
                tooltip,
                mut on,
            } => {
                let words = Token::Caption.rich(label, palette::current());
                let switch = self.toggle_value(&mut on, words);
                components::a11y_toggle(&switch, label, on);
                components::tooltip(ringed(self, switch), tooltip)
            }
        };
        answer(&r)
    }
    fn footer(&mut self, secondary: &str, primary: &str) -> DialogFooter {
        self.horizontal(|ui| components::dialog_footer(ui, Secondary(secondary), Primary(primary)))
            .inner
    }
    fn segments(&mut self, options: &[(&str, bool)]) -> Option<usize> {
        components::settings::seg_pick(self, options)
    }
    fn choice(&mut self, choice: &Choice<'_>) -> Option<usize> {
        let mut now = choice.chosen;
        let options = choice.options.iter().enumerate().map(|(i, &label)| {
            let about = choice.about.get(i).copied().unwrap_or_default();
            components::inputs::Offered {
                value: Some(i),
                label,
                about,
            }
        });
        let options = options.collect();
        let missing = Placeholder(choice.missing);
        let names = (Id(choice.label), A11y(choice.label), missing);
        let widest = if choice.wide {
            f32::INFINITY
        } else {
            components::inputs::CHOICE_W
        };
        let limits = (widest, choice.why);
        components::inputs::choice_of(self, names, &mut now, options, limits);
        now.filter(|_| now != choice.chosen)
    }
    fn choice_line(
        &mut self,
        id: &str,
        label: &str,
        hint: Option<&str>,
        options: &[(&str, bool)],
    ) -> Option<usize> {
        components::settings::choice_line(self, id, label, hint, options)
    }
    fn theme_thumbnail(&mut self, rect: Rect, theme: Theme) {
        // A point more, for the soft edges of what touches its sides.
        let painter = self.painter_at(native(rect).expand(1.));
        components::theme_thumbnail::paint(&painter, native(rect), palette::palette(theme.id()));
    }
    fn slider(&mut self, label: &str, at: &mut usize, last: usize) -> bool {
        let slider = egui::Slider::new(at, 0..=last)
            .show_value(false)
            .text(label);
        let slider = self.add(slider);
        ringed(self, slider).changed()
    }
    fn amount(&mut self, amount: Amount<'_>, value: &mut i32) -> bool {
        #[allow(clippy::cast_possible_truncation, reason = "the slider's own i32")]
        let shown = |v: f64| (amount.shown)(v as i32);
        let ends = amount.least..=amount.most;
        let step = f64::from(amount.step);
        components::controls::slider_reading(self, A11y(amount.label), value, ends, step, &shown)
            .changed()
    }
    fn amount_slid(&mut self, amount: Amount<'_>, value: i32) -> Option<super::Slid> {
        #[allow(clippy::cast_possible_truncation, reason = "the slider's own i32")]
        let shown = |v: f64| (amount.shown)(v as i32);
        let ends = amount.least..=amount.most;
        let step = f64::from(amount.step);
        let id = self.id().with(("axui.amount-once", amount.label));
        let held = self.data(|d| d.get_temp::<i32>(id));
        let mut now = held.unwrap_or(value);
        let name = A11y(amount.label);
        let r = components::controls::slider_reading(self, name, &mut now, ends, step, &shown);
        let taken = r.is_pointer_button_down_on() || r.has_focus();
        if r.drag_stopped() || r.clicked() || (held.is_some() && !taken) {
            self.data_mut(|d| d.remove::<i32>(id));
            let settled = super::Slid {
                value: now,
                settled: true,
            };
            return (held.is_some() || now != value).then_some(settled);
        }
        if !r.changed() {
            return None;
        }
        self.data_mut(|d| d.insert_temp(id, now));
        Some(super::Slid {
            value: now,
            settled: false,
        })
    }
    fn radio_line(&mut self, label: &str, hint: Option<&str>, chosen: bool) -> bool {
        components::settings::radio_line(self, label, hint, chosen)
    }
    fn slider_line(&mut self, label: &str, stops: &[(f64, &str)], chosen: usize) -> Option<usize> {
        components::settings::slider_line(self, label, stops, chosen)
    }
    fn split_tool(&mut self, tool: super::SplitTool<'_>) -> super::SplitPressed {
        let segment = |icon, accessible_label, tooltip| ToolbarSplitSegment {
            icon,
            accessible_label,
            tooltip,
        };
        let (icon, name, tooltip) = tool.end;
        let r = components::toolbar_split_action(
            self,
            segment(tool.icon, tool.name, tool.tooltip),
            tool.label,
            segment(icon, name, tooltip),
            tool.least,
        );
        super::SplitPressed {
            main: r.primary.clicked(),
            end: r.secondary.clicked(),
        }
    }
    fn toggle_chip(&mut self, label: &str, on: bool) -> bool {
        components::settings::toggle_chip(self, label, on)
    }
    fn position(
        &mut self,
        label: &str,
        value: &mut f64,
        most: f64,
        shown: &dyn Fn(f64) -> String,
    ) -> bool {
        let step = most / 100.;
        components::controls::slider_reading(self, A11y(label), value, 0.0..=most, step, shown)
            .changed()
    }
    fn number(
        &mut self,
        label: &str,
        value: &mut i32,
        (least, most): (i32, i32),
        unit: &str,
    ) -> bool {
        components::inputs::number_field(value, A11y(label))
            .unit(unit)
            .range(f64::from(least)..=f64::from(most))
            .show(self)
            .changed()
    }
    fn color(&mut self, label: &str, rgb: &mut [u8; 3]) -> bool {
        components::color::opaque_color_field(self, rgb, A11y(label)).changed()
    }
    fn color_and_opacity(&mut self, label: &str, rgba: &mut [u8; 4]) -> bool {
        components::color::color_field(self, rgba, A11y(label)).changed()
    }
    fn quantity(&mut self, quantity: Quantity<'_>, value: &mut f64) -> bool {
        let wording = quantity.wording;
        let mut field = components::inputs::number_field(value, A11y(quantity.label));
        if let Some(wording) = wording {
            field = field.worded(wording.show, wording.read);
        }
        if quantity.alone {
            field = field.alone();
        }
        field
            .unit(quantity.unit)
            .speed(quantity.step)
            .range(quantity.least..=quantity.most)
            .show(self)
            .changed()
    }
    #[cfg(feature = "wgpu")]
    fn gpu_image_at(&mut self, rect: Rect, image: &super::GpuImage) {
        scene::paint(self.painter(), native(rect), image);
    }
    fn stops(&mut self, label: &str, stops: &[(f64, &str)], chosen: usize) -> Option<usize> {
        components::stepped_slider(self, label, stops, chosen)
    }
    fn field(&mut self, field: Field<'_>, text: &mut String) -> FieldResponse {
        let r = match field {
            Field::Labelled { label, limit } => {
                self.label(format!("{label}:"));
                let mut r = self.add(
                    egui::TextEdit::singleline(text)
                        .desired_width(f32::INFINITY)
                        .char_limit(limit),
                );
                components::a11y_text_field(self, &mut r, label, text);
                if let Some((i, _)) = text.char_indices().nth(limit) {
                    text.truncate(i);
                }
                r
            }
            Field::Plain(entry) => plain_field(self, entry, text),
            Field::Search { find, width } => {
                let in_bar = width.is_none();
                let width = width.unwrap_or_else(|| components::action_bar::search_width(self));
                let clear = find.clear;
                let clear = clear.unwrap_or(crate::text::strings::Word::ClearSearch.text());
                let (name, clear) = (A11y(find.label), ClearLabel(clear));
                let hint = Placeholder(find.hint);
                let r = components::search_field(self, text, width, name, clear, hint);
                // The editor inside can leave the cursor short of the field's edge.
                // Down a column there is nothing beside it to keep clear.
                if self.layout().is_horizontal() {
                    let short = r.rect.right() - self.cursor().min.x;
                    self.add_space(short.max(0.));
                }
                if in_bar {
                    components::action_bar::search_ends(self, r.rect.right());
                }
                if find.focus {
                    r.request_focus();
                }
                r
            }
        };
        FieldResponse {
            changed: r.changed(),
            submitted: r.lost_focus() && self.input(|i| i.key_pressed(egui::Key::Enter)),
            left: r.lost_focus(),
            focused: r.has_focus(),
            rect: Rect {
                x: r.rect.left(),
                y: r.rect.top(),
                width: r.rect.width(),
                height: r.rect.height(),
            },
        }
    }
    fn wheel_sizes(&mut self, points: &mut f32) {
        crate::text::controls::wheel_font_size(self, self.max_rect(), points);
    }
    fn document(
        &mut self,
        shown: Document<'_>,
        text: &mut String,
        caret: &mut Caret,
        colours: Option<Colours<'_>>,
    ) -> bool {
        use egui::text::{CCursor, CCursorRange};
        let id = egui::Id::new(("axui.document", shown.id));
        if let Some((before, from, at)) = caret.before.take() {
            // The change is a step of its own: undo goes back to what was there.
            let two = |from, at| CCursorRange::two(CCursor::new(from), CCursor::new(at));
            let mut state =
                egui::text_edit::TextEditState::load(self.ctx(), id).unwrap_or_default();
            let mut undoer = state.undoer();
            undoer.add_undo(&(two(from, at), before));
            let after = (two(caret.from, caret.at), text.clone());
            undoer.feed_state(self.input(|i| i.time), &after);
            undoer.add_undo(&after);
            state.set_undoer(undoer);
            state.store(self.ctx(), id);
        }
        let moved = std::mem::take(&mut caret.moved);
        let mut state = egui::text_edit::TextEditState::load(self.ctx(), id).unwrap_or_default();
        // Who opens a text reads it from the top; the toolkit would start at
        // its end.
        let start = state.cursor.is_empty().then(CCursorRange::default);
        let chosen = CCursorRange::two(CCursor::new(caret.from), CCursor::new(caret.at));
        if let Some(range) = moved.then_some(chosen).or(start) {
            state.cursor.set_char_range(Some(range));
            state.store(self.ctx(), id);
        }
        // The toolkit shows a selection only while the text has the keyboard;
        // one found from a search field has to show too.
        let quiet = (!self.memory(|m| m.has_focus(id))).then(|| caret.selection());
        let ground = self.visuals().selection.bg_fill;
        let mut lay_out = |ui: &egui::Ui, text: &dyn egui::TextBuffer, wrap: f32| {
            let text = text.as_str();
            let byte = |at| {
                text.char_indices()
                    .nth(at)
                    .map_or(text.len(), |(byte, _)| byte)
            };
            let (start, end) = quiet.map_or((0, 0), |(start, end)| (byte(start), byte(end)));
            let font = egui::FontId::monospace(shown.points);
            let plain = egui::TextFormat::simple(font, palette::current().fg);
            let found = egui::TextFormat {
                background: ground,
                ..plain.clone()
            };
            let mut job = egui::text::LayoutJob::default();
            // The room given is no wider than what is seen of the page.
            job.wrap.max_width = if shown.wrap { wrap } else { f32::INFINITY };
            let mut column = 0;
            let runs = colours.map_or_else(Vec::new, |colours| colours(text));
            let rest = (text.len(), Ink::STRONG);
            let mut done = 0;
            for (length, ink) in runs.into_iter().chain([rest]) {
                let last = text.len().min(done + length);
                for (from, to, format) in [
                    (done, last.min(start), &plain),
                    (done.max(start), last.min(end), &found),
                    (done.max(end), last, &plain),
                ] {
                    if from < to {
                        let format = egui::TextFormat {
                            color: color(ink),
                            ..format.clone()
                        };
                        with_tabs(&mut job, &text[from..to], &format, &mut column);
                    }
                }
                done = last;
            }
            if job.is_empty() {
                job.append("", 0., plain);
            }
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let scroll = egui::ScrollArea::new([!shown.wrap, true])
            .id_salt(id)
            .auto_shrink([false, false]);
        scrolled(self, scroll, |ui| {
            let width = if shown.wrap {
                ui.available_width()
            } else {
                f32::INFINITY
            };
            // As tall as what is seen of it and no taller, so that a press
            // anywhere lands in the text and a short one has nothing to scroll.
            let seen = Vec2::new(0., ui.available_height());
            let mut kept = text.as_str();
            let edit = if shown.read_only {
                egui::TextEdit::multiline(&mut kept)
            } else {
                egui::TextEdit::multiline(text)
            };
            let mut edited = edit
                .id(id)
                .font(egui::FontId::monospace(shown.points))
                .layouter(&mut lay_out)
                .frame(false)
                .lock_focus(true)
                .desired_width(width)
                .desired_rows(1)
                .min_size(seen)
                .margin(Vec2::new(10., 8.))
                .show(ui);
            if let Some(range) = edited.cursor_range {
                (caret.at, caret.from) = (range.primary.index, range.secondary.index);
            }
            if moved {
                let at = edited.galley.pos_from_cursor(CCursor::new(caret.at));
                ui.scroll_to_rect(at.translate(edited.galley_pos.to_vec2()), None);
                // Only now: the key that moved it (Enter in a search) is
                // still among this frame's, and must not be typed here.
                edited.response.request_focus();
            }
            caret.focused = edited.response.has_focus();
            let lines = edited.response.clone();
            if shown.read_only {
                let mut copy = text.clone();
                components::a11y_text_field(ui, &mut edited.response, shown.label, &mut copy);
                components::told::a11y_lines(&lines);
                return false;
            }
            components::a11y_text_field(ui, &mut edited.response, shown.label, text);
            components::told::a11y_lines(&lines);
            edited.response.changed()
        })
        .inner
    }
    fn level(&mut self, rect: Rect, level: &Level<'_>) -> (Rect, Option<i32>) {
        let shown = level::capsule_in(self, native(rect), level);
        (logical(shown.response.rect), shown.step)
    }
    fn table(
        &mut self,
        table: Table<'_>,
        rows: usize,
        key: &mut dyn FnMut(usize, usize) -> SortValue,
        cell: &mut dyn FnMut(&mut dyn Parts, usize, usize),
    ) -> TableResponse {
        table.show(self, rows, key, |ui, row, col| cell(ui, row, col))
    }
    fn claim(&mut self, width: f32, height: f32) -> Rect {
        logical(self.allocate_space(Vec2::new(width, height)).1)
    }
    fn drawing(
        &mut self,
        size: (f32, f32),
        name: Option<&str>,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    ) {
        let rect = if let Some(name) = name {
            let room = self.claim(size.0, size.1);
            self.picture(room, name, &mut |_| {});
            native(room)
        } else {
            self.allocate_exact_size(size.into(), Sense::hover()).0
        };
        bleeding(self.painter(), rect, paint);
    }
    fn handle(
        &mut self,
        height: f32,
        name: &str,
        said: Said,
        menu: &[Item<'_>],
        draw: Draw<'_>,
    ) -> Handled {
        let size = Vec2::new(self.available_width(), height);
        let (rect, r) = self.allocate_exact_size(size, Sense::click());
        let on = self.is_enabled();
        r.widget_info(|| match said {
            Said::Choice(is) => WidgetInfo::selected(WidgetType::SelectableLabel, on, is, name),
            Said::Toggle(is) => WidgetInfo::selected(WidgetType::Checkbox, on, is, name),
            Said::Button => WidgetInfo::labeled(WidgetType::Button, on, name),
        });
        let keys = self.input(|i| i.modifiers);
        let chosen = if menu.is_empty() {
            None
        } else {
            components::menu::context(&r, menu)
        };
        let row = egui::Layout::left_to_right(egui::Align::Center);
        let inside = egui::UiBuilder::new().max_rect(rect).layout(row);
        self.scope_builder(inside, |ui| draw(ui));
        components::focus_ring(self.painter(), &r, Radius::Inset);
        Handled {
            clicked: r.clicked(),
            other_clicked: r.secondary_clicked(),
            shift: keys.shift,
            command: keys.command,
            chosen,
        }
    }
    fn menu(
        &mut self,
        id: &str,
        items: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
    ) -> Option<String> {
        let (opener, pressed) = layout::opener(self, ("menu", id), draw);
        components::menu::dropped(&opener, pressed, items)
    }
    fn menu_at(&mut self, id: &str, place: Option<Point>, items: &[Item<'_>]) -> Opened {
        let own = self.id().with(("menu at", id));
        let (open, chosen) = components::menu::dropped_at(self, own, place.map(at), items);
        Opened { open, chosen }
    }
    fn drop_down(
        &mut self,
        id: &str,
        width: f32,
        button: &mut dyn FnMut(&mut dyn Parts) -> bool,
        draw: &mut dyn FnMut(&mut dyn Parts) -> bool,
    ) -> bool {
        let (opener, pressed) = layout::opener(self, ("drop down", id), button);
        components::menu::dropped_box(&opener, pressed, width, |ui| draw(ui))
    }
    fn piece(
        &mut self,
        piece: Piece<'_>,
        menu: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts, Row),
    ) -> Touched {
        let rect = native(piece.rect);
        let id = self.id().with(("piece", piece.key));
        let sense = match piece.load {
            Some(_) => Sense::click_and_drag(),
            None => Sense::click(),
        };
        // Its own controls come after it, so they are the ones pressed.
        let r = self.interact(rect, id, sense);
        let (on, kind) = (self.is_enabled(), WidgetType::SelectableLabel);
        r.widget_info(|| WidgetInfo::selected(kind, on, piece.chosen, piece.name));
        let keys = self.input(|i| i.modifiers);
        let chosen = if menu.is_empty() {
            None
        } else {
            components::menu::context(&r, menu)
        };
        let row = answer(&r);
        if let (true, Some(load)) = (r.drag_started_by(egui::PointerButton::Primary), piece.load) {
            egui::DragAndDrop::set_payload(self.ctx(), load());
        }
        let held = r.dragged_by(egui::PointerButton::Primary)
            && egui::DragAndDrop::has_payload_of_type::<Load>(self.ctx());
        let across = egui::Layout::left_to_right(egui::Align::Center);
        let mut inside = egui::UiBuilder::new().max_rect(rect).layout(across);
        if held {
            let above = egui::LayerId::new(egui::Order::Tooltip, id);
            inside = inside.layer_id(above);
            let clip = self.ctx().content_rect();
            self.scope_builder(inside, |ui| {
                ui.set_clip_rect(clip);
                draw(ui, row);
            });
            if let Some(at) = self.ctx().pointer_interact_pos() {
                let by = egui::emath::TSTransform::from_translation(at - rect.center());
                self.ctx().transform_layer_shapes(above, by);
            }
        } else {
            // It may lie anywhere, and takes none of the page's flow.
            let mut inside = self.new_child(inside.id_salt(id));
            draw(&mut inside, row);
            components::focus_ring(self.painter(), &r, Radius::Inset);
        }
        Touched {
            clicked: r.clicked(),
            double_clicked: r.double_clicked(),
            other_clicked: r.secondary_clicked(),
            shift: keys.shift,
            command: keys.command,
            chosen,
            carried: held,
        }
    }
    fn landing(&mut self, rect: Rect) -> Landing {
        let Some(load) = carried(self.ctx()) else {
            return Landing::default();
        };
        let rect = native(rect).intersect(self.clip_rect());
        let at = self.ctx().pointer_interact_pos();
        let mine = self.layer_id();
        // What floats above the page, other than the thing carried, covers it.
        let covered = |at| {
            let top = self.ctx().layer_id_at(at);
            top.is_some_and(|top| top != mine && top.order > mine.order)
        };
        if !self.is_enabled() || !at.is_some_and(|at| rect.contains(at) && !covered(at)) {
            return Landing::default();
        }
        let dropped = self.input(|i| i.pointer.any_released()).then(|| {
            egui::DragAndDrop::clear_payload(self.ctx());
            load.clone()
        });
        Landing {
            over: Some(load),
            dropped,
        }
    }
    fn ground(
        &mut self,
        id: &str,
        menu: &[Item<'_>],
        draw: &mut dyn FnMut(&mut dyn Parts, Option<Sweep>),
    ) -> Ground {
        let rect = self.available_rect_before_wrap();
        let id = self.id().with(("ground", id));
        // No stop for the Tab key: there is nothing to see there.
        let r = self.interact(rect, id, Sense::CLICK | Sense::DRAG);
        type Swept = (Marquee<u64>, bool);
        let mut began = false;
        if r.drag_started_by(egui::PointerButton::Primary) {
            if let Some(at) = self.input(|i| i.pointer.press_origin()) {
                began = true;
                let command = self.input(|i| i.modifiers.command);
                let swept: Swept = (Marquee::begin(at, Default::default()), command);
                self.data_mut(|d| d.insert_temp(id, swept));
            }
        }
        let swept = self.data(|d| d.get_temp::<Swept>(id));
        let sweep = swept.as_ref().and_then(|(marquee, command)| {
            Some(Sweep {
                rect: logical(marquee.rect(self)?),
                began,
                command: *command,
            })
        });
        let mut inside = self.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(id));
        inside.shrink_clip_rect(rect);
        draw(&mut inside, sweep);
        self.advance_cursor_after_rect(rect);
        if let Some((marquee, _)) = swept {
            marquee.paint(self, rect.intersect(self.clip_rect()));
            // The window can lose the pointer without a release.
            if !self.input(|i| i.pointer.primary_down()) {
                self.data_mut(|d| d.remove::<Swept>(id));
            }
        }
        Ground {
            clicked: r.clicked(),
            other_clicked: r.secondary_clicked(),
            chosen: if menu.is_empty() {
                None
            } else {
                components::menu::context(&r, menu)
            },
        }
    }
    fn split(
        &mut self,
        divider: Divider<'_>,
        size: &mut f32,
        draw: &mut dyn FnMut(&mut dyn Parts, bool),
    ) -> bool {
        let room = self.available_rect_before_wrap();
        let edge = splitter(room, divider).interact(self, divider.id, divider.label, size);
        let (mut first, mut second) = (room, room);
        if divider.down {
            first.max.y = room.top() + *size;
            second.min.y = first.max.y;
        } else {
            first.max.x = room.left() + *size;
            second.min.x = first.max.x;
        }
        for (part, last) in [(first, false), (second, true)] {
            let down = egui::Layout::top_down(egui::Align::Min);
            let inside = egui::UiBuilder::new().max_rect(part).layout(down);
            let mut inside = self.new_child(inside.id_salt((divider.id, last)));
            inside.shrink_clip_rect(part);
            draw(&mut inside, last);
        }
        self.advance_cursor_after_rect(room);
        edge.paint(self).changed
    }
    fn divider(&mut self, part: Rect, divider: Divider<'_>, size: &mut f32) -> bool {
        splitter(native(part), divider)
            .show(self, divider.id, divider.label, size)
            .changed
    }
    fn scroll_from(&mut self, id: &str, offset: &mut f32, draw: Draw<'_>) {
        let mut area = egui::ScrollArea::vertical()
            .id_salt(id)
            .auto_shrink([false, false])
            .scroll_source(NO_DRAG);
        let kept =
            egui::scroll_area::State::load(self.ctx(), self.make_persistent_id(egui::Id::new(id)));
        let at = kept.map_or(0.0, |kept| kept.offset.y);
        if (at - *offset).abs() > 0.5 {
            area = area.vertical_scroll_offset(*offset);
        }
        *offset = scrolled(self, area, |ui| draw(ui)).state.offset.y;
    }
    fn scroll_across(&mut self, id: &str, draw: Draw<'_>) {
        let area = egui::ScrollArea::horizontal()
            .id_salt(id)
            .auto_shrink([false, false])
            .scroll_source(NO_DRAG);
        scrolled(self, area, |ui| layout::sliding(ui, |ui| draw(ui)));
    }
    fn explorer_tree(&mut self, explorer: &mut Explorer) -> ExplorerResponse {
        explorer.show_tree(self)
    }
    fn seek_bar(
        &mut self,
        seek: &Seek<'_>,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect, usize),
    ) -> Option<usize> {
        seeking::seek_bar(self, seek, paint)
    }
    fn painted(
        &mut self,
        spot: Spot<'_>,
        name: &str,
        said: Said,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect, Row),
    ) -> Row {
        let radius = Radius::Inset;
        let (rect, mut r) = match spot {
            Spot::Next(width, height) | Spot::Refusing { width, height, .. } => {
                self.allocate_exact_size(Vec2::new(width, height), Sense::click())
            }
            Spot::Card(width, height) => {
                let card = components::card(self, Vec2::new(width, height));
                (card.rect, card.resp)
            }
            Spot::Over { rect, .. } => {
                let id = self.id().with(("painted_over", name));
                (
                    native(rect),
                    self.interact(native(rect), id, Sense::click()),
                )
            }
        };
        if let Spot::Over { .. } = spot {
            r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        let on = self.is_enabled();
        r.widget_info(|| match said {
            Said::Choice(is) => WidgetInfo::selected(WidgetType::RadioButton, on, is, name),
            Said::Toggle(is) => WidgetInfo::selected(WidgetType::Checkbox, on, is, name),
            Said::Button => WidgetInfo::labeled(WidgetType::Button, on, name),
        });
        if let Spot::Over { tooltip, .. } = spot {
            if !tooltip.is_empty() {
                r = components::tooltip(r, tooltip);
            }
        }
        let row = answer(&r);
        let clip = rect.intersect(self.clip_rect());
        let p = self.painter().with_clip_rect(clip);
        paint(&mut Painting(p), logical(rect), row);
        // A card has drawn its own.
        if !matches!(spot, Spot::Card(..)) {
            components::focus_ring(self.painter(), &r, radius);
        }
        if let Spot::Refusing { why, .. } = spot {
            let state = components::Availability::Blocked(components::Blocked {
                reason: why,
                remediation: None,
            });
            let kind = match said {
                Said::Choice(_) => WidgetType::RadioButton,
                Said::Toggle(_) => WidgetType::Checkbox,
                Said::Button => WidgetType::Button,
            };
            components::gate_widget(self, &r, name, &state, kind);
        }
        row
    }
    fn thumbnail(&mut self, rect: Rect, name: &str, image: Option<&Image>, initial: char) -> bool {
        let spot = Spot::Over { rect, tooltip: "" };
        let row = self.painted(spot, name, Said::Button, &mut |_, _, _| {});
        let texture = image.map(|image| texture_of(self.ctx(), image).id());
        let ring = if row.pointed { 1. } else { 0. };
        components::thumb_tile(self.painter(), native(rect), texture, initial, ring);
        row.clicked
    }
    fn picture_card(
        &mut self,
        size: (f32, f32),
        title: &str,
        about: &str,
        selected: bool,
        paint: &mut dyn FnMut(&mut dyn Canvas, Rect),
    ) -> bool {
        components::picture_card(self, size.into(), title, about, selected, |p, rect, _| {
            bleeding(p, rect, paint);
        })
    }
}

impl Surface for egui::Ui {
    fn bounds(&self) -> Rect {
        let r = self.max_rect();
        Rect {
            x: r.left(),
            y: r.top(),
            width: r.width(),
            height: r.height(),
        }
    }
    fn readout(&mut self, r: Rect, d: Readout<'_>) {
        let rect = native(r);
        let pal = palette::current();
        let resp = self.allocate_rect(rect, egui::Sense::hover());
        resp.widget_info(|| WidgetInfo {
            label: Some(d.name.into()),
            current_text_value: Some(d.value.into()),
            ..WidgetInfo::new(WidgetType::Other)
        });
        components::told::a11y_status(&resp);
        let p = self.painter();
        p.rect(
            rect,
            d.radius,
            pal.well,
            egui::Stroke::new(1., pal.edge),
            egui::StrokeKind::Inside,
        );
        let mut size = d.font_size;
        let galley = loop {
            let g = p.layout_no_wrap(d.value.into(), egui::FontId::proportional(size), pal.fg);
            if g.size().x <= rect.width() - 2. * d.inset || size <= d.min_font_size {
                break g;
            }
            size = (size - 2.).max(d.min_font_size);
        };
        // Past the smallest size the value loses its beginning, not its end.
        let room = rect.shrink2(egui::vec2(d.inset, 0.));
        p.with_clip_rect(room.intersect(p.clip_rect())).galley(
            rect.right_bottom() - egui::vec2(d.inset, 18.) - galley.size(),
            galley,
            pal.fg,
        );
    }
    fn tile(&mut self, r: Rect, t: Tile<'_>) -> bool {
        let rect = native(r);
        let pal = palette::current();
        let resp = self.allocate_rect(rect, egui::Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, t.label));
        let (fill, ink) = match t.tone {
            Tone::Neutral => (palette::gray_tier(pal, 0x26), pal.fg),
            Tone::Quiet => (palette::gray_tier(pal, 0x1c), pal.fg_dim),
            Tone::Accent => (pal.accent_soft, pal.accent),
            Tone::Primary => (pal.accent, pal.on_accent),
        };
        let fill = if resp.is_pointer_button_down_on() {
            fill.gamma_multiply(0.75)
        } else if resp.hovered() || t.selected {
            fill.gamma_multiply(1.25)
        } else {
            fill
        };
        let p = self.painter();
        p.rect_filled(rect, t.radius, fill);
        if resp.has_focus() {
            p.rect_stroke(
                rect.expand(2.),
                t.radius + 2.,
                egui::Stroke::new(2., pal.accent),
                egui::StrokeKind::Outside,
            );
        }
        p.with_clip_rect(rect.intersect(p.clip_rect())).text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            t.label,
            egui::FontId::proportional(t.font_size),
            ink,
        );
        resp.clicked()
    }
}

impl Pictures for egui::Ui {
    fn picture(&mut self, r: Rect, name: &str, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        let rect = native(r);
        let on = self.is_enabled();
        self.allocate_rect(rect, egui::Sense::hover())
            .widget_info(|| WidgetInfo::labeled(WidgetType::Image, on, name));
        self.paint(r, paint);
    }
    fn hovering(&self, r: Rect) -> Option<Point> {
        self.rect_contains_pointer(native(r))
            .then(|| self.input(|i| i.pointer.hover_pos()))
            .flatten()
            .map(|p| Point::new(p.x, p.y))
    }
    fn target(&mut self, r: Rect, name: &str) -> Pointer {
        let resp = target::claim(self, r, name, egui::Sense::click());
        let at = |p: egui::Pos2| Point::new(p.x, p.y);
        let pressed = resp.interact_pointer_pos().map(at);
        Pointer {
            hover: resp.hover_pos().map(at),
            held: pressed.filter(|_| resp.is_pointer_button_down_on()),
            click: pressed.filter(|_| resp.clicked()),
            other_click: pressed.filter(|_| resp.secondary_clicked()),
        }
    }
    fn stroke_target(&mut self, r: Rect, name: &str) -> Stroke {
        let on = self.is_enabled();
        let resp = target::claim(self, r, name, egui::Sense::click_and_drag());
        let (down, pos, presses) = self.input(|i| {
            let press = |e: &egui::Event| match *e {
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    ..
                } => Some((pos, button)),
                _ => None,
            };
            let presses: Vec<_> = i.events.iter().filter_map(press).collect();
            (i.pointer.any_down(), i.pointer.interact_pos(), presses)
        });
        let point = |p: egui::Pos2| Point::new(p.x, p.y);
        let here = pos.map(point).filter(|_| on);
        let layer = Some(self.layer_id());
        let pressed = presses.into_iter().find(|&(at, _)| {
            on && resp.interact_rect.contains(at) && self.ctx().layer_id_at(at) == layer
        });
        Stroke {
            hover: resp.hover_pos().map(point),
            pressed: pressed.map(|(at, button)| Press {
                at: point(at),
                other: button != egui::PointerButton::Primary,
            }),
            held: here.filter(|_| down),
            wheel: if resp.hovered() {
                self.input(|i| i.smooth_scroll_delta.y)
            } else {
                0.0
            },
        }
    }
    fn grab_target(&mut self, r: Rect, name: &str) -> Grab {
        let resp = target::claim(self, r, name, egui::Sense::click_and_drag());
        let point = |p: egui::Pos2| Point::new(p.x, p.y);
        let hover = resp.hover_pos().map(point);
        let (wheel, zoom) = self.input(|i| (i.raw_scroll_delta.y, i.zoom_delta()));
        if hover.is_some() {
            wheel::take(self.ctx());
        }
        let moved = if resp.dragged() {
            resp.drag_delta()
        } else {
            Vec2::ZERO
        };
        Grab {
            hover,
            click: resp
                .interact_pointer_pos()
                .filter(|_| resp.clicked())
                .map(point),
            double_clicked: resp.double_clicked(),
            dragged: resp.dragged(),
            moved: (moved.x, moved.y),
            wheel: hover.map_or(0., |_| wheel),
            zoom: hover.map_or(1., |_| zoom),
        }
    }
    fn part(&mut self, r: Rect, name: &str) {
        let on = self.is_enabled();
        let resp = self.allocate_rect(native(r), egui::Sense::hover());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, on, name));
        resp.on_hover_text(name);
    }
    fn paint(&mut self, r: Rect, paint: &mut dyn FnMut(&mut dyn Canvas)) {
        let rect = native(r);
        let p = self.painter();
        paint(&mut Painting(
            p.with_clip_rect(rect.intersect(p.clip_rect())),
        ));
    }
}

/// A passage shaped to a width, and its ink.
fn shaped(
    painter: &egui::Painter,
    passage: &Passage<'_>,
    width: f32,
) -> (crate::text::controls::TextRun, egui::Color32) {
    let ink = color(passage.ink);
    let (style, scale) = (passage.style, passage.scale);
    let side = match passage.side {
        Side::Start => egui::Align::Min,
        Side::Middle => egui::Align::Center,
        Side::End => egui::Align::Max,
    };
    let lines = passage.lines;
    let run = style.wrapped_text_run_scaled(painter, passage.text, ink, width, lines, scale, side);
    (run, ink)
}
/// Shows a scrolling part whose bar wears the theme, as Axui's own rail does.
fn scrolled<R>(
    ui: &mut egui::Ui,
    area: egui::ScrollArea,
    draw: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::scroll_area::ScrollAreaOutput<R> {
    components::scroll::with_scroll_visuals(ui, |ui, own| {
        area.show(ui, |ui| {
            ui.set_style(own);
            draw(ui)
        })
    })
}
/// Where a part of `size` starts when it keeps to one side of `room`'s top.
fn aside(room: egui::Rect, size: Vec2, side: Side) -> egui::Pos2 {
    let spare = room.width() - size.x;
    let left = match side {
        Side::Start => 0.,
        Side::Middle => spare / 2.,
        Side::End => spare,
    };
    egui::Pos2::new(room.left() + left, room.top())
}

fn prose_job(style: Token, spans: &[Span<'_>]) -> egui::text::LayoutJob {
    let font = style.font_id();
    let mut job = egui::text::LayoutJob::default();
    for span in spans {
        let ink = color(span.ink);
        let mut format = egui::TextFormat::simple(font.clone(), ink);
        format.line_height = Some(font.size * 1.45);
        format.background = span.ground.map_or(egui::Color32::TRANSPARENT, color);
        if span.link.is_some() || span.underline {
            format.underline = egui::Stroke::new(1., ink);
        }
        format.italics = span.italic;
        if span.struck {
            format.strikethrough = egui::Stroke::new(1., ink);
        }
        if span.mono {
            let mono = Token::Mono.font_id();
            format.font_id.size *= mono.size / Token::Body.font_id().size;
            format.font_id.family = mono.family;
        } else if span.strong {
            let face = typography::ATLAS_PRIMARY_SEMIBOLD.into();
            format.font_id.family = egui::FontFamily::Name(face);
        }
        job.append(&typography::veil(span.text.to_owned()), 0., format);
    }
    job
}
/// The toolkit's own parts show the keyboard as every other part does.
fn ringed(ui: &egui::Ui, part: egui::Response) -> egui::Response {
    components::focus_ring(ui.painter(), &part, Radius::Inset);
    part
}
fn prose(ui: &mut egui::Ui, style: Token, spans: &[Span<'_>]) -> (egui::Response, Option<usize>) {
    let lay = |spans: &[Span<'_>]| prose_job(style, spans);
    if spans.iter().all(|s| s.link.is_none()) {
        return (ui.label(lay(spans)), None);
    }
    let mut clicked = None;
    let line = ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.;
        for run in spans.chunk_by(|a, b| a.link == b.link) {
            match run[0].link {
                None => _ = ui.label(lay(run)),
                link => {
                    let words: String = run.iter().map(|s| s.text).collect();
                    let run = ui.add(egui::Link::new(lay(run)));
                    run.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, &words));
                    if ringed(ui, run).clicked() {
                        clicked = link;
                    }
                }
            }
        }
    });
    (line.response, clicked)
}
