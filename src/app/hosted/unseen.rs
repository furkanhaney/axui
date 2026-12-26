//! Frames of an app that nobody sees.
use super::App;
use crate::app::runtime::AppSpec;

/// What draws one frame of an app.
pub(super) type Frames = Box<dyn Fn(&mut dyn App)>;

/// A page of one size with no window, for a command that runs an app to stress
/// or to time it. Everything a window's frame has done before it is shown is
/// done here.
pub struct Unseen(Frames);

impl Unseen {
    #[must_use]
    pub fn new(spec: &AppSpec, width: f32, height: f32) -> Self {
        Self(frames(spec, width, height))
    }
    pub fn frame(&self, app: &mut dyn App) {
        (self.0)(app);
    }
}

fn frames(spec: &AppSpec, width: f32, height: f32) -> Frames {
    #[cfg(all(
        feature = "own-backend",
        not(any(target_os = "android", target_arch = "wasm32"))
    ))]
    if super::own::wanted() {
        return super::own::unseen::frames(spec, width, height);
    }
    #[cfg(feature = "egui")]
    return super::desktop::unseen(spec, width, height);
    #[cfg(not(feature = "egui"))]
    {
        let _ = (spec, width, height);
        Box::new(|_| {})
    }
}

#[cfg(all(test, any(feature = "egui", feature = "own-backend")))]
mod tests {
    use super::*;
    use crate::app::hosted::Context;

    #[derive(Default)]
    struct Measures(Vec<(f32, f32)>);
    impl App for Measures {
        fn frame(&mut self, ctx: &Context<'_>) {
            self.0.push((ctx.width(), ctx.height()));
            ctx.body(true, |ui| ui.heading("Unseen"));
        }
    }

    fn holds_its_size(page: &Unseen) {
        let mut app = Measures::default();
        page.frame(&mut app);
        page.frame(&mut app);
        assert!(app.0.len() >= 2);
        assert!(app.0.iter().all(|&size| size == (640.0, 480.0)));
    }

    #[test]
    fn every_frame_has_the_size_that_was_asked() {
        holds_its_size(&Unseen::new(&AppSpec::default(), 640.0, 480.0));
    }

    #[cfg(feature = "own-backend")]
    #[test]
    fn our_own_backend_has_them_too() {
        let frames = crate::app::hosted::own::unseen::frames(&AppSpec::default(), 640.0, 480.0);
        holds_its_size(&Unseen(frames));
    }
}
