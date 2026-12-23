//! A picture that takes the pointer: a Tab stop with a ring over whatever the
//! page paints there.
use super::native;
use crate::design::palette;
use crate::surface::Rect;
use egui::{Context, EventFilter, Id, LayerId, Response, Sense, WidgetInfo, WidgetType};

/// The target that has the keyboard, for as long as it is on the page.
#[derive(Default)]
struct Ringed {
    target: Option<Id>,
    /// Where to draw its ring this pass.
    ring: Option<(LayerId, egui::Rect)>,
}
impl egui::Plugin for Ringed {
    fn debug_name(&self) -> &'static str {
        "axui target"
    }
    /// The page paints a target after claiming it, so the ring waits for the
    /// end of the page. It lies in the page's own layer, under what is over it.
    fn on_end_pass(&mut self, ctx: &Context) {
        let Some((layer, seen)) = self.ring.take() else {
            self.target = None;
            return;
        };
        let line = egui::Stroke::new(2., palette::current().accent);
        let painter = egui::Painter::new(ctx.clone(), layer, seen);
        painter.rect_stroke(seen, 0., line, egui::StrokeKind::Inside);
    }
}

/// Whether what has the keyboard is a target, which has no use for a key.
pub fn focused(ctx: &Context) -> bool {
    let target = ctx.with_plugin(|own: &mut Ringed| own.target).flatten();
    target.is_some() && target == ctx.memory(|m| m.focused())
}

/// Claims `rect` for one.
pub fn claim(ui: &mut egui::Ui, rect: Rect, name: &str, sense: Sense) -> Response {
    let on = ui.is_enabled();
    let resp = ui.allocate_rect(native(rect), sense);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Image, on, name));
    if resp.has_focus() {
        // The keyboard points at no place in it, so the page has the arrows.
        let filter = EventFilter {
            horizontal_arrows: true,
            vertical_arrows: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, filter));
        let seen = resp.rect.intersect(ui.clip_rect());
        // Added once, however often this asks.
        ui.ctx().add_plugin(Ringed::default());
        ui.ctx().with_plugin(|own: &mut Ringed| {
            own.target = Some(resp.id);
            own.ring = Some((ui.layer_id(), seen));
        });
    }
    resp
}
