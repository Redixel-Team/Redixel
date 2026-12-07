//! The long-lived pipeline state: shaders, bind group layouts, the
//! pipelines and the samplers every texture is read through.

use std::borrow::Cow;

use hal::Device as _;
use redixel_core::{Blend, RedixelError, ScaleFilter};
use wgpu_hal as hal;
use wgpu_types as wgt;

use super::api::gpu_err;
use crate::{
    bloom::BloomParams,
    quad::QuadInstance,
    shader::{
        ByBlend, GlobalUniforms, POST_SHADER_SRC, QUAD_SHADER_SRC, SHAPE_SHADER_SRC, Vertex, blend_state, depth_2d,
        depth_3d_for,
    },
};

/// The pipelines that draw what the game queues, into a target of one format.
pub(super) struct Shapes<A: hal::Api> {
    pub(super) triangles_2d: ByBlend<A::RenderPipeline>,
    pub(super) triangles_3d: ByBlend<A::RenderPipeline>,
    pub(super) quads:        ByBlend<A::RenderPipeline>,
}

impl<A: hal::Api> Shapes<A> {
    /// # Safety
    ///
    /// The shaders and `layout` were created on `device`.
    unsafe fn new(
        device: &A::Device,
        shape_shader: &A::ShaderModule,
        quad_shader: &A::ShaderModule,
        layout: &A::PipelineLayout,
        format: wgt::TextureFormat,
    ) -> Result<Self, RedixelError> {
        let vertices: [Option<hal::VertexBufferLayout<'_>>; 1] = [Some(hal::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode:    wgt::VertexStepMode::Vertex,
            attributes:   &Vertex::ATTRIBUTES,
        })];
        let instances: [Option<hal::VertexBufferLayout<'_>>; 1] = [Some(hal::VertexBufferLayout {
            array_stride: size_of::<QuadInstance>() as u64,
            step_mode:    wgt::VertexStepMode::Instance,
            attributes:   &QuadInstance::ATTRIBUTES,
        })];

        let triangles = |blend: Blend, depth: wgt::DepthStencilState| -> Result<A::RenderPipeline, RedixelError> {
            let spec: PipelineSpec<'_, A> = PipelineSpec {
                shader: shape_shader,
                vertex_entry: "vs_main",
                fragment_entry: "fs_main",
                vertex_buffers: &vertices,
                topology: wgt::PrimitiveTopology::TriangleList,
                format,
                blend: Some(blend_state(blend)),
                depth: Some(depth),
            };
            unsafe { create_pipeline::<A>(device, layout, &spec) }
        };
        let quads = |blend: Blend| -> Result<A::RenderPipeline, RedixelError> {
            let spec: PipelineSpec<'_, A> = PipelineSpec {
                shader: quad_shader,
                vertex_entry: "vs_quad",
                fragment_entry: "fs_main",
                vertex_buffers: &instances,
                topology: wgt::PrimitiveTopology::TriangleStrip,
                format,
                blend: Some(blend_state(blend)),
                depth: Some(depth_2d()),
            };
            unsafe { create_pipeline::<A>(device, layout, &spec) }
        };

        Ok(Self {
            triangles_2d: ByBlend {
                alpha:    triangles(Blend::Alpha, depth_2d())?,
                additive: triangles(Blend::Additive, depth_2d())?,
            },
            triangles_3d: ByBlend {
                alpha:    triangles(Blend::Alpha, depth_3d_for(Blend::Alpha))?,
                additive: triangles(Blend::Additive, depth_3d_for(Blend::Additive))?,
            },
            quads:        ByBlend {
                alpha:    quads(Blend::Alpha)?,
                additive: quads(Blend::Additive)?,
            },
        })
    }

    /// # Safety
    ///
    /// No pending submission uses these pipelines.
    unsafe fn destroy(self, device: &A::Device) {
        for ByBlend { alpha, additive } in [self.triangles_2d, self.triangles_3d, self.quads] {
            unsafe {
                device.destroy_render_pipeline(alpha);
                device.destroy_render_pipeline(additive);
            }
        }
    }
}

pub(super) struct Pipelines<A: hal::Api> {
    shape_shader:              A::ShaderModule,
    quad_shader:               A::ShaderModule,
    post_shader:               A::ShaderModule,
    pub(super) globals_layout: A::BindGroupLayout,
    pub(super) texture_layout: A::BindGroupLayout,
    pub(super) params_layout:  A::BindGroupLayout,
    pub(super) layout:         A::PipelineLayout,
    pub(super) post_layout:    A::PipelineLayout,
    pub(super) shapes:         Shapes<A>,
    shapes_format:             wgt::TextureFormat,
    pub(super) copy:           A::RenderPipeline,
    pub(super) sampler:        A::Sampler,
    linear_sampler:            A::Sampler,
}

impl<A: hal::Api> Pipelines<A> {
    /// Builds everything against a colour target of `surface_format`.
    ///
    /// The main sampler is `Nearest` so pixel art stays crisp at any scale, and
    /// `ClampToEdge` so a UV of exactly 1.0 does not wrap to the opposite edge.
    pub(super) fn new(device: &A::Device, surface_format: wgt::TextureFormat) -> Result<Self, RedixelError> {
        let shape_shader: A::ShaderModule = create_shader::<A>(device, SHAPE_SHADER_SRC, "REDIXEL_SHAPE_SHADER")?;
        let quad_shader: A::ShaderModule = create_shader::<A>(device, QUAD_SHADER_SRC, "REDIXEL_QUAD_SHADER")?;
        let post_shader: A::ShaderModule = create_shader::<A>(device, POST_SHADER_SRC, "REDIXEL_POST_SHADER")?;

        // SAFETY: every descriptor is fully initialised, and each object is
        // built only from objects created on `device` just before it.
        unsafe {
            let globals_layout: A::BindGroupLayout = device
                .create_bind_group_layout(&hal::BindGroupLayoutDescriptor {
                    label:   Some("REDIXEL_GLOBALS_LAYOUT"),
                    flags:   hal::BindGroupLayoutFlags::empty(),
                    entries: &[wgt::BindGroupLayoutEntry {
                        binding:    0,
                        visibility: wgt::ShaderStages::VERTEX,
                        ty:         wgt::BindingType::Buffer {
                            ty:                 wgt::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size:   wgt::BufferSize::new(size_of::<GlobalUniforms>() as u64),
                        },
                        count:      None,
                    }],
                })
                .map_err(gpu_err)?;

            let texture_layout: A::BindGroupLayout = device
                .create_bind_group_layout(&hal::BindGroupLayoutDescriptor {
                    label:   Some("REDIXEL_TEXTURE_LAYOUT"),
                    flags:   hal::BindGroupLayoutFlags::empty(),
                    entries: &[
                        wgt::BindGroupLayoutEntry {
                            binding:    0,
                            visibility: wgt::ShaderStages::FRAGMENT,
                            ty:         wgt::BindingType::Texture {
                                sample_type:    wgt::TextureSampleType::Float { filterable: true },
                                view_dimension: wgt::TextureViewDimension::D2,
                                multisampled:   false,
                            },
                            count:      None,
                        },
                        wgt::BindGroupLayoutEntry {
                            binding:    1,
                            visibility: wgt::ShaderStages::FRAGMENT,
                            ty:         wgt::BindingType::Sampler(wgt::SamplerBindingType::Filtering),
                            count:      None,
                        },
                    ],
                })
                .map_err(gpu_err)?;

            let params_layout: A::BindGroupLayout = device
                .create_bind_group_layout(&hal::BindGroupLayoutDescriptor {
                    label:   Some("REDIXEL_BLOOM_PARAMS_LAYOUT"),
                    flags:   hal::BindGroupLayoutFlags::empty(),
                    entries: &[wgt::BindGroupLayoutEntry {
                        binding:    0,
                        visibility: wgt::ShaderStages::FRAGMENT,
                        ty:         wgt::BindingType::Buffer {
                            ty:                 wgt::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size:   wgt::BufferSize::new(size_of::<BloomParams>() as u64),
                        },
                        count:      None,
                    }],
                })
                .map_err(gpu_err)?;

            let layout: A::PipelineLayout = device
                .create_pipeline_layout(&hal::PipelineLayoutDescriptor {
                    label:              Some("REDIXEL_PIPELINE_LAYOUT"),
                    flags:              hal::PipelineLayoutFlags::empty(),
                    bind_group_layouts: &[Some(&globals_layout), Some(&texture_layout)],
                    immediate_size:     0,
                })
                .map_err(gpu_err)?;

            let post_layout: A::PipelineLayout = device
                .create_pipeline_layout(&hal::PipelineLayoutDescriptor {
                    label:              Some("REDIXEL_POST_PIPELINE_LAYOUT"),
                    flags:              hal::PipelineLayoutFlags::empty(),
                    bind_group_layouts: &[Some(&texture_layout)],
                    immediate_size:     0,
                })
                .map_err(gpu_err)?;

            let shapes: Shapes<A> = Shapes::new(device, &shape_shader, &quad_shader, &layout, surface_format)?;
            let copy: A::RenderPipeline = create_pipeline::<A>(
                device,
                &post_layout,
                &PipelineSpec {
                    shader:         &post_shader,
                    vertex_entry:   "vs_screen",
                    fragment_entry: "fs_copy",
                    vertex_buffers: &[],
                    topology:       wgt::PrimitiveTopology::TriangleList,
                    format:         surface_format,
                    blend:          None,
                    depth:          None,
                },
            )?;

            let sampler: A::Sampler = create_sampler::<A>(device, wgt::FilterMode::Nearest)?;
            let linear_sampler: A::Sampler = create_sampler::<A>(device, wgt::FilterMode::Linear)?;

            Ok(Self {
                shape_shader,
                quad_shader,
                post_shader,
                globals_layout,
                texture_layout,
                params_layout,
                layout,
                post_layout,
                shapes,
                shapes_format: surface_format,
                copy,
                sampler,
                linear_sampler,
            })
        }
    }

    /// Makes the shape pipelines draw into targets of `format`.
    ///
    /// # Safety
    ///
    /// No pending submission uses them.
    pub(super) unsafe fn set_shapes_format(
        &mut self,
        device: &A::Device,
        format: wgt::TextureFormat,
    ) -> Result<(), RedixelError> {
        if self.shapes_format != format {
            unsafe {
                let shapes: Shapes<A> =
                    Shapes::new(device, &self.shape_shader, &self.quad_shader, &self.layout, format)?;
                std::mem::replace(&mut self.shapes, shapes).destroy(device);
            }
            self.shapes_format = format;
        }

        Ok(())
    }

    /// The sampler that reads a texture with `filter`.
    pub(super) fn sampler(&self, filter: ScaleFilter) -> &A::Sampler {
        match filter {
            ScaleFilter::Nearest => &self.sampler,
            ScaleFilter::Linear => &self.linear_sampler,
        }
    }

    /// # Safety
    ///
    /// No pending submission uses these pipelines, and every bind group built
    /// against these layouts is already destroyed.
    pub(super) unsafe fn destroy(self, device: &A::Device) {
        unsafe {
            device.destroy_sampler(self.sampler);
            device.destroy_sampler(self.linear_sampler);
            device.destroy_render_pipeline(self.copy);
            self.shapes.destroy(device);
            device.destroy_pipeline_layout(self.layout);
            device.destroy_pipeline_layout(self.post_layout);
            device.destroy_bind_group_layout(self.texture_layout);
            device.destroy_bind_group_layout(self.globals_layout);
            device.destroy_bind_group_layout(self.params_layout);
            device.destroy_shader_module(self.shape_shader);
            device.destroy_shader_module(self.quad_shader);
            device.destroy_shader_module(self.post_shader);
        }
    }
}

/// Parses and validates `source` with naga and builds a shader module from it.
pub(super) fn create_shader<A: hal::Api>(
    device: &A::Device,
    source: &str,
    label: &str,
) -> Result<A::ShaderModule, RedixelError> {
    let module: naga::Module = naga::front::wgsl::parse_str(source)
        .map_err(|e: naga::front::wgsl::ParseError| gpu_err(e.emit_to_string(source)))?;
    let info: naga::valid::ModuleInfo =
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .map_err(|e: naga::WithSpan<naga::valid::ValidationError>| gpu_err(e.emit_to_string(source)))?;

    // SAFETY: the module was validated by naga just above.
    unsafe {
        device.create_shader_module(
            &hal::ShaderModuleDescriptor {
                label:          Some(label),
                runtime_checks: wgt::ShaderRuntimeChecks::checked(),
            },
            hal::ShaderInput::Naga(hal::NagaShader {
                module: Cow::Owned(module),
                info,
                debug_source: None,
            }),
        )
    }
    .map_err(|e: hal::ShaderError| gpu_err(format!("{label}: {e}")))
}

fn create_sampler<A: hal::Api>(device: &A::Device, filter: wgt::FilterMode) -> Result<A::Sampler, RedixelError> {
    // SAFETY: the descriptor is fully initialised.
    unsafe {
        device.create_sampler(&hal::SamplerDescriptor {
            label:            Some("REDIXEL_SAMPLER"),
            address_modes:    [wgt::AddressMode::ClampToEdge; 3],
            mag_filter:       filter,
            min_filter:       filter,
            mipmap_filter:    wgt::MipmapFilterMode::Nearest,
            lod_clamp:        0.0..32.0,
            compare:          None,
            anisotropy_clamp: 1,
            border_color:     None,
        })
    }
    .map_err(gpu_err)
}

/// What sets one pipeline apart from the others. `format` is that of the
/// colour target.
pub(super) struct PipelineSpec<'a, A: hal::Api> {
    pub(super) shader:         &'a A::ShaderModule,
    pub(super) vertex_entry:   &'a str,
    pub(super) fragment_entry: &'a str,
    pub(super) vertex_buffers: &'a [Option<hal::VertexBufferLayout<'a>>],
    pub(super) topology:       wgt::PrimitiveTopology,
    pub(super) format:         wgt::TextureFormat,
    pub(super) blend:          Option<wgt::BlendState>,
    pub(super) depth:          Option<wgt::DepthStencilState>,
}

/// # Safety
///
/// The shader and `layout` were created on `device`.
pub(super) unsafe fn create_pipeline<A: hal::Api>(
    device: &A::Device,
    layout: &A::PipelineLayout,
    spec: &PipelineSpec<'_, A>,
) -> Result<A::RenderPipeline, RedixelError> {
    let constants: naga::back::PipelineConstants = naga::back::PipelineConstants::default();

    unsafe {
        device.create_render_pipeline(&hal::RenderPipelineDescriptor {
            label: Some("REDIXEL_PIPELINE"),
            layout,
            vertex_processor: hal::VertexProcessor::Standard {
                vertex_buffers: spec.vertex_buffers,
                vertex_stage:   hal::ProgrammableStage {
                    module: spec.shader,
                    entry_point: spec.vertex_entry,
                    constants: &constants,
                    zero_initialize_workgroup_memory: true,
                },
            },
            primitive: wgt::PrimitiveState {
                topology: spec.topology,
                front_face: wgt::FrontFace::Ccw,
                polygon_mode: wgt::PolygonMode::Fill,
                ..Default::default()
            },
            depth_stencil: spec.depth.clone(),
            multisample: wgt::MultisampleState::default(),
            fragment_stage: Some(hal::ProgrammableStage {
                module: spec.shader,
                entry_point: spec.fragment_entry,
                constants: &constants,
                zero_initialize_workgroup_memory: true,
            }),
            color_targets: &[Some(wgt::ColorTargetState {
                format:     spec.format,
                blend:      spec.blend,
                write_mask: wgt::ColorWrites::ALL,
            })],
            multiview_mask: None,
            cache: None,
        })
    }
    .map_err(gpu_err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader::BLOOM_SHADER_SRC;

    fn validates(source: &str) {
        let module: naga::Module = naga::front::wgsl::parse_str(source).expect("WGSL parses");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .expect("WGSL validates");
    }

    #[test]
    fn shaders_validate() {
        validates(SHAPE_SHADER_SRC);
        validates(QUAD_SHADER_SRC);
        validates(POST_SHADER_SRC);
        validates(BLOOM_SHADER_SRC);
    }
}
