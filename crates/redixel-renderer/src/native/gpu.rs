//! The GPU half of the native renderer, generic over the `wgpu-hal` API it
//! runs on.

use std::{borrow::Borrow, iter, mem::ManuallyDrop, num::NonZeroU64, sync::Arc, time::Duration};

use hal::{Adapter as _, CommandEncoder as _, Device as _, Instance as _, Queue as _, Surface as _};
use raw_window_handle::HasDisplayHandle as _;
use redixel_core::{
    Blend, Bloom, Camera3d, InternalResolution, Layer, RedixelError, ScaleFilter, TextureFilter, TextureId, Viewport,
};
use redixel_math::{Color, Vec2};
use redixel_profile as profile;
use wgpu_hal as hal;
use wgpu_types as wgt;
use winit::{dpi::PhysicalSize, window::Window};

use super::{
    api::{ApiExt, create_buffer, gpu_err, write_mapped},
    bloom::BloomChain,
    pipelines::Pipelines,
    present::{PresentJob, Presenter},
    stream::{Stream, StreamBuffer},
    target::Target,
    textures::{GpuTexture, Textures, Upload},
};
use crate::{
    bloom::{BloomParams, glows},
    config::{RendererConfig, is_vsync, resolve_present_mode, uniforms_2d, uniforms_3d},
    decode::{CHECKERBOARD_CELL, CHECKERBOARD_SIZE, WHITE_PIXEL_RGBA, check_rgba, checkerboard_rgba, decode_rgba},
    geometry::{DrawRun, Geometry},
    layers::{LayerQueue, Layers},
    quad::{Batch2d, RunKind},
    shader::{DEPTH_FORMAT, GlobalUniforms, HDR_FORMAT},
};

const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(1);

/// Frame slots the CPU may record ahead of the GPU.
const FRAMES_IN_FLIGHT: usize = 2;

/// Swapchain images the presentation engine may queue, within what the
/// surface allows. Fewer stalls the frame thread on present at high frame
/// rates.
const FRAME_LATENCY: u32 = 4;

/// [`FRAME_LATENCY`] when every queued image waits its turn on screen, where
/// each extra one delays input by a whole display refresh.
const VSYNC_FRAME_LATENCY: u32 = 2;

/// The surface format to pick when offered: BGRA is the byte order compositors
/// and display engines use natively, so RGBA, which drivers often list first,
/// can cost a conversion per frame on the way to the screen.
const PREFERRED_FORMAT: wgt::TextureFormat = wgt::TextureFormat::Bgra8UnormSrgb;

/// A uniform buffer and the bind group exposing it.
struct Uniform<A: hal::Api> {
    buffer: A::Buffer,
    group:  A::BindGroup,
}

impl<A: hal::Api> Uniform<A> {
    fn new(device: &A::Device, layout: &A::BindGroupLayout, size: usize, label: &str) -> Result<Self, RedixelError> {
        let size: u64 = size as u64;
        let buffer: A::Buffer =
            create_buffer::<A>(device, label, size, wgt::BufferUses::UNIFORM | wgt::BufferUses::MAP_WRITE)?;

        let binding: hal::BufferBinding<'_, A::Buffer> =
            hal::BufferBinding::new_unchecked(&buffer, 0, NonZeroU64::new(size));
        // SAFETY: the binding covers exactly the buffer just created, matching
        // `layout`'s single uniform entry.
        let group: Result<A::BindGroup, hal::DeviceError> = unsafe {
            device.create_bind_group(&hal::BindGroupDescriptor {
                label: Some(label),
                layout,
                buffers: &[binding],
                samplers: &[],
                textures: &[],
                acceleration_structures: &[],
                external_textures: &[],
                entries: &[hal::BindGroupEntry {
                    binding:        0,
                    resource_index: 0,
                    count:          1,
                }],
            })
        };

        match group {
            Ok(group) => Ok(Self { buffer, group }),
            Err(e) => {
                // SAFETY: nothing has used the buffer yet.
                unsafe { device.destroy_buffer(buffer) };
                Err(gpu_err(e))
            }
        }
    }

    /// # Safety
    ///
    /// No pending submission references this uniform.
    unsafe fn destroy(self, device: &A::Device) {
        unsafe {
            device.destroy_bind_group(self.group);
            device.destroy_buffer(self.buffer);
        }
    }
}

/// What a frame slot writes for one 2D layer.
struct LayerSlot<A: ApiExt> {
    globals: Uniform<A>,
    stream:  Stream<A>,
}

/// Everything one in-flight frame writes, reusable once `fence_value` has passed.
struct Frame<A: ApiExt> {
    encoder:     A::CommandEncoder,
    used:        Vec<A::CommandBuffer>,
    used_views:  Vec<A::TextureView>,
    fence_value: hal::FenceValue,
    globals_3d:  Uniform<A>,
    bloom:       Uniform<A>,
    stream_3d:   Stream<A>,
    layers:      Vec<LayerSlot<A>>,
}

impl<A: ApiExt> Frame<A> {
    fn new(device: &A::Device, queue: &A::Queue, pipelines: &Pipelines<A>) -> Result<Self, RedixelError> {
        // SAFETY: the encoder is created for the queue it submits to.
        let encoder: A::CommandEncoder = unsafe {
            device.create_command_encoder(&hal::CommandEncoderDescriptor {
                label: Some("REDIXEL_FRAME_ENCODER"),
                queue,
            })
        }
        .map_err(gpu_err)?;

        Ok(Self {
            encoder,
            used: Vec::new(),
            used_views: Vec::new(),
            fence_value: 0,
            globals_3d: Uniform::new(
                device,
                &pipelines.globals_layout,
                size_of::<GlobalUniforms>(),
                "REDIXEL_GLOBALS_3D",
            )?,
            bloom: Uniform::new(
                device,
                &pipelines.params_layout,
                size_of::<BloomParams>(),
                "REDIXEL_BLOOM_PARAMS",
            )?,
            stream_3d: Stream::default(),
            layers: Vec::new(),
        })
    }

    /// Makes room for `count` 2D layers.
    fn reserve_layers(
        &mut self,
        device: &A::Device,
        layout: &A::BindGroupLayout,
        count: usize,
    ) -> Result<(), RedixelError> {
        while self.layers.len() < count {
            self.layers.push(LayerSlot {
                globals: Uniform::new(device, layout, size_of::<GlobalUniforms>(), "REDIXEL_GLOBALS_2D")?,
                stream:  Stream::default(),
            });
        }

        Ok(())
    }

    /// Returns the slot's command buffers to its encoder and destroys its
    /// per-frame views.
    ///
    /// # Safety
    ///
    /// The slot's fence value has passed.
    unsafe fn recycle(&mut self, device: &A::Device) {
        unsafe {
            self.encoder.reset_all(self.used.drain(..));
            for view in self.used_views.drain(..) {
                device.destroy_texture_view(view);
            }
        }
    }

    /// # Safety
    ///
    /// The device is idle.
    unsafe fn destroy(mut self, device: &A::Device) {
        unsafe {
            self.recycle(device);
            self.globals_3d.destroy(device);
            self.bloom.destroy(device);
            self.stream_3d.destroy(device);
            for layer in self.layers {
                layer.globals.destroy(device);
                layer.stream.destroy(device);
            }
        }
    }
}

struct Depth<A: hal::Api> {
    texture: A::Texture,
    view:    A::TextureView,
}

impl<A: hal::Api> Depth<A> {
    fn new(device: &A::Device, extent: wgt::Extent3d) -> Result<Self, RedixelError> {
        // SAFETY: plain allocation; the view is created against its own texture.
        unsafe {
            let texture: A::Texture = device
                .create_texture(&hal::TextureDescriptor {
                    label:           Some("REDIXEL_DEPTH"),
                    size:            extent,
                    mip_level_count: 1,
                    sample_count:    1,
                    dimension:       wgt::TextureDimension::D2,
                    format:          DEPTH_FORMAT,
                    usage:           wgt::TextureUses::DEPTH_STENCIL_WRITE,
                    memory_flags:    hal::MemoryFlags::empty(),
                    view_formats:    Vec::new(),
                })
                .map_err(gpu_err)?;

            match device.create_texture_view(
                &texture,
                &hal::TextureViewDescriptor {
                    label:     Some("REDIXEL_DEPTH_VIEW"),
                    format:    DEPTH_FORMAT,
                    dimension: wgt::TextureViewDimension::D2,
                    usage:     wgt::TextureUses::DEPTH_STENCIL_WRITE,
                    range:     wgt::ImageSubresourceRange::default(),
                },
            ) {
                Ok(view) => Ok(Self { texture, view }),
                Err(e) => {
                    device.destroy_texture(texture);
                    Err(gpu_err(e))
                }
            }
        }
    }

    /// # Safety
    ///
    /// No pending submission references the depth attachment.
    unsafe fn destroy(self, device: &A::Device) {
        unsafe {
            device.destroy_texture_view(self.view);
            device.destroy_texture(self.texture);
        }
    }
}

/// What [`Gpu::render`] draws: the CPU-side batches, consumed and cleared.
pub(super) struct FrameInput<'a> {
    pub(super) clear:       Color,
    pub(super) camera_3d:   Camera3d,
    pub(super) layers:      &'a mut Layers,
    pub(super) geometry_3d: &'a mut Geometry,
}

/// The renderer's view of one GPU backend, so the API can be chosen at run
/// time.
pub(super) trait Backend: Send {
    /// Decodes `bytes` into `id`'s slot. The slot is emptied first, so a
    /// failed reload falls back to the checkerboard rather than keeping a
    /// stale image. `filter` picks the sampler the texture is read through.
    fn load_texture(&mut self, id: TextureId, bytes: &[u8], filter: TextureFilter) -> Result<(), RedixelError>;
    /// Uploads RGBA8 `texels` into `id`'s slot, emptied first likewise.
    fn load_texture_rgba(&mut self, id: TextureId, width: u32, height: u32, texels: &[u8]) -> Result<(), RedixelError>;
    fn suspend(&mut self);
    fn resume(&mut self, window: &Arc<dyn Window>) -> Result<(), RedixelError>;
    fn resize(&mut self, new_size: PhysicalSize<u32>);
    /// Renders at `resolution` from here on, and returns the one in effect. One
    /// the device cannot hold is refused, leaving the game rendering straight to
    /// the window.
    fn set_internal_resolution(&mut self, resolution: Option<InternalResolution>) -> Option<InternalResolution>;
    fn set_bloom(&mut self, bloom: Option<Bloom>);
    fn surface_size(&self) -> (u32, u32);
    fn adapter_info(&self) -> &wgt::AdapterInfo;
    fn present_mode(&self) -> wgt::PresentMode;
    /// Has frames wait for the screen's refresh from here on, or not, and returns
    /// whether they do: a surface with no way to do without it stays as it is.
    fn set_vsync(&mut self, on: bool) -> bool;
    /// Records and presents one frame: the layers below zero, the 3D scene,
    /// then the other layers. The batches in `input` are cleared, drawn or not.
    fn render(&mut self, input: FrameInput<'_>, time: f32) -> Result<(), RedixelError>;
}

/// Synchronisation: one fence with a monotonic value. Each frame slot
/// remembers the value its last submission signals, and `render` waits for it
/// before touching anything the slot owns. Texture uploads wait for their own
/// submission; resize, suspend and drop wait for the whole queue.
///
/// Field order is drop order: the window outlives the surface created from it.
pub(super) struct Gpu<A: ApiExt> {
    frames:         Vec<Frame<A>>,
    current:        usize,
    upload_encoder: A::CommandEncoder,
    textures:       ManuallyDrop<Textures<A>>,
    pipelines:      ManuallyDrop<Pipelines<A>>,
    depth:          ManuallyDrop<Depth<A>>,
    depth_fresh:    bool,
    resolution:     Option<InternalResolution>,
    bloom:          Option<Bloom>,
    scene:          Option<Target<A>>,
    bloom_chain:    Option<BloomChain<A>>,
    hdr_format:     wgt::TextureFormat,
    fence:          ManuallyDrop<A::Fence>,
    last_submitted: hal::FenceValue,
    surface_config: hal::SurfaceConfiguration,
    surface_views:  Vec<(u64, A::TextureView)>,
    presenter:      Presenter<A>,
    surface:        Option<Arc<A::Surface>>,
    queue:          Arc<A::Queue>,
    device:         A::Device,
    adapter_info:   wgt::AdapterInfo,
    max_texture:    u32,
    adapter:        A::Adapter,
    instance:       A::Instance,
    _window:        Arc<dyn Window>,
}

impl<A: ApiExt> Gpu<A> {
    pub(super) fn new(window: Arc<dyn Window>, config: &RendererConfig) -> Result<Self, RedixelError> {
        // SAFETY: the display handle belongs to `window`, which `Gpu` keeps
        // alive past the instance.
        let instance: A::Instance = unsafe {
            A::Instance::init(&hal::InstanceDescriptor {
                name:                     "Redixel",
                flags:                    wgt::InstanceFlags::from_build_config().with_env(),
                memory_budget_thresholds: wgt::MemoryBudgetThresholds::default(),
                backend_options:          wgt::BackendOptions::default(),
                telemetry:                None,
                display:                  Some(window.display_handle().map_err(gpu_err)?),
            })
        }
        .map_err(gpu_err)?;

        let surface: A::Surface = create_surface::<A>(&instance, &window)?;
        let (exposed, caps): (hal::ExposedAdapter<A>, hal::SurfaceCapabilities) =
            pick_adapter::<A>(&instance, &surface)?;

        // SAFETY: the limits are the adapter's own.
        let hal::OpenDevice { device, queue }: hal::OpenDevice<A> = unsafe {
            exposed.adapter.open(
                wgt::Features::empty(),
                &exposed.capabilities.limits,
                &wgt::MemoryHints::Performance,
            )
        }
        .map_err(gpu_err)?;

        let surface_config: hal::SurfaceConfiguration =
            surface_config(&caps, window.surface_size(), config.present_mode)?;
        // SAFETY: the configuration was resolved against this surface's
        // capabilities on this adapter.
        unsafe { surface.configure(&device, &surface_config) }.map_err(gpu_err)?;

        log::info!(
            "GPU adapter: {} [{:?} / {:?}], present mode {:?}",
            exposed.info.name,
            exposed.info.device_type,
            exposed.info.backend,
            surface_config.present_mode
        );

        // SAFETY: the adapter is open.
        let hdr: hal::TextureFormatCapabilities = unsafe { exposed.adapter.texture_format_capabilities(HDR_FORMAT) };
        let hdr_format: wgt::TextureFormat = if hdr.contains(
            hal::TextureFormatCapabilities::COLOR_ATTACHMENT_BLEND | hal::TextureFormatCapabilities::SAMPLED_LINEAR,
        ) {
            HDR_FORMAT
        } else {
            surface_config.format
        };

        // SAFETY: plain object creation on the device just opened.
        let fence: A::Fence = unsafe { device.create_fence() }.map_err(gpu_err)?;
        let mut upload_encoder: A::CommandEncoder = unsafe {
            device.create_command_encoder(&hal::CommandEncoderDescriptor {
                label: Some("REDIXEL_UPLOAD_ENCODER"),
                queue: &queue,
            })
        }
        .map_err(gpu_err)?;

        let pipelines: Pipelines<A> = Pipelines::new(&device, surface_config.format)?;
        let frames: Vec<Frame<A>> = (0..FRAMES_IN_FLIGHT)
            .map(|_| Frame::new(&device, &queue, &pipelines))
            .collect::<Result<Vec<Frame<A>>, RedixelError>>()?;
        let depth: Depth<A> = Depth::new(&device, surface_config.extent)?;

        let mut last_submitted: hal::FenceValue = 0;
        let mut upload: Upload<'_, A> = Upload {
            device:         &device,
            queue:          &queue,
            fence:          &fence,
            last_submitted: &mut last_submitted,
            encoder:        &mut upload_encoder,
            layout:         &pipelines.texture_layout,
            sampler:        &pipelines.sampler,
        };
        // SAFETY: the present thread is not running yet, so the queue is ours.
        let textures: Textures<A> = unsafe {
            Textures::new(
                upload.texture("REDIXEL_TEXTURE_DEFAULT", 1, 1, &WHITE_PIXEL_RGBA)?,
                upload.texture(
                    "REDIXEL_TEXTURE_MISSING",
                    CHECKERBOARD_SIZE,
                    CHECKERBOARD_SIZE,
                    &checkerboard_rgba(CHECKERBOARD_SIZE, CHECKERBOARD_CELL),
                )?,
            )
        };

        Ok(Self {
            frames,
            current: 0,
            upload_encoder,
            textures: ManuallyDrop::new(textures),
            pipelines: ManuallyDrop::new(pipelines),
            depth: ManuallyDrop::new(depth),
            depth_fresh: true,
            resolution: None,
            bloom: None,
            scene: None,
            bloom_chain: None,
            hdr_format,
            fence: ManuallyDrop::new(fence),
            last_submitted,
            surface_config,
            surface_views: Vec::new(),
            presenter: Presenter::new(config.present_spin),
            surface: Some(Arc::new(surface)),
            queue: Arc::new(queue),
            device,
            adapter_info: exposed.info,
            max_texture: exposed.capabilities.limits.max_texture_dimension_2d,
            adapter: exposed.adapter,
            instance,
            _window: window,
        })
    }

    /// Applies `surface_config` to the surface, once nothing is using it.
    fn reconfigure_surface(&mut self) {
        self.join_present();

        // SAFETY: the queue is idle, so the swapchain is not in use.
        unsafe {
            let _ = self.queue.wait_for_idle();
            self.drop_surface_views();
            if let Some(surface) = &self.surface
                && let Err(e) = surface.configure(&self.device, &self.surface_config)
            {
                log::error!("Surface reconfiguration failed: {e}");
            }
        }
    }

    /// Creates a texture from tightly packed RGBA8 texels, read through
    /// `filter`'s sampler, waiting for the upload to finish.
    fn upload(
        &mut self,
        label: &str,
        width: u32,
        height: u32,
        texels: &[u8],
        filter: ScaleFilter,
    ) -> Result<GpuTexture<A>, RedixelError> {
        self.join_present();

        let mut upload: Upload<'_, A> = Upload {
            device:         &self.device,
            queue:          &self.queue,
            fence:          &self.fence,
            last_submitted: &mut self.last_submitted,
            encoder:        &mut self.upload_encoder,
            layout:         &self.pipelines.texture_layout,
            sampler:        self.pipelines.sampler(filter),
        };
        // SAFETY: the present thread was just joined, so the queue is ours.
        unsafe { upload.texture(label, width, height, texels) }
    }

    /// Uploads RGBA8 `texels` into `id`'s slot, emptied first, read through
    /// `filter`'s sampler.
    fn upload_rgba(
        &mut self,
        id: TextureId,
        width: u32,
        height: u32,
        texels: &[u8],
        filter: ScaleFilter,
    ) -> Result<(), RedixelError> {
        self.unload_texture(id);
        check_rgba(width, height, texels, self.max_texture)?;

        let label: String = format!("REDIXEL_TEXTURE_{}", id.index());
        let texture: GpuTexture<A> = self.upload(&label, width, height, texels, filter)?;
        self.textures.replace(id, Some(texture));
        Ok(())
    }

    /// Empties `id`'s slot, so drawing with it renders the checkerboard.
    fn unload_texture(&mut self, id: TextureId) {
        if let Some(old) = self.textures.replace(id, None) {
            self.join_present();
            // SAFETY: the queue is idle, so no frame still samples the old texture.
            unsafe {
                let _ = self.queue.wait_for_idle();
                old.destroy(&self.device);
            }
        }
    }

    /// Waits for the present in flight, if any. Called before every queue or
    /// swapchain operation outside `render`.
    fn join_present(&mut self) {
        if let Err(e) = self.presenter.join() {
            log::warn!("Deferred present failed: {e}");
        }
    }

    /// The size everything is drawn at: the scene's, when there is one.
    fn render_extent(&self) -> wgt::Extent3d {
        self.scene
            .as_ref()
            .map_or(self.surface_config.extent, |scene: &Target<A>| scene.extent)
    }

    /// Recreates the depth buffer at [`render_extent`](Self::render_extent).
    ///
    /// # Safety
    ///
    /// The queue is idle.
    unsafe fn rebuild_depth(&mut self) {
        match Depth::new(&self.device, self.render_extent()) {
            Ok(depth) => {
                unsafe { ManuallyDrop::take(&mut self.depth).destroy(&self.device) };
                self.depth = ManuallyDrop::new(depth);
                self.depth_fresh = true;
            }
            Err(e) => log::error!("Depth buffer recreation failed: {e}"),
        }
    }

    /// Rebuilds what frames are drawn into, after a change of resolution, of
    /// window size, or of whether there is bloom.
    fn rebuild_scene(&mut self) {
        self.join_present();

        // SAFETY: the queue is idle, so nothing replaced here is in use.
        unsafe {
            let _ = self.queue.wait_for_idle();
            self.drop_scene();

            if let Err(e) = self.create_scene() {
                log::error!("Cannot render off-screen, so drawing straight to the window: {e}");
                self.drop_scene();
            }

            let format: wgt::TextureFormat = match (&self.scene, self.bloom) {
                (Some(_), Some(_)) => self.hdr_format,
                _ => self.surface_config.format,
            };
            if let Err(e) = self.pipelines.set_shapes_format(&self.device, format) {
                log::error!("Pipeline recreation failed: {e}");
            }

            self.rebuild_depth();
        }
    }

    /// Creates the texture frames are drawn into, and what blooms it, if the
    /// game asked for anything that needs them.
    ///
    /// # Safety
    ///
    /// The queue is idle.
    unsafe fn create_scene(&mut self) -> Result<(), RedixelError> {
        if self.resolution.is_none() && self.bloom.is_none() {
            return Ok(());
        }

        let (extent, filter): (wgt::Extent3d, ScaleFilter) = match self.resolution {
            Some(InternalResolution {
                width, height, filter, ..
            }) => (
                wgt::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                filter,
            ),
            None => (self.surface_config.extent, ScaleFilter::Nearest),
        };
        if extent.width > self.max_texture || extent.height > self.max_texture {
            return Err(gpu_err(format!("the GPU's size limit is {}", self.max_texture)));
        }

        let format: wgt::TextureFormat = match self.bloom {
            Some(_) => self.hdr_format,
            None => self.surface_config.format,
        };
        let scene: &Target<A> = self.scene.insert(Target::new(
            &self.device,
            extent,
            format,
            &self.pipelines.texture_layout,
            self.pipelines.sampler(filter),
        )?);

        if self.bloom.is_some() {
            let chain: &mut BloomChain<A> = match &mut self.bloom_chain {
                Some(chain) => chain,
                none => none.insert(BloomChain::new(&self.device, &self.pipelines, self.hdr_format)?),
            };
            unsafe { chain.retarget(&self.device, &self.pipelines, scene)? };
        }

        Ok(())
    }

    /// # Safety
    ///
    /// The queue is idle.
    unsafe fn drop_scene(&mut self) {
        unsafe {
            if let Some(chain) = &mut self.bloom_chain {
                chain.release(&self.device);
            }
            if let Some(scene) = self.scene.take() {
                scene.destroy(&self.device);
            }
        }
    }

    /// Destroys every view of a swapchain image: the cached ones and those the
    /// frame slots still hold. A DX12 view references its image, and resizing
    /// the swapchain fails while any such reference is left.
    ///
    /// # Safety
    ///
    /// The queue is idle, so no submission still renders into the views.
    unsafe fn drop_surface_views(&mut self) {
        for (_, view) in self.surface_views.drain(..) {
            unsafe { self.device.destroy_texture_view(view) };
        }
        for view in self
            .frames
            .iter_mut()
            .flat_map(|frame: &mut Frame<A>| frame.used_views.drain(..))
        {
            unsafe { self.device.destroy_texture_view(view) };
        }
    }

    fn record(
        &mut self,
        clear: Color,
        camera_3d: Camera3d,
        layers: &mut Layers,
        geometry_3d: &Geometry,
        time: f32,
    ) -> Result<(), RedixelError> {
        let extent: wgt::Extent3d = self.render_extent();
        let Self {
            frames,
            current,
            resolution,
            bloom,
            scene,
            bloom_chain,
            textures,
            pipelines,
            depth,
            depth_fresh,
            fence,
            last_submitted,
            surface_config,
            surface_views,
            presenter,
            surface,
            queue,
            device,
            ..
        } = self;

        let Some(surface) = surface.as_ref() else {
            return Ok(());
        };
        let bloom: Option<Bloom> = bloom.filter(|_: &Bloom| scene.is_some());

        profile::phase("wait_fence");
        let frame: &mut Frame<A> = &mut frames[*current];

        // SAFETY: waiting for the slot's own fence value retires every command
        // buffer, view, uniform and stream the slot recorded last time, so all
        // of them may be reset, destroyed or overwritten from here on.
        let acquired: hal::AcquiredSurfaceTexture<A> = unsafe {
            device.wait(fence, frame.fence_value, None).map_err(gpu_err)?;
            frame.recycle(device);

            profile::phase("uniforms");
            layers.finish();
            frame.reserve_layers(device, &pipelines.globals_layout, layers.drawn().count())?;

            let (width, height): (u32, u32) = (extent.width, extent.height);
            let globals_3d: GlobalUniforms = uniforms_3d(width, height, time, camera_3d);
            write_mapped::<A>(device, &frame.globals_3d.buffer, bytemuck::bytes_of(&globals_3d))?;
            for (slot, queue) in frame.layers.iter().zip(layers.drawn()) {
                let globals_2d: GlobalUniforms = uniforms_2d(width, height, time, queue.camera);
                write_mapped::<A>(device, &slot.globals.buffer, bytemuck::bytes_of(&globals_2d))?;
            }

            if let (Some(bloom), Some(chain)) = (bloom, bloom_chain.as_ref()) {
                let params: BloomParams = BloomParams::new(bloom, chain.level_count());
                write_mapped::<A>(device, &frame.bloom.buffer, bytemuck::bytes_of(&params))?;
            }

            profile::phase("buffer_upload");
            frame
                .stream_3d
                .upload(device, &geometry_3d.vertices, &geometry_3d.indices, &[])?;
            for (slot, queue) in frame.layers.iter_mut().zip(layers.drawn()) {
                let batch: &Batch2d = &queue.batch;
                slot.stream
                    .upload(device, &batch.vertices, &batch.indices, &batch.quads)?;
            }
            frame.encoder.begin_encoding(Some("REDIXEL_FRAME")).map_err(gpu_err)?;

            profile::phase("acquire");
            match presenter
                .join()
                .and_then(|()| surface.acquire_texture(Some(ACQUIRE_TIMEOUT), fence))
            {
                Ok(acquired) => acquired,
                Err(e) => {
                    frame.encoder.discard_encoding();
                    return Err(surface_error(e));
                }
            }
        };

        profile::phase("encode");
        let target: &A::Texture = acquired.texture.borrow();

        // SAFETY: the surface texture was just acquired and leaves its
        // undefined state before the pass clears it; the depth attachment gets
        // the same one-off transition after every (re)creation; everything
        // bound below belongs to this device and outlives the submission,
        // because the slot keeps it until its fence value passes.
        unsafe {
            let fresh_view: Option<A::TextureView> = match A::surface_image_key(target) {
                Some(key) => {
                    if !surface_views
                        .iter()
                        .any(|(cached, _): &(u64, A::TextureView)| *cached == key)
                    {
                        let view: A::TextureView = device
                            .create_texture_view(target, &surface_view(surface_config))
                            .map_err(gpu_err)?;
                        surface_views.push((key, view));
                    }
                    None
                }
                None => Some(
                    device
                        .create_texture_view(target, &surface_view(surface_config))
                        .map_err(gpu_err)?,
                ),
            };
            let view: &A::TextureView = match &fresh_view {
                Some(view) => view,
                None => {
                    let key: Option<u64> = A::surface_image_key(target);
                    surface_views
                        .iter()
                        .find(|(cached, _): &&(u64, A::TextureView)| Some(*cached) == key)
                        .map(|(_, view): &(u64, A::TextureView)| view)
                        .ok_or_else(|| gpu_err("swapchain view cache miss"))?
                }
            };

            frame.encoder.transition_textures(iter::once(hal::TextureBarrier {
                texture: target,
                range:   wgt::ImageSubresourceRange::default(),
                usage:   hal::StateTransition {
                    from: wgt::TextureUses::UNINITIALIZED,
                    to:   wgt::TextureUses::COLOR_TARGET,
                },
            }));
            if *depth_fresh {
                frame.encoder.transition_textures(iter::once(hal::TextureBarrier {
                    texture: &depth.texture,
                    range:   wgt::ImageSubresourceRange::default(),
                    usage:   hal::StateTransition {
                        from: wgt::TextureUses::UNINITIALIZED,
                        to:   wgt::TextureUses::DEPTH_STENCIL_WRITE,
                    },
                }));
                *depth_fresh = false;
            }

            if let Some(scene) = scene {
                scene.transition(&mut frame.encoder, wgt::TextureUses::COLOR_TARGET);
            }
            begin_pass::<A>(
                &mut frame.encoder,
                extent,
                scene.as_ref().map_or(view, |scene: &Target<A>| &scene.view),
                Some(clear),
                Some(&depth.view),
            )?;

            profile::phase("draw");
            for layer in frame.layers.iter().zip(layers.drawn()) {
                if layer.1.layer < Layer::WORLD {
                    draw_2d(&mut frame.encoder, pipelines, textures, layer);
                }
            }
            draw_3d(
                &mut frame.encoder,
                pipelines,
                textures,
                &frame.globals_3d.group,
                &frame.stream_3d,
                geometry_3d,
            );
            for layer in frame.layers.iter().zip(layers.drawn()) {
                if layer.1.layer >= Layer::WORLD && glows(bloom, layer.1.layer) {
                    draw_2d(&mut frame.encoder, pipelines, textures, layer);
                }
            }

            frame.encoder.end_render_pass();

            if let (Some(scene), Some(chain), Some(_)) = (scene.as_mut(), bloom_chain, bloom) {
                chain.record(&mut frame.encoder, scene, &frame.bloom.group)?;

                begin_pass::<A>(&mut frame.encoder, extent, &scene.view, None, Some(&depth.view))?;
                for layer in frame.layers.iter().zip(layers.drawn()) {
                    if !glows(bloom, layer.1.layer) {
                        draw_2d(&mut frame.encoder, pipelines, textures, layer);
                    }
                }
                frame.encoder.end_render_pass();
            }

            if let Some(scene) = scene {
                let window: Vec2 = Vec2::new(surface_config.extent.width as f32, surface_config.extent.height as f32);
                let whole: Viewport = Viewport {
                    position: Vec2::ZERO,
                    size:     window,
                };
                let Viewport { position, size }: Viewport =
                    resolution.map_or(whole, |resolution: InternalResolution| resolution.viewport(window));

                scene.transition(&mut frame.encoder, wgt::TextureUses::RESOURCE);
                begin_pass::<A>(&mut frame.encoder, surface_config.extent, view, Some(Color::BLACK), None)?;
                frame.encoder.set_render_pipeline(&pipelines.copy);
                frame.encoder.set_viewport(
                    &hal::Rect {
                        x: position.x,
                        y: position.y,
                        w: size.x,
                        h: size.y,
                    },
                    0.0..1.0,
                );
                frame
                    .encoder
                    .set_bind_group(&pipelines.post_layout, 0, &scene.group, &[]);
                frame.encoder.draw(0, 3, 0, 1);
                frame.encoder.end_render_pass();
            }

            frame.encoder.transition_textures(iter::once(hal::TextureBarrier {
                texture: target,
                range:   wgt::ImageSubresourceRange::default(),
                usage:   hal::StateTransition {
                    from: wgt::TextureUses::COLOR_TARGET,
                    to:   wgt::TextureUses::PRESENT,
                },
            }));

            profile::phase("submit");
            let commands: A::CommandBuffer = frame.encoder.end_encoding().map_err(gpu_err)?;
            *last_submitted += 1;
            let submitted: Result<(), hal::DeviceError> =
                queue.submit(&[&commands], &[&acquired.texture], (fence, *last_submitted));
            frame.used.push(commands);
            frame.used_views.extend(fresh_view);
            frame.fence_value = *last_submitted;
            *current = (*current + 1) % frames.len();
            submitted.map_err(gpu_err)?;
        }

        profile::phase("present");
        presenter.submit(PresentJob {
            queue:   Arc::clone(queue),
            surface: Arc::clone(surface),
            texture: acquired.texture,
        })
    }
}

impl<A: ApiExt> Backend for Gpu<A> {
    fn load_texture(&mut self, id: TextureId, bytes: &[u8], filter: TextureFilter) -> Result<(), RedixelError> {
        self.unload_texture(id);

        let rgba: image::RgbaImage = decode_rgba(bytes, self.max_texture)?;
        let (width, height): (u32, u32) = rgba.dimensions();
        let filter: ScaleFilter = match filter {
            TextureFilter::Nearest => ScaleFilter::Nearest,
            TextureFilter::Linear => ScaleFilter::Linear,
        };
        self.upload_rgba(id, width, height, &rgba, filter)
    }

    fn load_texture_rgba(&mut self, id: TextureId, width: u32, height: u32, texels: &[u8]) -> Result<(), RedixelError> {
        self.upload_rgba(id, width, height, texels, ScaleFilter::Nearest)
    }

    fn suspend(&mut self) {
        self.join_present();
        if let Some(surface) = self.surface.take() {
            // SAFETY: the queue is idle before the views are destroyed and the
            // surface unconfigured, and the present thread holds no reference.
            unsafe {
                let _ = self.queue.wait_for_idle();
                self.drop_surface_views();
                surface.unconfigure(&self.device);
            }
        }
    }

    fn resume(&mut self, window: &Arc<dyn Window>) -> Result<(), RedixelError> {
        if self.surface.is_none() {
            let surface: A::Surface = create_surface::<A>(&self.instance, window)?;
            // SAFETY: the stored configuration was resolved on this adapter; a
            // mismatch with the new surface is reported as an error.
            unsafe { surface.configure(&self.device, &self.surface_config) }.map_err(gpu_err)?;
            self.surface = Some(Arc::new(surface));
        }

        Ok(())
    }

    fn resize(&mut self, new_size: PhysicalSize<u32>) {
        if new_size.width == 0 || new_size.height == 0 {
            return;
        }

        self.surface_config.extent.width = new_size.width;
        self.surface_config.extent.height = new_size.height;
        self.reconfigure_surface();

        if self.resolution.is_none() || self.scene.is_none() {
            self.rebuild_scene();
        }
    }

    fn set_internal_resolution(&mut self, resolution: Option<InternalResolution>) -> Option<InternalResolution> {
        if self.resolution != resolution {
            self.resolution = resolution;
            self.rebuild_scene();
        }

        resolution.filter(|_: &InternalResolution| self.scene.is_some())
    }

    fn set_bloom(&mut self, bloom: Option<Bloom>) {
        let toggled: bool = self.bloom.is_some() != bloom.is_some();
        self.bloom = bloom;
        if toggled {
            self.rebuild_scene();
        }
    }

    fn surface_size(&self) -> (u32, u32) {
        (self.surface_config.extent.width, self.surface_config.extent.height)
    }

    fn adapter_info(&self) -> &wgt::AdapterInfo {
        &self.adapter_info
    }

    fn present_mode(&self) -> wgt::PresentMode {
        self.surface_config.present_mode
    }

    fn set_vsync(&mut self, on: bool) -> bool {
        let now: bool = is_vsync(self.surface_config.present_mode);
        if on == now {
            return now;
        }

        // SAFETY: the surface and the adapter come from the same instance.
        let caps: Option<hal::SurfaceCapabilities> = self
            .surface
            .as_ref()
            .and_then(|surface: &Arc<A::Surface>| unsafe { self.adapter.surface_capabilities(surface) });
        let Some(caps) = caps else { return now };

        let wanted: wgt::PresentMode = if on {
            wgt::PresentMode::AutoVsync
        } else {
            wgt::PresentMode::AutoNoVsync
        };
        let mode: wgt::PresentMode = resolve_present_mode(&caps.present_modes, wanted);
        if is_vsync(mode) != on {
            log::warn!("The surface cannot turn vsync {}.", if on { "on" } else { "off" });
            return now;
        }

        self.surface_config.present_mode = mode;
        self.surface_config.maximum_frame_latency = frame_latency(&caps, mode);
        self.reconfigure_surface();
        log::info!("Present mode {mode:?}");
        on
    }

    fn render(&mut self, input: FrameInput<'_>, time: f32) -> Result<(), RedixelError> {
        let FrameInput {
            clear,
            camera_3d,
            layers,
            geometry_3d,
        } = input;
        let drawn: Result<(), RedixelError> = self.record(clear, camera_3d, layers, geometry_3d, time);
        layers.clear();
        geometry_3d.clear();
        drawn
    }
}

impl<A: ApiExt> Drop for Gpu<A> {
    fn drop(&mut self) {
        self.join_present();

        // SAFETY: the queue is idle, so nothing destroyed here is still in
        // use, and each `ManuallyDrop` field is taken exactly once.
        unsafe {
            let _ = self.queue.wait_for_idle();

            for frame in self.frames.drain(..) {
                frame.destroy(&self.device);
            }
            ManuallyDrop::take(&mut self.textures).destroy(&self.device);
            ManuallyDrop::take(&mut self.depth).destroy(&self.device);
            self.drop_scene();
            if let Some(chain) = self.bloom_chain.take() {
                chain.destroy(&self.device);
            }
            ManuallyDrop::take(&mut self.pipelines).destroy(&self.device);
            self.device.destroy_fence(ManuallyDrop::take(&mut self.fence));
            self.drop_surface_views();

            if let Some(surface) = self.surface.take() {
                surface.unconfigure(&self.device);
            }
        }
    }
}

fn surface_error(e: hal::SurfaceError) -> RedixelError {
    match e {
        hal::SurfaceError::Lost | hal::SurfaceError::Outdated => RedixelError::SurfaceNeedsReconfiguration,
        hal::SurfaceError::Timeout | hal::SurfaceError::Occluded => RedixelError::SurfaceIgnored,
        e => gpu_err(e),
    }
}

fn surface_view(config: &hal::SurfaceConfiguration) -> hal::TextureViewDescriptor<'static> {
    hal::TextureViewDescriptor {
        label:     Some("REDIXEL_SURFACE_VIEW"),
        format:    config.format,
        dimension: wgt::TextureViewDimension::D2,
        usage:     wgt::TextureUses::COLOR_TARGET,
        range:     wgt::ImageSubresourceRange::default(),
    }
}

/// Begins a pass over `view`, `extent` in size. What `view` holds is kept, or
/// cleared to `clear`; `depth` is always cleared, and discarded at the end of
/// the pass, since nothing reads it afterwards.
///
/// # Safety
///
/// Both views are in their attachment state.
pub(super) unsafe fn begin_pass<A: hal::Api>(
    encoder: &mut A::CommandEncoder,
    extent: wgt::Extent3d,
    view: &A::TextureView,
    clear: Option<Color>,
    depth: Option<&A::TextureView>,
) -> Result<(), RedixelError> {
    let load: hal::AttachmentOps = if clear.is_some() {
        hal::AttachmentOps::LOAD_CLEAR
    } else {
        hal::AttachmentOps::LOAD
    };

    unsafe {
        encoder.begin_render_pass(&hal::RenderPassDescriptor {
            label: Some("REDIXEL_PASS"),
            extent,
            sample_count: 1,
            color_attachments: &[Some(hal::ColorAttachment {
                target:         hal::Attachment {
                    view,
                    usage: wgt::TextureUses::COLOR_TARGET,
                },
                depth_slice:    None,
                resolve_target: None,
                ops:            load | hal::AttachmentOps::STORE,
                clear_value:    clear.unwrap_or(Color::BLACK).into(),
            })],
            depth_stencil_attachment: depth.map(|view: &A::TextureView| hal::DepthStencilAttachment {
                target:      hal::Attachment {
                    view,
                    usage: wgt::TextureUses::DEPTH_STENCIL_WRITE,
                },
                depth_ops:   hal::AttachmentOps::LOAD_CLEAR | hal::AttachmentOps::STORE_DISCARD,
                stencil_ops: hal::AttachmentOps::LOAD_DONT_CARE | hal::AttachmentOps::STORE_DISCARD,
                clear_value: (1.0, 0),
            }),
            multiview_mask: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        })
    }
    .map_err(gpu_err)
}

/// Records one indexed draw per run of `geometry`, the additive ones last.
///
/// # Safety
///
/// Called inside an active render pass, after this frame's 3D upload.
unsafe fn draw_3d<A: ApiExt>(
    encoder: &mut A::CommandEncoder,
    pipelines: &Pipelines<A>,
    textures: &Textures<A>,
    globals: &A::BindGroup,
    stream: &Stream<A>,
    geometry: &Geometry,
) {
    let (Some(vertex), Some(index)): (Option<&StreamBuffer<A>>, Option<&StreamBuffer<A>>) =
        (stream.vertex.as_ref(), stream.index.as_ref())
    else {
        return;
    };
    if geometry.indices.is_empty() {
        return;
    }

    unsafe {
        encoder.set_bind_group(&pipelines.layout, 0, globals, &[]);
        encoder.set_vertex_buffer(0, hal::BufferBinding::new_unchecked(vertex.buffer(), 0, None));
        encoder.set_index_buffer(
            hal::BufferBinding::new_unchecked(index.buffer(), 0, None),
            wgt::IndexFormat::Uint32,
        );
        for blend in [Blend::Alpha, Blend::Additive] {
            encoder.set_render_pipeline(pipelines.shapes.triangles_3d.get(blend));
            for run in geometry.runs.iter().filter(|run: &&DrawRun| run.blend == blend) {
                encoder.set_bind_group(&pipelines.layout, 1, textures.group(run.texture), &[]);
                encoder.draw_indexed(run.start, run.end - run.start, 0, 0, 1);
            }
        }
    }
}

/// A layer to draw, with the slot its data was uploaded to.
type DrawnLayer<'a, A> = (&'a LayerSlot<A>, &'a LayerQueue);

/// Records a layer in submission order, switching between the instanced quad
/// pipeline and the indexed triangle pipeline at run boundaries. Both share
/// one layout, so group 0 stays bound across the switch.
///
/// # Safety
///
/// Called inside an active render pass, after this frame's 2D upload and
/// [`Batch2d::finish`].
unsafe fn draw_2d<A: ApiExt>(
    encoder: &mut A::CommandEncoder,
    pipelines: &Pipelines<A>,
    textures: &Textures<A>,
    (slot, queue): DrawnLayer<'_, A>,
) {
    let stream: &Stream<A> = &slot.stream;
    let mut bound: Option<(RunKind, Blend)> = None;

    unsafe {
        encoder.set_bind_group(&pipelines.layout, 0, &slot.globals.group, &[]);
        for run in &queue.batch.runs {
            if bound != Some((run.kind, run.blend)) {
                match (run.kind, &stream.instance, &stream.vertex, &stream.index) {
                    (RunKind::Quads, Some(instance), _, _) => {
                        encoder.set_render_pipeline(pipelines.shapes.quads.get(run.blend));
                        encoder.set_vertex_buffer(0, hal::BufferBinding::new_unchecked(instance.buffer(), 0, None));
                    }
                    (RunKind::Triangles, _, Some(vertex), Some(index)) => {
                        encoder.set_render_pipeline(pipelines.shapes.triangles_2d.get(run.blend));
                        encoder.set_vertex_buffer(0, hal::BufferBinding::new_unchecked(vertex.buffer(), 0, None));
                        encoder.set_index_buffer(
                            hal::BufferBinding::new_unchecked(index.buffer(), 0, None),
                            wgt::IndexFormat::Uint32,
                        );
                    }
                    _ => continue,
                }
                bound = Some((run.kind, run.blend));
            }

            encoder.set_bind_group(&pipelines.layout, 1, textures.group(run.texture), &[]);
            match run.kind {
                RunKind::Quads => encoder.draw(0, 4, run.start, run.end - run.start),
                RunKind::Triangles => encoder.draw_indexed(run.start, run.end - run.start, 0, 0, 1),
            }
        }
    }
}

fn create_surface<A: hal::Api>(instance: &A::Instance, window: &Arc<dyn Window>) -> Result<A::Surface, RedixelError> {
    let display: raw_window_handle::RawDisplayHandle = window.display_handle().map_err(gpu_err)?.as_raw();
    // Windows refuses `window_handle` off the event-loop thread, and the
    // renderer is built on a background one; the `Arc` keeps the window alive.
    #[cfg(target_os = "windows")]
    let handle: raw_window_handle::RawWindowHandle = {
        use winit::platform::windows::WindowExtWindows as _;
        // SAFETY: the handle is only used to create the surface, while `Gpu`
        // holds the window alive.
        unsafe { window.window_handle_any_thread() }.map_err(gpu_err)?.as_raw()
    };
    #[cfg(not(target_os = "windows"))]
    let handle: raw_window_handle::RawWindowHandle = {
        use raw_window_handle::HasWindowHandle as _;
        window.window_handle().map_err(gpu_err)?.as_raw()
    };
    // SAFETY: `Gpu` holds the window's `Arc` and drops the surface before it.
    unsafe { instance.create_surface(display, handle) }.map_err(gpu_err)
}

/// Prefers a discrete GPU among the adapters able to present to `surface`.
fn pick_adapter<A: hal::Api>(
    instance: &A::Instance,
    surface: &A::Surface,
) -> Result<(hal::ExposedAdapter<A>, hal::SurfaceCapabilities), RedixelError> {
    // SAFETY: `surface` was created from this instance.
    let mut adapters: Vec<hal::ExposedAdapter<A>> = unsafe { instance.enumerate_adapters(Some(surface)) };
    adapters.sort_by_key(|a: &hal::ExposedAdapter<A>| a.info.device_type != wgt::DeviceType::DiscreteGpu);

    adapters
        .into_iter()
        .find_map(|exposed: hal::ExposedAdapter<A>| {
            // SAFETY: `surface` was created from the instance that enumerated this adapter.
            let caps: Option<hal::SurfaceCapabilities> = unsafe { exposed.adapter.surface_capabilities(surface) };
            caps.map(|caps: hal::SurfaceCapabilities| (exposed, caps))
        })
        .ok_or_else(|| gpu_err("no adapter can present to this window"))
}

/// How many frames may queue up in `present_mode`, within what the surface takes.
fn frame_latency(caps: &hal::SurfaceCapabilities, present_mode: wgt::PresentMode) -> u32 {
    let latency: u32 = if is_vsync(present_mode) {
        VSYNC_FRAME_LATENCY
    } else {
        FRAME_LATENCY
    };
    latency.clamp(*caps.maximum_frame_latency.start(), *caps.maximum_frame_latency.end())
}

/// An sRGB format in the sRGB colour space, the present mode closest to the
/// requested one, opaque alpha when offered.
fn surface_config(
    caps: &hal::SurfaceCapabilities,
    size: PhysicalSize<u32>,
    requested: wgt::PresentMode,
) -> Result<hal::SurfaceConfiguration, RedixelError> {
    let srgb_space: Vec<wgt::TextureFormat> = caps
        .formats
        .iter()
        .filter(|f: &&wgt::SurfaceFormatCapabilities| f.color_spaces.contains(wgt::SurfaceColorSpaces::SRGB))
        .map(|f: &wgt::SurfaceFormatCapabilities| f.format)
        .collect();
    let format: wgt::TextureFormat = srgb_space
        .iter()
        .copied()
        .find(|f: &wgt::TextureFormat| *f == PREFERRED_FORMAT)
        .or_else(|| srgb_space.iter().copied().find(wgt::TextureFormat::is_srgb))
        .or_else(|| srgb_space.first().copied())
        .ok_or_else(|| gpu_err("surface offers no sRGB colour space"))?;

    let present_mode: wgt::PresentMode = resolve_present_mode(&caps.present_modes, requested);

    let composite_alpha_mode: wgt::CompositeAlphaMode =
        if caps.composite_alpha_modes.contains(&wgt::CompositeAlphaMode::Opaque) {
            wgt::CompositeAlphaMode::Opaque
        } else {
            caps.composite_alpha_modes[0]
        };

    Ok(hal::SurfaceConfiguration {
        maximum_frame_latency: frame_latency(caps, present_mode),
        present_mode,
        composite_alpha_mode,
        format,
        color_space: wgt::SurfaceColorSpace::Srgb,
        extent: wgt::Extent3d {
            width:                 size.width.max(1),
            height:                size.height.max(1),
            depth_or_array_layers: 1,
        },
        usage: wgt::TextureUses::COLOR_TARGET,
        view_formats: Vec::new(),
    })
}
