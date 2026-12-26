use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "nav-rows",
    title: "Sidebar rows",
    group: Group::Navigation,
    icon: Icon::House,
    summary: "The 38 pt rows that fill a rail. An app's page rail should use \
              `Context::sidebar`, which draws these rows for it. Use `nav_item` for places, \
              where each icon tells the rows apart, and `list_item_with` for a sequence of \
              like things (documents, search hits), where the icon says what kind of \
              thing a row is.",
    api: &[
        "Ui::nav_item",
        "Ui::nav_row",
        "app::hosted::Row",
        "Ui::list_item",
        "Ui::list_item_with",
        "Ui::list_item_noted",
        "Ui::list_row",
        "Ui::list_row_with",
    ],
    egui: &[
        "components::nav_item",
        "components::nav_item_icon",
        "components::nav_item_icon_collapsible",
        "components::nav_item_icon_collapsible_response",
        "components::list_item_icon",
    ],
    accessibility: &[
        "Every row is a clickable control named by its label, also when folded to \
         an icon (the label then becomes the tooltip).",
        "In debug builds a rail panics if two places use the same icon; list rows \
         have no such rule.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "rail",
            title: "Places",
            about: "Each place gets its own icon, so the rail is quick to scan.",
            run: Part(rail),
        },
        Example {
            id: "folded",
            title: "A rail that folds",
            about: "The same rows shrink to icons; the label moves to the tooltip. The row \
                    also says when it is pointed at, for warming data before a click.",
            run: Part(folded),
        },
        Example {
            id: "list",
            title: "Like things",
            about: "An icon may repeat, and a note can stand at the far end.",
            run: Part(list),
        },
    ],
    source: include_str!("nav_rows.rs"),
};

// example: rail
fn rail(ui: &mut Ui<'_>, state: &mut State) {
    let selected = state.pick("rail");
    let places = [
        ("Home", Icon::House),
        ("Search", Icon::Search),
        ("Settings", Icon::Gear),
    ];
    ui.column(220.0, |ui| {
        for (i, (label, icon)) in places.into_iter().enumerate() {
            if ui.nav_item(icon, label, *selected == i) {
                *selected = i;
            }
        }
    });
}
// end

// example: folded
fn folded(ui: &mut Ui<'_>, state: &mut State) {
    let narrow = state.flag("narrow");
    ui.switch("Folded", "Show only the icons", narrow);
    let narrow = *narrow;
    let mut pointed = "Point at a row";
    ui.column(if narrow { 56.0 } else { 220.0 }, |ui| {
        let places = [("Projects", Icon::Folder), ("Tasks", Icon::Checklist)];
        for (i, (label, icon)) in places.into_iter().enumerate() {
            let row = ui.nav_row(icon, label, *state.pick("folded") == i, narrow);
            if row.clicked {
                *state.pick("folded") = i;
            }
            if row.pointed {
                pointed = label;
            }
        }
    });
    ui.text(Token::Metadata, pointed);
}
// end

// example: list
fn list(ui: &mut Ui<'_>, state: &mut State) {
    let selected = state.pick("list");
    let files = [
        ("notes.md", Icon::TextDoc, "4 KB"),
        ("todo.md", Icon::TextDoc, "1 KB"),
        ("photos", Icon::Folder, "128 files"),
    ];
    for (i, (label, icon, note)) in files.into_iter().enumerate() {
        if ui.list_item_noted(icon, label, note, *selected == i) {
            *selected = i;
        }
    }
}
// end
