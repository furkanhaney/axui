//! A part of a page with parts in it, over egui: rows, columns, cards and what
//! scrolls.
use super::layout::{contained, keyed, row, sliding};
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
            ui.horizontal_wrapped(|ui| {
                if let Some(gap) = gap {
                    ui.spacing_mut().item_spacing = Vec2::splat(gap);
                }
                draw(ui);
            });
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
        Nest::Column(width) => {
            // egui learns how wide a nested part is only once it is drawn.
            let room = ui.available_rect_before_wrap();
            let begun = room.left() > ui.max_rect().left() + 0.5;
            if ui.layout().main_wrap() && begun && room.width() + 0.5 < width {
                ui.end_row();
            }
            ui.vertical(|ui| {
                ui.set_width(width);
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
            let met = components::told::so_far(ui);
            let (rect, id) = if ui.layout().main_wrap() {
                // Its parts go on to the next line by themselves, which they
                // would not do in a part of their own.
                draw(ui);
                (components::told::room_since(ui, met), ui.id().with(met))
            } else {
                let shown = ui.scope(|ui| draw(ui)).response;
                (shown.rect, shown.id)
            };
            components::told::describe_one(ui, met, tip);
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
            scrolled(ui, area, |ui| sliding(ui, |ui| draw(ui)));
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
            components::scroll::ScrollArea::both()
                .id_salt(id)
                .auto_shrink([false, false])
                .show(ui, |ui| sliding(ui, |ui| draw(ui)));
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
