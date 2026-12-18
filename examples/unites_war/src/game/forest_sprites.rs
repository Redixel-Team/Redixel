use super::*;

include!("../../assets/cenario/floresta/tiles.rs");

/// Texels per world unit in the exported tiles.
const PIXELS_PER_UNIT: f32 = 2.0;
/// World units from the top of the sky to just below the treeline.
const PREVIEW_HEIGHT: f32 = 300.0;

/// The night render of the same scene and framing.
mod night {
    include!("../../assets/cenario/floresta_noite/tiles.rs");
    pub(super) const LAYOUT: [f32; 4] = [MAP_WIDTH, MAP_HEIGHT, TILE_WIDTH, BLEED];
    pub(super) const PNG: [&[u8]; 3] = TILE_PNG;
}

/// The background tiles of each stage, by `Stage::index`.
const STAGE_PNG: [[&[u8]; 3]; Stage::ALL.len()] = [TILE_PNG, night::PNG];

#[derive(Clone, Copy)]
pub(super) struct ForestSprites {
    tiles: [[TextureId; TILE_PNG.len()]; Stage::ALL.len()],
}

impl ForestSprites {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        debug_assert_eq!(MAP_WIDTH, WORLD_WIDTH);
        debug_assert_eq!(MAP_HEIGHT, WORLD_HEIGHT);
        debug_assert_eq!(night::LAYOUT, [MAP_WIDTH, MAP_HEIGHT, TILE_WIDTH, BLEED]);
        Self {
            tiles: STAGE_PNG.map(|stage| stage.map(|png| ctx.load_texture_filtered(png, TextureFilter::Linear))),
        }
    }

    /// `stage`'s sky and treeline where the sun or moon stands, at the right
    /// of the first tile, filling `size` at its aspect, for the stage's card.
    pub(super) fn draw_preview(&self, ctx: &mut dyn GameContext<Action>, stage: Stage, pos: Vec2, size: Vec2) {
        let region = Self::preview_region(size);
        ctx.draw_sprite_region(pos, size, self.tiles[stage.index()][0], region, Color::WHITE);
    }

    fn preview_region(size: Vec2) -> TextureRegion {
        let tile = (TILE_WIDTH + 2.0 * BLEED) * PIXELS_PER_UNIT;
        let height = PREVIEW_HEIGHT * PIXELS_PER_UNIT;
        let width = (height * size.x / size.y).min(tile).round();
        TextureRegion::new((tile - width) as u32, 0, width as u32, height as u32)
    }

    fn tile_bounds(index: usize) -> (f32, f32) {
        let start = index as f32 * TILE_WIDTH - BLEED;
        (start, start + TILE_WIDTH + 2.0 * BLEED)
    }

    fn visible(index: usize, camera: f32, visible_width: f32) -> bool {
        let (start, end) = Self::tile_bounds(index);
        end > camera && start < camera + visible_width
    }

    pub(super) fn draw(&self, ctx: &mut dyn GameContext<Action>, stage: Stage, camera: f32, width: f32, height: f32) {
        let scale = UnitesWar::view_scale(width, height);
        // Extend the soil below the exported map in windows taller than 16:9.
        ctx.clear_color(stage.soil());
        for (index, texture) in self.tiles[stage.index()].iter().enumerate() {
            if !Self::visible(index, camera, width / scale) {
                continue;
            }
            let (start, end) = Self::tile_bounds(index);
            // Overlapping edge pixels come from one render, so linear filtering
            // cannot expose a crack when the camera falls between game pixels.
            ctx.draw_sprite(
                Vec2::new((start - camera) * scale, 0.0),
                Vec2::new(end - start, MAP_HEIGHT) * scale,
                *texture,
            );
        }
    }
}

impl UnitesWar {
    pub(super) fn start_map_test(&mut self) {
        self.start_runner_test();
        self.clan.camera = 0.0;
        self.clan.notice = "TESTE DA FLORESTA: SETAS MOVEM A CAMERA | ESPACO PAUSA | F7 REINICIA".into();
        self.clan.notice_time = 10.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_tiles_cover_the_world_with_matching_scale_and_filter_bleed() {
        assert_eq!(MAP_WIDTH, WORLD_WIDTH);
        assert_eq!(MAP_HEIGHT, WORLD_HEIGHT);
        assert_eq!(TILE_WIDTH * TILE_PNG.len() as f32, WORLD_WIDTH);
        assert!(ForestSprites::tile_bounds(0).0 <= 0.0);
        assert!(ForestSprites::tile_bounds(TILE_PNG.len() - 1).1 >= WORLD_WIDTH);
        assert_eq!(night::LAYOUT, [MAP_WIDTH, MAP_HEIGHT, TILE_WIDTH, BLEED]);
        for (index, bytes) in STAGE_PNG.iter().flat_map(|tiles| tiles.iter().enumerate()) {
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
            let width = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
            let height = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
            assert_eq!(width as f32, (TILE_WIDTH + 2.0 * BLEED) * PIXELS_PER_UNIT);
            assert_eq!(height as f32, MAP_HEIGHT * PIXELS_PER_UNIT);
            assert!(width <= 2048 && height <= 2048, "Keep WebGPU's baseline texture limit");
            assert_eq!(bytes[25], 2, "Backgrounds must be opaque RGB");
            if index > 0 {
                let previous_end = ForestSprites::tile_bounds(index - 1).1;
                assert_eq!(previous_end - ForestSprites::tile_bounds(index).0, 2.0 * BLEED);
            }
        }
    }

    #[test]
    fn camera_culling_keeps_the_tiles_on_both_sides_of_a_seam_at_every_resolution() {
        for (width, height) in [(960.0, 540.0), (1280.0, 720.0), (1366.0, 768.0), (1920.0, 1080.0)] {
            let visible = width / UnitesWar::view_scale(width, height);
            for camera in [0.0, 799.5, WORLD_WIDTH - visible] {
                for offset in [0.0, visible / 2.0, visible - 0.01] {
                    let x = camera + offset;
                    assert!((0..TILE_PNG.len()).any(|index| {
                        let (start, end) = ForestSprites::tile_bounds(index);
                        ForestSprites::visible(index, camera, visible) && x >= start && x <= end
                    }));
                }
            }
        }
        assert!(!ForestSprites::visible(2, 0.0, 960.0));
        assert!(!ForestSprites::visible(0, 1440.0, 960.0));
    }

    #[test]
    fn restarts_keep_the_map_loaded_for_normal_and_test_battles() {
        let mut game = UnitesWar::new();
        let tiles = std::array::from_fn(|stage| std::array::from_fn(|index| TextureId::new((100 + 10 * stage + index) as u32)));
        game.forest_sprites = Some(ForestSprites { tiles });
        for restart in [
            UnitesWar::start_map_test,
            UnitesWar::start_battle,
            UnitesWar::start_runner_test,
        ] {
            restart(&mut game);
            assert_eq!(game.forest_sprites.unwrap().tiles, tiles);
            assert_eq!(game.screen, ScreenState::Battle);
        }
    }

    #[test]
    fn stage_previews_crop_the_sky_inside_the_first_tile() {
        for size in [Vec2::new(300.0, 120.0), Vec2::new(200.0, 160.0), Vec2::new(900.0, 100.0)] {
            let region = ForestSprites::preview_region(size);
            assert!(region.x + region.width <= ((TILE_WIDTH + 2.0 * BLEED) * PIXELS_PER_UNIT) as u32);
            assert!(region.height as f32 <= MAP_HEIGHT * PIXELS_PER_UNIT);
            if size.x / size.y < 4.0 {
                let aspect = region.width as f32 / region.height as f32;
                assert!((aspect - size.x / size.y).abs() < 0.01);
            }
        }
    }
}
