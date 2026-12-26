use crate::app::hosted::{Context, OpenTab, Ui};
use crate::components::tabs::{HorizontalTabAction, TabCommand, TabMenu};
use crate::design::file_icons::FileIcon;
use crate::design::icons::Icon;
use crate::gallery::Run::{Part, Window};
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "tabs",
    title: "Tabs",
    group: Group::Navigation,
    icon: Icon::Layers,
    summary: "Two kinds of tab. `document_tabs` is a scrolling rail of open documents under \
              the title bar, which can be unsaved, closed and reordered. `segments` and `tab` \
              are a few words in a row that switch between views of one thing.",
    api: &[
        "Context::document_tabs",
        "Context::document_tabs_with_add",
        "app::hosted::OpenTab",
        "app::hosted::OpenTab::closed_by",
        "components::tabs::TabMenu",
        "components::tabs::TabCommand",
        "components::tabs::TabRailResponse",
        "components::tabs::HorizontalTabAction",
        "Ui::segments",
        "Ui::tab",
    ],
    egui: &[
        "components::tabs::horizontal_tabs",
        "components::tabs::horizontal_tabs_with_context",
        "components::tabs::horizontal_tabs_with_add",
        "components::tabs::window_tabs",
        "components::tabs::window_tabs_with_add",
        "components::tabs::horizontal_tabs_with_menu",
        "components::tabs::window_tabs_with_menu",
        "components::tabs::tab_menu",
        "components::tabs::tab_menu_items",
        "components::tabs::HorizontalTab",
        "components::tabs::TabMark",
        "components::menu::tabs",
    ],
    accessibility: &[
        "Each document tab is a toggle named by its label, with \", modified\" added \
         when unsaved; its close mark is a separate control named \"Close <label>\".",
        "The right-click menu opens and moves by keyboard like every other menu; rows that \
         would do nothing are greyed.",
        "Long labels are cut and show the full text on hover.",
        "Segments announce which of them is chosen.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "documents",
            title: "Open documents",
            about: "Choose, close and drag tabs. The menu's commands come back with the tab \
                    they were given on; `OpenTab::closed_by` says which tabs one closes.",
            run: Window(documents),
        },
        Example {
            id: "views",
            title: "Views of one thing",
            about: "The answer is the index of the segment clicked.",
            run: Part(views),
        },
    ],
    source: include_str!("tabs.rs"),
};

// example: documents
fn documents(ctx: &Context<'_>, state: &mut State) {
    let names = ["main.rs", "notes.md", "photo.jpg", "Cargo.toml"];
    let closed = |state: &mut State, i: usize| *state.count("tabs closed", 0) & (1 << i) != 0;
    let open: Vec<usize> = (0..names.len()).filter(|&i| !closed(state, i)).collect();
    let selected = *state.pick("tabs selected");
    let tabs: Vec<OpenTab<'_>> = open
        .iter()
        .map(|&i| OpenTab {
            label: names[i],
            selected: i == selected,
            dirty: i == 1,
            mark: Some(FileIcon::for_file(names[i])),
        })
        .collect();
    let menu = TabMenu {
        duplicate: false,
        close_saved: true,
    };
    let rail = ctx.document_tabs("documents", &tabs, menu);
    let mut close = Vec::new();
    match rail.action {
        Some(HorizontalTabAction::Select(at)) => *state.pick("tabs selected") = open[at],
        Some(HorizontalTabAction::Close(at)) => {
            close = OpenTab::closed_by(TabCommand::Close, at, &tabs)
        }
        _ => {}
    }
    if let Some((at, command)) = rail.command {
        close = OpenTab::closed_by(command, at, &tabs);
    }
    for at in close {
        *state.count("tabs closed", 0) |= 1 << open[at];
    }
    ctx.scroll_column("page", 640.0, |ui| {
        if open.contains(&selected) {
            ui.title(names[selected]);
        } else if ui.primary(180.0, "Open them again") {
            *state.count("tabs closed", 0) = 0;
        }
    });
}
// end

// example: views
fn views(ui: &mut Ui<'_>, state: &mut State) {
    let view = state.pick("view");
    let views = ["Day", "Week", "Month"];
    let options: Vec<(&str, bool)> = (0..3).map(|i| (views[i], *view == i)).collect();
    ui.row(|ui| {
        if let Some(chosen) = ui.segments(&options) {
            *view = chosen;
        }
    });
}
// end
