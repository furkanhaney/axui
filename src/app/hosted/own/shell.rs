//! What surrounds every app's page: the title bar with its menus and window
//! buttons, the About sheet, tooltips, and the edges that resize the window.
use super::brush::{Brush, MIDDLE, START};
use super::controls::focus_ring;
use super::core::{id, layer, Command, Core, Kind};
use super::flow::Flow;
use super::icons;
use super::input::{Cursor, Side};
use super::pane::Pane;
use super::unbuilt::unbuilt;
use crate::app::hosted::backend::Page as _;
use crate::app::hosted::{App, Key, Shortcut, Ui};
use crate::app::prefs::Store;
use crate::app::runtime::{kit_menus, merge_menus, AppSpec};
use crate::components::menu::{Item, Menu};
use crate::components::titlebar::WINDOW_CONTROL_W;
use crate::design::geometry::{Height, Radius};
use crate::design::{palette, typography::Token};
use crate::surface::{Ink, Point, Rect};
use crate::text::strings::{set_lang, word, Lang, Word};
use std::time::Duration;

/// The bar and the hairline around it.
const BAR: f32 = crate::components::titlebar::HEIGHT + 2.0;
const MARK: f32 = 18.0;

pub struct Shell {
    spec: AppSpec,
    fleet: Store,
    /// Whether the window wears a title bar at all.
    bar: bool,
    menu: Option<usize>,
    about: bool,
    pub zoom: f32,
    /// When and where the title bar was last pressed.
    pressed: Option<(f64, Point)>,
}

impl Shell {
    pub fn new(spec: AppSpec, fleet: Store, bar: bool, zoom: f32) -> Self {
        Self {
            spec,
            fleet,
            bar,
            menu: None,
            about: false,
            zoom,
            pressed: None,
        }
    }

    /// Reads the shared preferences again, in case Settings changed them.
    pub fn refresh(&mut self) {
        let _ = self.fleet.poll();
    }

    /// Draws one whole window.
    pub fn frame(&mut self, core: &Core, app: &mut impl App) {
        let shared = || crate::app::preferences::language(&self.fleet);
        let lang = app.language().or_else(shared);
        set_lang(lang.unwrap_or_else(Lang::from_environment));
        if core.consume(Shortcut::Command, Key::Q) {
            core.close();
        }
        if self.bar {
            self.title_bar(core, app);
        }
        app.frame(&crate::app::hosted::Context(core));
        self.about(core);
        tip(core);
        missing(core);
        edges(core);
    }

    fn title_bar(&mut self, core: &Core, app: &mut impl App) {
        let pal = palette::current();
        let bar = core.with(|s| {
            let bar = Rect {
                height: BAR,
                ..s.free
            };
            s.free.y += BAR;
            s.free.height = (s.free.height - BAR).max(0.0);
            bar
        });
        let brush = Brush::new(core, bar);
        brush.fill(bar, 0.0, pal.panel);
        brush.outline(bar, 0.0, 1.0, pal.edge);
        let mut pane = Pane::new(core, id(0, "title bar"), Flow::down(bar), true);
        self.drag(&mut pane, bar);

        let middle = bar.center().y;
        let mark = Rect::centered(Point::new(bar.x + 25.0, middle), MARK, MARK);
        match app.mark() {
            Some(icon) => icons::draw(&brush, mark, icon, pal.accent),
            None => rasat_mark(&brush, mark),
        }
        let mut x = mark.right();
        if crate::components::chrome::show_app_name(&self.fleet) {
            let at = Point::new(x + 9.0, middle);
            x = brush
                .text(at, START, Token::Control, self.spec.name, pal.fg)
                .right();
        }
        if app.dirty() {
            brush.disc(Point::new(x + 8.0, middle), 2.5, pal.accent);
            x += 11.0;
        }
        let controls = bar.right() - 3.0 * WINDOW_CONTROL_W - 1.0;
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
            let (Some(_), Some(at)) = (s.stroke().0, response.held) else {
                return;
            };
            self.menu = None;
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
        if self.menu.is_some() {
            self.menu_keys(core, menus.len());
        }
        let pal = palette::current();
        let brush = pane.brush();
        let middle = pane.flow.room.center().y;
        let mut chosen = None;
        for (i, menu) in menus.iter().enumerate() {
            let run = brush.lay_out(Token::Control.into(), menu.label, None);
            let width = run.width + 2.0 * PAD;
            let chip = Rect {
                x,
                y: middle - Height::Chip.pt() / 2.0,
                width,
                height: Height::Chip.pt(),
            };
            if chip.right() > end {
                let rest = Rect {
                    width: end - x,
                    ..chip
                };
                unbuilt(&brush, rest, "a folded menu bar");
                break;
            }
            x = chip.right() + GAP;
            let (_, response) = pane.sense(chip, Kind::Button, menu.label, false);
            let over = response.hover.is_some();
            if response.activated() {
                self.menu = (self.menu != Some(i)).then_some(i);
            } else if over && self.menu.is_some() {
                self.menu = Some(i);
            }
            let open = self.menu == Some(i);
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
                chosen = core.on_layer(layer::MENU, || self.popup(core, menu, corner));
            }
        }
        if chosen.is_some() {
            self.menu = None;
        }
        chosen
    }

    fn menu_keys(&mut self, core: &Core, count: usize) {
        let took = |key| core.consume(Shortcut::Plain, key);
        if took(Key::Escape) {
            self.menu = None;
        }
        if took(Key::ArrowDown) {
            core.with(|s| s.arrow(false));
        }
        if took(Key::ArrowUp) {
            core.with(|s| s.arrow(true));
        }
        if took(Key::ArrowRight) {
            self.menu = self.menu.map(|i| (i + 1) % count);
        }
        if took(Key::ArrowLeft) {
            self.menu = self.menu.map(|i| (i + count - 1) % count);
        }
    }

    fn popup(&mut self, core: &Core, menu: &Menu<'_>, corner: Point) -> Option<String> {
        const WIDTH: f32 = 212.0;
        const PAD: f32 = 6.0;
        const ROW: f32 = 24.0;
        const RULE: f32 = 7.0;
        let height = |item: &Item<'_>| match item {
            Item::Separator => RULE,
            _ => ROW,
        };
        let rows: f32 = menu.items.iter().map(height).sum();
        let rect = Rect {
            x: corner.x,
            y: corner.y,
            width: WIDTH,
            height: rows + 2.0 * PAD,
        };
        let window = core.with(|s| s.window());
        // Everything under the bar: a press there puts the menu away.
        let page = Rect {
            y: BAR,
            height: (window.height - BAR).max(0.0),
            ..window
        };
        let own = id(0, ("menu", menu.label));
        let mut pane = Pane::new(core, own, Flow::down(rect), true).clipped(window);
        let (_, outside) = pane.sense(page, Kind::Ground, "", false);
        if outside.held.is_some() || outside.click.is_some() {
            self.menu = None;
        }
        pane.sense(rect, Kind::Ground, menu.label, false);
        let pal = palette::current();
        let brush = pane.brush();
        brush.fill(rect, Radius::Inset.pt(), pal.well);
        brush.outline(rect, Radius::Inset.pt(), 1.0, pal.edge);
        let mut y = rect.y + PAD;
        let mut chosen = None;
        for item in &menu.items {
            let row = Rect {
                x: rect.x + PAD,
                y,
                width: WIDTH - 2.0 * PAD,
                height: height(item),
            };
            y = row.bottom();
            match item {
                Item::Separator => {
                    let middle = row.center().y;
                    let (from, to) = (Point::new(row.x, middle), Point::new(row.right(), middle));
                    brush.line(from, to, 1.0, pal.edge);
                }
                Item::Toggle { .. } => unbuilt(&brush, row, "a menu switch"),
                Item::Action {
                    id,
                    label,
                    shortcut,
                    enabled,
                } => {
                    pane.enabled = *enabled;
                    let (_, response) = pane.sense(row, Kind::Button, label, false);
                    let brush = pane.brush();
                    if response.hover.is_some() || response.focused {
                        brush.fill(row, Radius::Inset.pt(), pal.accent_soft);
                    }
                    focus_ring(&brush, row, Radius::Inset.pt(), &response);
                    let at = Point::new(row.x + PAD, row.center().y);
                    brush.text(at, START, Token::Control, label, pal.fg);
                    let at = Point::new(row.right() - PAD, row.center().y);
                    let keys = shortcut.unwrap_or_default();
                    brush.text(at, super::brush::END, Token::Control, keys, pal.fg_dim);
                    if response.activated() {
                        chosen = Some((*id).to_owned());
                    }
                }
            }
        }
        chosen
    }

    fn choose(&mut self, core: &Core, app: &mut impl App, chosen: &str) {
        match chosen {
            "kit.quit" => core.close(),
            "kit.zoom.in" => self.zoom = (self.zoom + 0.1).min(4.0),
            "kit.zoom.out" => self.zoom = (self.zoom - 0.1).max(0.4),
            "kit.zoom.reset" => self.zoom = 1.0,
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

/// Minimize, maximize and close, from `x` to the bar's end.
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
    for (i, name) in names.into_iter().enumerate() {
        let rect = Rect {
            x: x + i as f32 * WINDOW_CONTROL_W,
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

/// Rasat's eye, for an app with no icon of its own.
fn rasat_mark(brush: &Brush<'_>, rect: Rect) {
    let pal = palette::current();
    let scale = rect.width / 24.0;
    let at = |x: f32, y: f32| Point::new(rect.x + x * scale, rect.y + y * scale);
    // Two curves, corner to corner, over and under the eye.
    let curve = |a: Point, b: Point, c: Point, d: Point| {
        (0..16).map(move |step| {
            let t = step as f32 / 16.0;
            let u = 1.0 - t;
            let mix = |a: f32, b: f32, c: f32, d: f32| {
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            Point::new(mix(a.x, b.x, c.x, d.x), mix(a.y, b.y, c.y, d.y))
        })
    };
    let (left, right) = (at(3.7, 12.0), at(20.3, 12.0));
    let over = curve(left, at(7.4, 5.5), at(16.6, 5.5), right);
    let under = curve(right, at(16.6, 18.5), at(7.4, 18.5), left);
    let eye: Vec<Point> = over.chain(under).collect();
    brush.path(&eye, true, 1.65 * scale, pal.accent);
    brush.disc(at(11.4, 12.0), 3.75 * scale, pal.accent);
    brush.disc(at(13.25, 10.85), 3.45 * scale, pal.panel);
    brush.disc(at(14.45, 12.9), 0.95 * scale, pal.accent);
}

/// The words for what the pointer rests on, under it and inside the window.
fn tip(core: &Core) {
    const PAD: f32 = 7.0;
    let Some((rect, words)) = core.with(|s| s.tip.take()) else {
        return;
    };
    let window = core.with(|s| s.window());
    core.on_layer(layer::TIP, || {
        let pal = palette::current();
        let brush = Brush::new(core, window);
        let run = brush.lay_out(Token::Metadata.into(), &words, None);
        let (width, height) = (run.width + 2.0 * PAD, run.height + PAD);
        let place = Rect {
            x: rect.x.min(window.width - width - 4.0).max(4.0),
            y: rect.bottom() + 4.0,
            width,
            height,
        };
        brush.fill(place, Radius::Inset.pt(), pal.panel);
        brush.outline(place, Radius::Inset.pt(), 1.0, pal.edge);
        brush.text(place.center(), MIDDLE, Token::Metadata, &words, pal.fg);
    });
}

/// Boxes for what was asked for and has no place of its own on the page.
fn missing(core: &Core) {
    let (parts, window) = core.with(|s| (std::mem::take(&mut s.missing), s.window()));
    core.on_layer(layer::TIP, || {
        for (i, part) in parts.into_iter().enumerate() {
            let rect = Rect {
                y: window.bottom() - (i + 1) as f32 * super::unbuilt::HEIGHT,
                height: super::unbuilt::HEIGHT,
                ..window
            };
            unbuilt(&Brush::new(core, window), rect, part);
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
                if response.held.is_some() && s.stroke().0.is_some() {
                    s.out.command = Some(Command::Resize(side));
                    s.let_go();
                }
            });
        }
    });
}
