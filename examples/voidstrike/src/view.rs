use std::{
    f32::consts::TAU,
    sync::atomic::{AtomicBool, Ordering},
};

use redixel::prelude::{Blend, Camera2d, Color, GameContext, InternalResolution, Layer, ScaleMode, Vec2};

use crate::{
    arena,
    art::{Font, Sprite},
    common::{ARENA_SIZE, PIXEL, RESOLUTION, VIEW_SIZE, from_angle},
    font::Style,
    game::Action,
};

/// How far ahead of the ship the camera looks when the cursor is at the edge
/// of the view, as a fraction of the cursor's distance from the middle.
const LOOK_AHEAD: f32 = 0.2;

/// How quickly the camera catches up with the ship.
const FOLLOW_SPEED: f32 = 8.0;

/// How far off the pixel grid text is, so that where half a pixel of the game
/// falls between two of the window's, each letter still looks the same.
pub const NUDGE: f32 = PIXEL / 12.0;

/// How far inside the edge of the screen its markers sit, and how far below the
/// top one, where the interface is: all along it, and in the corner it takes up.
const MARKER_MARGIN: f32 = 28.0;
const MARKER_TOP: f32 = 111.0;
const MARKER_CORNER: Vec2 = Vec2::new(270.0, 186.0);

/// The size of the surface in pixels.
pub fn surface_size(ctx: &dyn GameContext<Action>) -> Vec2 {
    Vec2::new(ctx.surface_width() as f32, ctx.surface_height() as f32)
}

/// How many times over [`RESOLUTION`] fits `size`, in whole pixels.
fn whole_scale(size: Vec2) -> f32 {
    (size.x / RESOLUTION.0 as f32).min(size.y / RESOLUTION.1 as f32).floor()
}

/// Whether the interface is drawn small, set from the options: its camera, its
/// bounds and the cursor over it all follow it. The map stays the same size.
static SMALL_INTERFACE: AtomicBool = AtomicBool::new(false);

/// Draws the interface small from now on, or as big as it fits.
pub fn set_small_interface(small: bool) {
    SMALL_INTERFACE.store(small, Ordering::Relaxed);
}

/// Whether the interface is drawn small.
pub fn small_interface() -> bool {
    SMALL_INTERFACE.load(Ordering::Relaxed)
}

/// Whether the map is drawn smaller for more of it to show, as it is when the game
/// fills the screen: everything, the interface with it, follows.
static WIDE_VIEW: AtomicBool = AtomicBool::new(false);

/// Shows more of the map from now on, or as little as ever.
pub fn set_wide_view(wide: bool) {
    WIDE_VIEW.store(wide, Ordering::Relaxed);
}

/// Whether more of the map shows.
pub fn wide_view() -> bool {
    WIDE_VIEW.load(Ordering::Relaxed)
}

/// How big the pixels of a wide view are, as a share of what fits, before rounding
/// down to whole ones, and the smallest it makes them.
const WIDE_SHARE: f32 = 0.75;
const WIDE_LEAST: f32 = 3.0;

/// How many of the pixels of a `size`-sized surface one of the game's covers.
fn map_pixels(size: Vec2, wide: bool) -> f32 {
    let fits: f32 = whole_scale(size).max(1.0);
    if wide {
        (fits * WIDE_SHARE).floor().max(WIDE_LEAST).min(fits)
    } else {
        fits
    }
}

/// How big the pixels of a small interface are, as a share of the map's, before
/// rounding down to whole ones, and the smallest that still show fine text.
const SMALL_SHARE: f32 = 0.75;
const SMALL_LEAST: f32 = 2.0;

/// The resolution to draw at in a `window`-sized window: the largest whole
/// scale that fits twice [`RESOLUTION`], so that every pixel of the game is the
/// same size and has room for the interface to be drawn finer, with more of the
/// map showing where there is room to spare. With a `fine` one, for a small
/// interface or a wide view, it is half that scale, for those to have smaller
/// whole pixels. A window too small for that gets the bare resolution, squeezed.
pub fn resolution_for(window: Vec2, fine: bool) -> InternalResolution {
    let fits: f32 = (whole_scale(window) / 2.0).floor();
    if fits < 1.0 {
        return InternalResolution::new(2 * RESOLUTION.0, 2 * RESOLUTION.1);
    }
    let scale: f32 = if fine { (fits / 2.0).floor().max(1.0) } else { fits };

    let even = |length: f32| -> u32 { (length / scale) as u32 / 2 * 2 };
    InternalResolution {
        mode: ScaleMode::Integer,
        ..InternalResolution::new(even(window.x), even(window.y))
    }
}

/// How many of the surface's pixels an arena unit covers, always a whole number
/// for each of the game's.
fn fit_zoom(surface: Vec2) -> f32 {
    map_pixels(surface, wide_view()) / PIXEL
}

/// How much of the map a `surface`-sized surface shows.
pub fn visible_size(surface: Vec2) -> Vec2 {
    surface / fit_zoom(surface)
}

/// How many of the surface's pixels a unit of the interface covers: as many as
/// one of the map, or fewer if it is `small`, whole for each of the game's.
fn interface_zoom(surface: Vec2, small: bool) -> f32 {
    let fits: f32 = map_pixels(surface, wide_view());
    let pixels: f32 = if small {
        (fits * SMALL_SHARE).floor().max(SMALL_LEAST).min(fits)
    } else {
        fits
    };
    pixels / PIXEL
}

/// The fixed camera menus and the HUD are drawn through, [`VIEW_SIZE`] big.
pub fn ui_camera(surface: Vec2) -> Camera2d {
    Camera2d {
        zoom: interface_zoom(surface, small_interface()),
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
        let half: Vec2 = surface / interface_zoom(surface, small_interface()) / 2.0;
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
        let cornered: bool = pos.x < self.min.x + MARKER_CORNER.x;
        let top: f32 = if cornered { MARKER_CORNER.y } else { MARKER_TOP };
        let top_left: Vec2 = self.min + Vec2::new(MARKER_MARGIN, top);
        let edge: Vec2 = pos.max(top_left).min(self.max - margin);
        let gap: Vec2 = pos - edge;
        Some((edge, gap.y.atan2(gap.x)))
    }
}

/// How far beyond the map the camera may go, as a share of the height in view:
/// enough for a ship at the edge to clear the HUD, or on a touchscreen the thumbs.
pub const SLACK_HUD: f32 = 0.25;
pub const SLACK_THUMBS: f32 = 0.4;

/// The camera over the map: follows the ship and stops a little past the map's
/// borders.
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

    /// Moves towards `target`, leaning to where `cursor` is on the surface, and
    /// shows no more beyond the map than `slack` of the height in view: see
    /// [`SLACK_HUD`] and [`SLACK_THUMBS`].
    pub fn follow(&mut self, dt: f32, target: Vec2, cursor: Option<Vec2>, surface: Vec2, slack: f32) {
        let zoom: f32 = fit_zoom(surface);
        let lean: Vec2 = cursor.map_or(Vec2::ZERO, |pos: Vec2| (pos - surface / 2.0) / zoom * LOOK_AHEAD);
        let caught_up: Vec2 = self.position.lerp(target + lean, (dt * FOLLOW_SPEED).min(1.0));
        let visible: Vec2 = visible_size(surface);

        self.position = Self::inside_map(caught_up, visible, visible.y * slack);
    }

    /// The nearest position to `position` from which a view `visible` big shows
    /// no more than `margin` beyond the map, or the map's middle along an axis
    /// it does not fill.
    fn inside_map(position: Vec2, visible: Vec2, margin: f32) -> Vec2 {
        let along = |position: f32, visible: f32, map: f32| -> f32 {
            if visible >= map {
                map / 2.0
            } else {
                position.clamp(visible / 2.0 - margin, map - visible / 2.0 + margin)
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

/// The pixels of the game with their middles inside a convex shape, given its
/// corners in order: the corner and size of each row of them, or of each column
/// if there are fewer.
fn pixels(corners: &[Vec2]) -> impl Iterator<Item = (Vec2, Vec2)> {
    let nowhere: (Vec2, Vec2) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    let (low, high): (Vec2, Vec2) = corners
        .iter()
        .fold(nowhere, |(low, high): (Vec2, Vec2), c: &Vec2| (low.min(*c), high.max(*c)));
    let tall: bool = high.y - low.y > high.x - low.x;
    let turned = move |v: Vec2| -> Vec2 { if tall { Vec2::new(v.y, v.x) } else { v } };
    let cell = |at: f32| -> i32 { (at / PIXEL - 0.5).ceil() as i32 };

    (cell(turned(low).y)..cell(turned(high).y)).filter_map(move |row: i32| {
        let y: f32 = (row as f32 + 0.5) * PIXEL;
        let (mut left, mut right): (f32, f32) = (f32::MAX, f32::MIN);
        for (i, corner) in corners.iter().enumerate() {
            let (a, b): (Vec2, Vec2) = (turned(*corner), turned(corners[(i + 1) % corners.len()]));
            if (a.y <= y) != (b.y <= y) {
                let x: f32 = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
                left = left.min(x);
                right = right.max(x);
            }
        }

        let (from, to): (i32, i32) = (cell(left), cell(right));
        (from < to).then(|| {
            let pos: Vec2 = Vec2::new(from as f32, row as f32) * PIXEL;
            (turned(pos), turned(Vec2::new((to - from) as f32, 1.0) * PIXEL))
        })
    })
}

/// The shapes, sprites and text the game draws with, on whichever layer is
/// selected.
pub struct Canvas<'a> {
    ctx:  &'a mut dyn GameContext<Action>,
    font: &'a Font,
}

impl<'a> Canvas<'a> {
    /// Draws through `ctx`, writing in `font`.
    pub fn new(ctx: &'a mut dyn GameContext<Action>, font: &'a Font) -> Self {
        Self { ctx, font }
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

    /// Draws the one of `sizes`, all of the same thing, closest to `size` across.
    /// If not even the largest comes close it is drawn several times its size, but
    /// its pixels always cover whole ones.
    pub fn sized(&mut self, sizes: &[Sprite], center: Vec2, size: f32, tint: Color) {
        let scale: f32 = grain(sizes, size);
        self.sized_in(sizes, center, (size, scale), tint);
    }

    /// Draws the one of `sizes` that comes closest to `size` across when drawn
    /// `scale` times its size, so that its pixels stay as big as `scale` says.
    fn sized_in(&mut self, sizes: &[Sprite], center: Vec2, (size, scale): (f32, f32), tint: Color) {
        let off = |sprite: &Sprite| -> f32 { (sprite.size.x * scale - size).abs() };
        if let Some(sprite) = sizes
            .iter()
            .min_by(|a: &&Sprite, b: &&Sprite| off(a).total_cmp(&off(b)))
        {
            self.image(sprite, center, scale, tint);
        }
    }

    /// Draws a glow out of `glows`, all of the same thing at different sizes,
    /// that never sits still: its heart swells and dims, and a ripple of light
    /// keeps leaving it and fading as it spreads, always in the finest pixels
    /// `glows` come in. `seed` sets things apart that glow side by side. Draw it
    /// with additive blending.
    pub fn halo(&mut self, glows: &[Sprite], center: Vec2, size: f32, color: Color, (time, seed): (f32, f32)) {
        self.halo_in(glows, center, (size, f32::INFINITY), color, (time, seed));
    }

    /// Draws a [`halo`](Self::halo) whose light never reaches further than
    /// `room` from its middle, for one that sits inside something: its heart
    /// swells no further, and its ripple spreads only as far.
    pub fn halo_in(
        &mut self,
        glows: &[Sprite],
        center: Vec2,
        (size, room): (f32, f32),
        color: Color,
        (time, seed): (f32, f32),
    ) {
        let scale: f32 = 1.0;
        let widest: f32 = 2.0 * room / GLOW_LIT;
        let beat: f32 = (time * 2.6 + seed).sin();
        let heart: f32 = (size * (1.0 + 0.2 * beat)).min(widest);
        self.sized_in(glows, center, (heart, scale), color.with_alpha(color.a * (0.7 + 0.3 * beat)));
        let spread: f32 = (time * 0.55 + seed * 0.37).fract();
        let fading: f32 = (1.0 - spread) * (1.0 - spread);
        let (first, last): (f32, f32) = ((0.8 * size).min(widest), (HALO_REACH * size).min(widest));
        let ripple: f32 = first + (last - first) * spread;
        self.sized_in(glows, center, (ripple, scale), color.with_alpha(color.a * 0.6 * fading));
    }

    /// Draws an icon around its center, `scale` times its size, to within half a
    /// pixel so that it can sit right in the middle of whatever it is in.
    pub fn icon(&mut self, sprite: &Sprite, center: Vec2, scale: f32, tint: Color) {
        let size: Vec2 = sprite.size * scale;
        self.image_at(sprite, snapped((center - size / 2.0) * 2.0) / 2.0, size, tint);
    }

    /// Draws a sprite stretched over a rectangle, from its top-left corner.
    pub fn image_at(&mut self, sprite: &Sprite, pos: Vec2, size: Vec2, tint: Color) {
        self.ctx
            .draw_sprite_region(pos, size, sprite.texture, sprite.region, tint);
    }

    /// Draws a bar of which `fraction` is filled, from its top-left corner.
    pub fn bar(&mut self, pos: Vec2, size: Vec2, fraction: f32, color: Color) {
        self.rect(pos, size, Color::rgba(0.0, 0.0, 0.0, 0.6));
        let filled: f32 = (size.x * fraction.clamp(0.0, 1.0) / PIXEL).round() * PIXEL;
        self.rect(pos, Vec2::new(filled, size.y), color);
    }

    /// Draws a convex shape, given its corners in order, in whole pixels.
    fn shape(&mut self, corners: &[Vec2], color: Color) {
        for (pos, size) in pixels(corners) {
            self.rect(pos, size, color);
        }
    }

    /// Draws a ring as thick as from `inner` to `outer` out of `center`.
    pub fn band(&mut self, center: Vec2, (inner, outer): (f32, f32), color: Color) {
        let sides: usize = ((outer * TAU / (4.0 * PIXEL)) as usize).clamp(16, 96);
        for i in 0..sides {
            let a: Vec2 = from_angle(TAU * i as f32 / sides as f32);
            let b: Vec2 = from_angle(TAU * (i + 1) as f32 / sides as f32);
            let quad: [Vec2; 4] = [
                center + a * inner,
                center + a * outer,
                center + b * outer,
                center + b * inner,
            ];
            self.shape(&quad, color);
        }
    }

    /// Draws a triangle with one vertex pointing along `angle`.
    pub fn arrow(&mut self, center: Vec2, radius: f32, angle: f32, color: Color) {
        let corners: [Vec2; 3] =
            std::array::from_fn(|i: usize| center + from_angle(angle + TAU * i as f32 / 3.0) * radius);
        self.shape(&corners, color);
    }

    /// Draws a diamond standing on a corner, `radius` from its center to each,
    /// in whole pixels.
    pub fn diamond(&mut self, center: Vec2, radius: f32, color: Color) {
        let corners: [Vec2; 4] = std::array::from_fn(|i: usize| center + from_angle(TAU * i as f32 / 4.0) * radius);
        self.shape(&corners, color);
    }

    /// Draws a filled triangle.
    pub fn wedge(&mut self, corners: [Vec2; 3], color: Color) {
        self.shape(&corners, color);
    }

    /// Draws a filled circle, in whole pixels.
    pub fn disc(&mut self, center: Vec2, radius: f32, color: Color) {
        let corners: [Vec2; 24] = std::array::from_fn(|i: usize| center + from_angle(TAU * i as f32 / 24.0) * radius);
        self.shape(&corners, color);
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
        self.shape(&[from - side, from + side, to + side, to - side], color);
    }

    /// Draws a bolt of light flying along `dir`: a colored streak that thins out
    /// behind `tip`, with a white core.
    pub fn bolt(&mut self, tip: Vec2, dir: Vec2, length: f32, thickness: f32, color: Color) {
        let side: Vec2 = Vec2::new(-dir.y, dir.x) * (thickness / 2.0);
        let (shoulder, tail): (Vec2, Vec2) = (tip - dir * thickness, tip - dir * length);

        self.shape(&[tail, shoulder - side, tip + dir * thickness, shoulder + side], color);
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
        let start: Vec2 = snapped(pos - Vec2::X * (style.width(text) * anchor)) + Vec2::splat(NUDGE);

        for (index, c) in text.chars().enumerate() {
            self.letter(style, c, start + Vec2::X * (index as f32 * style.advance()), color);
        }
    }

    /// Draws the letter `c` from its top-left corner.
    pub fn letter(&mut self, style: Style, c: char, corner: Vec2, color: Color) {
        let font: &Font = self.font;
        if let Some(letter) = font.letter(style, c) {
            let size: Vec2 = Vec2::new(style.columns() as f32, style.rows() as f32) * style.dot();
            self.ctx
                .draw_sprite_region(corner, size, letter.texture, letter.region, color);
        }
    }

    /// Draws a row of a letter of the larger face, lit as `bits` say, from its
    /// top-left corner, each dot `size.x` / 5 wide and `size.y` tall.
    pub fn letter_row(&mut self, bits: u8, corner: Vec2, size: Vec2, color: Color) {
        let font: &Font = self.font;
        if let Some(row) = font.row(bits) {
            self.ctx
                .draw_sprite_region(corner, size, row.texture, row.region, color);
        }
    }
}

/// How much further than its size a halo's ripple spreads.
const HALO_REACH: f32 = 1.6;
/// How far out from its middle a glow is lit, as a share of half its size.
const GLOW_LIT: f32 = 0.75;

/// How many times their own size the largest of `sizes` must be drawn for it to
/// be `size` across, at least once, so that it is always whole pixels of it.
fn grain(sizes: &[Sprite], size: f32) -> f32 {
    let largest: f32 = sizes.iter().map(|s: &Sprite| s.size.x).fold(0.0, f32::max);
    (size / largest).ceil().max(1.0)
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
    fn the_camera_shows_no_more_than_its_slack_beyond_a_map_larger_than_the_view() {
        for (surface, slack) in SURFACES
            .into_iter()
            .flat_map(|s: Vec2| [(s, 0.0), (s, SLACK_HUD), (s, SLACK_THUMBS)])
        {
            for target in [Vec2::ZERO, ARENA_SIZE, Vec2::new(ARENA_SIZE.x, 0.0)] {
                let mut camera: FollowCamera = FollowCamera::new();
                for _ in 0..300 {
                    camera.follow(1.0 / 60.0, target, Some(Vec2::ZERO), surface, slack);
                }

                let view: Camera2d = camera.view(surface);
                let top_left: Vec2 = view.screen_to_world(Vec2::ZERO, surface);
                let bottom_right: Vec2 = view.screen_to_world(surface, surface);
                let margin: f32 = (bottom_right.y - top_left.y) * slack + 0.5;
                for (low, high, map) in [
                    (top_left.x, bottom_right.x, ARENA_SIZE.x),
                    (top_left.y, bottom_right.y, ARENA_SIZE.y),
                ] {
                    if high - low < map {
                        assert!(low >= -margin && high <= map + margin, "{surface:?}: {low}..{high}");
                        let cornered: bool = target != Vec2::ZERO || low <= 1.0 - margin;
                        assert!(cornered, "{surface:?} {slack}: {low}..{high}");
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
            camera.follow(1.0 / 60.0, arena::center(), cursor, surface, 0.0);
        }

        let before: Vec2 = camera.position;
        camera.follow(1.0 / 60.0, arena::center(), cursor, surface, 0.0);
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
            let resolution: InternalResolution = resolution_for(window, false);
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
                (fit_zoom(surface) * PIXEL * scale) >= 2.0,
                "{width}x{height} has no room for fine text"
            );
            assert!(
                unused.x < 4.0 * scale && unused.y < 4.0 * scale,
                "{width}x{height} wastes {unused:?}"
            );

            let bounds: Bounds = Bounds::new(surface);
            assert!(bounds.min.x <= 0.5 && bounds.min.y <= 0.5);
            assert!(bounds.max.x >= VIEW_SIZE.x - 0.5 && bounds.max.y >= VIEW_SIZE.y - 0.5);
        }

        let tiny: InternalResolution = resolution_for(Vec2::ZERO, true);
        assert_eq!((tiny.width, tiny.height), (2 * RESOLUTION.0, 2 * RESOLUTION.1));
    }

    #[test]
    fn a_wide_view_shows_more_of_the_map_in_whole_pixels_and_never_tiny_ones() {
        for (width, height, pixels) in [
            (1280, 720, 3.0),
            (1366, 768, 3.0),
            (1920, 1080, 3.0),
            (2560, 1440, 4.0),
            (3440, 1440, 4.0),
            (3840, 2160, 6.0),
        ] {
            let window: Vec2 = Vec2::new(width as f32, height as f32);
            let resolution: InternalResolution = resolution_for(window, true);
            let surface: Vec2 = Vec2::new(resolution.width as f32, resolution.height as f32);
            let scale: f32 = (resolution.viewport(window).size / surface.x).x;
            assert_eq!(map_pixels(surface, true) * scale, pixels, "{width}x{height}");
            assert!(map_pixels(surface, true) <= map_pixels(surface, false));
        }
    }

    #[test]
    fn a_small_interface_has_smaller_whole_pixels_and_leaves_the_map_alone() {
        for (width, height) in [
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (2560, 1440),
            (3440, 1440),
            (3840, 2160),
        ] {
            let window: Vec2 = Vec2::new(width as f32, height as f32);
            let pixels = |small: bool| -> (f32, f32) {
                let resolution: InternalResolution = resolution_for(window, small);
                let surface: Vec2 = Vec2::new(resolution.width as f32, resolution.height as f32);
                let scale: f32 = (resolution.viewport(window).size / surface.x).x * PIXEL;
                (fit_zoom(surface) * scale, interface_zoom(surface, small) * scale)
            };
            let (map, interface): (f32, f32) = pixels(false);
            let (map_still, small): (f32, f32) = pixels(true);

            assert!(
                (map - interface).abs() < 1e-3 && (map - map_still).abs() < 1e-3,
                "{width}x{height}"
            );
            assert!(small < interface && small >= SMALL_LEAST, "{width}x{height}: {small}");
            assert!((small - small.round()).abs() < 1e-3, "{width}x{height}: {small}");
        }
    }

    #[test]
    fn shapes_are_made_of_whole_pixels_whichever_way_they_point() {
        for turn in 0..48 {
            let dir: Vec2 = from_angle(TAU * turn as f32 / 48.0 + 0.01);
            let side: Vec2 = Vec2::new(-dir.y, dir.x) * 10.0;
            let start: Vec2 = Vec2::new(-40.3, 25.9);
            let end: Vec2 = start + dir * 200.0;
            let covered: Vec<(Vec2, Vec2)> = pixels(&[start - side, start + side, end + side, end - side]).collect();

            let area: f32 = covered.iter().map(|(_, size): &(Vec2, Vec2)| size.x * size.y).sum();
            assert!((area / 4000.0 - 1.0).abs() < 0.05, "{area} at {turn}");
            for (pos, size) in covered {
                for length in [pos.x, pos.y, size.x, size.y] {
                    assert_eq!((length / PIXEL).fract(), 0.0);
                }
                let off: Vec2 = pos + size / 2.0 - start;
                let along: f32 = off.x * dir.x + off.y * dir.y;
                assert!((-PIXEL..200.0 + PIXEL).contains(&along), "{along} at {turn}");
            }
        }
        assert_eq!(pixels(&[Vec2::ONE; 4]).count(), 0);
    }

    #[test]
    fn markers_sit_on_screen_and_only_for_what_is_off_it() {
        let bounds: Bounds = Bounds::new(SURFACES[0]);
        assert!(bounds.marker(VIEW_SIZE / 2.0).is_none());

        let (edge, angle): (Vec2, f32) = bounds.marker(Vec2::new(5000.0, VIEW_SIZE.y / 2.0)).unwrap();
        assert!(edge.x < VIEW_SIZE.x && angle.abs() < 0.01);
    }
}
