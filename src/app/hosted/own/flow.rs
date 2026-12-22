//! Where the next part goes. Pure arithmetic on points: a flow is given a
//! room and hands out places in it, down the page or along a row.
//!
//! A row's parts are centred on its height, which is only known once all are
//! placed. The row uses the heights it had the frame before; the page draws
//! again at once when they turn out different.
use crate::surface::{Point, Rect};

/// The space between neighbours, across and down.
pub const GAP: (f32, f32) = (8.0, 3.0);
/// The least height of a row, so a line of words keeps its distance.
const ROW: f32 = 18.0;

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
    /// Whether a row goes on below when it is full.
    wraps: bool,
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
}

impl Flow {
    pub fn down(room: Rect) -> Self {
        Self::new(room, Way::Down, false, &[])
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
            wraps,
            at: Point::new(x, room.y),
            fresh: true,
            expected: expected.to_vec(),
            rows: vec![ROW],
            used: (0.0, 0.0),
        }
    }

    /// The height parts are centred on in the current row.
    pub fn row(&self) -> f32 {
        let line = self.rows.len() - 1;
        let expected = self.expected.get(line).copied().unwrap_or(ROW);
        expected.max(self.rows[line])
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

    /// Goes to a new line when a part this wide has no room on this one.
    pub fn make_room(&mut self, width: f32) {
        if self.wraps && !self.fresh && width > self.left().width + 0.01 {
            self.at = Point::new(self.room.x, self.at.y + self.row() + GAP.1);
            self.rows.push(ROW);
            self.fresh = true;
        }
    }

    pub fn place(&mut self, width: f32, height: f32) -> Rect {
        self.make_room(width);
        let rect = match self.way {
            Way::Down => {
                let rect = Rect {
                    x: self.room.x,
                    y: self.at.y,
                    width,
                    height,
                };
                self.at.y = rect.bottom() + GAP.1;
                rect
            }
            Way::Across | Way::Back => {
                let line = self.rows.len() - 1;
                self.rows[line] = self.rows[line].max(height);
                let back = self.way == Way::Back;
                let rect = Rect {
                    x: if back { self.at.x - width } else { self.at.x },
                    y: self.at.y + (self.row() - height) / 2.0,
                    width,
                    height,
                };
                self.at.x = if back {
                    rect.x - GAP.0
                } else {
                    rect.right() + GAP.0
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

    pub fn space(&mut self, points: f32) {
        match self.way {
            Way::Down => self.at.y += points,
            Way::Across => self.at.x += points,
            Way::Back => self.at.x -= points,
        }
    }

    /// The room the parts took. A row counts its whole height.
    pub fn used(&self) -> (f32, f32) {
        if self.way == Way::Down {
            return self.used;
        }
        let gaps = (self.rows.len() - 1) as f32 * GAP.1;
        (self.used.0, self.rows.iter().sum::<f32>() + gaps)
    }
    /// The heights to give [`Flow::new`] the next time.
    pub fn rows(&self) -> &[f32] {
        &self.rows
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
