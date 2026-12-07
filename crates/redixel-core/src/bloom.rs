use crate::layer::Layer;

/// Light spilling out of the brightest parts of the image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bloom {
    /// How bright a colour must be to glow, where 1 is the brightest a single
    /// draw can be. Overlapping [`Blend::Additive`](crate::Blend::Additive)
    /// draws go beyond it, so a threshold of 1 makes only those glow.
    pub threshold: f32,
    /// How strong the glow is. Zero shows none.
    pub intensity: f32,
    /// The first layer left out. The 3D scene and the layers below this one
    /// glow; it and those above are drawn over the glow, untouched. Never lower
    /// than [`Layer::WORLD`].
    pub below:     Layer,
}

impl Default for Bloom {
    /// Glow on everything but the interface.
    fn default() -> Self {
        Self {
            threshold: 0.8,
            intensity: 1.0,
            below:     Layer::UI,
        }
    }
}
