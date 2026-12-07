use std::f32::consts::TAU;

use redixel::prelude::{Blend, Camera2d, Color, GameContext, InternalResolution, Layer, ScaleMode, Vec2};

use crate::{
    arena,
    art::Sprite,
    common::{ARENA_SIZE, PIXEL, RESOLUTION, VIEW_SIZE, from_angle},
    font::Style,
    game::Action,
};

/// How far ahead of the ship the camera looks when the cursor is at the edge
/// of the view, as a fraction of the cursor's distance from the middle.
const LOOK_AHEAD: f32 = 0.2;

/// How quickly the camera catches up with the ship.
const FOLLOW_SPEED: f32 = 8.0;

/// How far inside the edge of the screen its markers sit.
const MARKER_MARGIN: f32 = 28.0;

/// The size of the surface in pixels.
pub fn surface_size(ctx: &dyn GameContext<Action>) -> Vec2 {
    Vec2::new(ctx.surface_width() as f32, ctx.surface_height() as f32)
}

/// How many times over [`RESOLUTION`] fits `size`, in whole pixels.
fn whole_scale(size: Vec2) -> f32 {
    (size.x / RESOLUTION.0 as f32).min(size.y / RESOLUTION.1 as f32).floor()
}

/// The resolution to draw at in a `window`-sized window: the largest whole
/// scale that fits [`RESOLUTION`], so that every pixel of the game is the same
/// size, with more of the map showing where there is room to spare. A window
/// too small for that gets the bare resolution, squeezed.
pub fn resolution_for(window: Vec2) -> InternalResolution {
    let scale: f32 = whole_scale(window);
    if scale < 2.0 {
        return InternalResolution::new(RESOLUTION.0, RESOLUTION.1);
    }

    let even = |length: f32| -> u32 { (length / scale) as u32 / 2 * 2 };
    InternalResolution {
        mode: ScaleMode::Integer,
        ..InternalResolution::new(even(window.x), even(window.y))
    }
}

/// How many of the surface's pixels an arena unit covers, always a whole number
/// for each of the game's.
fn fit_zoom(surface: Vec2) -> f32 {
    whole_scale(surface).max(1.0) / PIXEL
}

/// How much of the map a `surface`-sized surface shows.
pub fn visible_size(surface: Vec2) -> Vec2 {
    surface / fit_zoom(surface)
}

/// The fixed camera menus and the HUD are drawn through, [`VIEW_SIZE`] big.
pub fn ui_camera(surface: Vec2) -> Camera2d {
    Camera2d {
        zoom: fit_zoom(surface),
        ..Camera2d::new(VIEW_SIZE / 2.0)
    }
}

/// The part of the interface's space the window shows: at least [`VIEW_SIZE`],
/// and more when there is room to spare.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub min: Vec2,
    pub max: Vec2,
}

impl Bounds {
    /// The bounds seen through [`ui_camera`].
    pub fn new(surface: Vec2) -> Self {
        let half: Vec2 = visible_size(surface) / 2.0;
        Self {
            min: VIEW_SIZE / 2.0 - half,
            max: VIEW_SIZE / 2.0 + half,
        }
    }

    pub fn size(self) -> Vec2 {
        self.max - self.min
    }

    /// Where on the edge to mark something at `pos`, and the direction it is
    /// in, or `None` if it is in view.
    pub fn marker(self, pos: Vec2) -> Option<(Vec2, f32)> {
        let inside: Vec2 = pos.max(self.min).min(self.max);
        if inside == pos {
            return None;
        }

        let margin: Vec2 = Vec2::splat(MARKER_MARGIN);
        let edge: Vec2 = pos.max(self.min + margin).min(self.max - margin);
        let gap: Vec2 = pos - edge;
        Some((edge, gap.y.atan2(gap.x)))
    }
}

/// The camera over the map: follows the ship and stops at the map's borders.
pub struct FollowCamera {
    position: Vec2,
}

impl FollowCamera {
    /// Starts over the middle of the map.
    pub fn new() -> Self {
        Self {
            position: arena::center(),
        }
    }

    /// Moves towards `target`, leaning to where `cursor` is on the surface.
    pub fn follow(&mut self, dt: f32, target: Vec2, cursor: Option<Vec2>, surface: Vec2) {
        let zoom: f32 = fit_zoom(surface);
        let lean: Vec2 = cursor.map_or(Vec2::ZERO, |pos: Vec2| (pos - surface / 2.0) / zoom * LOOK_AHEAD);
        let caught_up: Vec2 = self.position.lerp(target + lean, (dt * FOLLOW_SPEED).min(1.0));

        self.position = Self::inside_map(caught_up, visible_size(surface));
    }

    /// The nearest position to `position` from which a view `visible` big shows
    /// nothing beyond the map, or the map's middle along an axis it does not fill.
    fn inside_map(position: Vec2, visible: Vec2) -> Vec2 {
        let along = |position: f32, visible: f32, map: f32| -> f32 {
            if visible >= map {
                map / 2.0
            } else {
                position.clamp(visible / 2.0, map - visible / 2.0)
            }
        };

        Vec2::new(
            along(position.x, visible.x, ARENA_SIZE.x),
            along(position.y, visible.y, ARENA_SIZE.y),
        )
    }

    /// The steady view, for aiming.
    pub fn view(&self, surface: Vec2) -> Camera2d {
        Camera2d {
            zoom: fit_zoom(surface),
            ..Camera2d::new(self.position)
        }
    }

    /// The view to draw with: displaced by `shake`, then moved onto the pixel
    /// grid so that the scenery does not shimmer as it scrolls.
    pub fn shaken_view(&self, surface: Vec2, shake: Vec2) -> Camera2d {
        let steady: Camera2d = self.view(surface);
        Camera2d {
            position: snapped(steady.position + shake),
            ..steady
        }
    }
}

impl Default for FollowCamera {
    fn default() -> Self {
        Self::new()
    }
}

/// The point of the game's pixel grid nearest to `pos`.
pub fn snapped(pos: Vec2) -> Vec2 {
    Vec2::new((pos.x / PIXEL).round(), (pos.y / PIXEL).round()) * PIXEL
}

/// The shapes, sprites and text the game draws with, on whichever layer is
/// selected.
pub struct Canvas<'a> {
    ctx: &'a mut dyn GameContext<Action>,
}

impl<'a> Canvas<'a> {
    /// Draws through `ctx`.
    pub fn new(ctx: &'a mut dyn GameContext<Action>) -> Self {
        Self { ctx }
    }

    /// Selects the layer drawn to.
    pub fn layer(&mut self, layer: Layer) {
        self.ctx.set_layer(layer);
    }

    /// Sets where a layer is seen from.
    pub fn camera(&mut self, layer: Layer, camera: Camera2d) {
        self.ctx.set_camera_2d(layer, Some(camera));
    }

    /// Selects how what is drawn blends.
    pub fn blend(&mut self, blend: Blend) {
        self.ctx.set_blend(blend);
    }

    /// Draws a rectangle from its top-left corner.
    pub fn rect(&mut self, pos: Vec2, size: Vec2, color: Color) {
        self.ctx.draw_rect(pos, size, color);
    }

    /// Draws the outline of a rectangle, one pixel thick, just inside it.
    pub fn frame(&mut self, pos: Vec2, size: Vec2, color: Color) {
        let (wide, tall): (Vec2, Vec2) = (Vec2::new(size.x, PIXEL), Vec2::new(PIXEL, size.y));
        self.rect(pos, wide, color);
        self.rect(pos + Vec2::Y * (size.y - PIXEL), wide, color);
        self.rect(pos, tall, color);
        self.rect(pos + Vec2::X * (size.x - PIXEL), tall, color);
    }

    /// Draws a square around its center, in whole pixels and at least one.
    pub fn square(&mut self, center: Vec2, size: f32, color: Color) {
        let size: f32 = (size / PIXEL).round().max(1.0) * PIXEL;
        self.rect(snapped(center - Vec2::splat(size / 2.0)), Vec2::splat(size), color);
    }

    /// Draws a sprite around its center, `scale` times its size.
    pub fn image(&mut self, sprite: &Sprite, center: Vec2, scale: f32, tint: Color) {
        let size: Vec2 = sprite.size * scale;
        self.image_at(sprite, snapped(center - size / 2.0), size, tint);
    }

    /// Draws a sprite stretched over a rectangle, from its top-left corner.
    pub fn image_at(&mut self, sprite: &Sprite, pos: Vec2, size: Vec2, tint: Color) {
        self.ctx.draw_sprite_tinted(pos, size, sprite.texture, tint);
    }

    /// Draws a bar of which `fraction` is filled, from its top-left corner.
    pub fn bar(&mut self, pos: Vec2, size: Vec2, fraction: f32, color: Color) {
        self.rect(pos, size, Color::rgba(0.0, 0.0, 0.0, 0.6));
        self.rect(pos, Vec2::new(size.x * fraction.clamp(0.0, 1.0), size.y), color);
    }

    /// Draws a regular polygon with one vertex pointing along `angle`.
    pub fn polygon(&mut self, center: Vec2, radius: f32, sides: usize, angle: f32, color: Color) {
        let vertex = |i: usize| -> Vec2 { center + from_angle(angle + TAU * i as f32 / sides as f32) * radius };

        for i in 1..sides.saturating_sub(1) {
            self.ctx.draw_triangle(vertex(0), vertex(i), vertex(i + 1), color);
        }
    }

    /// Draws a circle out of dots a pixel across.
    pub fn ring(&mut self, center: Vec2, radius: f32, color: Color) {
        let dots: usize = ((radius * TAU / PIXEL / 1.5) as usize).max(8);
        for i in 0..dots {
            let dir: Vec2 = from_angle(TAU * i as f32 / dots as f32);
            self.square(center + dir * radius, PIXEL, color);
        }
    }

    /// Draws a bar `thickness` across from `from` to `to`.
    pub fn line(&mut self, from: Vec2, to: Vec2, thickness: f32, color: Color) {
        let dir: Vec2 = (to - from).normalise();
        let side: Vec2 = Vec2::new(-dir.y, dir.x) * (thickness / 2.0);
        self.ctx.draw_triangle(from - side, from + side, to + side, color);
        self.ctx.draw_triangle(from - side, to + side, to - side, color);
    }

    /// Draws a bolt of light flying along `dir`: a colored streak that thins out
    /// behind `tip`, with a white core.
    pub fn bolt(&mut self, tip: Vec2, dir: Vec2, length: f32, thickness: f32, color: Color) {
        let side: Vec2 = Vec2::new(-dir.y, dir.x) * (thickness / 2.0);
        let (shoulder, tail): (Vec2, Vec2) = (tip - dir * thickness, tip - dir * length);

        self.ctx.draw_triangle(shoulder - side, shoulder + side, tail, color);
        self.ctx
            .draw_triangle(shoulder - side, shoulder + side, tip + dir * thickness, color);
        self.line(
            tip,
            tip - dir * (length * 0.55),
            thickness * 0.5,
            Color::rgba(1.0, 1.0, 1.0, 0.8),
        );
    }

    /// Draws a line of `text` from its top-left corner.
    pub fn text(&mut self, text: &str, pos: Vec2, style: Style, color: Color) {
        self.text_anchored(text, pos, style, color, 0.0);
    }

    /// Draws a line of `text` ending at `pos`, its top-right corner.
    pub fn text_right(&mut self, text: &str, pos: Vec2, style: Style, color: Color) {
        self.text_anchored(text, pos, style, color, 1.0);
    }

    /// Draws a line of `text` centered horizontally on `x`.
    pub fn text_centered(&mut self, text: &str, x: f32, y: f32, style: Style, color: Color) {
        self.text_anchored(text, Vec2::new(x, y), style, color, 0.5);
    }

    fn text_anchored(&mut self, text: &str, pos: Vec2, style: Style, color: Color, anchor: f32) {
        let start: Vec2 = snapped(pos - Vec2::X * (style.width(text) * anchor));

        for (index, c) in text.chars().enumerate() {
            let corner: Vec2 = start + Vec2::X * (index as f32 * style.advance());
            for cell in style.dots(c) {
                self.rect(corner + cell, Vec2::splat(style.dot()), color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURFACES: [Vec2; 5] = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(800.0, 1200.0),
        Vec2::new(3440.0, 1440.0),
        Vec2::new(5000.0, 500.0),
        Vec2::ZERO,
    ];

    #[test]
    fn the_camera_never_shows_beyond_a_map_larger_than_the_view() {
        for surface in SURFACES {
            for target in [Vec2::ZERO, ARENA_SIZE, Vec2::new(ARENA_SIZE.x, 0.0)] {
                let mut camera: FollowCamera = FollowCamera::new();
                for _ in 0..300 {
                    camera.follow(1.0 / 60.0, target, Some(Vec2::ZERO), surface);
                }

                let view: Camera2d = camera.view(surface);
                let top_left: Vec2 = view.screen_to_world(Vec2::ZERO, surface);
                let bottom_right: Vec2 = view.screen_to_world(surface, surface);
                for (low, high, map) in [
                    (top_left.x, bottom_right.x, ARENA_SIZE.x),
                    (top_left.y, bottom_right.y, ARENA_SIZE.y),
                ] {
                    if high - low < map {
                        assert!(low >= -0.5 && high <= map + 0.5, "{surface:?}: {low}..{high}");
                    } else {
                        assert!((low + high - map).abs() < 0.5, "{surface:?}: {low}..{high}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_camera_settles_instead_of_chasing_itself() {
        let surface: Vec2 = SURFACES[0];
        let mut camera: FollowCamera = FollowCamera::new();
        let cursor: Option<Vec2> = Some(Vec2::new(1200.0, 600.0));
        for _ in 0..300 {
            camera.follow(1.0 / 60.0, arena::center(), cursor, surface);
        }

        let before: Vec2 = camera.position;
        camera.follow(1.0 / 60.0, arena::center(), cursor, surface);
        assert!((camera.position - before).length() < 0.01);
    }

    #[test]
    fn aiming_round_trips_at_any_window_size() {
        for surface in SURFACES {
            let view: Camera2d = FollowCamera::new().view(surface);
            let point: Vec2 = Vec2::new(900.0, 700.0);
            let back: Vec2 = view.screen_to_world(view.world_to_screen(point, surface), surface);
            assert!((back - point).length() < 0.5, "{surface:?}: {back:?}");
        }
    }

    #[test]
    fn every_window_shows_whole_pixels_and_all_of_the_menus() {
        for (width, height) in [
            (854, 480),
            (1280, 720),
            (1366, 768),
            (1600, 900),
            (1920, 1080),
            (1920, 1011),
            (2560, 1440),
            (3440, 1440),
            (3840, 2160),
            (1080, 1920),
            (1283, 727),
        ] {
            let window: Vec2 = Vec2::new(width as f32, height as f32);
            let resolution: InternalResolution = resolution_for(window);
            let surface: Vec2 = Vec2::new(resolution.width as f32, resolution.height as f32);
            assert!(
                resolution.width >= RESOLUTION.0 && resolution.height >= RESOLUTION.1,
                "{width}x{height}"
            );
            assert!(resolution.width.is_multiple_of(2) && resolution.height.is_multiple_of(2));
            assert_eq!(resolution.mode, ScaleMode::Integer);
            assert!((fit_zoom(surface) * PIXEL).fract() < 1e-4);

            let scale: f32 = (resolution.viewport(window).size / surface.x).x;
            assert!((scale - scale.round()).abs() < 1e-3, "{width}x{height} is scaled {scale} times");
            let unused: Vec2 = window - surface * scale;
            assert!(
                unused.x < 4.0 * scale && unused.y < 4.0 * scale,
                "{width}x{height} wastes {unused:?}"
            );

            let bounds: Bounds = Bounds::new(surface);
            assert!(bounds.min.x <= 0.5 && bounds.min.y <= 0.5);
            assert!(bounds.max.x >= VIEW_SIZE.x - 0.5 && bounds.max.y >= VIEW_SIZE.y - 0.5);
        }

        let tiny: InternalResolution = resolution_for(Vec2::ZERO);
        assert_eq!((tiny.width, tiny.height), RESOLUTION);
    }

    #[test]
    fn the_arcade_resolution_maps_whole_pixels_to_the_grid() {
        let surface: Vec2 = VIEW_SIZE / PIXEL;
        assert!((fit_zoom(surface) * PIXEL - 1.0).abs() < 1e-5);

        let mut camera: FollowCamera = FollowCamera::new();
        camera.follow(0.1, Vec2::new(301.7, 222.2), None, surface);
        let corner: Vec2 = camera
            .shaken_view(surface, Vec2::new(3.3, 1.1))
            .world_to_screen(snapped(Vec2::new(500.5, 333.3)), surface);
        assert!((corner.x - corner.x.round()).abs() < 0.01 && (corner.y - corner.y.round()).abs() < 0.01);
    }

    #[test]
    fn markers_sit_on_screen_and_only_for_what_is_off_it() {
        let bounds: Bounds = Bounds::new(SURFACES[0]);
        assert!(bounds.marker(VIEW_SIZE / 2.0).is_none());

        let (edge, angle): (Vec2, f32) = bounds.marker(Vec2::new(5000.0, VIEW_SIZE.y / 2.0)).unwrap();
        assert!(edge.x < VIEW_SIZE.x && angle.abs() < 0.01);
    }
}
