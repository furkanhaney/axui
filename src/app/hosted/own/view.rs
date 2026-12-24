//! A window on the screen, the picture in it, and the same page as assistive
//! technology is told of it.
use super::list::{changed, draw, Item};
use super::raster::{Area, Pixels};
use super::window::Told;
use accesskit::TreeUpdate;
use accesskit_winit::Adapter;
use softbuffer::{Context, Surface};
use std::num::NonZeroU32;
use std::path::Path;
use std::rc::Rc;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::{Window, WindowAttributes};

pub struct View {
    pub window: Rc<Window>,
    /// What tells the system's assistive technology.
    adapter: Adapter,
    surface: Surface<Rc<Window>, Rc<Window>>,
    pixels: Pixels,
    /// What `pixels` shows.
    items: Vec<Item>,
}

impl View {
    pub fn open(
        events: &ActiveEventLoop,
        attributes: WindowAttributes,
        proxy: EventLoopProxy<Told>,
    ) -> Result<Self, String> {
        // The adapter has to be there before the window is seen.
        let window = events.create_window(attributes.with_visible(false));
        let window = Rc::new(window.map_err(|e| e.to_string())?);
        let adapter = Adapter::with_event_loop_proxy(events, &window, proxy);
        window.set_visible(true);
        let context = Context::new(window.clone()).map_err(|e| e.to_string())?;
        let surface = Surface::new(&context, window.clone()).map_err(|e| e.to_string())?;
        Ok(Self {
            window,
            adapter,
            surface,
            pixels: Pixels::default(),
            items: Vec::new(),
        })
    }

    /// Lets the adapter know where the window is and whether it is in front.
    pub fn pass_on(&mut self, event: &WindowEvent) {
        self.adapter.process_event(&self.window, event);
    }
    /// Tells of the page, if anyone listens.
    pub fn tell(&mut self, tree: impl FnOnce() -> TreeUpdate) {
        self.adapter.update_if_active(tree);
    }

    /// Draws what differs from the picture before, and answers where that is.
    pub fn draw(&mut self, items: Vec<Item>) -> Vec<Area> {
        let size = self.window.inner_size();
        let (width, height) = (size.width as usize, size.height as usize);
        let areas = if (self.pixels.width, self.pixels.height) == (width, height) {
            let whole = self.pixels.area();
            let seen = changed(&self.items, &items);
            let seen = seen.into_iter().map(|area| area.and(whole));
            seen.filter(|area| !area.is_empty()).collect()
        } else {
            self.pixels = Pixels::new(width, height);
            vec![self.pixels.area()]
        };
        draw(&items, &mut self.pixels, &areas);
        self.items = items;
        areas
    }

    /// Puts `areas` of the picture on the screen.
    pub fn show(&mut self, areas: &[Area]) -> Result<(), softbuffer::SoftBufferError> {
        let (Some(width), Some(height)) = (
            NonZeroU32::new(self.pixels.width as u32),
            NonZeroU32::new(self.pixels.height as u32),
        ) else {
            return Ok(());
        };
        self.surface.resize(width, height)?;
        let mut buffer = self.surface.buffer_mut()?;
        self.window.pre_present_notify();
        // The system may hand back an older picture or an empty one; only
        // over the last one is it enough to copy what changed.
        if buffer.age() != 1 || areas.is_empty() {
            buffer.copy_from_slice(&self.pixels.data);
            return buffer.present();
        }
        let row = self.pixels.width;
        for area in areas {
            for y in area.top as usize..area.bottom as usize {
                let span = y * row + area.left as usize..y * row + area.right as usize;
                buffer[span.clone()].copy_from_slice(&self.pixels.data[span]);
            }
        }
        let side = |from: i32, to: i32| NonZeroU32::new((to - from) as u32);
        let place = |area: &Area| {
            Some(softbuffer::Rect {
                x: area.left as u32,
                y: area.top as u32,
                width: side(area.left, area.right)?,
                height: side(area.top, area.bottom)?,
            })
        };
        let places: Vec<_> = areas.iter().filter_map(place).collect();
        buffer.present_with_damage(&places)
    }

    pub fn write(&self, path: &Path) -> Result<(), String> {
        let (width, height) = (self.pixels.width as u32, self.pixels.height as u32);
        let bytes = self.pixels.data.iter().flat_map(|pixel| {
            let [_, r, g, b] = pixel.to_be_bytes();
            [r, g, b, 255]
        });
        image::RgbaImage::from_raw(width, height, bytes.collect())
            .ok_or("no picture")?
            .save(path)
            .map_err(|e| e.to_string())
    }
}
