//! The bloom passes: the pipelines, and the textures they blur the scene in.

use hal::{CommandEncoder as _, Device as _};
use redixel_core::{RedixelError, ScaleFilter};
use redixel_math::Color;
use wgpu_hal as hal;
use wgpu_types as wgt;

use super::{
    api::gpu_err,
    gpu::begin_pass,
    pipelines::{PipelineSpec, Pipelines, create_pipeline, create_shader},
    target::Target,
    textures::create_texture_group,
};
use crate::{
    bloom::bloom_levels,
    shader::{BLOOM_SHADER_SRC, GLOW_BLEND},
};

/// The blurred copies of one scene, and the passes that make them.
pub(super) struct BloomChain<A: hal::Api> {
    shader: A::ShaderModule,
    layout: A::PipelineLayout,
    bright: A::RenderPipeline,
    down:   A::RenderPipeline,
    up:     A::RenderPipeline,
    glow:   A::RenderPipeline,
    format: wgt::TextureFormat,
    source: Option<A::BindGroup>,
    levels: Vec<Target<A>>,
}

impl<A: hal::Api> BloomChain<A> {
    /// Builds the passes that bloom scenes of `format`.
    /// [`retarget`](Self::retarget) gives them one.
    ///
    /// shortcut: an error partway leaks what was built before it. It only
    /// happens when the device is out of memory or lost.
    pub(super) fn new(
        device: &A::Device,
        pipelines: &Pipelines<A>,
        format: wgt::TextureFormat,
    ) -> Result<Self, RedixelError> {
        let shader: A::ShaderModule = create_shader::<A>(device, BLOOM_SHADER_SRC, "REDIXEL_BLOOM_SHADER")?;

        // SAFETY: each object is built only from objects created on `device`.
        unsafe {
            let layout: A::PipelineLayout = device
                .create_pipeline_layout(&hal::PipelineLayoutDescriptor {
                    label:              Some("REDIXEL_BLOOM_PIPELINE_LAYOUT"),
                    flags:              hal::PipelineLayoutFlags::empty(),
                    bind_group_layouts: &[Some(&pipelines.texture_layout), Some(&pipelines.params_layout)],
                    immediate_size:     0,
                })
                .map_err(gpu_err)?;

            let pipeline = |entry: &str, blend: Option<wgt::BlendState>| -> Result<A::RenderPipeline, RedixelError> {
                let spec: PipelineSpec<'_, A> = PipelineSpec {
                    shader: &shader,
                    vertex_entry: "vs_screen",
                    fragment_entry: entry,
                    vertex_buffers: &[],
                    topology: wgt::PrimitiveTopology::TriangleList,
                    format,
                    blend,
                    depth: None,
                };
                create_pipeline::<A>(device, &layout, &spec)
            };

            Ok(Self {
                bright: pipeline("fs_bright", None)?,
                down: pipeline("fs_down", None)?,
                up: pipeline("fs_up", Some(GLOW_BLEND))?,
                glow: pipeline("fs_glow", Some(GLOW_BLEND))?,
                format,
                source: None,
                levels: Vec::new(),
                layout,
                shader,
            })
        }
    }

    /// Points the passes at `scene`.
    ///
    /// # Safety
    ///
    /// No pending submission uses the previous scene.
    pub(super) unsafe fn retarget(
        &mut self,
        device: &A::Device,
        pipelines: &Pipelines<A>,
        scene: &Target<A>,
    ) -> Result<(), RedixelError> {
        let linear: &A::Sampler = pipelines.sampler(ScaleFilter::Linear);

        unsafe {
            self.release(device);

            for (width, height) in bloom_levels(scene.extent.width, scene.extent.height) {
                let extent: wgt::Extent3d = wgt::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                };
                self.levels
                    .push(Target::new(device, extent, self.format, &pipelines.texture_layout, linear)?);
            }

            self.source = Some(create_texture_group::<A>(
                device,
                "REDIXEL_BLOOM_SOURCE",
                &pipelines.texture_layout,
                &scene.view,
                linear,
            )?);
        }

        Ok(())
    }

    /// Lets go of the scene, keeping the passes for the next one.
    ///
    /// # Safety
    ///
    /// No pending submission uses the scene.
    pub(super) unsafe fn release(&mut self, device: &A::Device) {
        unsafe {
            for level in self.levels.drain(..) {
                level.destroy(device);
            }
            if let Some(source) = self.source.take() {
                device.destroy_bind_group(source);
            }
        }
    }

    /// How many levels the scene is blurred over.
    pub(super) fn level_count(&self) -> usize {
        self.levels.len()
    }

    /// Adds the glow of `scene`, the one this was pointed at, to it. `params` is
    /// the group holding this frame's [`BloomParams`](crate::bloom::BloomParams).
    ///
    /// # Safety
    ///
    /// Called between render passes, with `scene` drawn.
    pub(super) unsafe fn record(
        &mut self,
        encoder: &mut A::CommandEncoder,
        scene: &mut Target<A>,
        params: &A::BindGroup,
    ) -> Result<(), RedixelError> {
        let Self {
            layout,
            bright,
            down,
            up,
            glow,
            source,
            levels,
            ..
        } = self;

        let Some(source) = source else {
            return Ok(());
        };

        unsafe {
            for index in 0..levels.len() {
                let (above, rest): (&mut [Target<A>], &mut [Target<A>]) = levels.split_at_mut(index);
                let level: &mut Target<A> = &mut rest[0];
                let (pipeline, from): (&A::RenderPipeline, &A::BindGroup) = match above.last_mut() {
                    Some(above) => {
                        above.transition(encoder, wgt::TextureUses::RESOURCE);
                        (down, &above.group)
                    }
                    None => {
                        scene.transition(encoder, wgt::TextureUses::RESOURCE);
                        (bright, source)
                    }
                };
                level.transition(encoder, wgt::TextureUses::COLOR_TARGET);
                fill::<A>(encoder, layout, level, pipeline, [from, params], Some(Color::BLACK))?;
            }

            for index in (1..levels.len()).rev() {
                let (above, rest): (&mut [Target<A>], &mut [Target<A>]) = levels.split_at_mut(index);
                let (level, below): (&mut Target<A>, &mut Target<A>) = (&mut above[index - 1], &mut rest[0]);
                below.transition(encoder, wgt::TextureUses::RESOURCE);
                level.transition(encoder, wgt::TextureUses::COLOR_TARGET);
                fill::<A>(encoder, layout, level, up, [&below.group, params], None)?;
            }

            let first: &mut Target<A> = &mut levels[0];
            first.transition(encoder, wgt::TextureUses::RESOURCE);
            scene.transition(encoder, wgt::TextureUses::COLOR_TARGET);
            fill::<A>(encoder, layout, scene, glow, [&first.group, params], None)
        }
    }

    /// # Safety
    ///
    /// No pending submission uses any of this.
    pub(super) unsafe fn destroy(mut self, device: &A::Device) {
        unsafe {
            self.release(device);
            for pipeline in [self.bright, self.down, self.up, self.glow] {
                device.destroy_render_pipeline(pipeline);
            }
            device.destroy_pipeline_layout(self.layout);
            device.destroy_shader_module(self.shader);
        }
    }
}

/// Records a full-screen pass of `pipeline` into `target`, over what it holds
/// or over `clear`.
///
/// # Safety
///
/// Called between render passes, with `target` ready to be drawn into and what
/// `groups` expose ready to be sampled.
unsafe fn fill<A: hal::Api>(
    encoder: &mut A::CommandEncoder,
    layout: &A::PipelineLayout,
    target: &Target<A>,
    pipeline: &A::RenderPipeline,
    groups: [&A::BindGroup; 2],
    clear: Option<Color>,
) -> Result<(), RedixelError> {
    unsafe {
        begin_pass::<A>(encoder, target.extent, &target.view, clear, None)?;
        encoder.set_render_pipeline(pipeline);
        encoder.set_bind_group(layout, 0, groups[0], &[]);
        encoder.set_bind_group(layout, 1, groups[1], &[]);
        encoder.draw(0, 3, 0, 1);
        encoder.end_render_pass();
    }

    Ok(())
}
