/// How a texture is sampled when it is drawn at a different size.
///
/// [`Nearest`](Self::Nearest) preserves hard pixel-art edges, while
/// [`Linear`](Self::Linear) blends neighbouring texels for smooth artwork.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum TextureFilter {
    #[default]
    Nearest,
    Linear,
}

/// An opaque handle to a texture the engine has been asked to load.
///
/// Issued the moment a game calls `load_texture`, before any decoding or GPU
/// upload: the renderer sits behind the runtime's frame loop and a headless
/// server has no GPU at all. Drawing with a handle whose texture failed to
/// decode is not an error; it renders as the missing-texture checkerboard.
///
/// Only meaningful to the engine instance that issued it — never serialise one
/// or send it over the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(u32);

impl TextureId {
    pub const fn new(index: u32) -> Self {
        Self(index)
    }

    pub const fn index(self) -> u32 {
        self.0
    }
}

/// A rectangle of a texture, in whole pixels of the texture from its top-left
/// corner: where one image of an atlas or a spritesheet lies, so that many
/// images can share one file and be drawn in one batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureRegion {
    pub x:      u32,
    pub y:      u32,
    pub width:  u32,
    pub height: u32,
}

impl TextureRegion {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self { x, y, width, height }
    }

    /// The frames of a sheet laid out as a grid of `columns` × `rows` cells the
    /// size of `first`, the top-left one, row by row: the order an animation's
    /// frames are usually drawn in.
    pub fn grid(first: TextureRegion, columns: u32, rows: u32) -> Vec<TextureRegion> {
        (0..rows)
            .flat_map(|row: u32| (0..columns).map(move |column: u32| (column, row)))
            .map(|(column, row): (u32, u32)| TextureRegion {
                x: first.x + column * first.width,
                y: first.y + row * first.height,
                ..first
            })
            .collect()
    }

    /// The corners of the region as UV coordinates, top-left then
    /// bottom-right, in a texture of `width` × `height` pixels.
    pub fn uv(self, width: u32, height: u32) -> ([f32; 2], [f32; 2]) {
        let (w, h): (f64, f64) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let at = |x: u32, y: u32| -> [f32; 2] { [(f64::from(x) / w) as f32, (f64::from(y) / h) as f32] };
        (at(self.x, self.y), at(self.x + self.width, self.y + self.height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_region_maps_to_the_uv_of_its_corners() {
        let region: TextureRegion = TextureRegion::new(16, 8, 16, 24);
        assert_eq!(region.uv(64, 32), ([0.25, 0.25], [0.5, 1.0]));
        assert_eq!(TextureRegion::new(0, 0, 7, 3).uv(7, 3), ([0.0, 0.0], [1.0, 1.0]));
    }

    #[test]
    fn a_texture_of_no_size_does_not_divide_by_zero() {
        let (low, high): ([f32; 2], [f32; 2]) = TextureRegion::new(0, 0, 1, 1).uv(0, 0);
        assert!(low.iter().chain(&high).all(|v: &f32| v.is_finite()));
    }

    #[test]
    fn a_grid_goes_row_by_row_from_its_first_cell() {
        let frames: Vec<TextureRegion> = TextureRegion::grid(TextureRegion::new(4, 2, 10, 20), 3, 2);
        let corners: Vec<(u32, u32)> = frames.iter().map(|r: &TextureRegion| (r.x, r.y)).collect();
        assert_eq!(corners, vec![(4, 2), (14, 2), (24, 2), (4, 22), (14, 22), (24, 22)]);
        assert!(frames.iter().all(|r: &TextureRegion| (r.width, r.height) == (10, 20)));
        assert!(TextureRegion::grid(TextureRegion::new(0, 0, 8, 8), 0, 4).is_empty());
    }
}
