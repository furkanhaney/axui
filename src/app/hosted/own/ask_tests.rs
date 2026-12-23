//! Every part answers what assistive technology asks of it.
use super::tests::Bench;
use super::tree::tree;
use crate::app::hosted::*;
use crate::components::menu::Item;
use crate::testing::accessibility::wcag_4_1_2_faults;
use accesskit::{Action, ActionData, ActionRequest, Node, NodeId, Role, TreeUpdate};

fn heard(bench: &Bench) -> TreeUpdate {
    bench.core.with(|s| tree(s, "Page"))
}
/// The last part of that name that says it can do this.
fn find(bench: &Bench, name: &str, action: Action) -> NodeId {
    let tree = heard(bench);
    let can =
        |(_, node): &&(NodeId, Node)| node.label() == Some(name) && node.supports_action(action);
    let found = tree.nodes.iter().rev().find(can);
    found
        .unwrap_or_else(|| panic!("no {name:?} that can {action:?}"))
        .0
}
fn ask_data(bench: &Bench, name: &str, action: Action, data: Option<ActionData>) {
    let target = find(bench, name, action);
    let ask = ActionRequest {
        action,
        target,
        data,
    };
    bench.core.with(|s| s.ask(ask));
}
fn ask(bench: &Bench, name: &str, action: Action) {
    ask_data(bench, name, action, None);
}
fn number(bench: &Bench, name: &str, to: f64) {
    let to = Some(ActionData::NumericValue(to));
    ask_data(bench, name, Action::SetValue, to);
}
fn words(bench: &Bench, name: &str, action: Action, words: &str) {
    ask_data(bench, name, action, Some(ActionData::Value(words.into())));
}

#[test]
fn every_control_says_its_name_its_state_and_what_it_can_do() {
    for (page, mut draw) in super::tree_pages::all() {
        let mut bench = Bench::new();
        bench.size = (700.0, 900.0);
        bench.core.with(|s| s.heard_out = true);
        for _ in 0..4 {
            bench.frame(&[], |ctx| draw(ctx));
        }
        let faults = match page {
            "words" => Vec::new(),
            _ => wcag_4_1_2_faults(&heard(&bench)),
        };
        assert_eq!(faults, Vec::<String>::new(), "{page}");
    }
}

#[test]
fn it_presses_what_can_be_pressed_once() {
    let mut bench = Bench::new();
    let (mut presses, mut on, mut board, mut off) = (0, false, 0, 0);
    let names = [("Go", 1), ("Loud", 1), ("Board", 1)];
    for asked in [None].into_iter().chain(names.map(Some)).chain([None]) {
        if let Some((name, _)) = asked {
            ask(&bench, name, Action::Click);
        }
        for _ in 0..2 {
            bench.page(&[], false, |ui| {
                presses += usize::from(ui.button(60.0, "Go"));
                ui.checkbox("Loud", &mut on);
                let rect = ui.claim(40.0, 40.0);
                let click = ui.target(rect, "Board").click;
                board += usize::from(click == Some(rect.center()));
                ui.enabled(false, |ui| off += usize::from(ui.button(60.0, "Shut")));
            });
        }
    }
    assert_eq!((presses, on, board), (1, true, 1));
    // One that is switched off neither offers it nor does it.
    let shut = heard(&bench);
    let named = |(_, node): &&(NodeId, Node)| node.label() == Some("Shut");
    let (target, node) = shut.nodes.iter().find(named).expect("the button");
    assert!(node.is_disabled() && !node.supports_action(Action::Click));
    let ask = ActionRequest {
        action: Action::Click,
        target: *target,
        data: None,
    };
    bench.core.with(|s| s.ask(ask));
    bench.page(&[], false, |ui| {
        ui.enabled(false, |ui| off += usize::from(ui.button(60.0, "Shut")));
    });
    assert_eq!(off, 0);
}

#[test]
fn it_puts_a_number_where_it_is_asked_to() {
    let mut bench = Bench::new();
    let (mut amount, mut count, mut size, mut stop) = (30, 7, 60.0, 0);
    let divider = Divider {
        id: "divider",
        label: "Resize it",
        down: false,
        least: 20.0,
        most: 100.0,
    };
    let mut frame = |bench: &mut Bench| {
        bench.page(&[], false, |ui| {
            ui.amount("Amount", &mut amount, 0..=100, 5, |n| format!("{n} %"));
            ui.number("Number", &mut count, 1..=9, "");
            let rect = ui.claim(100.0, 20.0);
            ui.divider(rect, divider, &mut size);
            if let Some(next) = ui.stops("Stops", &[(5.0, "Slow"), (900.0, "Fast")], stop) {
                stop = next;
            }
        });
        (amount, count, size, stop)
    };
    frame(&mut bench);
    number(&bench, "Amount", 52.0);
    // It rests on its steps.
    assert_eq!(frame(&mut bench).0, 50);
    ask(&bench, "Amount", Action::Increment);
    ask(&bench, "Number", Action::Decrement);
    frame(&mut bench);
    assert_eq!(frame(&mut bench), (55, 6, 60.0, 0));
    number(&bench, "Number", 400.0);
    assert_eq!(frame(&mut bench).1, 9);
    number(&bench, "Resize it", 80.0);
    assert_eq!(frame(&mut bench).2, 80.0);
    ask(&bench, "Stops", Action::Increment);
    assert_eq!(frame(&mut bench).3, 1);
    // A stop is asked for by its value and rests on the nearest.
    number(&bench, "Stops", 200.0);
    assert_eq!(frame(&mut bench).3, 0);
}

#[test]
fn it_puts_words_in_a_field_as_if_they_were_typed() {
    let mut bench = Bench::new();
    bench.core.with(|s| s.heard_out = true);
    let mut text = "old".to_owned();
    let mut frame = |bench: &mut Bench| {
        bench.page(&[], false, |ui| {
            ui.field("Name", &mut text, 6);
        });
        text.clone()
    };
    frame(&mut bench);
    words(&bench, "Name", Action::SetValue, "far too long");
    assert_eq!(frame(&mut bench), "far to");
    words(&bench, "Name", Action::SetValue, "");
    assert_eq!(frame(&mut bench), "");
    words(&bench, "Name", Action::SetValue, "ab");
    frame(&mut bench);
    words(&bench, "Name", Action::ReplaceSelectedText, "c");
    assert_eq!(frame(&mut bench), "abc");
    let tree = heard(&bench);
    let named = |(_, node): &&(NodeId, Node)| node.role() == Role::TextInput;
    let (_, field) = tree.nodes.iter().find(named).expect("the field");
    assert_eq!(field.value(), Some("abc"));
}

#[test]
fn what_gets_the_keyboard_comes_into_sight() {
    let mut bench = Bench::new();
    let frame = |bench: &mut Bench| {
        bench.page(&[], false, |ui| {
            ui.scroll("rows", 60.0, |ui| {
                for row in 0..20 {
                    ui.button(60.0, &format!("Row {row}"));
                }
            });
        });
    };
    frame(&mut bench);
    frame(&mut bench);
    assert_eq!(bench.named("Row 15").rect.height, 0.0);
    ask(&bench, "Row 15", Action::Focus);
    frame(&mut bench);
    frame(&mut bench);
    assert!(bench.named("Row 15").rect.height > 0.0);
    let tree = heard(&bench);
    assert_eq!(tree.focus, find(&bench, "Row 15", Action::Focus));
    ask(&bench, "Row 2", Action::ScrollIntoView);
    frame(&mut bench);
    frame(&mut bench);
    assert!(bench.named("Row 2").rect.height > 0.0);
    // The keyboard stays where it was.
    assert_eq!(heard(&bench).focus, tree.focus);
}

#[test]
fn a_list_opens_closes_and_is_chosen_from() {
    let mut bench = Bench::new();
    let mut chosen = Some(0);
    let mut frame = |bench: &mut Bench| {
        for _ in 0..3 {
            bench.page(&[], false, |ui| {
                chosen = ui
                    .choice("Colour", &["Red", "Blue"], chosen, "None")
                    .or(chosen);
                ui.button(60.0, "Under");
            });
        }
        chosen
    };
    frame(&mut bench);
    ask(&bench, "Colour", Action::Expand);
    frame(&mut bench);
    // The list is over it, so it waits.
    let open = find(&bench, "Blue", Action::Click);
    ask(&bench, "Colour", Action::Collapse);
    frame(&mut bench);
    assert!(!heard(&bench).nodes.iter().any(|(id, _)| *id == open));
    ask(&bench, "Colour", Action::Click);
    frame(&mut bench);
    ask(&bench, "Blue", Action::Click);
    assert_eq!(frame(&mut bench), Some(1));
}

#[test]
fn what_a_sheet_covers_waits() {
    let mut bench = Bench::new();
    let (mut under, mut over) = (0, 0);
    let mut open = true;
    let mut frame = |bench: &mut Bench| {
        bench.frame(&[], |ctx| {
            ctx.body(false, |ui| under += usize::from(ui.button(90.0, "Under")));
            ctx.sheet("sheet", "Sheet", &mut open, |ui| {
                over += usize::from(ui.button(90.0, "Over"));
            });
        });
        (under, over, open)
    };
    frame(&mut bench);
    frame(&mut bench);
    ask(&bench, "Under", Action::Click);
    ask(&bench, "Over", Action::Click);
    ask(&bench, "Close", Action::Click);
    frame(&mut bench);
    frame(&mut bench);
    assert_eq!(frame(&mut bench), (0, 1, false));
}

#[test]
fn a_part_with_a_menu_opens_it() {
    let mut bench = Bench::new();
    let frame = |bench: &mut Bench| {
        let mut picked = None;
        for _ in 0..2 {
            bench.page(&[], false, |ui| {
                let items = [Item::action("bin", "Delete")];
                let rect = ui.claim(60.0, 30.0);
                let touched = ui.piece(Piece::new(1, rect, "File"), &items, |_, _| {});
                picked = picked.take().or(touched.chosen);
            });
        }
        picked
    };
    frame(&mut bench);
    ask(&bench, "File", Action::ShowContextMenu);
    frame(&mut bench);
    let menu = heard(&bench);
    assert!(menu.nodes.iter().any(|(_, node)| node.role() == Role::Menu));
    ask(&bench, "Delete", Action::Click);
    assert_eq!(frame(&mut bench).as_deref(), Some("bin"));
}
