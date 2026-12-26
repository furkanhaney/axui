//! Frames that nobody sees: described and tessellated, and not sent to the
//! graphics card. See `hosted::Unseen`.
use crate::app::hosted::unseen::Frames;
use crate::app::hosted::Context;
use crate::app::runtime::{self, AppSpec};

/// The largest picture a desktop's graphics card takes, on one side.
const PICTURE: usize = 16384;

pub fn frames(spec: &AppSpec, width: f32, height: f32) -> Frames {
    let ctx = egui::Context::default();
    runtime::install(spec, &ctx);
    let size = egui::vec2(width, height);
    Box::new(move |app| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            max_texture_side: Some(PICTURE),
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| app.frame(&Context(ctx, None)));
        drop(ctx.tessellate(out.shapes, out.pixels_per_point));
    })
}
