//! What of `table` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::a11y_label;
use crate::design::icons::draw_icon;
use crate::design::icons::Icon;
use crate::design::palette;
use crate::design::typography::Token;
use egui::{Align, CursorIcon, Id, Key, Layout, Pos2, Rect, Sense, Stroke, Ui, Vec2};

impl<'a> Table<'a> {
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
        let id = Id::new(("axui.table", self.id));
        let ctx = ui.ctx().clone();
        let mut mem: Memory = ctx.data_mut(|d| d.get_temp(id)).unwrap_or_default();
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

        let (widths, spread) = self.fitted(&mem.widths, ui.available_width());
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
                let resp = ui.interact(r, id.with(("head", k)), sense);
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
                    let g = ui.interact(grip, id.with(("grip", k)), Sense::drag());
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
                .id_salt(id.with("v"))
                .auto_shrink([false, false]);
            if let Some(pos) = reveal {
                let y = pos as f32 * row_h;
                let view = ctx
                    .data(|d| d.get_temp::<(f32, f32)>(id.with("view")))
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
                        let cell_id = id.with(("cell", row, k));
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
                    id.with("view"),
                    (shown.state.offset.y, shown.inner_rect.height()),
                );
            });
            ui.spacing_mut().item_spacing.y = gap;
        };
        if wide {
            egui::ScrollArea::horizontal()
                .id_salt(id.with("h"))
                .auto_shrink([false, false])
                .show(ui, body);
        } else {
            body(ui);
        }

        if !drags.is_empty() {
            let mut by = vec![0.0; widths.len()];
            drags.iter().for_each(|&(k, dx)| by[k] = dx);
            mem.widths = self.dragged(widths.clone(), spread, &by);
        }
        if let Some(s) = new_sort {
            mem.sort = Some(s);
        }
        out.sort = mem.sort;
        ctx.data_mut(|d| d.insert_temp(id, mem));
        out
    }
}

/// Room inside a cell, each side.
pub(super) const CELL_PAD: f32 = 8.0;
/// The grab zone for resizing, centred on a column's right edge.
pub(super) const GRIP: f32 = 8.0;

/// What the table keeps between frames, per id.
#[derive(Clone, Debug, Default)]
pub(super) struct Memory {
    pub(super) sort: Option<(usize, bool)>,
    pub(super) widths: Vec<f32>,
    /// Set once: the app's starting sort is applied only the first time.
    pub(super) started: bool,
    /// A display position to bring into view (after a key press).
    pub(super) reveal: Option<usize>,
}
