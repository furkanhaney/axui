//! A whole text typed in as a person does, and what a page asks of its window
//! besides.
use super::input::{Event, Mods, Press};
use super::list::Shape;
use super::tests::{at, key, over, Bench, DOWN, TAB, UP};
use crate::app::hosted::{Caret, Context, Document, Key, Shortcut, Thing};
use crate::design::icons::Icon;
use crate::design::typography::Token;

fn go(bench: &mut Bench, events: &[Event], mut draw: impl FnMut(&Context<'_>)) {
    bench.frame(events, &mut draw);
    for _ in 0..8 {
        bench.frame(&[], &mut draw);
    }
    assert!(!bench.out.unsettled, "it never settles");
}

struct Page {
    bench: Bench,
    text: String,
    caret: Caret,
    wrap: bool,
    changes: usize,
}
impl Page {
    fn new(text: &str) -> Self {
        let mut page = Self {
            bench: Bench::new(),
            text: text.to_owned(),
            caret: Caret::default(),
            wrap: true,
            changes: 0,
        };
        page.bench.pace = 0.05;
        page.give(&[]);
        page
    }
    fn give(&mut self, events: &[Event]) {
        let Self {
            bench,
            text,
            caret,
            changes,
            ..
        } = self;
        let shown = Document {
            id: "one",
            label: "Text",
            points: 14.0,
            wrap: self.wrap,
            read_only: false,
        };
        go(bench, events, |ctx| {
            ctx.body(false, |ui| {
                *changes += usize::from(ui.document(shown, text, caret));
            });
        });
    }
    fn click(&mut self) {
        let events = [over(&self.bench.named("Text")), DOWN, UP];
        self.give(&events);
    }
    fn top(&self) -> f32 {
        let mut bars = self.bench.regions().into_iter();
        let bar = bars.find(|r| r.name == "Vertical scrollbar");
        let bar = bar.expect("it scrolls");
        let items = self.bench.items();
        let thumb = items.iter().rev().find_map(|item| match item.shape {
            Shape::Fill(at) if at.left >= bar.rect.x => Some(at.top),
            _ => None,
        });
        thumb.expect("it has a thumb") - bar.rect.y
    }
}
fn held(code: Key, command: bool, shift: bool) -> Event {
    Event::Key(Press {
        key: code,
        mods: Mods {
            command,
            shift,
            alt: false,
        },
        repeat: false,
    })
}

#[test]
fn a_document_types_a_tab_and_says_where_its_caret_is() {
    let mut page = Page::new("\u{e9}a\nb");
    page.click();
    assert_eq!(page.caret.selection(), (4, 4), "past the end of the words");
    page.give(&[held(Key::Home, true, false), key(TAB), Event::Text('x')]);
    assert_eq!((page.text.as_str(), page.changes), ("\tx\u{e9}a\nb", 1));
    assert_eq!(page.caret.at, 2);
    page.give(&[held(Key::ArrowDown, false, true)]);
    assert_eq!(page.caret.selection(), (2, 6));
    page.give(&[key(Key::Escape), Event::Text('y')]);
    assert_eq!(page.changes, 1, "it let the keyboard go");
}

#[test]
fn a_page_selects_in_a_document_and_brings_it_into_sight() {
    let lines: String = (0..400).map(|i| format!("line {i}\n")).collect();
    let mut page = Page::new(&lines);
    assert_eq!(page.top(), 0.0);
    let from = lines.find("line 300").unwrap_or(0);
    page.caret.select(from, from + 8);
    page.give(&[]);
    assert_eq!(page.caret.selection(), (from, from + 8));
    assert!(page.top() > 50.0);
    page.give(&[Event::Text('!')]);
    assert!(page.text.contains("line 299\n!\nline 301"));
    let kept = page.top();
    page.give(&[key(Key::Enter)]);
    assert!(
        (page.top() - kept).abs() < 1.0,
        "an edit leaves it in place"
    );
}

#[test]
fn a_document_scrolls_both_ways_and_keeps_what_the_page_replaced() {
    let long = "word ".repeat(200) + &"\nline".repeat(100);
    let mut page = Page::new(&long);
    page.wrap = false;
    page.give(&[]);
    page.bench.named("Horizontal scrollbar");
    let middle = over(&page.bench.named("Text"));
    page.give(&[middle, Event::Wheel(-300.0, -300.0)]);
    let moved = page.top();
    assert!(moved > 0.0);
    page.give(&[Event::Wheel(0.0, 5000.0)]);
    assert_eq!(page.top(), 0.0);
    page.click();
    page.text = "new".into();
    page.give(&[]);
    page.give(&[held(Key::Z, true, false)]);
    assert_eq!(page.text, long);
}

#[test]
fn things_in_the_sidebar_are_set_in_and_it_can_be_hidden() {
    let mut bench = Bench::new();
    let file = std::env::temp_dir().join(format!("axui-own-things-{}", std::process::id()));
    let things = [
        Thing {
            label: "Disk",
            icon: Icon::Folder,
            depth: 0,
        },
        Thing {
            label: "Part",
            icon: Icon::Folder,
            depth: 2,
        },
    ];
    let mut clicked = None;
    let mut draw = |bench: &mut Bench, events: &[Event], count: usize| {
        go(bench, events, |ctx| {
            ctx.sidebar_file(&file);
            let chosen = ctx.sidebar_things("things", Some(0), &things[..count], "Nothing yet");
            clicked = clicked.or(chosen);
        });
        clicked.take()
    };
    draw(&mut bench, &[], 0);
    assert!(bench.wrote("Nothing yet"));
    draw(&mut bench, &[], 2);
    let left = |bench: &Bench, words: &str| {
        let texts = bench.texts();
        let text = texts.iter().find(|(text, ..)| text == words);
        text.expect("it is written").2.left
    };
    let set_in = left(&bench, "Part") - left(&bench, "Disk");
    assert_eq!(set_in, 26, "36 points instead of the usual 10");
    let press = [over(&bench.named("Part")), DOWN, UP];
    assert_eq!(draw(&mut bench, &press, 2), Some(1));
    let mut shown = Vec::new();
    for _ in 0..2 {
        bench.frame(&[], |ctx| {
            ctx.sidebar_file(&file);
            shown.push(ctx.toggle_sidebar("things"));
        });
    }
    assert_eq!(shown, [false, true]);
    let _ = std::fs::remove_file(file);
}

#[test]
fn a_page_hears_what_is_held_and_the_wheel_and_asks_for_a_size() {
    let mut bench = Bench::new();
    let mods = Mods {
        command: true,
        shift: false,
        alt: true,
    };
    bench.core.with(|s| s.mods = mods);
    let press = Event::Key(Press {
        key: Key::S,
        mods,
        repeat: false,
    });
    bench.frame(&[at(50.0, 50.0), Event::Wheel(0.0, -40.0), press], |ctx| {
        let held = ctx.held();
        assert!(held.command && held.alt && !held.shift);
        assert_eq!(ctx.wheel(), -40.0);
        assert!(!ctx.consume(Shortcut::CommandShift, Key::S));
        assert!(ctx.consume(Shortcut::CommandAlt, Key::S));
        ctx.set_window_size(300.0, 200.0);
        assert!(!ctx.fullscreen() && ctx.now() > 0.0);
    });
    assert_eq!(bench.out.size, Some((300.0, 200.0)));
}

#[test]
fn a_page_knows_its_height_whether_it_was_touched_and_the_pointer_held() {
    let mut bench = Bench::new();
    let (mut seen, height) = (Vec::new(), bench.size.1);
    for events in [&[][..], &[at(50.0, 50.0)], &[DOWN], &[], &[UP], &[]] {
        bench.frame(events, |ctx| {
            assert_eq!(ctx.height(), height);
            seen.push((ctx.touched(), ctx.pointer_down()));
        });
    }
    let [still, moved, down, held, up, rest] = seen[..] else {
        panic!("a frame each: {seen:?}");
    };
    assert_eq!((still, moved), ((false, false), (true, false)));
    assert_eq!((down, held), ((true, true), (false, true)));
    assert_eq!((up, rest), ((true, false), (false, false)));
}

#[test]
fn words_show_in_a_face_that_was_added_and_only_there() {
    let mut bench = Bench::new();
    let fonts = crate::text::controls::bundled_fonts();
    let mono = fonts[4].clone();
    go(&mut bench, &[], |ctx| {
        assert!(!ctx.add_face("junk", vec![1, 2, 3]));
        assert!(ctx.add_face("mono", mono.clone()));
        ctx.body(false, |ui| {
            ui.text_in_face("mono", Token::Body, "iiii");
            ui.text_in_face("other", Token::Body, "unseen");
            ui.written_in(Token::Body, "ii\u{69}i ");
        });
    });
    assert!(!bench.wrote("unseen"));
    let texts = bench.texts();
    let wide = |i: usize| texts[i].2.right - texts[i].2.left;
    assert!(wide(0) > wide(1) * 3 / 2, "letters of one width");
}
