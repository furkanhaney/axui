//! What of `partition` is drawn with egui, for apps written to egui itself.
use super::*;
use egui::ColorImage;

impl Partition {
    /// [`Self::render_rgb`] as an image of egui's.
    #[must_use]
    pub fn render(&self, k: usize, out_w: usize, out_h: usize) -> ColorImage {
        ColorImage::from_rgb([out_w, out_h], &self.render_rgb(k, out_w, out_h))
    }

    /// [`Self::render_soft_rgb`] as an image of egui's.
    #[must_use]
    pub fn render_soft(&self, k: usize, out_w: usize, out_h: usize, softness: f32) -> ColorImage {
        let rgb = self.render_soft_rgb(k, out_w, out_h, softness);
        ColorImage::from_rgb([out_w, out_h], &rgb)
    }
}
