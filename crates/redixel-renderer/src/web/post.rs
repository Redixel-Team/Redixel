//! Textures the renderer draws into and then samples, and the full-screen
//! passes that sample them.

use redixel_core::ScaleFilter;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindingResource, BlendState, Color,
    ColorTargetState, ColorWrites, CommandEncoder, Device, Extent3d, FilterMode, FragmentState, LoadOp,
    MultisampleState, Operations, PipelineLayout, PipelineLayoutDescriptor, PrimitiveState, RenderPass,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipeline, RenderPipelineDescriptor, Sampler,
    SamplerDescriptor, ShaderModule, ShaderModuleDescriptor, ShaderSource, StoreOp, Texture, TextureDescriptor,
    TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor, VertexState,
};

use crate::shader::POST_SHADER_SRC;

/// A texture drawn into by one pass and sampled by a later one through
/// `bind_group`.
pub(crate) struct Target {
    pub(crate) view:       TextureView,
    pub(crate) bind_group: BindGroup,
}

impl Target {
    pub(crate) fn new(
        device: &Device,
        (width, height): (u32, u32),
        format: TextureFormat,
        layout: &BindGroupLayout,
        sampler: &Sampler,
    ) -> Self {
        let texture: Texture = device.create_texture(&TextureDescriptor {
            label: Some("REDIXEL_TARGET"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view: TextureView = texture.create_view(&TextureViewDescriptor::default());

        let bind_group: BindGroup = create_texture_group(device, layout, &view, sampler);

        Self { view, bind_group }
    }
}

/// Builds the bind group exposing `view`, read through `sampler`.
pub(crate) fn create_texture_group(
    device: &Device,
    layout: &BindGroupLayout,
    view: &TextureView,
    sampler: &Sampler,
) -> BindGroup {
    device.create_bind_group(&BindGroupDescriptor {
        label: Some("REDIXEL_TARGET_BIND_GROUP"),
        layout,
        entries: &[
            BindGroupEntry {
                binding:  0,
                resource: BindingResource::TextureView(view),
            },
            BindGroupEntry {
                binding:  1,
                resource: BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// Builds the pipeline of a full-screen pass that runs `entry` into a target of
/// `format`.
pub(crate) fn create_post_pipeline(
    device: &Device,
    layout: &PipelineLayout,
    shader: &ShaderModule,
    entry: &str,
    format: TextureFormat,
    blend: Option<BlendState>,
) -> RenderPipeline {
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label:          Some("REDIXEL_POST_PIPELINE"),
        layout:         Some(layout),
        vertex:         VertexState {
            module:              shader,
            entry_point:         Some("vs_screen"),
            buffers:             &[],
            compilation_options: Default::default(),
        },
        fragment:       Some(FragmentState {
            module:              shader,
            entry_point:         Some(entry),
            targets:             &[Some(ColorTargetState {
                format,
                blend,
                write_mask: ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive:      PrimitiveState::default(),
        depth_stencil:  None,
        multisample:    MultisampleState::default(),
        multiview_mask: None,
        cache:          None,
    })
}

/// The pipelines of the full-screen passes, and the samplers they read
/// [`Target`]s through.
pub(crate) struct PostPipelines {
    pub(crate) copy: RenderPipeline,
    nearest:         Sampler,
    linear:          Sampler,
}

impl PostPipelines {
    pub(crate) fn new(device: &Device, surface_format: TextureFormat, texture_layout: &BindGroupLayout) -> Self {
        let shader: ShaderModule = device.create_shader_module(ShaderModuleDescriptor {
            label:  Some("REDIXEL_POST_SHADER"),
            source: ShaderSource::Wgsl(POST_SHADER_SRC.into()),
        });

        let layout: PipelineLayout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("REDIXEL_POST_PIPELINE_LAYOUT"),
            bind_group_layouts: &[Some(texture_layout)],
            ..Default::default()
        });

        let copy: RenderPipeline = create_post_pipeline(device, &layout, &shader, "fs_copy", surface_format, None);

        let sampler = |filter: FilterMode| -> Sampler {
            device.create_sampler(&SamplerDescriptor {
                label: Some("REDIXEL_POST_SAMPLER"),
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };

        Self {
            copy,
            nearest: sampler(FilterMode::Nearest),
            linear: sampler(FilterMode::Linear),
        }
    }

    pub(crate) fn sampler(&self, filter: ScaleFilter) -> &Sampler {
        match filter {
            ScaleFilter::Nearest => &self.nearest,
            ScaleFilter::Linear => &self.linear,
        }
    }
}

/// Begins a pass over the whole of `view`, with no depth attachment.
pub(crate) fn begin_post_pass<'a>(
    encoder: &'a mut CommandEncoder,
    view: &TextureView,
    load: LoadOp<Color>,
) -> RenderPass<'a> {
    encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("REDIXEL_POST_PASS"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load,
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    })
}
