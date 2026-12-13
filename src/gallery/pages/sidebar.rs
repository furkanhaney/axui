use egui::Ui;

use crate::components::sidebar::{Sidebar, SidebarMode};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "sidebar",
    title: "Sidebar",
    group: Group::Navigation,
    icon: Icon::Sidebar,
    summary: "The app's own rail of places, at its left edge. Drag the edge to resize; \
              drag past the narrowest width for icons only, and further to hide it. \
              The width is shared by every app, so it is set once; the mode belongs \
              to each app. Use it for an app's pages, not for a tree of documents.",
    api: &[
        "components::sidebar::Sidebar",
        "components::sidebar::SidebarRows",
        "components::sidebar::SidebarResponse",
        "components::sidebar::SidebarMode",
        "components::sidebar::SidebarLayout",
        "components::sidebar::SidebarDrag",
        "components::sidebar::sidebar_file",
        "components::sidebar::Sidebar::toggle_hidden",
        "components::sidebar::SidebarRows::entry",
        "components::sidebar::SidebarRows::empty",
    ],
    accessibility: &[
        "Every row is a control named by its label, also in icons-only mode, where \
         the label becomes the tooltip.",
        "Once a row has keyboard focus, Up, Down, Home and End move between rows and \
         choose the row they land on.",
        "Right-clicking the edge, the hidden strip or the empty rail offers the three \
         modes, so no drag is needed; double-clicking the hidden strip opens it again.",
        "For the keyboard, give the app a command (View menu, Ctrl+B) that calls \
         `toggle_hidden`, which hides the sidebar or brings back the mode it had.",
        "In debug builds the sidebar panics if two `item` rows use the same icon; \
         `entry` rows, for a list of like things, may repeat one.",
    ],
    playground: None,
    examples: &[Example {
        id: "pages",
        title: "An app's pages",
        about: "Give the selected page, add one row per page, and act on `clicked`.",
        run: pages,
    }],
    source: include_str!("sidebar.rs"),
};

#[derive(Clone, Copy, PartialEq)]
enum Pages {
    Home,
    Search,
    Settings,
}

// example: pages
fn pages(ui: &mut Ui, state: &mut State) {
    let pages = [Pages::Home, Pages::Search, Pages::Settings];
    let selected = pages[*state.pick("pages")];
    ui.allocate_ui(egui::vec2(ui.available_width(), 200.0), |ui| {
        // An app writes `Sidebar::new(app_id).show(ctx, ...)`. The gallery keeps
        // its own file, so trying the drag here leaves your apps alone.
        let nav = Sidebar::new("gallery")
            .file(std::env::temp_dir().join("axui-gallery-sidebar.toml"))
            .show_inside(ui, selected, |rows| {
                rows.item(Pages::Home, "Home", Icon::House);
                rows.item(Pages::Search, "Search", Icon::Search);
                rows.item(Pages::Settings, "Settings", Icon::Gear);
            });
        if let Some(page) = nav.clicked {
            *state.pick("pages") = pages.iter().position(|p| *p == page).unwrap_or(0);
        }
        if nav.mode == SidebarMode::Hidden {
            ui.label("Double-click the strip to bring the sidebar back.");
        }
    });
}
// end
