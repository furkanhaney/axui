use egui::Ui;

use crate::components as kit;
use crate::components::labels::Desc;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "switches",
    title: "Switches",
    group: Group::Inputs,
    icon: Icon::Swap,
    summary: "A settings row that IS the control: title and description on the left, \
              the switch on the right, the whole row clickable. Changes apply \
              immediately; there is no Save.",
    api: &[
        "components::switch_row",
        "components::switch_row_flat",
        "components::switch_row_unveiled",
        "components::switch_row_flat_unveiled",
    ],
    accessibility: &[
        "Announced as a switch with its on/off state and the row's title as its name.",
        "The note line says why a switch cannot take effect yet, in words, not just color.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "row",
            title: "Switch row",
            about: "Returns true on click; flip your state and persist it.",
            run: row,
        },
        Example {
            id: "note",
            title: "With a requirement",
            about: "The note turns to warn while its requirement is unmet.",
            run: note,
        },
    ],
    source: include_str!("switches.rs"),
};

// example: row
fn row(ui: &mut Ui, state: &mut State) {
    let vsync = state.flag("vsync");
    if kit::switch_row(ui, *vsync, "VSync", Desc("Cap frames to the display"), None) {
        *vsync = !*vsync;
    }
}
// end

// example: note
fn note(ui: &mut Ui, state: &mut State) {
    let annotation_on = *state.flag("annotation");
    if kit::switch_row(
        ui,
        annotation_on,
        "Annotation",
        Desc("Draw and label regions"),
        None,
    ) {
        *state.flag("annotation") = !annotation_on;
    }
    let review = state.flag("review");
    let note = Some(("Requires Annotation", !annotation_on));
    if kit::switch_row(
        ui,
        *review,
        "Review",
        Desc("Approve labelled regions"),
        note,
    ) {
        *review = !*review;
    }
}
// end
