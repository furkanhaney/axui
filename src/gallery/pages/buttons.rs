use egui::Ui;

use crate::components as kit;
use crate::components::labels::{Primary, Secondary};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "buttons",
    title: "Buttons",
    group: Group::Actions,
    icon: Icon::Complete,
    summary: "The 40-point capsule buttons for a surface's decisions. One primary per \
              surface, for the action the surface exists for; secondary for the way out. \
              Where both appear together, use dialog_footer: it owns their order and widths.",
    api: &[
        "components::button_primary",
        "components::button_secondary",
        "components::dialog_footer",
        "components::DialogFooter",
    ],
    accessibility: &[
        "The visible label is the accessible name, so it must say the action on its \
         own: \"Publish\", not \"OK\".",
        "Tab reaches each button and draws the shared focus ring; Enter and Space press it.",
    ],
    playground: Some(playground),
    examples: &[
        Example {
            id: "pair",
            title: "Primary and secondary",
            about: "Fixed widths, for a row you lay out yourself.",
            run: pair,
        },
        Example {
            id: "footer",
            title: "Dialog footer",
            about: "Right-aligned, widths derived from the labels. Prefer this for Save/Cancel.",
            run: footer,
        },
    ],
    source: include_str!("buttons.rs"),
};

// example: pair
fn pair(ui: &mut Ui, state: &mut State) {
    let presses = state.number("presses", 0.0);
    ui.horizontal(|ui| {
        if kit::button_primary(ui, 140.0, "Publish").clicked() {
            *presses += 1.0;
        }
        kit::button_secondary(ui, 140.0, "Discard");
    });
    ui.label(format!("Published {presses} times"));
}
// end

// example: footer
fn footer(ui: &mut Ui, state: &mut State) {
    let said = state.text("footer said");
    let footer = kit::dialog_footer(ui, Secondary("Cancel"), Primary("Save changes"));
    if footer.primary_clicked {
        *said = "Saved".into();
    }
    if footer.secondary_clicked {
        *said = "Cancelled".into();
    }
    ui.label(said.as_str());
}
// end

fn playground(ui: &mut Ui, state: &mut State) {
    use crate::components::labels::{A11y, Placeholder};
    ui.horizontal(|ui| {
        ui.label("Label");
        kit::text_field(
            ui,
            state.text("label"),
            200.0,
            A11y("Label"),
            Placeholder("Publish"),
        );
        ui.add_space(12.0);
        kit::slider(
            ui,
            A11y("Width"),
            state.number("width", 140.0),
            80.0..=320.0,
            "pt",
        );
    });
    ui.horizontal(|ui| {
        let primary = state.flag("secondary");
        if kit::band_chip(ui, "Primary", !*primary) {
            *primary = false;
        }
        if kit::band_chip(ui, "Secondary", *primary) {
            *primary = true;
        }
    });
    ui.add_space(12.0);
    let label = match state.text("label").as_str() {
        "" => "Publish".to_owned(),
        text => text.to_owned(),
    };
    let width = *state.number("width", 140.0) as f32;
    if *state.flag("secondary") {
        kit::button_secondary(ui, width, &label);
    } else {
        kit::button_primary(ui, width, &label);
    }
}
