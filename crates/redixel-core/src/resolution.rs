use redixel_math::Vec2;

/// How an [`InternalResolution`] grows to fill the window. The proportions are
/// kept either way, and what is left of the window is black.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScaleMode {
    /// As large as fits.
    #[default]
    Fit,
    /// The largest whole multiple that fits, so every pixel of the game covers
    /// the same number of the window's. Falls back to [`Fit`](Self::Fit) in a
    /// window smaller than the resolution itself.
    Integer,
}

/// How the pixels of an [`InternalResolution`] blend when scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScaleFilter {
    /// Hard-edged, for pixel art.
    #[default]
    Nearest,
    /// Smooth, for high-resolution art.
    Linear,
}

/// A fixed resolution the game renders at, scaled to the window afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InternalResolution {
    pub width:  u32,
    pub height: u32,
    pub mode:   ScaleMode,
    pub filter: ScaleFilter,
}

impl InternalResolution {
    /// `width`×`height`, scaled to fit with hard-edged pixels.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            mode: ScaleMode::Fit,
            filter: ScaleFilter::Nearest,
        }
    }

    /// Where the game appears in a `window`-sized window.
    pub fn viewport(self, window: Vec2) -> Viewport {
        let size: Vec2 = Vec2::new(self.width as f32, self.height as f32);
        let fit: f32 = (window.x / size.x).min(window.y / size.y);
        let scale: f32 = match self.mode {
            ScaleMode::Integer if fit >= 1.0 => fit.floor(),
            _ => fit,
        };

        let scaled: Vec2 = size * scale;
        let shown: Vec2 = Vec2::new(scaled.x.round().max(1.0), scaled.y.round().max(1.0));
        let margin: Vec2 = (window - shown) / 2.0;

        Viewport {
            position: Vec2::new(margin.x.floor().max(0.0), margin.y.floor().max(0.0)),
            size:     shown,
        }
    }

    /// The pixel of the game under a pixel of a `window`-sized window. Outside
    /// the game's own bounds when over the black bars.
    pub fn window_to_game(self, pixel: Vec2, window: Vec2) -> Vec2 {
        let viewport: Viewport = self.viewport(window);
        let offset: Vec2 = pixel - viewport.position;

        Vec2::new(
            offset.x * self.width as f32 / viewport.size.x,
            offset.y * self.height as f32 / viewport.size.y,
        )
    }
}

/// A rectangle of the window, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub position: Vec2,
    pub size:     Vec2,
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: InternalResolution = InternalResolution::new(320, 180);
    const INTEGER: InternalResolution = InternalResolution {
        mode: ScaleMode::Integer,
        ..GAME
    };

    fn viewport(game: InternalResolution, width: f32, height: f32) -> (f32, f32, f32, f32) {
        let Viewport { position, size }: Viewport = game.viewport(Vec2::new(width, height));
        (position.x, position.y, size.x, size.y)
    }

    #[test]
    fn a_window_of_the_same_shape_is_filled() {
        assert_eq!(viewport(GAME, 1280.0, 720.0), (0.0, 0.0, 1280.0, 720.0));
    }

    #[test]
    fn other_shapes_are_letterboxed() {
        assert_eq!(viewport(GAME, 1280.0, 1000.0), (0.0, 140.0, 1280.0, 720.0));
        assert_eq!(viewport(GAME, 2000.0, 720.0), (360.0, 0.0, 1280.0, 720.0));
    }

    #[test]
    fn integer_scaling_only_uses_whole_multiples() {
        assert_eq!(viewport(INTEGER, 1279.0, 719.0), (159.0, 89.0, 960.0, 540.0));
        assert_eq!(viewport(INTEGER, 160.0, 90.0), (0.0, 0.0, 160.0, 90.0));
    }

    #[test]
    fn the_viewport_never_leaves_the_window() {
        for width in (1..2000).step_by(37) {
            for height in (1..1500).step_by(41) {
                for game in [GAME, INTEGER, InternalResolution::new(7, 901)] {
                    let (x, y, w, h): (f32, f32, f32, f32) = viewport(game, width as f32, height as f32);
                    assert!(x >= 0.0 && y >= 0.0 && x + w <= width as f32 && y + h <= height as f32);
                }
            }
        }
    }

    #[test]
    fn window_pixels_map_to_game_pixels() {
        let window: Vec2 = Vec2::new(1280.0, 1000.0);
        assert_eq!(GAME.window_to_game(Vec2::new(640.0, 500.0), window), Vec2::new(160.0, 90.0));
        assert_eq!(GAME.window_to_game(Vec2::new(0.0, 140.0), window), Vec2::ZERO);
        assert!(GAME.window_to_game(Vec2::ZERO, window).y < 0.0);
    }
}
