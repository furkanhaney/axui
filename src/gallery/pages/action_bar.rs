use egui::Ui;

use crate::components::ActionBar;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "action-bar",
    title: "Action bar",
    group: Group::Navigation,
    icon: Icon::Search,
    summary: "The band over a page's content holding its search and actions, with a \
              hairline beneath. The sidebar runs the app's full height and the bar sits \
              beside it, over the content only: draw the sidebar, then the bar, then the \
              central panel. Search comes first and stops at 480 pt; actions follow it in \
              the order added. A page with nothing to search or do has no bar.",
    api: &[
        "components::action_bar::ActionBar",
        "components::action_bar::ActionBarUi",
        "components::action_bar::SEARCH_MAX_WIDTH",
        "components::action_bar::SEARCH_MIN_WIDTH",
    ],
    accessibility: &[
        "The search field is named by its label, which is also its placeholder.",
        "Every action is a button named by its visible label.",
    ],
    playground: None,
    examples: &[Example {
        id: "words",
        title: "Search and a main action",
        about: "One search, then the page's main action marked with the accent.",
        run: words,
    }],
    source: include_str!("action_bar.rs"),
};

// example: words
fn words(ui: &mut Ui, state: &mut State) {
    let mut added = false;
    ui.allocate_ui(egui::vec2(ui.available_width(), 60.0), |ui| {
        ActionBar::new("gallery").show_inside(ui, |bar| {
            bar.search(state.text("words"), "Search words");
            added = bar.primary(Icon::Plus, "Add words").clicked();
        });
    });
    if added {
        *state.flag("added") = true;
    }
}
// end
