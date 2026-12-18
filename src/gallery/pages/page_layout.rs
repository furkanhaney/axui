use egui::Ui;

use crate::components as kit;
use crate::components::panel_surface::{PanelCaps, PanelVerb};
use crate::components::shell::{Facet, Place, ShellEvent, ShellState};
use crate::design::icons::Icon;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "page-layout",
    title: "Page layout",
    group: Group::Layout,
    icon: Icon::Select,
    summary: "The skeleton of a whole window: a body, bands above and below it, rails beside \
              it, and the row shape every band uses. `page::top`, `left`, `body` and their \
              `_framed` twins wrap egui's panels, so they claim the window itself and \
              cannot be shown inside this page; `row_start` and `row_end` work anywhere. \
              `panel_surface` tracks which panels the user hid or folded, and `shell` \
              draws the places-and-filters band.",
    api: &[
        "components::page::body",
        "components::page::body_framed",
        "components::page::body_themed",
        "components::page::scroll_body",
        "components::page::scroll_column",
        "components::page::rows_body",
        "components::page::rows_column",
        "components::page::list_body",
        "components::page::list_column",
        "components::page::List",
        "components::page::MARGIN",
        "components::page::top",
        "components::page::top_framed",
        "components::page::bottom",
        "components::page::bottom_framed",
        "components::page::left",
        "components::page::left_framed",
        "components::page::right",
        "components::page::right_framed",
        "components::page::row_start",
        "components::page::row_end",
        "components::panel_surface::declare",
        "components::panel_surface::state",
        "components::panel_surface::apply",
        "components::panel_surface::hidden",
        "components::panel_surface::snapshot",
        "components::panel_surface::restore",
        "components::panel_surface::PanelCaps",
        "components::panel_surface::PanelVerb",
        "components::panel_surface::PanelState",
        "components::shell::band",
        "components::shell::navigation_band",
        "components::shell::Facet",
        "components::shell::Place",
        "components::shell::ShellState",
        "components::shell::ShellEvent",
        "components::chrome::show_app_name",
        "components::chrome::show_app_name_pref",
        "components::scroll::install_style",
    ],
    accessibility: &[
        "`page` functions add no semantics of their own; they are egui panels, so what \
         the band holds carries the names.",
        "A shell band's place tabs draw only an icon; each `Place::label` is its accessible \
         name and hover help.",
        "The shell mark is a button named by the app name when one is given.",
        "`panel_surface::apply` refuses a verb the panel never declared, and `hidden` lists \
         every hidden panel with its title so a host can always offer a way back.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "scrolling",
            title: "One scrollbar, at the edge",
            about: "`scroll_column` (and `scroll_body`, its window form) keeps the bar on the body's right edge and the margin and width cap inside.",
            run: scrolling,
        },
        Example {
            id: "long_list",
            title: "A long list under its header",
            about: "`rows_column` (and `rows_body`) lays out only the rows in view, with the header inside the same scroll, so the bar still runs the full height.",
            run: long_list,
        },
        Example {
            id: "lists_and_more",
            title: "Lists among other content",
            about: "`list_column` (and `list_body`) gives one closure a `List`: draw anything through it, and call `rows` for each long list.",
            run: lists_and_more,
        },
        Example {
            id: "rows",
            title: "Leading and trailing clusters",
            about: "`row_start` and `row_end` fill a band; the first widget of `row_end` sits at the edge.",
            run: rows,
        },
        Example {
            id: "panels",
            title: "Hide and restore registry",
            about: "A panel declares what it allows, verbs change its state, and `hidden` feeds a restore list.",
            run: panels,
        },
        Example {
            id: "shell",
            title: "Shell band",
            about: "`navigation_band` shows the app mark, a facet filter and place tabs.",
            run: shell,
        },
        Example {
            id: "chrome",
            title: "Title bar name preference",
            about: "The fleet preference that decides whether the app name sits beside the mark.",
            run: chrome,
        },
    ],
    source: include_str!("page_layout.rs"),
};

// example: rows
fn rows(ui: &mut Ui, state: &mut State) {
    let said = state.text("page-layout said");
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_width(ui.available_width());
        kit::page::row_start(ui, |ui| {
            ui.strong("Project");
            kit::page::row_end(ui, |ui| {
                if kit::chip(ui, "Share", kit::ChipKind::Neutral).clicked() {
                    *said = "Share".into();
                }
                if kit::chip(ui, "Save", kit::ChipKind::Neutral).clicked() {
                    *said = "Save".into();
                }
            });
        });
    });
    ui.label(format!("Last: {said}"));
}
// end

// example: panels
fn panels(ui: &mut Ui, state: &mut State) {
    let ids = [("gallery-layers", "Layers"), ("gallery-notes", "Notes")];
    for (id, title) in ids {
        kit::panel_surface::declare(kit::labels::Id(id), title, PanelCaps::layout());
    }
    for (id, title) in ids {
        let hidden = kit::panel_surface::state(id).hidden == Some(true);
        ui.horizontal(|ui| {
            ui.label(format!(
                "{title}: {}",
                if hidden { "hidden" } else { "shown" }
            ));
            if kit::chip(ui, "Hide", kit::ChipKind::Neutral).clicked() {
                kit::panel_surface::apply(id, PanelVerb::Hide);
            }
            if kit::chip(ui, "Close", kit::ChipKind::Danger).clicked() {
                let allowed = kit::panel_surface::apply(id, PanelVerb::Close);
                *state.flag("page-layout refused") = !allowed;
            }
        });
    }
    if *state.flag("page-layout refused") {
        ui.label("Close refused: this panel never declared it.");
    }
    ui.separator();
    for panel in kit::panel_surface::hidden() {
        if panel.id.starts_with("gallery-")
            && kit::chip(
                ui,
                &format!("Restore {}", panel.title),
                kit::ChipKind::Neutral,
            )
            .clicked()
        {
            kit::panel_surface::apply(&panel.id, PanelVerb::Show);
        }
    }
    if kit::chip(ui, "Save layout, then reset", kit::ChipKind::Neutral).clicked() {
        let saved = kit::panel_surface::snapshot();
        kit::panel_surface::restore(saved);
    }
}
// end

// example: shell
fn shell(ui: &mut Ui, state: &mut State) {
    let places = [
        Place {
            icon: Icon::Layers,
            label: "Library",
        },
        Place {
            icon: Icon::Gear,
            label: "Settings",
        },
    ];
    let facets = [Facet::new(
        "Kind",
        vec!["All".into(), "Photos".into(), "Video".into()],
    )];
    let mut shown = ShellState::new(*state.pick("page-layout place"));
    shown.picks = vec![*state.count("page-layout facet", 0)];
    let width = ui.available_width();
    let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, kit::shell::HEIGHT));
    ui.allocate_rect(rect, egui::Sense::hover());
    let mut band = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .id_salt("page-layout band"),
    );
    match kit::shell::navigation_band(
        &mut band,
        (Icon::Image, "Gallery"),
        &facets,
        &places,
        &mut shown,
    ) {
        ShellEvent::Place(at) => *state.pick("page-layout place") = at,
        ShellEvent::Facet(_, option) => *state.count("page-layout facet", 0) = option,
        _ => {}
    }
    let place = *state.pick("page-layout place");
    let facet = *state.count("page-layout facet", 0);
    ui.label(format!("Place {place}, filter {facet}"));
}
// end

// example: chrome
fn chrome(ui: &mut Ui, state: &mut State) {
    let schema = crate::app::prefs::PrefSchema {
        app: "_fleet",
        prefs: vec![kit::chrome::show_app_name_pref()],
    };
    let mut store = crate::app::prefs::Store::ephemeral(schema);
    let flag = state.flag("page-layout name");
    let desc = kit::labels::Desc("Name beside the mark");
    if kit::switch_row_flat(ui, *flag, "Show app names in title bars", desc, None) {
        *flag = !*flag;
    }
    store.set_bool(kit::chrome::SHOW_APP_NAME_KEY, *flag);
    let on = kit::chrome::show_app_name(&store);
    ui.label(format!("show_app_name reads {on}"));
}
// end

// example: scrolling
fn scrolling(ui: &mut Ui, _state: &mut State) {
    let size = egui::vec2(ui.available_width(), 200.0);
    ui.allocate_ui(size, |ui| {
        ui.set_min_size(size);
        kit::page::scroll_column(ui, "gallery-scroll", Some(320.0), |ui| {
            for n in 1..=12 {
                ui.label(format!("Row {n}"));
            }
        });
    });
}
// end

// example: long_list
fn long_list(ui: &mut Ui, _state: &mut State) {
    let size = egui::vec2(ui.available_width(), 200.0);
    ui.allocate_ui(size, |ui| {
        ui.set_min_size(size);
        kit::page::rows_column(
            ui,
            "gallery-rows",
            Some(320.0),
            |ui| {
                ui.label("10,000 rows; only the visible ones are laid out.");
            },
            18.0,
            10_000,
            |ui, range| {
                for n in range {
                    ui.label(format!("Row {}", n + 1));
                }
            },
        );
    });
}
// end

// example: lists_and_more
fn lists_and_more(ui: &mut Ui, state: &mut State) {
    let size = egui::vec2(ui.available_width(), 200.0);
    ui.allocate_ui(size, |ui| {
        ui.set_min_size(size);
        kit::page::list_column(ui, "gallery-list", Some(320.0), |list| {
            let short = state.flag("short-list");
            if list.button("Toggle").clicked() {
                *short = !*short;
            }
            let count = if *short { 50 } else { 5_000 };
            list.rows(18.0, count, |ui, range| {
                for n in range {
                    ui.label(format!("Row {} of {count}", n + 1));
                }
            });
            list.label("After the list.");
        });
    });
}
// end
