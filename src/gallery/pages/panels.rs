use egui::Ui;

use crate::components as kit;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "panels",
    title: "Panels and wells",
    group: Group::Layout,
    icon: Icon::Box,
    summary: "Panels are raised surfaces that group content; wells are recessed ones that \
              hold an input or a notice. Mount raised panels with `raised_surface` so a \
              column shares one right edge, and use `one_level_panel` with a PanelBudget \
              when the page must never nest a panel inside a panel. (The shell's search \
              `well` and `well_scoped` are a different thing: they paint the app band's \
              search field and need a ShellState.)",
    api: &[
        "components::one_level_panel",
        "components::PanelBudget",
        "components::settings::section_card",
        "components::panel::raised_panel",
        "components::panel::raised_surface",
        "components::panel::editor_card",
        "components::panel::editor_well",
        "components::panel::compact_editor_well",
        "components::panel::command_field_well",
        "components::panel::caution_well",
        "components::panel::danger_well",
        "components::shell::well",
        "components::shell::well_scoped",
    ],
    accessibility: &[
        "Panels and wells are frames: they add no role of their own, so put the heading \
         or label inside them and let the content carry the meaning.",
        "Caution and danger differ from a plain well by colour alone, so always say the \
         severity in words inside the notice.",
        "`section_card` ellipsizes a long title and keeps the full text as hover text.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "surfaces",
            title: "Raised surfaces in a column",
            about: "`raised_surface` fills the column, so stacked panels end at one edge.",
            run: surfaces,
        },
        Example {
            id: "one_level",
            title: "One level of panels",
            about: "The PanelBudget is borrowed for the whole body, so a second panel \
                    inside the first fails to compile.",
            run: one_level,
        },
        Example {
            id: "wells",
            title: "Input wells",
            about: "Recessed grounds for editors: full width, compact key/value, and a \
                    command field.",
            run: wells,
        },
        Example {
            id: "notices",
            title: "Caution and danger",
            about: "Same geometry, different colour: caution rims the well, danger tints \
                    it.",
            run: notices,
        },
    ],
    source: include_str!("panels.rs"),
};

// example: surfaces
fn surfaces(ui: &mut Ui, _state: &mut State) {
    kit::panel::raised_surface(ui, |ui| {
        kit::section_header(ui, "Account");
        ui.label("Signed in as ada@example.com");
    });
    ui.add_space(8.0);
    kit::panel::raised_surface(ui, |ui| {
        kit::section_header(ui, "Storage");
        ui.label("2.4 GB of 10 GB used");
    });
    ui.add_space(8.0);
    kit::panel::editor_card().show(ui, |ui| {
        ui.label("The selected object's editor card");
    });
}
// end

// example: one_level
fn one_level(ui: &mut Ui, _state: &mut State) {
    let mut budget = kit::PanelBudget::new();
    kit::one_level_panel(ui, &mut budget, |ui| {
        ui.label("A quiet content panel");
        ui.label("Nesting another panel here would not compile.");
    });
    ui.add_space(8.0);
    kit::settings::section_card(ui, &mut budget, Some(Icon::Gauge), "Display", |ui| {
        ui.label("A titled card for a settings section.");
    });
}
// end

// example: wells
fn wells(ui: &mut Ui, state: &mut State) {
    kit::panel::editor_well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label("An editor section sits in a full-width well.");
    });
    ui.add_space(8.0);
    kit::panel::compact_editor_well().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("key");
            ui.add(egui::TextEdit::singleline(state.text("value")).desired_width(120.0));
        });
    });
    ui.add_space(8.0);
    kit::panel::command_field_well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(
            egui::TextEdit::singleline(state.text("command"))
                .hint_text("Type a command")
                .frame(false)
                .desired_width(f32::INFINITY),
        );
    });
}
// end

// example: notices
fn notices(ui: &mut Ui, _state: &mut State) {
    kit::panel::caution_well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label("Caution: changing this restarts the service.");
    });
    ui.add_space(8.0);
    kit::panel::danger_well().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label("Danger: deleting this project cannot be undone.");
    });
}
// end
