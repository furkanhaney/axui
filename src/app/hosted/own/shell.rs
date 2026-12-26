//! What surrounds every app's page: the title bar with its menus and window
//! buttons, the About sheet, tooltips, and the edges that resize the window.
use super::brush::{Brush, MIDDLE, START};
use super::controls::focus_ring;
use super::core::{id, layer, Command, Core, Kind};
use super::flow::Flow;
use super::icons;
use super::input::{Cursor, Side};
use super::mark::Mark;
use super::menu::{self, Picked};
use super::pane::Pane;
use super::surface::ring;
use super::{guests, tabs};
use crate::app::hosted::backend::Page as _;
use crate::app::hosted::{App, Context, Key, Shortcut, Ui, WindowTabs};
use crate::app::hosted::{Shelf, Wall};
use crate::app::prefs::{Store, POLL_INTERVAL};
use crate::app::runtime::{kit_menus, merge_menus, AppSpec};
use crate::components::menu::{Item, Menu};
use crate::components::tabs::{TabRailResponse, HORIZONTAL_TAB_RAIL_HEIGHT};
use crate::components::titlebar::WINDOW_CONTROL_W;
use crate::design::geometry::{Height, Radius};
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Ink, Point, Rect};
use crate::text::strings::{set_lang, word, Lang, Word};
use std::time::Duration;

/// The bar and the hairline around it.
const BAR: f32 = crate::components::titlebar::HEIGHT + 2.0;
const MARK: f32 = 18.0;
/// The same with the window's tabs in it.
const TABBED: f32 = HORIZONTAL_TAB_RAIL_HEIGHT + 2.0;
const TABBED_MARK: f32 = 24.0;

pub struct Shell {
    spec: AppSpec,
    fleet: Store,
    /// Whether the window wears a title bar at all.
    bar: bool,
    menu: Option<usize>,
    /// The menu was opened by a key, so its first row is to have the keyboard
    /// once it is there.
    enter: bool,
    about: bool,
    mark: Mark,
    /// When and where the title bar was last pressed.
    pressed: Option<(f64, Point)>,
    /// What the app keeps, so the bar can say that it is not saved yet.
    pub shelf: Option<Shelf>,
}

impl Shell {
    pub fn new(spec: AppSpec, fleet: Store, bar: bool) -> Self {
        Self {
            spec,
            fleet,
            bar,
            menu: None,
            enter: false,
            about: false,
            mark: Mark::default(),
            pressed: None,
            shelf: None,
        }
    }

    /// Reads the shared preferences again, in case Settings changed them.
    pub fn refresh(&mut self) {
        let _ = self.fleet.poll();
    }

    /// Draws one whole window.
    pub fn frame(&mut self, core: &Core, app: &mut impl App) {
        if core.consume(Shortcut::Command, Key::Q) {
            core.close();
        }
        if self.bar {
            // Settings may change while this window is open.
            let _ = self.fleet.poll_throttled(POLL_INTERVAL);
            core.with(|s| s.again(POLL_INTERVAL));
            app.before_frame(&Context(core, None));
        }
        let shared = || crate::app::preferences::language(&self.fleet);
        let lang = app.language().or_else(shared);
        set_lang(lang.unwrap_or_else(Lang::from_environment));
        if self.bar {
            self.title_bar(core, app);
        }
        // Asked before the page is drawn, so that its question is on it.
        if core.with(|s| s.out.close) {
            let shelf = self.shelf.as_ref();
            let may = app.may_close() && shelf.is_none_or(Shelf::may_close);
            core.with(|s| (s.out.close, s.out.agreed) = (may, Some(may)));
        }
        app.frame(&Context(core, Some(&guests::Here)));
        if let Some(shelf) = &self.shelf {
            shelf.ask(&Context(core, None));
        }
        // An app that has a use for these keys gets them first.
        zoom_keys(core);
        self.about(core);
        over_page(core);
        edges(core);
    }

    fn title_bar(&mut self, core: &Core, app: &mut impl App) {
        let pal = palette::current();
        let tabbed = app.window_tabs().is_some();
        let bar = core.take(Wall::Top, if tabbed { TABBED } else { BAR });
        let brush = Brush::new(core, bar);
        brush.fill(bar, 0.0, pal.panel);
        brush.outline(bar, 0.0, 1.0, pal.edge);
        let mut pane = Pane::new(core, id(0, "title bar"), Flow::down(bar), true);
        self.drag(&mut pane, bar);

        let middle = bar.center().y;
        let size = if tabbed { TABBED_MARK } else { MARK };
        let mark = Rect::centered(Point::new(bar.x + 25.0, middle), size, size);
        self.mark.show(&mut pane, mark, app, self.spec.app_id);
        let mut x = mark.right();
        if !tabbed && crate::components::chrome::show_app_name(&self.fleet) {
            let at = Point::new(x + 9.0, middle);
            x = brush
                .text(at, START, Token::Control, self.spec.name, pal.fg)
                .right();
        }
        if app.shows_dirty() || self.shelf.as_ref().is_some_and(Shelf::failed) {
            brush.disc(Point::new(x + 10.0, middle), 4.1, pal.accent);
            x += 15.0;
        }
        let buttons = if core.with(|s| s.only_screen) {
            1.0
        } else {
            3.0
        };
        let controls = bar.right() - buttons * WINDOW_CONTROL_W - 1.0;
        if tabbed {
            self.menu = None;
            let done = app
                .window_tabs()
                .and_then(|open| rail(core, bar, x + 10.0, controls, &open));
            if let Some(done) = done {
                app.on_window_tabs(&Context(core, None), done);
            }
            window_buttons(&mut pane, controls);
            return;
        }
        let chosen = {
            let menus = merge_menus(kit_menus(), app.menus());
            self.menus(&mut pane, &menus, x + 12.0, controls)
        };
        if let Some(chosen) = chosen {
            self.choose(core, app, &chosen);
        }
        window_buttons(&mut pane, controls);
    }

    /// The bar moves the window; a second press maximizes it.
    fn drag(&mut self, pane: &mut Pane<'_>, bar: Rect) {
        const SECONDS: f64 = 0.3;
        const NEAR: f32 = 6.0;
        let (_, response) = pane.sense(bar, Kind::Label, "", false);
        pane.core.with(|s| {
            let Some(at) = response.held.filter(|_| s.pressed_now()) else {
                return;
            };
            self.menu = None;
            self.mark.close();
            let again = self.pressed.take().is_some_and(|(then, there)| {
                s.now - then < SECONDS && (at.x - there.x).hypot(at.y - there.y) <= NEAR
            });
            if again {
                s.out.command = Some(Command::Maximize);
            } else {
                self.pressed = Some((s.now, at));
                s.out.command = Some(Command::Drag);
            }
            s.let_go();
        });
    }

    fn menus(
        &mut self,
        pane: &mut Pane<'_>,
        menus: &[Menu<'_>],
        mut x: f32,
        end: f32,
    ) -> Option<String> {
        const PAD: f32 = 8.0;
        const GAP: f32 = 4.0;
        let core = pane.core;
        if std::mem::take(&mut self.enter) && self.menu.is_some() {
            core.with(|s| s.arrow(false));
        }
        let brush = pane.brush();
        let wide = |menu: &Menu<'_>| {
            brush.lay_out(Token::Control.into(), menu.label, None).width + 2.0 * PAD
        };
        let gaps = GAP * menus.len().saturating_sub(1) as f32;
        if x + menus.iter().map(wide).sum::<f32>() + gaps > end {
            return self.folded(pane, menus, x, end);
        }
        self.menu_key(core, 0);
        if self.menu.is_some() {
            self.menu_keys(core, menus.len());
        }
        let pal = palette::current();
        let middle = pane.flow.room.center().y;
        let mut chosen = None;
        for (i, menu) in menus.iter().enumerate() {
            let width = wide(menu);
            let chip = Rect {
                x,
                y: middle - Height::Chip.pt() / 2.0,
                width,
                height: Height::Chip.pt(),
            };
            x = chip.right() + GAP;
            let (own, response) = pane.sense(chip, Kind::Button, menu.label, false);
            let over = response.hover.is_some();
            if response.activated() {
                self.menu = (self.menu != Some(i)).then_some(i);
            } else if over && self.menu.is_some() {
                self.menu = Some(i);
            }
            let open = self.menu == Some(i);
            pane.tell(own, |said| said.open = Some(open));
            let radius = Radius::Inset.pt();
            if open {
                brush.fill(chip, radius, pal.well);
            } else if over {
                brush.fill(chip, radius, pal.accent_soft);
            }
            focus_ring(&brush, chip, radius, &response);
            brush.text(
                chip.center(),
                MIDDLE,
                Token::Control,
                menu.label,
                pal.fg_dim,
            );
            if open {
                let corner = Point::new(chip.x, chip.bottom());
                chosen = self.popup(core, menu, corner);
            }
        }
        if chosen.is_some() {
            self.menu = None;
        }
        chosen
    }

    /// One chip for all the menus, where there is no room for theirs. It lists
    /// them, and each opens in the list's place.
    fn folded(
        &mut self,
        pane: &mut Pane<'_>,
        menus: &[Menu<'_>],
        x: f32,
        end: f32,
    ) -> Option<String> {
        let core = pane.core;
        let height = Height::Chip.pt();
        let chip = Rect {
            x,
            y: pane.flow.room.center().y - height / 2.0,
            width: height + 16.0,
            height,
        };
        if chip.right() > end || menus.is_empty() {
            self.menu = None;
            return None;
        }
        // The number after the last menu's is the list's.
        let list = menus.len();
        self.menu_key(core, list);
        if self.menu.is_some() && menu::walk(core) {
            self.menu = self.menu.filter(|&open| open != list).map(|_| list);
        }
        let name = word(Word::More);
        let (own, response) = pane.sense(chip, Kind::Button, name, false);
        pane.tell(own, |said| said.open = Some(self.menu.is_some()));
        if response.activated() {
            self.menu = self.menu.is_none().then_some(list);
        }
        let pal = palette::current();
        let brush = pane.brush();
        let radius = Radius::Inset.pt();
        if self.menu.is_some() {
            brush.fill(chip, radius, pal.well);
        } else if response.hover.is_some() {
            brush.fill(chip, radius, pal.accent_soft);
        }
        focus_ring(&brush, chip, radius, &response);
        let mark = Rect::centered(chip.center(), height * 0.7, height * 0.7);
        icons::draw(&brush, mark, Icon::More, pal.fg_dim);
        let corner = Point::new(chip.x, chip.bottom());
        let open = self.menu?;
        if let Some(menu) = menus.get(open) {
            let chosen = self.popup(core, menu, corner);
            if chosen.is_some() {
                self.menu = None;
            }
            return chosen;
        }
        let rows = menus
            .iter()
            .map(|menu| Item::action(menu.label, menu.label));
        let rows = Menu::new(name, rows.collect());
        let chosen = self.popup(core, &rows, corner)?;
        self.menu = menus.iter().position(|menu| menu.label == chosen);
        core.with(|s| s.again(Duration::ZERO));
        None
    }

    /// F10 opens the menus at `first`, or puts away the one that is open.
    fn menu_key(&mut self, core: &Core, first: usize) {
        if core.consume(Shortcut::Plain, Key::F10) {
            self.menu = self.menu.is_none().then_some(first);
            self.enter_menu(core);
        }
    }
    fn enter_menu(&mut self, core: &Core) {
        self.enter = self.menu.is_some();
        core.with(|s| s.again(Duration::ZERO));
    }

    fn menu_keys(&mut self, core: &Core, count: usize) {
        if menu::walk(core) {
            self.menu = None;
        }
        let took = |key| core.consume(Shortcut::Plain, key);
        let way = |key, by| if took(key) { by } else { 0 };
        let by = way(Key::ArrowRight, 1) + way(Key::ArrowLeft, count - 1);
        if by > 0 {
            self.menu = self.menu.map(|i| (i + by) % count);
            self.enter_menu(core);
        }
    }

    fn popup(&mut self, core: &Core, menu: &Menu<'_>, corner: Point) -> Option<String> {
        let window = core.with(|s| s.window());
        // Everything under the bar: a press there puts the menu away.
        let page = Rect {
            y: BAR,
            height: (window.height - BAR).max(0.0),
            ..window
        };
        let own = id(0, ("menu", menu.label));
        let from = Rect {
            x: corner.x,
            y: corner.y,
            width: 0.0,
            height: 0.0,
        };
        match menu::rows(core, own, menu.label, &menu.items, from, page) {
            Picked::Nothing => None,
            Picked::Away => {
                self.menu = None;
                None
            }
            Picked::Row(id) => Some(id),
        }
    }

    fn choose(&mut self, core: &Core, app: &mut impl App, chosen: &str) {
        match chosen {
            "kit.quit" => core.close(),
            "kit.zoom.in" => zoom_by(core, 0.1),
            "kit.zoom.out" => zoom_by(core, -0.1),
            "kit.zoom.reset" => core.set_zoom(1.0),
            "kit.about" => self.about = true,
            other => app.on_menu(other),
        }
        core.with(|s| s.again(Duration::ZERO));
    }

    fn about(&mut self, core: &Core) {
        let spec = self.spec;
        let mut open = self.about;
        core.sheet("kit-about", spec.name, &mut open, &mut |parts| {
            let ui = &mut Ui(parts);
            ui.text(Token::Body, spec.about);
            ui.space(10.0);
            for (label, value) in [
                (word(Word::Version), spec.version),
                (word(Word::Id), spec.app_id),
            ] {
                ui.row(|ui| {
                    ui.text_in(Token::Metadata, label, Ink::DIM);
                    ui.text_in(Token::Mono, value, Ink::STRONG);
                });
            }
        });
        self.about = open;
    }
}

/// The window's own tabs from `x` on. Something of the bar is left before its
/// buttons to move the window by. Answers what was done on them.
fn rail(
    core: &Core,
    bar: Rect,
    x: f32,
    controls: f32,
    open: &WindowTabs<'_>,
) -> Option<TabRailResponse> {
    const LEFT: f32 = 72.0;
    let strip = Rect {
        x,
        y: bar.y + 1.0,
        width: controls - LEFT - x,
        height: HORIZONTAL_TAB_RAIL_HEIGHT,
    };
    if strip.width <= 0.0 {
        return None;
    }
    let own = id(0, "window tabs");
    let done = tabs::along(core, own, strip, &open.tabs, open.add, open.menu);
    (done.action.is_some() || done.command.is_some()).then_some(done)
}

/// Minimize, maximize and close, from `x` to the bar's end. Where there is no window,
/// only close.
fn window_buttons(pane: &mut Pane<'_>, x: f32) {
    let bar = pane.flow.room;
    let pal = palette::current();
    let maximized = pane.core.with(|s| s.maximized);
    let middle_name = word(if maximized {
        Word::Restore
    } else {
        Word::Maximize
    });
    let names = [word(Word::Minimize), middle_name, word(Word::Close)];
    let without = if pane.core.with(|s| s.only_screen) {
        2
    } else {
        0
    };
    for (i, name) in names.into_iter().enumerate().skip(without) {
        let rect = Rect {
            x: x + (i - without) as f32 * WINDOW_CONTROL_W,
            y: bar.y + 1.0,
            width: WINDOW_CONTROL_W,
            height: bar.height - 2.0,
        };
        let (id, response) = pane.sense(rect, Kind::Button, name, false);
        let over = response.hover.is_some();
        let t = pane.core.with(|s| s.warmth(id, over));
        let closes = i == 2;
        let ground = if closes {
            pal.danger_wash
        } else {
            pal.accent_soft
        };
        let ink = if closes && over {
            pal.danger
        } else {
            pal.fg_dim
        };
        let brush = pane.brush();
        brush.fill(rect, 0.0, ground.gamma_multiply(t));
        focus_ring(&brush, rect, 0.0, &response);
        let c = rect.center();
        let line = |ax, ay, bx, by, w| brush.line(c.offset(ax, ay), c.offset(bx, by), w, ink);
        match i {
            0 => line(-6.0, 0.5, 6.0, 0.5, 1.4),
            1 if maximized => {
                brush.outline(Rect::centered(c.offset(-1.5, 1.5), 8.0, 8.0), 0.0, 1.4, ink);
                line(-2.5, -4.5, 5.0, -4.5, 1.4);
                line(4.5, -5.0, 4.5, 2.5, 1.4);
            }
            1 => brush.outline(Rect::centered(c, 10.0, 10.0), 0.0, 1.4, ink),
            _ => {
                line(-3.0, -3.0, 3.0, 3.0, 1.4);
                line(-3.0, 3.0, 3.0, -3.0, 1.4);
            }
        }
        if response.activated() {
            pane.core.with(|s| match i {
                0 => s.out.command = Some(Command::Minimize),
                1 => s.out.command = Some(Command::Maximize),
                _ => s.out.close = true,
            });
        }
    }
}

/// Ctrl with plus, minus or 0 makes everything larger, smaller, or as it was.
pub fn zoom_keys(core: &Core) {
    let took = |key| core.consume(Shortcut::Command, key);
    if took(Key::Plus) || took(Key::Equals) {
        zoom_by(core, 0.1);
    }
    if took(Key::Minus) {
        zoom_by(core, -0.1);
    }
    if took(Key::Digit(0)) {
        core.set_zoom(1.0);
    }
}
fn zoom_by(core: &Core, by: f32) {
    let tenths = ((core.zoom() + by) * 10.0).round();
    core.set_zoom((tenths / 10.0).clamp(0.2, 5.0));
}

/// What is drawn over a page once it has drawn itself.
pub fn over_page(core: &Core) {
    ring(core);
    tip(core);
}

/// The words for what the pointer rests on, under it and inside the window,
/// and the picture some have.
fn tip(core: &Core) {
    const PAD: f32 = 7.0;
    const WIDEST: f32 = 420.0;
    const APART: f32 = 4.0;
    let Some((rect, words)) = core.with(|s| s.tip.clone()) else {
        return;
    };
    let shows = core.with(|s| s.tip_shows.clone());
    let shows = shows.filter(|(of, ..)| *of == rect);
    let window = core.with(|s| s.window());
    core.on_layer(layer::TIP, || {
        let pal = palette::current();
        let brush = Brush::new(core, window);
        let widest = WIDEST.min(window.width - 2.0 * (PAD + APART));
        let run = brush.lay_out(Token::Metadata.into(), &words, Some(widest));
        let text = if words.is_empty() { 0.0 } else { run.height };
        let (across, down) = shows.as_ref().map_or((0.0, 0.0), |(_, _, size)| *size);
        let width = run.width.max(across) + 2.0 * PAD;
        let gaps = if down > 0.0 { PAD } else { 0.0 };
        let height = text + down + gaps + PAD;
        let below = rect.bottom() + APART;
        let over = rect.y - APART - height;
        let place = Rect {
            x: rect.x.min(window.width - width - APART).max(APART),
            y: if below + height > window.height && over >= 0.0 {
                over
            } else {
                below
            },
            width,
            height,
        };
        brush.fill(place, Radius::Inset.pt(), pal.panel);
        brush.outline(place, Radius::Inset.pt(), 1.0, pal.edge);
        let corner = Point::new(place.x + PAD, place.y + PAD / 2.0);
        brush.put(&run, corner, pal.fg);
        if let Some((_, picture, _)) = shows {
            let place = Rect {
                x: corner.x,
                y: corner.y + text + PAD,
                width: across,
                height: down,
            };
            brush.picture(place, picture, super::pictures::WHOLE, Radius::Inset.pt());
        }
    });
}

/// The window has no frame of the system's, so its edges resize it here.
fn edges(core: &Core) {
    const EDGE: f32 = 6.0;
    const CORNER: f32 = 12.0;
    let (window, maximized) = core.with(|s| (s.window(), s.maximized));
    if maximized {
        return;
    }
    let strip = |x, y, width, height| Rect {
        x,
        y,
        width,
        height,
    };
    let (w, h) = (window.width, window.height);
    let (long, tall) = ((w - 2.0 * CORNER).max(0.0), (h - 2.0 * CORNER).max(0.0));
    let sides = [
        (Side::NorthWest, strip(0.0, 0.0, CORNER, CORNER)),
        (Side::North, strip(CORNER, 0.0, long, EDGE)),
        (Side::NorthEast, strip(w - CORNER, 0.0, CORNER, CORNER)),
        (Side::East, strip(w - EDGE, CORNER, EDGE, tall)),
        (
            Side::SouthEast,
            strip(w - CORNER, h - CORNER, CORNER, CORNER),
        ),
        (Side::South, strip(CORNER, h - EDGE, long, EDGE)),
        (Side::SouthWest, strip(0.0, h - CORNER, CORNER, CORNER)),
        (Side::West, strip(0.0, CORNER, EDGE, tall)),
    ];
    core.on_layer(layer::FRAME, || {
        let mut pane = Pane::new(core, id(0, "edges"), Flow::down(window), true);
        for (side, rect) in sides {
            let (_, response) = pane.sense(rect, Kind::Label, "", false);
            core.with(|s| {
                if response.hover.is_some() {
                    s.out.cursor = Cursor::Resize(side);
                }
                if response.held.is_some() && s.pressed_now() {
                    s.out.command = Some(Command::Resize(side));
                    s.let_go();
                }
            });
        }
    });
}
