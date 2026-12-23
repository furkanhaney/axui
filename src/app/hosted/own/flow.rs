//! Where the next part goes. Pure arithmetic on points: a flow is given a
//! room and hands out places in it, down the page or along a row.
//!
//! A row's parts are centred on its height, which is only known once all are
//! placed. The row uses the heights it had the frame before; the page draws
//! again at once when they turn out different.
use crate::surface::{Point, Rect};

/// The space between neighbours, across and down, unless a page sets its own.
pub const GAP: (f32, f32) = (8.0, 3.0);
/// The least height of a row, so a line of words keeps its distance.
pub const ROW: f32 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Down,
    /// Along a row from its start.
    Across,
    /// Along a row from its far end.
    Back,
}

#[derive(Clone, Debug)]
pub struct Flow {
    pub room: Rect,
    pub way: Way,
    pub gap: (f32, f32),
    /// Where a row puts a part that is lower than it: 0 at its top, 0.5 in
    /// its middle. Down a page, where across the room a part goes.
    pub level: f32,
    /// Whether a row goes on below when it is full.
    pub wraps: bool,
    /// The corner the next part starts from.
    at: Point,
    /// Whether the line being filled is still empty.
    fresh: bool,
    /// The heights of the rows the last time.
    expected: Vec<f32>,
    /// The heights of the rows so far; the last is still growing.
    rows: Vec<f32>,
    /// How far the parts reach, from the room's corner.
    used: (f32, f32),
    /// The columns of a grid, which is a row that starts anew when told to.
    cells: Option<Cells>,
}

#[derive(Clone, Debug)]
struct Cells {
    /// The widths of the columns the last time, and as they are now.
    expected: Vec<f32>,
    widths: Vec<f32>,
    /// The column the next cell goes in.
    next: usize,
}
impl Cells {
    /// The least a column takes.
    const LEAST: f32 = 40.0;

    /// Counts a cell and answers how wide its column is.
    fn fill(&mut self, width: f32) -> f32 {
        if self.next == self.widths.len() {
            self.widths.push(Self::LEAST);
        }
        let column = &mut self.widths[self.next];
        *column = column.max(width);
        let expected = self.expected.get(self.next).copied().unwrap_or(0.0);
        self.next += 1;
        column.max(expected)
    }
}

impl Flow {
    pub fn down(room: Rect) -> Self {
        Self {
            level: 0.0,
            ..Self::new(room, Way::Down, false, &[])
        }
    }
    pub fn new(room: Rect, way: Way, wraps: bool, expected: &[f32]) -> Self {
        let x = if way == Way::Back {
            room.right()
        } else {
            room.x
        };
        Self {
            room,
            way,
            gap: GAP,
            level: 0.5,
            wraps,
            at: Point::new(x, room.y),
            fresh: true,
            expected: expected.to_vec(),
            rows: vec![ROW],
            used: (0.0, 0.0),
            cells: None,
        }
    }
    /// The same, moved so that its far end is here.
    pub fn ending_at(self, right: f32) -> Self {
        let by = right - self.room.right();
        let room = Rect {
            x: self.room.x + by,
            ..self.room
        };
        let at = Point::new(self.at.x + by, self.at.y);
        Self { room, at, ..self }
    }
    /// A grid of cells, whose columns had these widths the last time.
    pub fn in_columns(self, count: usize, expected: &[f32]) -> Self {
        let cells = Cells {
            expected: expected.to_vec(),
            widths: vec![Cells::LEAST; count],
            next: 0,
        };
        Self {
            cells: Some(cells),
            ..self
        }
    }
    /// The widths of a grid's columns.
    pub fn columns(&self) -> &[f32] {
        self.cells.as_ref().map_or(&[], |cells| &cells.widths)
    }
    /// Ends a row of a grid; anywhere else there are none.
    pub fn next_row(&mut self) {
        if let Some(cells) = &mut self.cells {
            cells.next = 0;
            self.new_line();
        }
    }
    fn new_line(&mut self) {
        self.at = Point::new(self.room.x, self.at.y + self.row() + self.gap.1);
        self.rows.push(ROW);
        self.fresh = true;
    }

    /// A row whose parts hang from its top, or a page whose parts start at
    /// its left.
    pub fn hung(self) -> Self {
        Self { level: 0.0, ..self }
    }
    /// Puts what comes next at a row's top. Answers the level before.
    pub fn hang(&mut self) -> f32 {
        let level = self.level;
        if self.way != Way::Down {
            self.level = 0.0;
        }
        level
    }
    /// Whether parts are centred across the page.
    pub fn centres(&self) -> bool {
        self.way == Way::Down && self.level == 0.5
    }
    pub fn is_hung(&self) -> bool {
        self.level == 0.0
    }
    /// A page whose parts are centred across it.
    pub fn centred(room: Rect) -> Self {
        Self::new(room, Way::Down, false, &[])
    }
    pub fn spaced(self, gap: (f32, f32)) -> Self {
        Self { gap, ..self }
    }

    /// The height parts are centred on in the current row.
    pub fn row(&self) -> f32 {
        let line = self.rows.len() - 1;
        let expected = self.expected.get(line).copied().unwrap_or(ROW);
        expected.max(self.rows[line])
    }

    /// The width words are broken to, when one line of them takes `natural`.
    /// A row that goes on below breaks only what is longer than it.
    pub fn wrap(&self, natural: impl FnOnce() -> f32) -> Option<f32> {
        match self.way {
            Way::Down => Some(self.room.width),
            _ if self.wraps && natural() > self.room.width => Some(self.room.width),
            _ => None,
        }
    }

    /// The room left for the next part.
    pub fn left(&self) -> Rect {
        let (x, width) = match self.way {
            Way::Down => (self.room.x, self.room.width),
            Way::Across => (self.at.x, self.room.right() - self.at.x),
            Way::Back => (self.room.x, self.at.x - self.room.x),
        };
        Rect {
            x,
            y: self.at.y,
            width: width.max(0.0),
            height: (self.room.bottom() - self.at.y).max(0.0),
        }
    }

    /// How wide a part can be: a row that goes on below has a whole line for
    /// one that finds no room on this.
    pub fn breadth(&self) -> f32 {
        if self.wraps {
            self.room.width.max(0.0)
        } else {
            self.left().width
        }
    }

    /// How far from the row's top a part this tall goes.
    fn drop(&self, height: f32) -> f32 {
        ((self.row() - height) * self.level).max(0.0)
    }

    /// The room for a part that lays out its own content, given the size it
    /// had the last time.
    pub fn open(&mut self, (width, height): (f32, f32)) -> Rect {
        self.make_room(width);
        let mut room = self.left();
        if self.way != Way::Down {
            let drop = self.drop(height);
            room.y += drop;
            room.height = (room.height - drop).max(0.0);
        }
        if self.way == Way::Back {
            room.x = self.at.x - width;
        }
        room
    }

    /// Goes to a new line when a part this wide has no room on this one.
    pub fn make_room(&mut self, width: f32) {
        if self.wraps && !self.fresh && width > self.left().width + 0.01 {
            self.new_line();
        }
    }

    pub fn place(&mut self, width: f32, height: f32) -> Rect {
        self.make_room(width);
        let rect = match self.way {
            Way::Down => {
                let spare = self.room.width - width;
                let across = if spare.is_finite() {
                    (spare * self.level).max(0.0)
                } else {
                    0.0
                };
                let rect = Rect {
                    x: self.room.x + across,
                    y: self.at.y,
                    width,
                    height,
                };
                self.at.y = rect.bottom() + self.gap.1;
                rect
            }
            Way::Across | Way::Back => {
                let line = self.rows.len() - 1;
                self.rows[line] = self.rows[line].max(height);
                let back = self.way == Way::Back;
                let rect = Rect {
                    x: if back { self.at.x - width } else { self.at.x },
                    y: self.at.y + self.drop(height),
                    width,
                    height,
                };
                let taken = self.cells.as_mut().map_or(width, |cells| cells.fill(width));
                self.at.x = if back {
                    rect.x - self.gap.0
                } else {
                    rect.x + taken + self.gap.0
                };
                rect
            }
        };
        self.fresh = false;
        let across = if self.way == Way::Back {
            self.room.right() - rect.x
        } else {
            rect.right() - self.room.x
        };
        self.used.0 = self.used.0.max(across);
        self.used.1 = self.used.1.max(rect.bottom() - self.room.y);
        rect
    }

    /// Counts a part that the page put at `rect` itself. What comes next goes
    /// after it, wherever that is.
    pub fn stand(&mut self, rect: Rect) {
        let across = if self.way == Way::Back {
            self.room.right() - rect.x
        } else {
            rect.right() - self.room.x
        };
        match self.way {
            Way::Down => self.at.y = rect.bottom() + self.gap.1,
            Way::Across | Way::Back => {
                let line = self.rows.len() - 1;
                self.rows[line] = self.rows[line].max(rect.bottom() - self.at.y);
                self.at.x = if self.way == Way::Back {
                    rect.x - self.gap.0
                } else {
                    rect.right() + self.gap.0
                };
            }
        }
        self.fresh = false;
        self.used.0 = self.used.0.max(across);
        self.used.1 = self.used.1.max(rect.bottom() - self.room.y);
    }

    pub fn space(&mut self, points: f32) {
        match self.way {
            Way::Down => {
                self.at.y += points;
                self.used.1 = self.used.1.max(self.at.y - self.room.y);
            }
            Way::Across => {
                self.at.x += points;
                self.used.0 = self.used.0.max(self.at.x - self.room.x);
            }
            Way::Back => {
                self.at.x -= points;
                self.used.0 = self.used.0.max(self.room.right() - self.at.x);
            }
        }
    }
    /// Counts the whole width of the room as used.
    pub fn fill_width(&mut self) {
        if self.room.width.is_finite() {
            self.used.0 = self.used.0.max(self.room.width);
        }
    }
    /// Makes the room this tall and counts all of it as used.
    pub fn set_height(&mut self, height: f32) {
        self.room.height = height;
        self.used.1 = self.used.1.max(height);
        if self.way != Way::Down {
            let line = self.rows.len() - 1;
            self.rows[line] = self.rows[line].max(height);
        }
    }

    /// The room the parts took. A row counts its whole height.
    pub fn used(&self) -> (f32, f32) {
        if self.way == Way::Down {
            return self.used;
        }
        let rows = self.rows();
        let gaps = rows.len().saturating_sub(1) as f32 * self.gap.1;
        (self.used.0, rows.iter().sum::<f32>() + gaps)
    }
    /// The heights to give [`Flow::new`] the next time.
    pub fn rows(&self) -> &[f32] {
        // A grid's last row may only have been ended.
        let empty = usize::from(self.cells.is_some() && self.fresh);
        &self.rows[..self.rows.len() - empty]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Rect = Rect {
        x: 10.0,
        y: 20.0,
        width: 200.0,
        height: 100.0,
    };

    #[test]
    fn parts_follow_each_other_down_with_a_gap() {
        let mut flow = Flow::down(ROOM);
        let first = flow.place(50.0, 30.0);
        flow.space(6.0);
        let second = flow.place(80.0, 10.0);
        assert_eq!((first.x, first.y), (10.0, 20.0));
        assert_eq!((second.x, second.y), (10.0, 59.0));
        assert_eq!(flow.used(), (80.0, 49.0));
        assert_eq!(flow.left().height, 48.0);
    }

    #[test]
    fn a_row_centres_its_parts_once_it_knows_its_height() {
        let lay = |expected: &[f32]| {
            let mut flow = Flow::new(ROOM, Way::Across, false, expected);
            let small = flow.place(50.0, 20.0);
            let tall = flow.place(60.0, 40.0);
            (small, tall, flow.rows().to_vec())
        };
        let (_, _, rows) = lay(&[]);
        assert_eq!(rows, [40.0]);
        let (small, tall, again) = lay(&rows);
        assert_eq!(again, rows, "it settles after one more frame");
        assert_eq!(small.center().y, tall.center().y);
        assert_eq!(tall.x, small.right() + GAP.0);
    }

    #[test]
    fn a_hung_row_keeps_its_parts_at_the_top_and_a_centred_page_in_the_middle() {
        let mut row = Flow::new(ROOM, Way::Across, false, &[40.0]).hung();
        assert_eq!(row.place(50.0, 20.0).y, ROOM.y);
        assert_eq!(row.open((60.0, 30.0)).y, ROOM.y);
        let mut page = Flow::centred(ROOM);
        assert_eq!(page.place(50.0, 20.0).center().x, ROOM.center().x);
        assert_eq!(page.place(500.0, 20.0).x, ROOM.x);
    }

    #[test]
    fn space_at_the_end_counts_and_gaps_can_be_the_pages_own() {
        let mut flow = Flow::down(ROOM).spaced((0.0, 12.0));
        flow.place(50.0, 20.0);
        flow.space(6.0);
        assert_eq!(flow.used(), (50.0, 38.0));
        flow.fill_width();
        flow.set_height(70.0);
        assert_eq!(flow.used(), (200.0, 70.0));
        let mut row = Flow::new(ROOM, Way::Across, false, &[]).spaced((0.0, 0.0));
        let first = row.place(10.0, 18.0);
        assert_eq!(row.place(10.0, 18.0).x, first.right());
    }

    #[test]
    fn a_trailing_row_starts_at_its_far_end() {
        let mut flow = Flow::new(ROOM, Way::Back, false, &[]);
        let first = flow.place(30.0, 18.0);
        let second = flow.place(40.0, 18.0);
        assert_eq!((first.right(), second.right()), (210.0, 172.0));
        assert_eq!((flow.used().0, flow.left().width), (78.0, 114.0));
    }

    #[test]
    fn a_wrapping_row_goes_on_below() {
        let mut flow = Flow::new(ROOM, Way::Across, true, &[]);
        for _ in 0..3 {
            flow.place(90.0, 30.0);
        }
        let wide = flow.place(500.0, 18.0);
        assert_eq!((wide.x, wide.y), (10.0, 20.0 + 2.0 * 33.0));
        assert_eq!(flow.rows(), [30.0, 30.0, 18.0]);
        assert_eq!(flow.used().1, 84.0);
    }
}
