use std::sync::Arc;

use redixel_core::{
    Blend, Bloom, Camera3d, InternalResolution, Layer, RedixelError, ScaleFilter, TextureFilter, TextureId, Viewport,
};
use redixel_math::{Color, Vec2, Vec3};
use redixel_profile as profile;
use wgpu::{
    AdapterInfo, CommandEncoder, CommandEncoderDescriptor,
    CurrentSurfaceTexture::{Lost, Occluded, Outdated, Suboptimal, Success, Timeout, Validation},
    LoadOp, Operations, PresentMode, RenderPass, RenderPassColorAttachment, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, StoreOp, Surface, SurfaceTexture, TextureFormat, TextureView, TextureViewDescriptor,
};
use winit::{
    dpi::PhysicalSize,
    window::{self, Window},
};

use super::{
    batch::{Batch2dBuffers, MeshBatch},
    bloom::BloomChain,
    device::GpuDevice,
    pipeline::{ShapePipeline, UniformBlock},
    post::{PostPipelines, Target, begin_post_pass},
    texture::TextureRegistry,
};
use crate::{
    bloom::glows,
    config::{RendererConfig, is_vsync, uniforms_2d, uniforms_3d},
    layers::Layers,
    shader::GlobalUniforms,
};

/// Commands collected during `on_render`, submitted to the GPU in one pass.
pub struct DrawQueue {
    pub clear:    Color,
    pub layers:   Layers,
    pub batch_3d: MeshBatch,
}

/// What the GPU holds for one 2D layer.
struct LayerSlot {
    globals: UniformBlock,
    buffers: Batch2dBuffers,
}

/// High-level renderer. Owns the GPU device, the 2D and 3D pipelines, and their batches.
///
/// Interaction model:
/// 1. The `draw_*` methods (or `draw_queue_mut()`) fill `layers` and `batch_3d`
/// 2. `render()` flushes the depth-tested 3D batch between the 2D layers below and above it, and presents
pub struct Renderer {
    device:        GpuDevice,
    pipeline:      ShapePipeline,
    textures:      TextureRegistry,
    queue:         DrawQueue,
    post:          PostPipelines,
    resolution:    Option<InternalResolution>,
    bloom:         Option<Bloom>,
    scene:         Option<Target>,
    bloom_chain:   Option<BloomChain>,
    shapes_format: TextureFormat,
    layers:        Vec<LayerSlot>,
    camera_3d:     Camera3d,
}

impl Renderer {
    /// The registry is built before the pipelines because it owns the layout
    /// of bind group 1, which those pipelines declare.
    pub async fn new(window: Arc<dyn Window>, config: RendererConfig) -> Result<Self, RedixelError> {
        let device: GpuDevice = GpuDevice::new(window, &config).await?;

        let textures: TextureRegistry = TextureRegistry::new(&device.device, &device.queue);
        let pipeline: ShapePipeline = ShapePipeline::new(&device.device, device.config.format, textures.layout());
        let shapes_format: TextureFormat = device.config.format;
        let post: PostPipelines = PostPipelines::new(&device.device, device.config.format, textures.layout());

        Ok(Self {
            device,
            pipeline,
            post,
            resolution: None,
            bloom: None,
            scene: None,
            bloom_chain: None,
            shapes_format,
            textures,
            queue: DrawQueue {
                clear:    Color::rgb(0.1, 0.2, 0.3),
                layers:   Layers::default(),
                batch_3d: MeshBatch::new(),
            },
            layers: Vec::new(),
            camera_3d: Camera3d::default(),
        })
    }

    /// Decodes `bytes` and uploads the image into the slot named by `id`.
    ///
    /// The runtime issued `id` to game code before this ran, so a failure has
    /// to leave the handle usable: the slot stays empty and draws against it
    /// render the checkerboard.
    pub fn load_texture(&mut self, id: TextureId, bytes: &[u8]) -> Result<(), RedixelError> {
        self.load_texture_filtered(id, bytes, TextureFilter::Nearest)
    }

    /// Decodes `bytes` and uploads the image with an explicit sampling mode.
    pub fn load_texture_filtered(
        &mut self,
        id: TextureId,
        bytes: &[u8],
        filter: TextureFilter,
    ) -> Result<(), RedixelError> {
        self.textures
            .upload_filtered(&self.device.device, &self.device.queue, id, bytes, filter)
    }

    /// Uploads tightly packed sRGB RGBA8 `texels` into the slot named by `id`,
    /// replacing what it held.
    pub fn load_texture_rgba(
        &mut self,
        id: TextureId,
        width: u32,
        height: u32,
        texels: &[u8],
    ) -> Result<(), RedixelError> {
        self.textures
            .upload_rgba(&self.device.device, &self.device.queue, id, width, height, texels)
    }

    /// Drops the presentation surface to yield GPU resources back to the OS.
    ///
    /// Essential for mobile platforms (like Android) where the OS invalidates the
    /// native window when the app is minimized or the screen turns off.
    /// Failing to drop the surface will result in a panic during the next render.
    pub fn suspend(&mut self) {
        self.device.suspend();
    }

    /// Reconstructs the presentation surface using a valid window handle.
    ///
    /// Call this when the OS resumes the application and provides a new native window,
    /// ensuring the renderer is re-linked to the screen and can draw safely again.
    pub fn resume(&mut self, window: &Arc<dyn window::Window>) -> Result<(), RedixelError> {
        self.device.resume(window)
    }

    /// Resizes the swap chain. Call whenever the window surface changes. A
    /// scene at an internal resolution stays as it is.
    pub fn resize(&mut self, new_size: PhysicalSize<u32>) {
        self.device.resize(new_size);
        if self.resolution.is_none() || self.scene.is_none() {
            self.rebuild_scene();
        }
    }

    /// Renders at `resolution`, scaled to the window, until changed again, and
    /// returns the one in effect: `None` if the device cannot hold it.
    pub fn set_internal_resolution(&mut self, resolution: Option<InternalResolution>) -> Option<InternalResolution> {
        if self.resolution != resolution {
            self.resolution = resolution;
            self.rebuild_scene();
        }

        resolution.filter(|_: &InternalResolution| self.scene.is_some())
    }

    /// Makes the brightest parts of the image glow, until changed again.
    pub fn set_bloom(&mut self, bloom: Option<Bloom>) {
        let toggled: bool = self.bloom.is_some() != bloom.is_some();
        self.bloom = bloom;
        if toggled {
            self.rebuild_scene();
        }
    }

    /// Rebuilds what frames are drawn into, after a change of resolution, of
    /// window size, or of whether there is bloom.
    fn rebuild_scene(&mut self) {
        let size: (u32, u32) = self
            .resolution
            .map_or(self.surface_size(), |r: InternalResolution| (r.width, r.height));
        let max: u32 = self.device.device.limits().max_texture_dimension_2d;
        let fits: bool = size.0 <= max && size.1 <= max;
        let wanted: bool = self.resolution.is_some() || self.bloom.is_some();
        if wanted && !fits {
            log::error!("Cannot render off-screen, so drawing straight to the window: the GPU's size limit is {max}");
        }

        let format: TextureFormat = match self.bloom {
            Some(_) if fits => self.device.hdr_format,
            _ => self.device.config.format,
        };
        let filter: ScaleFilter = self
            .resolution
            .map_or(ScaleFilter::Nearest, |r: InternalResolution| r.filter);
        self.scene = (wanted && fits).then(|| {
            Target::new(
                &self.device.device,
                size,
                format,
                self.textures.layout(),
                self.post.sampler(filter),
            )
        });

        if let (Some(scene), Some(_)) = (&self.scene, self.bloom) {
            let chain: &mut BloomChain = self
                .bloom_chain
                .get_or_insert_with(|| BloomChain::new(&self.device.device, self.textures.layout(), format));
            chain.retarget(&self.device.device, self.textures.layout(), &self.post, scene, size);
        }

        if self.shapes_format != format {
            self.pipeline = ShapePipeline::new(&self.device.device, format, self.textures.layout());
            self.layers.clear();
            self.shapes_format = format;
        }

        let (width, height): (u32, u32) = self.render_size();
        self.device.resize_depth(width, height);
    }

    /// The size everything is drawn at: the scene's, when there is one.
    fn render_size(&self) -> (u32, u32) {
        match (&self.scene, self.resolution) {
            (Some(_), Some(resolution)) => (resolution.width, resolution.height),
            _ => self.surface_size(),
        }
    }

    /// Returns the current surface size in pixels.
    pub fn surface_size(&self) -> (u32, u32) {
        (self.device.config.width, self.device.config.height)
    }

    /// Describes the GPU backing this renderer.
    pub fn adapter_info(&self) -> &AdapterInfo {
        &self.device.adapter_info
    }

    /// The present mode the surface is configured with, which differs from the
    /// requested one when the surface does not support it.
    pub fn present_mode(&self) -> PresentMode {
        self.device.config.present_mode
    }

    /// Whether frames wait for the screen's refresh.
    pub fn vsync(&self) -> bool {
        is_vsync(self.device.config.present_mode)
    }

    /// Does nothing: a browser shows every page's frames at the screen's refresh.
    /// Returns whether frames wait for it.
    pub fn set_vsync(&mut self, _on: bool) -> bool {
        self.vsync()
    }

    /// Returns a mutable reference to the draw queue, for callers driving the
    /// renderer directly. Games never see it: their draw calls reach it as
    /// `DrawCommand`s dispatched by the runtime.
    pub fn draw_queue_mut(&mut self) -> &mut DrawQueue {
        &mut self.queue
    }

    /// Sets the clear colour for the next frame.
    pub fn set_clear_color(&mut self, color: Color) {
        self.queue.clear = color;
    }

    /// Sets where the 3D scene is seen from, until changed again.
    pub fn set_camera_3d(&mut self, camera: Camera3d) {
        self.camera_3d = camera;
    }

    /// Queues a filled rectangle.
    pub fn draw_rect(&mut self, position: Vec2, size: Vec2, color: Color) {
        self.queue.layers.batch().push_rect(position, size, color);
    }

    /// Queues a textured rectangle.
    pub fn draw_sprite(&mut self, position: Vec2, size: Vec2, texture: TextureId, tint: Color) {
        self.queue.layers.batch().push_sprite(position, size, texture, tint);
    }

    /// Queues a filled triangle.
    pub fn draw_triangle(&mut self, p1: Vec2, p2: Vec2, p3: Vec2, color: Color) {
        self.queue.layers.batch().push_triangle(p1, p2, p3, color);
    }

    /// Takes over everything queued in `layers`, cameras included, without
    /// copying it. It replaces whatever 2D was queued here.
    pub fn take_layers(&mut self, layers: &mut Layers) {
        self.queue.layers.clear();
        layers.hand_over(&mut self.queue.layers);
    }

    /// Sets how what is queued next blends: 2D until the next
    /// [`render`](Self::render), 3D until changed again.
    pub fn set_blend(&mut self, blend: Blend) {
        self.queue.layers.set_blend(blend);
        self.queue.batch_3d.set_blend(blend);
    }

    /// Queues a filled triangle in the 3D world.
    pub fn draw_triangle_3d(&mut self, p1: Vec3, p2: Vec3, p3: Vec3, color: Color) {
        self.queue.batch_3d.draw_triangle_3d(p1, p2, p3, color);
    }

    /// Queues a textured triangle in the 3D world.
    pub fn draw_triangle_3d_textured(&mut self, points: [Vec3; 3], uvs: [Vec2; 3], texture: TextureId, tint: Color) {
        self.queue
            .batch_3d
            .draw_triangle_3d_textured(points, uvs, texture, tint);
    }

    /// Uploads this frame's [`GlobalUniforms`] for the 3D scene and for each 2D
    /// layer drawn, adding slots for layers the renderer has none for yet.
    ///
    /// Private because [`render`](Self::render) always calls it with that
    /// frame's time: an upload from anywhere else would be overwritten before
    /// it could reach a draw call.
    fn update_uniforms(&mut self, time: f32) {
        let (w, h): (u32, u32) = self.render_size();
        let globals_3d: GlobalUniforms = uniforms_3d(w, h, time, self.camera_3d);
        self.pipeline.globals_3d.update(&self.device.queue, &globals_3d);

        for (index, queue) in self.queue.layers.drawn().enumerate() {
            if index == self.layers.len() {
                self.layers.push(LayerSlot {
                    globals: UniformBlock::new(
                        &self.device.device,
                        &self.pipeline.bind_group_layout,
                        "REDIXEL_GLOBALS_BUFFER_2D",
                        "REDIXEL_GLOBALS_BIND_GROUP_2D",
                    ),
                    buffers: Batch2dBuffers::new(),
                });
            }

            let globals_2d: GlobalUniforms = uniforms_2d(w, h, time, queue.camera);
            self.layers[index].globals.update(&self.device.queue, &globals_2d);
        }
    }

    /// Flushes all queued draw calls and presents the frame.
    ///
    /// 1. Uploads the frame's global uniforms
    /// 2. Begins the render pass (clear colour + depth)
    /// 3. Flushes the layers below zero, the 3D batch, then the other layers
    /// 4. Adds the glow and the layers drawn over it, when there is bloom
    /// 5. Copies the result to the window, when rendering off-screen
    /// 6. Submits commands and presents
    ///
    /// The uniform upload is driven from here rather than left to the caller so
    /// no frame can be presented against a stale surface size. The queues are
    /// emptied whether or not the frame reached the screen.
    pub fn render(&mut self, time: f32) -> Result<(), RedixelError> {
        let drawn: Result<(), RedixelError> = self.draw(time);
        self.queue.layers.clear();
        self.queue.batch_3d.clear();
        drawn
    }

    fn draw(&mut self, time: f32) -> Result<(), RedixelError> {
        if self.device.surface.is_none() {
            return Ok(());
        }

        profile::phase("uniforms");
        self.queue.layers.finish();
        self.update_uniforms(time);

        profile::phase("acquire");
        let Some(surface) = &self.device.surface else {
            return Ok(());
        };
        let output: SurfaceTexture = Self::get_surface_texture(surface)?;

        profile::phase("encode");
        let view: TextureView = output.texture.create_view(&TextureViewDescriptor::default());

        let mut encoder: CommandEncoder = self.device.device.create_command_encoder(&CommandEncoderDescriptor {
            label: Some("REDIXEL_ENCODER"),
        });

        let bloom: Option<Bloom> = self.bloom.filter(|_: &Bloom| self.scene.is_some());

        {
            let clear: wgpu::Color = self.queue.clear.into();

            let mut pass: RenderPass<'_> = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("REDIXEL_RENDER_PASS"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view:           self.scene.as_ref().map_or(&view, |scene: &Target| &scene.view),
                    depth_slice:    None,
                    resolve_target: None,
                    ops:            Operations {
                        load:  LoadOp::Clear(clear),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view:        &self.device.depth_view,
                    depth_ops:   Some(Operations {
                        load:  LoadOp::Clear(1.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
                ..Default::default()
            });

            for (slot, queue) in self.layers.iter_mut().zip(self.queue.layers.drawn()) {
                if queue.layer < Layer::WORLD {
                    pass.set_bind_group(0, &slot.globals.bind_group, &[]);
                    slot.buffers.flush(
                        &self.device.device,
                        &self.device.queue,
                        &mut pass,
                        &self.pipeline,
                        &self.textures,
                        &queue.batch,
                    );
                }
            }

            pass.set_bind_group(0, &self.pipeline.globals_3d.bind_group, &[]);
            self.queue.batch_3d.flush(
                &self.device.device,
                &self.device.queue,
                &mut pass,
                &self.pipeline,
                &self.textures,
            );

            for (slot, queue) in self.layers.iter_mut().zip(self.queue.layers.drawn()) {
                if queue.layer >= Layer::WORLD && glows(bloom, queue.layer) {
                    pass.set_bind_group(0, &slot.globals.bind_group, &[]);
                    slot.buffers.flush(
                        &self.device.device,
                        &self.device.queue,
                        &mut pass,
                        &self.pipeline,
                        &self.textures,
                        &queue.batch,
                    );
                }
            }
        }

        if let (Some(scene), Some(chain), Some(params)) = (&self.scene, &self.bloom_chain, bloom) {
            chain.record(&self.device.queue, &mut encoder, &scene.view, params);

            let mut pass: RenderPass<'_> = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("REDIXEL_OVERLAY_PASS"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view:           &scene.view,
                    depth_slice:    None,
                    resolve_target: None,
                    ops:            Operations {
                        load:  LoadOp::Load,
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view:        &self.device.depth_view,
                    depth_ops:   Some(Operations {
                        load:  LoadOp::Clear(1.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });

            for (slot, queue) in self.layers.iter_mut().zip(self.queue.layers.drawn()) {
                if !glows(bloom, queue.layer) {
                    pass.set_bind_group(0, &slot.globals.bind_group, &[]);
                    slot.buffers.flush(
                        &self.device.device,
                        &self.device.queue,
                        &mut pass,
                        &self.pipeline,
                        &self.textures,
                        &queue.batch,
                    );
                }
            }
        }

        if let Some(scene) = &self.scene {
            let (width, height): (u32, u32) = self.surface_size();
            let window: Vec2 = Vec2::new(width as f32, height as f32);
            let whole: Viewport = Viewport {
                position: Vec2::ZERO,
                size:     window,
            };
            let Viewport { position, size }: Viewport = self
                .resolution
                .map_or(whole, |resolution: InternalResolution| resolution.viewport(window));

            let mut pass: RenderPass<'_> = begin_post_pass(&mut encoder, &view, LoadOp::Clear(wgpu::Color::BLACK));
            pass.set_pipeline(&self.post.copy);
            pass.set_viewport(position.x, position.y, size.x, size.y, 0.0, 1.0);
            pass.set_bind_group(0, &scene.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }

        profile::phase("submit");
        self.device.queue.submit(std::iter::once(encoder.finish()));

        profile::phase("present");
        self.device.queue.present(output);

        Ok(())
    }

    fn get_surface_texture(surface: &Surface) -> Result<SurfaceTexture, RedixelError> {
        match surface.get_current_texture() {
            Success(texture) | Suboptimal(texture) => Ok(texture),
            Outdated | Lost => Err(RedixelError::SurfaceNeedsReconfiguration),
            Timeout | Occluded => Err(RedixelError::SurfaceIgnored),
            Validation => Err(RedixelError::SurfaceValidation),
        }
    }
}
