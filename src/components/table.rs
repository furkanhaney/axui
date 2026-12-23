//! The data table: a header of columns over rows, for any page that lists
//! records with fields. One implementation of what every app's table needs:
//!
//! - a header whose columns sort on click (again to reverse), with the
//!   direction shown;
//! - columns resized by dragging their right edge;
//! - only the rows in view drawn, so ten thousand cost what thirty do;
//! - hover and selection grounds, a hairline per row, optional stripes;
//! - Up and Down moving the selection, when the table has one;
//! - sort and widths remembered per table id for the session.
//!
//! The app keeps its data. It says how many rows there are, gives each
//! sortable cell a [`SortValue`], and draws a cell when asked, into a `Ui`
//! bounded by that cell. Row numbers are always the app's own (`0..rows`);
//! the table sorts a list of them, never the data.
use std::hash::Hash;

use egui::{Align, CursorIcon, Id, Key, Layout, Pos2, Rect, Sense, Stroke, Ui, Vec2};

use crate::components::a11y_label;
use crate::design::icons::{draw_icon, Icon};
use crate::design::palette;
use crate::design::typography::Token;

/// Room inside a cell, each side.
const CELL_PAD: f32 = 8.0;
/// The grab zone for resizing, centred on a column's right edge.
const GRIP: f32 = 8.0;

/// One column: its title, starting width and behaviour.
#[derive(Clone, Debug)]
pub struct Column<'a> {
    pub(crate) title: &'a str,
    pub(crate) width: f32,
    pub(crate) min_width: f32,
    pub(crate) right: bool,
    pub(crate) sortable: bool,
    pub(crate) resizable: bool,
    pub(crate) descending_first: bool,
}

impl<'a> Column<'a> {
    /// A sortable, resizable column, left-aligned, `width` points wide.
    #[must_use]
    pub fn new(title: &'a str, width: f32) -> Self {
        Self {
            title,
            width,
            min_width: 28.0,
            right: false,
            sortable: true,
            resizable: true,
            descending_first: false,
        }
    }

    /// Right-align the title and the cell's layout: for numbers.
    #[must_use]
    pub fn right(mut self) -> Self {
        self.right = true;
        self
    }

    /// Not sortable: pictures, actions, anything without an order.
    #[must_use]
    pub fn unsorted(mut self) -> Self {
        self.sortable = false;
        self
    }

    /// Not resizable.
    #[must_use]
    pub fn fixed(mut self) -> Self {
        self.resizable = false;
        self
    }

    /// The first click sorts largest first: counts, scores, dates.
    #[must_use]
    pub fn descending_first(mut self) -> Self {
        self.descending_first = true;
        self
    }

    /// The narrowest a drag can make it (28 by default).
    #[must_use]
    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }
}

/// What a cell sorts by. Numbers before text; [`SortValue::Empty`] always
/// last, whichever way the column is sorted.
#[derive(Clone, Debug, PartialEq)]
pub enum SortValue {
    Num(f64),
    Text(String),
    Empty,
}

impl SortValue {
    /// Text compared without case.
    #[must_use]
    pub fn text(s: &str) -> Self {
        Self::Text(s.to_lowercase())
    }

    fn rank(&self) -> u8 {
        match self {
            Self::Num(_) => 0,
            Self::Text(_) => 1,
            Self::Empty => 2,
        }
    }

    fn cmp_values(&self, other: &Self) -> std::cmp::Ordering {
        match (self, other) {
            (Self::Num(a), Self::Num(b)) => a.total_cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

macro_rules! sort_num {
    ($($t:ty),*) => {$(
        impl From<$t> for SortValue {
            fn from(n: $t) -> Self {
                Self::Num(n as f64)
            }
        }
    )*};
}
sort_num!(i32, i64, u32, u64, usize, f32, f64);

impl From<&str> for SortValue {
    fn from(s: &str) -> Self {
        Self::text(s)
    }
}

impl From<String> for SortValue {
    fn from(s: String) -> Self {
        Self::text(&s)
    }
}

impl<T: Into<SortValue>> From<Option<T>> for SortValue {
    fn from(v: Option<T>) -> Self {
        v.map_or(Self::Empty, Into::into)
    }
}

/// `rows` row numbers in display order: by `key` on column `sort.0`,
/// descending if `sort.1`, empties last, ties in row order.
#[must_use]
pub fn sorted_rows(
    rows: usize,
    sort: Option<(usize, bool)>,
    mut key: impl FnMut(usize, usize) -> SortValue,
) -> Vec<usize> {
    let Some((col, descending)) = sort else {
        return (0..rows).collect();
    };
    let mut keyed: Vec<(SortValue, usize)> = (0..rows).map(|r| (key(r, col), r)).collect();
    keyed.sort_by(|(a, ra), (b, rb)| {
        let empties = (a == &SortValue::Empty).cmp(&(b == &SortValue::Empty));
        let order = if descending {
            b.cmp_values(a)
        } else {
            a.cmp_values(b)
        };
        empties.then(order).then(ra.cmp(rb))
    });
    keyed.into_iter().map(|(_, r)| r).collect()
}

/// What the table keeps between frames, per id.
#[derive(Clone, Debug, Default)]
struct Memory {
    sort: Option<(usize, bool)>,
    widths: Vec<f32>,
    /// Set once: the app's starting sort is applied only the first time.
    started: bool,
    /// A display position to bring into view (after a key press).
    reveal: Option<usize>,
}

/// What happened in the table this frame. Rows are the app's row numbers.
#[derive(Clone, Debug, Default)]
pub struct TableResponse {
    pub clicked: Option<usize>,
    pub double_clicked: Option<usize>,
    pub secondary_clicked: Option<usize>,
    pub hovered: Option<usize>,
    /// The selection after Up or Down, when the table has a selection and
    /// one was pressed this frame.
    pub selected: Option<usize>,
    /// The sort in force: column and whether descending.
    pub sort: Option<(usize, bool)>,
}

/// A data table. Build it with [`Table::new`], then [`Table::show`].
pub struct Table<'a> {
    pub(crate) id: Id,
    pub(crate) columns: Vec<Column<'a>>,
    pub(crate) row_height: f32,
    pub(crate) sort: Option<(usize, bool)>,
    pub(crate) selected: Option<Option<usize>>,
    pub(crate) striped: bool,
}

impl<'a> Table<'a> {
    #[must_use]
    pub fn new(id_salt: impl Hash, columns: Vec<Column<'a>>) -> Self {
        Self {
            id: Id::new(("axui.table", id_salt)),
            columns,
            row_height: 32.0,
            sort: None,
            selected: None,
            striped: false,
        }
    }

    /// Row height in points (32 by default).
    #[must_use]
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// The sort the table opens with: `column`, and whether descending. A
    /// person's own click replaces it for the rest of the session.
    #[must_use]
    pub fn sort(mut self, column: usize, descending: bool) -> Self {
        self.sort = Some((column, descending));
        self
    }

    /// The selected row, or none: makes the table selectable, with a
    /// selected ground and Up/Down to move.
    #[must_use]
    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.selected = Some(row);
        self
    }

    /// Alternate rows on a faint ground.
    #[must_use]
    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }

    /// Draw `rows` rows. `key(row, column)` gives a sortable cell's value;
    /// `cell(ui, row, column)` draws one cell into a `Ui` bounded by it,
    /// laid out left to right (right to left in a [`Column::right`] column)
    /// and centred vertically. A cell that paints rather than adds widgets
    /// gets the whole cell as `ui.max_rect()`.
    pub fn show(
        self,
        ui: &mut Ui,
        rows: usize,
        key: impl FnMut(usize, usize) -> SortValue,
        mut cell: impl FnMut(&mut Ui, usize, usize),
    ) -> TableResponse {
        let pal = palette::current();
        let ctx = ui.ctx().clone();
        let mut mem: Memory = ctx.data_mut(|d| d.get_temp(self.id)).unwrap_or_default();
        if !mem.started {
            mem.sort = self.sort;
            mem.started = true;
        }
        if mem.widths.len() != self.columns.len() {
            mem.widths = self.columns.iter().map(|c| c.width).collect();
        }
        if mem.sort.is_some_and(|(c, _)| c >= self.columns.len()) {
            mem.sort = None;
        }
        let order = sorted_rows(rows, mem.sort, key);
        let mut out = TableResponse::default();

        // Up and Down move a selection, unless a field has the keys.
        if let Some(selected) = self.selected {
            if ctx.memory(|m| m.focused().is_none()) && !order.is_empty() {
                let step = ui.input_mut(|i| {
                    if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                        1
                    } else if i.consume_key(egui::Modifiers::NONE, Key::ArrowUp) {
                        -1
                    } else {
                        0
                    }
                });
                if step != 0 {
                    let at = selected.and_then(|s| order.iter().position(|&r| r == s));
                    let next = match at {
                        None if step > 0 => 0,
                        None => order.len() - 1,
                        Some(p) => p.saturating_add_signed(step).min(order.len() - 1),
                    };
                    out.selected = Some(order[next]);
                    mem.reveal = Some(next);
                }
            }
        }
        let selected = out.selected.or(self.selected.flatten());

        let widths = mem.widths.clone();
        let content_w: f32 = widths.iter().sum();
        let row_w = content_w.max(ui.available_width());
        let header_h = 30.0;
        let mut new_sort = None;
        let mut drags: Vec<(usize, f32)> = Vec::new();
        let reveal = mem.reveal.take();
        let row_h = self.row_height;

        // Sideways scrolling only when the columns are wider than the room.
        let wide = content_w > ui.available_width();
        let mut body = |ui: &mut Ui| {
            // Each row lies right below the one before it, and the first below
            // the header.
            let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
            // Header.
            let (head, _) = ui.allocate_exact_size(Vec2::new(row_w, header_h), Sense::hover());
            let mut x = head.left();
            for (k, col) in self.columns.iter().enumerate() {
                let r =
                    Rect::from_min_size(Pos2::new(x, head.top()), Vec2::new(widths[k], header_h));
                x += widths[k];
                let sense = if col.sortable {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let resp = ui.interact(r, self.id.with(("head", k)), sense);
                let active = mem.sort.filter(|(c, _)| *c == k).map(|(_, d)| d);
                let color = if active.is_some() || (col.sortable && resp.hovered()) {
                    pal.fg
                } else {
                    pal.fg_dim
                };
                let inner = r.shrink2(Vec2::new(CELL_PAD, 0.0));
                let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                let galley =
                    p.layout_no_wrap(col.title.to_owned(), Token::Caption.font_id(), color);
                let (text_x, icon_x) = if col.right {
                    let icon_x = inner.right() - 12.0;
                    let shift = if active.is_some() { 16.0 } else { 0.0 };
                    (inner.right() - shift - galley.size().x, icon_x)
                } else {
                    (inner.left(), inner.left() + galley.size().x + 4.0)
                };
                p.galley(
                    Pos2::new(text_x, r.center().y - galley.size().y / 2.0),
                    galley,
                    color,
                );
                if let Some(descending) = active {
                    let icon = if descending {
                        Icon::SortDesc
                    } else {
                        Icon::SortAsc
                    };
                    draw_icon(
                        &p,
                        Rect::from_min_size(
                            Pos2::new(icon_x, r.center().y - 6.0),
                            Vec2::splat(12.0),
                        ),
                        icon,
                        color,
                    );
                }
                let state = match active {
                    Some(true) => ", sorted descending",
                    Some(false) => ", sorted ascending",
                    None => "",
                };
                a11y_label(&resp, &format!("{}{state}", col.title));
                if col.sortable && resp.clicked() {
                    new_sort = Some(match active {
                        Some(d) => (k, !d),
                        None => (k, col.descending_first),
                    });
                }
                // Resize by the right edge.
                if col.resizable {
                    let grip = Rect::from_center_size(
                        Pos2::new(r.right(), r.center().y),
                        Vec2::new(GRIP, header_h),
                    );
                    let g = ui.interact(grip, self.id.with(("grip", k)), Sense::drag());
                    if g.hovered() || g.dragged() {
                        ctx.set_cursor_icon(CursorIcon::ResizeColumn);
                        ui.painter().vline(
                            r.right(),
                            r.y_range().shrink(6.0),
                            Stroke::new(1.0, pal.fg_dim),
                        );
                    }
                    if g.dragged() {
                        drags.push((k, g.drag_delta().x));
                    }
                }
            }
            ui.painter().hline(
                head.x_range(),
                head.bottom() - 0.5,
                Stroke::new(1.0, pal.edge),
            );

            // Rows: only those in view.
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt(self.id.with("v"))
                .auto_shrink([false, false]);
            if let Some(pos) = reveal {
                let y = pos as f32 * row_h;
                let view = ctx
                    .data(|d| d.get_temp::<(f32, f32)>(self.id.with("view")))
                    .unwrap_or((0.0, 0.0));
                if y < view.0 {
                    scroll = scroll.vertical_scroll_offset(y);
                } else if y + row_h > view.0 + view.1 {
                    scroll = scroll.vertical_scroll_offset(y + row_h - view.1);
                }
            }
            let shown = scroll.show_rows(ui, row_h, order.len(), |ui, range| {
                for pos in range {
                    let row = order[pos];
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(row_w, row_h), Sense::click());
                    let ground = if selected == Some(row) {
                        Some(pal.selected_ground())
                    } else if resp.hovered() {
                        Some(pal.hover_ground())
                    } else if self.striped && pos % 2 == 1 {
                        Some(pal.well)
                    } else {
                        None
                    };
                    if let Some(g) = ground {
                        ui.painter().rect_filled(r, 0.0, g);
                    }
                    ui.painter()
                        .hline(r.x_range(), r.bottom() - 0.5, Stroke::new(0.5, pal.edge));
                    if resp.hovered() {
                        out.hovered = Some(row);
                    }
                    if resp.clicked() {
                        out.clicked = Some(row);
                    }
                    if resp.double_clicked() {
                        out.double_clicked = Some(row);
                    }
                    if resp.secondary_clicked() {
                        out.secondary_clicked = Some(row);
                    }
                    let mut x = r.left();
                    for (k, col) in self.columns.iter().enumerate() {
                        let c =
                            Rect::from_min_size(Pos2::new(x, r.top()), Vec2::new(widths[k], row_h));
                        x += widths[k];
                        let inner = c.shrink2(Vec2::new(CELL_PAD, 0.0));
                        // Centred by measuring: laid out from the top of a band as
                        // tall as the cell's content was last frame. (A centred egui
                        // layout would stretch a framed widget, a pill, to the row's
                        // height.) A cell that only paints measures nothing and keeps
                        // the whole cell.
                        let cell_id = self.id.with(("cell", row, k));
                        let measured = ctx.data(|d| d.get_temp::<f32>(cell_id)).unwrap_or(0.0);
                        let top = if measured > 0.0 {
                            inner.center().y - measured.min(inner.height()) / 2.0
                        } else {
                            inner.top()
                        };
                        let layout = if col.right {
                            Layout::right_to_left(Align::Min)
                        } else {
                            Layout::left_to_right(Align::Min)
                        };
                        let mut child = ui.new_child(
                            egui::UiBuilder::new()
                                .id_salt(("cell", row, k))
                                .max_rect(Rect::from_min_max(
                                    Pos2::new(inner.left(), top),
                                    inner.max,
                                ))
                                .layout(layout),
                        );
                        child.set_clip_rect(c.intersect(ui.clip_rect()));
                        child.spacing_mut().item_spacing.y = gap;
                        cell(&mut child, row, k);
                        let used = child.min_rect().height();
                        if (used - measured).abs() > 0.5 {
                            ctx.data_mut(|d| d.insert_temp(cell_id, used));
                            ctx.request_repaint();
                        }
                    }
                }
            });
            ctx.data_mut(|d| {
                d.insert_temp(
                    self.id.with("view"),
                    (shown.state.offset.y, shown.inner_rect.height()),
                );
            });
            ui.spacing_mut().item_spacing.y = gap;
        };
        if wide {
            egui::ScrollArea::horizontal()
                .id_salt(self.id.with("h"))
                .auto_shrink([false, false])
                .show(ui, body);
        } else {
            body(ui);
        }

        for (k, dx) in drags {
            let min = self.columns[k].min_width;
            mem.widths[k] = (mem.widths[k] + dx).max(min);
        }
        if let Some(s) = new_sort {
            mem.sort = Some(s);
        }
        out.sort = mem.sort;
        ctx.data_mut(|d| d.insert_temp(self.id, mem));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorting_puts_empties_last_both_ways_and_keeps_ties_in_order() {
        let values = [Some(3), None, Some(1), Some(3), Some(2)];
        let key = |r: usize, _c: usize| SortValue::from(values[r]);
        assert_eq!(sorted_rows(5, Some((0, false)), key), vec![2, 4, 0, 3, 1]);
        assert_eq!(sorted_rows(5, Some((0, true)), key), vec![0, 3, 4, 2, 1]);
        assert_eq!(sorted_rows(5, None, key), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn text_sorts_without_case_and_after_numbers() {
        let values = [
            SortValue::text("banana"),
            SortValue::text("Apple"),
            SortValue::Num(5.0),
        ];
        assert_eq!(
            sorted_rows(3, Some((0, false)), |r, _| values[r].clone()),
            vec![2, 1, 0]
        );
    }

    #[test]
    fn a_frame_draws_and_remembers_the_starting_sort() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let mut response = TableResponse::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                response = Table::new(
                    "t",
                    vec![Column::new("A", 80.0), Column::new("B", 80.0).right()],
                )
                .sort(1, true)
                .selected(None)
                .show(
                    ui,
                    10,
                    |r, _| SortValue::from(r),
                    |ui, r, c| {
                        ui.label(format!("{r}:{c}"));
                    },
                );
            });
        });
        assert_eq!(response.sort, Some((1, true)));
    }
}
