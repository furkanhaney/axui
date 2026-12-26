//! What opens over the page keeps the keyboard until it is put away, and gives
//! it back then, on both backends.
use super::tests::on_each;
use super::{Bench, Kind, Mouse, Page, Part};
use crate::app::hosted::{Entry, Key, Shortcut, Thing, Touched, Ui};
use crate::components::menu::{Item, MenuRow};
use crate::design::icons::Icon;

const PLAIN: Shortcut = Shortcut::Plain;
const NAMES: [&str; 3] = ["Red", "Green", "Blue"];

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Choice,
    /// A setting whose options do not fit beside each other.
    Line,
    Menu,
    MenuAt,
    Box,
    Colour,
}
const ALL: [What; 6] = [
    What::Choice,
    What::Line,
    What::Menu,
    What::MenuAt,
    What::Box,
    What::Colour,
];

struct State {
    what: What,
    chosen: usize,
    rgb: [u8; 3],
    in_sheet: bool,
    sheet: bool,
}

impl What {
    fn draw(self, ui: &mut Ui<'_>, chosen: &mut usize, rgb: &mut [u8; 3]) {
        let rows = [
            Item::Row(MenuRow::new("0", NAMES[0])),
            Item::Row(MenuRow::new("1", NAMES[1])),
            Item::Row(MenuRow::new("2", NAMES[2])),
        ];
        let row = |id: Option<String>| id.and_then(|id| id.parse().ok());
        let picked: Option<usize> = match self {
            What::Choice => ui.choice("Opener", &NAMES, Some(*chosen), "None"),
            What::Line => {
                let long = "with quite a long name of its own";
                let names = NAMES.map(|name| format!("{name} {long}"));
                let options = names.iter().enumerate();
                let options: Vec<_> = options
                    .map(|(i, name)| (name.as_str(), i == *chosen))
                    .collect();
                ui.choice_line("line", "Opener", None, &options)
            }
            What::Menu => row(ui.menu("menu", &rows, |ui| ui.button(120.0, "Opener"))),
            What::MenuAt => {
                let pressed = ui.button(120.0, "Opener");
                let at = pressed.then(|| crate::surface::Point::new(200.0, 200.0));
                row(ui.menu_at("menu", at, &rows).chosen)
            }
            What::Box => {
                let mut picked = None;
                ui.drop_down(
                    "box",
                    200.0,
                    |ui| ui.button(120.0, "Opener"),
                    |ui| {
                        for (i, name) in NAMES.iter().enumerate() {
                            if ui.button(150.0, name) {
                                picked = Some(i);
                            }
                        }
                        picked.is_some()
                    },
                );
                picked
            }
            What::Colour => {
                ui.color("Opener", rgb);
                None
            }
        };
        *chosen = picked.unwrap_or(*chosen);
    }
}

fn each(in_sheet: bool, check: impl Fn(What, &mut Bench<Page<State>>)) {
    on_each(|setup| {
        for what in ALL {
            let state = State {
                what,
                chosen: 0,
                rgb: [10, 20, 30],
                in_sheet,
                sheet: in_sheet,
            };
            let mut bench = setup().size(700.0, 600.0).page(state, |state, ctx| {
                let State {
                    what,
                    chosen,
                    rgb,
                    in_sheet,
                    sheet,
                } = state;
                let mut draw = |ui: &mut Ui<'_>| {
                    ui.button(80.0, "Before");
                    what.draw(ui, chosen, rgb);
                    ui.button(80.0, "After");
                };
                if *in_sheet {
                    ctx.body(false, |ui| _ = ui.button(80.0, "Page"));
                    ctx.sheet("sheet", "Sheet", sheet, draw);
                } else {
                    ctx.body(false, |ui| draw(ui));
                }
            });
            for _ in 0..3 {
                bench.settle();
            }
            check(what, &mut bench);
        }
    });
}

fn on(bench: &Bench<Page<State>>) -> String {
    let focused = bench.focused();
    focused.map_or_else(|| "nothing".to_owned(), |part| part.name.clone())
}
/// Whether the last of what opens is there.
fn is_open(what: What, bench: &Bench<Page<State>>) -> bool {
    let last = if what == What::Colour { "Red" } else { "Blue" };
    let mut parts = bench.parts().iter();
    parts.any(|part| part.name.starts_with(last))
}
fn open(what: What, bench: &mut Bench<Page<State>>) {
    // The line around it may be called the same.
    let opener = |p: &&Part| p.name == "Opener" && p.kind != Kind::Other;
    let opener = bench.parts().iter().find(opener).expect("it").clone();
    bench.focus_part(&opener);
    bench.key(PLAIN, Key::Enter);
    assert!(is_open(what, bench), "{what:?}");
}

#[test]
fn tab_stays_in_what_is_open_and_escape_gives_the_keyboard_back() {
    each(false, |what, bench| {
        open(what, bench);
        for held in [Shortcut::Plain, Shortcut::Shift] {
            let mut met = Vec::new();
            for _ in 0..12 {
                bench.key(held.clone(), Key::Tab);
                met.push(on(bench));
            }
            let out =
                |name: &String| ["Before", "Opener", "After", "nothing"].contains(&name.as_str());
            assert!(!met.iter().any(out), "{what:?}: {met:?}");
            assert!(is_open(what, bench));
            if what != What::Colour {
                let all = NAMES.iter().all(|n| met.iter().any(|m| m.starts_with(n)));
                assert!(all, "{what:?}: {met:?}");
            }
        }
        bench.key(PLAIN, Key::Escape);
        assert!(!is_open(what, bench), "{what:?}");
        assert_eq!(on(bench), "Opener", "{what:?}");
        // And Tab goes on from there.
        bench.key(PLAIN, Key::Tab);
        assert_eq!(on(bench), "After", "{what:?}");
    });
}

#[test]
fn choosing_gives_the_keyboard_back() {
    each(false, |what, bench| {
        if what == What::Colour {
            return;
        }
        open(what, bench);
        while !on(bench).starts_with("Green") {
            bench.key(PLAIN, Key::Tab);
        }
        bench.key(PLAIN, Key::Enter);
        assert_eq!(bench.app().state.chosen, 1, "{what:?}");
        assert!(!is_open(what, bench), "{what:?}");
        assert_eq!(on(bench), "Opener", "{what:?}");
        // With the pointer as well, where the keyboard was there before.
        open(what, bench);
        let blue = bench.parts().iter().find(|p| p.name.starts_with("Blue"));
        let blue = blue.expect("the last one").rect.center();
        bench.click(blue);
        assert_eq!(bench.app().state.chosen, 2, "{what:?}");
        assert_eq!(on(bench), "Opener", "{what:?}");
    });
}

#[test]
fn escape_in_a_sheet_puts_away_only_what_is_open_over_it() {
    each(true, |what, bench| {
        open(what, bench);
        bench.key(PLAIN, Key::Tab);
        bench.key(PLAIN, Key::Escape);
        assert!(!is_open(what, bench), "{what:?}");
        assert!(bench.app().state.sheet, "{what:?}: the sheet stays");
        assert_eq!(on(bench), "Opener", "{what:?}");
        bench.key(PLAIN, Key::Escape);
        assert!(!bench.app().state.sheet, "{what:?}: now it is the sheet's");
    });
}

#[test]
fn a_menu_of_a_row_gives_the_keyboard_back_too() {
    on_each(|setup| {
        let mut bench = setup().page((), |(), ctx| {
            ctx.body(false, |ui| {
                ui.button(80.0, "Before");
                let rows = [
                    Item::Row(MenuRow::new("a", "One")),
                    Item::More("More", vec![Item::Row(MenuRow::new("b", "Inner"))]),
                ];
                ui.handle(40.0, "Row", &rows, |ui| ui.label("Row"));
            });
        });
        bench.focus("Row");
        let row = bench.part("Row").rect.center();
        bench.click_with(Mouse::Other, row);
        assert!(bench.has("One"));
        let on = |bench: &Bench<_>| bench.focused().map(|part| part.name.clone());
        for name in ["One", "More", "One", "More"] {
            bench.key(PLAIN, Key::Tab);
            assert_eq!(on(&bench).as_deref(), Some(name));
        }
        // The menu in the menu goes first.
        bench.key(PLAIN, Key::Enter);
        assert_eq!(on(&bench).as_deref(), Some("Inner"));
        bench.key(PLAIN, Key::Tab);
        assert_eq!(on(&bench).as_deref(), Some("Inner"));
        bench.key(PLAIN, Key::Escape);
        assert!(!bench.has("Inner") && bench.has("One"));
        assert_eq!(on(&bench).as_deref(), Some("More"));
        bench.key(PLAIN, Key::Escape);
        assert!(!bench.has("One"));
        assert_eq!(on(&bench).as_deref(), Some("Row"));
    });
}

#[test]
fn a_long_list_follows_the_keyboard() {
    on_each(|setup| {
        let mut bench = setup().page(None, |chosen, ctx| {
            let names: Vec<String> = (0..40).map(|i| format!("Option {i}")).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            ctx.body(false, |ui| {
                *chosen = ui.choice("Opener", &names, *chosen, "None").or(*chosen);
            });
        });
        bench.focus("Opener");
        bench.key(PLAIN, Key::Enter);
        for _ in 0..31 {
            bench.key(PLAIN, Key::ArrowDown);
        }
        bench.settle();
        let there = bench.focused().expect("an option").clone();
        // The field to search comes first.
        assert_eq!(there.name, "Option 29");
        assert!(there.name.starts_with("Option"), "{there:?}");
        // It is written where it can be seen, whole.
        assert!(bench.shows(&there.name), "{there:?}");
        let opener = bench.parts().iter().find(|p| p.kind == Kind::Picker);
        let room = opener.expect("the field").rect.bottom() + 380.0;
        let list = there.rect;
        assert!(list.height > 20.0 && list.bottom() < room, "{there:?}");
        bench.key(PLAIN, Key::Enter);
        let chosen = bench.app().state.expect("one is chosen");
        assert_eq!(there.name, format!("Option {chosen}"));
    });
}

#[test]
fn things_in_the_sidebar_are_double_clicked_and_open_menus_of_their_own() {
    on_each(|setup| {
        let heard: Vec<(usize, Touched)> = Vec::new();
        let mut bench = setup().size(700.0, 600.0).page(heard, |heard, ctx| {
            let thing = |label| Thing {
                label,
                icon: Icon::Grid,
                depth: 0,
            };
            let things = NAMES.map(thing);
            let menu = |id| [Item::Row(MenuRow::new(id, "Rename"))];
            let (red, green) = (menu("red"), menu("green"));
            let menus = [&red[..], &green[..]];
            heard.extend(ctx.sidebar_touched("touched", Some(0), &things, &menus, ""));
            ctx.scroll_column("page", 400.0, |ui| ui.label("Page"));
        });
        bench.settle();
        let green = bench.named("Green")[0].rect.center();
        bench.click(green);
        let once = std::mem::take(&mut bench.app_mut().state);
        assert!(matches!(&once[..], [(1, how)] if how.clicked && !how.double_clicked));
        bench.step_after(1.0);
        bench.double_click(green);
        let twice = std::mem::take(&mut bench.app_mut().state);
        let doubled = twice
            .iter()
            .filter(|(i, how)| *i == 1 && how.double_clicked);
        assert_eq!(doubled.count(), 1, "{twice:?}");
        bench.step_after(1.0);
        bench.press_other("Green");
        bench.settle();
        assert!(bench
            .app()
            .state
            .iter()
            .any(|(i, how)| *i == 1 && how.other_clicked));
        bench.press("Rename");
        bench.settle();
        let (at, how) = bench.app_mut().state.pop().expect("a row was chosen");
        assert_eq!((at, how.chosen.as_deref()), (1, Some("green")));
        bench.press_other("Blue");
        bench.settle();
        assert!(!bench.has("Rename"), "it has no menu");
    });
}

#[test]
fn a_field_for_a_new_name_starts_with_the_old_one_chosen() {
    on_each(|setup| {
        let name = String::from("Sheet 1");
        let mut bench = setup().size(700.0, 600.0).page(name, |name, ctx| {
            ctx.scroll_column("page", 400.0, |ui| {
                ui.enter(Entry::new("Name", 200.0).replace(), name);
            });
        });
        bench.settle();
        bench.type_text("Cos");
        bench.type_text("ts");
        assert_eq!(bench.app().state, "Costs");
    });
}
