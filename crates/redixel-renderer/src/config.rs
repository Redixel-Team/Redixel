//! Renderer settings and the per-frame camera state derived from them,
//! independent of any GPU API.

use redixel_core::{Camera2d, Camera3d, InternalResolution};
use redixel_math::{Mat4, Vec2};
use wgpu_types::{Backends, PresentMode};

use crate::shader::GlobalUniforms;

/// All renderer settings resolved from `config.json` by `redixel-runtime`
/// and injected at construction time. The renderer never touches the config system.
///
/// - `present_spin`: whether the frame thread busy-waits, for at most a couple
///   of milliseconds, for the previous frame's present instead of sleeping.
///   Spinning saves the wake-up latency at the cost of a busy core while
///   waiting, so it is on by default on desktop and off on mobile. Only the
///   `hal` renderer presents on its own thread, so only it reads this.
/// - `internal_resolution`: the resolution the game starts rendering at, or
///   `None` for the window's own.
#[derive(Debug, Clone)]
pub struct RendererConfig {
    pub backends:            Backends,
    pub present_mode:        PresentMode,
    pub present_spin:        bool,
    pub internal_resolution: Option<InternalResolution>,
}

/// [`RendererConfig::present_spin`] unless configured.
pub const DEFAULT_PRESENT_SPIN: bool = !cfg!(any(target_os = "android", target_os = "ios"));

impl Default for RendererConfig {
    fn default() -> Self {
        Self {
            backends:            Backends::all(),
            present_mode:        PresentMode::AutoVsync,
            present_spin:        DEFAULT_PRESENT_SPIN,
            internal_resolution: None,
        }
    }
}

/// Builds the uniform block of a 2D layer seen through `camera`, on a `w`×`h`
/// surface at `time`.
pub(crate) fn uniforms_2d(w: u32, h: u32, time: f32, camera: Option<Camera2d>) -> GlobalUniforms {
    let surface: Vec2 = Vec2::new(w as f32, h as f32);
    let view: Mat4 = camera.map_or(Mat4::IDENTITY, |camera: Camera2d| camera.view(surface));
    let projection: Mat4 = Mat4::orthographic(0.0, surface.x, surface.y, 0.0, -1.0, 1.0);

    uniforms(surface, time, view, projection)
}

/// Builds the uniform block of the 3D scene seen through `camera`, on a `w`×`h`
/// surface at `time`.
pub(crate) fn uniforms_3d(w: u32, h: u32, time: f32, camera: Camera3d) -> GlobalUniforms {
    let surface: Vec2 = Vec2::new(w as f32, h as f32);

    uniforms(surface, time, camera.view(), camera.projection_matrix(surface.x / surface.y))
}

/// The matrices are rebuilt from the surface size every frame, which is what
/// keeps geometry proportional across a resize without the resize path having
/// to re-upload anything. `resolution` carries those same dimensions to the
/// shader, where the projection is no help.
///
/// `time` is seconds since startup, narrowed to `f32` — WGSL uniforms have no
/// `f64`. Its resolution decays to about a millisecond after a couple of hours
/// of uptime; an effect needing better than that wants the time reduced modulo
/// a multiple of `TAU` by whoever renders, not a wider type.
fn uniforms(surface: Vec2, time: f32, view: Mat4, projection: Mat4) -> GlobalUniforms {
    GlobalUniforms {
        view: view.cols,
        projection: projection.cols,
        resolution: surface.to_array(),
        time,
        _padding: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_cameras_2d_is_pixels_and_3d_is_view_space() {
        let flat: GlobalUniforms = uniforms_2d(800, 600, 0.0, None);
        let deep: GlobalUniforms = uniforms_3d(800, 600, 0.0, Camera3d::default());

        assert_eq!(flat.view, Mat4::IDENTITY.cols);
        assert_eq!(flat.projection, Mat4::orthographic(0.0, 800.0, 600.0, 0.0, -1.0, 1.0).cols);
        assert_eq!(deep.view, Mat4::IDENTITY.cols);
        assert_eq!(
            deep.projection,
            Mat4::perspective(60.0_f32.to_radians(), 800.0 / 600.0, 0.1, 100.0).cols
        );
    }
}
