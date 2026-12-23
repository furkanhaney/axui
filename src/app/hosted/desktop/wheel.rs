//! What the wheel turned this frame, whoever has taken it since: a part that
//! scrolls, or a target that has the wheel to itself, leaves egui none of it.
use egui::Context;

#[derive(Default)]
struct Turned(f32);
impl egui::Plugin for Turned {
    fn debug_name(&self) -> &'static str {
        "axui wheel"
    }
    /// Added in the middle of a frame, it takes what is left by then.
    fn setup(&mut self, ctx: &Context) {
        self.on_begin_pass(ctx);
    }
    fn on_begin_pass(&mut self, ctx: &Context) {
        self.0 = ctx.input(|i| i.smooth_scroll_delta.y);
    }
}

pub fn turned(ctx: &Context) -> f32 {
    ctx.add_plugin(Turned::default());
    let turned = ctx.with_plugin(|own: &mut Turned| own.0);
    turned.unwrap_or_default()
}

/// Keeps the wheel from what a target stands on.
pub fn take(ctx: &Context) {
    turned(ctx);
    ctx.input_mut(|i| i.smooth_scroll_delta.y = 0.);
}
