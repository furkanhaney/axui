//! The backend without a window: events in, and what a frame drew, focused
//! or answered out. The first half repeats what `tests/surface_contract.rs`
//! asks of the desktop.
use super::core::{layer, Core, Kind, Output, Region, Shot};
use super::input::{Button, Event, Mods, Press as KeyPress};
use super::list::{Item, Shape};
use super::raster::Area;
use super::shell::Shell;
use super::text::Text;
use crate::app::hosted::{App, Context, Edge, Input, Key, Shortcut, Ui, Waker};
use crate::app::prefs::Store;
use crate::app::runtime::{AppSpec, Harness};
use crate::components::menu::{Item as MenuItem, Menu};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::surface::*;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

const SIZE: (f32, f32) = (400.0, 300.0);
const AREA: Rect = Rect {
    x: 20.0,
    y: 30.0,
    width: 210.0,
    height: 40.0,
};

pub struct Bench {
    pub core: Rc<Core>,
    now: f64,
    /// The seconds from one frame to the next.
    pub pace: f64,
    pub size: (f32, f32),
    pub out: Output,
}
impl Bench {
    pub fn new() -> Self {
        crate::design::palette::set_current_theme(0);
        Self {
            core: Rc::new(Core::new(Text::new(), Waker(Arc::new(|| {})))),
            now: 0.0,
            pace: 1.0,
            size: SIZE,
            out: Output::default(),
        }
    }
    /// One frame, `pace` after the last.
    pub fn draw(&mut self, events: &[Event], draw: impl FnOnce(&Core)) {
        for &event in events {
            self.core.with(|s| s.push(event));
        }
        self.now += self.pace;
        self.out = self.core.frame(self.size, 1.0, self.now, draw);
    }
    pub fn frame(&mut self, events: &[Event], draw: impl FnOnce(&Context<'_>)) {
        self.draw(events, |core| draw(&Context(core, None)));
    }
    pub fn page(&mut self, events: &[Event], disabled: bool, draw: impl FnOnce(&mut Ui<'_>)) {
        self.frame(events, |ctx| ctx.body(disabled, draw));
    }
    pub fn regions(&self) -> Vec<Region> {
        self.core.with(|s| s.regions.clone())
    }
    pub fn named(&self, name: &str) -> Region {
        // The one in front: a sheet's Close is over the window's.
        let named = self.regions().into_iter().filter(|r| r.name == name);
        let found = named.max_by_key(|r| r.layer);
        found.unwrap_or_else(|| panic!("nothing is named {name:?}"))
    }
    pub fn items(&self) -> Vec<Item> {
        self.core.with(|s| s.items.clone())
    }
    /// Every text drawn: its words, clip and place.
    pub fn texts(&self) -> Vec<(String, Area, Area)> {
        let text = |item: &Item| match &item.shape {
            Shape::Text(mask, (x, y), words) => {
                Some((words.to_string(), item.clip, mask.area(*x, *y)))
            }
            _ => None,
        };
        self.items().iter().filter_map(text).collect()
    }
    pub fn wrote(&self, words: &str) -> bool {
        self.texts().iter().any(|(text, ..)| text.contains(words))
    }
}

pub fn at(x: f32, y: f32) -> Event {
    Event::Moved(Point::new(x, y))
}
pub fn over(region: &Region) -> Event {
    Event::Moved(region.rect.center())
}
pub const DOWN: Event = Event::Button(Button::Primary, true);
pub const UP: Event = Event::Button(Button::Primary, false);
pub fn key(code: Key) -> Event {
    Event::Key(KeyPress {
        key: code,
        mods: Mods::default(),
        repeat: false,
    })
}
pub const TAB: Key = Key::Tab;
pub const ENTER: Key = Key::Enter;
pub const ESC: Key = Key::Escape;

fn pair() -> Grid {
    Grid {
        bounds: AREA,
        columns: 2,
        rows: 1,
        gap: 10.0,
    }
}
fn tile(label: &str) -> Tile<'_> {
    Tile {
        label,
        tone: Tone::Neutral,
        font_size: 20.0,
        radius: 8.0,
        selected: false,
    }
}

/// Runs one frame per batch and counts each tile's activations.
fn presses(batches: &[Vec<Event>], disabled: bool) -> [usize; 2] {
    let mut bench = Bench::new();
    let mut count = [0; 2];
    let first = [Vec::new()];
    for events in first.iter().chain(batches).chain(&[vec![], vec![]]) {
        bench.page(events, disabled, |ui| {
            for (i, label) in ["A", "B"].into_iter().enumerate() {
                count[i] += usize::from(ui.tile(pair().cell(i, 0), tile(label)));
            }
        });
    }
    count
}

#[test]
fn a_click_activates_on_release_where_it_began() {
    let on_b = at(180.0, 50.0);
    let click = [vec![on_b, DOWN], vec![], vec![UP]];
    assert_eq!(presses(&click, false), [0, 1]);
    assert_eq!(presses(&click, true), [0, 0]);
    assert_eq!(presses(&click[..2], false), [0, 0], "not yet released");
    let away = [vec![on_b, DOWN], vec![at(60.0, 50.0), UP]];
    assert_eq!(presses(&away, false), [0, 0], "released on another");
    let back = [vec![on_b, DOWN], vec![at(300.0, 200.0)], vec![on_b, UP]];
    assert_eq!(presses(&back, false), [0, 1], "it came back");
}

#[test]
fn no_click_is_lost_when_a_frame_is_late() {
    let on_b = at(180.0, 50.0);
    let two = [vec![on_b, DOWN, UP, DOWN, UP], vec![], vec![], vec![]];
    assert_eq!(presses(&two, false), [0, 2]);
}

#[test]
fn tab_follows_drawing_order_and_enter_or_space_activates_once() {
    let held = |code| {
        Event::Key(KeyPress {
            key: code,
            mods: Mods::default(),
            repeat: true,
        })
    };
    for code in [ENTER, Key::Space] {
        let hit = [vec![key(TAB)], vec![key(code)], vec![held(code)]];
        assert_eq!(presses(&hit, false), [1, 0]);
        assert_eq!(presses(&hit, true), [0, 0]);
        assert_eq!(
            presses(&[vec![key(TAB), key(TAB), key(code)]], false),
            [0, 1]
        );
        // Round past the end, and nowhere without the focus.
        let round = [vec![key(TAB), key(TAB), key(TAB), key(code)]];
        assert_eq!(presses(&round, false), [1, 0]);
        assert_eq!(presses(&[vec![key(code)]], false), [0, 0]);
    }
}

#[test]
fn a_long_value_shrinks_then_loses_its_beginning() {
    let shown = |value: &str| {
        let mut bench = Bench::new();
        bench.page(&[], false, |ui| {
            let display = Readout {
                name: "Result",
                value,
                inset: 12.0,
                radius: 8.0,
                font_size: 24.0,
                min_font_size: 14.0,
            };
            ui.readout(AREA, display);
        });
        let (_, clip, place) = bench.texts().remove(0);
        (clip, place)
    };
    let right = 218;
    let (_, short) = shown("42");
    let (_, medium) = shown(&"8".repeat(18));
    assert!((short.right - right).abs() <= 2 && (medium.right - right).abs() <= 2);
    assert!(medium.left >= 31);
    assert!(medium.bottom - medium.top < short.bottom - short.top);
    let (clip, long) = shown(&"8".repeat(80));
    assert!(long.left < 32 && (long.right - right).abs() <= 2);
    assert_eq!((clip.left, clip.right), (32, right));
}

#[test]
fn a_tile_cuts_a_label_that_does_not_fit() {
    let mut bench = Bench::new();
    let cell = pair().cell(0, 0);
    bench.page(&[], false, |ui| {
        ui.tile(cell, tile("a label much too long for its tile"));
    });
    let (_, clip, place) = bench.texts().remove(0);
    assert!((place.right - place.left) as f32 > cell.width);
    assert_eq!((clip.left, clip.right), (20, 120));
}

#[test]
fn a_picture_is_painted_once_named_and_kept_inside() {
    let mut bench = Bench::new();
    let mut painted = 0;
    bench.page(&[], false, |ui| {
        ui.picture(AREA, "Board", &mut |canvas| {
            painted += 1;
            canvas.fill(AREA.inset(-50.0), 0.0, Ink::ACCENT);
            canvas.disc(AREA.center(), 500.0, Ink::GOOD);
            canvas.title(AREA.center(), &"wide ".repeat(40), Ink::STRONG);
        });
        ui.tile(pair().cell(0, 0), tile("after"));
    });
    assert_eq!(painted, 1);
    let area = Area::new(20, 30, 230, 70);
    let inside = |item: &&Item| item.clip == area;
    assert_eq!(bench.items().iter().filter(inside).count(), 3);
    let board = bench.named("Board");
    assert!(board.kind == Kind::Picture && !board.focusable);
}

#[test]
fn a_target_tells_the_buttons_apart_and_a_part_leaves_it_the_click() {
    for (button, disabled) in [
        (Button::Primary, false),
        (Button::Secondary, false),
        (Button::Primary, true),
    ] {
        let mut bench = Bench::new();
        let (mut clicks, mut others) = (Vec::new(), Vec::new());
        let (down, up) = (Event::Button(button, true), Event::Button(button, false));
        for events in [vec![], vec![at(60.0, 50.0), down], vec![up], vec![]] {
            bench.page(&events, disabled, |ui| {
                let pointer = ui.target(AREA, "Board");
                ui.part(pair().cell(0, 0), "Row 1: empty");
                clicks.extend(pointer.click);
                others.extend(pointer.other_click);
            });
        }
        let here = |hit: bool| Vec::from_iter((hit && !disabled).then_some(Point::new(60.0, 50.0)));
        assert_eq!(clicks, here(button == Button::Primary));
        assert_eq!(others, here(button == Button::Secondary));
    }
}

#[test]
fn a_stroke_is_followed_off_its_target_and_ends_on_release() {
    for button in [Button::Primary, Button::Secondary] {
        let batches = [
            vec![],
            vec![at(60.0, 50.0), Event::Button(button, true)],
            vec![at(90.0, 200.0)],
            vec![Event::Button(button, false)],
            vec![],
        ];
        let (inside, outside) = (Point::new(60.0, 50.0), Point::new(90.0, 200.0));
        for stroke in [true, false] {
            let mut bench = Bench::new();
            let (mut pressed, mut held) = (Vec::new(), Vec::new());
            for events in &batches {
                bench.page(events, false, |ui| {
                    if stroke {
                        let s = ui.stroke_target(AREA, "Grid");
                        pressed.extend(s.pressed);
                        held.push(s.held);
                    } else {
                        held.push(ui.target(AREA, "Grid").held);
                    }
                });
            }
            let off = stroke.then_some(outside);
            assert_eq!(held, [None, Some(inside), off, None, None]);
            let other = button == Button::Secondary;
            let want = Press { at: inside, other };
            assert_eq!(pressed, Vec::from_iter(stroke.then_some(want)));
        }
    }
}

#[test]
fn text_starts_or_ends_at_its_point_and_an_own_colour_is_kept() {
    let mut bench = Bench::new();
    let own = Ink::of(Role::Own(1, 2, 3));
    bench.page(&[], false, |ui| {
        ui.paint(AREA, &mut |canvas| {
            canvas.text_after(Point::new(40.0, 50.0), 12.0, "after", own);
            canvas.text_before(Point::new(200.0, 50.0), 12.0, "before", own.at(99));
        });
    });
    let texts = bench.texts();
    assert!((texts[0].2.left - 40).abs() <= 1 && (texts[1].2.right - 200).abs() <= 1);
    for (_, _, place) in &texts {
        assert!((place.top + place.bottom - 100).abs() <= 6, "{place:?}");
    }
    let paints: Vec<_> = bench.items().iter().map(|item| item.paint).collect();
    let [.., solid, thin] = paints[..] else {
        panic!("two texts were drawn")
    };
    assert_eq!(solid, [1, 2, 3, 255]);
    // egui's colour is multiplied by its alpha, so a dark translucent one
    // comes back a level or two off: less than one level once it is mixed.
    let off = |i: usize| thin[i].abs_diff([1, 2, 3, 99][i]);
    assert!((0..3).all(|i| off(i) <= 2) && off(3) == 0, "{thin:?}");
}

// ---- Bands, sheets and the rest of a hosted page ----

/// A page like Snake's: a band with a button, a body and a sheet over them.
#[derive(Default)]
pub struct Game {
    open: bool,
    presses: usize,
    keys: usize,
}
impl App for Game {
    fn frame(&mut self, ctx: &Context<'_>) {
        if !self.open && ctx.consume(Shortcut::Plain, Key::Space) {
            self.keys += 1;
        }
        let open = self.open;
        ctx.band("top", Edge::Top, |ui| {
            ui.enabled(!open, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.tool_button(Icon::Plus, "New", "New game") {
                        self.presses += 1;
                    }
                    if ui.button(120.0, &format!("Pressed {}", self.presses)) {
                        self.presses += 1;
                    }
                    ui.trailing(|ui| ui.text(Token::ScreenTitle, "7"));
                });
            });
        });
        ctx.band("status", Edge::Bottom, |ui| {
            ui.row(|ui| {
                ui.text(Token::Caption, "3 long");
                ui.separator();
                ui.trailing(|ui| {
                    ui.enabled(!open, |ui| {
                        if ui.button(96.0, "Keys") {
                            self.open = true;
                        }
                    });
                });
            });
        });
        ctx.body(false, |ui| {
            let room = ui.bounds();
            ui.picture(room, "Board", &mut |_| {});
        });
        ctx.sheet("keys", "The keys", &mut self.open, |ui| {
            ui.shortcuts(&[("Space", "pause"), ("Arrows", "turn")]);
            let footer = ui.footer("Cancel", "Again");
            self.presses += usize::from(footer.primary_clicked) * 100;
        });
    }
    fn menus(&self) -> Vec<Menu<'_>> {
        vec![Menu::new(
            "Game",
            vec![MenuItem::action("press", "Press it")],
        )]
    }
    fn on_menu(&mut self, id: &str) {
        assert_eq!(id, "press");
        self.presses += 10;
    }
}

/// An app in its window.
pub struct Played<A = Game> {
    pub bench: Bench,
    shell: Shell,
    pub game: A,
}
impl Played {
    fn new() -> Self {
        Self::of(Game::default())
    }
}
impl<A: App> Played<A> {
    pub fn of(game: A) -> Self {
        let mut played = Self::on(Bench::new(), game);
        played.go(&[]);
        played
    }
    /// The same in a window the app already started in.
    pub fn on(bench: Bench, game: A) -> Self {
        let fleet = Store::ephemeral(crate::design::theme::fleet_schema());
        let spec = AppSpec {
            name: "Game",
            ..AppSpec::default()
        };
        Self {
            bench,
            shell: Shell::new(spec, fleet, true),
            game,
        }
    }
    /// One frame, as it is first described.
    pub fn once(&mut self, events: &[Event]) {
        let (shell, game) = (&mut self.shell, &mut self.game);
        self.bench.draw(events, |core| shell.frame(core, game));
    }
    /// Takes `events` and settles, as the window does.
    pub fn go(&mut self, events: &[Event]) {
        let mut events = events;
        for _ in 0..4 {
            self.once(events);
            events = &[];
        }
        assert!(!self.bench.out.unsettled, "it never settles");
    }
    pub fn click(&mut self, name: &str) {
        let on = over(&self.bench.named(name));
        self.go(&[on, DOWN, UP]);
    }
    fn focus(&self) -> Option<String> {
        // The one ring there is says which region has the focus.
        let ring = self
            .bench
            .items()
            .into_iter()
            .find_map(|item| match item.shape {
                Shape::Edge(round, width) if width == 2.0 => Some(round.bounds()),
                _ => None,
            })?;
        let regions = self.bench.regions();
        let on = regions.iter().filter(|r| r.focusable).find(|r| {
            let (rect, c) = (r.rect, r.rect.center());
            (c.x - (ring.left + ring.right) as f32 / 2.0).abs() < 1.5
                && (c.y - (ring.top + ring.bottom) as f32 / 2.0).abs() < 1.5
                && rect.width > 0.0
        });
        on.map(|region| region.name.clone())
    }
}

#[test]
fn a_page_settles_with_rows_centred_and_the_body_between_its_bands() {
    let played = Played::new();
    let (new, button) = (played.bench.named("New"), played.bench.named("Pressed 0"));
    assert_eq!(new.rect.center().y, button.rect.center().y);
    let (_, _, seven) = played
        .bench
        .texts()
        .into_iter()
        .find(|t| t.0 == "7")
        .unwrap();
    assert!((388..=391).contains(&seven.right), "{seven:?}");
    let board = played.bench.named("Board").rect;
    // The title bar, a 40 point button and 8 points on each side of it.
    assert_eq!((board.y, board.height), (34.0 + 56.0, 300.0 - 34.0 - 112.0));
}

#[test]
fn a_button_keeps_the_focus_when_its_label_changes() {
    let mut played = Played::new();
    while played.focus().as_deref() != Some("Pressed 0") {
        played.go(&[key(TAB)]);
    }
    played.go(&[key(ENTER)]);
    assert_eq!(played.game.presses, 1);
    assert_eq!(played.focus().as_deref(), Some("Pressed 1"));
    // The page's own shortcut comes before the focused button.
    played.go(&[key(Key::Space)]);
    assert_eq!((played.game.presses, played.game.keys), (1, 1));
}

#[test]
fn a_sheet_keeps_the_focus_and_gives_it_back() {
    let mut played = Played::new();
    while played.focus().as_deref() != Some("Keys") {
        played.go(&[key(TAB)]);
    }
    played.go(&[key(ENTER)]);
    assert!(played.game.open && played.focus().is_none());
    let mut walked = Vec::new();
    for _ in 0..4 {
        played.go(&[key(TAB)]);
        walked.extend(played.focus());
    }
    assert_eq!(walked, ["Dismiss", "Close", "Again", "Cancel"]);
    played.go(&[key(ESC)]);
    assert!(!played.game.open);
    assert_eq!(played.focus().as_deref(), Some("Keys"));
}

#[test]
fn a_sheet_closes_by_its_button_or_a_press_outside_and_covers_the_page() {
    let mut played = Played::new();
    played.click("Keys");
    assert!(played.game.open && played.bench.wrote("pause"));
    // On the sheet itself, over the page's button: neither hears it.
    let title = played.bench.named("The keys").rect;
    played.go(&[at(title.x + 60.0, title.y + 20.0), DOWN, UP]);
    assert!(played.game.open && played.game.presses == 0);
    played.click("Close");
    assert!(!played.game.open);
    played.click("Keys");
    played.click("Again");
    assert_eq!(played.game.presses, 100);
    // Beside the sheet, and clear of the window's own resizing edge.
    let beside = at(9.0, 200.0);
    played.go(&[beside, DOWN, UP]);
    assert!(!played.game.open);
}

#[test]
fn a_menu_opens_is_walked_and_chooses() {
    let mut played = Played::new();
    played.click("Game");
    assert!(played
        .bench
        .regions()
        .iter()
        .any(|r| r.layer == layer::MENU));
    played.go(&[key(Key::ArrowDown)]);
    assert_eq!(played.focus().as_deref(), Some("Press it"));
    played.go(&[key(ENTER)]);
    assert_eq!(played.game.presses, 10);
    let shut = |played: &Played| {
        let regions = played.bench.regions();
        regions.iter().all(|r| r.layer != layer::MENU)
    };
    assert!(shut(&played));
    played.click("Game");
    played.go(&[key(ESC)]);
    assert!(shut(&played));
    played.click("Game");
    played.go(&[at(200.0, 200.0), DOWN, UP]);
    assert!(shut(&played) && played.game.presses == 10);
}

#[test]
fn keys_open_the_menus_and_change_the_zoom() {
    let mut played = Played::new();
    let f10 = [key(Key::F10)];
    played.go(&f10);
    played.go(&[]);
    assert_eq!(played.focus().as_deref(), Some("Quit"));
    played.go(&[key(Key::ArrowRight)]);
    played.go(&[]);
    assert_ne!(played.focus().as_deref(), Some("Quit"));
    assert!(played.focus().is_some());
    played.go(&f10);
    let open = |played: &Played| {
        let regions = played.bench.regions();
        regions.iter().any(|r| r.layer == layer::MENU)
    };
    assert!(!open(&played));
    let zoomed = |played: &mut Played, code| {
        let command = true;
        played.go(&[Event::Key(KeyPress {
            key: code,
            mods: Mods {
                command,
                ..Mods::default()
            },
            repeat: false,
        })]);
        played.bench.core.with(|s| s.times)
    };
    assert_eq!(zoomed(&mut played, Key::Equals), 1.1);
    assert_eq!(zoomed(&mut played, Key::Minus), 1.0);
    assert_eq!(zoomed(&mut played, Key::Minus), 0.9);
    assert_eq!(zoomed(&mut played, Key::Digit(0)), 1.0);
}

#[test]
fn menus_without_room_fold_into_one() {
    let mut played = Played::new();
    played.bench.size.0 = 260.0;
    played.go(&[]);
    played.click("More");
    played.click("Game");
    played.go(&[key(ESC)]);
    played.click("Game");
    played.click("Press it");
    assert_eq!(played.game.presses, 10);
    assert!(played.bench.regions().iter().all(|r| r.name != "Press it"));
    // Not even that has room: better nothing than under the window's buttons.
    played.bench.size.0 = 150.0;
    played.go(&[]);
    assert!(played.bench.regions().iter().all(|r| r.name != "More"));
}

#[test]
fn a_narrow_row_wraps_and_the_band_grows() {
    let mut bench = Bench::new();
    let mut body = 0.0;
    for _ in 0..3 {
        bench.frame(&[], |ctx| {
            ctx.band("top", Edge::Top, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for label in ["one", "two", "three"] {
                        ui.button(150.0, label);
                    }
                });
            });
            ctx.body(false, |ui| body = ui.bounds().y);
        });
    }
    assert!(!bench.out.unsettled);
    assert_eq!(body, 40.0 + 3.0 + 40.0 + 16.0);
    assert_eq!(bench.named("three").rect.x, bench.named("one").rect.x);
}

#[test]
fn an_idle_page_asks_for_nothing_and_the_soonest_request_wins() {
    let mut bench = Bench::new();
    bench.page(&[], false, |_| {});
    assert_eq!(bench.out.again, None);
    bench.frame(&[], |ctx| {
        ctx.repaint_after(Duration::from_millis(90));
        ctx.repaint_after(Duration::from_millis(40));
        ctx.repaint_after(Duration::from_millis(70));
    });
    assert_eq!(bench.out.again, Some(Duration::from_millis(40)));
}

#[test]
fn a_theme_that_is_set_every_frame_asks_for_one_more_only_when_it_changes() {
    let before = crate::design::palette::current_theme();
    let other = u8::from(before == 0);
    let mut bench = Bench::new();
    let mut set = |id| {
        bench.frame(&[], |ctx| ctx.set_palette(id));
        bench.out.again
    };
    set(before);
    assert_eq!(set(before), None);
    assert_eq!(set(other), Some(Duration::ZERO));
    assert_eq!(set(other), None);
    crate::design::palette::set_current_theme(before);
}

#[test]
fn a_key_is_heard_once_with_the_modifiers_it_was_asked_for() {
    let press = |key, command, shift| {
        Event::Key(KeyPress {
            key,
            mods: Mods {
                command,
                shift,
                alt: false,
            },
            repeat: false,
        })
    };
    let mut bench = Bench::new();
    let events = [
        press(Key::N, true, false),
        press(Key::Question, false, true),
    ];
    bench.frame(&events, |ctx| {
        assert!(!ctx.consume(Shortcut::Plain, Key::N));
        assert!(!ctx.consume(Shortcut::CommandShift, Key::N));
        assert!(ctx.consume(Shortcut::Command, Key::N));
        assert!(!ctx.consume(Shortcut::Command, Key::N));
        // Most keyboards need Shift to type it.
        assert!(ctx.consume(Shortcut::Plain, Key::Question));
    });
    bench.frame(&[Event::Text('7'), key(ENTER)], |ctx| {
        let typed = ctx.input();
        let heard = matches!(typed[..], [Input::Character('7'), Input::Press(Key::Enter)]);
        assert!(heard);
    });
}

#[test]
fn a_shot_waits_for_the_page_to_settle_and_then_closes_it() {
    let mut harness = Harness::parse(|name| (name == "RASAT_SHOT").then(|| "a.png".into()));
    let mut bench = Bench::new();
    let mut frames = 0;
    while !bench.core.with(|s| matches!(s.shot, Shot::Due(_))) {
        bench.frame(&[], |ctx| assert!(!ctx.capture(&mut harness)));
        frames += 1;
        assert!(frames < 50 && !bench.out.close);
    }
    assert!(frames >= 12);
    bench.core.with(|s| s.shot = Shot::Written);
    bench.frame(&[], |ctx| assert!(ctx.capture(&mut harness)));
    assert!(bench.out.close);
}

#[test]
fn a_film_takes_one_picture_for_each_time_and_then_closes() {
    let dir = std::env::temp_dir().join(format!("axui-film-{}", std::process::id()));
    let to = dir.display().to_string();
    let mut harness = Harness::parse(|name| match name {
        "RASAT_RECORD" => Some(to.clone().into()),
        "RASAT_RECORD_TO" => Some("0.3".into()),
        "RASAT_RECORD_FPS" => Some("10".into()),
        _ => None,
    });
    let mut bench = Bench::new();
    let (mut times, mut files) = (Vec::new(), Vec::new());
    for _ in 0..50 {
        bench.frame(&[], |ctx| {
            ctx.record(&mut harness, |at| times.push(at));
        });
        let taken = bench.core.with(|s| match std::mem::take(&mut s.shot) {
            Shot::Due(path) => {
                s.shot = Shot::Written;
                Some(path)
            }
            _ => None,
        });
        files.extend(taken);
        if bench.out.close {
            break;
        }
    }
    let _ = std::fs::remove_dir(&dir);
    assert!(bench.out.close);
    assert_eq!(times, [0.0, 0.1, 0.2]);
    let names = ["f00000.png", "f00001.png", "f00002.png"].map(|name| dir.join(name));
    assert_eq!(files, names);
}

#[test]
fn what_is_read_out_lets_the_pointer_through_and_a_meter_explains_itself() {
    let mut bench = Bench::new();
    let mut hits = 0;
    let mut page = |bench: &mut Bench, events: &[Event]| {
        bench.page(events, false, |ui| {
            hits += usize::from(ui.tile(AREA, tile("Under")));
            ui.spoken(AREA, "Name");
            ui.meter(AREA, "Load", 3.0, 10.0, "how busy it is");
        });
    };
    page(&mut bench, &[]);
    let there = over(&bench.named("Load"));
    page(&mut bench, &[there, DOWN]);
    page(&mut bench, &[UP]);
    let told = |bench: &Bench| {
        let tip = |s: &mut super::core::State| s.tip.as_ref().map(|tip| tip.1.clone());
        bench.core.with(tip)
    };
    for _ in 0..3 {
        page(&mut bench, &[]);
    }
    // Who just pressed it knows what it is, until the pointer moves on.
    assert_eq!(told(&bench), None);
    page(&mut bench, &[there]);
    for _ in 0..3 {
        page(&mut bench, &[]);
    }
    assert_eq!(told(&bench).as_deref(), Some("how busy it is"));
    assert_eq!(bench.named("Name").kind, Kind::Label);
    assert_eq!(hits, 1);
}

#[test]
fn a_long_tip_at_the_end_of_the_window_stays_in_it() {
    let mut bench = Bench::new();
    bench.draw(&[], |_| {});
    let window = bench.core.with(|s| s.window());
    let words = "what it does and why, at length, ".repeat(9);
    let of = Rect {
        x: 20.0,
        y: window.height - 30.0,
        width: 40.0,
        height: 20.0,
    };
    bench.draw(&[], |core| {
        core.with(|s| s.explain(of, &words));
        super::shell::over_page(core);
    });
    let edges = bench.core.with(|s| s.items[0].bounds());
    assert!(
        edges.left >= 0 && edges.right <= window.width as i32,
        "{edges:?} {window:?}"
    );
    assert!(edges.top >= 0 && edges.bottom <= of.y as i32);
}
