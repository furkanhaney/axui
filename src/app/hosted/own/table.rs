//! The data table, to the look and the rules of `components::table`, which
//! also sorts its rows.
use super::brush::Brush;
use super::controls::focus_ring;
use super::core::{id, Id, Kind};
use super::flow::{Flow, Way};
use super::icons;
use super::nests::in_sight;
use super::pane::Pane;
use super::said::Role;
use super::scroll::{self, Bar, Ways};
use crate::app::hosted::backend::Parts;
use crate::app::hosted::{Cursor, Key, Shortcut};
use crate::components::table::{sorted_rows, Column, SortValue, Table, TableResponse};
use crate::design::icons::Icon;
use crate::design::{palette, typography::Token};
use crate::surface::{Point, Rect};

const HEADER: f32 = 30.0;
/// The space inside a cell, each side.
const PAD: f32 = 8.0;
/// The width of the place a column is dragged by.
const GRIP: f32 = 8.0;
const ARROW: f32 = 12.0;
/// The rows it shows at least, in a page that scrolls.
const LEAST: usize = 4;

/// What a table keeps between frames.
#[derive(Clone, Default)]
pub struct Memory {
    sort: Option<(usize, bool)>,
    widths: Vec<f32>,
}

/// Draws one cell: its row and column are the page's own numbers.
type Cell<'c> = &'c mut dyn FnMut(&mut dyn Parts, usize, usize);

pub fn show(
    pane: &mut Pane<'_>,
    table: &Table<'_>,
    rows: usize,
    key: &mut dyn FnMut(usize, usize) -> SortValue,
    cell: Cell<'_>,
) -> TableResponse {
    let core = pane.core;
    let own = id(table.id, "table");
    let columns = &table.columns;
    let mut memory = core
        .with(|s| s.tables.get(&own).cloned())
        .unwrap_or_else(|| Memory {
            sort: table.sort,
            widths: Vec::new(),
        });
    if memory.widths.len() != columns.len() {
        memory.widths = columns.iter().map(|c| c.width).collect();
    }
    memory.sort = memory.sort.filter(|(column, _)| *column < columns.len());
    let order = sorted_rows(rows, memory.sort, key);
    let mut out = TableResponse::default();
    let mut reveal = None;
    if let Some(selected) = table.selected {
        if let Some(to) = step(pane, &order, selected) {
            out.selected = Some(order[to]);
            reveal = Some(to);
        }
    }

    // Below what a page shows it still has a few rows' height.
    let least = HEADER + table.row_height * order.len().min(LEAST) as f32;
    let left = pane.left();
    let height = if pane.flow.left().height.is_finite() {
        left.height
    } else {
        left.height.max(least)
    };
    let room = Rect { height, ..left };
    let (widths, spread) = table.fitted(&memory.widths, room.width);
    let wide: f32 = widths.iter().sum();
    let ways = Ways {
        across: true,
        down: false,
        bar: Bar::Plain,
        sticks: false,
    };
    // Sideways scrolling, for columns wider than the room, moves the header
    // and the rows together.
    let mut all = |pane: &mut Pane<'_>| {
        let view = pane.clip.width.max(1.0);
        let head = pane.flow.place(wide.max(view), HEADER);
        let titles = id(own, "titles");
        let drags = core.group(titles, Role::Row, "", head, || {
            pane.tell(titles, |said| said.cell = Some((0, None)));
            header(pane, own, columns, &widths, &mut memory, head)
        });
        let body = Rect {
            y: head.bottom(),
            height: (room.bottom() - head.bottom()).max(0.0),
            ..head
        };
        let list = List {
            own,
            columns,
            widths: &widths,
            order: &order,
            height: table.row_height,
            selected: out.selected.or(table.selected.flatten()),
            striped: table.striped,
            reveal,
        };
        list.show(pane, body, &mut out, cell);
        if drags.iter().any(|by| *by != 0.0) {
            memory.widths = table.dragged(widths.clone(), spread, &drags);
        }
    };
    let group = id(own, "table");
    core.group(group, Role::Table, "", room, || {
        // The titles are a row, too.
        let size = (rows + 1, columns.len());
        pane.tell(group, |said| said.table = Some(size));
        scroll::show(pane, id(own, "across"), room, ways, &mut all);
    });
    pane.flow.place(room.width, room.height);
    out.sort = memory.sort;
    core.with(|s| s.tables.insert(own, memory));
    out
}

/// Up and Down move the selection when no control has the keys. Answers its
/// new place in the order shown.
fn step(pane: &Pane<'_>, order: &[usize], selected: Option<usize>) -> Option<usize> {
    let last = order.len().checked_sub(1)?;
    let (up, down) = pane.core.with(|s| {
        if s.focused() || !s.in_front() || !pane.enabled {
            return (false, false);
        }
        let mut took = |key| s.take_key(&Shortcut::Plain, key);
        (took(Key::ArrowUp), took(Key::ArrowDown))
    });
    let at = selected.and_then(|row| order.iter().position(|&r| r == row));
    match (at, up, down) {
        (_, false, false) => None,
        (None, _, true) => Some(0),
        (None, true, _) => Some(last),
        (Some(at), _, true) => Some((at + 1).min(last)),
        (Some(at), true, _) => Some(at.saturating_sub(1)),
    }
}

/// The columns' titles. A click sorts, and an edge is dragged: answers how far
/// each was.
fn header(
    pane: &mut Pane<'_>,
    own: Id,
    columns: &[Column<'_>],
    widths: &[f32],
    memory: &mut Memory,
    head: Rect,
) -> Vec<f32> {
    let pal = palette::current();
    let brush = pane.brush();
    let mut x = head.x;
    let mut drags = vec![0.0; columns.len()];
    for (i, column) in columns.iter().enumerate() {
        let rect = Rect {
            x,
            width: widths[i],
            ..head
        };
        x = rect.right();
        let sorted = memory.sort.filter(|(at, _)| *at == i).map(|(_, down)| down);
        let state = match sorted {
            Some(true) => ", sorted descending",
            Some(false) => ", sorted ascending",
            None => "",
        };
        let name = format!("{}{state}", column.title);
        let kind = if column.sortable {
            Kind::Button
        } else {
            Kind::Label
        };
        let response = pane.sense_as(id(own, ("head", i)), rect, kind, &name, !column.sortable);
        let bright = sorted.is_some() || response.hover.is_some();
        title(
            &brush,
            rect,
            column,
            sorted,
            if bright { pal.fg } else { pal.fg_dim },
        );
        focus_ring(&brush, rect, 0.0, &response);
        if column.sortable && response.activated() {
            memory.sort = Some((i, sorted.map_or(column.descending_first, |down| !down)));
            pane.core.with(|s| s.out.unsettled = true);
        }
    }
    // Over the titles, which touch.
    let mut x = head.x;
    for (i, column) in columns.iter().enumerate() {
        let rect = Rect {
            x,
            width: widths[i],
            ..head
        };
        x = rect.right();
        if column.resizable {
            drags[i] = grip(pane, id(own, ("grip", i)), rect);
        }
    }
    let y = head.bottom() - 0.5;
    brush.line(
        Point::new(head.x, y),
        Point::new(head.right(), y),
        1.0,
        pal.edge,
    );
    drags
}

fn title(
    brush: &Brush<'_>,
    rect: Rect,
    column: &Column<'_>,
    sorted: Option<bool>,
    ink: palette::Color,
) {
    let inside = brush.within(rect);
    let run = brush.lay_out(Token::Caption.into(), column.title, None);
    let (left, right) = (rect.x + PAD, rect.right() - PAD);
    let (words, arrow) = if column.right {
        let shift = if sorted.is_some() { ARROW + 4.0 } else { 0.0 };
        (right - shift - run.width, right - ARROW)
    } else {
        (left, left + run.width + 4.0)
    };
    let middle = rect.center().y;
    inside.put(&run, Point::new(words, middle - run.height / 2.0), ink);
    if let Some(down) = sorted {
        let icon = if down { Icon::SortDesc } else { Icon::SortAsc };
        let at = Point::new(arrow + ARROW / 2.0, middle);
        icons::draw(&inside, Rect::centered(at, ARROW, ARROW), icon, ink);
    }
}

/// The place a column's right edge is dragged by. Answers how far it was.
fn grip(pane: &mut Pane<'_>, own: Id, column: Rect) -> f32 {
    let middle = Point::new(column.right(), column.center().y);
    let rect = Rect::centered(middle, GRIP, column.height);
    let response = pane.sense_as(own, rect, Kind::Label, "", false);
    if response.hover.is_none() && response.drag.is_none() {
        return 0.0;
    }
    pane.show_cursor(rect, Cursor::ResizeAcross);
    let (from, to) = (
        Point::new(middle.x, column.y + 6.0),
        Point::new(middle.x, column.bottom() - 6.0),
    );
    pane.brush().line(from, to, 1.0, palette::current().fg_dim);
    response.drag.map_or(0.0, |_| pane.core.with(|s| s.moved.0))
}

struct List<'l> {
    own: Id,
    columns: &'l [Column<'l>],
    widths: &'l [f32],
    order: &'l [usize],
    height: f32,
    selected: Option<usize>,
    striped: bool,
    /// The place in the order to bring into sight.
    reveal: Option<usize>,
}
impl List<'_> {
    fn show(&self, pane: &mut Pane<'_>, room: Rect, out: &mut TableResponse, cell: Cell<'_>) {
        let own = id(self.own, "down");
        // The bar stays at the edge of what is seen of a wide table.
        let seen = Rect {
            width: room.width.min(pane.clip.right() - room.x),
            ..room
        };
        scroll::show(pane, own, seen, Ways::down(Bar::Plain), &mut |pane| {
            let total = self.height * self.order.len() as f32;
            let all = pane.flow.place(room.width, total);
            if let Some(place) = self.reveal {
                let row = self.row(all, place);
                pane.core.with(|s| s.reveal = Some(row));
            }
            for place in in_sight(all.y, self.height, self.order.len(), pane.clip) {
                self.line(pane, place, self.row(all, place), out, cell);
            }
        });
    }

    fn row(&self, all: Rect, place: usize) -> Rect {
        Rect {
            y: all.y + place as f32 * self.height,
            height: self.height,
            ..all
        }
    }

    fn line(
        &self,
        pane: &mut Pane<'_>,
        place: usize,
        rect: Rect,
        out: &mut TableResponse,
        cell: Cell<'_>,
    ) {
        let row = self.order[place];
        let own = id(self.own, ("row", row));
        // Not a stop for Tab: Up and Down walk the rows.
        let response = pane.sense_as(own, rect, Kind::Label, "", false);
        pane.core.with(|s| s.mark(Some(self.selected == Some(row))));
        pane.tell(own, |said| {
            said.role = Some(Role::Row);
            said.presses = true;
            // The first is the titles'.
            said.cell = Some((place + 1, None));
        });
        let pal = palette::current();
        let ground = if self.selected == Some(row) {
            Some(pal.selected_ground())
        } else if response.hover.is_some() {
            Some(pal.hover_ground())
        } else {
            (self.striped && place % 2 == 1).then_some(pal.well)
        };
        let brush = pane.brush();
        if let Some(ground) = ground {
            brush.fill(rect, 0.0, ground);
        }
        let y = rect.bottom() - 0.5;
        brush.line(
            Point::new(rect.x, y),
            Point::new(rect.right(), y),
            0.5,
            pal.edge,
        );
        let here = |on: bool| on.then_some(row);
        out.hovered = out.hovered.or(here(response.hover.is_some()));
        out.clicked = out.clicked.or(here(response.click.is_some()));
        out.double_clicked = out.double_clicked.or(here(response.double));
        out.secondary_clicked = out
            .secondary_clicked
            .or(here(response.other_click.is_some()));
        pane.core
            .inside(own, || self.cells(pane, (own, place), rect, cell));
    }

    fn cells(&self, pane: &Pane<'_>, (own, place): (Id, usize), rect: Rect, cell: Cell<'_>) {
        let row = self.order[place];
        let mut x = rect.x;
        for (i, (column, &width)) in self.columns.iter().zip(self.widths).enumerate() {
            let whole = Rect { x, width, ..rect };
            x += width;
            let inside = Rect {
                x: whole.x + PAD,
                width: (width - 2.0 * PAD).max(0.0),
                ..whole
            };
            let way = if column.right { Way::Back } else { Way::Across };
            let flow = Flow::new(inside, way, false, &[self.height]);
            let clip = super::brush::overlap(whole, pane.clip);
            let mut part = Pane::new(pane.core, id(own, i), flow, pane.enabled).clipped(clip);
            let own = id(own, ("cell", i));
            pane.core.group(own, Role::Cell, "", whole, || {
                pane.tell(own, |said| said.cell = Some((place + 1, Some(i))));
                cell(&mut part, row, i);
            });
        }
    }
}
