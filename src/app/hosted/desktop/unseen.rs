//! Frames of an app that nobody sees.
use crate::app::hosted::{App, Context};
use crate::app::runtime::{self, AppSpec};

/// The largest picture a desktop's graphics card takes, on one side.
const PICTURE: usize = 16384;

/// A page of one size with no window, for a command that runs an app to stress
/// or to time it. Everything a window's frame has done before it reaches the
/// graphics card is done here.
pub struct Unseen {
    ctx: egui::Context,
    size: egui::Vec2,
}

impl Unseen {
    #[must_use]
    pub fn new(spec: &AppSpec, width: f32, height: f32) -> Self {
        let ctx = egui::Context::default();
        runtime::install(spec, &ctx);
        Self {
            ctx,
            size: egui::vec2(width, height),
        }
    }

    pub fn frame(&self, app: &mut dyn App) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.size)),
            max_texture_side: Some(PICTURE),
            ..Default::default()
        };
        let out = self.ctx.run(input, |ctx| app.frame(&Context(ctx, None)));
        drop(self.ctx.tessellate(out.shapes, out.pixels_per_point));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Measures(Vec<(f32, f32)>);
    impl App for Measures {
        fn frame(&mut self, ctx: &Context<'_>) {
            self.0.push((ctx.width(), ctx.height()));
            ctx.body(true, |ui| ui.heading("Unseen"));
        }
    }

    #[test]
    fn every_frame_has_the_size_that_was_asked() {
        let page = Unseen::new(&AppSpec::default(), 640.0, 480.0);
        let mut app = Measures::default();
        page.frame(&mut app);
        page.frame(&mut app);
        assert!(app.0.len() >= 2);
        assert!(app.0.iter().all(|&size| size == (640.0, 480.0)));
    }
}
