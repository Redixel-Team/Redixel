//! The bloom passes: the pipelines, and the textures they blur the scene in.

use redixel_core::{Bloom, ScaleFilter};
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor, BindGroupLayoutEntry,
    BindingResource, BindingType, BlendState, Buffer, BufferBindingType, BufferDescriptor, BufferUsages, Color,
    CommandEncoder, Device, LoadOp, PipelineLayout, PipelineLayoutDescriptor, Queue, RenderPass, RenderPipeline,
    ShaderModule, ShaderModuleDescriptor, ShaderSource, ShaderStages, TextureFormat, TextureView,
};

use super::post::{PostPipelines, Target, begin_post_pass, create_post_pipeline, create_texture_group};
use crate::{
    bloom::{BloomParams, bloom_levels},
    shader::{BLOOM_SHADER_SRC, GLOW_BLEND},
};

/// The blurred copies of one scene, and the passes that make them.
pub(crate) struct BloomChain {
    params:       Buffer,
    params_group: BindGroup,
    format:       TextureFormat,
    bright:       RenderPipeline,
    down:         RenderPipeline,
    up:           RenderPipeline,
    glow:         RenderPipeline,
    source:       Option<BindGroup>,
    levels:       Vec<Target>,
}

impl BloomChain {
    /// Builds the passes that bloom scenes of `format`.
    /// [`retarget`](Self::retarget) gives them one.
    pub(crate) fn new(device: &Device, texture_layout: &BindGroupLayout, format: TextureFormat) -> Self {
        let size: u64 = std::mem::size_of::<BloomParams>() as u64;
        let shader: ShaderModule = device.create_shader_module(ShaderModuleDescriptor {
            label:  Some("REDIXEL_BLOOM_SHADER"),
            source: ShaderSource::Wgsl(BLOOM_SHADER_SRC.into()),
        });

        let params_layout: BindGroupLayout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label:   Some("REDIXEL_BLOOM_PARAMS_LAYOUT"),
            entries: &[BindGroupLayoutEntry {
                binding:    0,
                visibility: ShaderStages::FRAGMENT,
                ty:         BindingType::Buffer {
                    ty:                 BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size:   std::num::NonZeroU64::new(size),
                },
                count:      None,
            }],
        });
        let params: Buffer = device.create_buffer(&BufferDescriptor {
            label: Some("REDIXEL_BLOOM_PARAMS"),
            size,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let params_group: BindGroup = device.create_bind_group(&BindGroupDescriptor {
            label:   Some("REDIXEL_BLOOM_PARAMS_GROUP"),
            layout:  &params_layout,
            entries: &[BindGroupEntry {
                binding:  0,
                resource: BindingResource::Buffer(params.as_entire_buffer_binding()),
            }],
        });

        let layout: PipelineLayout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("REDIXEL_BLOOM_PIPELINE_LAYOUT"),
            bind_group_layouts: &[Some(texture_layout), Some(&params_layout)],
            ..Default::default()
        });
        let pipeline = |entry: &str, blend: Option<BlendState>| -> RenderPipeline {
            create_post_pipeline(device, &layout, &shader, entry, format, blend)
        };

        Self {
            params,
            params_group,
            format,
            bright: pipeline("fs_bright", None),
            down: pipeline("fs_down", None),
            up: pipeline("fs_up", Some(GLOW_BLEND)),
            glow: pipeline("fs_glow", Some(GLOW_BLEND)),
            source: None,
            levels: Vec::new(),
        }
    }

    /// Points the passes at `scene`, `width`×`height` in size.
    pub(crate) fn retarget(
        &mut self,
        device: &Device,
        texture_layout: &BindGroupLayout,
        post: &PostPipelines,
        scene: &Target,
        (width, height): (u32, u32),
    ) {
        self.source = Some(create_texture_group(
            device,
            texture_layout,
            &scene.view,
            post.sampler(ScaleFilter::Linear),
        ));
        self.levels = bloom_levels(width, height)
            .into_iter()
            .map(|size: (u32, u32)| {
                Target::new(device, size, self.format, texture_layout, post.sampler(ScaleFilter::Linear))
            })
            .collect();
    }

    /// Adds the glow of the scene to it, through its `view`.
    pub(crate) fn record(&self, queue: &Queue, encoder: &mut CommandEncoder, scene: &TextureView, bloom: Bloom) {
        let Some(source) = &self.source else {
            return;
        };
        let params: BloomParams = BloomParams::new(bloom, self.levels.len());
        queue.write_buffer(&self.params, 0, bytemuck::bytes_of(&params));

        let mut fill = |view: &TextureView, pipeline: &RenderPipeline, from: &BindGroup, load: LoadOp<Color>| {
            let mut pass: RenderPass<'_> = begin_post_pass(encoder, view, load);
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, from, &[]);
            pass.set_bind_group(1, &self.params_group, &[]);
            pass.draw(0..3, 0..1);
        };

        let mut from: &BindGroup = source;
        let mut pipeline: &RenderPipeline = &self.bright;
        for level in &self.levels {
            fill(&level.view, pipeline, from, LoadOp::Clear(Color::BLACK));
            from = &level.bind_group;
            pipeline = &self.down;
        }

        for pair in self.levels.windows(2).rev() {
            fill(&pair[0].view, &self.up, &pair[1].bind_group, LoadOp::Load);
        }

        if let Some(first) = self.levels.first() {
            fill(scene, &self.glow, &first.bind_group, LoadOp::Load);
        }
    }
}
