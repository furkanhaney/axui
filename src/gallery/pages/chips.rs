use egui::Ui;

use crate::components as kit;
use crate::components::labels::A11y;
use crate::components::ChipKind;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "chips",
    title: "Chips and pills",
    group: Group::Actions,
    icon: Icon::Polygon,
    summary: "Small controls for toolbars and filter bands. A chip is a compact action \
              (26 pt); band chips and segmented tabs are toggles that read as pressed \
              when selected.",
    api: &[
        "components::chip",
        "components::chip_named",
        "components::ChipKind",
        "components::band_chip",
        "components::band_chip_named",
        "components::choice_pill",
        "components::segmented_tab",
    ],
    accessibility: &[
        "Toggles announce their selected state, not just their label.",
        "A named variant's accessible name must contain the visible word (WCAG 2.5.3); \
         a mismatch panics before painting.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "actions",
            title: "Action chips",
            about: "Neutral for ordinary actions; Danger stays quiet until hovered.",
            run: actions,
        },
        Example {
            id: "filters",
            title: "Filter band",
            about: "One band chip per filter; the caller decides what is selected.",
            run: filters,
        },
        Example {
            id: "segments",
            title: "Segmented tabs",
            about: "Switch between views of the same content.",
            run: segments,
        },
        Example {
            id: "named",
            title: "A longer accessible name",
            about: "A short visible word, a descriptive name for screen readers.",
            run: named,
        },
    ],
    source: include_str!("chips.rs"),
};

// example: actions
fn actions(ui: &mut Ui, _state: &mut State) {
    ui.horizontal(|ui| {
        kit::chip(ui, "Reveal", ChipKind::Neutral);
        kit::chip(ui, "Verified", ChipKind::Success);
        kit::chip(ui, "Clear", ChipKind::Danger);
    });
}
// end

// example: filters
fn filters(ui: &mut Ui, state: &mut State) {
    let selected = state.pick("filter");
    ui.horizontal(|ui| {
        for (i, label) in ["All", "Apps", "Tools", "Games"].into_iter().enumerate() {
            if kit::band_chip(ui, label, *selected == i) {
                *selected = i;
            }
        }
    });
}
// end

// example: segments
fn segments(ui: &mut Ui, state: &mut State) {
    let view = state.pick("view");
    ui.horizontal(|ui| {
        for (i, label) in ["Day", "Week", "Month"].into_iter().enumerate() {
            if kit::segmented_tab(ui, label, *view == i) {
                *view = i;
            }
        }
    });
}
// end

// example: named
fn named(ui: &mut Ui, state: &mut State) {
    let shown = state.flag("show completed");
    if kit::band_chip_named(ui, "Completed", A11y("Show completed"), *shown) {
        *shown = !*shown;
    }
}
// end
