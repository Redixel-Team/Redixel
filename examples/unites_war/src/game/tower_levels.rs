//! Every number the tower's weapon and walls use, read from its kind (see
//! tower_kinds.rs) and the upgrades bought in the Torre tab during battle.
//!
//! It also keeps each tower kind's level, outside battle: every battle fought
//! with a tower, won or lost, banks XP for that kind (see profile.rs), and the
//! XP raises its level from 1 to [`MAX_TOWER_LEVEL`]. Each level past the first
//! is a point for the tower's skill tree (see skill_tree.rs). Kinds level apart.

use super::*;

/// The highest level a tower kind reaches.
pub(super) const MAX_TOWER_LEVEL: u32 = 20;

/// XP to climb from `level` to the next one.
pub(super) fn xp_to_next(level: u32) -> u32 {
    100 + 50 * (level.max(1) - 1)
}

/// Where a tower kind stands with `xp` banked in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct TowerLevel {
    pub(super) level:  u32,
    /// XP earned past the current level, and what the next one needs. Both
    /// are 0 at the highest level.
    pub(super) into:   u32,
    pub(super) needed: u32,
}

impl TowerLevel {
    pub(super) fn of(xp: u32) -> Self {
        let (mut level, mut left) = (1, xp);
        while level < MAX_TOWER_LEVEL && left >= xp_to_next(level) {
            left -= xp_to_next(level);
            level += 1;
        }
        if level == MAX_TOWER_LEVEL {
            return Self { level, into: 0, needed: 0 };
        }
        Self {
            level,
            into: left,
            needed: xp_to_next(level),
        }
    }

    /// From 0 to 1 through the current level; 1 at the highest.
    pub(super) fn progress(self) -> f32 {
        if self.needed == 0 {
            1.0
        } else {
            self.into as f32 / self.needed as f32
        }
    }

    /// Points for the skill tree: one for each level past the first.
    pub(super) fn skill_points(self) -> u32 {
        self.level - 1
    }

    /// The XP into the level and what it needs, or that the top was reached.
    pub(super) fn xp_text(self) -> String {
        if self.needed == 0 {
            "NIVEL MAXIMO".into()
        } else {
            format!("{} / {} XP", self.into, self.needed)
        }
    }
}

impl UnitesWar {
    pub(super) fn tower_kind(&self, faction: Faction) -> TowerKind {
        self.sides[faction].castle.kind
    }

    pub(super) fn cannon_damage(&self, faction: Faction) -> f32 {
        self.tower_kind(faction).stats().damage * (1.0 + self.skills(faction).damage)
    }

    pub(super) fn cannon_range(&self, faction: Faction) -> f32 {
        self.tower_kind(faction).stats().range + self.skills(faction).range
    }

    pub(super) fn cannon_reload(&self, faction: Faction) -> f32 {
        let speed = self.tower_level(faction, TowerUpgrade::AttackSpeed) as f32;
        self.tower_kind(faction).stats().reload / (1.0 + 0.2 * speed) * (1.0 - self.skills(faction).reload)
    }

    pub(super) fn blast_radius(&self, faction: Faction) -> f32 {
        let area = self.tower_level(faction, TowerUpgrade::BlastArea) as f32;
        self.tower_kind(faction).stats().blast_radius + 15.0 * area + self.skills(faction).blast
    }

    /// Health mended each second: the kind's own, the Repair upgrade and the
    /// skills'. Muralha viva triples it below half health.
    pub(super) fn repair_rate(&self, faction: Faction) -> f32 {
        let repair = self.tower_level(faction, TowerUpgrade::Repair) as f32;
        let skills = self.skills(faction);
        let rate = self.tower_kind(faction).stats().repair + 3.0 * repair + skills.repair;
        let castle = &self.sides[faction].castle;
        if skills.deep_repair && castle.health < castle.max_health * skills::DEEP_REPAIR_BELOW {
            rate * skills::DEEP_REPAIR_FACTOR
        } else {
            rate
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_need_more_xp_as_they_climb() {
        assert_eq!(TowerLevel::of(0), TowerLevel { level: 1, into: 0, needed: 100 });
        assert_eq!(TowerLevel::of(99).level, 1);
        assert_eq!(TowerLevel::of(100), TowerLevel { level: 2, into: 0, needed: 150 });
        assert_eq!(TowerLevel::of(260), TowerLevel { level: 3, into: 10, needed: 200 });
        assert!((TowerLevel::of(175).progress() - 0.5).abs() < 1e-6);
        assert_eq!(TowerLevel::of(175).xp_text(), "75 / 150 XP");
        let top = TowerLevel::of(1_000_000);
        assert_eq!((top.level, top.progress(), top.skill_points()), (MAX_TOWER_LEVEL, 1.0, MAX_TOWER_LEVEL - 1));
        assert_eq!(top.xp_text(), "NIVEL MAXIMO");
    }

    #[test]
    fn the_weapon_reads_its_kind_and_the_upgrades_stack_on_it() {
        let mut game = UnitesWar::new();
        game.clan.tower_kind = TowerKind::Bombard;
        game.start_battle();
        game.sides[Faction::Player].coins = 9_000.0;
        assert_eq!(game.cannon_damage(Faction::Player), 36.0);
        assert_eq!(game.cannon_range(Faction::Player), 235.0);
        assert!(game.buy_tower_upgrade(Faction::Player, TowerUpgrade::BlastArea));
        assert_eq!(game.blast_radius(Faction::Player), 90.0);
        assert!(game.buy_tower_upgrade(Faction::Player, TowerUpgrade::AttackSpeed));
        assert!((game.cannon_reload(Faction::Player) - 2.1 / 1.2).abs() < 0.001);
        // A tower's level alone changes nothing: only learned skills do.
        game.profile.towers[TowerKind::Bombard.index()].xp = 5_000;
        game.reset();
        assert_eq!(game.cannon_damage(Faction::Player), 36.0);
        assert_eq!(game.sides[Faction::Player].castle.max_health, 1_800.0);
    }
}
