use crate::app::hosted::Ui;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::{Grid, Readout, Rect, Surface, Tile, Tone};

pub(super) const PAGE: Page = Page {
    id: "buttons",
    title: "Buttons",
    group: Group::Actions,
    icon: Icon::Complete,
    summary: "The 40-point capsules for a page's decisions. One primary per \
              page, for the action it exists for; `button` for the way out. \
              Where both appear together, use `footer`: it owns their order and widths.",
    api: &[
        "Ui::primary",
        "Ui::primary_unless",
        "Ui::button",
        "Ui::footer",
        "components::DialogFooter",
        "surface::Surface",
        "surface::Grid",
        "surface::Tile",
        "surface::Tone",
        "surface::Readout",
    ],
    egui: &[
        "components::button_primary",
        "components::button_secondary",
        "components::dialog_footer",
    ],
    accessibility: &[
        "The visible label is the accessible name, so it must say the action on its \
         own: \"Publish\", not \"OK\".",
        "Tab reaches each button and draws the shared focus ring; Enter and Space press it.",
        "A button that refuses stays where it is, can be reached, and says why.",
    ],
    playground: Some(playground),
    examples: &[
        Example {
            id: "pair",
            title: "Primary and secondary",
            about: "Fixed widths, for a row you lay out yourself.",
            run: Part(pair),
        },
        Example {
            id: "refused",
            title: "A button that says why not",
            about: "`primary_unless` takes the reason; without one it is pressed as usual.",
            run: Part(refused),
        },
        Example {
            id: "footer",
            title: "The foot of a form",
            about: "Right-aligned, widths derived from the labels. Prefer this for Save/Cancel.",
            run: Part(footer),
        },
        Example {
            id: "tiles",
            title: "A readout and tiles",
            about: "Placed by the page and sized by it, as on a calculator. MosaicOS draws \
                    the same ones without a desktop.",
            run: Part(tiles),
        },
    ],
    source: include_str!("buttons.rs"),
};

// example: pair
fn pair(ui: &mut Ui<'_>, state: &mut State) {
    let presses = state.count("presses", 0);
    ui.row(|ui| {
        if ui.primary(140.0, "Publish") {
            *presses += 1;
        }
        if ui.button(140.0, "Start over") {
            *presses = 0;
        }
    });
    ui.text(Token::Metadata, format!("Published {presses} times"));
}
// end

// example: refused
fn refused(ui: &mut Ui<'_>, state: &mut State) {
    let name = state.text("refused");
    ui.entry(240.0, name, "Project name", "Project name");
    let why = name.is_empty().then_some("Give the project a name first");
    if ui.primary_unless(why, 140.0, "Create") {
        name.clear();
    }
}
// end

// example: footer
fn footer(ui: &mut Ui<'_>, state: &mut State) {
    let said = state.text("footer said");
    let footer = ui.footer("Cancel", "Save changes");
    if footer.primary_clicked {
        *said = "Saved".into();
    }
    if footer.secondary_clicked {
        *said = "Cancelled".into();
    }
    ui.text(Token::Metadata, said.as_str());
}
// end

// example: tiles
fn tiles(ui: &mut Ui<'_>, state: &mut State) {
    let count = state.whole("tiles", 0);
    let room = ui.claim(320.0, 120.0);
    let line = Rect {
        height: 56.0,
        ..room
    };
    let shown = Readout {
        name: "Count",
        value: &count.to_string(),
        inset: 12.0,
        radius: 12.0,
        font_size: 22.0,
        min_font_size: 14.0,
    };
    ui.readout(line, shown);
    let grid = Grid {
        bounds: Rect {
            y: line.y + 64.0,
            ..line
        },
        columns: 2,
        rows: 1,
        gap: 8.0,
    };
    for (i, (label, step)) in [("−", -1), ("+", 1)].into_iter().enumerate() {
        let tile = Tile {
            label,
            tone: Tone::Accent,
            radius: 12.0,
            font_size: 22.0,
            selected: false,
        };
        if ui.tile(grid.cell(i, 0), tile) {
            *count += step;
        }
    }
}
// end

fn playground(ui: &mut Ui<'_>, state: &mut State) {
    ui.row(|ui| {
        ui.entry(200.0, state.text("label"), "Label", "Publish");
        let secondary = state.flag("secondary");
        let kinds = [("Primary", !*secondary), ("Secondary", *secondary)];
        if let Some(chosen) = ui.segments(&kinds) {
            *secondary = chosen == 1;
        }
    });
    ui.number("Width", state.whole("width", 140), 80..=320, "pt");
    let label = match state.text("label").as_str() {
        "" => "Publish".to_owned(),
        text => text.to_owned(),
    };
    let width = *state.whole("width", 140) as f32;
    if *state.flag("secondary") {
        ui.button(width, &label);
    } else {
        ui.primary(width, &label);
    }
}
