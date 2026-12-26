use crate::app::hosted::{Chip, Ui};
use crate::components::ChipKind;
use crate::design::icons::Icon;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "chips",
    title: "Chips",
    group: Group::Actions,
    icon: Icon::Polygon,
    summary: "Small capsules for toolbars and filters. An action chip does something; a \
              chip or a toggle chip stays lit while it is on.",
    api: &[
        "Ui::action_chip",
        "Ui::action_chip_named",
        "Ui::action_chip_unless",
        "components::ChipKind",
        "Ui::chip",
        "Ui::chip_with",
        "Ui::chip_width",
        "app::hosted::Chip",
        "Ui::toggle_chip",
    ],
    egui: &[
        "components::chip",
        "components::chip_named",
        "components::band_chip",
        "components::band_chip_named",
        "components::choice_pill",
        "components::segmented_tab",
    ],
    accessibility: &[
        "Toggles announce whether they are on, not just their label.",
        "A name longer than the label must contain the visible word (WCAG 2.5.3); \
         a mismatch panics before painting.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "actions",
            title: "Action chips",
            about: "Neutral for ordinary actions; Danger stays quiet until it is pointed at.",
            run: Part(actions),
        },
        Example {
            id: "filters",
            title: "One of several filters",
            about: "With how many things each stands for, and a longer name for listeners.",
            run: Part(filters),
        },
        Example {
            id: "toggles",
            title: "Each on or off",
            about: "Independent of one another; they go on to the next line where one is full.",
            run: Part(toggles),
        },
    ],
    source: include_str!("chips.rs"),
};

// example: actions
fn actions(ui: &mut Ui<'_>, _state: &mut State) {
    ui.row(|ui| {
        ui.action_chip("Reveal", ChipKind::Neutral);
        ui.action_chip("Verified", ChipKind::Success);
        ui.action_chip("Clear", ChipKind::Danger);
        ui.action_chip_unless(Some("Nothing to undo"), "Undo", ChipKind::Neutral);
    });
}
// end

// example: filters
fn filters(ui: &mut Ui<'_>, state: &mut State) {
    let selected = state.pick("filter");
    let kinds = [
        ("All", "26"),
        ("Apps", "12"),
        ("Tools", "9"),
        ("Games", "5"),
    ];
    ui.row(|ui| {
        for (i, (label, count)) in kinds.into_iter().enumerate() {
            let name = format!("Show {label}");
            let chip = Chip::new(label).named(&name).count(count);
            if ui.chip_with(chip, *selected == i) {
                *selected = i;
            }
        }
    });
}
// end

// example: toggles
fn toggles(ui: &mut Ui<'_>, state: &mut State) {
    ui.wrapped(8.0, |ui| {
        for label in ["Spelling", "Autosave", "Line numbers", "Minimap"] {
            let on = state.flag(label);
            if ui.toggle_chip(label, *on) {
                *on = !*on;
            }
        }
    });
}
// end
