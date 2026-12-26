use crate::app::hosted::{Choice, Ui};
use crate::design::icons::Icon;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "select",
    title: "Select",
    group: Group::Selection,
    icon: Icon::Checklist,
    summary: "Pick one value from named choices in a menu, which has a filter once they are \
              many. For two to five visible options, prefer `segments`.",
    api: &["Ui::choice", "Ui::choose", "app::hosted::Choice"],
    egui: &["components::inputs::choice_field"],
    accessibility: &[
        "The name is the purpose (\"Language\"), separate from the current value.",
        "Where nothing is chosen, or a stored value is unknown, it says so until \
         someone chooses: opening the menu never changes it.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "language",
            title: "One of several",
            about: "The answer is the index of a newly chosen one.",
            run: Part(language),
        },
        Example {
            id: "explained",
            title: "With more to say",
            about: "As wide as its room, a line about each option, and a reason when it \
                    cannot be changed.",
            run: Part(explained),
        },
    ],
    source: include_str!("select.rs"),
};

// example: language
fn language(ui: &mut Ui<'_>, state: &mut State) {
    let language = state.count("select language", usize::MAX);
    let names = ["English", "Türkçe", "עברית", "日本語"];
    let chosen = (*language < names.len()).then_some(*language);
    if let Some(i) = ui.choice("Language", &names, chosen, "Choose a language") {
        *language = i;
    }
}
// end

// example: explained
fn explained(ui: &mut Ui<'_>, state: &mut State) {
    let locked = state.flag("quality locked");
    ui.checkbox("Recording", locked);
    let why = locked.then_some("Stop recording first");
    let quality = state.pick("quality");
    let choice = Choice::new("Quality", &["Draft", "Good", "Best"], Some(*quality))
        .about(&["Small files", "For most uses", "Keeps everything"])
        .unless(why)
        .wide();
    if let Some(i) = ui.choose(choice) {
        *quality = i;
    }
}
// end
