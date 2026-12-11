use egui::Ui;

use crate::components::inputs::choice_field;
use crate::components::labels::{A11y, Id, Placeholder};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "select",
    title: "Select",
    group: Group::Selection,
    icon: Icon::Checklist,
    summary: "Pick one value from named choices in a dropdown with a filter. For two to \
              five visible options, prefer `settings::seg_pick`.",
    api: &["components::inputs::choice_field"],
    accessibility: &[
        "The accessible name is the purpose (\"Language\"), separate from the current value.",
        "An unknown stored value keeps its identity and shows the placeholder until \
         someone chooses: opening the list never changes it.",
    ],
    playground: None,
    examples: &[Example {
        id: "language",
        title: "Choice field",
        about: "Values can be any Clone + PartialEq type; labels are what people read.",
        run: language,
    }],
    source: include_str!("select.rs"),
};

// example: language
fn language(ui: &mut Ui, state: &mut State) {
    let language = state.pick("language");
    choice_field(
        ui,
        Id("language"),
        language,
        A11y("Language"),
        Placeholder("Choose a language"),
        [(0, "English"), (1, "Türkçe"), (2, "עברית"), (3, "日本語")],
    );
}
// end
