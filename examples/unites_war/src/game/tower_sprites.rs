//! One rendered tower per kind and army, drawn over the forest background
//! (which is exported without towers). The art and the heights of each
//! kind's cannon and health bar come from tools/build_tower_kinds.py.

use super::*;

include!("../../assets/torres/sprites.rs");

#[derive(Clone, Copy)]
pub(super) struct TowerSprites {
    /// By kind, in the order of TowerKind::ALL, then player and rival.
    towers: [[TextureId; 2]; TOWER_PNG.len()],
}

impl TowerSprites {
    pub(super) fn load(ctx: &mut dyn GameContext<Action>) -> Self {
        Self {
            towers: TOWER_PNG.map(|pair| pair.map(|png| ctx.load_texture_filtered(png, TextureFilter::Linear))),
        }
    }

    fn texture(&self, kind: TowerKind, faction: Faction) -> TextureId {
        self.towers[kind.index()][UnitesWar::faction_index(faction)]
    }

    /// The world rectangle the sprite of `faction`'s tower covers.
    pub(super) fn rect(faction: Faction) -> (Vec2, Vec2) {
        let (x, y, w, h) = TOWER_RECTS[UnitesWar::faction_index(faction)];
        (Vec2::new(x, y), Vec2::new(w, h))
    }

    /// The tower in the battle, with the camera at `camera`.
    pub(super) fn draw(
        &self,
        ctx: &mut dyn GameContext<Action>,
        kind: TowerKind,
        faction: Faction,
        camera: f32,
        scale: f32,
    ) {
        let (pos, size) = Self::rect(faction);
        ctx.draw_sprite_tinted(
            Vec2::new(pos.x - camera, pos.y) * scale,
            size * scale,
            self.texture(kind, faction),
            light::tint(),
        );
    }

    /// The player's version of `kind`, `height` pixels tall, with the tower's
    /// foot centred on `foot`.
    pub(super) fn draw_portrait(&self, ctx: &mut dyn GameContext<Action>, kind: TowerKind, foot: Vec2, height: f32) {
        let (pos, size) = Self::rect(Faction::Player);
        let k = height / size.y;
        let x = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH);
        let origin = foot - Vec2::new(x - pos.x, UnitesWar::ground_at(x) - pos.y) * k;
        ctx.draw_sprite(origin, size * k, self.texture(kind, Faction::Player));
    }
}

impl TowerKind {
    pub(super) fn index(self) -> usize {
        Self::ALL.iter().position(|kind| *kind == self).unwrap_or(0)
    }

    /// How high above the ground the cannon turns, at the tower's opening.
    pub(super) fn cannon_height(self) -> f32 {
        TOWER_HEIGHTS[self.index()].0
    }

    /// How high above the ground the health bar sits, clear of the tower.
    pub(super) fn bar_height(self) -> f32 {
        TOWER_HEIGHTS[self.index()].1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_size(bytes: &[u8]) -> (u32, u32) {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        (
            u32::from_be_bytes(bytes[16..20].try_into().unwrap()),
            u32::from_be_bytes(bytes[20..24].try_into().unwrap()),
        )
    }

    #[test]
    fn every_kind_has_a_sprite_for_each_army_matching_its_rectangle() {
        assert_eq!(TOWER_PNG.len(), TowerKind::ALL.len());
        assert_eq!(TOWER_HEIGHTS.len(), TowerKind::ALL.len());
        for pair in TOWER_PNG {
            for (side, bytes) in pair.iter().enumerate() {
                let (_, _, w, h) = TOWER_RECTS[side];
                assert_eq!(png_size(bytes), ((w * 2.0) as u32, (h * 2.0) as u32));
                assert_eq!(bytes[25], 6, "towers need an alpha channel");
            }
        }
        for faction in [Faction::Player, Faction::Enemy] {
            let (pos, size) = TowerSprites::rect(faction);
            let x = UnitesWar::castle_x(faction, WORLD_WIDTH);
            let ground = UnitesWar::ground_at(x);
            assert!(pos.x < x - CASTLE_WIDTH * 0.5 && pos.x + size.x > x + CASTLE_WIDTH * 0.5);
            assert!(pos.y < ground - 200.0 && pos.y + size.y > ground + 20.0);
            assert!(pos.x >= -1.0 && pos.x + size.x <= WORLD_WIDTH + 1.0);
        }
    }

    #[test]
    fn each_kind_has_its_own_heights_and_the_fortress_keeps_the_old_ones() {
        assert_eq!(TowerKind::Fortress.cannon_height(), 88.0);
        assert_eq!(TowerKind::Fortress.bar_height(), 170.0);
        assert!(TowerKind::Watchtower.cannon_height() > TowerKind::Fortress.cannon_height());
        for (i, kind) in TowerKind::ALL.into_iter().enumerate() {
            assert_eq!(kind.index(), i);
            assert!(kind.bar_height() > kind.cannon_height() + 40.0, "{}", kind.name());
            // The label over the bar stays below the top bar of the HUD.
            let x = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH);
            assert!(UnitesWar::ground_at(x) - kind.bar_height() - 11.0 > 40.0, "{}", kind.name());
        }
    }

    #[test]
    fn the_cannon_turns_at_its_own_kinds_opening() {
        for kind in TowerKind::ALL {
            for faction in [Faction::Player, Faction::Enemy] {
                let mut game = UnitesWar::new();
                game.clan.tower_kind = kind;
                game.clan.rival_tower_kind = kind;
                game.start_battle();
                let x = UnitesWar::castle_x(faction, WORLD_WIDTH);
                let pivot = game.cannon_pivot(faction, WORLD_WIDTH);
                assert_eq!(pivot.y, UnitesWar::ground_at(x) - kind.cannon_height());
            }
        }
    }
}
