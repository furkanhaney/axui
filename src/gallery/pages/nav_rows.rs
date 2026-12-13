use egui::Ui;

use crate::components as kit;
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "nav-rows",
    title: "Sidebar rows",
    group: Group::Navigation,
    icon: Icon::House,
    summary: "The 38 pt rows that fill a sidebar. An app's page rail should use the \
              Sidebar component, which draws these rows for it. Use nav rows for a rail of places, \
              where each icon tells the rows apart, and list rows for a sequence of \
              like things (documents, search hits), where the icon says what kind of \
              thing a row is.",
    api: &[
        "components::nav_item",
        "components::nav_item_icon",
        "components::nav_item_icon_collapsible",
        "components::nav_item_icon_collapsible_response",
        "components::list_item_icon",
    ],
    accessibility: &[
        "Every row is a clickable control named by its label, also when collapsed to \
         an icon (the label then becomes the hover tooltip).",
        "In debug builds a nav rail panics if two rows use the same icon; list rows \
         have no such rule.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "plain",
            title: "Text rows",
            about: "Rows without icons; indent nests a row under its parent.",
            run: plain,
        },
        Example {
            id: "rail",
            title: "Rail with icons",
            about: "Each place gets its own icon, so the rail is scannable.",
            run: rail,
        },
        Example {
            id: "collapsed",
            title: "Collapsible rail",
            about: "The same rows shrink to icons; the label moves to the tooltip.",
            run: collapsed,
        },
        Example {
            id: "response",
            title: "Hover intent",
            about: "The response form exposes hover, for warming data before a click.",
            run: response,
        },
        Example {
            id: "list",
            title: "List of like things",
            about: "list_item_icon repeats an icon per kind, with no distinct-icon rule.",
            run: list,
        },
    ],
    source: include_str!("nav_rows.rs"),
};

// example: plain
fn plain(ui: &mut Ui, state: &mut State) {
    let selected = state.pick("plain");
    for (i, (label, indent)) in [
        ("Library", 0.0),
        ("Recent", 12.0),
        ("Starred", 12.0),
        ("Trash", 0.0),
    ]
    .into_iter()
    .enumerate()
    {
        if kit::nav_item(ui, label, *selected == i, indent) {
            *selected = i;
        }
    }
}
// end

// example: rail
fn rail(ui: &mut Ui, state: &mut State) {
    let selected = state.pick("rail");
    let places = [
        ("Home", Icon::House),
        ("Search", Icon::Search),
        ("Settings", Icon::Gear),
    ];
    for (i, (label, icon)) in places.into_iter().enumerate() {
        if kit::nav_item_icon(ui, label, Some(icon), *selected == i, 0.0) {
            *selected = i;
        }
    }
}
// end

// example: collapsed
fn collapsed(ui: &mut Ui, state: &mut State) {
    let narrow = *state.flag("narrow");
    let selected = state.pick("collapsed");
    let places = [
        ("Home", Icon::House),
        ("Search", Icon::Search),
        ("Settings", Icon::Gear),
    ];
    let mut toggle = false;
    ui.horizontal(|ui| {
        if kit::band_chip(ui, "Collapsed", narrow) {
            toggle = true;
        }
    });
    ui.allocate_ui(egui::vec2(if narrow { 56.0 } else { 220.0 }, 0.0), |ui| {
        for (i, (label, icon)) in places.into_iter().enumerate() {
            if kit::nav_item_icon_collapsible(ui, label, Some(icon), *selected == i, 0.0, narrow) {
                *selected = i;
            }
        }
    });
    if toggle {
        *state.flag("narrow") = !narrow;
    }
}
// end

// example: response
fn response(ui: &mut Ui, state: &mut State) {
    let mut hovered = None;
    let places = [("Projects", Icon::Folder), ("Tasks", Icon::Checklist)];
    for (i, (label, icon)) in places.into_iter().enumerate() {
        let resp = kit::nav_item_icon_collapsible_response(
            ui,
            label,
            Some(icon),
            *state.pick("response") == i,
            0.0,
            false,
        );
        if resp.hovered() {
            hovered = Some(label);
        }
        if resp.clicked() {
            *state.pick("response") = i;
        }
    }
    ui.label(match hovered {
        Some(label) => format!("About to open {label}"),
        None => "Hover a row".to_owned(),
    });
}
// end

// example: list
fn list(ui: &mut Ui, state: &mut State) {
    let selected = state.pick("list");
    let files = [
        ("notes.md", Icon::TextDoc),
        ("todo.md", Icon::TextDoc),
        ("photos", Icon::Folder),
        ("archive", Icon::Folder),
    ];
    for (i, (label, icon)) in files.into_iter().enumerate() {
        if kit::list_item_icon(ui, label, Some(icon), *selected == i, 0.0).clicked() {
            *selected = i;
        }
    }
}
// end
