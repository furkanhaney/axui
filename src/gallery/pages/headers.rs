use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::Ink;

pub(super) const PAGE: Page = Page {
    id: "headers",
    title: "Headers and rows",
    group: Group::Layout,
    icon: Icon::Tag,
    summary: "The small pieces of structure inside a page: its title, its sections, parts \
              that fold away, and rows. A row's parts are centered on its height; `wrapped` \
              goes on to the next line where one is full, and `trailing` fills from the far \
              end.",
    api: &[
        "Ui::title",
        "Ui::heading",
        "Ui::guide_title",
        "Ui::section",
        "Ui::section_long",
        "Ui::fold",
        "Ui::fold_with",
        "Ui::fold_noted",
        "Ui::fact",
        "Ui::separator",
        "Ui::group_rule",
        "Ui::space",
        "Ui::row",
        "Ui::row_top",
        "Ui::wrapped",
        "Ui::horizontal_wrapped",
        "Ui::trailing",
        "Ui::line",
        "Ui::beside",
        "Ui::stack",
        "Ui::column",
        "Ui::column_spaced",
        "Ui::centered",
        "Ui::grid",
        "Ui::striped_grid",
        "Ui::next_row",
        "Ui::region",
        "Ui::ruled",
        "Ui::sliding",
        "Ui::sliding_with_bar",
    ],
    egui: &[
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
        "Titles and sections are headings to a screen reader.",
        "A folding heading is one button that says whether it is open.",
        "The two halves of a `fact` are heard as one text: \"Size: 4 KB\".",
    ],
    playground: None,
    examples: &[
        Example {
            id: "titles",
            title: "Page and section titles",
            about: "One page title, then a heading for each section.",
            run: Part(titles),
        },
        Example {
            id: "folds",
            title: "Parts that fold away",
            about: "Your state says whether it is open. A note at the far end can say what is \
                    inside.",
            run: Part(folds),
        },
        Example {
            id: "facts",
            title: "Names and values",
            about: "One fact to a line; a grid where columns should line up.",
            run: Part(facts),
        },
        Example {
            id: "lane",
            title: "A row of controls",
            about: "A rule parts two groups; the last part stands at the far end.",
            run: Part(lane),
        },
        Example {
            id: "sideways",
            title: "A line that slides",
            about: "One line that may be wider than its room.",
            run: Part(sideways),
        },
    ],
    source: include_str!("headers.rs"),
};

// example: titles
fn titles(ui: &mut Ui<'_>, _state: &mut State) {
    ui.title("Preferences");
    ui.section("Appearance");
    ui.text(Token::Body, "Theme, density and text size.");
    ui.section("Privacy");
    ui.text(Token::Body, "What leaves this machine.");
}
// end

// example: folds
fn folds(ui: &mut Ui<'_>, state: &mut State) {
    ui.fold("Layers", state.flag("layers open"), |ui| {
        ui.text(Token::Body, "Background, grid, labels");
    });
    ui.fold_with("Entities", "3 hidden", state.flag("entities open"), |ui| {
        ui.text(Token::Body, "Doors, windows, stairs");
    });
    ui.fold_noted("Format", "PNG", state.flag("format open"), |ui| {
        ui.text(Token::Body, "PNG, JPEG or WebP");
    });
}
// end

// example: facts
fn facts(ui: &mut Ui<'_>, _state: &mut State) {
    ui.fact("Name", "Menabrea notes");
    ui.fact("Size", "4 KB");
    ui.separator();
    ui.striped_grid("sizes", 3, (32.0, 8.0), |ui| {
        for (name, pages, size) in [("Notes", "12", "4 KB"), ("Drafts", "140", "61 KB")] {
            ui.text(Token::Body, name);
            ui.text_in(Token::Body, pages, Ink::DIM);
            ui.text_in(Token::Body, size, Ink::DIM);
            ui.next_row();
        }
    });
}
// end

// example: lane
fn lane(ui: &mut Ui<'_>, state: &mut State) {
    let view = state.pick("lane view");
    ui.row(|ui| {
        if let Some(i) = ui.segments(&[("Grid", *view == 0), ("List", *view == 1)]) {
            *view = i;
        }
        ui.group_rule();
        ui.tool_button(Icon::ArrowDown, "Export", "Save a copy");
        ui.trailing(|ui| ui.text(Token::Metadata, "12 items"));
    });
}
// end

// example: sideways
fn sideways(ui: &mut Ui<'_>, _state: &mut State) {
    ui.sliding_with_bar("seasons", |ui| {
        ui.row(|ui| {
            for year in 2015..=2026 {
                for season in ["spring", "summer", "autumn"] {
                    ui.text(Token::Body, format!("{season} {year}"));
                }
            }
        });
    });
}
// end
