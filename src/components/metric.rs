//! Shared metric-surface composition.
//!
//! A dial is already a complete component. What was still left to every consumer was the
//! geometry around a row of dials and the small icon-led heading above a resource surface.
//! That was enough freedom for Studio and a second application to disagree while calling the
//! same dial painter. These components close that gap without knowing what a CPU, GPU, or disk
//! is: callers provide data and semantics; the kit owns placement, ink and accessibility.

use crate::components::dial::{dial, Dial};
use crate::design::geometry::Pad;
use crate::design::icons::{draw_icon, Icon};
use crate::design::typography::Token;

/// Height of the compact icon-led heading used by resource and metric panels.
pub const RESOURCE_HEADER_HEIGHT: f32 = 18.0;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::geometry::Scale;

    fn raw_input(width: f32, height: f32) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::Vec2::new(width, height),
            )),
            ..Default::default()
        }
    }

    /// A row with no cells still ALLOCATES its lane — a caller stacking rows must get the
    /// same vertical rhythm whether this one has readings yet or not — but paints nothing
    /// into it. Returning early also protects the divide by cell count just below.
    #[test]
    fn a_dial_row_with_no_cells_takes_its_lane_and_paints_nothing() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let bare = ctx.run(raw_input(400.0, 120.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |_ui| {});
        });
        let allocated = std::cell::Cell::new(egui::Rect::NOTHING);
        let with_empty = ctx.run(raw_input(400.0, 120.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                allocated.set(
                    dial_row(
                        ui,
                        crate::design::geometry::RowMetrics {
                            height: 64.0,
                            vertical_inset: 8.0,
                        },
                        &[],
                    )
                    .rect,
                );
            });
        });
        let height = allocated.get().height();
        assert!(
            (height - 64.0).abs() < 0.5,
            "the empty row must still own its 64 pt lane"
        );
        assert_eq!(
            with_empty.shapes.len(),
            bare.shapes.len(),
            "an empty dial row must add no shape"
        );
    }

    fn blank_dial() -> Dial<'static> {
        Dial {
            label: None,
            accessible_label: None,
            primary: "—",
            capacity: None,
            fraction: None,
            reserve_capacity_band: false,
            size: Scale::M,
        }
    }

    #[test]
    fn resource_header_owns_its_complete_row() {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let _ = ctx.run(raw_input(600.0, 200.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let response = resource_header(ui, Icon::Disk, "Storage · 18.30 TB");
                assert!((response.rect.height() - RESOURCE_HEADER_HEIGHT).abs() < f32::EPSILON);
            });
        });
    }

    #[test]
    fn dial_row_allocates_the_requested_bound_once() {
        let cells = [blank_dial(), blank_dial(), blank_dial()];
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let _ = ctx.run(raw_input(640.0, 300.0), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.set_width(600.0);
                let available = ui.available_width();
                let response = dial_row(
                    ui,
                    crate::design::geometry::RowMetrics {
                        height: 176.0,
                        vertical_inset: 0.0,
                    },
                    &cells,
                );
                assert!((response.rect.width() - available).abs() < f32::EPSILON);
                assert!((response.rect.height() - 176.0).abs() < f32::EPSILON);
            });
        });
    }
}
