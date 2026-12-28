//! Runs an app in a window of its own: events in, frames out, and sleep in
//! between.
use super::core::{Command, Core, Output, Shot};
use super::editor::Typing;
use super::guests::{self, Starting};
use super::input::{Button, Cursor, Event, Press};
use super::keys;
use super::saved::{self, Kept, Placed};
use super::shell::Shell;
use super::text::Text;
use super::tree::Known;
use super::view::View;
use crate::app::hosted::{App, By, Context, Host, Shelf, Waker};
use crate::app::runtime::{AppSpec, Harness};
use crate::design::{palette, theme::Theme};
use crate::surface::Point;
use std::ffi::OsString;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition, PhysicalSize, Size};
use winit::event::{
    ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::ModifiersState;
use winit::window::{CursorIcon, Fullscreen, Icon, ImePurpose, Window, WindowAttributes, WindowId};

/// The least time between two frames nothing but the page asked for. There is
/// no display to wait for here, so this is what paces an animation.
const FRAME: Duration = Duration::from_millis(16);
/// How long a page that was woken waits for the system to want a frame. Wayland
/// wants none of a window that is covered or on another workspace.
const UNSEEN: Duration = Duration::from_millis(500);
/// Prints how long each frame took, for measuring.
const TIMES: &str = "AXUI_OWN_TIMES";

/// What another thread has for the window.
pub enum Told {
    /// The page has something new to show.
    Woken,
    /// Assistive technology listens, no longer does, or asks for something.
    Heard(accesskit_winit::Event),
}
impl From<accesskit_winit::Event> for Told {
    fn from(event: accesskit_winit::Event) -> Self {
        Self::Heard(event)
    }
}

struct Running<A, B> {
    spec: AppSpec,
    harness: Harness,
    /// What the command line names for the app.
    args: Vec<OsString>,
    /// Taken once there is a window.
    build: Option<B>,
    app: Option<A>,
    core: Rc<Core>,
    shell: Shell,
    kept: Kept,
    /// How the window was left, and is now.
    placed: Placed,
    saved: Instant,
    opened: Instant,
    view: Option<View>,
    /// The window's, which not every system can be asked for.
    title: String,
    proxy: EventLoopProxy<Told>,
    mods: ModifiersState,
    next: Option<Instant>,
    /// Since when it is to run the page for something other than input.
    woken: Option<Instant>,
    /// The field an input method is on for.
    typing: Option<Typing>,
    /// What assistive technology knows of the page.
    known: Known,
    times: bool,
    /// Where a picture is to show the pointer.
    hover: Option<Point>,
    /// The finger that is on the screen.
    finger: Option<u64>,
    failed: Option<String>,
}

pub fn run<A: App + 'static>(
    spec: AppSpec,
    args: Vec<OsString>,
    build: impl FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A + 'static,
) -> Result<(), String> {
    let events = EventLoop::with_user_event().build();
    let events = events.map_err(|e| e.to_string())?;
    let proxy = events.create_proxy();
    let waking = proxy.clone();
    let waker = Waker(Arc::new(move || {
        // It fails only once the window is gone and nobody is waiting.
        let _ = waking.send_event(Told::Woken);
    }));
    let harness = Harness::from_env();
    if let Some(palettes) = spec.host_palettes {
        palette::install_host_palettes(palettes);
    }
    palette::set_current_theme(Theme::default().id());
    let core = Rc::new(Core::new(Text::new(), waker));
    core.with(|s| {
        for face in spec.fonts {
            s.text.add_face(face.family, face.bytes.to_vec());
        }
    });
    #[cfg(feature = "wgpu")]
    if spec.renderer == crate::app::runtime::Renderer::Wgpu {
        // An app that finds none says so on its own page.
        match super::scenes::Scenes::open() {
            Ok(scenes) => core.with(|s| s.scenes = Some(scenes)),
            Err(error) => eprintln!("{}: no graphics device: {error}", spec.name),
        }
    }
    let fleet = crate::design::theme::open_fleet_store();
    // A harness run leaves nothing behind and finds nothing.
    let path = saved::path(spec.app_id).filter(|_| !harness.is_harness);
    let kept = Kept::open(path);
    let placed = kept.values.get(saved::WINDOW);
    let placed = placed.and_then(|words| Placed::read(words));
    let placed = placed.unwrap_or(Placed::new(spec.maximized));
    core.with(|s| s.times = harness.zoom.unwrap_or(placed.zoom));
    let mut running = Running {
        spec,
        args,
        build: Some(build),
        app: None,
        core,
        shell: Shell::new(spec, fleet, !harness.compact),
        harness,
        kept,
        placed,
        saved: Instant::now(),
        opened: Instant::now(),
        view: None,
        title: spec.name.to_owned(),
        proxy,
        mods: ModifiersState::empty(),
        next: None,
        woken: None,
        typing: None,
        known: Known::default(),
        times: std::env::var_os(TIMES).is_some(),
        hover: hover(),
        finger: None,
        failed: None,
    };
    running.core.with(|s| {
        s.clipboard.connect();
        #[cfg(target_os = "linux")]
        s.clipboard
            .connect_wayland(super::wayland::Wayland::open(events.owned_display_handle()));
    });
    events.run_app(&mut running).map_err(|e| e.to_string())?;
    running.failed.map_or(Ok(()), Err)
}

/// `RASAT_HOVER=x,y` rests the pointer there for a screenshot of what a page
/// shows under it.
fn hover() -> Option<Point> {
    std::env::var_os("RASAT_SHOT")?;
    let place = std::env::var("RASAT_HOVER").ok()?;
    let (x, y) = place.split_once(',')?;
    Some(Point::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// An app's own size, or as much of it as the largest screen has room for.
fn fitting(events: &ActiveEventLoop, [width, height]: [f32; 2]) -> [f32; 2] {
    let area = |size: &LogicalSize<f32>| size.width * size.height;
    let screens = events
        .available_monitors()
        .map(|screen| screen.size().to_logical::<f32>(screen.scale_factor()));
    match screens.max_by(|a, b| area(a).total_cmp(&area(b))) {
        // Some systems do not say how large a screen is.
        Some(screen) if area(&screen) > 0.0 => [width.min(screen.width), height.min(screen.height)],
        _ => [width, height],
    }
}

fn attributes(
    spec: &AppSpec,
    harness: &Harness,
    size: [f32; 2],
    maximized: bool,
) -> WindowAttributes {
    let logical = |[width, height]: [f32; 2]| LogicalSize::new(width, height);
    let mut window = Window::default_attributes()
        .with_title(spec.name)
        .with_inner_size(harness.size.map_or(
            Size::Logical(logical(size).cast()),
            // A harness counts pixels, so its picture has the size it asked for.
            |[width, height]| PhysicalSize::new(width as u32, height as u32).into(),
        ))
        .with_maximized(maximized && harness.size.is_none())
        // The title bar is the shell's.
        .with_decorations(false);
    // A size a harness asks for may be under the least a person can choose.
    if harness.size.is_none() {
        window = window.with_min_inner_size(logical(spec.min_size));
    }
    if let Some([x, y]) = harness.pos {
        window = window.with_position(LogicalPosition::new(x, y));
    }
    let picture = spec.icon.and_then(|png| image::load_from_memory(png).ok());
    if let Some(picture) = picture.map(|picture| picture.into_rgba8()) {
        let (width, height) = picture.dimensions();
        window = window.with_window_icon(Icon::from_rgba(picture.into_raw(), width, height).ok());
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use winit::platform::{wayland, x11};
        let named = wayland::WindowAttributesExtWayland::with_name(window, spec.app_id, "");
        window = x11::WindowAttributesExtX11::with_name(named, spec.app_id, "");
    }
    window
}

impl<A: App, B: FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A> Running<A, B> {
    fn scale(&self) -> f32 {
        let screen = self.view.as_ref().map(|view| view.window.scale_factor());
        screen.unwrap_or(1.0) as f32 * self.core.with(|s| s.times)
    }

    fn redraw(&self) {
        if let Some(view) = &self.view {
            view.window.request_redraw();
        }
    }

    fn tell(&self, event: Event) {
        self.core.with(|s| s.push(event));
        self.redraw();
    }

    fn save(&mut self) {
        self.saved = Instant::now();
        if let Some(shelf) = &self.shell.shelf {
            shelf.finish();
        }
        let Some(app) = &mut self.app else { return };
        // Over what there is: a guest that is not open now keeps its own.
        let mut values = self.kept.values.clone();
        guests::save(app, &mut values);
        self.placed.zoom = self.core.with(|s| s.times);
        values.insert(saved::WINDOW.to_owned(), self.placed.written());
        if app.keeps_layout() {
            let layout = self.core.with(|s| saved::layout(s));
            values.insert(saved::LAYOUT.to_owned(), layout);
        } else {
            values.remove(saved::LAYOUT);
        }
        if let Err(error) = self.kept.save(values) {
            eprintln!("{}: could not save: {error}", self.spec.name);
        }
    }

    fn fail(&mut self, events: &ActiveEventLoop, error: String) {
        self.failed = Some(error);
        events.exit();
    }

    fn describe(&mut self) -> Output {
        let (Some(app), Some(view)) = (&mut self.app, &self.view) else {
            return Output::default();
        };
        let size = view.window.inner_size();
        let maximized = view.window.is_maximized();
        let fullscreen = view.window.fullscreen().is_some();
        self.core.with(|s| {
            s.maximized = maximized;
            s.fullscreen = fullscreen;
        });
        // A page that fills the screen for a while leaves the window as it was.
        if !fullscreen {
            self.placed.maximized = maximized;
            if !maximized {
                let size = size.to_logical::<f32>(view.window.scale_factor());
                self.placed.size = Some([size.width, size.height]);
            }
        }
        let pixels = (size.width as f32, size.height as f32);
        let screen = view.window.scale_factor() as f32;
        let now = self.opened.elapsed().as_secs_f64();
        let shell = &mut self.shell;
        self.core
            .settled(pixels, screen, now, |core| shell.frame(core, app))
    }

    /// Runs the page. `seen` is false for a window that the system shows nobody:
    /// it gets no frames, but work that finished must still reach the page.
    fn frame(&mut self, events: &ActiveEventLoop, seen: bool) {
        if self.app.is_none() {
            return;
        }
        self.woken = None;
        let start = Instant::now();
        if let Some(at) = self.hover {
            self.core.with(|s| s.push(Event::Moved(at)));
        }
        let output = self.describe();
        if let Some(title) = &output.title {
            title.clone_into(&mut self.title);
        }
        let described = Instant::now();
        #[cfg_attr(
            not(feature = "wgpu"),
            allow(unused_mut, reason = "only scenes change them")
        )]
        let mut items = self.core.with(|s| std::mem::take(&mut s.items));
        #[cfg(feature = "wgpu")]
        self.core.with(|s| {
            if let Some(scenes) = &mut s.scenes {
                scenes.develop(&mut items);
            }
        });
        let count = items.len();
        let Some(view) = &mut self.view else { return };
        let areas = match seen {
            true => view.draw(items),
            false => Vec::new(),
        };
        self.core.with(|s| {
            if s.heard_out {
                view.tell(|| self.known.news(s, &self.title));
            }
        });
        let drawn = Instant::now();
        if !areas.is_empty() {
            if let Err(error) = view.show(&areas) {
                return self.fail(events, error.to_string());
            }
        }
        if self.times {
            let ms = |from: Instant, to: Instant| (to - from).as_secs_f64() * 1000.0;
            eprintln!(
                "frame: describe {:.2} ms, draw {:.2} ms, show {:.2} ms, {count} items, {} px in {} areas",
                ms(start, described),
                ms(described, drawn),
                ms(drawn, Instant::now()),
                areas.iter().map(|area| area.size()).sum::<i64>(),
                areas.len(),
            );
        }
        if seen {
            self.take_shot(events);
        }
        self.obey(&output);
        self.follow(output.typing);
        let waiting = self.core.with(|s| s.waiting());
        if waiting || output.unsettled || !seen {
            self.redraw();
        }
        self.next = output.again.map(|delay| start + delay.max(FRAME));
        if output.close && (output.agreed == Some(true) || self.may_close()) {
            events.exit();
        } else if self
            .app
            .as_ref()
            .is_some_and(|app| self.saved.elapsed() > app.save_every())
        {
            self.save();
        }
    }

    fn take_shot(&mut self, events: &ActiveEventLoop) {
        let due = self.core.with(|s| match std::mem::take(&mut s.shot) {
            Shot::Due(path) => {
                s.shot = Shot::Written;
                Some(path)
            }
            other => {
                s.shot = other;
                None
            }
        });
        let (Some(path), Some(view)) = (due, &self.view) else {
            return;
        };
        match view.write(&path) {
            Ok(()) => {}
            Err(error) => self.fail(events, format!("{}: {error}", path.display())),
        }
    }

    /// Lets an input method work beside the caret of the field typed in.
    fn follow(&mut self, typing: Option<Typing>) {
        let before = std::mem::replace(&mut self.typing, typing);
        let Some(view) = &self.view else { return };
        let window = &view.window;
        let field = |typing: Option<Typing>| typing.map(|typing| typing.id);
        if field(before) != field(typing) {
            // What it began in one field is not for the next.
            if before.is_some() {
                window.set_ime_allowed(false);
                self.core.with(|s| s.preedit.clear());
            }
            if let Some(typing) = typing {
                window.set_ime_purpose(if typing.secret {
                    ImePurpose::Password
                } else {
                    ImePurpose::Normal
                });
                window.set_ime_allowed(true);
            }
        }
        if let Some(Typing { at, .. }) = typing.filter(|_| typing != before) {
            let scale = self.scale();
            window.set_ime_cursor_area(
                PhysicalPosition::new(at.x * scale, at.y * scale),
                PhysicalSize::new(at.width * scale, at.height * scale),
            );
        }
    }

    fn compose(&self, event: Ime) {
        match event {
            Ime::Preedit(words, _) => self.core.with(|s| s.preedit = words),
            Ime::Commit(words) => {
                self.core.with(|s| s.preedit.clear());
                for c in words.chars() {
                    self.tell(Event::Text(c));
                }
            }
            Ime::Enabled | Ime::Disabled => self.core.with(|s| s.preedit.clear()),
        }
        self.redraw();
    }

    /// Does what the frame asked of the window.
    fn obey(&self, output: &Output) {
        let Some(view) = &self.view else { return };
        let window = &view.window;
        window.set_cursor(match output.cursor {
            Cursor::Arrow => CursorIcon::Default,
            Cursor::Hand => CursorIcon::Pointer,
            Cursor::Text => CursorIcon::Text,
            Cursor::Named(cursor) => keys::pointer(cursor).unwrap_or_default(),
            Cursor::Resize(side) => keys::arrows(side),
        });
        let hidden = matches!(output.cursor, Cursor::Named(c) if keys::pointer(c).is_none());
        window.set_cursor_visible(!hidden);
        if let Some(title) = &output.title {
            window.set_title(title);
        }
        if let Some(on) = output.fullscreen {
            window.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        }
        if let Some((width, height)) = output.size {
            window.set_fullscreen(None);
            window.set_maximized(false);
            let scale = self.scale();
            // The system may keep the size it has, and says so if not.
            let _ = window.request_inner_size(PhysicalSize::new(width * scale, height * scale));
        }
        for link in &output.links {
            if let Err(error) = webbrowser::open(link) {
                eprintln!("{}: could not open {link}: {error}", self.spec.name);
            }
        }
        // A system that refuses to move a window leaves it where it is.
        let _ = match output.command {
            Some(Command::Drag) => window.drag_window(),
            Some(Command::Resize(side)) => window.drag_resize_window(keys::direction(side)),
            Some(Command::Minimize) => {
                window.set_minimized(true);
                Ok(())
            }
            Some(Command::Maximize) => {
                window.set_maximized(!window.is_maximized());
                Ok(())
            }
            None => Ok(()),
        };
    }

    fn key(&self, event: &KeyEvent) {
        self.tell(Event::Move(keys::moved(event, self.mods)));
        if event.state != ElementState::Pressed {
            return;
        }
        self.tell(Event::Key(Press {
            key: keys::key(event),
            mods: keys::mods(self.mods),
            repeat: event.repeat,
        }));
        let mods = keys::mods(self.mods);
        let writes = !mods.command && !mods.alt;
        for c in event.text.iter().flat_map(|text| text.chars()) {
            if writes && !c.is_control() {
                self.tell(Event::Text(c));
            }
        }
    }

    /// Whether the app lets its window go. One that does not shows why.
    fn may_close(&mut self) -> bool {
        let shelf = self.shell.shelf.as_ref();
        let may =
            self.app.as_mut().is_none_or(App::may_close) && shelf.is_none_or(Shelf::may_close);
        if !may {
            self.redraw();
        }
        may
    }

    fn wheel(&self, delta: MouseScrollDelta) {
        /// How far one notch of a wheel goes, in points.
        const NOTCH: f32 = 40.0;
        let (by, across, down) = match delta {
            MouseScrollDelta::LineDelta(across, down) => (By::Lines, across, down),
            MouseScrollDelta::PixelDelta(by) => {
                let scale = self.scale();
                (By::Points, by.x as f32 / scale, by.y as f32 / scale)
            }
        };
        let unit = if by == By::Lines { NOTCH } else { 1.0 };
        self.tell(Event::Turn(by, across, down));
        let mods = keys::mods(self.mods);
        self.tell(Event::rolled(across * unit, down * unit, mods));
    }

    /// The first finger is the pointer; others are not told apart yet.
    fn touch(&mut self, touch: &Touch) {
        if *self.finger.get_or_insert(touch.id) != touch.id {
            return;
        }
        let scale = self.scale();
        let at = touch.location;
        self.tell(Event::Moved(Point::new(
            at.x as f32 / scale,
            at.y as f32 / scale,
        )));
        match touch.phase {
            TouchPhase::Started => {
                self.tell(Event::Finger(true));
                self.tell(Event::Button(Button::Primary, true));
            }
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {
                // One the system took over has pressed nothing.
                if touch.phase == TouchPhase::Cancelled {
                    self.core.with(|s| s.let_go());
                }
                self.tell(Event::Button(Button::Primary, false));
                self.tell(Event::Left);
                self.tell(Event::Finger(false));
                self.finger = None;
            }
        }
    }

    fn front(&mut self, front: bool) {
        self.tell(Event::Front(front));
        if front {
            // Settings may have changed the theme while this was behind.
            self.shell.refresh();
            if let Some(app) = &mut self.app {
                app.on_activate(&Context(&*self.core, None));
            }
        }
    }
}

impl<A: App, B: FnOnce(&Host<'_>, Harness, Vec<OsString>) -> A> ApplicationHandler<Told>
    for Running<A, B>
{
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.view.is_some() {
            return;
        }
        let size = fitting(events, self.placed.size.unwrap_or(self.spec.size));
        match View::open(
            events,
            attributes(&self.spec, &self.harness, size, self.placed.maximized),
            self.proxy.clone(),
        ) {
            Ok(view) => self.view = Some(view),
            Err(error) => return self.fail(events, error),
        }
        if let Some(build) = self.build.take() {
            let start = Starting {
                core: &self.core,
                values: &self.kept.values,
            };
            let waker = self.core.waker.clone();
            let shelf = self
                .shell
                .shelf
                .insert(Shelf::of(&self.spec, &self.harness, waker));
            let app = build(
                &Host(&start, shelf.clone()),
                self.harness.clone(),
                std::mem::take(&mut self.args),
            );
            let layout = self.kept.values.get(saved::LAYOUT);
            if let Some(layout) = layout.filter(|_| app.keeps_layout()) {
                self.core.with(|s| saved::restore(s, layout));
            }
            self.app = Some(app);
        }
        self.redraw();
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(view) = &mut self.view {
            view.pass_on(&event);
        }
        match event {
            WindowEvent::RedrawRequested => self.frame(events, true),
            WindowEvent::CloseRequested => {
                if self.may_close() {
                    events.exit();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.redraw(),
            WindowEvent::Focused(front) => self.front(front),
            WindowEvent::ModifiersChanged(mods) => {
                self.mods = mods.state();
                self.core.with(|s| {
                    s.mods = keys::mods(self.mods);
                    s.held_keys = keys::held(self.mods);
                });
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(&event),
            WindowEvent::Ime(event) => self.compose(event),
            WindowEvent::CursorMoved { position, .. } => {
                let scale = self.scale();
                let at = Point::new(position.x as f32 / scale, position.y as f32 / scale);
                self.tell(Event::Moved(at));
            }
            WindowEvent::CursorLeft { .. } => self.tell(Event::Left),
            WindowEvent::MouseWheel { delta, .. } => self.wheel(delta),
            WindowEvent::PinchGesture { delta, .. } => {
                self.tell(Event::Zoom((delta as f32).exp()));
            }
            WindowEvent::DroppedFile(path) => {
                self.core.with(|s| {
                    s.dropped.push(path);
                    s.files_over = 0;
                });
                self.redraw();
            }
            WindowEvent::HoveredFile(_) => {
                self.core.with(|s| s.files_over += 1);
                self.redraw();
            }
            WindowEvent::HoveredFileCancelled => {
                self.core.with(|s| s.files_over = 0);
                self.redraw();
            }
            WindowEvent::Touch(touch) => self.touch(&touch),
            WindowEvent::MouseInput { state, button, .. } => {
                let down = state == ElementState::Pressed;
                let side = |forward| Event::Side { forward, down };
                let button = match button {
                    MouseButton::Left => Button::Primary,
                    MouseButton::Middle => Button::Middle,
                    MouseButton::Right => Button::Secondary,
                    MouseButton::Back => return self.tell(side(false)),
                    MouseButton::Forward => return self.tell(side(true)),
                    MouseButton::Other(_) => return,
                };
                self.tell(Event::Button(button, down));
            }
            _ => {}
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, told: Told) {
        use accesskit_winit::WindowEvent::{
            AccessibilityDeactivated, ActionRequested, InitialTreeRequested,
        };
        if let Told::Heard(event) = told {
            self.core.with(|s| match event.window_event {
                InitialTreeRequested => {
                    s.heard_out = true;
                    self.known = Known::default();
                }
                AccessibilityDeactivated => s.heard_out = false,
                ActionRequested(ask) => s.ask(ask),
            });
        }
        self.woken.get_or_insert_with(Instant::now);
        self.redraw();
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.woken.is_some_and(|since| since.elapsed() >= UNSEEN) {
            self.frame(events, false);
        }
        let unseen = self.woken.map(|since| since + UNSEEN);
        let flow = match self.next {
            Some(next) if next <= Instant::now() => {
                self.next = None;
                self.redraw();
                unseen.map_or(ControlFlow::Wait, ControlFlow::WaitUntil)
            }
            Some(next) => ControlFlow::WaitUntil(unseen.map_or(next, |at| at.min(next))),
            None => unseen.map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        };
        events.set_control_flow(flow);
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.save();
        if let Some(app) = &mut self.app {
            for guest in app.guests() {
                guest.on_exit();
            }
            app.on_exit();
        }
    }
}
