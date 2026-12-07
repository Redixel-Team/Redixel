//! What both backends agree on about bloom: its parameters and levels.

use redixel_core::{Bloom, Layer};

/// Mirrors `bloom.wgsl`'s `BloomParams`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct BloomParams {
    threshold: f32,
    intensity: f32,
    _padding:  [f32; 2],
}

impl BloomParams {
    /// The parameters of `bloom` blurred over `levels` levels. The first level
    /// ends up with the sum of them all, so the intensity is shared out.
    pub(crate) fn new(bloom: Bloom, levels: usize) -> Self {
        Self {
            threshold: bloom.threshold.max(0.0),
            intensity: bloom.intensity.max(0.0) / levels.max(1) as f32,
            _padding:  [0.0; 2],
        }
    }
}

/// The sizes of the levels blurring a `width`×`height` scene, largest first.
///
/// A taller scene gets more of them, so the glow reaches as far across the
/// screen whatever the resolution.
pub(crate) fn bloom_levels(width: u32, height: u32) -> Vec<(u32, u32)> {
    let count: u32 = width.min(height).max(1).ilog2().saturating_sub(4).clamp(1, 8);

    (1..=count)
        .map(|level: u32| ((width >> level).max(1), (height >> level).max(1)))
        .collect()
}

/// Whether `layer` glows under `bloom`.
pub(crate) fn glows(bloom: Option<Bloom>, layer: Layer) -> bool {
    bloom.is_none_or(|bloom: Bloom| layer < bloom.below.max(Layer::WORLD))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_halve_and_follow_the_resolution() {
        assert_eq!(
            bloom_levels(1280, 720),
            vec![(640, 360), (320, 180), (160, 90), (80, 45), (40, 22)]
        );
        assert_eq!(bloom_levels(320, 180).len(), 3);
        assert_eq!(bloom_levels(3840, 2160).len(), 7);
        assert_eq!(bloom_levels(1, 1), vec![(1, 1)]);
    }

    #[test]
    fn the_interface_never_glows_by_default() {
        let bloom: Option<Bloom> = Some(Bloom::default());
        assert!(glows(bloom, Layer(-5)) && glows(bloom, Layer::WORLD) && glows(bloom, Layer(999)));
        assert!(!glows(bloom, Layer::UI) && !glows(bloom, Layer(1001)));
        assert!(glows(None, Layer::UI));
    }

    #[test]
    fn layers_behind_the_3d_scene_always_glow() {
        let bloom: Option<Bloom> = Some(Bloom {
            below: Layer(-10),
            ..Bloom::default()
        });
        assert!(glows(bloom, Layer(-1)) && !glows(bloom, Layer::WORLD));
    }
}
