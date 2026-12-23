//! A window on the screen and the picture in it.
use super::list::{changed, draw, Item};
use super::raster::{Area, Pixels};
use softbuffer::{Context, Surface};
use std::num::NonZeroU32;
use std::path::Path;
use std::rc::Rc;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

pub struct View {
    pub window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
    pixels: Pixels,
    /// What `pixels` shows.
    items: Vec<Item>,
}

impl View {
    pub fn open(events: &ActiveEventLoop, attributes: WindowAttributes) -> Result<Self, String> {
        let window = events.create_window(attributes);
        let window = Rc::new(window.map_err(|e| e.to_string())?);
        let context = Context::new(window.clone()).map_err(|e| e.to_string())?;
        let surface = Surface::new(&context, window.clone()).map_err(|e| e.to_string())?;
        Ok(Self {
            window,
            surface,
            pixels: Pixels::default(),
            items: Vec::new(),
        })
    }

    /// Draws what differs from the picture before, and answers where that is.
    pub fn draw(&mut self, items: Vec<Item>) -> Area {
        let size = self.window.inner_size();
        let (width, height) = (size.width as usize, size.height as usize);
        let area = if (self.pixels.width, self.pixels.height) == (width, height) {
            changed(&self.items, &items).and(self.pixels.area())
        } else {
            self.pixels = Pixels::new(width, height);
            self.pixels.area()
        };
        draw(&items, &mut self.pixels, area);
        self.items = items;
        area
    }

    /// Puts `area` of the picture on the screen.
    pub fn show(&mut self, area: Area) -> Result<(), softbuffer::SoftBufferError> {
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
        if buffer.age() != 1 || area.is_empty() {
            buffer.copy_from_slice(&self.pixels.data);
            return buffer.present();
        }
        let row = self.pixels.width;
        for y in area.top as usize..area.bottom as usize {
            let span = y * row + area.left as usize..y * row + area.right as usize;
            buffer[span.clone()].copy_from_slice(&self.pixels.data[span]);
        }
        let side = |from: i32, to: i32| NonZeroU32::new((to - from) as u32);
        match (side(area.left, area.right), side(area.top, area.bottom)) {
            (Some(width), Some(height)) => buffer.present_with_damage(&[softbuffer::Rect {
                x: area.left as u32,
                y: area.top as u32,
                width,
                height,
            }]),
            _ => buffer.present(),
        }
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
