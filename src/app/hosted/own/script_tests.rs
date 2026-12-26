//! Words as assistive technology goes through them: row by row and letter by
//! letter, with the caret and what is chosen.
use super::input::Event;
use super::tests::{at, key, Bench, TAB};
use super::tree::{tree, Known};
#[cfg(feature = "egui")]
use super::tree_tests::both;
use crate::app::hosted::*;
use crate::design::typography::Token;
use crate::surface::Ink;
use accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId, Role, TextPosition, TextSelection, TreeUpdate,
};

fn heard(bench: &Bench) -> TreeUpdate {
    bench.core.with(|s| tree(s, "Page"))
}
fn get(tree: &TreeUpdate, id: NodeId) -> &Node {
    let found = tree.nodes.iter().find(|(own, _)| *own == id);
    &found.expect("a node").1
}
/// The rows of the part with that name.
fn rows<'t>(tree: &'t TreeUpdate, name: &str) -> (NodeId, Vec<(NodeId, &'t Node)>) {
    let named = |(_, node): &&(NodeId, Node)| {
        let own = node.label().or(node.value()) == Some(name);
        own && node.role() != Role::TextRun
    };
    let (id, node) = tree.nodes.iter().find(named).expect("a part");
    let rows = node.children().iter().map(|&row| (row, get(tree, row)));
    let rows = rows.filter(|(_, row)| row.role() == Role::TextRun);
    (*id, rows.collect())
}
fn words(rows: &[(NodeId, &Node)]) -> String {
    rows.iter().filter_map(|(_, row)| row.value()).collect()
}
/// The letters before the anchor and before the caret.
fn chosen(tree: &TreeUpdate, name: &str) -> (usize, usize) {
    let (id, rows) = rows(tree, name);
    let selection = get(tree, id).text_selection().expect("a caret");
    let count = |at: &TextPosition| {
        let row = rows.iter().position(|(id, _)| *id == at.node);
        let row = row.expect("a row of its own");
        let before = rows[..row].iter();
        let before = before.map(|(_, row)| row.character_lengths().len());
        assert!(at.character_index <= rows[row].1.character_lengths().len());
        before.sum::<usize>() + at.character_index
    };
    (count(&selection.anchor), count(&selection.focus))
}
fn choose(bench: &Bench, name: &str, from: (usize, usize), to: (usize, usize)) {
    let tree = heard(bench);
    let (target, rows) = rows(&tree, name);
    let at = |(row, letter): (usize, usize)| TextPosition {
        node: rows[row].0,
        character_index: letter,
    };
    assert!(get(&tree, target).supports_action(Action::SetTextSelection));
    let selection = TextSelection {
        anchor: at(from),
        focus: at(to),
    };
    bench.core.with(|s| {
        s.ask(ActionRequest {
            action: Action::SetTextSelection,
            target,
            data: Some(ActionData::SetTextSelection(selection)),
        });
    });
}
fn bench() -> Bench {
    let bench = Bench::new();
    bench.core.with(|s| s.heard_out = true);
    bench
}

#[cfg(feature = "egui")]
#[test]
fn a_field_reads_letter_by_letter_as_the_desktop_s_does() {
    let mut text = "typed in".to_owned();
    let mut secret = "abc".to_owned();
    let [theirs, ours] = both(|ctx| {
        ctx.body(false, |ui| {
            ui.entry(120.0, &mut text, "Entry", "A hint");
            ui.enter(Entry::new("Secret", 120.0).secret(), &mut secret);
            ui.entry(120.0, &mut String::new(), "Empty", "A hint");
            ui.label("A label");
        });
    });
    for name in ["Entry", "Secret", "Empty", "A label"] {
        let ((_, a), (_, b)) = (rows(&theirs, name), rows(&ours, name));
        assert_eq!((a.len(), b.len()), (1, 1), "{name}");
        let (a, b) = (a[0].1, b[0].1);
        assert_eq!(a.value(), b.value(), "{name}");
        assert_eq!(a.character_lengths(), b.character_lengths(), "{name}");
    }
    let (_, entry) = rows(&ours, "Entry");
    // The desktop's own fields say neither of these.
    assert_eq!(entry[0].1.word_lengths(), [6, 2]);
    let spots = entry[0].1.character_positions().expect("places");
    assert!(spots.len() == 8 && spots.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn it_says_where_the_caret_is_and_puts_it_where_it_is_asked() {
    let mut bench = bench();
    let mut text = "one two".to_owned();
    let mut frame = |bench: &mut Bench, events: &[_]| {
        bench.page(events, false, |ui| {
            ui.entry(120.0, &mut text, "Entry", "");
        });
        text.clone()
    };
    frame(&mut bench, &[]);
    frame(&mut bench, &[key(TAB)]);
    frame(&mut bench, &[key(Key::Home)]);
    frame(&mut bench, &[key(Key::ArrowRight)]);
    assert_eq!(chosen(&heard(&bench), "Entry"), (1, 1));
    choose(&bench, "Entry", (0, 4), (0, 7));
    frame(&mut bench, &[]);
    assert_eq!(chosen(&heard(&bench), "Entry"), (4, 7));
    let target = rows(&heard(&bench), "Entry").0;
    bench.core.with(|s| {
        s.ask(ActionRequest {
            action: Action::ReplaceSelectedText,
            target,
            data: Some(ActionData::Value("six".into())),
        });
    });
    assert_eq!(frame(&mut bench, &[]), "one six");
}

#[test]
fn a_document_is_its_rows_wherever_it_is_scrolled() {
    let mut bench = bench();
    let mut text: String = (0..60).map(|n| format!("line {n}\n")).collect();
    let mut caret = Caret::default();
    let mut frame = |bench: &mut Bench| {
        bench.page(&[], false, |ui| {
            let shown = Document::new("document", "Text", 14.0);
            ui.document(shown, &mut text, &mut caret);
        });
        (text.clone(), caret.at)
    };
    frame(&mut bench);
    frame(&mut bench);
    let tree = heard(&bench);
    let (_, all) = rows(&tree, "Text");
    assert_eq!(all.len(), 61);
    assert_eq!(words(&all), frame(&mut bench).0);
    let top = |row: usize, bench: &Bench| {
        let tree = heard(bench);
        let (id, rows) = rows(&tree, "Text");
        let corner = get(&tree, id).transform().expect("its corner");
        rows[row].1.bounds().expect("a place").y0 + corner.as_coeffs()[5]
    };
    let first = top(0, &bench);
    choose(&bench, "Text", (40, 0), (41, 2));
    let (_, at) = frame(&mut bench);
    frame(&mut bench);
    assert_eq!(chosen(&heard(&bench), "Text"), (310, 320));
    assert_eq!(at, 320);
    // It came into sight, and what is above went up.
    let size = f64::from(bench.size.1);
    assert!(top(0, &bench) < first && (0.0..size).contains(&top(41, &bench)));
}

#[test]
fn of_a_very_long_document_only_what_is_in_sight_is_told() {
    let mut bench = bench();
    let mut text: String = (0..40_000).map(|n| format!("line {n}\n")).collect();
    let mut caret = Caret::default();
    for _ in 0..2 {
        bench.page(&[], false, |ui| {
            let shown = Document::new("document", "Text", 14.0);
            ui.document(shown, &mut text, &mut caret);
        });
    }
    let tree = heard(&bench);
    let (_, all) = rows(&tree, "Text");
    assert!((5..200).contains(&all.len()), "{}", all.len());
    assert_eq!(all[0].1.value(), Some("line 0\n"));
}

#[test]
fn words_on_a_page_are_chosen_and_copied() {
    let mut bench = bench();
    let spans = [Span::new("one two\nthree", Ink::STRONG)];
    let frame = |bench: &mut Bench| {
        bench.page(&[], false, |ui| {
            ui.prose(Token::Body, &spans, false);
        });
    };
    frame(&mut bench);
    choose(&bench, "one two\nthree", (0, 4), (1, 2));
    frame(&mut bench);
    frame(&mut bench);
    let tree = heard(&bench);
    assert_eq!(words(&rows(&tree, "one two\nthree").1), "one two\nthree");
    assert_eq!(chosen(&tree, "one two\nthree"), (4, 10));
}

/// Told once, a page that stays as it was has no news, one that is scrolled
/// has only the rows that had not been laid out, and one that is typed in has
/// that row.
#[test]
fn only_what_changed_is_told() {
    let mut bench = bench();
    let mut text: String = (0..200).map(|n| format!("line {n}\n")).collect();
    let mut caret = Caret::default();
    let mut frame = |bench: &mut Bench, events: &[_]| {
        for events in [events, &[], &[]] {
            bench.page(events, false, |ui| {
                ui.label("A label");
                let shown = Document::new("document", "Text", 14.0);
                ui.document(shown, &mut text, &mut caret);
            });
        }
    };
    let mut known = Known::default();
    let mut news = |bench: &Bench| {
        let news = bench.core.with(|s| known.news(s, "Page"));
        let rows = |(_, node): &&(NodeId, Node)| node.role() == Role::TextRun;
        let rows = news.nodes.iter().filter(rows).count();
        (rows, news.nodes.len() - rows)
    };
    frame(&mut bench, &[]);
    let (rows, others) = news(&bench);
    assert!(rows == 202 && others > 3, "{rows} {others}");
    frame(&mut bench, &[]);
    assert_eq!(news(&bench), (0, 0));
    let over = at(200.0, 200.0);
    frame(&mut bench, &[over, Event::Wheel(0.0, -200.0)]);
    let (rows, others) = news(&bench);
    assert!((1..20).contains(&rows) && others > 0, "{rows} {others}");
    frame(&mut bench, &[over, Event::Wheel(0.0, 100.0)]);
    let (rows, others) = news(&bench);
    assert!(rows == 0 && others > 0, "{rows} {others}");
    frame(&mut bench, &[key(TAB)]);
    news(&bench);
    frame(&mut bench, &[key(Key::Delete)]);
    let (rows, others) = news(&bench);
    assert!(rows == 1 && others > 0, "{rows} {others}");
    // To one who begins to listen, all of it is new.
    let mut first = Known::default();
    let all = bench.core.with(|s| first.news(s, "Page")).nodes.len();
    assert!(all > 200);
}

#[test]
fn a_label_that_wraps_is_read_row_by_row() {
    let words = "Many words on the first row and then a few more";
    let mut bench = bench();
    for _ in 0..2 {
        bench.page(&[], false, |ui| {
            ui.region(200.0, 200.0, |ui| ui.centered(|ui| ui.label(words)));
        });
    }
    let tree = heard(&bench);
    let (id, all) = rows(&tree, words);
    assert!(all.len() > 1);
    assert_eq!(self::words(&all), words);
    // It is read, and nothing of it is chosen.
    assert!(!get(&tree, id).supports_action(Action::SetTextSelection));
    let wide = get(&tree, id).bounds().expect("a place").width();
    let mut below = 0.0;
    for (_, row) in &all {
        let place = row.bounds().expect("a place");
        let spots = row.character_positions().expect("places");
        assert_eq!(spots.len(), row.character_lengths().len());
        // Centred, so as far in at one side as at the other.
        assert!((place.x0 + place.x1 - wide).abs() < 6.0, "{place:?} {wide}");
        assert!(place.y0 >= below);
        below = place.y1 - 1.0;
    }
}
