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
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};

#[cfg(feature = "egui")]
mod drawn;

/// The room a spread table leaves at its end for the scroll bar.
const BAR: f32 = 22.0;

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
    pub(crate) id: u64,
    pub(crate) columns: Vec<Column<'a>>,
    pub(crate) row_height: f32,
    pub(crate) sort: Option<(usize, bool)>,
    pub(crate) selected: Option<Option<usize>>,
    pub(crate) striped: bool,
    pub(crate) spread: bool,
}

impl<'a> Table<'a> {
    #[must_use]
    pub fn new(id_salt: impl Hash, columns: Vec<Column<'a>>) -> Self {
        Self {
            id: BuildHasherDefault::<DefaultHasher>::default().hash_one(id_salt),
            columns,
            row_height: 32.0,
            sort: None,
            selected: None,
            striped: false,
            spread: false,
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

    /// Columns narrower than the table's room share what is left of it, each in
    /// proportion to its width. An edge that is dragged then moves between its two
    /// columns. For a table that is a whole page.
    #[must_use]
    pub fn spread(mut self) -> Self {
        self.spread = true;
        self
    }

    /// The widths to draw in this much room, and whether they were spread over it.
    pub(crate) fn fitted(&self, widths: &[f32], room: f32) -> (Vec<f32>, bool) {
        let wide: f32 = widths.iter().sum();
        // The scroll bar stands over the end of the rows.
        let room = room - BAR;
        if !self.spread || wide <= 0.0 || wide > room {
            return (widths.to_vec(), false);
        }
        (widths.iter().map(|w| w * room / wide).collect(), true)
    }

    /// The widths after the edges were dragged by so much, from those drawn.
    pub(crate) fn dragged(&self, mut widths: Vec<f32>, spread: bool, drags: &[f32]) -> Vec<f32> {
        for (k, &by) in drags.iter().enumerate() {
            let least = |k: usize, widths: &[f32]| self.columns[k].min_width.min(widths[k]);
            let mut by = by.max(least(k, &widths) - widths[k]);
            if spread && k + 1 < widths.len() {
                by = by.min(widths[k + 1] - least(k + 1, &widths));
                widths[k + 1] -= by;
            }
            widths[k] += by;
        }
        widths
    }

    /// Alternate rows on a faint ground.
    #[must_use]
    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }
}

#[cfg(all(test, feature = "egui"))]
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
    fn a_spread_table_shares_its_room_and_a_drag_stays_inside_it() {
        let columns = || vec![Column::new("A", 100.0), Column::new("B", 300.0)];
        let table = Table::new("t", columns()).spread();
        let (widths, spread) = table.fitted(&[100.0, 300.0], 800.0 + BAR);
        assert!(spread);
        assert_eq!(widths, [200.0, 600.0]);
        let after = table.dragged(widths.clone(), spread, &[50.0, 0.0]);
        assert_eq!(after, [250.0, 550.0]);
        let after = table.dragged(widths, spread, &[9000.0, 0.0]);
        assert_eq!(after, [772.0, 28.0], "the neighbour keeps its least");
        // Without the room, and without being asked, the widths stand.
        assert_eq!(table.fitted(&[100.0, 300.0], 200.0).0, [100.0, 300.0]);
        let plain = Table::new("t", columns());
        assert_eq!(plain.fitted(&[100.0, 300.0], 800.0).0, [100.0, 300.0]);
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
