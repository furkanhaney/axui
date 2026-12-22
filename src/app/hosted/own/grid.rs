//! Cells in columns, each as wide as its widest cell was the last time.
use super::core::id;
use super::flow::{Flow, Way};
use super::pane::Pane;
use crate::app::hosted::backend::Draw;
use crate::design::palette;
use crate::surface::Rect;

pub fn show(
    pane: &mut Pane<'_>,
    name: &str,
    columns: usize,
    gap: (f32, f32),
    striped: bool,
    draw: Draw<'_>,
) {
    let own = id(pane.id, ("grid", name));
    let across = id(own, "columns");
    let before = pane.expected(own);
    let (size, rows) = before.split_at(before.len().min(2));
    let known = (
        size.first().copied().unwrap_or(0.0),
        size.get(1).copied().unwrap_or(0.0),
    );
    let room = pane.flow.open(known);
    if striped {
        stripes(pane, room, known.0, gap, rows);
    }
    let widths = pane.expected(across);
    let flow = Flow::new(room, Way::Across, false, rows)
        .spaced(gap)
        .in_columns(columns, &widths);
    let flow = pane.inner(own, flow, draw);
    let (width, height) = flow.used();
    let mut sizes = vec![width, height];
    sizes.extend(flow.rows());
    pane.core.with(|s| {
        s.measure(own, sizes);
        s.measure(across, flow.columns().to_vec());
    });
    pane.flow.place(width, height);
}

/// A ground under every other row, reaching into the gaps around it.
fn stripes(pane: &Pane<'_>, room: Rect, width: f32, gap: (f32, f32), rows: &[f32]) {
    let mut y = room.y;
    for (i, &height) in rows.iter().enumerate() {
        let row = Rect {
            x: room.x - 2.0,
            y: y - gap.1 / 2.0,
            width: width + 4.0,
            height: height + gap.1,
        };
        y += height + gap.1;
        if i % 2 == 1 {
            pane.brush().fill(row, 2.0, palette::current().panel);
        }
    }
}
