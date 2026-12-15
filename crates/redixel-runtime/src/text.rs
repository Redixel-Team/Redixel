//! Text drawn as sprites: fonts, the atlas their glyphs are rasterised into,
//! and the layout that turns a string into quads.

use std::collections::HashMap;

use ab_glyph::{
    Font, FontVec, Glyph, GlyphId, InvalidFont, OutlinedGlyph, PxScale, PxScaleFont, Rect, ScaleFont, point,
};
use redixel_core::{FontId, TextureId};
use redixel_math::{Color, Vec2};
use redixel_renderer::Layers;

/// Width and height of an atlas page, in texels. Within every device's limit,
/// and small because a page is uploaded whole when a glyph is added to it.
pub(crate) const PAGE_SIZE: u32 = 512;

/// Pages kept before the atlas starts over.
///
/// shortcut: a frame needing more than this rasterises all its text again every
/// frame. Evict glyph by glyph if a game ever shows that much at once.
const MAX_PAGES: usize = 32;

/// The tallest a glyph is rasterised, in pixels. Larger text is scaled up from
/// it, as text under a pixel is scaled down from one.
const MAX_GLYPH_PIXELS: f32 = 256.0;

/// Transparent texels left between glyphs, so none bleeds into the next.
const GLYPH_GAP: u32 = 1;

const CLEAR_TEXEL: [u8; 4] = [0xFF, 0xFF, 0xFF, 0x00];

/// A string to draw; see [`GameContext::draw_text`](redixel_core::GameContext::draw_text).
pub(crate) struct Text<'a> {
    pub(crate) font:     FontId,
    pub(crate) content:  &'a str,
    pub(crate) position: Vec2,
    pub(crate) size:     f32,
    pub(crate) color:    Color,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    font:   FontId,
    glyph:  GlyphId,
    pixels: u16,
}

/// A glyph's bitmap: where it is in the atlas, and where it goes relative to
/// the pen, in the pixels it was rasterised at.
#[derive(Clone, Copy)]
struct AtlasGlyph {
    texture: TextureId,
    uv_min:  [f32; 2],
    uv_max:  [f32; 2],
    offset:  Vec2,
    size:    Vec2,
}

/// One atlas texture, filled left to right in rows.
struct Page {
    texture:    TextureId,
    texels:     Vec<u8>,
    dirty:      bool,
    cursor:     (u32, u32),
    row_height: u32,
}

impl Page {
    fn new(texture: TextureId) -> Self {
        Self {
            texture,
            texels: CLEAR_TEXEL.repeat((PAGE_SIZE * PAGE_SIZE) as usize),
            dirty: false,
            cursor: (0, 0),
            row_height: 0,
        }
    }

    /// Finds room for a `width`×`height` glyph, or `None` if the page is full.
    fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if self.cursor.0 + width > PAGE_SIZE {
            self.cursor = (0, self.cursor.1 + self.row_height);
            self.row_height = 0;
        }
        if width > PAGE_SIZE || self.cursor.1 + height > PAGE_SIZE {
            return None;
        }

        let corner: (u32, u32) = self.cursor;
        self.cursor.0 += width + GLYPH_GAP;
        self.row_height = self.row_height.max(height + GLYPH_GAP);
        Some(corner)
    }

    fn set_coverage(&mut self, x: u32, y: u32, coverage: f32) {
        let alpha: usize = ((y * PAGE_SIZE + x) * 4 + 3) as usize;
        self.texels[alpha] = (coverage.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        self.dirty = true;
    }
}

/// Every font loaded, and the glyphs drawn from them so far.
#[derive(Default)]
pub(crate) struct Fonts {
    fonts:  Vec<Option<FontVec>>,
    glyphs: HashMap<GlyphKey, Option<AtlasGlyph>>,
    pages:  Vec<Page>,
    spare:  Vec<TextureId>,
}

impl Fonts {
    /// Parses a TrueType or OpenType font. One that fails to parse still gets a
    /// handle, which draws nothing.
    pub(crate) fn load(&mut self, bytes: &[u8]) -> FontId {
        let id: FontId = FontId::new(self.fonts.len() as u32);

        let font: Result<FontVec, InvalidFont> = FontVec::try_from_vec(bytes.to_vec());

        if let Err(e) = &font {
            log::warn!("Failed to load font {}: {e}. Its text will not be drawn.", id.index());
        }

        self.fonts.push(font.ok());
        id
    }

    fn font(&self, id: FontId) -> Option<&FontVec> {
        self.fonts.get(id.index() as usize)?.as_ref()
    }

    /// How much room `content` takes at `size`.
    pub(crate) fn measure(&self, font: FontId, content: &str, size: f32) -> Vec2 {
        match self.font(font) {
            Some(font) if is_drawable(size) => layout(font, content, size, |_, _| {}),
            _ => Vec2::ZERO,
        }
    }

    /// Queues `text` on the selected layer, rasterising the glyphs the atlas
    /// lacks. `next_texture` is the next texture handle to issue.
    ///
    /// Glyphs are rasterised at the size they appear on screen and placed on
    /// whole pixels, so the nearest-neighbour sampling every texture gets shows
    /// them as rasterised.
    pub(crate) fn draw(&mut self, text: &Text<'_>, layers: &mut Layers, next_texture: &mut u32) {
        let zoom: f32 = layers.pixels_per_unit();
        let pixels: f32 = text.size * zoom;
        let Self {
            fonts,
            glyphs,
            pages,
            spare,
        } = self;
        let Some(Some(font)) = fonts.get(text.font.index() as usize) else {
            return;
        };
        if !is_drawable(pixels) {
            return;
        }

        let raster: f32 = pixels.round().clamp(1.0, MAX_GLYPH_PIXELS);
        let stretch: f32 = pixels / pixels.clamp(1.0, MAX_GLYPH_PIXELS);
        let origin: Vec2 = round(text.position * zoom);

        layout(font, text.content, pixels, |id: GlyphId, pen: Vec2| {
            let key: GlyphKey = GlyphKey {
                font:   text.font,
                glyph:  id,
                pixels: raster as u16,
            };
            let glyph: Option<AtlasGlyph> = *glyphs.entry(key).or_insert_with(|| {
                rasterise(font, id, raster, pages, || {
                    spare.pop().unwrap_or_else(|| {
                        *next_texture += 1;
                        TextureId::new(*next_texture - 1)
                    })
                })
            });

            if let Some(glyph) = glyph {
                let corner: Vec2 = origin + round(pen) + glyph.offset * stretch;
                layers.batch().push_sprite_region(
                    corner / zoom,
                    glyph.size * (stretch / zoom),
                    glyph.texture,
                    glyph.uv_min,
                    glyph.uv_max,
                    text.color,
                );
            }
        });
    }

    /// Calls `upload` with each page changed since the last call, as
    /// [`PAGE_SIZE`]² RGBA texels.
    pub(crate) fn upload(&mut self, mut upload: impl FnMut(TextureId, &[u8])) {
        for page in self.pages.iter_mut().filter(|page: &&mut Page| page.dirty) {
            upload(page.texture, &page.texels);
            page.dirty = false;
        }
    }

    /// Starts the atlas over once it has grown past [`MAX_PAGES`]. Only valid
    /// between frames: queued quads point into the pages.
    pub(crate) fn trim(&mut self) {
        if self.pages.len() > MAX_PAGES {
            self.glyphs.clear();
            self.spare.extend(self.pages.drain(..).map(|page: Page| page.texture));
        }
    }
}

fn is_drawable(size: f32) -> bool {
    size.is_finite() && size > 0.0
}

fn round(v: Vec2) -> Vec2 {
    Vec2::new(v.x.round(), v.y.round())
}

/// Walks `content` at `size`, calling `place` with each glyph and its pen
/// position: on the baseline, relative to the top-left corner of the text.
/// Returns the size of the whole.
fn layout(font: &FontVec, content: &str, size: f32, mut place: impl FnMut(GlyphId, Vec2)) -> Vec2 {
    let scaled: PxScaleFont<&FontVec> = font.as_scaled(PxScale::from(size));
    let line_height: f32 = scaled.height() + scaled.line_gap();
    let mut extent: Vec2 = Vec2::ZERO;

    for (row, line) in content.split('\n').enumerate() {
        let top: f32 = row as f32 * line_height;
        let mut x: f32 = 0.0;
        let mut previous: Option<GlyphId> = None;

        for c in line.chars().filter(|c: &char| !c.is_control()) {
            let id: GlyphId = scaled.glyph_id(c);
            x += previous.map_or(0.0, |previous: GlyphId| scaled.kern(previous, id));
            place(id, Vec2::new(x, top + scaled.ascent()));
            x += scaled.h_advance(id);
            previous = Some(id);
        }

        extent = Vec2::new(extent.x.max(x), top + scaled.height());
    }

    extent
}

/// Draws a glyph into the last page, or into a new one if it has no room.
/// `None` for a glyph with nothing to draw, such as a space.
fn rasterise(
    font: &FontVec,
    id: GlyphId,
    pixels: f32,
    pages: &mut Vec<Page>,
    new_texture: impl FnOnce() -> TextureId,
) -> Option<AtlasGlyph> {
    let glyph: Glyph = id.with_scale_and_position(pixels, point(0.0, 0.0));
    let outline: OutlinedGlyph = font.outline_glyph(glyph)?;
    let bounds: Rect = outline.px_bounds();
    let (width, height): (u32, u32) = (bounds.width() as u32, bounds.height() as u32);
    if width == 0 || height == 0 || width > PAGE_SIZE || height > PAGE_SIZE {
        return None;
    }

    let room: Option<(u32, u32)> = pages
        .last_mut()
        .and_then(|page: &mut Page| page.allocate(width, height));
    let (left, top): (u32, u32) = match room {
        Some(corner) => corner,
        None => {
            pages.push(Page::new(new_texture()));
            pages.last_mut()?.allocate(width, height)?
        }
    };
    let page: &mut Page = pages.last_mut()?;
    outline.draw(|x: u32, y: u32, coverage: f32| page.set_coverage(left + x, top + y, coverage));

    let uv = |x: u32, y: u32| -> [f32; 2] { [x as f32 / PAGE_SIZE as f32, y as f32 / PAGE_SIZE as f32] };
    Some(AtlasGlyph {
        texture: page.texture,
        uv_min:  uv(left, top),
        uv_max:  uv(left + width, top + height),
        offset:  Vec2::new(bounds.min.x, bounds.min.y),
        size:    Vec2::new(width as f32, height as f32),
    })
}

#[cfg(test)]
mod tests {
    use redixel_core::{Camera2d, Layer};
    use redixel_renderer::QuadInstance;

    use super::*;

    const FONT: &[u8] = include_bytes!("../../../examples/sprite/assets/fonts/LiberationSans-Regular.ttf");

    struct Scene {
        fonts:        Fonts,
        font:         FontId,
        layers:       Layers,
        next_texture: u32,
    }

    impl Scene {
        fn new() -> Self {
            let mut fonts: Fonts = Fonts::default();
            let font: FontId = fonts.load(FONT);
            Self {
                fonts,
                font,
                layers: Layers::default(),
                next_texture: 0,
            }
        }

        fn draw(&mut self, content: &str, position: Vec2, size: f32) -> Vec<QuadInstance> {
            let text: Text<'_> = Text {
                font: self.font,
                content,
                position,
                size,
                color: Color::WHITE,
            };
            self.layers.clear();
            self.fonts.draw(&text, &mut self.layers, &mut self.next_texture);
            self.layers.batch().quads().to_vec()
        }

        fn uploads(&mut self) -> usize {
            let mut count: usize = 0;
            self.fonts.upload(|_, texels: &[u8]| {
                assert_eq!(texels.len(), (PAGE_SIZE * PAGE_SIZE * 4) as usize);
                count += 1;
            });
            count
        }
    }

    #[test]
    fn each_visible_character_is_one_quad() {
        let mut scene: Scene = Scene::new();
        assert_eq!(scene.draw("Pontuação: 10", Vec2::ZERO, 24.0).len(), 12);
        assert!(scene.draw("", Vec2::ZERO, 24.0).is_empty());
    }

    #[test]
    fn accented_letters_have_glyphs_of_their_own() {
        let mut scene: Scene = Scene::new();
        let quads: Vec<QuadInstance> = scene.draw("aãáç", Vec2::ZERO, 32.0);
        assert!(quads[1..].iter().all(|q: &QuadInstance| q.uv_min != quads[0].uv_min));
        assert!(quads[1].size[1] > quads[0].size[1], "the tilde adds height");
    }

    #[test]
    fn only_new_glyphs_are_uploaded() {
        let mut scene: Scene = Scene::new();
        scene.draw("score 01", Vec2::ZERO, 24.0);
        assert_eq!(scene.uploads(), 1);
        scene.draw("score 10", Vec2::ZERO, 24.0);
        assert_eq!(scene.uploads(), 0);
        scene.draw("score 12", Vec2::ZERO, 24.0);
        assert_eq!(scene.uploads(), 1);
    }

    #[test]
    fn size_scales_the_measure_and_lines_stack() {
        let scene: Scene = Scene::new();
        let small: Vec2 = scene.fonts.measure(scene.font, "Redixel", 20.0);
        let large: Vec2 = scene.fonts.measure(scene.font, "Redixel", 40.0);
        assert!((large.x - small.x * 2.0).abs() < 0.01 && (small.y - 20.0).abs() < 0.01);

        let lines: Vec2 = scene.fonts.measure(scene.font, "Redixel\nR", 20.0);
        assert!(lines.x == small.x && lines.y >= small.y * 2.0);
    }

    #[test]
    fn kerning_pulls_pairs_together() {
        let scene: Scene = Scene::new();
        let width = |content: &str| -> f32 { scene.fonts.measure(scene.font, content, 64.0).x };
        assert!(width("AV") < width("A") + width("V"));
    }

    #[test]
    fn text_fits_its_measure() {
        let mut scene: Scene = Scene::new();
        let position: Vec2 = Vec2::new(100.0, 50.0);
        let extent: Vec2 = scene.fonts.measure(scene.font, "Ágil, gg", 30.0);

        for quad in scene.draw("Ágil, gg", position, 30.0) {
            let end: [f32; 2] = [quad.position[0] + quad.size[0], quad.position[1] + quad.size[1]];
            assert!(quad.position[0] >= position.x - 2.0 && end[0] <= position.x + extent.x + 2.0);
            assert!(quad.position[1] >= position.y - 2.0 && end[1] <= position.y + extent.y + 2.0);
        }
    }

    /// How many atlas texels tall `quad`'s glyph is.
    fn texels(quad: &QuadInstance) -> f32 {
        f32::from(quad.uv_max[1] - quad.uv_min[1]) / f32::from(u16::MAX) * PAGE_SIZE as f32
    }

    #[test]
    fn zooming_in_rasterises_sharper_glyphs_of_the_same_world_size() {
        let mut scene: Scene = Scene::new();
        let plain: QuadInstance = scene.draw("H", Vec2::ZERO, 40.0)[0];

        scene.layers.set_camera(
            Layer::WORLD,
            Some(Camera2d {
                zoom: 3.0,
                ..Camera2d::default()
            }),
        );
        let zoomed: QuadInstance = scene.draw("H", Vec2::ZERO, 40.0)[0];

        assert!(texels(&zoomed) > texels(&plain) * 2.5);
        assert!((zoomed.size[1] - plain.size[1]).abs() < 1.0);
    }

    #[test]
    fn huge_text_is_scaled_up_from_the_largest_raster() {
        let mut scene: Scene = Scene::new();
        let quad: QuadInstance = scene.draw("H", Vec2::ZERO, 2000.0)[0];
        assert!(texels(&quad) <= MAX_GLYPH_PIXELS && quad.size[1] > 1000.0);
    }

    #[test]
    fn tiny_text_is_scaled_down_from_the_smallest_raster() {
        let mut scene: Scene = Scene::new();
        let quad: QuadInstance = scene.draw("H", Vec2::ZERO, 0.1)[0];
        assert!(quad.size[0] <= 0.2 && quad.size[1] <= 0.2);
    }

    #[test]
    fn a_bad_font_or_size_draws_nothing() {
        let mut scene: Scene = Scene::new();
        for size in [0.0, -5.0, f32::NAN, f32::INFINITY] {
            assert!(scene.draw("text", Vec2::ZERO, size).is_empty());
        }

        scene.font = scene.fonts.load(b"not a font");
        assert!(scene.draw("text", Vec2::ZERO, 20.0).is_empty());
        assert_eq!(scene.fonts.measure(scene.font, "text", 20.0), Vec2::ZERO);
    }

    #[test]
    fn a_full_atlas_starts_over_reusing_its_textures() {
        let mut scene: Scene = Scene::new();
        let alphabet: String = ('A'..='z').collect();
        let mut size: f32 = MAX_GLYPH_PIXELS;
        while scene.fonts.pages.len() <= MAX_PAGES {
            scene.draw(&alphabet, Vec2::ZERO, size);
            size -= 1.0;
        }
        let issued: u32 = scene.next_texture;

        scene.fonts.trim();
        assert!(scene.fonts.pages.is_empty());
        assert!(!scene.draw("A", Vec2::ZERO, 20.0).is_empty());
        assert_eq!(scene.next_texture, issued);
    }
}
