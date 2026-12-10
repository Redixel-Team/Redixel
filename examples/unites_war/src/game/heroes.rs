//! The heroes a player can lead, chosen with the difficulty before a battle.
//! Both share the hero's numbers (health, damage, range, speed, cooldown) and
//! upgrades; they differ in how a shot travels. See fire_hero in mod.rs.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum HeroKind {
    /// Vigia da Mata: arrows in an arc, aimed where the target will be. They
    /// miss when it changes pace.
    #[default]
    Archer,
    /// Mago das Cinzas: slower fireballs that follow their target.
    Mage,
}

impl HeroKind {
    pub(super) const ALL: [Self; 2] = [Self::Archer, Self::Mage];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Archer => "VIGIA DA MATA",
            Self::Mage => "MAGO DAS CINZAS",
        }
    }

    pub(super) fn description(self) -> &'static str {
        match self {
            Self::Archer => "FLECHAS RAPIDAS QUE PODEM ERRAR",
            Self::Mage => "BOLAS DE FOGO QUE SEGUEM O ALVO",
        }
    }

    /// Where a shot leaves, from the hero's centre while facing right: the
    /// nocked arrow's tip, or the head of the raised staff at the swing's
    /// impact frame.
    pub(super) fn release(self) -> Vec2 {
        match self {
            Self::Archer => HERO_ARROW_RELEASE,
            Self::Mage => Vec2::new(22.0, -24.0),
        }
    }

    /// The attack's length before upgrades. A long authored swing plays
    /// faster, so it never outlasts the cooldown.
    pub(super) fn attack_animation(self) -> f32 {
        character_sprites::hero_attack_seconds(self).min(HERO_ATTACK_COOLDOWN * 0.9)
    }

    /// Part of the attack animation before the shot leaves.
    pub(super) fn hit_fraction(self) -> f32 {
        character_sprites::hero_hit_fraction(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fight(kind: HeroKind) -> UnitesWar {
        let mut game = UnitesWar::new();
        game.clan.hero_kind = kind;
        game.start_battle();
        game.clan.experience[0] = HERO_UNLOCK_XP;
        game.summon_hero(Faction::Player, WORLD_WIDTH, WORLD_HEIGHT);
        game.sides[Faction::Player].hero.pos.x = 400.0;
        game.units.push(Unit::new(
            UnitKind::Guard,
            Faction::Enemy,
            Vec2::new(500.0, UnitesWar::ground_at(500.0) - 24.0),
        ));
        game
    }

    #[test]
    fn the_chosen_hero_survives_a_restart() {
        let mut game = UnitesWar::new();
        game.clan.hero_kind = HeroKind::Mage;
        game.start_battle();
        game.reset();
        assert_eq!(game.clan.hero_kind, HeroKind::Mage);
    }

    #[test]
    fn both_heroes_share_their_numbers_and_fit_the_cooldown() {
        for kind in HeroKind::ALL {
            let game = fight(kind);
            assert_eq!(game.sides[Faction::Player].hero.max_health, HERO_MAX_HEALTH);
            assert!(kind.attack_animation() <= HERO_ATTACK_COOLDOWN * 0.9);
            assert!((0.0..1.0).contains(&kind.hit_fraction()));
        }
    }

    #[test]
    fn the_mage_throws_a_fireball_that_follows_a_target_changing_pace() {
        let mut game = fight(HeroKind::Mage);
        assert!(game.fire_hero(Faction::Player, WORLD_WIDTH));
        assert_eq!(game.arrows.len(), 1);
        assert_eq!(game.arrows[0].look, ArrowLook::Fireball);
        assert!(game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::Fireball));
        let health = game.units[0].health;
        // The guard turns back after the release: an aimed arrow would miss.
        for _ in 0..90 {
            game.units[0].pos.x += 0.6;
            let active = game.arrows.len();
            game.update_arrows(1.0 / 60.0, WORLD_WIDTH, active);
        }
        assert!(game.arrows.is_empty());
        assert!((health - game.units[0].health - HERO_DAMAGE).abs() < 0.001);
        assert!(game.sides[Faction::Player].growth.xp > 0.0, "fireball damage earns hero XP");
    }

    #[test]
    fn a_fireball_whose_target_falls_burns_out_harmlessly() {
        let mut game = fight(HeroKind::Mage);
        game.fire_hero(Faction::Player, WORLD_WIDTH);
        game.units[0].health = 0.0;
        for _ in 0..90 {
            let active = game.arrows.len();
            game.update_arrows(1.0 / 60.0, WORLD_WIDTH, active);
        }
        assert!(game.arrows.is_empty());
        assert_eq!(game.sides[Faction::Player].growth.xp, 0.0);
    }

    #[test]
    fn the_archer_still_looses_arrows() {
        let mut game = fight(HeroKind::Archer);
        assert!(game.fire_hero(Faction::Player, WORLD_WIDTH));
        assert_eq!(game.arrows[0].look, ArrowLook::Hero);
    }
}
