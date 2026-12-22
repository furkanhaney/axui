//! Drawing contract for a readout and a grid of controls. Coordinates are
//! logical points. This module also compiles on its own with core alone.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Neutral,
    Quiet,
    Accent,
    Primary,
}

/// An equally spaced grid inside a logical rectangle.
pub struct Grid {
    pub bounds: Rect,
    pub columns: usize,
    pub rows: usize,
    pub gap: f32,
}
impl Grid {
    pub fn cell(&self, column: usize, row: usize) -> Rect {
        assert!(column < self.columns && row < self.rows);
        let dx = (self.bounds.width + self.gap) / self.columns as f32;
        let dy = (self.bounds.height + self.gap) / self.rows as f32;
        Rect {
            x: self.bounds.x + column as f32 * dx,
            y: self.bounds.y + row as f32 * dy,
            width: (dx - self.gap).max(0.0),
            height: (dy - self.gap).max(0.0),
        }
    }
}

pub struct Tile<'a> {
    pub label: &'a str,
    pub tone: Tone,
    pub font_size: f32,
    pub radius: f32,
    pub selected: bool,
}
pub struct Readout<'a> {
    pub name: &'a str,
    pub value: &'a str,
    pub inset: f32,
    pub radius: f32,
    pub font_size: f32,
    pub min_font_size: f32,
}
pub trait Surface {
    fn bounds(&self) -> Rect;
    fn readout(&mut self, rect: Rect, display: Readout<'_>);
    /// Returns true once per activation, including keyboard activation.
    fn tile(&mut self, rect: Rect, tile: Tile<'_>) -> bool;
}
