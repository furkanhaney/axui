//! An app's own textures in a window that egui draws with wgpu.
use crate::app::hosted::gpu::{Gpu, GpuImage, Shows};
use eframe::egui_wgpu::{RenderState, Renderer};
use egui::{mutex::RwLock, Color32, Pos2, TextureId};
use std::sync::{Arc, Mutex, PoisonError};

/// A picture no longer shown, and the pass it was first seen to be so.
type Gone = (TextureId, Option<u64>);

struct Textures {
    ctx: egui::Context,
    renderer: Arc<RwLock<Renderer>>,
    gone: Mutex<Vec<Gone>>,
}
impl Shows for Textures {
    fn adopt(&self, device: &wgpu::Device, texture: &wgpu::TextureView) -> u64 {
        let blend = wgpu::FilterMode::Linear;
        let mut renderer = self.renderer.write();
        match renderer.register_native_texture(device, texture, blend) {
            TextureId::User(id) | TextureId::Managed(id) => id,
        }
    }
    fn release(&self, id: u64) {
        // Not even the pass is asked: egui may be busy when a picture goes.
        let mut gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
        gone.push((TextureId::User(id), None));
    }
    fn shown(&self) {
        let now = self.ctx.cumulative_pass_nr();
        let mut gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
        if gone.is_empty() {
            return;
        }
        let mut renderer = self.renderer.write();
        gone.retain_mut(|(id, since)| {
            let old = since.get_or_insert(now).saturating_add(1) < now;
            if old {
                renderer.free_texture(id);
            }
            !old
        });
    }
}

pub fn gpu(ctx: &egui::Context, state: &RenderState) -> Gpu {
    let info = state.adapter.get_info();
    Gpu {
        device: state.device.clone(),
        queue: state.queue.clone(),
        about: format!(
            "{:?} · {} · {:?}",
            info.backend, info.name, state.target_format
        ),
        shows: Arc::new(Textures {
            ctx: ctx.clone(),
            renderer: Arc::clone(&state.renderer),
            gone: Mutex::default(),
        }),
    }
}

pub fn paint(painter: &egui::Painter, rect: egui::Rect, image: &GpuImage) {
    image.shows.shown();
    let whole = egui::Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.));
    painter.image(TextureId::User(image.id), rect, whole, Color32::WHITE);
}
