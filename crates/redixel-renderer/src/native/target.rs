//! Textures the renderer draws into and then samples.

use std::iter;

use hal::{CommandEncoder as _, Device as _};
use redixel_core::RedixelError;
use wgpu_hal as hal;
use wgpu_types as wgt;

use super::{api::gpu_err, textures::create_texture_group};

/// A texture drawn into by one pass and sampled by a later one through `group`.
pub(super) struct Target<A: hal::Api> {
    texture:           A::Texture,
    pub(super) view:   A::TextureView,
    pub(super) group:  A::BindGroup,
    pub(super) extent: wgt::Extent3d,
    usage:             wgt::TextureUses,
}

impl<A: hal::Api> Target<A> {
    /// `layout` is the texture bind group layout, and `sampler` what `group`
    /// samples the target through.
    pub(super) fn new(
        device: &A::Device,
        extent: wgt::Extent3d,
        format: wgt::TextureFormat,
        layout: &A::BindGroupLayout,
        sampler: &A::Sampler,
    ) -> Result<Self, RedixelError> {
        let usage: wgt::TextureUses = wgt::TextureUses::COLOR_TARGET | wgt::TextureUses::RESOURCE;

        // SAFETY: plain allocation; the view and the group are created against
        // the texture just before them, and nothing has used what an error
        // destroys.
        unsafe {
            let texture: A::Texture = device
                .create_texture(&hal::TextureDescriptor {
                    label: Some("REDIXEL_TARGET"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgt::TextureDimension::D2,
                    format,
                    usage,
                    memory_flags: hal::MemoryFlags::empty(),
                    view_formats: Vec::new(),
                })
                .map_err(gpu_err)?;

            let view: A::TextureView = match device.create_texture_view(
                &texture,
                &hal::TextureViewDescriptor {
                    label: Some("REDIXEL_TARGET_VIEW"),
                    format,
                    dimension: wgt::TextureViewDimension::D2,
                    usage,
                    range: wgt::ImageSubresourceRange::default(),
                },
            ) {
                Ok(view) => view,
                Err(e) => {
                    device.destroy_texture(texture);
                    return Err(gpu_err(e));
                }
            };

            match create_texture_group::<A>(device, "REDIXEL_TARGET_GROUP", layout, &view, sampler) {
                Ok(group) => Ok(Self {
                    texture,
                    view,
                    group,
                    extent,
                    usage: wgt::TextureUses::UNINITIALIZED,
                }),
                Err(e) => {
                    device.destroy_texture_view(view);
                    device.destroy_texture(texture);
                    Err(e)
                }
            }
        }
    }

    /// Records the barrier before the target is used as `to`:
    /// `COLOR_TARGET` to draw into it, `RESOURCE` to sample it. None is needed
    /// when that is what it was last used as, since draws are ordered already.
    ///
    /// # Safety
    ///
    /// Called between render passes, and the recording is submitted in order
    /// with every other use of the target.
    pub(super) unsafe fn transition(&mut self, encoder: &mut A::CommandEncoder, to: wgt::TextureUses) {
        if self.usage == to {
            return;
        }

        unsafe {
            encoder.transition_textures(iter::once(hal::TextureBarrier {
                texture: &self.texture,
                range:   wgt::ImageSubresourceRange::default(),
                usage:   hal::StateTransition { from: self.usage, to },
            }));
        }
        self.usage = to;
    }

    /// # Safety
    ///
    /// No pending submission uses the target.
    pub(super) unsafe fn destroy(self, device: &A::Device) {
        unsafe {
            device.destroy_bind_group(self.group);
            device.destroy_texture_view(self.view);
            device.destroy_texture(self.texture);
        }
    }
}
