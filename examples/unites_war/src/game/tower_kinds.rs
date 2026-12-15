//! The kinds of tower an army can raise, chosen with the hero before a
//! battle. They share the art; each trades health against its cannon. The
//! Fortaleza holds the numbers every other part of the game was balanced on.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TowerKind {
    /// Balanced: the tower the game was tuned around.
    #[default]
    Fortress,
    /// Thick walls and a slow cannon.
    Bastion,
    /// A tall lookout: reaches far and fires often, with light shot.
    Watchtower,
    /// Heavy, slow shells with a wide blast.
    Bombard,
    /// Moss mends its stones; its cannon is weaker.
    Sanctuary,
}

/// A tower kind's numbers at level 1, before upgrades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TowerStats {
    pub(super) health:       f32,
    /// Damage of one cannonball to everyone in its blast.
    pub(super) damage:       f32,
    /// Seconds between volleys.
    pub(super) reload:       f32,
    /// How far from the tower the cannon finds targets.
    pub(super) range:        f32,
    pub(super) blast_radius: f32,
    /// Health mended each second.
    pub(super) repair:       f32,
}

impl TowerKind {
    /// The kind's name in the saved profile.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Fortress => "fortaleza",
            Self::Bastion => "bastiao",
            Self::Watchtower => "atalaia",
            Self::Bombard => "bombarda",
            Self::Sanctuary => "santuario",
        }
    }

    pub(super) fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }

    pub(super) const ALL: [Self; 5] = [
        Self::Fortress,
        Self::Bastion,
        Self::Watchtower,
        Self::Bombard,
        Self::Sanctuary,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Fortress => "FORTALEZA DO CLA",
            Self::Bastion => "BASTIAO DE PEDRA",
            Self::Watchtower => "ATALAIA",
            Self::Bombard => "BOMBARDA",
            Self::Sanctuary => "SANTUARIO DO MUSGO",
        }
    }

    pub(super) fn description(self) -> &'static str {
        match self {
            Self::Fortress => "EQUILIBRADA. CANHAO DE FERRO",
            Self::Bastion => "MUITA VIDA. MORTEIRO LENTO QUE ARREMESSA PEDRAS",
            Self::Watchtower => "BALISTA DE LONGO ALCANCE E TIRO RAPIDO, POUCO DANO",
            Self::Bombard => "BOMBAS PESADAS, EXPLOSAO GRANDE, RECARGA LENTA",
            Self::Sanctuary => "SE REGENERA SOZINHA. MAGIA DE RAIZES MAIS FRACA",
        }
    }

    /// What the tower fires with; see tools/build_tower_weapons.py.
    pub(super) fn weapon_name(self) -> &'static str {
        match self {
            Self::Fortress => "CANHAO",
            Self::Bastion => "MORTEIRO",
            Self::Watchtower => "BALISTA",
            Self::Bombard => "BOMBARDA",
            Self::Sanctuary => "CAJADO DE RAIZES",
        }
    }

    pub(super) fn stats(self) -> TowerStats {
        let fortress = TowerStats {
            health:       CASTLE_MAX_HEALTH,
            damage:       cannons::CANNON_DAMAGE,
            reload:       cannons::CANNON_RELOAD,
            range:        CASTLE_ATTACK_RANGE,
            blast_radius: cannons::BLAST_RADIUS,
            repair:       0.0,
        };
        match self {
            Self::Fortress => fortress,
            Self::Bastion => TowerStats {
                health: 3_000.0,
                reload: 1.6,
                range: 220.0,
                ..fortress
            },
            Self::Watchtower => TowerStats {
                health: 1_700.0,
                damage: 14.0,
                reload: 0.9,
                range: 300.0,
                blast_radius: 45.0,
                ..fortress
            },
            Self::Bombard => TowerStats {
                health: 1_800.0,
                damage: 36.0,
                reload: 2.1,
                blast_radius: 75.0,
                ..fortress
            },
            Self::Sanctuary => TowerStats {
                health: 1_800.0,
                damage: 16.0,
                repair: 5.0,
                ..fortress
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_profile_key() {
        for kind in TowerKind::ALL {
            assert_eq!(TowerKind::from_key(kind.key()), Some(kind));
        }
        assert_eq!(TowerKind::from_key("musgo"), None);
    }

    #[test]
    fn the_fortress_keeps_the_original_numbers() {
        let stats = TowerKind::Fortress.stats();
        assert_eq!(stats.health, 2_000.0);
        assert_eq!(stats.damage, 20.0);
        assert_eq!(stats.reload, 1.25);
        assert_eq!(stats.range, 235.0);
        assert_eq!(stats.blast_radius, 55.0);
        assert_eq!(stats.repair, 0.0);
        assert_eq!(TowerKind::default(), TowerKind::Fortress);
    }

    #[test]
    fn every_kind_has_its_own_name_and_trade_off() {
        let fortress = TowerKind::Fortress.stats();
        for (i, kind) in TowerKind::ALL.into_iter().enumerate() {
            assert!(!kind.description().is_empty());
            assert!(TowerKind::ALL[..i].iter().all(|other| other.name() != kind.name()));
            assert!(kind.name().chars().all(UnitesWar::has_glyph));
            assert!(kind.description().chars().all(UnitesWar::has_glyph));
            if kind == TowerKind::Fortress {
                continue;
            }
            let stats = kind.stats();
            assert_ne!(stats, fortress);
            // Every kind is better at something and worse at something else.
            let better = stats.health > fortress.health
                || stats.damage > fortress.damage
                || stats.reload < fortress.reload
                || stats.range > fortress.range
                || stats.repair > fortress.repair;
            let worse = stats.health < fortress.health
                || stats.damage < fortress.damage
                || stats.reload > fortress.reload
                || stats.range < fortress.range;
            assert!(better && worse, "{} needs a trade-off", kind.name());
        }
    }

    #[test]
    fn each_army_raises_its_own_kind_and_it_survives_a_restart() {
        let mut game = UnitesWar::new();
        game.clan.tower_kind = TowerKind::Bastion;
        game.clan.rival_tower_kind = TowerKind::Watchtower;
        game.start_battle();
        let player = &game.sides[Faction::Player].castle;
        assert_eq!(player.kind, TowerKind::Bastion);
        assert_eq!(player.max_health, 3_000.0);
        assert_eq!(player.health, player.max_health);
        let enemy = &game.sides[Faction::Enemy].castle;
        assert_eq!(enemy.kind, TowerKind::Watchtower);
        assert_eq!(enemy.max_health, 1_700.0);
        assert_eq!(game.cannon_range(Faction::Enemy), 300.0);
        game.reset();
        assert_eq!(game.sides[Faction::Player].castle.kind, TowerKind::Bastion);
        assert_eq!(game.sides[Faction::Enemy].castle.kind, TowerKind::Watchtower);
    }

    #[test]
    fn a_battle_from_the_menu_draws_the_rival_tower() {
        let mut game = UnitesWar::new();
        let mut seen = Vec::new();
        for _ in 0..60 {
            game.launch_battle();
            assert_eq!(game.screen, ScreenState::Battle);
            let kind = game.sides[Faction::Enemy].castle.kind;
            assert_eq!(kind, game.clan.rival_tower_kind);
            if !seen.contains(&kind) {
                seen.push(kind);
            }
        }
        assert_eq!(seen.len(), TowerKind::ALL.len(), "every kind can be drawn");
    }

    #[test]
    fn the_watchtower_shoots_farther_and_the_bombard_harder() {
        let shoot = |kind: TowerKind, distance: f32| {
            let mut game = UnitesWar::new();
            game.clan.tower_kind = kind;
            game.start_battle();
            game.enemy_think_timer = 60.0;
            let x = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH) + distance;
            game.units.push(Unit::new(
                UnitKind::Brute,
                Faction::Enemy,
                Vec2::new(x, UnitesWar::ground_at(x) - 20.0),
            ));
            let health = game.units[0].health;
            game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
            if game.cannonballs.is_empty() {
                return None;
            }
            game.update_cannonballs(5.0, game.cannonballs.len());
            Some((health - game.units[0].health, game.sides[Faction::Player].castle.attack_cooldown))
        };
        assert_eq!(shoot(TowerKind::Fortress, 270.0), None);
        let (damage, reload) = shoot(TowerKind::Watchtower, 270.0).unwrap();
        assert_eq!(damage, 14.0);
        assert!((reload - 0.9).abs() < 0.001);
        let (damage, reload) = shoot(TowerKind::Bombard, 200.0).unwrap();
        assert_eq!(damage, 36.0);
        assert!((reload - 2.1).abs() < 0.001);
    }

    #[test]
    fn the_sanctuary_mends_itself_without_upgrades() {
        let mut game = UnitesWar::new();
        game.clan.tower_kind = TowerKind::Sanctuary;
        game.start_battle();
        game.sides[Faction::Player].castle.health = 1_000.0;
        game.update_tower_repairs(2.0);
        assert_eq!(game.sides[Faction::Player].castle.health, 1_010.0);
        assert!(game.buy_tower_upgrade(Faction::Player, TowerUpgrade::Repair));
        game.update_tower_repairs(1.0);
        assert_eq!(game.sides[Faction::Player].castle.health, 1_018.0);
        // The rival's fortress does not mend.
        game.sides[Faction::Enemy].castle.health = 1_000.0;
        game.update_tower_repairs(2.0);
        assert_eq!(game.sides[Faction::Enemy].castle.health, 1_000.0);
    }
}
