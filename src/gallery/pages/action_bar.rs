use crate::app::hosted::{Context, Ui};
use crate::components::shell::Facet;
use crate::components::ToolbarActionKind;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Window;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "action-bar",
    title: "Action bar",
    group: Group::Navigation,
    icon: Icon::Search,
    summary: "The band over a page's content holding its search and actions, with a \
              hairline beneath. The sidebar runs the app's full height and the bar sits \
              beside it, over the content only: draw the sidebar, then the bar, then the \
              body. Search comes first and stops at 480 pt; actions follow it in \
              the order drawn. A page with nothing to search or do has no bar. \
              `filter_band` is for a page of data: a search with a sheet of filters.",
    api: &[
        "Context::action_bar",
        "Context::search_bar",
        "Ui::search",
        "Context::filter_band",
        "components::shell::Facet",
        "components::shell::ShellState",
        "components::shell::ShellEvent",
    ],
    egui: &[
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
    examples: &[
        Example {
            id: "words",
            title: "Search and a main action",
            about: "One search, then the page's main action marked with the accent.",
            run: Window(words),
        },
        Example {
            id: "filters",
            title: "Search and filters",
            about: "Each filter is a question with one answer; the first means all.",
            run: Window(filters),
        },
    ],
    source: include_str!("action_bar.rs"),
};

const WORDS: [&str; 5] = ["apple", "bridge", "candle", "dream", "engine"];

fn found(ui: &mut Ui<'_>, query: &str) {
    for word in WORDS.into_iter().filter(|word| word.contains(query)) {
        ui.text(Token::Body, word);
    }
}

// example: words
fn words(ctx: &Context<'_>, state: &mut State) {
    let mut added = false;
    ctx.action_bar("words", |ui| {
        ui.search(state.text("words"), "Search words", false);
        let kind = ToolbarActionKind::Selected;
        added = ui.tool(Icon::Plus, "Add words", "Add words to the list", kind);
    });
    if added {
        *state.flag("added") = true;
    }
    ctx.scroll_column("words", 640.0, |ui| found(ui, state.text("words")));
}
// end

// example: filters
fn filters(ctx: &Context<'_>, state: &mut State) {
    let options = ["All", "Nouns", "Verbs"].map(str::to_owned).to_vec();
    let facets = [Facet::new("Kind", options)];
    let filters = state.filters();
    ctx.filter_band(Icon::Search, &facets, filters, &Default::default());
    ctx.scroll_column("filtered", 640.0, |ui| found(ui, &filters.query));
}
// end
