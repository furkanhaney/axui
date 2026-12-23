use egui::Ui;

use crate::components as kit;
use crate::components::menu::{self, Item, Menu};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "menus",
    title: "Menus and dialogs",
    group: Group::Navigation,
    icon: Icon::Queue,
    summary: "The command surfaces of a window. `menu::bar` draws File, View and Help chips \
              into a band and returns the id of the row chosen; `menu::context` does the \
              same for a right-click. `panel::modal` is a centered dialog over a blocking \
              scrim. Menus are data (`Menu`, `Item`), so the handler is one `match` on an id.",
    api: &[
        "components::menu::bar",
        "components::menu::context",
        "components::menu::text_editing",
        "components::menu::width",
        "components::menu::width_in",
        "components::menu::menu_bar_style",
        "components::menu::popup_style",
        "components::menu::Menu",
        "components::menu::Item",
        "components::panel::menu_bar",
        "components::panel::modal",
        "components::panel::modal_dialog",
        "components::panel::help_sheet",
        "components::panel::Modal",
        "components::panel::ModalLayer",
    ],
    accessibility: &[
        "Menu chips are buttons named by their label; a bar too narrow for all chips \
         collapses into one `More` chip holding each menu as a submenu.",
        "The bar has keyboard navigation of its own: it opens, moves and chooses without \
         the pointer.",
        "An open context menu keeps the keyboard: Tab and the arrows go round its rows, \
         and Escape or a chosen row gives it back to what had it before.",
        "A toggle row's tick is its state, not a second label; a disabled action stays \
         in the menu, dimmed, with its shortcut.",
        "The modal scrim is a focusable control named \"Dismiss\"; clicking it or pressing \
         Escape reports `dismissed` and the caller decides what leaving means.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "bar",
            title: "Menu bar",
            about: "Chips in a band; the chosen row's id comes back and `width_in` says how much room they take.",
            run: bar,
        },
        Example {
            id: "context",
            title: "Context menu",
            about: "Right-click the well to get the shared text-editing rows.",
            run: context,
        },
        Example {
            id: "styles",
            title: "Menu styles",
            about: "`menu_bar_style` and `popup_style` give a stock egui menu the kit's look; its rows stay stock egui buttons on purpose.",
            run: styles,
        },
        Example {
            id: "modal",
            title: "Modal dialog",
            about: "Open it with the button; Escape or a click on the scrim dismisses it.",
            run: modal,
        },
        Example {
            id: "frames",
            title: "Dialog and sheet frames",
            about: "The frames behind the modal, the help sheet and the title-bar menu strip, drawn inline.",
            run: frames,
        },
    ],
    source: include_str!("menus.rs"),
};

// example: bar
fn bar(ui: &mut Ui, state: &mut State) {
    let snap = *state.flag("menus snap");
    let menus = [
        Menu::new(
            "File",
            vec![
                Item::keyed("new", "New", "Ctrl+N"),
                Item::keyed("open", "Open", "Ctrl+O"),
                Item::Separator,
                Item::action("quit", "Quit"),
            ],
        ),
        Menu::new("View", vec![Item::toggle("snap", "Snap to grid", snap)]),
        Menu::new("Help", vec![Item::action("about", "About")]),
    ];
    let band = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 30.0));
    ui.allocate_rect(band, egui::Sense::hover());
    if let Some(id) = menu::bar(ui, band, &menus) {
        if id == "snap" {
            *state.flag("menus snap") = !snap;
        }
        *state.text("menus chosen") = id;
    }
    let room = menu::width_in(ui, band.width(), &menus);
    let natural = menu::width(ui, &menus);
    let chosen = state.text("menus chosen");
    let chosen = if chosen.is_empty() {
        "nothing yet"
    } else {
        chosen
    };
    ui.label(format!(
        "Chose {chosen}. Chips want {natural:.0} pt, get {room:.0} pt."
    ));
}
// end

// example: context
fn context(ui: &mut Ui, state: &mut State) {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 48.0), egui::Sense::click());
    ui.painter()
        .rect_filled(rect, 6.0, ui.visuals().extreme_bg_color);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Right-click here",
        egui::FontId::proportional(14.0),
        ui.visuals().text_color(),
    );
    let rows = menu::text_editing(true, false);
    if let Some(id) = menu::context(&response, &rows) {
        *state.text("menus context") = id;
    }
    ui.label(format!("Chose: {}", state.text("menus context")));
}
// end

// example: styles
fn styles(ui: &mut Ui, _state: &mut State) {
    egui::MenuBar::new()
        .style(menu::menu_bar_style)
        .config(egui::containers::menu::MenuConfig::new().style(menu::popup_style))
        .ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let _ = ui.button("Open");
                let _ = ui.button("Save");
            });
            ui.menu_button("Edit", |ui| {
                let _ = ui.button("Undo");
            });
        });
}
// end

// example: modal
fn modal(ui: &mut Ui, state: &mut State) {
    if kit::button_secondary(ui, 140.0, "Delete project").clicked() {
        *state.flag("menus modal") = true;
    }
    if *state.flag("menus modal") {
        let layer = kit::panel::modal("menus-modal", 320.0).show(ui.ctx(), |ui| {
            ui.heading("Delete project?");
            ui.label("This cannot be undone.");
            ui.add_space(8.0);
            let mut done = false;
            ui.horizontal(|ui| {
                if kit::button_secondary(ui, 100.0, "Cancel").clicked() {
                    done = true;
                }
                if kit::button_primary(ui, 100.0, "Delete").clicked() {
                    done = true;
                }
            });
            done
        });
        if layer.dismissed || layer.inner == Some(true) {
            *state.flag("menus modal") = false;
        }
    }
}
// end

// example: frames
fn frames(ui: &mut Ui, _state: &mut State) {
    kit::panel::menu_bar(ui.style()).show(ui, |ui| {
        ui.label("Menu bar strip: follows the live panel fill");
    });
    ui.add_space(8.0);
    kit::panel::modal_dialog().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label("modal_dialog: the card behind `modal`");
    });
    ui.add_space(8.0);
    kit::panel::help_sheet().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label("help_sheet: the densest glass, for a shortcuts reference");
    });
}
// end
