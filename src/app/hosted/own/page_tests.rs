//! The parts of a whole page, used as a person uses them: with the pointer,
//! the wheel and the keyboard. The events go in, and what the page was told
//! or what moved is looked at.
use super::core::layer;
use super::input::{Button, Event};
use super::tests::{at, key, over, Bench, DOWN, ENTER, ESC, TAB, UP};
use crate::app::hosted::{Context, Edge, Image, Key, Ui};
use crate::components::menu::Item;
use crate::components::table::{Column, SortValue, Table};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::surface::*;

const DOWNWARD: Key = Key::ArrowDown;

/// Draws until the page is settled, as the window does, giving it `events`
/// first.
fn go(bench: &mut Bench, events: &[Event], mut draw: impl FnMut(&Context<'_>)) {
    bench.frame(events, &mut draw);
    for _ in 0..5 {
        bench.frame(&[], &mut draw);
    }
    assert!(!bench.out.unsettled, "it never settles");
}
fn page(bench: &mut Bench, events: &[Event], mut draw: impl FnMut(&mut Ui<'_>)) {
    go(bench, events, |ctx| ctx.body(false, &mut draw));
}
fn click(bench: &Bench, name: &str) -> [Event; 3] {
    [over(&bench.named(name)), DOWN, UP]
}
fn top(bench: &Bench, name: &str) -> f32 {
    bench.named(name).rect.y
}

/// How far down each scrolling part is, the least first.
fn scrolled(bench: &Bench) -> Vec<f32> {
    let all = bench.core.with(|s| {
        let down = s.scrolls.values().map(|part| part.at.1);
        down.collect::<Vec<_>>()
    });
    let mut all = all;
    all.sort_by(f32::total_cmp);
    all
}

// ---- Scrolling ----

fn long(bench: &mut Bench, events: &[Event]) {
    go(bench, events, |ctx| {
        ctx.scroll("long", false, |ui| {
            for i in 0..20 {
                ui.button(100.0, &format!("Row {i}"));
            }
        });
    });
}

#[test]
fn the_wheel_scrolls_and_stops_at_both_ends() {
    let mut bench = Bench::new();
    long(&mut bench, &[]);
    let start = top(&bench, "Row 1");
    long(&mut bench, &[at(200.0, 150.0), Event::Wheel(0.0, -20.0)]);
    assert_eq!(top(&bench, "Row 1"), start - 20.0);
    long(&mut bench, &[Event::Wheel(0.0, -9000.0)]);
    let last = bench.named("Row 19").rect;
    assert!(last.bottom() <= 300.0 && last.bottom() > 270.0, "{last:?}");
    long(&mut bench, &[Event::Wheel(0.0, 9000.0)]);
    assert_eq!(top(&bench, "Row 1"), start);
}

#[test]
fn the_bar_scrolls_by_its_buttons_its_thumb_and_the_keyboard() {
    let mut bench = Bench::new();
    long(&mut bench, &[]);
    let press = |bench: &mut Bench, name: &str| {
        let events = click(bench, name);
        long(bench, &events);
        scrolled(bench)[0]
    };
    assert_eq!(press(&mut bench, "Scroll down"), 48.0);
    let end = press(&mut bench, "Scroll to bottom");
    assert!(end > 300.0);
    assert_eq!(press(&mut bench, "Scroll up"), end - 48.0);
    assert_eq!(press(&mut bench, "Scroll to top"), 0.0);

    // Taken by its thumb, it follows the pointer past the end of the track.
    let bar = bench.named("Vertical scrollbar").rect;
    let hold = Point::new(bar.center().x, bar.y + 10.0);
    long(&mut bench, &[Event::Moved(hold), DOWN]);
    assert!(
        scrolled(&bench)[0].abs() < 0.01,
        "a press alone moves nothing"
    );
    long(&mut bench, &[Event::Moved(hold.offset(0.0, 20.0))]);
    assert!(scrolled(&bench)[0] > 20.0);
    long(&mut bench, &[at(200.0, 900.0), UP]);
    assert_eq!(scrolled(&bench)[0], end);

    // Tab comes to it after the 20 rows.
    long(&mut bench, &vec![key(TAB); 21]);
    long(&mut bench, &[key(Key::Home)]);
    assert_eq!(scrolled(&bench)[0], 0.0);
    long(&mut bench, &[key(DOWNWARD)]);
    assert_eq!(scrolled(&bench)[0], 48.0);
}

#[test]
fn what_takes_the_focus_is_brought_into_sight() {
    let mut bench = Bench::new();
    long(&mut bench, &[]);
    let tabs = vec![key(TAB); 14];
    long(&mut bench, &tabs);
    let shown = bench.named("Row 13").rect;
    assert!(shown.height > 0.0 && shown.y >= 0.0 && shown.bottom() <= 300.0);
    assert!(top(&bench, "Row 13") > 0.0);
}

#[test]
fn a_part_that_scrolls_keeps_the_page_still_until_it_ends() {
    let mut bench = Bench::new();
    let draw = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.scroll("page", false, |ui| {
                ui.scroll("part", 100.0, |ui| {
                    ui.drawing(50.0, 150.0, |_, _| {});
                    ui.button(80.0, "In");
                });
                ui.drawing(50.0, 500.0, |_, _| {});
                ui.button(80.0, "Out");
            });
        });
    };
    draw(&mut bench, &[]);
    let place = |bench: &Bench| bench.named("Vertical scrollbar");
    assert!(place(&bench).rect.height > 0.0);
    let on = at(100.0, 60.0);
    // The part has about 90 points to go; the page is still at its top.
    draw(&mut bench, &[on, Event::Wheel(0.0, -40.0)]);
    assert_eq!(scrolled(&bench), [0.0, 40.0]);
    draw(&mut bench, &[Event::Wheel(0.0, -900.0)]);
    assert_eq!(
        scrolled(&bench)[0],
        0.0,
        "the rest of a turn is not passed on"
    );
    draw(&mut bench, &[Event::Wheel(0.0, -30.0)]);
    assert_eq!(scrolled(&bench)[0], 30.0, "at its end, the page goes on");
}

// ---- Controls ----

#[test]
fn segments_and_chips_answer_what_was_chosen() {
    let mut bench = Bench::new();
    let (mut size, mut level, mut on) = (0, 0, false);
    let sizes = ["Small", "Usual", "Large"];
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        page(bench, events, |ui| {
            let options: Vec<_> = sizes
                .iter()
                .enumerate()
                .map(|(i, s)| (*s, i == size))
                .collect();
            if let Some(to) = ui.segments(&options) {
                size = to;
            }
            ui.row(|ui| {
                for (i, label) in ["Easy", "Hard"].into_iter().enumerate() {
                    if ui.chip(label, level == i) {
                        level = i;
                    }
                }
            });
            if ui.icon_toggle(Icon::Plus, "More", "More of it", on) {
                on = !on;
            }
        });
        (size, level, on)
    };
    draw(&mut bench, &[]);
    let press = click(&bench, "Large");
    assert_eq!(draw(&mut bench, &press), (2, 0, false));
    let press = click(&bench, "Hard");
    assert_eq!(draw(&mut bench, &press), (2, 1, false));
    let press = click(&bench, "More");
    assert_eq!(draw(&mut bench, &press), (2, 1, true));
    // The toggle has the focus: once round comes to the first segment.
    assert_eq!(draw(&mut bench, &[key(TAB), key(ENTER)]), (0, 1, true));
    // Neighbours touch, and share the row's height.
    let [a, b] = ["Small", "Usual"].map(|name| bench.named(name).rect);
    assert_eq!((a.right(), a.y, a.height), (b.x, b.y, b.height));
}

#[test]
fn a_painted_button_and_a_card_are_pressed_and_a_part_over_one_comes_first() {
    let mut bench = Bench::new();
    let mut pressed = [0; 3];
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        page(bench, events, |ui| {
            let mut place = None;
            if ui.painted_card(120.0, 80.0, "Card", |_, rect, _| place = Some(rect)) {
                pressed[0] += 1;
            }
            if let Some(card) = place {
                let corner = Rect::centered(card.center(), 20.0, 20.0);
                pressed[1] +=
                    usize::from(ui.painted_over(corner, "Heart", "Like it", |_, _, _| {}));
            }
            pressed[2] += usize::from(ui.painted(50.0, 30.0, "Plain", |_, _, _| {}));
        });
        pressed
    };
    draw(&mut bench, &[]);
    let press = click(&bench, "Heart");
    assert_eq!(draw(&mut bench, &press), [0, 1, 0]);
    let card = bench.named("Card").rect;
    let beside = at(card.x + 8.0, card.y + 8.0);
    assert_eq!(draw(&mut bench, &[beside, DOWN, UP]), [1, 1, 0]);
    let press = click(&bench, "Plain");
    assert_eq!(draw(&mut bench, &press), [1, 1, 1]);
}

#[test]
fn a_disabled_page_hears_nothing_but_still_scrolls() {
    let mut bench = Bench::new();
    let mut pressed = 0;
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.scroll("page", true, |ui| {
                pressed += usize::from(ui.button(90.0, "Press"));
                pressed += ui.segments(&[("A", true), ("B", false)]).map_or(0, |_| 1);
                pressed += usize::from(ui.list_item("Row", false));
                ui.drawing(10.0, 900.0, |_, _| {});
            });
        });
        pressed
    };
    draw(&mut bench, &[]);
    for name in ["Press", "B", "Row"] {
        let press = click(&bench, name);
        assert_eq!(draw(&mut bench, &press), 0, "{name}");
    }
    draw(&mut bench, &[Event::Wheel(0.0, -30.0)]);
    assert_eq!(scrolled(&bench), [30.0]);
}

// ---- The table ----

struct Games {
    bench: Bench,
    count: usize,
    chosen: Option<usize>,
    sort: Option<(usize, bool)>,
    opened: Option<usize>,
}
impl Games {
    fn new(count: usize) -> Self {
        let mut games = Self {
            bench: Bench::new(),
            count,
            chosen: Some(0),
            sort: None,
            opened: None,
        };
        games.go(&[]);
        games
    }
    fn go(&mut self, events: &[Event]) {
        let Self {
            bench,
            count,
            chosen,
            sort,
            opened,
        } = self;
        page(bench, events, |ui| {
            let columns = vec![
                Column::new("Game", 120.0),
                Column::new("Score", 90.0).right().descending_first(),
            ];
            let table = Table::new("games", columns).selected(*chosen);
            let answer = ui.table(
                table,
                *count,
                // The later a game, the lower its score.
                |row, column| {
                    SortValue::Num(if column == 0 {
                        row as f64
                    } else {
                        -(row as f64)
                    })
                },
                |ui, row, column| {
                    let words = if column == 0 { "game" } else { "score" };
                    ui.text(Token::Body, format!("{words} {row}"));
                },
            );
            *chosen = answer.clicked.or(answer.selected).or(*chosen);
            *sort = answer.sort;
            *opened = answer.double_clicked.or(*opened);
        });
    }
    /// Where a row's words are, top to bottom.
    fn order(&self) -> Vec<String> {
        let mut rows = self.bench.texts();
        rows.retain(|(words, ..)| words.starts_with("game "));
        rows.sort_by_key(|(_, _, place)| place.top);
        rows.into_iter().map(|(words, ..)| words).collect()
    }
    fn on(&self, words: &str) -> Event {
        let texts = self.bench.texts();
        let (_, _, place) = texts.iter().find(|t| t.0 == words).unwrap();
        at(
            place.left as f32 + 2.0,
            (place.top + place.bottom) as f32 / 2.0,
        )
    }
}

#[test]
fn a_table_chooses_opens_and_sorts() {
    let mut games = Games::new(4);
    let on = games.on("game 2");
    games.go(&[on, DOWN, UP]);
    assert_eq!((games.chosen, games.opened), (Some(2), None));
    let press = click(&games.bench, "Score");
    games.go(&press);
    assert_eq!(games.sort, Some((1, true)));
    assert_eq!(games.order(), ["game 0", "game 1", "game 2", "game 3"]);
    let press = click(&games.bench, "Score, sorted descending");
    games.go(&press);
    assert_eq!(games.sort, Some((1, false)));
    assert_eq!(games.order(), ["game 3", "game 2", "game 1", "game 0"]);
}

#[test]
fn two_quick_clicks_open_a_row() {
    let mut games = Games::new(4);
    games.bench.pace = 0.01;
    let on = games.on("game 1");
    games.go(&[on, DOWN, UP, DOWN, UP]);
    assert_eq!((games.chosen, games.opened), (Some(1), Some(1)));
}

#[test]
fn up_and_down_walk_the_rows_as_shown_and_bring_them_into_sight() {
    let mut games = Games::new(60);
    games.go(&[key(DOWNWARD), key(DOWNWARD)]);
    // Only the first of two in one frame, as each is one step of the page's.
    let walked = games.chosen.unwrap_or(0);
    assert!((1..=2).contains(&walked), "{walked}");
    for _ in 0..20 {
        games.go(&[key(DOWNWARD)]);
    }
    assert_eq!(games.chosen, Some(walked + 20));
    assert!(games.bench.wrote(&format!("game {}", walked + 20)));
    assert!(!games.bench.wrote("game 0"), "it is scrolled away");
    games.go(&[key(Key::ArrowUp)]);
    assert_eq!(games.chosen, Some(walked + 19));
}

#[test]
fn a_columns_edge_is_dragged_but_not_under_its_least() {
    let mut games = Games::new(3);
    let edge = games.bench.named("Game").rect;
    let grip = at(edge.right(), edge.center().y);
    games.go(&[grip, DOWN]);
    games.go(&[at(edge.right() + 40.0, edge.center().y)]);
    games.go(&[UP]);
    assert_eq!(games.bench.named("Game").rect.width, edge.width + 40.0);
    assert_eq!(games.sort, None, "a drag is no click on the title");
    let far = games.bench.named("Game").rect;
    games.go(&[at(far.right(), far.center().y), DOWN]);
    games.go(&[at(-500.0, far.center().y), UP]);
    assert!(games.bench.named("Game").rect.width >= 20.0);
}

// ---- The sidebar and panels ----

struct Places {
    bench: Bench,
    place: usize,
    folder: std::path::PathBuf,
    body: Rect,
}
impl Places {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("axui-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let bench = Bench::new();
        let file = folder.join("sidebar.json");
        bench.core.with(|s| s.sidebar_file = Some(file));
        let body = Rect::centered(Point::new(0.0, 0.0), 0.0, 0.0);
        let mut places = Self {
            bench,
            place: 0,
            folder,
            body,
        };
        places.go(&[]);
        places
    }
    fn go(&mut self, events: &[Event]) {
        let (place, body) = (&mut self.place, &mut self.body);
        go(&mut self.bench, events, |ctx| {
            let rows = [
                (0, "Play", Icon::Play),
                (1, "History", Icon::Clock),
                (2, "Learn", Icon::TextDoc),
            ];
            if let Some(to) = ctx.sidebar("test.places", *place, &rows) {
                *place = to;
            }
            ctx.action_bar("actions", |ui| {
                ui.tool_button(Icon::Plus, "New", "New game");
            });
            ctx.body(false, |ui| *body = ui.bounds());
        });
    }
}
impl Drop for Places {
    fn drop(&mut self) {
        // Nothing else is in it, and a folder left behind fails no test.
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn a_sidebar_goes_to_places_by_pointer_and_arrows() {
    let mut places = Places::new("walk");
    let press = click(&places.bench, "History");
    places.go(&press);
    assert_eq!(places.place, 1);
    // A click leaves the keyboard alone; Tab comes to the rows.
    places.go(&[key(TAB), key(TAB)]);
    places.go(&[key(DOWNWARD)]);
    assert_eq!(places.place, 2);
    places.go(&[key(DOWNWARD)]);
    assert_eq!(places.place, 2, "it stays on the last");
    places.go(&[key(Key::Home)]);
    assert_eq!(places.place, 0);
    // The action bar is over the content only.
    let row = places.bench.named("Play").rect;
    assert!(places.body.x >= row.right() && row.y < 34.0 + 10.0);
    assert!(places.body.y >= 50.0);
}

#[test]
fn a_sidebar_is_dragged_wider_folded_and_hidden() {
    let mut places = Places::new("drag");
    let before = places.body.x;
    let middle = 200.0;
    places.go(&[at(before - 2.0, middle), DOWN]);
    assert_eq!(places.body.x, before);
    places.go(&[at(before + 30.0, middle)]);
    places.go(&[UP]);
    assert!((places.body.x - before - 30.0).abs() <= 2.0);
    // All the way in, it is a strip that a click opens again.
    let edge = places.body.x;
    places.go(&[at(edge - 2.0, middle), DOWN]);
    places.go(&[at(60.0, middle)]);
    places.go(&[at(0.0, middle)]);
    places.go(&[UP]);
    assert_eq!(places.body.x, crate::components::pane::HIDDEN_WIDTH);
    places.go(&[at(7.0, middle), DOWN, UP]);
    assert!(places.body.x > 100.0);
    // And the menu of its empty part folds it to its icons.
    let other = [
        at(20.0, 250.0),
        Event::Button(Button::Secondary, true),
        Event::Button(Button::Secondary, false),
    ];
    places.go(&other);
    let press = click(&places.bench, "Icons Only");
    places.go(&press);
    let folded = places.body.x;
    assert!(folded > 20.0 && folded < 80.0, "{folded}");
}

#[test]
fn panels_take_their_sides_and_the_body_the_rest() {
    let mut bench = Bench::new();
    let (mut side, mut body, mut widths) = (0.0, None, Vec::new());
    go(&mut bench, &[], |ctx| {
        ctx.bottom_panel("score", |ui| ui.text(Token::Body, "score"));
        ctx.side_panel("facts", 120.0, |ui| side = ui.width());
        ctx.body(false, |ui| {
            body = Some(ui.bounds());
            widths.clear();
            ui.columns(2, |ui, _| widths.push(ui.width()));
        });
    });
    let body = body.unwrap();
    assert_eq!((body.x, body.y, body.width), (0.0, 0.0, 280.0));
    assert!(body.height < 280.0 && body.height > 240.0);
    assert_eq!(side, 100.0);
    assert_eq!(widths, [136.0, 136.0]);
}

#[test]
fn a_panels_edge_is_dragged_between_its_ends() {
    let mut bench = Bench::new();
    let mut left = 0.0;
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.list_panel("list", 120.0, (100.0, 200.0), |ui| ui.label("List"));
            ctx.body(false, |ui| left = ui.bounds().x);
        });
        left
    };
    assert_eq!(draw(&mut bench, &[]), 120.0);
    draw(&mut bench, &[at(120.0, 100.0), DOWN]);
    assert_eq!(draw(&mut bench, &[at(160.0, 100.0)]), 160.0);
    assert_eq!(draw(&mut bench, &[at(390.0, 100.0), UP]), 200.0);
}

// ---- Over the page ----

#[test]
fn a_floating_part_is_placed_by_its_size_and_hides_what_is_under_it() {
    let mut bench = Bench::new();
    let (mut under, mut over_it) = (0, 0);
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.body(false, |ui| {
                let all = ui.bounds();
                under += usize::from(ui.target(all, "Page").click.is_some());
            });
            let place = crate::app::hosted::Place::BottomRight(10.0, 12.0);
            ctx.floating("zoom", place, |ui| {
                ui.popup(8.0, |ui| over_it += usize::from(ui.button(80.0, "Zoom")));
            });
        });
        (under, over_it)
    };
    draw(&mut bench, &[]);
    let button = bench.named("Zoom").rect;
    // The padding and the edge of the popup are between them.
    assert_eq!((button.right(), button.bottom()), (381.0, 279.0));
    let press = click(&bench, "Zoom");
    assert_eq!(draw(&mut bench, &press), (0, 1));
    let padding = at(button.x - 4.0, button.y);
    assert_eq!(draw(&mut bench, &[padding, DOWN, UP]), (0, 1));
    assert_eq!(draw(&mut bench, &[at(30.0, 30.0), DOWN, UP]), (1, 1));
}

#[test]
fn a_dialog_waits_for_its_answer_and_escape_or_a_press_beside_put_it_away() {
    let mut bench = Bench::new();
    let (mut under, mut away, mut yes) = (0, 0, 0);
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.body(false, |ui| under += usize::from(ui.button(380.0, "Page")));
            let closed = ctx.dialog("sure", "Sure?", 240.0, |ui| {
                ui.text(Token::Body, "Are you sure?");
                yes += usize::from(ui.footer("No", "Yes").primary_clicked);
            });
            away += usize::from(closed);
        });
        (under, away, yes)
    };
    draw(&mut bench, &[]);
    let press = click(&bench, "Yes");
    assert_eq!(draw(&mut bench, &press), (0, 0, 1));
    assert_eq!(draw(&mut bench, &[key(ESC)]), (0, 1, 1));
    let press = [over(&bench.named("Page")), DOWN, UP];
    assert_eq!(draw(&mut bench, &press), (0, 2, 1));
}

#[test]
fn a_sheet_taller_than_the_window_scrolls_inside_it() {
    let mut bench = Bench::new();
    let mut open = true;
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.body(false, |_| {});
            ctx.sheet("long", "Long", &mut open, |ui| {
                for i in 0..12 {
                    ui.button(100.0, &format!("Row {i}"));
                }
            });
        });
        open
    };
    draw(&mut bench, &[]);
    let sheet = bench.named("Long").rect;
    assert!(sheet.y >= 10.0 && sheet.bottom() <= 291.0, "{sheet:?}");
    draw(&mut bench, &[at(200.0, 200.0), Event::Wheel(0.0, -70.0)]);
    assert_eq!(scrolled(&bench), [70.0]);
    // Scrolled under the header, a button is not there to press.
    draw(&mut bench, &[Event::Wheel(0.0, -9000.0)]);
    assert!(!bench.wrote("Row 0"));
    assert!(bench.named("Row 11").rect.bottom() <= sheet.bottom());
    assert!(!draw(&mut bench, &[key(ESC)]));
}

#[test]
fn a_row_with_a_menu_opens_it_where_it_is_pressed() {
    let mut bench = Bench::new();
    let (mut chosen, mut clicks) = (None, 0);
    let mut draw = |bench: &mut Bench, events: &[Event]| {
        page(bench, events, |ui| {
            let menu = [
                Item::action("open", "Open"),
                Item::Toggle {
                    id: "keep",
                    label: "Keep it",
                    on: true,
                },
            ];
            let row = ui.handle(30.0, "Game 1", &menu, |ui| ui.label("Game 1"));
            clicks += usize::from(row.clicked);
            chosen = row.chosen.or(chosen.take());
        });
        (clicks, chosen.clone())
    };
    draw(&mut bench, &[]);
    let press = click(&bench, "Game 1");
    assert_eq!(draw(&mut bench, &press), (1, None));
    let on = at(60.0, 15.0);
    let other = [
        on,
        Event::Button(Button::Secondary, true),
        Event::Button(Button::Secondary, false),
    ];
    draw(&mut bench, &other);
    assert!(bench.regions().iter().any(|r| r.layer == layer::MENU));
    let corner = bench.named("Open").rect;
    assert!((corner.x - 66.0).abs() < 1.0 && corner.y >= 15.0);
    let press = click(&bench, "Keep it");
    assert_eq!(draw(&mut bench, &press), (1, Some("keep".to_owned())));
    assert!(bench.regions().iter().all(|r| r.layer != layer::MENU));
    draw(&mut bench, &other);
    assert_eq!(draw(&mut bench, &[key(ESC)]).0, 1);
    assert!(bench.regions().iter().all(|r| r.layer != layer::MENU));
}

// ---- Layout and drawing ----

#[test]
fn parts_in_parts_take_the_room_their_content_needs() {
    let mut bench = Bench::new();
    page(&mut bench, &[], |ui| {
        ui.card(|ui| {
            ui.row(|ui| {
                ui.stack(|ui| {
                    ui.text(Token::CardTitle, "Game in progress");
                    ui.text(Token::Metadata, "8 by 8");
                });
                ui.trailing(|ui| {
                    ui.primary(140.0, "Continue");
                });
            });
        });
        ui.button(80.0, "Below");
        ui.wrapped(10.0, |ui| {
            for name in ["a", "b", "c"] {
                ui.painted_card(150.0, 40.0, name, |_, _, _| {});
            }
        });
    });
    let go = bench.named("Continue").rect;
    // 14 points of padding and the edge, on a card as wide as the page.
    assert_eq!(go.right(), 400.0 - 15.0);
    assert_eq!(bench.named("Below").rect.y, go.bottom() + 11.0 + 3.0);
    let [a, b, c] = ["a", "b", "c"].map(|name| bench.named(name).rect);
    assert_eq!((b.x, b.y), (a.right() + 10.0, a.y));
    assert_eq!((c.x, c.y), (a.x, a.bottom() + 10.0));
}

#[test]
fn a_rule_is_as_tall_as_what_it_parts_and_a_line_long_in_a_row_of_words() {
    let tall = |beside: bool| {
        let mut bench = Bench::new();
        page(&mut bench, &[], |ui| {
            let mut draw = |ui: &mut Ui<'_>| {
                ui.drawing(40.0, 120.0, |_, _| {});
                ui.separator();
                ui.drawing(40.0, 60.0, |_, _| {});
            };
            if beside {
                ui.beside(draw);
            } else {
                ui.row(&mut draw);
            }
        });
        let rule = bench.items().into_iter().find_map(|item| match item.shape {
            super::list::Shape::Line(from, to, _) => Some(to.1 - from.1),
            _ => None,
        });
        rule.unwrap()
    };
    assert_eq!((tall(true), tall(false)), (120.0, 18.0));
}

#[test]
fn only_the_rows_in_sight_are_drawn() {
    let mut bench = Bench::new();
    let mut drawn = Vec::new();
    go(
        &mut bench,
        &[at(100.0, 100.0), Event::Wheel(0.0, 0.0)],
        |ctx| {
            drawn.clear();
            ctx.scroll("rows", false, |ui| {
                ui.rows(30.0, 2.0, 1000, |ui, i| {
                    drawn.push(i);
                    ui.text(Token::Body, format!("row {i}"));
                });
            });
        },
    );
    assert!(drawn.len() < 15 && drawn[0] == 0, "{drawn:?}");
}

#[test]
fn an_image_is_drawn_and_the_edge_bands_keep_theirs() {
    let mut bench = Bench::new();
    let image = Image::new(2, 2, vec![255; 16]).unwrap();
    go(&mut bench, &[], |ctx| {
        ctx.band("top", Edge::Top, |ui| ui.label("top"));
        ctx.body(false, |ui| {
            let room = ui.bounds();
            ui.image_at(Rect::centered(room.center(), 60.0, 60.0), &image);
            ui.text_in(Token::Body, "under", Ink::ACCENT);
        });
    });
    let picture = |item: &super::list::Item| matches!(item.shape, super::list::Shape::Picture(..));
    assert_eq!(bench.items().iter().filter(|i| picture(i)).count(), 1);
}
