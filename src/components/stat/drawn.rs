//! What of `stat` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::Color32;
use egui::{Pos2, Rect, Sense, Stroke};

/// The narrowest cell that can still carry these statistics: the widest value or label in the
/// set, plus breathing room on both sides. Wrapping is decided by MEASUREMENT, not by a screen
/// width — a strip of one-digit counts stays on one row where a strip of byte capacities does
/// not, and neither needs a literal.
pub(super) fn cell_min_width(painter: &egui::Painter, stats: &[Stat<'_>]) -> f32 {
    const BREATHING_ROOM: f32 = 20.0;
    let widest = stats
        .iter()
        .map(|stat| {
            let value = Token::SectionTitle
                .layout_no_wrap(painter, stat.shown().to_owned(), Color32::WHITE)
                .size()
                .x;
            let label = Token::Overline
                .layout_no_wrap(painter, stat.label.to_owned(), Color32::WHITE)
                .size()
                .x;
            value.max(label)
        })
        .fold(0.0_f32, f32::max);
    widest + BREATHING_ROOM
}

/// Paint one contiguous row of statistics into an explicit rect: equal cells, a hairline
/// between neighbours, nothing outside. For surfaces that already own their geometry (a band
/// measured inside a card). Callers that have a `Ui` want [`strip`], which also allocates the
/// space, wraps when cells would be too narrow, and speaks the row.
pub fn strip_in(painter: &egui::Painter, rect: Rect, stats: &[Stat<'_>]) {
    if stats.is_empty() {
        return;
    }
    let cell_width = rect.width() / stats.len() as f32;
    for (index, stat) in stats.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(rect.left() + cell_width * index as f32, rect.top()),
            egui::Vec2::new(cell_width, rect.height()),
        );
        crate::components::stat_value(
            painter,
            cell,
            crate::components::labels::Value(stat.shown()),
            stat.label,
            stat.is_active(),
        );
        if index > 0 {
            separator(painter, cell.left(), rect);
        }
    }
}

/// The hairline between two neighbouring cells: three fifths of the strip, centred, so it
/// reads as a division between figures rather than as a full-height table rule.
pub(super) fn separator(painter: &egui::Painter, x: f32, rect: Rect) {
    let half = rect.height() * 0.3;
    painter.line_segment(
        [
            Pos2::new(x, rect.center().y - half),
            Pos2::new(x, rect.center().y + half),
        ],
        Stroke::new(1.0, crate::design::palette::current().edge),
    );
}

/// A row of statistics across the available width, wrapping to further rows when the cells
/// would be too narrow to read rather than squeezing figures into illegible fragments.
///
/// The whole strip is ONE accessible object: a reader hears "LABEL: VALUE, LABEL: VALUE",
/// once, in order — not one announcement per cell, and not silence, which is what three of
/// the six hand-rolled versions offered.
pub fn strip(ui: &mut egui::Ui, stats: &[Stat<'_>]) -> egui::Response {
    let width = ui.available_width();
    if stats.is_empty() {
        return ui.allocate_rect(
            Rect::from_min_size(ui.cursor().min, egui::Vec2::ZERO),
            Sense::hover(),
        );
    }
    let minimum = cell_min_width(ui.painter(), stats);
    let columns = ((width / minimum).floor() as usize).clamp(1, stats.len());
    let rows: Vec<&[Stat<'_>]> = stats.chunks(columns).collect();
    let row_height = height();
    let (rect, response) = ui.allocate_exact_size(
        egui::Vec2::new(width, row_height * rows.len() as f32),
        Sense::hover(),
    );
    for (index, row) in rows.iter().enumerate() {
        let band = Rect::from_min_size(
            Pos2::new(rect.left(), rect.top() + row_height * index as f32),
            egui::Vec2::new(rect.width(), row_height),
        );
        strip_in(ui.painter(), band, row);
    }
    let words = spoken(stats);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &words));
    response
}
