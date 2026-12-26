//! A part of a page with parts in it, over egui: rows, columns, cards and what
//! scrolls.
use super::layout::{contained, keyed, row, sliding, wrapped};
use super::{margin, scrolled};
use crate::app::hosted::backend::{Draw, Nest};
use crate::components::{self, painting::color};
use crate::design::geometry::Radius;
use crate::design::palette;
use egui::{Align, Layout, Sense, Vec2};

/// One part of the page, which stays within the room it has there.
pub fn nest(ui: &mut egui::Ui, how: Nest<'_>, draw: Draw<'_>) {
    contained(ui, |ui| lay(ui, how, draw));
}

pub fn lay(ui: &mut egui::Ui, how: Nest<'_>, draw: Draw<'_>) {
    match how {
        Nest::Row => {
            row(ui, false, draw);
        }
        Nest::RowTop => {
            ui.horizontal_top(|ui| draw(ui));
        }
        Nest::Trailing => {
            row(ui, true, draw);
        }
        Nest::Wrapped(gap) => {
            wrapped(ui, gap, draw);
        }
        Nest::Beside => {
            ui.with_layout(Layout::left_to_right(Align::Min), |ui| draw(ui));
        }
        Nest::Line(width, height) => {
            let across = Layout::left_to_right(Align::Center);
            ui.allocate_ui_with_layout(Vec2::new(width, height), across, |ui| {
                ui.set_min_height(height);
                draw(ui);
            });
        }
        Nest::Region(width, height) => {
            let down = Layout::top_down(Align::Min);
            let size = Vec2::new(width, height);
            ui.allocate_ui_with_layout(size, down, |ui| {
                ui.set_min_size(size);
                draw(ui);
            });
        }
        Nest::Stack => {
            ui.vertical(|ui| draw(ui));
        }
        Nest::Column(width, apart) => {
            // egui learns how wide a nested part is only once it is drawn.
            let room = ui.available_rect_before_wrap();
            let begun = room.left() > ui.max_rect().left() + 0.5;
            if ui.layout().main_wrap() && begun && room.width() + 0.5 < width {
                ui.end_row();
            }
            ui.vertical(|ui| {
                ui.set_width(width);
                if let Some(apart) = apart {
                    ui.spacing_mut().item_spacing.y = apart;
                }
                draw(ui);
            });
        }
        Nest::Centered => {
            ui.vertical_centered(|ui| draw(ui));
        }
        Nest::Enabled(on) => {
            ui.add_enabled_ui(on, |ui| draw(ui));
        }
        Nest::Inset { x, y, ground } => {
            egui::Frame::NONE
                .fill(ground.map_or(egui::Color32::TRANSPARENT, color))
                .corner_radius(6.)
                .inner_margin(margin(x, y))
                .show(ui, |ui| draw(ui));
        }
        Nest::Ruled(x, y) => {
            let ground = ui.painter().add(egui::Shape::Noop);
            let line = egui::Frame::NONE.inner_margin(margin(x, y));
            let shown = line.show(ui, |ui| {
                ui.set_width(ui.available_width());
                draw(ui);
            });
            let (rect, pal) = (shown.response.rect, palette::current());
            if ui.rect_contains_pointer(rect) {
                let radius = Radius::Inset.pt();
                let shape = egui::Shape::rect_filled(rect, radius, pal.hover_ground());
                ui.painter().set(ground, shape);
            }
            let edge = egui::Stroke::new(1.0, pal.edge);
            ui.painter().hline(rect.x_range(), rect.bottom(), edge);
        }
        Nest::Card => {
            components::panel::raised_surface(ui, |ui| draw(ui));
        }
        Nest::Section { icon, title } => {
            let mut budget = components::PanelBudget::new();
            components::settings::section_card(ui, &mut budget, icon, title, |ui| draw(ui));
        }
        Nest::Setting { label, hint } => {
            components::settings::line(ui, label, hint, |ui| draw(ui));
        }
        Nest::Themed(theme) => {
            let outer = palette::current_theme();
            palette::set_current_theme(theme);
            ui.scope(|ui| {
                *ui.visuals_mut() = palette::visuals(theme);
                draw(ui);
            });
            palette::set_current_theme(outer);
        }
        Nest::Framed(frame) => {
            let edge = frame.edge.map_or(egui::Stroke::NONE, |edge| {
                egui::Stroke::new(1., color(edge))
            });
            egui::Frame::NONE
                .fill(color(frame.ground))
                .stroke(edge)
                .corner_radius(frame.radius)
                .inner_margin(margin(frame.padding, frame.padding))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    draw(ui);
                });
        }
        Nest::Popup(padding) => {
            let pal = palette::current();
            egui::Frame::new()
                .fill(pal.panel)
                .stroke(egui::Stroke::new(1., pal.edge))
                .corner_radius(10.)
                .inner_margin(margin(padding, padding))
                .show(ui, |ui| draw(ui));
        }
        Nest::Tip(tip) => {
            let (rect, id) = components::told::about(ui, tip, |ui| draw(ui));
            // Over the content, or a button in it would keep the pointer to itself.
            if rect.is_positive() {
                ui.interact(rect, id.with("tip"), Sense::hover())
                    .on_hover_text(tip);
            }
        }
        Nest::Sliding { id, bar } => {
            use egui::scroll_area::ScrollBarVisibility as Bar;
            let bar = if bar {
                Bar::VisibleWhenNeeded
            } else {
                Bar::AlwaysHidden
            };
            let area = egui::ScrollArea::horizontal()
                .id_salt(id)
                .scroll_bar_visibility(bar);
            below_view(ui, |ui| {
                scrolled(ui, area, |ui| sliding(ui, |ui| draw(ui)));
            });
        }
        Nest::Keyed(key) => {
            keyed(ui, key, draw);
        }
        Nest::Scroll {
            id,
            height,
            shrink: true,
        } => {
            components::scroll::ScrollArea::vertical()
                .id_salt(id)
                .max_height(height)
                .min_scrolled_height(height)
                .show(ui, |ui| draw(ui));
        }
        Nest::Scroll {
            id,
            height,
            shrink: false,
        } => {
            let area = egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .max_height(height);
            scrolled(ui, area, |ui| draw(ui));
        }
        Nest::Log { id, height } => {
            let area = egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .max_height(height)
                .stick_to_bottom(true);
            scrolled(ui, area, |ui| draw(ui));
        }
        Nest::Pan(id) => {
            below_view(ui, |ui| {
                components::scroll::ScrollArea::both()
                    .id_salt(id)
                    .auto_shrink([false, false])
                    .show(ui, |ui| sliding(ui, |ui| draw(ui)));
            });
        }
        Nest::Grid {
            id,
            columns,
            gap,
            striped,
        } => {
            ui.scope(|ui| {
                ui.visuals_mut().faint_bg_color = palette::current().panel;
                egui::Grid::new(id)
                    .num_columns(columns)
                    .spacing(gap)
                    .striped(striped)
                    .show(ui, |ui| draw(ui));
            });
        }
    }
}

/// Lays out a part whose bar runs along its foot. The toolkit keeps that bar in
/// view, so for a part that is all below the view it would lie over what is
/// there instead: such a part paints nothing.
fn below_view(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui)) {
    let view = ui.clip_rect();
    if ui.cursor().top() > view.bottom() {
        ui.set_clip_rect(egui::Rect::NOTHING);
    }
    draw(ui);
    ui.set_clip_rect(view);
}

#[cfg(test)]
mod tests {
    use crate::app::hosted::Ui;
    use crate::design::typography::Token;

    /// How many shapes a page `height` tall paints below its first 40 points.
    fn painted(slides: bool) -> usize {
        let ctx = egui::Context::default();
        crate::design::typography::install_fonts(&ctx);
        let size = egui::vec2(300.0, 100.0);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            ..Default::default()
        };
        let mut shapes = 0;
        for _ in 0..3 {
            let out = ctx.run(input(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        let mut ui = Ui::from(ui);
                        ui.space(400.0);
                        if slides {
                            ui.sliding_with_bar("wide", |ui| {
                                ui.region(2000.0, 20.0, |ui| ui.text(Token::Body, "Wide"));
                            });
                        } else {
                            ui.space(40.0);
                        }
                    });
                });
            });
            shapes = out
                .shapes
                .iter()
                .filter(|shape| {
                    let seen = shape
                        .clip_rect
                        .intersect(shape.shape.visual_bounding_rect());
                    seen.is_positive() && !matches!(shape.shape, egui::Shape::Noop)
                })
                .count();
        }
        shapes
    }

    #[test]
    fn a_bar_below_the_view_is_not_drawn_over_what_is_in_view() {
        assert_eq!(painted(true), painted(false));
    }
}
