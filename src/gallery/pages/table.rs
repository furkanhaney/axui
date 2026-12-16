use egui::Ui;

use crate::components::table::{Column, SortValue, Table};
use crate::design::icons::Icon;
use crate::design::palette;
use crate::gallery::{Example, Group, Page, State};

pub(super) const PAGE: Page = Page {
    id: "table",
    title: "Table",
    group: Group::Data,
    icon: Icon::SortAsc,
    summary: "Records with fields: a header that sorts on click (again to reverse) and \
              resizes by dragging a column's edge, over rows drawn only while in view. The \
              app keeps its data, gives each sortable cell a value, and draws a cell when \
              asked; the table sorts row numbers, never the data.",
    api: &[
        "components::table::Table",
        "components::table::Column",
        "components::table::SortValue",
        "components::table::TableResponse",
        "components::table::sorted_rows",
    ],
    accessibility: &[
        "Each header is a button named by its title and sort: \"Moons, sorted descending\".",
        "With a selection, Up and Down move it and bring the row into view.",
        "Cells are the app's own widgets and carry their own names.",
    ],
    playground: None,
    examples: &[
        Example {
            id: "sortable",
            title: "Sortable, selectable",
            about: "Numbers align right and sort largest first; click a row to select it.",
            run: sortable,
        },
        Example {
            id: "widgets",
            title: "Widgets in cells",
            about:
                "A cell is a Ui: labels, pills, buttons. A column without an order is unsorted().",
            run: widgets,
        },
    ],
    source: include_str!("table.rs"),
};

const PLANETS: [(&str, f64, u32); 6] = [
    ("Mercury", 0.39, 0),
    ("Venus", 0.72, 0),
    ("Earth", 1.0, 1),
    ("Mars", 1.52, 2),
    ("Jupiter", 5.2, 95),
    ("Saturn", 9.5, 146),
];

// example: sortable
fn sortable(ui: &mut Ui, state: &mut State) {
    let picked = state.pick("table.selected");
    let selected = (*picked < PLANETS.len()).then_some(*picked);
    ui.set_height(260.0);
    let response = Table::new(
        "gallery.planets",
        vec![
            Column::new("Planet", 160.0),
            Column::new("Distance (AU)", 120.0)
                .right()
                .descending_first(),
            Column::new("Moons", 90.0).right().descending_first(),
        ],
    )
    .sort(1, false)
    .selected(selected)
    .show(
        ui,
        PLANETS.len(),
        |row, col| {
            let (name, au, moons) = PLANETS[row];
            match col {
                0 => SortValue::text(name),
                1 => au.into(),
                _ => moons.into(),
            }
        },
        |ui, row, col| {
            let (name, au, moons) = PLANETS[row];
            match col {
                0 => ui.label(name),
                1 => ui.label(format!("{au:.2}")),
                _ => ui.label(moons.to_string()),
            };
        },
    );
    if let Some(row) = response.clicked.or(response.selected) {
        *picked = row;
    }
}
// end

// example: widgets
fn widgets(ui: &mut Ui, state: &mut State) {
    let removed = state.flag("table.removed");
    let pal = palette::current();
    let rows: Vec<(&str, bool)> = [("Text", true), ("Paint", true), ("Lines", false)]
        .into_iter()
        .filter(|(name, _)| !(*removed && *name == "Lines"))
        .collect();
    ui.set_height(170.0);
    Table::new(
        "gallery.apps",
        vec![
            Column::new("App", 140.0),
            Column::new("Tests", 110.0),
            Column::new("", 90.0).unsorted().fixed(),
        ],
    )
    .striped(true)
    .show(
        ui,
        rows.len(),
        |row, col| match col {
            0 => SortValue::text(rows[row].0),
            _ => SortValue::from(u32::from(rows[row].1)),
        },
        |ui, row, col| {
            let (name, ok) = rows[row];
            match col {
                0 => {
                    ui.label(name);
                }
                1 => {
                    let (text, color) = if ok {
                        ("passing", pal.ok)
                    } else {
                        ("failing", pal.danger)
                    };
                    ui.colored_label(color, text);
                }
                _ => {
                    if !ok && ui.small_button("Remove").clicked() {
                        *removed = true;
                    }
                }
            }
        },
    );
}
// end
