//! Shared metric-surface composition.
//!
//! A dial is already a complete component. What was still left to every consumer was the
//! geometry around a row of dials and the small icon-led heading above a resource surface.
//! That was enough freedom for Studio and a second application to disagree while calling the
//! same dial painter. These components close that gap without knowing what a CPU, GPU, or disk
//! is: callers provide data and semantics; the kit owns placement, ink and accessibility.

#[cfg(feature = "egui")]
mod drawn;
#[cfg(feature = "egui")]
pub use drawn::*;

/// Height of the compact icon-led heading used by resource and metric panels.
pub const RESOURCE_HEADER_HEIGHT: f32 = 18.0;

#[cfg(all(test, feature = "egui"))]
mod tests {
    use super::*;
    use crate::components::dial::Dial;
    use crate::design::geometry::Scale;
    use crate::design::icons::Icon;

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
