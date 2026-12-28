use crate::app::hosted::Ui;
use crate::components::table::{Column, SortValue, Table};
use crate::components::ChipKind;
use crate::design::icons::Icon;
use crate::design::typography::Token;
use crate::gallery::Run::Part;
use crate::gallery::{Example, Group, Page, State};
use crate::surface::Ink;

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
        "Ui::table",
        "components::table::Table",
        "components::table::Column",
        "components::table::SortValue",
        "components::table::TableResponse",
        "components::table::sorted_rows",
    ],
    egui: &[],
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
            about: "Numbers align right and sort largest first; click a row to select it. spread() has the columns share the page's width.",
            run: Part(sortable),
        },
        Example {
            id: "widgets",
            title: "Widgets in cells",
            about:
                "A cell is a part of the page: words, tags, buttons. A column without an order is unsorted().",
            run: Part(widgets),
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
fn sortable(ui: &mut Ui<'_>, state: &mut State) {
    let picked = state.pick("table.selected");
    let table = Table::new(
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
    .selected(Some(*picked))
    .spread();
    let value = |row: usize, column: usize| {
        let (name, distance, moons) = PLANETS[row];
        match column {
            0 => SortValue::text(name),
            1 => distance.into(),
            _ => moons.into(),
        }
    };
    let width = ui.width();
    ui.region(width, 260.0, |ui| {
        let shown = ui.table(table, PLANETS.len(), value, |ui, row, column| {
            let (name, distance, moons) = PLANETS[row];
            let words = match column {
                0 => name.to_owned(),
                1 => format!("{distance:.2}"),
                _ => moons.to_string(),
            };
            ui.text(Token::Body, words);
        });
        if let Some(row) = shown.clicked.or(shown.selected) {
            *picked = row;
        }
    });
}
// end

// example: widgets
fn widgets(ui: &mut Ui<'_>, state: &mut State) {
    let removed = state.flag("table.removed");
    let all = [("Text", true), ("Paint", true), ("Lines", false)];
    let rows = if *removed { &all[..2] } else { &all[..] };
    let table = Table::new(
        "gallery.apps",
        vec![
            Column::new("App", 140.0),
            Column::new("Tests", 110.0),
            Column::new("", 100.0).unsorted().fixed(),
        ],
    )
    .striped(true);
    let value = |row: usize, column: usize| match column {
        0 => SortValue::text(rows[row].0),
        _ => SortValue::from(u32::from(rows[row].1)),
    };
    let width = ui.width();
    ui.region(width, 170.0, |ui| {
        ui.table(table, rows.len(), value, |ui, row, column| {
            let (name, passes) = rows[row];
            match column {
                0 => ui.text(Token::Body, name),
                1 if passes => ui.tag("passing", Ink::GOOD),
                1 => ui.tag("failing", Ink::DANGER),
                _ if passes => {}
                _ => *removed |= ui.action_chip("Remove", ChipKind::Danger),
            }
        });
    });
}
// end
