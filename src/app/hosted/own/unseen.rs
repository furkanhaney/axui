//! Frames that nobody sees: described and drawn as a window's are, and kept in
//! memory. See `hosted::Unseen`.
use super::core::Core;
use super::list::draw;
use super::raster::Pixels;
use super::text::Text;
use crate::app::hosted::unseen::Frames;
use crate::app::hosted::{Context, Waker};
use crate::app::runtime::AppSpec;
use std::cell::{Cell, RefCell};
use std::sync::Arc;

pub fn frames(spec: &AppSpec, width: f32, height: f32) -> Frames {
    let core = Core::new(Text::new(), Waker(Arc::new(|| {})));
    core.with(|s| {
        s.front = true;
        for face in spec.fonts {
            s.text.add_face(face.family, face.bytes.to_vec());
        }
    });
    let pixels = RefCell::new(Pixels::new(width as usize, height as usize));
    let now = Cell::new(0.0);
    Box::new(move |app| {
        now.set(now.get() + 1.0 / 60.0);
        core.settled((width, height), 1.0, now.get(), |core| {
            app.frame(&Context(core, None));
        });
        let items = core.with(|s| std::mem::take(&mut s.items));
        let mut pixels = pixels.borrow_mut();
        let whole = pixels.area();
        draw(&items, &mut pixels, &[whole]);
    })
}
