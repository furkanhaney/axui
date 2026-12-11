use egui::Ui;

use crate::components as kit;
use crate::components::labels::{A11y, ClearLabel, Placeholder};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "text-fields",
    title: "Text fields",
    group: Group::Inputs,
    icon: Icon::TextDoc,
    summary: "Single-line inputs in one capsule shape, 30 pt high, so they sit on a \
              control row beside chips and band controls. Pick by content: plain text, \
              a secret, a search, or code.",
    api: &[
        "components::text_field",
        "components::password_field",
        "components::search_field",
        "components::monospace_field",
        "components::code_field",
        "components::prose_field",
        "components::title_field_at",
    ],
    accessibility: &[
        "Every field takes an accessible name separate from its placeholder: the \
         placeholder disappears once someone types.",
        "Search's clear button has its own name, so a listener knows which control they are on.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "plain",
            title: "Text",
            about: "The plain form field.",
            run: plain,
        },
        Example {
            id: "secret",
            title: "Password",
            about: "Masked, same shell, same focus ring.",
            run: secret,
        },
        Example {
            id: "search",
            title: "Search",
            about: "A magnifier and a clear button once there is a query.",
            run: search,
        },
        Example {
            id: "mono",
            title: "Monospace",
            about: "Identifiers and short code: Enter finishes, Tab moves on.",
            run: mono,
        },
    ],
    source: include_str!("text_fields.rs"),
};

// example: plain
fn plain(ui: &mut Ui, state: &mut State) {
    let name = state.text("name");
    kit::text_field(
        ui,
        name,
        260.0,
        A11y("Project name"),
        Placeholder("Project name"),
    );
}
// end

// example: secret
fn secret(ui: &mut Ui, state: &mut State) {
    let token = state.text("token");
    kit::password_field(
        ui,
        token,
        260.0,
        A11y("Access token"),
        Placeholder("Access token"),
    );
}
// end

// example: search
fn search(ui: &mut Ui, state: &mut State) {
    let query = state.text("query");
    kit::search_field(
        ui,
        query,
        320.0,
        A11y("Search apps"),
        ClearLabel("Clear search"),
        Placeholder("Search apps"),
    );
}
// end

// example: mono
fn mono(ui: &mut Ui, state: &mut State) {
    let id = state.text("app id");
    kit::monospace_field(ui, id, 320.0, A11y("App id"), Placeholder("io.example.App"));
}
// end
