//! What of `metric` is drawn with egui, for apps written to egui itself.
use super::*;
use crate::components::dial::{dial, Dial};
use crate::design::geometry::Pad;
use crate::design::icons::draw_icon;
use crate::design::icons::Icon;
use crate::design::typography::Token;

/// Paint an icon-led resource heading and expose the complete label to accessibility.
pub fn resource_header(ui: &mut egui::Ui, icon: Icon, label: &str) -> egui::Response {
    let palette = crate::design::palette::current();
    let (rect, response) = ui.allocate_exact_size(
        egui::Vec2::new(ui.available_width(), RESOURCE_HEADER_HEIGHT),
        egui::Sense::hover(),
    );
    let icon_rect = egui::Rect::from_center_size(
        egui::Pos2::new(rect.left() + f32::from(Pad::Snug.pt()), rect.center().y),
        egui::Vec2::splat(16.0),
    );
    draw_icon(ui.painter(), icon_rect, icon, palette.fg_faint);
    Token::Control.paint(
        ui.painter(),
        egui::Pos2::new(icon_rect.right() + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        palette.fg_faint,
    );
    crate::components::a11y_label(&response, label);
    response
}

/// Paint equal-width dial cells across one row.
///
/// The horizontal inset and inter-cell gap are kit policy. `vertical_inset` remains a caller
/// input because labeled summary rows and compact identity rows deliberately have different
/// vertical seating while sharing the same horizontal component.
/// A full-width row of evenly divided dial cells, gapped by [`Pad::Dialog`] and inset
/// horizontally by [`Pad::Snug`]. The last cell absorbs the rounding remainder so the row
/// ends flush with its container rather than a fraction of a pixel short.
///
/// An empty `cells` slice still allocates the row, so a lane that is momentarily without
/// instruments holds its height instead of collapsing the layout around it.
pub fn dial_row(
    ui: &mut egui::Ui,
    metrics: crate::design::geometry::RowMetrics,
    cells: &[Dial<'_>],
) -> egui::Response {
    let crate::design::geometry::RowMetrics {
        height: row_height,
        vertical_inset,
    } = metrics;
    let (rect, response) = ui.allocate_exact_size(
        egui::Vec2::new(ui.available_width(), row_height),
        egui::Sense::hover(),
    );
    if cells.is_empty() {
        return response;
    }

    let horizontal_inset = f32::from(Pad::Snug.pt());
    let gap = f32::from(Pad::Dialog.pt());
    let inner = rect.shrink2(egui::Vec2::new(horizontal_inset, vertical_inset));
    #[allow(
        clippy::cast_precision_loss,
        reason = "a visible row contains a small exact count of dial cells"
    )]
    let count = cells.len() as f32;
    let cell_width = ((inner.width() - gap * (count - 1.0)) / count).max(0.0);

    for (index, spec) in cells.iter().enumerate() {
        #[allow(
            clippy::cast_precision_loss,
            reason = "a visible row contains a small exact count of dial cells"
        )]
        let x = inner.left() + index as f32 * (cell_width + gap);
        let cell_rect = if index + 1 == cells.len() {
            egui::Rect::from_min_max(egui::Pos2::new(x, inner.top()), inner.right_bottom())
        } else {
            egui::Rect::from_min_size(
                egui::Pos2::new(x, inner.top()),
                egui::Vec2::new(cell_width, inner.height()),
            )
        };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(cell_rect));
        dial(&mut child, cell_rect.height(), spec);
    }
    response
}
