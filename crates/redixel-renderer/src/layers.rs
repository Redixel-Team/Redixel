//! The 2D queues of a frame, one per [`Layer`].

use redixel_core::{Blend, Camera2d, Layer};

use crate::quad::Batch2d;

/// What one layer draws, and the camera it draws through.
#[derive(Default)]
pub(crate) struct LayerQueue {
    pub(crate) layer:  Layer,
    pub(crate) camera: Option<Camera2d>,
    pub(crate) batch:  Batch2d,
}

/// Every layer drawn to so far, in drawing order, and the one draws go to now.
///
/// Layers are created on first use and kept, so each keeps the capacity its
/// batch grew to.
pub struct Layers {
    queues:  Vec<LayerQueue>,
    current: usize,
    blend:   Blend,
}

impl Layers {
    /// The batch of the selected layer.
    #[inline]
    pub fn batch(&mut self) -> &mut Batch2d {
        &mut self.queues[self.current].batch
    }

    /// How many pixels a unit of the selected layer covers.
    pub fn pixels_per_unit(&self) -> f32 {
        self.queues[self.current]
            .camera
            .map_or(1.0, |camera: Camera2d| camera.pixels_per_unit())
    }

    /// Sends the draws that follow to `layer`, until
    /// [`clear`](Self::clear) selects [`Layer::WORLD`] again.
    pub fn select(&mut self, layer: Layer) {
        if self.queues[self.current].layer != layer {
            self.current = self.position(layer);
            self.set_blend(self.blend);
        }
    }

    /// Sets how the draws that follow blend, on whichever layer, until
    /// [`clear`](Self::clear).
    pub fn set_blend(&mut self, blend: Blend) {
        self.blend = blend;
        self.batch().set_blend(blend);
    }

    /// Sets the camera `layer` is seen through.
    pub fn set_camera(&mut self, layer: Layer, camera: Option<Camera2d>) {
        let selected: Layer = self.queues[self.current].layer;
        let position: usize = self.position(layer);
        self.queues[position].camera = camera;
        self.current = self.position(selected);
    }

    /// Where `layer` sits among the queues, adding it if it is new.
    fn position(&mut self, layer: Layer) -> usize {
        match self
            .queues
            .binary_search_by_key(&layer, |queue: &LayerQueue| queue.layer)
        {
            Ok(position) => position,
            Err(position) => {
                self.queues.insert(
                    position,
                    LayerQueue {
                        layer,
                        ..LayerQueue::default()
                    },
                );
                position
            }
        }
    }

    /// Hands everything queued to `to` without copying it, along with the
    /// cameras, and takes back empty batches that keep their capacity.
    pub fn hand_over(&mut self, to: &mut Self) {
        to.queues.resize_with(self.queues.len(), LayerQueue::default);

        for (from, to) in self.queues.iter_mut().zip(&mut to.queues) {
            to.layer = from.layer;
            to.camera = from.camera;
            std::mem::swap(&mut from.batch, &mut to.batch);
        }

        to.current = self.current;
        self.clear();
    }

    /// Empties every layer and selects [`Layer::WORLD`] and [`Blend::Alpha`].
    /// Cameras stay.
    pub fn clear(&mut self) {
        for queue in &mut self.queues {
            queue.batch.clear();
        }
        self.current = self.position(Layer::WORLD);
        self.blend = Blend::default();
    }

    /// Closes every batch, ready to be drawn.
    pub(crate) fn finish(&mut self) {
        for queue in &mut self.queues {
            queue.batch.finish();
        }
    }

    /// The layers with something to draw, in drawing order.
    pub(crate) fn drawn(&self) -> impl Iterator<Item = &LayerQueue> {
        self.queues.iter().filter(|queue: &&LayerQueue| !queue.batch.is_empty())
    }
}

impl Default for Layers {
    fn default() -> Self {
        Self {
            queues:  vec![LayerQueue::default()],
            current: 0,
            blend:   Blend::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use redixel_math::{Color, Vec2};

    use super::*;

    fn rect(layers: &mut Layers, layer: Layer) {
        layers.select(layer);
        layers.batch().push_rect(Vec2::ZERO, Vec2::ONE, Color::WHITE);
    }

    fn drawn(layers: &Layers) -> Vec<(i16, usize)> {
        layers
            .drawn()
            .map(|queue: &LayerQueue| (queue.layer.0, queue.batch.quad_count()))
            .collect()
    }

    #[test]
    fn draws_land_in_the_world_unless_told_otherwise() {
        let mut layers: Layers = Layers::default();
        layers.batch().push_rect(Vec2::ZERO, Vec2::ONE, Color::WHITE);
        assert_eq!(drawn(&layers), vec![(0, 1)]);
    }

    #[test]
    fn layers_draw_in_ascending_order_whatever_order_they_are_used_in() {
        let mut layers: Layers = Layers::default();
        for layer in [Layer::UI, Layer(-5), Layer::WORLD, Layer(7), Layer(-5)] {
            rect(&mut layers, layer);
        }
        assert_eq!(drawn(&layers), vec![(-5, 2), (0, 1), (7, 1), (1000, 1)]);
    }

    #[test]
    fn setting_another_layers_camera_keeps_the_selected_layer() {
        let mut layers: Layers = Layers::default();
        layers.select(Layer::UI);
        layers.set_camera(Layer(-5), Some(Camera2d::default()));
        layers.batch().push_rect(Vec2::ZERO, Vec2::ONE, Color::WHITE);
        assert_eq!(drawn(&layers), vec![(1000, 1)]);
    }

    #[test]
    fn handing_over_moves_the_draws_and_keeps_the_cameras() {
        let (mut game, mut renderer): (Layers, Layers) = (Layers::default(), Layers::default());
        let camera: Camera2d = Camera2d::new(Vec2::new(3.0, 4.0));
        game.set_camera(Layer::WORLD, Some(camera));
        rect(&mut game, Layer::WORLD);
        rect(&mut game, Layer::UI);

        game.hand_over(&mut renderer);
        assert_eq!(drawn(&renderer), vec![(0, 1), (1000, 1)]);
        assert_eq!(drawn(&game), vec![]);

        renderer.clear();
        rect(&mut game, Layer(-1));
        game.hand_over(&mut renderer);
        assert_eq!(drawn(&renderer), vec![(-1, 1)]);

        let cameras: Vec<Option<Camera2d>> = renderer.queues.iter().map(|q: &LayerQueue| q.camera).collect();
        assert_eq!(cameras, vec![None, Some(camera), None]);
    }

    #[test]
    fn the_blend_follows_the_draws_across_layers() {
        let mut layers: Layers = Layers::default();
        let blends = |layers: &Layers| -> Vec<Blend> {
            layers
                .drawn()
                .map(|queue: &LayerQueue| queue.batch.runs[0].blend)
                .collect()
        };

        rect(&mut layers, Layer::WORLD);
        layers.set_blend(Blend::Additive);
        rect(&mut layers, Layer::UI);
        assert_eq!(blends(&layers), vec![Blend::Alpha, Blend::Additive]);

        layers.clear();
        rect(&mut layers, Layer::UI);
        assert_eq!(blends(&layers), vec![Blend::Alpha]);
    }

    #[test]
    fn clearing_selects_the_world_again() {
        let mut layers: Layers = Layers::default();
        rect(&mut layers, Layer::UI);
        layers.clear();
        layers.batch().push_rect(Vec2::ZERO, Vec2::ONE, Color::WHITE);
        assert_eq!(drawn(&layers), vec![(0, 1)]);
    }
}
