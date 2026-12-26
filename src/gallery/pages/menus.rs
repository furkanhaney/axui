use crate::app::hosted::Ui;
use crate::components::menu::{Item, MenuRow, RowMark};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Ink, Pictures};

pub(super) const PAGE: Page = Page {
    id: "menus",
    title: "Menus",
    group: Group::Navigation,
    icon: Icon::Queue,
    summary: "Menus are data: a list of `Item`s, and the id of the row chosen comes back, so \
              the handler is one `match`. The title bar's menus are the app's own \
              (`App::menus`); a button's menu is `Ui::menu`, and one at the pointer \
              `Ui::menu_at`. A `drop_down` holds parts of the page instead of rows.",
    api: &[
        "app::hosted::App::menus",
        "components::menu::Menu",
        "components::menu::Item",
        "components::menu::MenuRow",
        "components::menu::RowMark",
        "components::menu::text_editing",
        "Ui::menu",
        "Ui::menu_at",
        "app::hosted::Opened",
        "Ui::drop_down",
    ],
    egui: &[
        "components::menu::bar",
        "components::menu::context",
        "components::menu::width",
        "components::menu::width_in",
        "components::menu::menu_bar_style",
        "components::menu::popup_style",
        "components::panel::menu_bar",
        "components::panel::modal",
        "components::panel::modal_dialog",
        "components::panel::help_sheet",
        "components::panel::Modal",
        "components::panel::ModalLayer",
    ],
    accessibility: &[
        "An open menu keeps the keyboard: Tab and the arrows go round its rows, \
         and Escape or a chosen row gives it back to what had it before.",
        "A toggle row's tick is its state, not a second label; a row that cannot be chosen \
         stays in the menu, dimmed, and can say why.",
        "Every menu on the pointer's second button also opens with the keyboard's Menu key.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "button",
            title: "A button's menu",
            about: "Rows with keys, icons, a tick, a menu of their own and one that is refused.",
            run: Part(button),
        },
        Example {
            id: "pointer",
            title: "A menu at the pointer",
            about: "Click the well with the second button.",
            run: Part(pointer),
        },
        Example {
            id: "dropped",
            title: "A box that drops",
            about: "For a choice that needs a field or parts of its own.",
            run: Part(dropped),
        },
    ],
    source: include_str!("menus.rs"),
};

// example: button
fn button(ui: &mut Ui<'_>, state: &mut State) {
    let snap = *state.flag("menus snap");
    let items = [
        MenuRow::new("rename", "Rename")
            .mark(RowMark::Icon(Icon::Pen))
            .keys("F2")
            .into(),
        Item::toggle("snap", "Snap to grid", snap),
        Item::More(
            "Export",
            vec![
                Item::action("png", "As a picture"),
                Item::action("pdf", "As a document"),
            ],
        ),
        Item::Separator,
        MenuRow::new("delete", "Delete")
            .grave()
            .unless(snap.then_some("Turn off Snap to grid first"))
            .into(),
    ];
    if let Some(id) = ui.menu("scene", &items, |ui| ui.button(120.0, "Scene")) {
        if id == "snap" {
            *state.flag("menus snap") = !snap;
        }
        *state.text("menus chosen") = id;
    }
    let chosen = state.text("menus chosen").clone();
    ui.text(Token::Metadata, format!("Last chosen: {chosen}"));
}
// end

// example: pointer
fn pointer(ui: &mut Ui<'_>, state: &mut State) {
    let well = ui.claim(320.0, 64.0);
    ui.paint(well, &mut |canvas| canvas.fill(well, 8.0, Ink::WELL));
    let pointer = ui.target(well, "A well with a menu");
    let items = [
        Item::action("near", "What is here"),
        Item::action("add", "Add a pin"),
    ];
    if let Some(id) = ui.menu_at("well", pointer.other_click, &items).chosen {
        *state.text("menus pointer") = id;
    }
    let chosen = state.text("menus pointer").clone();
    ui.text(Token::Metadata, format!("Last chosen: {chosen}"));
}
// end

// example: dropped
fn dropped(ui: &mut Ui<'_>, state: &mut State) {
    let mut name = std::mem::take(state.text("dropped"));
    ui.drop_down(
        "rename",
        260.0,
        |ui| ui.tool_button(Icon::Pen, "Rename", "Change its name"),
        |ui| {
            ui.entry(236.0, &mut name, "Name", "A short name");
            ui.primary(100.0, "Done")
        },
    );
    ui.text(Token::Metadata, format!("Named: {name}"));
    *state.text("dropped") = name;
}
// end
