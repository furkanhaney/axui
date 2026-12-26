use crate::app::hosted::{Context, Key, Shortcut, Thing};
use crate::components::menu::{Item, MenuRow};
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Window;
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
        "Context::sidebar",
        "Context::sidebar_things",
        "Context::sidebar_touched",
        "app::hosted::Thing",
        "Context::toggle_sidebar",
        "Context::sidebar_file",
    ],
    egui: &[
        "components::sidebar::Sidebar",
        "components::sidebar::SidebarRows",
        "components::sidebar::SidebarResponse",
        "components::sidebar::SidebarMode",
        "components::sidebar::SIDEBAR",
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
         modes, so no drag is needed; clicking the hidden strip opens it again.",
        "For the keyboard, give the app a command (View menu, Ctrl+B) that calls \
         `toggle_sidebar`, which hides the sidebar or brings back the mode it had.",
        "In debug builds the sidebar panics if two places use the same icon; \
         `sidebar_things`, for a list of like things, may repeat one.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "pages",
            title: "An app's pages",
            about: "Say which page is open and list them all. The answer is the one chosen. \
                    Ctrl+B hides the sidebar.",
            run: Window(pages),
        },
        Example {
            id: "things",
            title: "A list of like things",
            about: "Notes, feeds or accounts, which share icons and may sit under one another.",
            run: Window(things),
        },
        Example {
            id: "touched",
            title: "Things with a menu",
            about: "Sheets or notes that are renamed and deleted where they are listed: the \
                    secondary button opens a menu, and a double click does what is done most.",
            run: Window(touched),
        },
    ],
    source: include_str!("sidebar.rs"),
};

/// Whose sidebar the examples draw: it remembers its mode by this.
const APP_ID: &str = "axui.gallery";

// example: pages
fn pages(ctx: &Context<'_>, state: &mut State) {
    let places = [
        (0, "Home", Icon::House),
        (1, "Search", Icon::Search),
        (2, "Settings", Icon::Gear),
    ];
    let page = state.pick("pages");
    if ctx.consume(Shortcut::Command, Key::B) {
        ctx.toggle_sidebar(APP_ID);
    }
    if let Some(chosen) = ctx.sidebar(APP_ID, *page, &places) {
        *page = chosen;
    }
    ctx.scroll_column("page", 640.0, |ui| ui.title(places[*page].1));
}
// end

// example: things
fn things(ctx: &Context<'_>, state: &mut State) {
    let thing = |label, icon, depth| Thing { label, icon, depth };
    let notes = [
        thing("Garden", Icon::Folder, 0),
        thing("Seeds", Icon::TextDoc, 1),
        thing("Watering", Icon::TextDoc, 1),
        thing("Recipes", Icon::Folder, 0),
    ];
    let open = state.pick("things");
    if let Some(chosen) = ctx.sidebar_things(APP_ID, Some(*open), &notes, "No notes yet") {
        *open = chosen;
    }
    ctx.scroll_column("page", 640.0, |ui| {
        ui.title(notes[*open].label);
        ui.text(Token::Body, "What the note says.");
    });
}
// end

// example: touched
fn touched(ctx: &Context<'_>, state: &mut State) {
    let names = ["Budget", "Trips"];
    let sheets = names.map(|label| Thing {
        label,
        icon: Icon::Grid,
        depth: 0,
    });
    let menu = [
        Item::Row(MenuRow::new("rename", "Rename")),
        Item::Row(MenuRow::new("delete", "Delete")),
    ];
    let menus = [&menu[..]; 2];
    let open = state.pick("sheets");
    let touched = ctx.sidebar_touched(APP_ID, Some(*open), &sheets, &menus, "");
    let mut said = String::new();
    if let Some((sheet, how)) = touched {
        *open = sheet;
        if how.double_clicked {
            said = format!("Rename {}", names[sheet]);
        } else if let Some(row) = how.chosen {
            said = format!("{row}: {}", names[sheet]);
        }
    }
    let title = names[*open];
    if !said.is_empty() {
        *state.text("sheet said") = said;
    }
    let said = state.text("sheet said").clone();
    ctx.scroll_column("page", 640.0, |ui| {
        ui.title(title);
        ui.text(Token::Body, &said);
    });
}
// end
