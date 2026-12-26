use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "switches",
    title: "Switches",
    group: Group::Inputs,
    icon: Icon::Swap,
    summary: "A setting that IS the control: title and description on the left, \
              the switch on the right, the whole card clickable. Changes apply \
              immediately; there is no Save. In a form that is sent, or a list to tick, use \
              a checkbox.",
    api: &[
        "Ui::setting",
        "Ui::switch",
        "Ui::checkbox",
        "Ui::checkbox_unless",
    ],
    egui: &[
        "components::switch_row",
        "components::switch_row_flat",
        "components::switch_row_unveiled",
        "components::switch_row_flat_unveiled",
    ],
    accessibility: &[
        "Announced as a switch with its on/off state and the title as its name.",
        "The note says why a switch cannot take effect yet, in words, not just color.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "row",
            title: "A setting",
            about: "Answers a click; change your state and keep it.",
            run: Part(row),
        },
        Example {
            id: "note",
            title: "With a requirement",
            about: "The note is a warning while its requirement is unmet.",
            run: Part(note),
        },
        Example {
            id: "small",
            title: "Small ones",
            about: "A word that stays lit, and checkboxes, one of which refuses.",
            run: Part(small),
        },
    ],
    source: include_str!("switches.rs"),
};

// example: row
fn row(ui: &mut Ui<'_>, state: &mut State) {
    let vsync = state.flag("vsync");
    if ui.setting("VSync", "Cap frames to the display", None, *vsync) {
        *vsync = !*vsync;
    }
}
// end

// example: note
fn note(ui: &mut Ui<'_>, state: &mut State) {
    let drawing = state.flag("annotation");
    if ui.setting("Annotation", "Draw and label regions", None, *drawing) {
        *drawing = !*drawing;
    }
    let note = Some(("Requires Annotation", !*drawing));
    let review = state.flag("review");
    if ui.setting("Review", "Approve labelled regions", note, *review) {
        *review = !*review;
    }
}
// end

// example: small
fn small(ui: &mut Ui<'_>, state: &mut State) {
    ui.row(|ui| {
        ui.switch("Loop", "Start again at the end", state.flag("loop"));
        ui.checkbox("Remember me", state.flag("remember"));
        let why = Some("There is no printer");
        ui.checkbox_unless(why, "Print in color", state.flag("print"));
    });
}
// end
