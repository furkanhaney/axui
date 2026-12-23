//! Text to read, values moved along a line, and the parts a program's own
//! screens are made of, used as a person uses them.
use super::input::{Button, Event, Mods, Press};
use super::tests::{at, key, over, Bench, DOWN, ENTER, ESC, TAB, UP};
use crate::app::hosted::{
    Captured, Caret, Context, Document, Key, KeyMove, Passage, Place, Shortcut, Span, Taken, Typed,
    Ui,
};
use crate::components::chart::{ChartSpec, Series};
use crate::components::level::{Level, Step};
use crate::components::shell::{Facet, ShellEvent, ShellState};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::surface::*;

const COPY: Event = Event::Key(Press {
    key: Key::C,
    mods: Mods {
        command: true,
        shift: false,
        alt: false,
    },
    repeat: false,
});

fn go(bench: &mut Bench, events: &[Event], mut draw: impl FnMut(&Context<'_>)) {
    bench.frame(events, &mut draw);
    for _ in 0..8 {
        bench.frame(&[], &mut draw);
    }
    assert!(!bench.out.unsettled, "it never settles");
}
fn page(bench: &mut Bench, events: &[Event], mut draw: impl FnMut(&mut Ui<'_>)) {
    go(bench, events, |ctx| ctx.body(false, &mut draw));
}
fn pasted(bench: &Bench) -> String {
    bench.core.with(|s| s.clipboard.paste())
}
fn along(region: &super::core::Region, part: f32) -> Event {
    let rect = region.rect;
    at(rect.x + rect.width * part, rect.y + 8.0)
}

#[test]
fn words_are_chosen_with_the_pointer_and_copied() {
    let mut bench = Bench::new();
    bench.pace = 0.05;
    let draw = |ui: &mut Ui<'_>| {
        ui.output(1.0, &[Span::new("one two\nthree", Ink::STRONG)]);
        ui.label("beside");
    };
    page(&mut bench, &[], draw);
    let text = bench.named("one two\nthree").rect;
    let start = at(text.x + 1.0, text.y + 4.0);
    let end = at(text.right() - 1.0, text.bottom() - 4.0);
    page(&mut bench, &[start, DOWN], draw);
    page(&mut bench, &[end], draw);
    page(&mut bench, &[UP, COPY], draw);
    assert_eq!(pasted(&bench), "one two\nthree");
    // Two presses take a word.
    let on = at(text.x + 40.0, text.y + 4.0);
    page(&mut bench, &[on, DOWN, UP, DOWN, UP, COPY], draw);
    assert_eq!(pasted(&bench), "two");
    // A press elsewhere lets it go, so there is nothing to copy.
    bench.core.with(|s| s.clipboard.copy("kept".into()));
    page(&mut bench, &[at(300.0, 280.0), DOWN, UP, COPY], draw);
    assert_eq!(pasted(&bench), "kept");
}

#[test]
fn a_link_in_a_paragraph_is_followed_by_the_pointer_and_the_keyboard() {
    let mut bench = Bench::new();
    let mut followed = Vec::new();
    let mut give = |events: &[Event]| {
        page(&mut bench, events, |ui| {
            let link = Span {
                link: Some(7),
                ..Span::new("the rules of it", Ink::ACCENT)
            };
            let words = [Span::new("Read ", Ink::STRONG), link];
            followed.extend(ui.prose(Token::Body, &words, false));
        });
        (bench.named("the rules of it"), followed.len())
    };
    let (link, _) = give(&[]);
    assert_eq!(give(&[over(&link), DOWN, UP]).1, 1);
    assert_eq!(give(&[key(TAB), key(ENTER)]).1, 2);
    assert_eq!(give(&[at(300.0, 280.0), DOWN, UP]).1, 2);
    assert_eq!(followed, [7, 7]);
}

#[test]
fn a_long_text_is_drawn_only_where_it_is_seen_and_can_be_brought_into_view() {
    let mut bench = Bench::new();
    let long: String = (0..400).map(|i| format!("row {i}\n")).collect();
    let mut show = false;
    for _ in 0..2 {
        go(&mut bench, &[], |ctx| {
            ctx.scroll("page", false, |ui| {
                ui.label(&long);
                ui.prose(Token::Body, &[Span::new("the last", Ink::STRONG)], show);
            });
        });
        let last = bench.named("the last").rect;
        assert_eq!((0.0..300.0).contains(&last.y), show, "{last:?}");
        assert!(bench.texts().len() < 8, "only what is in sight");
        show = true;
    }
}

struct Values {
    bench: Bench,
    amount: i32,
    place: f64,
    stop: usize,
    at: usize,
    number: i32,
    rgb: [u8; 3],
    off: bool,
}
impl Values {
    fn new() -> Self {
        let mut values = Self {
            bench: Bench::new(),
            amount: 40,
            place: 10.0,
            stop: 1,
            at: 2,
            number: 1234,
            rgb: [200, 80, 40],
            off: false,
        };
        values.bench.pace = 0.05;
        values.give(&[]);
        values
    }
    fn give(&mut self, events: &[Event]) {
        let Self {
            bench,
            amount,
            place,
            stop,
            at,
            number,
            rgb,
            off,
        } = self;
        page(bench, events, |ui| {
            ui.enabled(!*off, |ui| {
                ui.amount("Volume", amount, 0..=100, 5, |v| format!("{v}%"));
                ui.position("Time", place, 100.0, |v| format!("{v:.1} s"));
                let stops = [(1.0, "Slow"), (2.0, "Fair"), (3.0, "Fast")];
                if let Some(chosen) = ui.stops("Speed", &stops, *stop) {
                    *stop = chosen;
                }
                ui.slider("Place", at, 4);
                ui.number("Width", number, 1..=2000, "px");
                ui.color("Ink", rgb);
            });
        });
    }
    fn on(&self, name: &str, part: f32) -> Event {
        along(&self.bench.named(name), part)
    }
}

#[test]
fn values_follow_a_click_a_drag_and_the_arrows() {
    let mut values = Values::new();
    let end = values.on("Volume", 0.99);
    values.give(&[end, DOWN, UP]);
    assert_eq!(values.amount, 100);
    let start = values.on("Volume", 0.0);
    values.give(&[end, DOWN]);
    values.give(&[start]);
    assert_eq!(values.amount, 0, "while it is held");
    // Only Tab gives one of these the keyboard.
    values.give(&[UP, key(Key::ArrowRight)]);
    assert_eq!(values.amount, 0);
    values.give(&[key(TAB), key(Key::ArrowRight), key(Key::ArrowRight)]);
    assert_eq!(values.amount, 10);
    values.give(&[key(Key::End), key(Key::ArrowLeft)]);
    assert!(values.amount == 95 || values.amount == 100);

    let press = [values.on("Time", 0.99), DOWN, UP];
    values.give(&press);
    assert!((values.place - 100.0).abs() < 1e-6);
    values.give(&[key(TAB), key(TAB), key(Key::ArrowDown)]);
    assert!((values.place - 99.0).abs() < 1e-6);

    let press = [values.on("Speed", 0.99), DOWN, UP];
    values.give(&press);
    assert_eq!(values.stop, 2);
    values.give(&[key(TAB), key(TAB), key(TAB), key(Key::Home)]);
    assert_eq!(values.stop, 0);

    values.at = 2;
    let press = [values.on("Place", 0.01), DOWN, UP];
    values.give(&press);
    values.give(&[key(TAB), key(TAB), key(TAB), key(TAB)]);
    values.give(&[key(Key::ArrowRight)]);
    assert_eq!(values.at, 1);
}

#[test]
fn a_value_that_is_off_does_not_move() {
    let mut values = Values::new();
    values.off = true;
    values.give(&[]);
    for name in ["Volume", "Time", "Speed", "Place", "Width (px)", "Ink"] {
        let press = [values.on(name, 0.9), DOWN, UP, key(Key::ArrowRight)];
        values.give(&press);
    }
    assert_eq!((values.amount, values.stop, values.at), (40, 1, 2));
    assert_eq!(values.number, 1234);
}

#[test]
fn a_number_is_dragged_or_typed_and_stays_within_its_ends() {
    let mut values = Values::new();
    let from = values.on("Width (px)", 0.5);
    let Event::Moved(start) = from else { return };
    values.give(&[from, DOWN]);
    values.give(&[at(start.x + 40.0, start.y)]);
    values.give(&[UP]);
    assert_eq!(values.number, 1274);
    values.give(&[from, DOWN, UP]);
    // All of it is chosen, so typing replaces it.
    values.give(&"77".chars().map(Event::Text).collect::<Vec<_>>());
    assert_eq!(values.number, 77);
    values.give(&[key(Key::ArrowUp)]);
    assert_eq!(values.number, 78);
    values.give(&"9999".chars().map(Event::Text).collect::<Vec<_>>());
    assert_eq!(values.number, 2000);
    values.give(&[key(ENTER)]);
    assert!(values.bench.wrote("2000 px"));
}

#[test]
fn a_colour_is_picked_over_the_page_and_put_away() {
    let mut values = Values::new();
    let press = [values.on("Ink", 0.5), DOWN, UP];
    values.give(&press);
    let square = "Saturation and brightness";
    let press = [values.on(square, 0.999), DOWN, UP];
    values.give(&press);
    assert_ne!(values.rgb, [200, 80, 40]);
    assert_eq!(
        values.rgb.iter().max(),
        Some(&values.rgb[0]),
        "the same hue"
    );
    let green = values.bench.named("Hue").rect;
    let press = [at(green.x + green.width / 3.0, green.y + 5.0), DOWN, UP];
    values.give(&press);
    assert_eq!(values.rgb.iter().max(), Some(&values.rgb[1]));
    values.give(&[key(ESC)]);
    assert!(values.bench.regions().iter().all(|r| r.name != square));
    let before = values.rgb;
    let press = [values.on("Ink", 0.5), DOWN, UP];
    values.give(&press);
    values.give(&[at(395.0, 5.0), DOWN, UP]);
    assert!(values.bench.regions().iter().all(|r| r.name != square));
    assert_eq!(values.rgb, before);
}

#[test]
fn an_open_step_of_a_level_is_asked_for_and_a_shut_one_is_not() {
    let mut bench = Bench::new();
    let mut asked = Vec::new();
    let mut give = |events: &[Event]| {
        page(&mut bench, events, |ui| {
            let step = |open, label| Step { open, label };
            let level = Level {
                label: "LEVEL",
                level: 3,
                done: 5,
                total: 24,
                accessible_name: "Level 3",
                steps: Some([step(true, "Back"), step(false, "Finish it")]),
            };
            let rect = ui.claim(380.0, 40.0);
            asked.extend(ui.level(rect, &level).1);
        });
        (bench.named("Back"), bench.named("Finish it"))
    };
    let (back, on) = give(&[]);
    give(&[over(&on), DOWN, UP]);
    give(&[over(&back), DOWN, UP]);
    assert_eq!(asked, [-1]);
}

#[test]
fn a_chart_says_what_the_pointer_is_on() {
    let mut bench = Bench::new();
    let (low, high) = ([(0.0, 10.0), (10.0, 10.0)], [(0.0, 30.0), (10.0, 30.0)]);
    let mut give = |events: &[Event]| {
        let mut found = None;
        page(&mut bench, events, |ui| {
            let series = |id, samples| Series {
                id,
                samples,
                color: None,
            };
            let all = [series("low", &low[..]), series("high", &high[..])];
            found = Some(ui.chart(
                200.0,
                true,
                &ChartSpec {
                    series: &all,
                    x_label: &|x| format!("day {x:.0}"),
                    caption: None,
                    accessible_name: "Days",
                    compact: false,
                    x_ticks: None,
                },
            ));
        });
        found.expect("it was drawn")
    };
    let room = give(&[]).room;
    // The bands fill from the foot of the plot: 10 of 40, then the rest.
    let foot = room.bottom() - 18.0 - 5.0;
    let on = give(&[at(room.center().x, foot)]);
    assert_eq!((on.series, on.value), (Some(0), Some(10.0)));
    let on = give(&[at(room.center().x, foot - 70.0)]);
    assert_eq!((on.series, on.value), (Some(1), Some(30.0)));
    assert!(on.sample.is_some());
    assert_eq!(give(&[at(395.0, 295.0)]).sample, None);
}

#[test]
fn a_band_of_filters_opens_its_sheet_and_looks_for_what_is_typed() {
    let mut bench = Bench::new();
    let mut state = ShellState::default();
    let facets = [Facet::new("Kind", vec!["All".into(), "Paint".into()])];
    let mut give = |events: &[Event], state: &mut ShellState| {
        let mut told = Vec::new();
        go(&mut bench, events, |ctx| {
            let event = ctx.filter_band(Icon::Search, &facets, state, &Default::default());
            if event != ShellEvent::None {
                told.push(event);
            }
            ctx.body(false, |ui| ui.label("page"));
        });
        (told, bench.regions())
    };
    let find = |regions: &[super::core::Region], name: &str| {
        let found = regions.iter().find(|region| region.name.contains(name));
        found.map(over).unwrap_or(Event::Left)
    };
    let (_, regions) = give(&[], &mut state);
    give(&[find(&regions, "Filters: "), DOWN, UP], &mut state);
    assert!(state.scope_open);
    let (_, regions) = give(&[], &mut state);
    let (told, _) = give(&[find(&regions, "Paint"), DOWN, UP], &mut state);
    assert_eq!(told, [ShellEvent::Facet(0, 1)]);
    assert_eq!((state.pick(0), state.scope_open), (1, true));
    give(&[at(390.0, 290.0), DOWN, UP], &mut state);
    assert!(!state.scope_open);
    let search = Event::Key(Press {
        key: Key::K,
        mods: Mods {
            command: true,
            shift: false,
            alt: false,
        },
        repeat: false,
    });
    give(&[search], &mut state);
    let (told, _) = give(&[Event::Text('o'), Event::Text('x')], &mut state);
    assert!(!told.is_empty() && told.iter().all(|e| *e == ShellEvent::Query));
    assert_eq!((state.query.as_str(), state.focused), ("ox", true));
    give(&[key(ESC)], &mut state);
    assert_eq!((state.query.as_str(), state.focused), ("", false));
}

#[test]
fn a_part_that_takes_the_input_gets_every_key_and_gives_it_back() {
    let mut bench = Bench::new();
    let mut give = |events: &[Event]| {
        let mut all = Vec::new();
        let mut last = Captured::default();
        page(&mut bench, events, |ui| {
            let rect = ui.claim(300.0, 100.0);
            last = ui.capture_input(rect, "Screen");
            all.append(&mut last.events);
            ui.button(100.0, "Beside");
        });
        (last.held, all, bench.named("Screen"), bench.named("Beside"))
    };
    let arrow = |down| {
        Event::Move(KeyMove {
            place: Key::ArrowUp,
            key: Key::ArrowUp,
            down,
            repeat: false,
            shift: false,
            alt: false,
            command: false,
            ctrl: false,
            meta: false,
        })
    };
    let (held, all, screen, beside) = give(&[arrow(true)]);
    assert!(!held && all.is_empty(), "not before it is pressed");
    let (held, ..) = give(&[over(&screen), DOWN, UP]);
    assert!(held);
    let right = Button::Secondary;
    let (held, all, ..) = give(&[
        arrow(true),
        key(Key::ArrowUp),
        Event::Text('a'),
        arrow(false),
        Event::Button(right, true),
        Event::Button(right, false),
    ]);
    assert!(held);
    let button = |down| Taken::Button {
        at: screen.rect.center(),
        button: right,
        down,
    };
    assert_eq!(all.len(), 5, "{all:?}");
    assert!(matches!(&all[0], Taken::Key(key) if key.down));
    assert_eq!(all[1], Taken::Text("a".into()));
    assert_eq!(all[3..], [button(true), button(false)]);
    assert!(!give(&[over(&beside), DOWN, UP]).0);
    assert!(give(&[over(&screen), DOWN, UP]).0);
    assert!(!give(&[key(TAB)]).0);
}

#[test]
fn a_box_is_ticked_and_a_heading_folds_what_is_under_it() {
    let mut bench = Bench::new();
    let (mut on, mut open) = (false, true);
    let mut give = |events: &[Event]| {
        page(&mut bench, events, |ui| {
            ui.checkbox("Loud", &mut on);
            ui.fold("MORE", &mut open, |ui| {
                ui.button(100.0, "Inside");
            });
        });
        let there = bench.regions().iter().any(|r| r.name == "Inside");
        let chosen = bench.named("Loud").chosen;
        (chosen, there, bench.named("Loud"), bench.named("MORE"))
    };
    let (chosen, there, loud, more) = give(&[]);
    assert_eq!((chosen, there), (Some(false), true));
    assert_eq!(give(&[over(&loud), DOWN, UP]).0, Some(true));
    assert!(!give(&[over(&more), DOWN, UP]).1);
    assert!(give(&[over(&more), DOWN, UP]).1);
}

#[test]
fn a_search_leaves_room_for_what_follows_it() {
    let mut bench = Bench::new();
    let mut query = String::new();
    go(&mut bench, &[], |ctx| {
        ctx.action_bar("bar", |ui| {
            ui.search(&mut query, "Find", false);
            ui.space(8.0);
            ui.icon_button(Icon::Plus, "Add another", "");
        });
    });
    let (find, add) = (bench.named("Find").rect, bench.named("Add another").rect);
    assert!(add.right() <= 400.0 - 15.0, "{add:?}");
    assert!(find.right() < add.x && find.width > 150.0, "{find:?}");
}

#[test]
fn a_page_knows_of_a_sheet_over_it_and_can_free_the_keyboard() {
    let mut bench = Bench::new();
    let (mut seen, mut typing, mut open) = (false, false, false);
    let mut words = String::new();
    let mut give = |events: &[Event], open: &mut bool, free: bool| {
        go(&mut bench, events, |ctx| {
            seen = ctx.modal_open();
            if free {
                ctx.release_keyboard();
            }
            typing = ctx.typing();
            ctx.body(false, |ui| {
                ui.enter(crate::app::hosted::Entry::new("Name", 200.0), &mut words);
            });
            ctx.sheet("one", "One", open, |ui| ui.label("on it"));
        });
        (seen, typing, over(&bench.named("Name")))
    };
    let (_, _, name) = give(&[], &mut open, false);
    assert!(give(&[name, DOWN, UP], &mut open, false).1);
    assert!(!give(&[], &mut open, true).1);
    open = true;
    assert!(give(&[], &mut open, false).0);
    open = false;
    assert!(!give(&[], &mut open, false).0);
}

#[test]
fn a_passage_is_cut_with_an_ellipsis_and_measured_before_it_is_drawn() {
    let mut bench = Bench::new();
    let words = "one two three four five six seven eight nine ten";
    page(&mut bench, &[], |ui| {
        let all = Passage::new(words, Token::Body, Ink::STRONG);
        let rect = ui.claim(120.0, 80.0);
        assert!(ui.passage_at(rect, &all.lines(2).centred()));
        assert!(!ui.passage_at(rect, &all));
        let one = ui.text_height(Token::Body, "one", 120.0);
        let more = ui.text_height(Token::Body, words, 120.0);
        assert!(more > 2.5 * one, "{one} {more}");
        let before = ui.bounds();
        ui.passage(&all);
        assert_eq!(ui.bounds().x, before.x);
    });
    assert!(bench.wrote("\u{2026}"));
}

#[test]
fn a_part_floats_in_the_corner_of_what_the_panels_leave() {
    let mut bench = Bench::new();
    go(&mut bench, &[], |ctx| {
        ctx.band("top", crate::app::hosted::Edge::Top, |ui| ui.label("band"));
        ctx.body(false, |ui| ui.label("page"));
        ctx.floating("tools", Place::TopLeft(6.0, 7.0), |ui| {
            ui.button(60.0, "Tool");
        });
    });
    let (band, tool) = (bench.named("band").rect, bench.named("Tool").rect);
    assert!(tool.y >= band.bottom() + 7.0 && tool.x == 6.0, "{tool:?}");
}

#[test]
fn a_document_moved_by_enter_does_not_have_it_typed() {
    let mut bench = Bench::new();
    let (mut text, mut caret) = ("one two".to_owned(), Caret::default());
    let shown = Document {
        id: "d",
        label: "Text",
        points: 14.0,
        wrap: true,
        read_only: false,
    };
    let mut give = |events: &[Event], find: bool| {
        go(&mut bench, events, |ctx| {
            ctx.body(false, |ui| {
                if find && ctx.consume(Shortcut::Plain, Key::F3) {
                    caret.select(4, 7);
                }
                ui.document(shown, &mut text, &mut caret);
            });
        });
        text.clone()
    };
    give(&[], false);
    assert_eq!(give(&[key(Key::F3), key(ENTER)], true), "one two");
    assert_eq!(give(&[Event::Text('x')], false), "one x");
}

/// Letters and keys keep their order, what comes at once stays whole, and
/// neither a paste nor a key the page took is typing.
#[test]
fn typing_comes_in_order() {
    let press = |key, down, command| {
        Event::Move(KeyMove {
            place: key,
            key,
            down,
            repeat: false,
            shift: false,
            alt: false,
            command,
            ctrl: command,
            meta: false,
        })
    };
    let mut seen = Vec::new();
    let events = [
        Event::Text('a'),
        press(Key::Backspace, true, false),
        press(Key::V, true, true),
        press(Key::S, true, true),
        Event::Text('\u{11f}'),
        Event::Text('i'),
        press(Key::Backspace, false, false),
    ];
    Bench::new().frame(&events, |ctx| {
        let _ = ctx.consume(Shortcut::Command, Key::S);
        seen = ctx.typed();
    });
    let seen: Vec<String> = seen
        .iter()
        .map(|typed| match typed {
            Typed::Text(words) => words.clone(),
            Typed::Press(key) => format!("{:?}", key.key),
        })
        .collect();
    assert_eq!(seen, ["a", "Backspace", "\u{11f}i"]);
}

/// A page that scrolls has room to fill, and a table in it scrolls its own
/// rows under a header that stays.
#[test]
fn a_table_in_a_scrolled_page_fills_what_is_seen() {
    use crate::components::table::{Column, SortValue, Table};
    let mut bench = Bench::new();
    let mut left = 0.0;
    for _ in 0..3 {
        bench.frame(&[], |ctx| {
            ctx.scroll_column("page", 400.0, |ui| {
                left = ui.height();
                let table = Table::new("t", vec![Column::new("Name", 100.0)]);
                let key = |row: usize, _| SortValue::from(row as f64);
                ui.table(table, 200, key, |ui, row, _| {
                    ui.label(format!("row {row}"));
                });
            });
        });
    }
    assert!(left > 100.0 && left < 2000.0, "{left}");
    assert!(bench.wrote("row 0") && !bench.wrote("row 199"));
    let bars = bench.regions();
    let bars = bars.iter().filter(|r| r.name == "Vertical scrollbar");
    assert_eq!(bars.count(), 1, "the table's own");
}
