use crate::app::hosted::{Load, Piece, Ui};
use crate::components::menu::Item;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Ink, Pictures, Rect};

pub(super) const PAGE: Page = Page {
    id: "lists",
    title: "Lists and pieces",
    group: Group::Data,
    icon: Icon::Cards,
    summary: "Many alike things. `rows` draws only what is in view, so a list may be as long \
              as it likes. A `handle` is a row of your own that is pressed as a whole and has \
              a menu. A `piece` is a thing that can be picked up, chosen with others and put \
              down elsewhere: a file, a card on a board.",
    api: &[
        "Ui::rows",
        "Ui::list_item",
        "Ui::list_item_with",
        "Ui::list_item_noted",
        "Ui::list_row",
        "Ui::list_row_with",
        "Ui::handle",
        "Ui::handle_choice",
        "Ui::handle_toggle",
        "app::hosted::Handled",
        "Ui::log",
        "Ui::ground",
        "Ui::piece",
        "app::hosted::Piece",
        "app::hosted::Touched",
        "app::hosted::Load",
        "Ui::landing",
        "app::hosted::Landing",
    ],
    egui: &[],
    accessibility: &[
        "Every row is a control named by its label; Enter and Space press it.",
        "A row's menu opens with the Menu key and Shift+F10 as well as the second button.",
        "Carrying a piece needs a pointer: offer the same move in its menu or with keys.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "long",
            title: "Ten thousand rows",
            about: "Only the ones in view are drawn. `rows` goes in a part or a page that scrolls.",
            run: Part(long),
        },
        Example {
            id: "handles",
            title: "Rows with a menu",
            about: "Press a row, or open its menu with the second button.",
            run: Part(handles),
        },
        Example {
            id: "carried",
            title: "Pieces and where they land",
            about: "Drag a name to the other side.",
            run: Part(carried),
        },
    ],
    source: include_str!("lists.rs"),
};

// example: long
fn long(ui: &mut Ui<'_>, state: &mut State) {
    let chosen = state.pick("long");
    ui.scroll("long", 180.0, |ui| {
        ui.rows(38.0, 0.0, 10_000, |ui, i| {
            if ui.list_item(&format!("Row {}", i + 1), *chosen == i) {
                *chosen = i;
            }
        });
    });
}
// end

// example: handles
fn handles(ui: &mut Ui<'_>, state: &mut State) {
    let menu = [Item::action("open", "Open"), Item::action("copy", "Copy")];
    for (i, name) in ["Winter", "Spring"].into_iter().enumerate() {
        let chosen = *state.pick("season") == i;
        let row = ui.handle_choice(40.0, name, chosen, &menu, |ui| {
            let room = ui.room();
            let ground = if chosen {
                Ink::CHOSEN_GROUND
            } else {
                Ink::WELL
            };
            ui.paint(room, &mut |canvas| canvas.fill(room, 8.0, ground));
            ui.inset(12.0, 0.0, None, |ui| ui.text(Token::Body, name));
        });
        if row.clicked {
            *state.pick("season") = i;
        }
        if let Some(command) = row.chosen {
            *state.text("season said") = format!("{command} {name}");
        }
    }
    let said = state.text("season said").clone();
    ui.text(Token::Metadata, format!("Last command: {said}"));
}
// end

// example: carried
fn carried(ui: &mut Ui<'_>, state: &mut State) {
    let names = ["Alpha", "Beta", "Gamma"];
    let mut moved = None;
    ui.columns(2, |ui, side| {
        let column = ui.claim(ui.width(), 150.0);
        let landing = ui.landing(column);
        let ground = match landing.over {
            Some(_) => Ink::ACCENT_SOFT,
            None => Ink::WELL,
        };
        ui.paint(column, &mut |canvas| canvas.fill(column, 8.0, ground));
        let mut top = column.y + 8.0;
        for (i, name) in names.into_iter().enumerate() {
            if usize::from(*state.flag(name)) != side {
                continue;
            }
            let rect = Rect {
                x: column.x + 8.0,
                y: top,
                width: column.width - 16.0,
                height: 38.0,
            };
            top += rect.height + 4.0;
            let load = || Load {
                kind: "name".to_owned(),
                ids: vec![i as u64],
            };
            ui.piece(
                Piece::new(i as u64, rect, name).carries(&load),
                &[],
                |ui, _| {
                    let room = ui.room();
                    ui.paint(room, &mut |canvas| canvas.fill(room, 6.0, Ink::PANEL));
                    ui.inset(10.0, 8.0, None, |ui| ui.text(Token::Body, name));
                },
            );
        }
        if let Some(load) = landing.dropped {
            moved = Some((load, side));
        }
    });
    if let Some((load, side)) = moved {
        for id in load.ids {
            *state.flag(names[id as usize]) = side == 1;
        }
    }
}
// end
