use egui::Ui;

use crate::components as kit;
use crate::components::Overflow;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "headers",
    title: "Headers and rows",
    group: Group::Layout,
    icon: Icon::Tag,
    summary: "The small pieces of structure inside a page: a page title, section titles, \
              fold headers for panels, and the two row shapes (label and value, and a \
              fixed-height control lane). Use them instead of a bare `ui.horizontal`, \
              which never wraps and never centers.",
    api: &[
        "components::page_header",
        "components::section_header",
        "components::fold_header",
        "components::fold_header_sized",
        "components::fold_section",
        "components::label_value_row",
        "components::label_value_row_at",
        "components::control_row",
        "components::control_row_w",
        "components::band_group_rule",
        "components::ellipsize",
    ],
    accessibility: &[
        "Fold headers are painted, so they carry the whole affordance as a toggle \
         widget: the title and whether it is open.",
        "Both columns of a label/value row are real labels, read in order by screen \
         readers; a cut value keeps the full text as hover text.",
        "`control_row` panics in debug builds if a tenant is taller than the row, so a \
         clipped control is caught on the first frame.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "titles",
            title: "Page and section titles",
            about: "One page title, then accent-ticked section headers.",
            run: titles,
        },
        Example {
            id: "folds",
            title: "Fold headers",
            about: "Each returns whether the body should be drawn; `fold_section` \
                    remembers its own state.",
            run: folds,
        },
        Example {
            id: "facts",
            title: "Label and value rows",
            about: "Wrap keeps the whole value; Cut keeps rows one line tall in a list.",
            run: facts,
        },
        Example {
            id: "lane",
            title: "A control lane",
            about: "Children are centered in a fixed-height row; a rule separates \
                    groups.",
            run: lane,
        },
        Example {
            id: "cut",
            title: "Ellipsize",
            about: "Cut text on a character boundary and owe the reader the full string.",
            run: cut,
        },
    ],
    source: include_str!("headers.rs"),
};

// example: titles
fn titles(ui: &mut Ui, _state: &mut State) {
    kit::page_header(ui, "Preferences");
    ui.add_space(8.0);
    kit::section_header(ui, "Appearance");
    ui.label("Theme, density and text size.");
    ui.add_space(8.0);
    kit::section_header(ui, "Privacy");
    ui.label("What leaves this machine.");
}
// end

// example: folds
fn folds(ui: &mut Ui, state: &mut State) {
    let layers = state.flag("layers open");
    if kit::fold_header(ui, layers, "LAYERS", Some("3 visible".to_string())) {
        ui.label("Background, grid, labels");
    }
    let roomy = state.flag("roomy open");
    if kit::fold_header_sized(ui, roomy, "ENTITIES", None, 28.0) {
        ui.label("A roomier row for settings-style pages");
    }
    if kit::fold_section(
        ui,
        kit::labels::Id("docs-folds-section"),
        "REMEMBERED",
        None,
    ) {
        ui.label("Open by default; the fold survives restarts.");
    }
}
// end

// example: facts
fn facts(ui: &mut Ui, _state: &mut State) {
    let path = "/home/ada/projects/analytical-engine/notes/drafts/2026/translation-of-menabrea-with-annotations-and-corrections.md";
    kit::label_value_row(ui, "Name", "Menabrea notes");
    kit::label_value_row(ui, "Path (wrapped)", path);
    kit::label_value_row_at(ui, Token::Metadata, "Path (cut)", path, Overflow::Cut);
}
// end

// example: lane
fn lane(ui: &mut Ui, state: &mut State) {
    let view = state.pick("lane view");
    kit::control_row(ui, 32.0, |ui| {
        for (i, label) in ["Grid", "List"].into_iter().enumerate() {
            if kit::band_chip(ui, label, *view == i) {
                *view = i;
            }
        }
        kit::band_group_rule(ui);
        kit::chip(ui, "Export", kit::ChipKind::Neutral);
    });
    kit::control_row_w(ui, 160.0, 32.0, |ui| {
        ui.label("A narrower lane");
    });
}
// end

// example: cut
fn cut(ui: &mut Ui, state: &mut State) {
    let width = state.number("cut width", 160.0);
    ui.add(egui::Slider::new(width, 40.0..=300.0).text("width"));
    let title = "Bone Marrow Cytology, second review";
    let (shown, was_cut) = kit::ellipsize(ui.painter(), Token::Body, title, *width as f32);
    let label = ui.label(shown);
    if was_cut {
        label.on_hover_text(title);
    }
}
// end
