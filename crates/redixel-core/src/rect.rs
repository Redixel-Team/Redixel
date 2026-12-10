use redixel_math::{Color, Vec2};

/// One rectangle for [`GameContext::draw_rects`](crate::GameContext::draw_rects)
/// and [`GameContext::draw_sprites`](crate::GameContext::draw_sprites).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Top-left corner in surface pixels (y-down).
    pub position: Vec2,
    /// Width × height in pixels.
    pub size:     Vec2,
    /// A rectangle's fill colour, or a sprite's tint.
    pub color:    Color,
}

impl Rect {
    pub const fn new(position: Vec2, size: Vec2, color: Color) -> Self {
        Self { position, size, color }
    }
}
