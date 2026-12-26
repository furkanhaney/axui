//! Forms used as a person uses them: typing, choosing words, the clipboard,
//! an input method, and the parts a form has besides fields.
use super::input::{Button, Event, Mods, Press};
use super::list::Shape;
use super::tests::{at, key, over, Bench, DOWN, ENTER, ESC, TAB, UP};
use crate::app::close_guard::{CloseChoice, ClosePrompt};
use crate::app::hosted::{Context, Entry, Input, Key, Notice, Shortcut, Trace, Ui};
use crate::design::icons::Icon;
use crate::surface::*;
use std::time::Duration;

/// Draws until the page is settled, as the window does, giving it `events`
/// first.
fn go(bench: &mut Bench, events: &[Event], mut draw: impl FnMut(&Context<'_>)) {
    bench.frame(events, &mut draw);
    for _ in 0..8 {
        bench.frame(&[], &mut draw);
    }
    assert!(!bench.out.unsettled, "it never settles");
}
fn click(bench: &Bench, name: &str) -> [Event; 3] {
    [over(&bench.named(name)), DOWN, UP]
}
fn ctrl(code: Key) -> Event {
    pressed(code, true, false)
}
fn pressed(code: Key, command: bool, shift: bool) -> Event {
    let mods = Mods {
        command,
        shift,
        alt: false,
    };
    Event::Key(Press {
        key: code,
        mods,
        repeat: false,
    })
}
fn typed(words: &str) -> Vec<Event> {
    words.chars().map(Event::Text).collect()
}

/// A page with two fields and a button, and what it was told.
struct Form {
    bench: Bench,
    name: String,
    notes: String,
    secret: bool,
    lines: Option<usize>,
    changed: usize,
    submitted: usize,
    left: usize,
    typing: bool,
    /// What the page heard before its fields did.
    heard: Vec<Input>,
}
impl Form {
    fn new(name: &str) -> Self {
        let mut form = Self {
            bench: Bench::new(),
            name: name.to_owned(),
            notes: String::new(),
            secret: false,
            lines: None,
            changed: 0,
            submitted: 0,
            left: 0,
            typing: false,
            heard: Vec::new(),
        };
        form.bench.pace = 0.05;
        form.give(&[]);
        form
    }
    fn give(&mut self, events: &[Event]) {
        let Self {
            bench, name, notes, ..
        } = self;
        let (mut changed, mut submitted, mut left) = (0, 0, 0);
        let (mut typing, mut heard) = (false, Vec::new());
        let (secret, lines) = (self.secret, self.lines);
        go(bench, events, |ctx| {
            typing = ctx.typing();
            assert!(!(typing && ctx.control_focused()));
            let page = Rect {
                width: ctx.width(),
                height: ctx.height(),
                ..Rect::default()
            };
            let focused = typing || ctx.control_focused();
            assert_eq!(ctx.focus_within(page), focused);
            assert!(!ctx.focus_within(Rect::default()));
            heard.extend(ctx.input());
            ctx.body(false, |ui| {
                let mut entry = Entry::new("Name", 200.0).hint("Who");
                entry.secret = secret;
                entry.lines = lines;
                let answer = ui.enter(entry, name);
                changed += usize::from(answer.changed);
                submitted += usize::from(answer.submitted);
                left += usize::from(answer.left);
                ui.enter(Entry::new("Notes", 200.0), notes);
                ui.button(100.0, "Save");
            });
        });
        self.changed += changed;
        self.submitted += submitted;
        self.left += left;
        (self.typing, self.heard) = (typing, heard);
    }
    fn click(&mut self, name: &str) {
        let events = click(&self.bench, name);
        self.give(&events);
    }
    /// Where a letter of the first field is, by the words before it.
    fn letter(&mut self, before: &str) -> Event {
        let face = crate::design::typography::Token::Body.into();
        let run = self
            .bench
            .core
            .with(|s| s.text.run(before, face, None, 1.0, true));
        let rect = self.bench.named("Name").rect;
        at(rect.x + 12.0 + run.width + 1.0, rect.center().y)
    }
}

#[test]
fn a_field_takes_what_is_typed_and_says_so() {
    let mut form = Form::new("");
    assert!(form.bench.wrote("Who") && !form.typing);
    form.give(&typed("lost"));
    assert_eq!(form.name, "", "nothing has the keyboard");
    form.click("Name");
    assert!(form.typing && !form.bench.wrote("Who"));
    assert!(form.bench.out.typing.is_some());
    form.give(&typed("Ada"));
    assert_eq!((form.name.as_str(), form.changed), ("Ada", 1));
    form.give(&[key(Key::Backspace), key(Key::Home), Event::Text('M')]);
    assert_eq!(form.name, "MAd");
    form.give(&[key(Key::Delete), key(Key::End), Event::Text('a')]);
    assert_eq!(form.name, "Mda");
    assert_eq!((form.submitted, form.left), (0, 0));
}

#[test]
fn enter_tab_escape_and_a_press_elsewhere_end_the_typing() {
    let mut form = Form::new("");
    form.click("Name");
    form.give(&[Event::Text('a'), key(ENTER)]);
    assert_eq!((form.name.as_str(), form.submitted, form.left), ("a", 1, 1));
    assert!(!form.typing);
    form.click("Name");
    form.give(&[key(ESC)]);
    assert_eq!((form.submitted, form.left, form.typing), (1, 2, false));
    form.click("Name");
    form.give(&[key(TAB)]);
    assert_eq!((form.left, form.typing), (3, true), "the next field has it");
    form.click("Name");
    form.click("Save");
    assert_eq!((form.left, form.typing), (4, false));
}

#[test]
fn what_is_typed_in_one_late_frame_goes_where_the_keyboard_was() {
    let mut form = Form::new("");
    form.click("Name");
    let mut events = typed("ab");
    events.push(key(TAB));
    events.extend(typed("cd"));
    events.extend(click(&form.bench, "Name"));
    events.extend([key(Key::End), Event::Text('e')]);
    form.give(&events);
    assert_eq!((form.name.as_str(), form.notes.as_str()), ("abe", "cd"));
    form.give(&[Event::Text('f'), key(ENTER), Event::Text('g')]);
    assert_eq!(form.name, "abef", "nothing is typed past the end");
    assert!(matches!(form.heard.last(), Some(Input::Character('g'))));
}

#[test]
fn the_pointer_puts_the_caret_and_chooses_words() {
    let mut form = Form::new("one two three");
    let spot = form.letter("one ");
    form.give(&[spot, DOWN, UP, Event::Text('x')]);
    assert_eq!(form.name, "one xtwo three");
    // Longer than a double click takes.
    form.give(&[]);
    let (from, to) = (form.letter("one "), form.letter("one xtwo"));
    form.give(&[from, DOWN]);
    form.give(&[to]);
    form.give(&[UP, Event::Text('2')]);
    assert_eq!(form.name, "one 2 three");
    form.give(&[]);
    let word = form.letter("one 2 th");
    form.give(&[word, DOWN, UP, DOWN, UP, Event::Text('3')]);
    assert_eq!(form.name, "one 2 3");
    form.give(&[]);
    form.give(&[DOWN, UP, DOWN, UP, DOWN, UP, Event::Text('!')]);
    assert_eq!(form.name, "!", "three clicks choose it all");
}

#[test]
fn copy_cut_paste_undo_and_redo() {
    let mut form = Form::new("hello");
    form.click("Name");
    form.give(&[ctrl(Key::A), ctrl(Key::C), key(Key::End), ctrl(Key::V)]);
    assert_eq!(form.name, "hellohello");
    let back = [pressed(Key::ArrowLeft, false, true); 5];
    form.give(&back);
    form.give(&[ctrl(Key::X)]);
    assert_eq!(form.name, "hello");
    form.give(&[ctrl(Key::Z)]);
    assert_eq!(form.name, "hellohello");
    form.give(&[ctrl(Key::Z)]);
    assert_eq!(form.name, "hello");
    form.give(&[pressed(Key::Z, true, true), ctrl(Key::Y)]);
    assert_eq!(form.name, "hello");
    // Copied lines become one.
    form.bench.core.with(|s| s.clipboard.copy("a\nb".into()));
    form.give(&[ctrl(Key::A), ctrl(Key::V)]);
    assert_eq!(form.name, "a b");
}

#[test]
fn only_chosen_words_have_a_ground_and_it_is_the_themes() {
    let mut form = Form::new("mmm mmm");
    form.click("Name");
    let ground = |form: &Form| {
        let soft = super::colors::paint(crate::design::palette::current().accent_soft);
        let items = form.bench.items();
        let mut masks = items.iter().filter_map(|item| match &item.shape {
            Shape::Text(mask, ..) if item.paint == soft => Some(mask.clone()),
            _ => None,
        });
        masks.next()
    };
    form.give(&[key(Key::Home)]);
    assert!(ground(&form).is_none());
    form.give(&[pressed(Key::ArrowRight, false, true); 3]);
    let mask = ground(&form).expect("a ground");
    assert!(mask.own.is_none());
    let row = &mask.cover[..mask.width];
    let end = row.iter().rposition(|&cover| cover > 0);
    assert!(row[0] == 255 && end.is_some_and(|end| (25..50).contains(&end)));
}

#[test]
fn a_secret_is_neither_shown_nor_copied() {
    let mut form = Form::new("");
    form.secret = true;
    form.click("Name");
    form.give(&typed("pass word"));
    assert_eq!(form.name, "pass word");
    assert!(form.bench.wrote(&"\u{2022}".repeat(9)) && !form.bench.wrote("pass"));
    form.give(&[ctrl(Key::A), ctrl(Key::C)]);
    assert_eq!(form.bench.core.with(|s| s.clipboard.paste()), "");
    assert!(form.bench.out.typing.is_some_and(|typing| typing.secret));
    form.give(&[ctrl(Key::X)]);
    assert_eq!(form.name, "");
    assert_eq!(form.bench.core.with(|s| s.clipboard.paste()), "");
}

#[test]
fn several_lines_take_enter_and_the_arrows() {
    let mut form = Form::new("");
    form.lines = Some(2);
    form.click("Name");
    let mut events = typed("one");
    events.push(key(ENTER));
    events.extend(typed("two"));
    form.give(&events);
    assert_eq!((form.name.as_str(), form.submitted), ("one\ntwo", 0));
    form.give(&[key(Key::ArrowUp), Event::Text('!')]);
    assert_eq!(form.name, "one!\ntwo");
    form.give(&[key(TAB)]);
    assert!(form.left == 1 && form.typing);
}

#[test]
fn long_prose_takes_the_wheel_and_short_prose_leaves_it() {
    let moved = |words: &str| {
        let mut bench = Bench::new();
        let mut words = words.to_owned();
        let mut page = |bench: &mut Bench, events: &[Event]| {
            go(bench, events, |ctx| {
                ctx.scroll("page", false, |ui| {
                    ui.enter(Entry::new("Notes", 200.0).lines(3), &mut words);
                    ui.region(100.0, 600.0, |ui| ui.label("End"));
                });
            });
        };
        page(&mut bench, &[]);
        let field = over(&bench.named("Notes"));
        page(&mut bench, &[field, Event::Wheel(0.0, -30.0)]);
        bench
            .core
            .with(|s| s.scrolls.values().any(|s| s.at.1 > 0.0))
    };
    assert!(moved("short"));
    assert!(!moved(&"line\n".repeat(20)));
}

#[test]
fn an_input_methods_words_are_shown_but_not_yet_the_fields() {
    let mut form = Form::new("ab");
    form.click("Name");
    form.give(&[key(Key::End)]);
    form.bench.core.with(|s| s.preedit = "ni".into());
    form.give(&[]);
    assert!(form.bench.wrote("abni"));
    assert_eq!(form.name, "ab");
    form.give(&[key(Key::Backspace)]);
    assert_eq!(form.name, "ab", "the input method has the keys");
    form.bench.core.with(|s| s.preedit.clear());
    form.give(&[Event::Text('\u{4f60}')]);
    assert_eq!(form.name, "ab\u{4f60}");
    assert!(form.bench.wrote("ab\u{4f60}"));
}

#[test]
fn a_page_may_change_the_words_itself() {
    let mut form = Form::new("abcdef");
    form.click("Name");
    form.give(&[key(Key::End)]);
    form.name = "abc".into();
    form.give(&typed("!"));
    assert_eq!(form.name, "abc!");
}

#[test]
fn a_labelled_field_keeps_to_its_limit() {
    let mut bench = Bench::new();
    let mut words = String::new();
    let mut page = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.body(false, |ui| {
                ui.field("Code", &mut words, 4);
            });
        });
        words.clone()
    };
    page(&mut bench, &[]);
    assert!(bench.wrote("Code:"));
    let press = click(&bench, "Code");
    page(&mut bench, &press);
    assert_eq!(page(&mut bench, &typed("\u{e9}bcdef")), "\u{e9}bcd");
}

#[test]
fn a_search_takes_the_keyboard_when_asked_and_its_cross_empties_it() {
    let mut bench = Bench::new();
    let mut query = String::new();
    let mut page = |bench: &mut Bench, events: &[Event], focus: bool| {
        let mut focus = focus;
        let mut changed = 0;
        go(bench, events, |ctx| {
            ctx.action_bar("find", |ui| {
                let answer = ui.search(&mut query, "Find a word", focus);
                changed += usize::from(answer.changed);
            });
            focus = false;
        });
        (query.clone(), changed)
    };
    page(&mut bench, &[], true);
    assert_eq!(page(&mut bench, &typed("sea"), false), ("sea".into(), 1));
    let press = click(&bench, "Clear search");
    assert_eq!(page(&mut bench, &press, false), (String::new(), 1));
    assert_eq!(page(&mut bench, &typed("x"), false).0, "x");
    let mut lone = String::new();
    go(&mut bench, &[], |ctx| {
        ctx.search_bar("bar", &mut lone, "Search the page");
    });
    assert!(bench.wrote("Search the page"));
}

#[test]
fn a_field_on_a_sheet_that_opens_has_the_keyboard_and_gives_it_back() {
    let mut form = Form::new("");
    form.click("Name");
    let mut open = true;
    let mut path = String::new();
    let (mut name, mut notes) = (String::new(), String::new());
    let mut page = |bench: &mut Bench, events: &[Event]| {
        go(bench, events, |ctx| {
            ctx.body(false, |ui| {
                ui.enter(Entry::new("Name", 200.0), &mut name);
                ui.enter(Entry::new("Notes", 200.0), &mut notes);
                ui.button(100.0, "Save");
            });
            ctx.sheet("io", "Import", &mut open, |ui| {
                ui.enter(Entry::new("Path", 200.0).focus(path.is_empty()), &mut path);
            });
        });
        (name.clone(), path.clone(), open)
    };
    page(&mut form.bench, &[]);
    let typed_in = page(&mut form.bench, &typed("a.vcf"));
    assert_eq!(typed_in, (String::new(), "a.vcf".into(), true));
    // Escape ends the typing and closes the sheet at once.
    assert!(!page(&mut form.bench, &[key(ESC)]).2);
    assert_eq!(page(&mut form.bench, &typed("n")).0, "n");
}

// ---- What a form has besides fields ----

fn picks(bench: &mut Bench, events: &[Event], count: usize, chosen: &mut Option<usize>) {
    let names: Vec<String> = (0..count).map(|i| format!("Choice {i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    go(bench, events, |ctx| {
        ctx.body(false, |ui| {
            if let Some(i) = ui.choice("Size", &names, *chosen, "None yet") {
                *chosen = Some(i);
            }
            ui.button(100.0, "Under it");
        });
    });
}

#[test]
fn a_choice_opens_a_list_and_closes_once_one_is_chosen() {
    let mut bench = Bench::new();
    let mut chosen = None;
    picks(&mut bench, &[], 3, &mut chosen);
    assert!(bench.wrote("None yet") && !bench.wrote("Choice 1"));
    let open = click(&bench, "Size");
    picks(&mut bench, &open, 3, &mut chosen);
    let pick = click(&bench, "Choice 1");
    picks(&mut bench, &pick, 3, &mut chosen);
    assert!(chosen == Some(1) && !bench.wrote("Choice 2"));
    // By the keyboard: it opens, and the arrows walk it.
    let walk = [key(TAB), key(ENTER)];
    picks(&mut bench, &walk, 3, &mut chosen);
    assert!(bench.wrote("Choice 2"));
    let down = [
        key(Key::ArrowDown),
        key(Key::ArrowDown),
        key(Key::ArrowDown),
    ];
    picks(&mut bench, &down, 3, &mut chosen);
    picks(&mut bench, &[key(ENTER)], 3, &mut chosen);
    assert_eq!(chosen, Some(2));
    picks(&mut bench, &open, 3, &mut chosen);
    picks(&mut bench, &[key(ESC)], 3, &mut chosen);
    assert!(chosen == Some(2) && !bench.wrote("Choice 1"));
    picks(&mut bench, &open, 3, &mut chosen);
    picks(&mut bench, &[at(390.0, 290.0), DOWN, UP], 3, &mut chosen);
    assert!(chosen == Some(2) && !bench.wrote("Choice 1"));
}

#[test]
fn a_long_choice_is_searched() {
    let mut bench = Bench::new();
    let mut chosen = Some(0);
    picks(&mut bench, &[], 30, &mut chosen);
    let open = click(&bench, "Size");
    picks(&mut bench, &open, 30, &mut chosen);
    let find = click(&bench, "Filter choices");
    picks(&mut bench, &find, 30, &mut chosen);
    picks(&mut bench, &typed("27"), 30, &mut chosen);
    assert!(!bench.wrote("Choice 1"));
    let pick = click(&bench, "Choice 27");
    picks(&mut bench, &pick, 30, &mut chosen);
    assert_eq!(chosen, Some(27));
}

#[test]
fn switches_links_and_lines_answer_a_press() {
    let mut bench = Bench::new();
    let mut on = [false; 3];
    let mut picked = 0;
    let mut page = |bench: &mut Bench, events: &[Event]| {
        let mut links = Vec::new();
        for i in 0..6 {
            bench.frame(if i == 0 { events } else { &[] }, |ctx| {
                ctx.scroll("page", false, |ui| {
                    ui.switch("Grid", "Shows it", &mut on[0]);
                    on[1] ^= ui.switch_line("Sound", Some("In every game"), on[1]);
                    on[2] ^= ui.setting("Backups", "Kept a week", None, on[2]);
                    ui.link("Rasat", "https://example.com");
                    let sizes = [("Small", picked == 0), ("Large", picked == 1)];
                    if let Some(i) = ui.choice_line("size", "Text", None, &sizes) {
                        picked = i;
                    }
                });
            });
            links.extend(std::mem::take(&mut bench.out.links));
        }
        (on, picked, links)
    };
    page(&mut bench, &[]);
    for name in ["Grid", "Sound", "Backups", "Large"] {
        let press = click(&bench, name);
        page(&mut bench, &press);
    }
    let press = click(&bench, "Rasat");
    let (on, picked, links) = page(&mut bench, &press);
    assert_eq!((on, picked), ([true; 3], 1));
    assert_eq!(links, ["https://example.com"], "once");
}

#[test]
fn copied_text_can_be_pasted() {
    let mut form = Form::new("");
    form.bench
        .page(&[], false, |ui| ui.copy_text("U+0041".to_owned()));
    form.give(&[]);
    form.click("Name");
    form.give(&[ctrl(Key::V)]);
    assert_eq!(form.name, "U+0041");
}

#[test]
fn a_grids_cells_stand_in_columns() {
    let mut bench = Bench::new();
    go(&mut bench, &[], |ctx| {
        ctx.body(false, |ui: &mut Ui<'_>| {
            ui.striped_grid("facts", 2, (10.0, 4.0), |ui| {
                for (name, value) in [("A", "one"), ("A long name", "two"), ("B", "three")] {
                    ui.label(name);
                    ui.label(value);
                    ui.next_row();
                }
            });
            ui.label("After");
        });
    });
    let place = |name: &str| bench.named(name).rect;
    assert_eq!(place("one").x, place("two").x);
    assert_eq!(place("two").x, place("three").x);
    assert_eq!(place("two").x, place("A long name").right() + 10.0);
    assert_eq!(place("A").y, place("one").y);
    let step = place("two").y - place("one").y;
    assert_eq!(place("three").y - place("two").y, step);
    let after = place("After").y - place("three").bottom();
    assert!(after < 6.0, "no empty row is left at the end: {after}");
    let fills = |item: &super::list::Item| matches!(&item.shape, Shape::Fill(r) if r.bottom - r.top == step);
    assert_eq!(bench.items().iter().filter(|item| fills(item)).count(), 1);
}

#[test]
fn a_notice_is_sent_away_and_the_page_goes_on_under_it() {
    let mut bench = Bench::new();
    let mut presses = 0;
    let mut page = |bench: &mut Bench, events: &[Event], left: Option<Duration>| {
        let mut away = false;
        go(bench, events, |ctx| {
            ctx.body(false, |ui| {
                presses += usize::from(ui.button(100.0, "Go on"));
            });
            away |= ctx.notice(&Notice {
                id: "saved",
                message: "It is saved",
                error: None,
                dismiss: "Dismiss",
                remaining: left,
            });
        });
        (away, presses)
    };
    page(&mut bench, &[], None);
    let on = click(&bench, "Go on");
    assert_eq!(page(&mut bench, &on, None), (false, 1));
    let away = click(&bench, "Dismiss");
    assert_eq!(page(&mut bench, &away, None), (true, 1));
    page(&mut bench, &[], Some(Duration::ZERO));
    assert!(!bench.wrote("It is saved"));
}

#[test]
fn a_window_asks_before_it_closes() {
    let mut bench = Bench::new();
    let prompt = ClosePrompt::new("Close it?")
        .detail("It is not saved")
        .choice(CloseChoice::Save, "Save")
        .choice(CloseChoice::Cancel, "Stay")
        .primary(CloseChoice::Save);
    let ask = |bench: &mut Bench, events: &[Event]| {
        let mut chosen = None;
        go(bench, events, |ctx| {
            ctx.body(false, |ui| ui.label("Page"));
            chosen = chosen.or(ctx.close_question(&prompt));
        });
        chosen
    };
    assert_eq!(ask(&mut bench, &[]), None);
    assert!(bench.wrote("It is not saved"));
    let press = click(&bench, "Stay");
    assert_eq!(ask(&mut bench, &press), Some(CloseChoice::Cancel));
}

#[test]
fn the_trail_has_all_the_pointer_did() {
    let mut bench = Bench::new();
    let events = [
        at(10.0, 10.0),
        Event::Button(Button::Secondary, true),
        at(20.0, 10.0),
        Event::Left,
    ];
    let mut trail = Vec::new();
    let mut began = None;
    bench.page(&[], false, |ui| {
        ui.stroke_target(ui.room(), "Drawing");
    });
    bench.page(&events, false, |ui| {
        trail = ui.trail();
        began = ui.stroke_target(ui.room(), "Drawing").pressed;
    });
    let (from, to) = (Point::new(10.0, 10.0), Point::new(20.0, 10.0));
    assert!(began.is_some_and(|press| press.at == from && press.other));
    let all = [
        Trace::Moved(from),
        Trace::Pressed(from, Button::Secondary),
        Trace::Moved(to),
        Trace::Gone,
    ];
    assert_eq!(trail, all);
}

#[test]
fn a_shortcut_is_the_pages_even_while_typing() {
    let mut form = Form::new("");
    form.click("Name");
    let Form { bench, name, .. } = &mut form;
    let mut found = 0;
    go(bench, &[ctrl(Key::F), Event::Text('a')], |ctx| {
        found += usize::from(ctx.consume(Shortcut::Command, Key::F));
        ctx.body(false, |ui| {
            ui.enter(Entry::new("Name", 200.0), name);
            ui.icon_button(Icon::Close, "Close it", "Close it");
        });
    });
    assert_eq!((found, name.as_str()), (1, "a"));
}

/// Neither the words of a secret nor a history of them stay in its field,
/// masked or shown, while the caret does.
#[test]
fn a_secret_leaves_no_copy_between_frames() {
    for (secret, revealed) in [(true, false), (false, true), (false, false)] {
        let private = secret || revealed;
        let (mut bench, mut words) = (Bench::new(), String::new());
        let mut give = |events: &[Event]| {
            go(&mut bench, events, |ctx| {
                ctx.body(false, |ui| {
                    let mut entry = Entry::new("Key", 200.0).focus(words.is_empty());
                    (entry.secret, entry.revealed) = (secret, revealed);
                    ui.enter(entry, &mut words);
                });
            });
            let kept = bench.core.with(|s| {
                let kept = s.fields.values().map(|field| field.text().to_owned());
                kept.collect::<String>()
            });
            (words.clone(), kept, bench.wrote("hunt"))
        };
        give(&[]);
        give(&typed("hut"));
        give(&[key(Key::ArrowLeft)]);
        let (words, kept, wrote) = give(&typed("n"));
        assert_eq!(words, "hunt");
        assert_eq!((kept.is_empty(), wrote), (private, !private));
        let (undone, ..) = give(&[ctrl(Key::Z)]);
        assert_eq!(undone, if private { "hunt" } else { "hut" });
    }
}

/// A field that always asks for the keyboard still lets Tab leave it.
#[test]
fn tab_leaves_a_field_that_asks_for_the_keyboard() {
    let (mut bench, mut words) = (Bench::new(), String::new());
    let mut give = |events: &[Event]| {
        let mut held = false;
        bench.frame(events, |ctx| {
            ctx.body(false, |ui| {
                ui.enter(Entry::new("Key", 200.0).focus(true), &mut words);
                ui.button(100.0, "Beside");
            });
            held = ctx.typing();
        });
        held
    };
    give(&[]);
    assert!(give(&[]));
    assert!(!give(&[key(Key::Tab)]));
}

#[test]
fn prose_that_types_tabs_keeps_the_keyboard() {
    let mut bench = Bench::new();
    let mut words = String::from("a");
    let mut page = |bench: &mut Bench, events: &[Event]| {
        bench.page(events, false, |ui| {
            ui.enter(Entry::new("Words", 200.0).lines_with_tabs(3), &mut words);
        });
    };
    page(&mut bench, &[]);
    let field = over(&bench.named("Words"));
    page(&mut bench, &[field, DOWN, UP]);
    page(&mut bench, &[key(Key::End)]);
    page(&mut bench, &[key(TAB)]);
    page(&mut bench, &[Event::Text('b')]);
    assert_eq!(words, "a\tb");
}
