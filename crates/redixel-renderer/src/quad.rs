//! The instanced 2D queue: rectangles and sprites as 32-byte quad instances,
//! triangles as indexed vertices, interleaved in submission order.
//!
//! Pure CPU data, so the runtime can fill it directly while the game renders
//! and hand it to the renderer without copying.

use std::mem::offset_of;

use redixel_core::{Blend, Rect, TextureId};
use redixel_math::{Color, Vec2};
use wgpu_types::{VertexAttribute, VertexFormat};

use crate::{
    geometry::{TRIANGLE_INDICES, triangle_vertices},
    shader::Vertex,
};

/// One rectangle or sprite for the instanced quad pipeline: 32 bytes, against
/// the 168 (four vertices and six indices) the indexed path spends on a quad.
///
/// `quad.wgsl` reads the fields in this order, with `color` and the UVs as
/// 16-bit unorms the vertex fetch widens. Colours are linear, where 8 bits
/// cannot tell dark shades apart, and UVs outside `[0, 1]` clamp to it.
/// Solid rectangles collapse `uv_min` and `uv_max` onto the white pixel's
/// texel, as the indexed path does.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct QuadInstance {
    pub position: [f32; 2],
    pub size:     [f32; 2],
    pub color:    [u16; 4],
    pub uv_min:   [u16; 2],
    pub uv_max:   [u16; 2],
}

impl QuadInstance {
    pub const ATTRIBUTES: [VertexAttribute; 5] = [
        VertexAttribute {
            format:          VertexFormat::Float32x2,
            offset:          offset_of!(QuadInstance, position) as u64,
            shader_location: 0,
        },
        VertexAttribute {
            format:          VertexFormat::Float32x2,
            offset:          offset_of!(QuadInstance, size) as u64,
            shader_location: 1,
        },
        VertexAttribute {
            format:          VertexFormat::Unorm16x4,
            offset:          offset_of!(QuadInstance, color) as u64,
            shader_location: 2,
        },
        VertexAttribute {
            format:          VertexFormat::Unorm16x2,
            offset:          offset_of!(QuadInstance, uv_min) as u64,
            shader_location: 3,
        },
        VertexAttribute {
            format:          VertexFormat::Unorm16x2,
            offset:          offset_of!(QuadInstance, uv_max) as u64,
            shader_location: 4,
        },
    ];

    pub fn new(position: Vec2, size: Vec2, color: Color, uv_min: [f32; 2], uv_max: [f32; 2]) -> Self {
        Self {
            position: [position.x, position.y],
            size:     [size.x, size.y],
            color:    color.to_array().map(unorm16),
            uv_min:   uv_min.map(unorm16),
            uv_max:   uv_max.map(unorm16),
        }
    }
}

/// `value` as the GPU's 16-bit unorm, rounded and clamped to `[0, 1]`.
fn unorm16(value: f32) -> u16 {
    (value * f32::from(u16::MAX) + 0.5) as u16
}

/// Whether a 2D run draws instanced quads or indexed triangles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    Quads,
    Triangles,
}

/// A contiguous stretch of one kind sharing one texture and blend: instance indices for
/// [`RunKind::Quads`], index-buffer indices for [`RunKind::Triangles`].
#[derive(Debug, Clone, Copy)]
pub struct Run2d {
    pub kind:    RunKind,
    pub texture: Option<TextureId>,
    pub blend:   Blend,
    pub start:   u32,
    pub end:     u32,
}

/// The 2D queue: rectangles and sprites as quad instances, triangles as
/// indexed vertices, and the runs that interleave them in submission order so
/// painter order survives the split.
#[derive(Default)]
pub struct Batch2d {
    pub(crate) vertices: Vec<Vertex>,
    pub(crate) indices:  Vec<u32>,
    pub(crate) quads:    Vec<QuadInstance>,
    pub(crate) runs:     Vec<Run2d>,
    blend:               Blend,
}

impl Batch2d {
    /// Sets how what is queued next blends, until [`clear`](Self::clear).
    pub fn set_blend(&mut self, blend: Blend) {
        self.blend = blend;
    }

    /// Queues a filled rectangle; see `SpriteBatch::draw_rect`.
    pub fn push_rect(&mut self, position: Vec2, size: Vec2, color: Color) {
        self.push_quad(QuadInstance::new(position, size, color, [0.0, 0.0], [0.0, 0.0]), None);
    }

    /// Queues a textured rectangle; see `SpriteBatch::draw_sprite`.
    pub fn push_sprite(&mut self, position: Vec2, size: Vec2, texture: TextureId, tint: Color) {
        self.push_quad(QuadInstance::new(position, size, tint, [0.0, 0.0], [1.0, 1.0]), Some(texture));
    }

    /// Queues every rectangle in `rects`; see `GameContext::draw_rects`.
    pub fn push_rects(&mut self, rects: &[Rect]) {
        self.push_quads(rects, None, [0.0, 0.0]);
    }

    /// Queues `texture` across every rectangle in `sprites`; see
    /// `GameContext::draw_sprites`.
    pub fn push_sprites(&mut self, sprites: &[Rect], texture: TextureId) {
        self.push_quads(sprites, Some(texture), [1.0, 1.0]);
    }

    /// Queues the part of a texture between `uv_min` and `uv_max`, as
    /// [`push_sprite`](Self::push_sprite) queues the whole of it.
    pub fn push_sprite_region(
        &mut self,
        position: Vec2,
        size: Vec2,
        texture: TextureId,
        uv_min: [f32; 2],
        uv_max: [f32; 2],
        tint: Color,
    ) {
        self.push_quad(QuadInstance::new(position, size, tint, uv_min, uv_max), Some(texture));
    }

    /// Queues a filled triangle; see `SpriteBatch::draw_triangle`.
    pub fn push_triangle(&mut self, p1: Vec2, p2: Vec2, p3: Vec2, color: Color) {
        self.push_triangle_vertices(triangle_vertices(p1, p2, p3, color), None);
    }

    fn push_quad(&mut self, quad: QuadInstance, texture: Option<TextureId>) {
        self.open_run(RunKind::Quads, texture);
        self.quads.push(quad);
    }

    fn push_quads(&mut self, rects: &[Rect], texture: Option<TextureId>, uv_max: [f32; 2]) {
        if rects.is_empty() {
            return;
        }

        self.open_run(RunKind::Quads, texture);
        self.quads.extend(
            rects
                .iter()
                .map(|r: &Rect| QuadInstance::new(r.position, r.size, r.color, [0.0, 0.0], uv_max)),
        );
    }

    fn push_triangle_vertices(&mut self, vertices: [Vertex; 3], texture: Option<TextureId>) {
        self.open_run(RunKind::Triangles, texture);
        let base: u32 = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&vertices);
        self.indices.extend(TRIANGLE_INDICES.iter().map(|i: &u32| base + i));
    }

    /// How far `kind`'s queue reaches: instances for quads, indices for triangles.
    fn reach(&self, kind: RunKind) -> u32 {
        match kind {
            RunKind::Quads => self.quads.len() as u32,
            RunKind::Triangles => self.indices.len() as u32,
        }
    }

    /// Makes the last run one of `kind`, `texture` and the current blend, opening a new one when
    /// it is not.
    ///
    /// The open run's `end` is left stale and only written when the run is
    /// closed, here or in [`finish`](Self::finish), so extending a run reads
    /// memory but stores nothing beyond the queued data itself.
    fn open_run(&mut self, kind: RunKind, texture: Option<TextureId>) {
        if self
            .runs
            .last()
            .is_some_and(|run: &Run2d| run.kind == kind && run.texture == texture && run.blend == self.blend)
        {
            return;
        }

        self.finish();
        let start: u32 = self.reach(kind);
        self.runs.push(Run2d {
            kind,
            texture,
            blend: self.blend,
            start,
            end: start,
        });
    }

    /// Closes the open run, making every run's `end` exact. Must run before
    /// the runs are read; idempotent.
    pub fn finish(&mut self) {
        let Some(kind) = self.runs.last().map(|run: &Run2d| run.kind) else {
            return;
        };
        let end: u32 = self.reach(kind);
        if let Some(run) = self.runs.last_mut() {
            run.end = end;
        }
    }

    /// Rectangles and sprites queued so far.
    pub fn quad_count(&self) -> usize {
        self.quads.len()
    }

    /// The queued rectangles and sprites, in submission order.
    pub fn quads(&self) -> &[QuadInstance] {
        &self.quads
    }

    /// Whether nothing at all is queued.
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Empties every queue, keeping their capacity, and resets the blend.
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
        self.quads.clear();
        self.runs.clear();
        self.blend = Blend::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(batch: &mut Batch2d, texture: Option<TextureId>) {
        match texture {
            Some(texture) => batch.push_sprite(Vec2::ZERO, Vec2::new(1.0, 1.0), texture, Color::WHITE),
            None => batch.push_rect(Vec2::ZERO, Vec2::new(1.0, 1.0), Color::WHITE),
        }
    }

    fn triangle(batch: &mut Batch2d) {
        batch.push_triangle(Vec2::ZERO, Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), Color::WHITE);
    }

    fn spans(batch: &mut Batch2d) -> Vec<(RunKind, u32, u32)> {
        batch.finish();
        batch.runs.iter().map(|r: &Run2d| (r.kind, r.start, r.end)).collect()
    }

    #[test]
    fn consecutive_quads_share_one_run() {
        let mut batch: Batch2d = Batch2d::default();
        rect(&mut batch, None);
        rect(&mut batch, None);
        rect(&mut batch, None);
        assert_eq!(spans(&mut batch), vec![(RunKind::Quads, 0, 3)]);
    }

    #[test]
    fn interleaving_preserves_submission_order() {
        let mut batch: Batch2d = Batch2d::default();
        rect(&mut batch, None);
        triangle(&mut batch);
        triangle(&mut batch);
        rect(&mut batch, None);
        assert_eq!(
            spans(&mut batch),
            vec![
                (RunKind::Quads, 0, 1),
                (RunKind::Triangles, 0, 6),
                (RunKind::Quads, 1, 2)
            ]
        );
        assert_eq!(batch.indices, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn texture_change_splits_quad_run() {
        let mut batch: Batch2d = Batch2d::default();
        rect(&mut batch, None);
        rect(&mut batch, Some(TextureId::new(0)));
        assert_eq!(spans(&mut batch), vec![(RunKind::Quads, 0, 1), (RunKind::Quads, 1, 2)]);
    }

    #[test]
    fn blend_change_splits_a_run_until_the_batch_is_cleared() {
        let mut batch: Batch2d = Batch2d::default();
        rect(&mut batch, None);
        batch.set_blend(Blend::Additive);
        rect(&mut batch, None);
        rect(&mut batch, None);
        assert_eq!(spans(&mut batch), vec![(RunKind::Quads, 0, 1), (RunKind::Quads, 1, 3)]);
        assert_eq!(batch.runs[1].blend, Blend::Additive);

        batch.clear();
        rect(&mut batch, None);
        assert_eq!(batch.runs[0].blend, Blend::Alpha);
    }

    #[test]
    fn regions_of_one_texture_share_one_run() {
        let mut batch: Batch2d = Batch2d::default();
        let texture: TextureId = TextureId::new(3);
        for i in 0..4 {
            let left: f32 = i as f32 / 4.0;
            batch.push_sprite_region(Vec2::ZERO, Vec2::ONE, texture, [left, 0.0], [left + 0.25, 1.0], Color::WHITE);
        }
        assert_eq!(spans(&mut batch), vec![(RunKind::Quads, 0, 4)]);
    }

    /// `quad.wgsl` keeps samples half a texel inside a quad's UVs, so the 16-bit
    /// UVs of a region's edges must land well within half a texel of the edge,
    /// for every edge of every texture up to the largest the GPUs allow.
    #[test]
    fn region_edges_survive_16_bit_uvs_within_half_a_texel() {
        for size in [1_u32, 3, 7, 64, 100, 1000, 2048, 4097, 8192, 16384] {
            let worst: f32 = (0..=size)
                .map(|edge: u32| {
                    let uv: f32 = edge as f32 / size as f32;
                    let stored: f32 = f32::from(unorm16(uv)) / f32::from(u16::MAX);
                    (stored * size as f32 - edge as f32).abs()
                })
                .fold(0.0, f32::max);
            assert!(worst < 0.25, "{size} pixels: an edge moves {worst} of a texel");
        }
    }

    #[test]
    fn rect_collapses_its_uvs_onto_the_white_texel() {
        let mut batch: Batch2d = Batch2d::default();
        batch.push_rect(Vec2::new(10.0, 20.0), Vec2::new(3.0, 4.0), Color::WHITE);

        let quad: QuadInstance = batch.quads[0];
        assert_eq!(quad.position, [10.0, 20.0]);
        assert_eq!(quad.size, [3.0, 4.0]);
        assert_eq!((quad.uv_min, quad.uv_max), ([0, 0], [0, 0]));
    }

    #[test]
    fn sprite_spans_the_whole_texture() {
        let mut batch: Batch2d = Batch2d::default();
        batch.push_sprite(Vec2::ZERO, Vec2::ONE, TextureId::new(1), Color::WHITE);

        let quad: QuadInstance = batch.quads[0];
        assert_eq!((quad.uv_min, quad.uv_max), ([0, 0], [u16::MAX; 2]));
    }

    #[test]
    fn color_rounds_to_unorm16() {
        let mut batch: Batch2d = Batch2d::default();
        batch.push_rect(Vec2::ZERO, Vec2::ONE, Color::RED.with_alpha(0.5));

        assert_eq!(batch.quads[0].color, [65535, 0, 0, 32768]);
    }

    #[test]
    fn every_srgb_shade_stays_distinct() {
        let mut batch: Batch2d = Batch2d::default();
        for shade in 0..=255 {
            batch.push_rect(Vec2::ZERO, Vec2::ONE, Color::from_rgba8(shade, shade, shade, 255));
        }

        assert!(
            batch
                .quads
                .windows(2)
                .all(|pair: &[QuadInstance]| pair[0].color[0] < pair[1].color[0])
        );
    }

    #[test]
    fn slices_queue_what_single_draws_would() {
        let rects: [Rect; 2] = [
            Rect::new(Vec2::new(1.0, 2.0), Vec2::new(3.0, 4.0), Color::RED),
            Rect::new(Vec2::new(5.0, 6.0), Vec2::new(7.0, 8.0), Color::BLUE.with_alpha(0.5)),
        ];
        let texture: TextureId = TextureId::new(1);

        let mut single: Batch2d = Batch2d::default();
        for r in &rects {
            single.push_rect(r.position, r.size, r.color);
        }
        for r in &rects {
            single.push_sprite(r.position, r.size, texture, r.color);
        }

        let mut sliced: Batch2d = Batch2d::default();
        sliced.push_rects(&rects);
        sliced.push_sprites(&rects, texture);

        assert_eq!(sliced.quads, single.quads);
        assert_eq!(spans(&mut sliced), spans(&mut single));
    }

    #[test]
    fn an_empty_slice_queues_nothing() {
        let mut batch: Batch2d = Batch2d::default();
        batch.push_rects(&[]);
        assert!(batch.is_empty());
    }

    #[test]
    fn quad_instance_is_32_bytes() {
        assert_eq!(std::mem::size_of::<QuadInstance>(), 32);
    }
}
