//! Pictures an app draws itself on the graphics device, such as a 3D scene.
use std::sync::Arc;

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
    pub(super) shows: Arc<dyn Shows>,
}
impl Gpu {
    /// A texture as a picture. It may be drawn into anew each frame; make
    /// another when its size changes.
    pub fn image(&self, texture: &wgpu::TextureView) -> GpuImage {
        GpuImage {
            id: self.shows.adopt(&self.device, texture),
            shows: Arc::clone(&self.shows),
        }
    }
}

/// What draws the window, as far as an app's own textures go.
pub(super) trait Shows: Send + Sync {
    /// Takes a texture in, and answers what it is called from now on.
    fn adopt(&self, device: &wgpu::Device, texture: &wgpu::TextureView) -> u64;
    /// The picture is not shown again. It may still be in the frame being
    /// described, so what draws it lets it go only after that.
    fn release(&self, id: u64);
    /// A picture is being described, which is a time to let others go.
    #[cfg(feature = "egui")]
    fn shown(&self);
}

/// A texture of the app's, ready to show.
pub struct GpuImage {
    pub(super) id: u64,
    pub(super) shows: Arc<dyn Shows>,
}
impl Drop for GpuImage {
    fn drop(&mut self) {
        self.shows.release(self.id);
    }
}
