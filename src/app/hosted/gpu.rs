//! Pictures an app draws itself on the graphics device, such as a 3D scene.
use eframe::egui_wgpu::{RenderState, Renderer};
use std::sync::{Arc, Mutex, PoisonError};

/// A picture no longer shown, and the frame it was last seen to be so.
type Gone = (egui::TextureId, Option<u64>);

/// The graphics device the window is drawn with, from [`Host::gpu`]. An app
/// draws into textures of its own on it and shows them with
/// [`Ui::gpu_image_at`].
///
/// [`Host::gpu`]: super::Host::gpu
/// [`Ui::gpu_image_at`]: super::Ui::gpu_image_at
#[derive(Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// The device in words: its interface, its name and the window's pixels.
    pub about: String,
    renderer: Arc<egui::mutex::RwLock<Renderer>>,
    gone: Arc<Mutex<Vec<Gone>>>,
}
impl Gpu {
    /// A texture as a picture. It may be drawn into anew each frame; make
    /// another when its size changes.
    pub fn image(&self, texture: &wgpu::TextureView) -> GpuImage {
        let blend = wgpu::FilterMode::Linear;
        let mut renderer = self.renderer.write();
        GpuImage {
            id: renderer.register_native_texture(&self.device, texture, blend),
            gpu: self.clone(),
        }
    }
}
impl From<&RenderState> for Gpu {
    fn from(state: &RenderState) -> Self {
        let info = state.adapter.get_info();
        Self {
            device: state.device.clone(),
            queue: state.queue.clone(),
            about: format!(
                "{:?} · {} · {:?}",
                info.backend, info.name, state.target_format
            ),
            renderer: Arc::clone(&state.renderer),
            gone: Arc::default(),
        }
    }
}

/// A texture of the app's, ready to show.
pub struct GpuImage {
    id: egui::TextureId,
    gpu: Gpu,
}
impl GpuImage {
    pub(super) fn paint(&self, painter: &egui::Painter, rect: egui::Rect) {
        self.sweep(painter.ctx().cumulative_pass_nr());
        let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.));
        painter.image(self.id, rect, whole, egui::Color32::WHITE);
    }
    /// Frees what has gone. A picture may still be among the shapes of the
    /// frame it went in, so it is kept until that frame has been drawn.
    fn sweep(&self, now: u64) {
        let mut gone = self.gpu.gone.lock().unwrap_or_else(PoisonError::into_inner);
        if gone.is_empty() {
            return;
        }
        let mut renderer = self.gpu.renderer.write();
        gone.retain_mut(|(id, since)| {
            let old = since.get_or_insert(now).saturating_add(1) < now;
            if old {
                renderer.free_texture(id);
            }
            !old
        });
    }
}
impl Drop for GpuImage {
    fn drop(&mut self) {
        let mut gone = self.gpu.gone.lock().unwrap_or_else(PoisonError::into_inner);
        gone.push((self.id, None));
    }
}
