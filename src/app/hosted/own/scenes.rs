//! Pictures an app draws itself on the graphics device. The window's own
//! drawing is done without one, so what the app drew is fetched back, in the
//! size it is shown, and is a picture like any other from then on.
use super::list::{Item, Shape};
use super::raster::{Picture, Round, View};
use crate::app::hosted::gpu::{Gpu, Shows};
use std::collections::HashMap;
use std::future::Future;
use std::pin::pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// What the copies are made of. Its bytes are a [`Picture`]'s.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Draws the texture over all of the copy. An app's colours come multiplied
/// by how opaque they are, and a picture's do not.
const SHADER: &str = "
@group(0) @binding(0) var shown: texture_2d<f32>;
@group(0) @binding(1) var blend: sampler;
struct Corner { @builtin(position) at: vec4<f32>, @location(0) on: vec2<f32> }
@vertex fn corner(@builtin(vertex_index) i: u32) -> Corner {
    let on = vec2<f32>(f32(i & 1u) * 2.0, f32(i >> 1u) * 2.0);
    return Corner(vec4<f32>(on.x * 2.0 - 1.0, 1.0 - on.y * 2.0, 0.0, 1.0), on);
}
@fragment fn pixel(corner: Corner) -> @location(0) vec4<f32> {
    let own = textureSample(shown, blend, corner.on);
    if own.a <= 0.0 { return vec4<f32>(0.0); }
    return vec4<f32>(own.rgb / own.a, own.a);
}";

/// A copy of one texture in the size it is shown, on its way back.
struct Copy {
    size: (u32, u32),
    target: wgpu::Texture,
    buffer: wgpu::Buffer,
    /// What came back last.
    picture: Arc<Picture>,
}
impl Copy {
    fn new(device: &wgpu::Device, size: (u32, u32)) -> Self {
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("axui scene"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("axui scene"),
            size: u64::from(row(size.0)) * u64::from(size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Self {
            size,
            target,
            buffer,
            picture: Arc::default(),
        }
    }
    /// Draws the texture that is `bound` in its size and sends it back.
    fn ask(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        pipeline: &wgpu::RenderPipeline,
        bound: &wgpu::BindGroup,
    ) {
        let view = self.target.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: Default::default(),
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bound, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row(self.size.0)),
                    rows_per_image: None,
                },
            },
            extent(self.size),
        );
    }
    /// Reads what came back. A picture with the same pixels stays the one it
    /// was, so that nothing of it is drawn again.
    fn read(&mut self) {
        let (width, height) = (self.size.0 as usize, self.size.1 as usize);
        let bytes = self.buffer.slice(..).get_mapped_range();
        let rows = || bytes.chunks_exact(row(self.size.0) as usize);
        let own = self.picture.pixels.chunks_exact(width * 4);
        let same = own.len() == height && own.zip(rows()).all(|(a, b)| *a == b[..width * 4]);
        if !same {
            let mut pixels = Vec::with_capacity(width * height * 4);
            for row in rows() {
                pixels.extend_from_slice(&row[..width * 4]);
            }
            self.picture = Arc::new(Picture::new(width, height, pixels));
        }
    }
}
fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}
/// The bytes of a row, which a device wants in steps.
fn row(width: u32) -> u32 {
    (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

/// The textures an app shows, by what they are called.
#[derive(Default)]
struct Adopted {
    views: Mutex<HashMap<u64, wgpu::TextureView>>,
    /// Let go by the app, perhaps after it showed them in this frame.
    gone: Mutex<Vec<u64>>,
    next: AtomicU64,
}
impl Adopted {
    fn views(&self) -> MutexGuard<'_, HashMap<u64, wgpu::TextureView>> {
        self.views.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
impl Adopted {
    /// Forgets what was let go, once a frame is done with it.
    fn sweep(&self) {
        let mut gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
        let mut views = self.views();
        for id in gone.drain(..) {
            views.remove(&id);
        }
    }
}
impl Shows for Adopted {
    fn adopt(&self, _: &wgpu::Device, texture: &wgpu::TextureView) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.views().insert(id, texture.clone());
        id
    }
    fn release(&self, id: u64) {
        let mut gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
        gone.push(id);
    }
    #[cfg(feature = "egui")]
    fn shown(&self) {}
}

/// The graphics device of a window, for the apps in it that ask for one.
pub struct Scenes {
    pub gpu: Gpu,
    adopted: Arc<Adopted>,
    pipeline: wgpu::RenderPipeline,
    blend: wgpu::Sampler,
    /// One for every place a texture is shown at in another size.
    copies: HashMap<(u64, (u32, u32)), Copy>,
}

impl Scenes {
    /// Looks for a device. It may take a moment, so only an app that asks for
    /// one waits for it.
    pub fn open() -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env()
                .unwrap_or(wgpu::Backends::PRIMARY | wgpu::Backends::GL),
            flags: wgpu::InstanceFlags::from_build_config().with_env(),
            backend_options: wgpu::BackendOptions::from_env_or_default(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
        });
        let adapter =
            ready(
                instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::from_env()
                        .unwrap_or(wgpu::PowerPreference::HighPerformance),
                    ..Default::default()
                }),
            )
            .map_err(|e| e.to_string())?;
        let info = adapter.get_info();
        let limits = if info.backend == wgpu::Backend::Gl {
            wgpu::Limits::downlevel_webgl2_defaults()
        } else {
            wgpu::Limits::default()
        };
        let (device, queue) = ready(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("axui"),
            required_limits: limits.using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| e.to_string())?;
        let about = format!("{:?} · {} · {FORMAT:?}", info.backend, info.name);
        Ok(Self::on(device, queue, about))
    }

    fn on(device: wgpu::Device, queue: wgpu::Queue, about: String) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("axui scene"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("axui scene"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("pixel"),
                compilation_options: Default::default(),
                targets: &[Some(FORMAT.into())],
            }),
            multiview: None,
            cache: None,
        });
        let blend = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let adopted = Arc::new(Adopted::default());
        Self {
            gpu: Gpu {
                device,
                queue,
                about,
                shows: adopted.clone(),
            },
            adopted,
            pipeline,
            blend,
            copies: HashMap::new(),
        }
    }

    /// Puts what the app drew in the place of every scene among `items`. It is
    /// done once the page is described, as an app may draw until then.
    pub fn develop(&mut self, items: &mut [Item]) {
        let most = self.gpu.device.limits().max_texture_dimension_2d;
        let wanted = |shape: &Shape| match shape {
            Shape::Scene(id, place) => Some(((*id, size(*place, most)), *place)),
            _ => None,
        };
        let mut shown: Vec<_> = items
            .iter()
            .filter_map(|item| wanted(&item.shape))
            .collect();
        shown.sort_unstable_by_key(|(key, _)| *key);
        shown.dedup_by_key(|(key, _)| *key);
        // What is not shown now is let go.
        let keys: Vec<_> = shown.into_iter().map(|(key, _)| key).collect();
        self.copies.retain(|key, _| keys.contains(key));
        if !keys.is_empty() {
            self.fetch(&keys);
        }
        self.adopted.sweep();
        for item in items {
            if let Some((key, place)) = wanted(&item.shape) {
                let copy = self.copies.get(&key);
                let picture = copy.map(|copy| copy.picture.clone()).unwrap_or_default();
                if !picture.pixels.is_empty() {
                    let whole = View::part([0.0, 0.0, 1.0, 1.0]);
                    item.shape = Shape::Picture(picture, place, whole);
                }
            }
        }
    }

    fn fetch(&mut self, keys: &[(u64, (u32, u32))]) {
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut asked = Vec::new();
        for &key in keys {
            let Some(view) = self.adopted.views().get(&key.0).cloned() else {
                continue;
            };
            let copy = self.copies.entry(key);
            let copy = copy.or_insert_with(|| Copy::new(device, key.1));
            let bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.blend),
                    },
                ],
            });
            copy.ask(&mut encoder, &self.pipeline, &bound);
            asked.push(key);
        }
        queue.submit([encoder.finish()]);
        let came = Arc::new(Mutex::new(Vec::new()));
        for key in asked {
            if let Some(copy) = self.copies.get(&key) {
                let came = Arc::clone(&came);
                let slice = copy.buffer.slice(..);
                slice.map_async(wgpu::MapMode::Read, move |read| {
                    if read.is_ok() {
                        let mut came = came.lock().unwrap_or_else(PoisonError::into_inner);
                        came.push(key);
                    }
                });
            }
        }
        // A device that is gone brings nothing back, and what came last stays.
        if let Err(error) = device.poll(wgpu::PollType::wait_indefinitely()) {
            eprintln!("axui: the graphics device does not answer: {error}");
        }
        let came = std::mem::take(&mut *came.lock().unwrap_or_else(PoisonError::into_inner));
        for key in came {
            if let Some(copy) = self.copies.get_mut(&key) {
                copy.read();
                copy.buffer.unmap();
            }
        }
    }
}

/// How many pixels a place has, as far as the device can make as many.
fn size(place: Round, most: u32) -> (u32, u32) {
    let side = |length: f32| (length.round() as u32).clamp(1, most);
    (
        side(place.right - place.left),
        side(place.bottom - place.top),
    )
}

/// What `asked` comes to. On a desktop the library answers at once.
fn ready<T>(asked: impl Future<Output = T>) -> T {
    let mut asked = pin!(asked);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(answer) = asked.as_mut().poll(&mut context) {
            return answer;
        }
        std::thread::yield_now();
    }
}

#[cfg(test)]
mod tests {
    use super::super::raster::Area;
    use super::*;

    /// A texture of the app's, all in one colour.
    fn texture(gpu: &Gpu, size: (u32, u32), color: wgpu::Color) -> wgpu::TextureView {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        paint(gpu, &view, color);
        view
    }
    fn paint(gpu: &Gpu, view: &wgpu::TextureView, color: wgpu::Color) {
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        }));
        gpu.queue.submit([encoder.finish()]);
    }
    fn item(id: u64, width: f32, height: f32) -> Item {
        let place = Round {
            left: 3.0,
            top: 5.0,
            right: 3.0 + width,
            bottom: 5.0 + height,
            radius: 0.0,
        };
        Item {
            layer: 0,
            clip: Area::default(),
            paint: [255; 4],
            shape: Shape::Scene(id, place),
        }
    }
    fn picture(item: &Item) -> Arc<Picture> {
        match &item.shape {
            Shape::Picture(picture, ..) => picture.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn what_an_app_drew_on_the_device_is_a_picture_of_its_place() {
        // A machine that builds this may have no device at all.
        let mut scenes = match Scenes::open() {
            Ok(scenes) => scenes,
            Err(error) => return eprintln!("not tested: {error}"),
        };
        let gpu = scenes.gpu.clone();
        let blue = texture(&gpu, (64, 32), wgpu::Color::BLUE);
        // Half seen through: its red comes multiplied, and leaves whole.
        let veil = wgpu::Color {
            r: 0.4,
            g: 0.0,
            b: 0.0,
            a: 0.4,
        };
        let veil = texture(&gpu, (8, 8), veil);
        let (first, second) = (gpu.image(&blue), gpu.image(&veil));

        // Another width than a device copies at once, and the same one twice.
        let page = || {
            [
                item(first.id, 33.0, 17.0),
                item(second.id, 5.0, 9.0),
                item(first.id, 33.0, 17.0),
            ]
        };
        let mut items = page();
        scenes.develop(&mut items);
        let shown = picture(&items[0]);
        assert_eq!((shown.width, shown.height), (33, 17));
        assert_eq!(shown.pixels.len(), 33 * 17 * 4);
        assert!(shown.pixels.chunks(4).all(|p| p == [0, 0, 255, 255]));
        assert!(Arc::ptr_eq(&shown, &picture(&items[2])));
        let seen = picture(&items[1]);
        assert!(seen.pixels.chunks(4).all(|p| p == [255, 0, 0, 102]));

        // The same drawing is the same picture, and a new one is not.
        let mut again = page();
        scenes.develop(&mut again);
        assert_eq!(items, again);
        paint(&gpu, &blue, wgpu::Color::GREEN);
        scenes.develop(&mut items);
        let mut after = page();
        scenes.develop(&mut after);
        assert_eq!(picture(&after[0]).pixels[..4], [0, 255, 0, 255]);

        // One the app lets go is still in the frame it was shown in, and is
        // not kept after it.
        paint(&gpu, &blue, wgpu::Color::RED);
        let mut last = page();
        drop(first);
        scenes.develop(&mut last);
        assert_eq!(picture(&last[0]).pixels[..4], [255, 0, 0, 255]);
        assert_eq!(scenes.adopted.views().len(), 1);
        scenes.develop(&mut []);
        assert!(scenes.copies.is_empty());
    }
}
