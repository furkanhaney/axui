use egui::Ui;

use crate::components as kit;
use crate::components::menu;
use crate::components::tabs::{HorizontalTab, HorizontalTabAction, TabMark};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "tabs",
    title: "Tabs",
    group: Group::Navigation,
    icon: Icon::Layers,
    summary: "Two kinds of tab. Work tabs (horizontal_tabs) are a scrolling rail of open \
              documents that can be dirty, closed and reordered. Page tabs \
              (menu::tabs) are a few segments in a title bar that choose a place in \
              an app. window_tabs is the work-tab rail for a window strip and needs \
              a title bar; here it is shown as it looks, without the window.",
    api: &[
        "components::tabs::horizontal_tabs",
        "components::tabs::horizontal_tabs_with_context",
        "components::tabs::horizontal_tabs_with_add",
        "components::tabs::window_tabs",
        "components::tabs::window_tabs_with_add",
        "components::tabs::horizontal_tabs_with_menu",
        "components::tabs::window_tabs_with_menu",
        "components::tabs::tab_menu",
        "components::tabs::tab_menu_items",
        "components::tabs::TabMenu",
        "components::tabs::TabCommand",
        "components::tabs::TabRailResponse",
        "components::tabs::HorizontalTab",
        "components::tabs::TabMark",
        "components::tabs::HorizontalTabAction",
        "components::menu::tabs",
    ],
    accessibility: &[
        "Each work tab is a toggle named by its label, with \", modified\" added \
         when dirty; its close mark is a separate control named \"Close <label>\".",
        "The add button is a separate control named by the text you pass \
         (\"New tab\").",
        "The right-click menu is the shared context menu, so it opens and moves \
         by keyboard like every other menu; rows that would do nothing are greyed.",
        "Long labels are ellipsized and show the full text on hover.",
        "Page tabs are segmented toggles announcing their selected state.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "work",
            title: "Work tabs",
            about: "Select and close tabs; the action says which one was hit.",
            run: work,
        },
        Example {
            id: "marks",
            title: "Marks and dirty state",
            about: "An icon or badge identifies the kind; the dot marks unsaved work.",
            run: marks,
        },
        Example {
            id: "menu",
            title: "Tab menu",
            about: "The standard right-click menu: Duplicate (optional), Close, Close Others, \
                    Close to the Right, Close Saved (optional), Close All.",
            run: menu,
        },
        Example {
            id: "context",
            title: "Context menu",
            about: "The hook gets each tab's response for an app-owned right-click menu.",
            run: context,
        },
        Example {
            id: "add",
            title: "Add button",
            about: "A + right after the last tab; it stays pinned at the end when tabs overflow.",
            run: add,
        },
        Example {
            id: "window",
            title: "Window strip",
            about: "window_tabs hides the scrollbar so it fits a title bar.",
            run: window,
        },
        Example {
            id: "pages",
            title: "Page tabs",
            about: "menu::tabs draws segments in a band and returns the clicked id.",
            run: pages,
        },
    ],
    source: include_str!("tabs.rs"),
};

// example: work
fn work(ui: &mut Ui, state: &mut State) {
    let names = ["main.rs", "lib.rs", "Cargo.toml"];
    let closed = state.pick("closed");
    let open: Vec<usize> = (0..names.len())
        .filter(|i| *closed & (1 << i) == 0)
        .collect();
    let selected = state.pick("selected");
    let tabs: Vec<HorizontalTab> = open
        .iter()
        .map(|&i| HorizontalTab::new(names[i], *selected == i))
        .collect();
    match kit::tabs::horizontal_tabs(ui, "work", &tabs) {
        Some(HorizontalTabAction::Select(at)) => *state.pick("selected") = open[at],
        Some(HorizontalTabAction::Close(at)) => *state.pick("closed") |= 1 << open[at],
        _ => {}
    }
    if open.is_empty() {
        ui.label("All tabs closed. Reload the page to reset.");
    }
}
// end

// example: marks
fn marks(ui: &mut Ui, state: &mut State) {
    let selected = state.pick("marks");
    let blue = egui::Color32::from_rgb(90, 140, 220);
    let tabs = [
        HorizontalTab::new("report.md", *selected == 0)
            .mark(TabMark::Icon(Icon::TextDoc), blue)
            .dirty(true),
        HorizontalTab::new("data.json", *selected == 1).mark(TabMark::Badge("{}"), blue),
        HorizontalTab::new("Pinned", *selected == 2).closable(false),
    ];
    if let Some(HorizontalTabAction::Select(at)) = kit::tabs::horizontal_tabs(ui, "marks", &tabs) {
        *selected = at;
    }
}
// end

// example: menu
fn menu(ui: &mut Ui, state: &mut State) {
    let names = ["one", "two", "three", "four"];
    let copies = *state.pick("copies");
    let closed = state.pick("menu-closed");
    let open: Vec<usize> = (0..names.len() + copies)
        .filter(|i| *closed & (1 << i) == 0)
        .collect();
    let label = |i: usize| names.get(i).copied().unwrap_or("copy");
    let tabs: Vec<HorizontalTab> = open
        .iter()
        .map(|&i| HorizontalTab::new(label(i), false).dirty(i == 1))
        .collect();
    let menu = kit::tabs::TabMenu {
        duplicate: true,
        close_saved: true,
    };
    let rail = kit::tabs::horizontal_tabs_with_menu(ui, "menu", &tabs, None, menu);
    match rail.command {
        Some((_, kit::tabs::TabCommand::Duplicate)) if copies < 4 => *state.pick("copies") += 1,
        Some((at, command)) => {
            for target in command.targets(at, &tabs) {
                *state.pick("menu-closed") |= 1 << open[target];
            }
        }
        None => {}
    }
    ui.label("Right-click a tab. \"two\" has unsaved work, so Close Saved keeps it.");
}
// end

// example: context
fn context(ui: &mut Ui, state: &mut State) {
    let selected = state.pick("context");
    let names = ["inbox", "drafts", "sent"];
    let tabs: Vec<HorizontalTab> = names
        .iter()
        .enumerate()
        .map(|(i, name)| HorizontalTab::new(name, *selected == i))
        .collect();
    let action = kit::tabs::horizontal_tabs_with_context(ui, "context", &tabs, |i, resp| {
        resp.context_menu(|ui| {
            ui.label(format!("Actions for {}", names[i]));
        });
    });
    if let Some(HorizontalTabAction::Select(at)) = action {
        *selected = at;
    }
    ui.label("Right-click a tab.");
}
// end

// example: add
fn add(ui: &mut Ui, state: &mut State) {
    let count = *state.pick("count") + 1;
    let selected = state.pick("added");
    let names: Vec<String> = (1..=count).map(|n| format!("Page {n}")).collect();
    let tabs: Vec<HorizontalTab> = names
        .iter()
        .enumerate()
        .map(|(i, name)| HorizontalTab::new(name, *selected == i).closable(false))
        .collect();
    match kit::tabs::horizontal_tabs_with_add(ui, "add", &tabs, "New tab") {
        Some(HorizontalTabAction::Select(at)) => *selected = at,
        Some(HorizontalTabAction::Add) => {
            *selected = count;
            *state.pick("count") += 1;
        }
        _ => {}
    }
}
// end

// example: window
fn window(ui: &mut Ui, state: &mut State) {
    let selected = state.pick("window");
    let tabs = [
        HorizontalTab::new("Notes", *selected == 0).closable(false),
        HorizontalTab::new("Calendar", *selected == 1).closable(false),
        HorizontalTab::new("Mail", *selected == 2).closable(false),
    ];
    if let Some(HorizontalTabAction::Select(at)) = kit::tabs::window_tabs(ui, "window", &tabs) {
        *selected = at;
    }
}
// end

// example: pages
fn pages(ui: &mut Ui, state: &mut State) {
    let current = state.text("page");
    if current.is_empty() {
        *current = "overview".to_owned();
    }
    let tabs = [
        menu::Tab::new("overview", "Overview", current == "overview"),
        menu::Tab::new("activity", "Activity", current == "activity"),
        menu::Tab::new("settings", "Settings", current == "settings"),
    ];
    let band = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 32.0));
    ui.allocate_rect(band, egui::Sense::hover());
    if let Some(id) = menu::tabs(ui, band, &tabs) {
        *state.text("page") = id;
    }
}
// end
