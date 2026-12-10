//! Orders: everything a commander can do in battle, for either army.
//!
//! The keyboard, the sidebar and hero bar clicks, and the enemy AI all reach
//! the battle through [`UnitesWar::issue`]. Each order is checked against that
//! army's own gold, XP and cooldowns, so the same rules hold whoever gives it.
//! An order is plain data, so a networked match can carry it to the host.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Order {
    Recruit(UnitKind),
    Research(Research),
    Tower(TowerUpgrade),
    /// A lightning strike on the ground at this x.
    Lightning(f32),
    /// A meteor on the ground at this x.
    Meteor(f32),
    /// The giant spider comes down at the army's base.
    Spider,
    SummonHero,
    /// The chief marches towards the rival tower.
    HeroAdvance,
    /// The chief walks back towards home.
    HeroRetreat,
    Fury,
    /// Takes one of the upgrades offered when the chief levels up.
    HeroUpgrade(usize),
}

impl Order {
    /// Choosing an upgrade is allowed while the battle is paused.
    fn allowed_while_paused(self) -> bool {
        matches!(self, Self::HeroUpgrade(_))
    }
}

impl UnitesWar {
    /// An order from the person at this screen, who commands the player's
    /// army. It is carried out at once.
    pub(super) fn command(&mut self, order: Order) -> bool {
        self.issue(Faction::Player, order)
    }

    /// Carries out `order` for `faction`'s army. Returns whether it happened;
    /// a refused order changes nothing.
    pub(super) fn issue(&mut self, faction: Faction, order: Order) -> bool {
        if self.state != BattleState::Playing || (self.clan.paused && !order.allowed_while_paused()) {
            return false;
        }

        match order {
            Order::Recruit(kind) if faction == Faction::Player => self.enqueue_player_recruit(kind),
            Order::Recruit(kind) => self.enqueue_recruit(faction, kind),
            Order::Research(research) => self.buy_faction_research(faction, research),
            Order::Tower(upgrade) => self.buy_tower_upgrade(faction, upgrade),
            Order::Lightning(x) | Order::Meteor(x) if !(0.0..=WORLD_WIDTH).contains(&x) => false,
            Order::Lightning(x) => self.cast_lightning(faction, Vec2::new(x, Self::ground_at(x) - 24.0)),
            Order::Meteor(x) => self.cast_meteor(faction, x),
            Order::Spider => self.cast_spider(faction),
            Order::SummonHero => self.summon_hero(faction, WORLD_WIDTH, WORLD_HEIGHT),
            Order::HeroAdvance => self.set_hero_direction(faction, 1.0),
            Order::HeroRetreat => self.set_hero_direction(faction, -1.0),
            Order::Fury => self.cast_fury(faction),
            Order::HeroUpgrade(index) => self.choose_hero_upgrade(faction, index),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn battle() -> UnitesWar {
        let mut game = UnitesWar::new();
        game.start_battle();
        game
    }

    #[test]
    fn the_enemy_spends_its_own_gold_through_orders() {
        let mut game = battle();
        game.sides[Faction::Enemy].coins = 1000.0;
        let player_coins = game.sides[Faction::Player].coins;
        assert!(game.issue(Faction::Enemy, Order::Recruit(UnitKind::Runner)));
        assert!(game.issue(Faction::Enemy, Order::Research(Research::Weapons)));
        assert!(game.issue(Faction::Enemy, Order::Tower(TowerUpgrade::Health)));
        let side = &game.sides[Faction::Enemy];
        assert_eq!(side.recruit_queue.len(), 1);
        assert_eq!(side.research[Research::Weapons.index()], 1);
        assert_eq!(side.castle.upgrades[TowerUpgrade::Health.index()], 1);
        assert!(side.coins < 1000.0);
        assert_eq!(game.sides[Faction::Player].coins, player_coins, "the player pays nothing");
        assert!(
            !game.issue(Faction::Enemy, Order::Recruit(UnitKind::Brute)),
            "locked without XP"
        );
    }

    #[test]
    fn spells_hit_only_the_other_army_and_use_the_casters_cooldown() {
        for caster in [Faction::Player, Faction::Enemy] {
            let rival = caster.opposite();
            let mut game = battle();
            game.clan.experience = [METEOR_UNLOCK_XP; 2];
            let x = 1200.0;
            game.units.push(Unit::new(UnitKind::Brute, rival, Vec2::new(x, 0.0)));
            game.units
                .push(Unit::new(UnitKind::Brute, caster, Vec2::new(x + 10.0, 0.0)));
            game.align_forest_units();
            let full = UnitKind::Brute.stats().health;

            assert!(game.issue(caster, Order::Lightning(x)), "{caster:?}");
            assert_eq!(game.units[0].health, full - SPELL_DAMAGE, "{caster:?}");
            assert_eq!(game.units[1].health, full, "{caster:?}: spares its own");
            assert!(game.sides[caster].lightning_cooldown > 0.0);
            assert_eq!(game.sides[rival].lightning_cooldown, 0.0);
            assert!(!game.issue(caster, Order::Lightning(x)), "{caster:?}: recharging");

            assert!(game.issue(caster, Order::Meteor(x)), "{caster:?}");
            assert_eq!(game.units[0].health, full - SPELL_DAMAGE - METEOR_DAMAGE, "{caster:?}");
            assert_eq!(game.units[1].health, full, "{caster:?}: spares its own");
            assert_eq!(game.sides[caster].meteor_cooldown, METEOR_COOLDOWN);
            assert_eq!(game.sides[rival].meteor_cooldown, 0.0);
        }
    }

    #[test]
    fn the_meteor_damages_only_the_rival_tower() {
        for caster in [Faction::Player, Faction::Enemy] {
            let mut game = battle();
            game.clan.experience = [METEOR_UNLOCK_XP; 2];
            let rival = caster.opposite();
            let (own, other) = (game.sides[caster].castle.health, game.sides[rival].castle.health);
            assert!(game.issue(caster, Order::Meteor(UnitesWar::castle_x(rival, WORLD_WIDTH))));
            assert_eq!(game.sides[rival].castle.health, other - METEOR_TOWER_DAMAGE, "{caster:?}");
            assert_eq!(game.sides[caster].castle.health, own, "{caster:?}");
        }
    }

    #[test]
    fn orders_wait_for_a_running_battle() {
        let mut game = battle();
        game.clan.paused = true;
        assert!(!game.command(Order::Recruit(UnitKind::Runner)));
        assert!(!game.command(Order::Lightning(800.0)));
        game.clan.paused = false;
        assert!(!game.command(Order::Lightning(-5.0)), "outside the world");
        game.state = BattleState::Defeat;
        assert!(!game.command(Order::Recruit(UnitKind::Runner)));
        assert!(game.sides[Faction::Player].recruit_queue.is_empty());
    }

    /// Both chiefs on the field, `gap` apart and facing each other.
    fn chiefs(kind: HeroKind, gap: f32) -> UnitesWar {
        let mut game = battle();
        game.clan.hero_kind = kind;
        game.clan.rival_hero_kind = kind;
        game.clan.experience = [HERO_UNLOCK_XP; 2];
        assert!(game.command(Order::SummonHero));
        assert!(game.issue(Faction::Enemy, Order::SummonHero));
        game.hero_mut(Faction::Player).pos.x = 1000.0;
        game.hero_mut(Faction::Enemy).pos.x = 1000.0 + gap;
        game.align_forest_units();
        game
    }

    fn fly(game: &mut UnitesWar, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            let active = game.arrows.len();
            game.update_arrows(1.0 / 60.0, WORLD_WIDTH, active);
        }
    }

    #[test]
    fn each_army_summons_and_steers_its_own_chief() {
        let mut game = battle();
        game.clan.experience = [HERO_UNLOCK_XP; 2];
        assert!(game.issue(Faction::Enemy, Order::SummonHero));
        let enemy = game.hero(Faction::Enemy);
        assert!(enemy.alive());
        assert_eq!(enemy.pos.x, UnitesWar::spawn_x(Faction::Enemy, WORLD_WIDTH));
        assert!(!game.hero(Faction::Player).summoned, "the player's chief stays home");
        assert!(!game.issue(Faction::Enemy, Order::SummonHero), "only one chief per army");
        assert!(game.issue(Faction::Enemy, Order::HeroRetreat));
        assert_eq!(game.hero(Faction::Enemy).move_direction, -1.0);
        assert!(!game.command(Order::HeroRetreat), "the player has no chief out");
    }

    #[test]
    fn the_enemy_chief_marches_left_and_walks_home_to_its_tower() {
        let mut game = battle();
        game.clan.experience = [HERO_UNLOCK_XP; 2];
        game.issue(Faction::Enemy, Order::SummonHero);
        let start = game.hero(Faction::Enemy).pos.x;
        game.update_hero_movement(Faction::Enemy, 1.0, WORLD_WIDTH, WORLD_HEIGHT);
        let marched = game.hero(Faction::Enemy).pos.x;
        assert!((start - marched - HERO_MOVE_SPEED).abs() < 0.001, "{start} -> {marched}");
        game.issue(Faction::Enemy, Order::HeroRetreat);
        game.update_hero_movement(Faction::Enemy, 100.0, WORLD_WIDTH, WORLD_HEIGHT);
        let hero = game.hero(Faction::Enemy);
        assert!(hero.in_castle && !hero.alive());
        assert_eq!(hero.pos.x, UnitesWar::castle_x(Faction::Enemy, WORLD_WIDTH));
    }

    #[test]
    fn chiefs_shoot_each_other_and_earn_their_own_xp() {
        for kind in HeroKind::ALL {
            let mut game = chiefs(kind, HERO_RANGE * 0.8);
            for faction in [Faction::Player, Faction::Enemy] {
                assert!(game.hero_in_combat(faction, WORLD_WIDTH), "{kind:?} {faction:?}");
                assert!(game.fire_hero(faction, WORLD_WIDTH), "{kind:?} {faction:?}");
            }
            fly(&mut game, 1.5);
            for faction in [Faction::Player, Faction::Enemy] {
                let hero = game.hero(faction);
                assert!(hero.health < hero.max_health, "{kind:?} {faction:?} was hit");
                assert!(game.sides[faction].growth.xp > 0.0, "{kind:?} {faction:?} earned XP");
            }
        }
    }

    #[test]
    fn the_enemy_chief_shoots_the_player_tower_from_its_side() {
        let mut game = battle();
        game.clan.experience = [HERO_UNLOCK_XP; 2];
        game.issue(Faction::Enemy, Order::SummonHero);
        let tower = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH);
        game.hero_mut(Faction::Enemy).pos.x = tower + HERO_RANGE * 0.5;
        assert!(game.rival_castle_in_hero_range(Faction::Enemy, WORLD_WIDTH));
        game.hero_mut(Faction::Enemy).pos.x = tower - 10.0;
        assert!(!game.rival_castle_in_hero_range(Faction::Enemy, WORLD_WIDTH), "it is behind");
    }

    #[test]
    fn spells_and_fury_belong_to_each_chief() {
        let mut game = chiefs(HeroKind::Archer, 400.0);
        game.clan.experience = [METEOR_UNLOCK_XP; 2];
        let x = game.hero(Faction::Enemy).pos.x;
        assert!(game.command(Order::Lightning(x)));
        assert_eq!(game.hero(Faction::Enemy).health, HERO_MAX_HEALTH - SPELL_DAMAGE);
        assert_eq!(game.hero(Faction::Player).health, game.hero(Faction::Player).max_health);

        assert!(game.issue(Faction::Enemy, Order::Fury));
        assert!(game.sides[Faction::Enemy].fury_time > 0.0);
        assert_eq!(game.sides[Faction::Player].fury_time, 0.0);
        assert!(game.command(Order::Fury));

        let x = game.hero(Faction::Player).pos.x;
        assert!(game.issue(Faction::Enemy, Order::Meteor(x)));
        let player = game.hero(Faction::Player);
        assert!(
            player.health < player.max_health,
            "the enemy's meteor lands on the player's chief"
        );
        assert_eq!(game.hero(Faction::Enemy).health, HERO_MAX_HEALTH - SPELL_DAMAGE);
    }

    #[test]
    fn the_army_that_downs_a_chief_takes_gold_and_xp_once() {
        let mut game = chiefs(HeroKind::Archer, 400.0);
        let bounty = CHIEF_BOUNTY + CHIEF_BOUNTY_PER_LEVEL;
        let (coins, xp, reputation) =
            (game.sides[Faction::Player].coins, game.clan.experience[0], game.clan.reputation);
        game.apply_hero_damage(Faction::Enemy, HERO_MAX_HEALTH * 2.0, 0.1);
        game.collect_defeated_units();
        assert_eq!(game.sides[Faction::Player].coins, coins + bounty);
        assert_eq!(game.clan.experience[0], xp + bounty * 4.0);
        assert_eq!(game.clan.reputation, reputation + CHIEF_REPUTATION);
        assert!(game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::Coin), "the coins ring");
        game.collect_defeated_units();
        assert_eq!(game.sides[Faction::Player].coins, coins + bounty, "paid once");

        let (coins, xp) = (game.sides[Faction::Enemy].coins, game.clan.experience[1]);
        game.sides[Faction::Player].growth.level = 3;
        game.apply_hero_damage(Faction::Player, HERO_MAX_HEALTH * 2.0, 0.1);
        game.collect_defeated_units();
        let bounty = CHIEF_BOUNTY + CHIEF_BOUNTY_PER_LEVEL * 3.0;
        assert_eq!(
            game.sides[Faction::Enemy].coins,
            coins + bounty,
            "a stronger chief is worth more"
        );
        assert_eq!(game.clan.experience[1], xp + bounty * 4.0);
    }

    #[test]
    fn a_chief_that_walks_home_pays_nothing() {
        let mut game = chiefs(HeroKind::Archer, 400.0);
        let coins = game.sides[Faction::Player].coins;
        game.issue(Faction::Enemy, Order::HeroRetreat);
        game.update_hero_movement(Faction::Enemy, 100.0, WORLD_WIDTH, WORLD_HEIGHT);
        assert!(game.hero(Faction::Enemy).in_castle);
        game.collect_defeated_units();
        assert_eq!(game.sides[Faction::Player].coins, coins);
    }

    #[test]
    fn a_fallen_enemy_chief_returns_on_its_own_timer() {
        let mut game = chiefs(HeroKind::Archer, 400.0);
        game.apply_hero_damage(Faction::Enemy, HERO_MAX_HEALTH * 2.0, 0.1);
        game.update_clan(HERO_RETURN_COOLDOWN + 0.1);
        let enemy = game.hero(Faction::Enemy);
        assert!(!enemy.summoned && enemy.health == enemy.max_health, "ready to be called again");
        assert!(game.hero(Faction::Player).alive(), "the player's chief fights on");
    }

    #[test]
    fn the_chiefs_test_brings_two_different_chiefs_to_a_fight() {
        let mut game = UnitesWar::new();
        game.start_chiefs_test();
        assert!(game.hero(Faction::Player).alive() && game.hero(Faction::Enemy).alive());
        assert_ne!(game.hero_kind(Faction::Player), game.hero_kind(Faction::Enemy));
        for _ in 0..600 {
            game.step_battle(1.0 / 60.0);
        }
        let hurt = |faction| game.hero(faction).health < game.hero(faction).max_health;
        assert!(hurt(Faction::Player) || hurt(Faction::Enemy), "they met and fought");
        assert!(game.units.is_empty(), "nobody else joined");
    }

    #[test]
    fn the_battle_steps_only_while_it_runs() {
        let mut game = UnitesWar::new();
        game.step_battle(0.5);
        assert_eq!(game.clan.elapsed, 0.0, "not in the menu");
        game.start_battle();
        game.step_battle(0.5);
        assert_eq!(game.clan.elapsed, 0.5);
        game.clan.paused = true;
        game.step_battle(0.5);
        assert_eq!(game.clan.elapsed, 0.5, "paused");
    }
}
