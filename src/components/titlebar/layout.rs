//! Shared layout controls: the host owns panel contents and persistence.
use crate::design::geometry::Radius;
use crate::design::palette::Palette;
use egui::{Pos2, Rect, Sense, Stroke, Vec2};

/// Visibility of the three app-owned layout regions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutState {
    pub left_sidebar: bool,
    pub bottom_panel: bool,
    pub right_sidebar: bool,
}

const BUTTON_W: f32 = 36.0;
pub(super) const WIDTH: f32 = BUTTON_W * 4.0;

pub(super) fn show(
    ui: &mut egui::Ui,
    rect: Rect,
    mut state: LayoutState,
    palette: &Palette,
) -> Option<LayoutState> {
    let before = state;
    let labels = [
        "Customize layout",
        "Toggle left sidebar",
        "Toggle bottom panel",
        "Toggle right sidebar",
    ];
    for (index, label) in labels.into_iter().enumerate() {
        let hit = Rect::from_min_size(
            rect.min + Vec2::new(index as f32 * BUTTON_W, 0.0),
            Vec2::new(BUTTON_W, rect.height()),
        );
        let response = ui.interact(
            hit,
            ui.id().with(("titlebar-layout", index)),
            Sense::click(),
        );
        let active = match index {
            1 => state.left_sidebar,
            2 => state.bottom_panel,
            3 => state.right_sidebar,
            _ => false,
        };
        if index == 0 {
            crate::components::a11y_label(&response, label);
        } else {
            crate::components::a11y_switch(&response, label, active);
        }
        let t = crate::components::hover_t(ui, &response);
        if t > 0.0 || response.has_focus() {
            ui.painter().rect_filled(
                hit.shrink2(Vec2::new(2.0, 7.0)),
                Radius::Inset,
                palette
                    .accent_soft
                    .gamma_multiply(if response.has_focus() { 1.0 } else { t }),
            );
        }
        crate::components::focus_ring(ui.painter(), &response, Radius::Inset);
        glyph(
            ui.painter(),
            Rect::from_center_size(hit.center(), Vec2::splat(20.0)),
            index,
            active,
            palette.fg_dim,
        );
        let response = crate::components::tooltip(response, label);
        if index == 0 {
            egui::Popup::menu(&response).show(|ui| {
                ui.checkbox(&mut state.left_sidebar, "Left sidebar");
                ui.checkbox(&mut state.bottom_panel, "Bottom panel");
                ui.checkbox(&mut state.right_sidebar, "Right sidebar");
            });
        } else if response.clicked() {
            response.request_focus();
            match index {
                1 => state.left_sidebar = !state.left_sidebar,
                2 => state.bottom_panel = !state.bottom_panel,
                _ => state.right_sidebar = !state.right_sidebar,
            }
        }
    }
    (state != before).then_some(state)
}

fn glyph(painter: &egui::Painter, rect: Rect, index: usize, active: bool, ink: egui::Color32) {
    if crate::design::icons::no_icons() {
        return;
    }
    let pt = |x: f32, y: f32| {
        Pos2::new(
            rect.left() + x * rect.width(),
            rect.top() + y * rect.height(),
        )
    };
    let stroke = Stroke::new(1.4, ink);
    let outline = |r| painter.rect_stroke(r, 2.0, stroke, egui::StrokeKind::Inside);
    if index == 0 {
        outline(Rect::from_min_max(pt(0.0, 0.0), pt(0.34, 1.0)));
        outline(Rect::from_min_max(pt(0.59, 0.0), pt(1.0, 0.4)));
        outline(Rect::from_min_max(pt(0.59, 0.6), pt(1.0, 1.0)));
        return;
    }
    let (region, line) = match index {
        1 => (
            Rect::from_min_max(rect.min, pt(0.4, 1.0)),
            [pt(0.4, 0.0), pt(0.4, 1.0)],
        ),
        2 => (
            Rect::from_min_max(pt(0.0, 0.68), rect.max),
            [pt(0.0, 0.68), pt(1.0, 0.68)],
        ),
        _ => (
            Rect::from_min_max(pt(0.6, 0.0), rect.max),
            [pt(0.6, 0.0), pt(0.6, 1.0)],
        ),
    };
    if active {
        painter.rect_filled(region.shrink(0.7), 1.5, ink);
    }
    outline(rect);
    painter.line_segment(line, stroke);
}
