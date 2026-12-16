use egui::Ui;

use crate::components as kit;
use crate::components::sheet;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "sheet",
    title: "Sheets and tooltips",
    group: Group::Overlays,
    icon: Icon::Grid,
    summary: "A sheet sits over the page for a short side task (details, shortcuts, a \
              small form) and closes with its button, Esc, or a tap outside. Tooltips \
              explain icon-only or refusing controls, never a word already visible.",
    api: &[
        "components::sheet::show",
        "components::sheet::shortcuts",
        "components::sheet::shortcut_list",
        "components::sheet::SheetResponse",
        "components::tooltip",
    ],
    accessibility: &[
        "Esc closes the sheet; the response says which exit was used.",
        "Tooltips are hover help only: anything essential belongs in the label.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "open_sheet",
            title: "Sheet",
            about: "Keep the open flag in your state; the sheet clears it when closed.",
            run: open_sheet,
        },
        Example {
            id: "keys",
            title: "Shortcut list",
            about: "The body of a keyboard-help sheet: keys in one column, actions wrapping beside them, stacked when narrow.",
            run: keys,
        },
        Example {
            id: "hint",
            title: "Tooltip",
            about: "Wrap the response of the control it explains.",
            run: hint,
        },
    ],
    source: include_str!("sheet.rs"),
};

// example: open_sheet
fn open_sheet(ui: &mut Ui, state: &mut State) {
    let open = state.flag("details open");
    if kit::button_secondary(ui, 160.0, "Show details").clicked() {
        *open = true;
    }
    sheet::show(ui.ctx(), "details", "Details", open, |ui| {
        ui.label("A sheet holds a short side task.");
        ui.label("Esc, the close button or a tap outside dismisses it.");
    });
}
// end

// example: keys
fn keys(ui: &mut Ui, _state: &mut State) {
    sheet::shortcut_list(
        ui,
        &[
            ("Arrows", "Steer"),
            ("Space", "Pause or resume"),
            ("Ctrl+N", "Start a new game, keeping your best score"),
            ("?", "Show these keys"),
        ],
    );
}
// end

// example: hint
fn hint(ui: &mut Ui, _state: &mut State) {
    let response = kit::chip(ui, "Rebuild", kit::ChipKind::Neutral);
    kit::tooltip(
        response,
        "Rebuild every app from source (about two minutes)",
    );
}
// end
