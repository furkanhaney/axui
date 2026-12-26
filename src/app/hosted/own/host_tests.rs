//! What a window has around its page: other apps, its tabs, the mark and what
//! it opens, and being asked to close. And what the page may do to the window.
use super::super::Shelf;
use super::core::Kind;
use super::guests::{Starting, Stored, Values};
use super::input::{Event, Mods, Press};
use super::list::Shape;
use super::saved;
use super::tests::{key, over, Bench, Played, DOWN, ESC, UP};
use crate::app::hosted::{
    App, Context, Guest, Host, Key, Offered, OpenTab, Passage, Place, Registration, Saved,
    Shortcut, Ui, WindowTabs,
};
use crate::app::runtime::hosting::{AppRegistration, HostContext};
use crate::app::runtime::{AppSpec, Harness, KitApp};
use crate::components::tabs::{HorizontalTabAction, TabRailResponse};
use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::Token;
use crate::surface::*;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::OsString;

thread_local! {
    static ENDED: Cell<usize> = const { Cell::new(0) };
    static WOKEN: Cell<usize> = const { Cell::new(0) };
}

/// An app with a field, to be another one's guest.
#[derive(Default)]
struct Inner {
    words: String,
}
impl App for Inner {
    fn frame(&mut self, ctx: &Context<'_>) {
        ctx.scroll("page", false, |ui| {
            ui.entry(100.0, &mut self.words, "Words", "");
            ui.row(|_| assert!(self.words != "!", "it had to"));
            for row in 0..40 {
                ui.label(&format!("row {row}"));
            }
        });
    }
    fn dirty(&self) -> bool {
        !self.words.is_empty()
    }
    fn on_activate(&mut self, _: &Context<'_>) {
        WOKEN.set(WOKEN.get() + 1);
    }
    fn on_close(&mut self) {
        self.words.clear();
    }
    /// A guest would keep the window, were it asked.
    fn may_close(&mut self) -> bool {
        false
    }
    fn on_exit(&mut self) {
        ENDED.set(ENDED.get() + 1);
    }
    fn save(&self, saved: &mut Saved<'_>) {
        saved.set("words", self.words.clone());
    }
}

struct Outer {
    guests: Vec<Guest>,
    shown: usize,
}
impl App for Outer {
    fn frame(&mut self, ctx: &Context<'_>) {
        self.guests[self.shown].show(ctx);
    }
    fn guests(&mut self) -> Vec<&mut Guest> {
        self.guests.iter_mut().collect()
    }
    fn window_tabs(&self) -> Option<WindowTabs<'_>> {
        let tab = |(at, guest): (usize, &Guest)| OpenTab {
            label: guest.spec().name,
            selected: at == self.shown,
            dirty: guest.dirty(),
            mark: None,
        };
        Some(WindowTabs {
            tabs: self.guests.iter().enumerate().map(tab).collect(),
            add: Some("Another"),
            menu: Default::default(),
        })
    }
    fn on_window_tabs(&mut self, _: &Context<'_>, done: TabRailResponse) {
        if let Some(HorizontalTabAction::Select(at)) = done.action {
            self.shown = at;
        }
    }
}

fn inner(
    host: HostContext<'_, '_>,
    _: Harness,
    _: Vec<OsString>,
) -> Result<Box<dyn KitApp>, String> {
    let words = Host::from(&host).saved("words").unwrap_or_default();
    Ok(crate::app::hosted::host(Inner { words }))
}
fn registered(name: &'static str, app_id: &'static str) -> AppRegistration {
    AppRegistration {
        spec: AppSpec {
            name,
            app_id,
            ..AppSpec::default()
        },
        create: inner,
        legacy_keys: &[],
    }
}

#[test]
fn a_guest_hears_that_its_tab_was_closed() {
    let mut played = housed(&BTreeMap::new());
    played.click("Words");
    played.go(&[Event::Text('h')]);
    let guest = &mut played.game.guests[0];
    assert!(guest.dirty());
    guest.on_close();
    assert!(!guest.dirty());
}

#[test]
fn a_guest_that_panics_ends_alone_and_says_so() {
    let mut played = housed(&BTreeMap::new());
    played.click("Words");
    played.go(&[Event::Text('h'), Event::Text('i')]);
    played.click("Two");
    let whole = played.bench.regions().len();
    played.click("Words");
    // It fails in the middle of its page, in a part inside another.
    played.go(&[Event::Text('!')]);
    let shows = |played: &Played<Outer>, words: &str| {
        let regions = played.bench.regions();
        regions.iter().any(|region| region.name.contains(words))
    };
    assert!(shows(&played, "This app stopped") && shows(&played, "it had to"));
    assert!(!shows(&played, "row 3") && played.bench.regions().len() < whole);
    assert!(!played.game.guests[1].dirty());

    played.click("One, modified");
    assert!(played.game.guests[0].dirty() && shows(&played, "row 3"));
    played.click("Words");
    played.go(&[Event::Text('o')]);
    let mut values = BTreeMap::from([("app/test.two/words".to_owned(), "old".to_owned())]);
    let before = values.clone();
    let mut store = Saved(Box::new(Values(&mut values)));
    for guest in played.game.guests() {
        guest.save(&mut store);
        guest.on_exit();
    }
    drop(store);
    assert!(values.values().any(|words| words == "hio"));
    // What the failed one had from before is as it was, and it hears nothing more.
    assert!(before.iter().all(|(key, words)| values[key] == *words));
    assert_eq!(ENDED.get(), 1);
}

/// Two guests in a window that saved `values` the last time.
fn housed(values: &BTreeMap<String, String>) -> Played<Outer> {
    let empty = Outer {
        guests: Vec::new(),
        shown: 0,
    };
    let mut bench = Bench::new();
    // Room for both tabs.
    bench.size.0 = 700.0;
    let start = Starting {
        core: &bench.core,
        values: &Stored(values),
    };
    // One of each kind of registration.
    let admit = |(name, id)| {
        let old = registered(name, id);
        let app = if name == "One" {
            old.into()
        } else {
            Registration::new(old.spec, |host, _, _| {
                let words = host.saved("words").unwrap_or_default();
                Ok(Box::new(Inner { words }))
            })
        };
        Host(&start, Shelf::in_memory()).admit(app, Harness::default(), Vec::new())
    };
    let guests = [("One", "test.one"), ("Two", "test.two")];
    let guests = guests.map(|guest| admit(guest).unwrap()).into();
    let mut played = Played::on(bench, Outer { guests, ..empty });
    played.go(&[]);
    played
}

#[test]
fn guests_have_what_they_remember_to_themselves_and_are_saved_and_ended() {
    let mut played = housed(&BTreeMap::new());
    let bar = |played: &Played<Outer>| played.bench.named("Another").rect;
    assert!(bar(&played).height == 40.0);
    // The menus are the guests' own there.
    assert!(played.bench.regions().iter().all(|r| r.name != "File"));

    played.click("Words");
    played.go(&[Event::Text('h'), Event::Text('i')]);
    let row = played.bench.named("row 3");
    played.go(&[over(&row), Event::Wheel(0.0, -40.0)]);
    let scrolled = played.bench.named("row 3").rect.y;
    assert_eq!(scrolled, row.rect.y - 40.0);
    assert!(played
        .bench
        .regions()
        .iter()
        .any(|r| r.name == "One, modified"));

    // The other one names its parts alike, and is as it was.
    played.click("Two");
    assert_eq!(played.bench.named("row 3").rect.y, row.rect.y);
    assert!(!played.game.guests[1].dirty());
    played.click("One, modified");
    assert_eq!(played.bench.named("row 3").rect.y, scrolled);

    let mut values = BTreeMap::new();
    let mut store = Saved(Box::new(Values(&mut values)));
    for guest in played.game.guests() {
        guest.save(&mut store);
    }
    drop(store);
    let again = housed(&values);
    assert!(again.game.guests[0].dirty() && !again.game.guests[1].dirty());
    for guest in played.game.guests() {
        guest.on_exit();
    }
    assert_eq!(ENDED.get(), 2);
}

#[test]
fn the_guest_in_sight_hears_that_the_window_is_back() {
    let mut played = housed(&BTreeMap::new());
    let before = WOKEN.get();
    played.go(&[Event::Front(true)]);
    assert_eq!(WOKEN.get(), before + 1);
}

#[test]
fn an_app_that_draws_with_egui_is_refused_by_name() {
    struct Old;
    impl eframe::App for Old {
        fn update(&mut self, _: &egui::Context, _: &mut eframe::Frame) {}
    }
    impl KitApp for Old {}
    let bench = Bench::new();
    let start = Starting {
        core: &bench.core,
        values: &Stored(&BTreeMap::new()),
    };
    let old = AppRegistration {
        create: |_, _, _| Ok(Box::new(Old)),
        ..registered("Old", "test.old")
    };
    let refused = Host(&start, Shelf::in_memory()).admit(old, Harness::default(), Vec::new());
    assert!(refused.err().unwrap().starts_with("Old draws with egui"));
}

/// An app that offers others, or has a panel behind its mark.
#[derive(Default)]
struct Offers {
    panel: bool,
    went: Option<u64>,
    pressed: usize,
    stays: bool,
    asked: usize,
    early: usize,
}
impl App for Offers {
    fn before_frame(&mut self, _: &Context<'_>) {
        self.early += 1;
    }
    fn frame(&mut self, ctx: &Context<'_>) {
        let asked = self.asked;
        ctx.body(false, |ui| ui.label(&format!("asked {asked}")));
    }
    fn applications(&self) -> Option<Vec<Offered<'_>>> {
        let app = |id, label| Offered {
            id,
            label,
            icon: Icon::Folder,
            current: self.went == Some(id),
        };
        Some(vec![app(7, "Paint"), app(9, "Piano")])
    }
    fn on_application(&mut self, id: u64) {
        self.went = Some(id);
    }
    fn mark_panel(&self) -> Option<(f32, String)> {
        self.panel.then(|| (180.0, "Everything".to_owned()))
    }
    fn mark_panel_ui(&mut self, ui: &mut Ui<'_>) -> bool {
        let clicked = ui.button(90.0, "Leave");
        self.pressed += usize::from(clicked);
        clicked
    }
    fn draw_mark(&self) -> Option<fn(&mut dyn Canvas, Rect)> {
        Some(|canvas, room| canvas.disc(room.center(), 400.0, Ink::GOLD))
    }
    fn may_close(&mut self) -> bool {
        self.asked += 1;
        !self.stays
    }
}

#[test]
fn the_mark_lists_the_apps_and_goes_to_one() {
    let mut played = Played::of(Offers::default());
    assert!(played.game.early > 0);
    // The app's own mark, cut to its square.
    let gold = super::colors::paint(palette::current().star);
    let items = played.bench.items();
    let mark = items.iter().find(|item| item.paint == gold).unwrap();
    assert!(mark.bounds().right - mark.bounds().left == 18);

    played.click("Switch app");
    let (first, second) = (played.bench.named("Paint"), played.bench.named("Piano"));
    assert_eq!(second.rect.y - first.rect.y, 36.0);
    played.click("Piano");
    assert_eq!(played.game.went, Some(9));
    let listed = |played: &Played<Offers>| {
        let regions = played.bench.regions();
        regions.iter().any(|region| region.name == "Paint")
    };
    assert!(!listed(&played));
    played.click("Switch app");
    assert_eq!(played.bench.named("Piano").chosen, Some(true));
    played.go(&[key(ESC)]);
    assert!(!listed(&played));
}

#[test]
fn an_app_puts_a_panel_of_its_own_behind_the_mark() {
    let mut played = Played::of(Offers {
        panel: true,
        ..Offers::default()
    });
    played.click("Everything");
    let leave = played.bench.named("Leave");
    let ground = |r: &super::core::Region| r.kind == Kind::Ground && r.rect.width == 212.0;
    let regions = played.bench.regions();
    let panel = regions.iter().find(|r| ground(r)).unwrap();
    assert!(panel.rect.height > leave.rect.height + 30.0);
    played.click("Leave");
    assert_eq!(played.game.pressed, 1);
    assert!(!played.bench.regions().iter().any(ground));
    // A press beside it puts it away as well.
    played.click("Everything");
    let beside = Event::Moved(Point::new(330.0, 250.0));
    played.go(&[beside, DOWN, UP]);
    assert!(!played.bench.regions().iter().any(ground));
}

#[test]
fn a_guest_is_not_asked_whether_the_window_may_close() {
    let mut played = housed(&BTreeMap::new());
    let quit = Press {
        key: Key::Q,
        mods: Mods {
            command: true,
            ..Mods::default()
        },
        repeat: false,
    };
    played.once(&[Event::Key(quit)]);
    assert!(played.bench.out.close && played.bench.out.agreed == Some(true));
}

#[test]
fn a_window_asked_to_close_has_the_question_in_the_same_frame() {
    let mut played = Played::of(Offers {
        stays: true,
        ..Offers::default()
    });
    let quit = Press {
        key: Key::Q,
        mods: Mods {
            command: true,
            ..Mods::default()
        },
        repeat: false,
    };
    played.once(&[Event::Key(quit)]);
    assert!(played.bench.wrote("asked 1") && !played.bench.out.close);
    played.game.stays = false;
    played.once(&[Event::Key(quit)]);
    let out = &played.bench.out;
    assert!(out.close && out.agreed == Some(true) && played.game.asked == 2);
}

#[test]
fn a_page_changes_the_zoom_and_the_palette_and_paints_over_itself() {
    let mut bench = Bench::new();
    let shown = |ctx: &Context<'_>| (ctx.zoom(), ctx.density());
    bench.frame(&[], |ctx| {
        assert_eq!(shown(ctx), (1.0, 1.0));
        ctx.set_zoom(1.5);
        ctx.set_zoom(f32::NAN);
        ctx.set_palette(3);
        let id = "flash";
        ctx.paint_over(id, |canvas| canvas.fill(canvas.bounds(), 0.0, Ink::GOLD));
        ctx.body(false, |ui| ui.label("under"));
    });
    assert_eq!(palette::current_theme(), 3);
    let items = bench.items();
    let last = items.last().unwrap();
    assert!(matches!(last.shape, Shape::Fill(_)) && last.bounds().right == 400);
    bench.frame(&[], |ctx| assert_eq!(ctx.zoom(), 1.5));
    palette::set_current_theme(0);
}

#[test]
fn the_paste_shortcut_is_taken_once_and_a_key_by_its_sign() {
    let press = |key, command| {
        let mods = Mods {
            command,
            ..Mods::default()
        };
        Event::Key(Press {
            key,
            mods,
            repeat: false,
        })
    };
    let mut bench = Bench::new();
    bench.frame(
        &[press(Key::V, true), press(Key::OpenBrace, false)],
        |ctx| {
            assert!(ctx.consume(Shortcut::Command, Key::V));
            assert!(!ctx.consume(Shortcut::Command, Key::V));
            assert!(ctx.consume(Shortcut::Plain, Key::OpenBrace));
        },
    );
}

#[test]
fn a_picture_paints_within_a_part_and_blends_and_letters_in_any_face() {
    const AREA: Rect = Rect {
        x: 20.0,
        y: 60.0,
        width: 210.0,
        height: 40.0,
    };
    let part = Rect {
        width: 20.0,
        ..AREA
    };
    let corner = |x, ink| (Point::new(AREA.x + x, AREA.y), ink);
    let mut bench = Bench::new();
    bench.page(&[], false, |ui| {
        ui.paint(AREA, &mut |canvas| {
            canvas.within(part, &mut |canvas| {
                assert_eq!(canvas.bounds().width, 20.0);
                canvas.within(AREA, &mut |canvas| assert_eq!(canvas.bounds().width, 20.0));
                let far = (Point::new(AREA.x, AREA.y + 30.0), Ink::GOLD);
                let corners = [corner(0.0, Ink::PAGE), corner(30.0, Ink::ACCENT), far];
                canvas.blend(&corners, &[[0, 1, 2], [0, 1, 7]]);
            });
            for (face, text) in [("", "Mine"), ("nobody has this", "Mine"), ("", "मेरा")] {
                let letters = Letters { size: 20.0, face };
                let at = Point::new(AREA.right(), AREA.y);
                let sides = (Side::End, Side::Start);
                let took = canvas.letter(at, sides, letters, text, Ink::STRONG);
                assert_eq!(
                    (took.width, took.height),
                    canvas.measure_letters(letters, text)
                );
                assert!((took.right() - at.x).abs() < 0.01 && took.width > 20.0);
            }
        });
    });
    let blended = |item: &super::list::Item| match &item.shape {
        Shape::Facets(facets) => facets.triangles.len() == 1 && item.bounds().right <= 40,
        _ => false,
    };
    assert!(bench.items().iter().any(blended));
}

#[test]
fn a_drag_that_rests_goes_on() {
    let area = Rect {
        x: 20.0,
        y: 60.0,
        width: 200.0,
        height: 100.0,
    };
    let mut bench = Bench::new();
    let mut seen = Vec::new();
    let to = |x| Event::Moved(Point::new(x, 100.0));
    for events in [
        vec![],
        vec![to(50.0), DOWN],
        vec![to(90.0)],
        vec![],
        vec![UP],
        vec![],
    ] {
        bench.page(&events, false, |ui| {
            let grab = ui.grab_target(area, "Board");
            seen.push((grab.dragged, grab.moved.0));
        });
    }
    assert!(!seen[1].0, "a press is no drag yet");
    assert_eq!(seen[2..4], [(true, 40.0), (true, 0.0)]);
    assert!(!seen[5].0);
}

#[test]
fn rows_of_a_passage_stand_on_its_side() {
    let words = "a wide enough row then it";
    let room = Rect {
        x: 20.0,
        y: 60.0,
        width: 100.0,
        height: 60.0,
    };
    let mut bench = Bench::new();
    let mut inked = |passage: &Passage<'_>| {
        bench.page(&[], false, |ui| {
            ui.passage_at(room, passage);
        });
        let items = bench.items();
        let mask = items.iter().find_map(|item| match &item.shape {
            Shape::Text(mask, (x, _), _) => Some((mask.clone(), *x)),
            _ => None,
        });
        let (mask, x) = mask.unwrap();
        // The middle of what is inked in the last row.
        let rows = mask.cover.chunks(mask.width).rev().take(10);
        let columns = rows.flat_map(|row| row.iter().enumerate());
        let columns: Vec<usize> = columns.filter(|c| *c.1 > 0).map(|c| c.0).collect();
        let (first, last) = (columns.iter().min().unwrap(), columns.iter().max().unwrap());
        x as f32 + (first + last) as f32 / 2.0
    };
    let passage = Passage::new(words, Token::Body, Ink::STRONG);
    assert!((inked(&passage.centred()) - 70.0).abs() < 3.0);
    let passage = Passage::new(words, Token::Body, Ink::STRONG);
    assert!(inked(&passage) < 65.0);
}

#[test]
fn a_long_line_slides_with_a_bar_and_a_tag_is_no_button() {
    let mut bench = Bench::new();
    for _ in 0..3 {
        bench.page(&[], false, |ui| {
            for bar in [false, true] {
                let draw = |ui: &mut Ui<'_>| {
                    ui.row(|ui| {
                        ui.space(900.0);
                        ui.label("end");
                    });
                };
                if bar {
                    ui.sliding_with_bar("with", draw);
                } else {
                    ui.sliding("without", draw);
                }
            }
            ui.tag("12/12", Ink::GOOD);
        });
    }
    let regions = bench.regions();
    assert_eq!(regions.iter().filter(|r| r.kind == Kind::Bar).count(), 1);
    assert!(regions.iter().any(|r| r.name == "12/12" && !r.focusable));
}

#[test]
fn what_slides_goes_on_as_the_row_it_stands_in() {
    let mut bench = Bench::new();
    for _ in 0..3 {
        bench.page(&[], false, |ui| {
            ui.line(400.0, 30.0, |ui| {
                ui.sliding("path", |ui| {
                    ui.tag("one", Ink::GOOD);
                    ui.tag("two", Ink::GOOD);
                });
            });
        });
    }
    let regions = bench.regions();
    let of = |name: &str| regions.iter().find(|r| r.name == name).unwrap().rect;
    assert_eq!(of("one").y, of("two").y);
    assert!(of("two").x > of("one").right());
}

#[test]
fn a_part_with_a_tip_keeps_its_place_in_a_row_from_the_far_end() {
    let mut bench = Bench::new();
    let mut drawn = Vec::new();
    for _ in 0..3 {
        drawn.clear();
        bench.page(&[], false, |ui| {
            ui.line(400.0, 30.0, |ui| {
                let room = ui.room();
                ui.trailing(|ui| {
                    for name in ["last", "first"] {
                        ui.tip("what it does", |ui| {
                            ui.painted(28.0, 28.0, name, |_, rect, _| drawn.push(rect));
                        });
                    }
                });
                drawn.push(room);
            });
        });
    }
    let [last, first, room] = drawn[..] else {
        panic!("{drawn:?}")
    };
    assert_eq!(last.right(), room.right());
    assert!(first.right() < last.x && first.x > last.x - 50.0);
}

#[test]
fn a_floating_part_breaks_its_words() {
    let mut bench = Bench::new();
    let mut width = 0.0;
    let long = "words that go on ".repeat(20);
    for _ in 0..3 {
        bench.frame(&[], |ctx| {
            ctx.floating("note", Place::TopLeft(6.0, 7.0), |ui| {
                width = ui.width();
                ui.label(&long);
            });
        });
    }
    assert!(width <= 600.0, "{width}");
}

#[test]
fn a_search_down_a_column_takes_only_its_own_height() {
    let (mut bench, mut query, mut taken) = (Bench::new(), String::new(), 0.0);
    for _ in 0..3 {
        bench.page(&[], false, |ui| {
            ui.column(300.0, |ui| {
                let before = ui.room().y;
                ui.search(&mut query, "Find", false);
                taken = ui.room().y - before;
            });
        });
    }
    assert!((30.0..60.0).contains(&taken), "{taken}");
}

#[test]
fn plain_words_and_headings_wear_the_theme() {
    let mut bench = Bench::new();
    bench.page(&[], false, |ui| {
        ui.label("plain");
        ui.heading("heading");
        ui.title("title");
    });
    let pal = palette::current();
    for (words, ink) in [
        ("plain", pal.fg_dim),
        ("heading", pal.fg),
        ("title", pal.fg),
    ] {
        let items = bench.items();
        let drawn = items
            .iter()
            .find(|item| matches!(&item.shape, Shape::Text(_, _, text) if **text == *words));
        assert_eq!(drawn.unwrap().paint, super::colors::paint(ink), "{words}");
    }
}

#[test]
fn letters_are_weighed_for_their_ink() {
    let mut bench = Bench::new();
    let mut heavy = |ink| {
        bench.page(&[], false, |ui| {
            ui.passage(&Passage::new("weight", Token::Body, ink));
        });
        let items = bench.items();
        let sum = items.iter().find_map(|item| match &item.shape {
            Shape::Text(mask, ..) => Some(mask.cover.iter().map(|&c| u32::from(c)).sum::<u32>()),
            _ => None,
        });
        sum.unwrap()
    };
    let (light, dark) = (
        Ink::of(Role::Own(255, 255, 255)),
        Ink::of(Role::Own(0, 0, 0)),
    );
    assert!(heavy(light) > heavy(dark) * 11 / 10);
}

#[test]
fn a_page_is_where_it_was_and_a_panel_as_wide_the_next_time() {
    let page = |ctx: &Context<'_>| {
        ctx.list_panel("places", 120.0, (80.0, 300.0), |ui| ui.label("place"));
        ctx.scroll("page", false, |ui| {
            for row in 0..60 {
                ui.label(&format!("row {row}"));
            }
        });
    };
    let mut bench = Bench::new();
    for _ in 0..3 {
        bench.frame(&[], page);
    }
    let edge = bench.named("Resize panel");
    let to = Event::Moved(Point::new(edge.rect.center().x + 50.0, 100.0));
    for events in [vec![over(&edge), DOWN], vec![to], vec![UP], vec![], vec![]] {
        bench.frame(&events, page);
    }
    let row = bench.named("row 14");
    for events in [vec![over(&row), Event::Wheel(0.0, -200.0)], vec![], vec![]] {
        bench.frame(&events, page);
    }
    let (row, layout) = (
        bench.named("row 14").rect,
        bench.core.with(|s| saved::layout(s)),
    );
    let mut bench = Bench::new();
    bench.core.with(|s| saved::restore(s, &layout));
    for _ in 0..4 {
        bench.frame(&[], page);
    }
    assert_eq!(bench.named("row 14").rect, row);
    assert!(row.x > 170.0);
    bench.core.with(|s| saved::restore(s, "not a layout"));
}

#[test]
fn what_is_in_a_bar_stands_apart() {
    let mut bench = Bench::new();
    let mut query = String::new();
    for _ in 0..3 {
        bench.frame(&[], |ctx| {
            ctx.action_bar("bar", |ui| {
                ui.search(&mut query, "Find", false);
                ui.icon_button(Icon::Plus, "Add", "Add");
                ui.enabled(true, |ui| {
                    ui.icon_button(Icon::Copy, "Copy", "Copy");
                });
                ui.group_rule();
                ui.icon_button(Icon::Reset, "Reload", "Reload");
            });
        });
    }
    let gap = |a: &str, b: &str| bench.named(b).rect.x - bench.named(a).rect.right();
    assert_eq!(gap("Find", "Add"), 8.0);
    assert_eq!(gap("Add", "Copy"), 8.0);
    assert_eq!(gap("Copy", "Reload"), 21.0);
}

/// The gallery holds an example of every part, and all of them draw here too.
#[cfg(feature = "gallery")]
#[test]
fn every_page_of_the_gallery_draws() {
    let mut bench = Bench::new();
    bench.size = (1200.0, 900.0);
    crate::gallery::tests::draw_everything(|app| bench.frame(&[], |ctx| app.frame(ctx)));
}
