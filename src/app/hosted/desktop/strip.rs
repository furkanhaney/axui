//! A strip at a side of the page whose size is the app's.
use super::{color, native, Draw};
use crate::app::hosted::{Strip, Wall};
use crate::design::palette;
use crate::surface::Rect;
use egui::{Align, CursorIcon, Id, Layout, Sense, UiBuilder, WidgetInfo, WidgetType};

pub fn show(ctx: &egui::Context, name: &str, strip: Strip, draw: Draw<'_>) -> Option<f32> {
    let id = Id::new(("strip", name));
    let size = strip.size.max(0.);
    let frame = egui::Frame::NONE.fill(color(strip.ground));
    let mut fill = |ui: &mut egui::Ui| {
        let rect = ui.max_rect();
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        // It takes its own size, whatever is on it.
        ui.advance_cursor_after_rect(rect);
        let room = UiBuilder::new().max_rect(rect);
        let mut on = ui.new_child(room.layout(Layout::top_down(Align::Min)));
        draw(&mut on);
        if strip.ruled {
            let line = egui::Stroke::new(1., palette::current().edge);
            let painter = ui.painter();
            match strip.wall {
                Wall::Top => painter.hline(rect.x_range(), rect.bottom() - 0.5, line),
                Wall::Bottom => painter.hline(rect.x_range(), rect.top() + 0.5, line),
                Wall::Left => painter.vline(rect.right() - 0.5, rect.y_range(), line),
                Wall::Right => painter.vline(rect.left() + 0.5, rect.y_range(), line),
            };
        }
        rect
    };
    let across = |panel: egui::TopBottomPanel,
                  fill: &mut dyn FnMut(&mut egui::Ui) -> egui::Rect| {
        let panel = panel.exact_height(size).resizable(false).frame(frame);
        panel.show_separator_line(false).show(ctx, fill).inner
    };
    let down = |panel: egui::SidePanel, fill: &mut dyn FnMut(&mut egui::Ui) -> egui::Rect| {
        let panel = panel.exact_width(size).resizable(false).frame(frame);
        panel.show_separator_line(false).show(ctx, fill).inner
    };
    let rect = match strip.wall {
        Wall::Top => across(egui::TopBottomPanel::top(id), &mut fill),
        Wall::Bottom => across(egui::TopBottomPanel::bottom(id), &mut fill),
        Wall::Left => down(egui::SidePanel::left(id), &mut fill),
        Wall::Right => down(egui::SidePanel::right(id), &mut fill),
    };
    pull(ctx, id.with("edge"), strip, rect)
}

/// The size the person is pulling it to. What they pull lies over the page,
/// which may have a part right beside a narrow strip.
fn pull(ctx: &egui::Context, id: Id, strip: Strip, rect: egui::Rect) -> Option<f32> {
    let grab = native(strip.grab(Rect {
        x: rect.left(),
        y: rect.top(),
        width: rect.width(),
        height: rect.height(),
    }));
    let edge = egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(grab.min)
        .movable(false)
        .constrain(false)
        .fade_in(false)
        .sense(Sense::hover())
        .show(ctx, |ui| {
            let edge = ui.allocate_rect(grab, Sense::drag());
            edge.widget_info(|| WidgetInfo::labeled(WidgetType::Other, true, "Resize panel"));
            edge
        });
    let edge = edge.inner.on_hover_and_drag_cursor(match strip.wall {
        Wall::Top | Wall::Bottom => CursorIcon::ResizeVertical,
        Wall::Left | Wall::Right => CursorIcon::ResizeHorizontal,
    });
    let from = id.with("from");
    let Some(at) = edge.interact_pointer_pos().filter(|_| edge.dragged()) else {
        ctx.data_mut(|data| data.remove::<f32>(from));
        return None;
    };
    let (reach, size) = match strip.wall {
        Wall::Left => (at.x - rect.left(), rect.width()),
        Wall::Right => (rect.right() - at.x, rect.width()),
        Wall::Top => (at.y - rect.top(), rect.height()),
        Wall::Bottom => (rect.bottom() - at.y, rect.height()),
    };
    // The app takes the size up on the next frame.
    if ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
        ctx.request_repaint();
    }
    // The edge was seldom taken exactly where it is.
    let off = ctx.data_mut(|data| *data.get_temp_mut_or(from, size - reach));
    Some((reach + off).max(0.))
}
