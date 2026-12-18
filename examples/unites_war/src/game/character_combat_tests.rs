use super::*;

fn duel(kind: UnitKind) -> UnitesWar {
    let mut game = UnitesWar::new();
    game.start_battle();
    game.units.push(Unit::new(kind, Faction::Player, Vec2::new(500.0, 0.0)));
    game.units
        .push(Unit::new(UnitKind::Guard, Faction::Enemy, Vec2::new(525.0, 0.0)));
    game.units[0].attack_cooldown = 0.0;
    game.units[1].attack_cooldown = 10.0;
    game
}

#[test]
fn melee_troops_deal_damage_once_at_the_authored_impact_frame() {
    for kind in [UnitKind::Runner, UnitKind::Guard, UnitKind::Brute, UnitKind::Knight, UnitKind::Dragon] {
        let mut game = duel(kind);
        let health = game.units[1].health;
        game.update_units(0.0, WORLD_WIDTH);
        assert_eq!(game.units[1].health, health);
        assert!(game.effects.is_empty());
        let windup = game.units[0].attack_duration * character_sprites::hit_fraction(kind);
        game.update_units(windup - 0.01, WORLD_WIDTH);
        assert_eq!(game.units[1].health, health);
        game.update_units(0.011, WORLD_WIDTH);
        assert_eq!(game.units[1].health, health - kind.stats().damage);
        assert_eq!(game.effects.len(), 1);
        assert!(game.units[0].pending_attack.is_none());
        game.update_units(0.01, WORLD_WIDTH);
        assert_eq!(game.units[1].health, health - kind.stats().damage);
        assert!(!game.units[0].moving, "Recovery keeps planted feet still");
    }
}

#[test]
fn an_attack_cancels_if_the_target_leaves_range() {
    let mut game = duel(UnitKind::Archer);
    game.update_units(0.0, WORLD_WIDTH);
    let health = game.units[1].health;
    game.units[1].pos.x = 1000.0;
    game.update_units(0.6, WORLD_WIDTH);
    assert_eq!(game.units[1].health, health);
    assert!(game.effects.is_empty());
    assert!(game.units[0].pending_attack.is_none());
    assert_eq!(game.units[0].attack_animation, 0.0);
    assert!(game.units[0].moving);
}

#[test]
fn removing_a_target_during_windup_does_not_damage_an_ally_at_its_old_index() {
    let mut game = duel(UnitKind::Guard);
    game.units
        .push(Unit::new(UnitKind::Guard, Faction::Player, Vec2::new(475.0, 0.0)));
    game.units
        .push(Unit::new(UnitKind::Guard, Faction::Enemy, Vec2::new(530.0, 0.0)));
    game.units[3].attack_cooldown = 10.0;
    game.update_units(0.0, WORLD_WIDTH);
    game.units[1].health = 0.0;
    game.collect_defeated_units();
    let ally_health = game.units[1].health;
    // The next enemy enters the gap left by the defeated front unit.
    game.units[2].pos.x = 530.0;
    let enemy_health = game.units[2].health;
    let windup = game.units[0].attack_duration * character_sprites::hit_fraction(UnitKind::Guard);
    game.update_units(windup, WORLD_WIDTH);
    assert_eq!(game.units[1].faction, Faction::Player);
    assert_eq!(game.units[1].health, ally_health);
    assert!(game.units[2].health < enemy_health);
}

#[test]
fn hero_draws_before_firing_and_keeps_the_original_attack_interval() {
    let mut game = duel(UnitKind::Guard);
    game.sides[Faction::Player].hero.summoned = true;
    game.sides[Faction::Player].hero.pos = Vec2::new(400.0, 0.0);
    let health = game.units[1].health;
    game.update_hero_attack(Faction::Player, 0.0, WORLD_WIDTH);
    assert!(game.sides[Faction::Player].hero.attack_pending);
    assert_eq!(game.units[1].health, health);
    let windup = HeroKind::Archer.attack_animation() * HeroKind::Archer.hit_fraction();
    game.update_hero_attack(Faction::Player, windup - 0.01, WORLD_WIDTH);
    assert_eq!(game.units[1].health, health);
    game.update_hero_attack(Faction::Player, 0.01, WORLD_WIDTH);
    assert_eq!(game.units[1].health, health);
    assert_eq!(game.arrows.len(), 1);
    game.update_arrows(0.5, WORLD_WIDTH, game.arrows.len());
    assert_eq!(game.units[1].health, health - HERO_DAMAGE);
    assert!(!game.sides[Faction::Player].hero.attack_pending);
    assert!((game.sides[Faction::Player].hero.attack_cooldown + windup - HERO_ATTACK_COOLDOWN).abs() < 0.0001);
    game.update_hero_attack(Faction::Player, 0.01, WORLD_WIDTH);
    assert_eq!(game.units[1].health, health - HERO_DAMAGE);
}

#[test]
fn retreat_cancels_hero_windup_and_plays_running_in_the_new_direction() {
    let mut game = duel(UnitKind::Guard);
    game.sides[Faction::Player].hero.summoned = true;
    game.sides[Faction::Player].hero.pos = Vec2::new(400.0, 0.0);
    let health = game.units[1].health;
    game.update_hero_attack(Faction::Player, 0.0, WORLD_WIDTH);
    game.set_hero_direction(Faction::Player, -1.0);
    game.update_hero_attack(Faction::Player, 0.1, WORLD_WIDTH);
    game.update_hero_movement(Faction::Player, 0.1, WORLD_WIDTH, WORLD_HEIGHT);
    assert!(!game.sides[Faction::Player].hero.attack_pending);
    assert_eq!(game.sides[Faction::Player].hero.attack_animation, 0.0);
    assert!(game.sides[Faction::Player].hero.moving && game.sides[Faction::Player].hero.animation_time > 0.0);
    assert!(game.sides[Faction::Player].hero.pos.x < 400.0);
    assert_eq!(game.units[1].health, health);
}

#[test]
fn pausing_freezes_troop_and_hero_attacks_together() {
    let mut game = duel(UnitKind::Archer);
    game.sides[Faction::Player].hero.summoned = true;
    game.sides[Faction::Player].hero.pos = Vec2::new(400.0, 0.0);
    game.update_units(0.0, WORLD_WIDTH);
    game.update_hero_attack(Faction::Player, 0.0, WORLD_WIDTH);
    let timers = (
        game.units[0].attack_animation,
        game.sides[Faction::Player].hero.attack_animation,
    );
    let health = game.units[1].health;
    game.clan.paused = true;
    game.update_battle(1.0, WORLD_WIDTH, WORLD_HEIGHT);
    assert_eq!(
        (
            game.units[0].attack_animation,
            game.sides[Faction::Player].hero.attack_animation
        ),
        timers
    );
    assert_eq!(game.units[1].health, health);
}

/// A knight and a guard far apart, for it to run at.
fn charge(distance: f32) -> UnitesWar {
    let mut game = UnitesWar::new();
    game.start_battle();
    game.units
        .push(Unit::new(UnitKind::Knight, Faction::Player, Vec2::new(500.0, 0.0)));
    game.units
        .push(Unit::new(UnitKind::Guard, Faction::Enemy, Vec2::new(500.0 + distance, 0.0)));
    game.units[1].attack_cooldown = 10.0;
    game
}

/// Steps until the knight lands a blow; gives where its foe stood just before.
fn run_until_hit(game: &mut UnitesWar) -> f32 {
    let health = game.units[1].health;
    for _ in 0..600 {
        let stood = game.units[1].pos.x;
        game.update_units(1.0 / 60.0, WORLD_WIDTH);
        game.units[1].attack_cooldown = 10.0;
        if game.units[1].health < health {
            return stood;
        }
    }
    panic!("the knight never struck");
}

#[test]
fn a_knight_that_ran_in_charges_for_triple_damage_and_pushes_its_foe_back() {
    let mut game = charge(300.0);
    let health = game.units[1].health;
    let stood = run_until_hit(&mut game);
    assert_eq!(game.units[1].health, health - UnitKind::Knight.stats().damage * CHARGE_DAMAGE);
    assert!(
        game.effects
            .iter()
            .any(|e| matches!(e.kind, AttackEffectKind::HeavyImpact))
    );
    assert!(game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::Lance));
    assert!(
        (game.units[1].pos.x - stood - CHARGE_PUSH).abs() < 0.01,
        "the guard is pushed back"
    );

    // The next blow, standing in place, is an ordinary one.
    let health = game.units[1].health;
    run_until_hit(&mut game);
    assert_eq!(game.units[1].health, health - UnitKind::Knight.stats().damage);
}

#[test]
fn a_knight_already_at_its_foe_strikes_without_a_charge() {
    let mut game = charge(40.0);
    let health = game.units[1].health;
    run_until_hit(&mut game);
    assert_eq!(game.units[1].health, health - UnitKind::Knight.stats().damage);
}

#[test]
fn a_knight_held_up_behind_its_own_line_loses_its_run_up() {
    let mut game = charge(300.0);
    game.units[0].run_up = CHARGE_RUN * 2.0;
    // A guard of its own holding the line just ahead.
    game.units
        .push(Unit::new(UnitKind::Guard, Faction::Player, Vec2::new(540.0, 0.0)));
    game.units
        .push(Unit::new(UnitKind::Guard, Faction::Enemy, Vec2::new(570.0, 0.0)));
    game.units[2].attack_cooldown = 10.0;
    game.units[3].attack_cooldown = 10.0;
    for _ in 0..30 {
        game.update_units(1.0 / 60.0, WORLD_WIDTH);
    }
    assert_eq!(game.units[0].run_up, 0.0);
}

#[test]
fn a_knight_charge_does_not_triple_its_blow_on_a_tower() {
    let mut game = UnitesWar::new();
    game.start_battle();
    let castle = UnitesWar::castle_x(Faction::Enemy, WORLD_WIDTH);
    game.units
        .push(Unit::new(UnitKind::Knight, Faction::Player, Vec2::new(castle - 400.0, 0.0)));
    let health = game.sides[Faction::Enemy].castle.health;
    for _ in 0..600 {
        game.update_units(1.0 / 60.0, WORLD_WIDTH);
        if game.sides[Faction::Enemy].castle.health < health {
            break;
        }
    }
    assert_eq!(
        game.sides[Faction::Enemy].castle.health,
        health - UnitKind::Knight.stats().damage
    );
}

/// A dragon facing three guards in a row: two close together, one far behind.
fn dragon_against_a_line() -> UnitesWar {
    let mut game = UnitesWar::new();
    game.start_battle();
    game.units
        .push(Unit::new(UnitKind::Dragon, Faction::Player, Vec2::new(500.0, 0.0)));
    for x in [540.0, 570.0, 640.0] {
        game.units.push(Unit::new(UnitKind::Guard, Faction::Enemy, Vec2::new(x, 0.0)));
    }
    game
}

#[test]
fn a_dragon_bite_strikes_only_its_target() {
    let mut game = dragon_against_a_line();
    let health = UnitKind::Guard.stats().health;
    for _ in 0..600 {
        for guard in &mut game.units[1..] {
            guard.attack_cooldown = 10.0;
        }
        game.update_units(1.0 / 60.0, WORLD_WIDTH);
        if game.units[1].health < health {
            break;
        }
    }
    let damage = UnitKind::Dragon.stats().damage;
    assert_eq!(game.units[1].health, health - damage);
    assert_eq!(game.units[2].health, health, "the guard beside it");
    assert_eq!(game.units[3].health, health, "the guard far behind");
    assert!(game.impact.sounds.iter().any(|(sfx, ..)| *sfx == Sfx::DragonBite));
}

/// A comrade that overtook the dragon and stopped to fight just ahead of it
/// must not leave the giant idle behind, out of reach of the foe.
#[test]
fn a_dragon_shoulders_through_its_own_line_to_bite() {
    for growth in [1.0, clan::dragon_growth(3)] {
        let mut game = UnitesWar::new();
        game.start_battle();
        let mut dragon = Unit::new(UnitKind::Dragon, Faction::Player, Vec2::new(500.0, 0.0));
        dragon.growth = growth;
        game.units.push(dragon);
        game.units
            .push(Unit::new(UnitKind::Knight, Faction::Player, Vec2::new(520.0, 0.0)));
        game.units
            .push(Unit::new(UnitKind::Knight, Faction::Enemy, Vec2::new(596.0, 0.0)));
        game.units[2].health = 1.0e6;
        let health = game.units[2].health;
        for _ in 0..600 {
            // The knight keeps its place in reach of the foe, but only the
            // dragon's bites are counted.
            game.units[1].attack_cooldown = 10.0;
            game.update_units(1.0 / 60.0, WORLD_WIDTH);
        }
        assert!(health - game.units[2].health >= UnitKind::Dragon.stats().damage, "{growth}: the dragon bit");
        // The troops behind the dragon still keep their line on it.
        assert!(game.units[0].pos.x < game.units[2].pos.x);
    }
}

/// Every melee troop that walks up to a dragon, grown or not, reaches it and
/// lands its blows: the dragon's body is no wider than it is drawn.
#[test]
fn melee_troops_that_reach_a_dragon_strike_it() {
    // Several starts: a troop must never halt a rounding error out of reach.
    let starts = (0..24).map(|i| 640.0 + i as f32 * 3.7);
    for (growth, start) in [1.0, clan::dragon_growth(1), clan::dragon_growth(2), clan::dragon_growth(3)]
        .into_iter()
        .flat_map(|growth| starts.clone().map(move |start| (growth, start)))
    {
        for kind in [UnitKind::Runner, UnitKind::Guard, UnitKind::Brute, UnitKind::Knight] {
            let mut game = UnitesWar::new();
            game.start_battle();
            let mut dragon = Unit::new(UnitKind::Dragon, Faction::Player, Vec2::new(500.0, 0.0));
            dragon.growth = growth;
            dragon.health = 1.0e6;
            // The dragon stands still: only the foe walks up.
            dragon.attack_cooldown = 1.0e6;
            game.units.push(dragon);
            game.units.push(Unit::new(kind, Faction::Enemy, Vec2::new(start, 0.0)));
            game.units[1].health = 1.0e6;
            for _ in 0..600 {
                game.units[0].pos.x = 500.0;
                game.update_units(1.0 / 60.0, WORLD_WIDTH);
            }
            assert!(game.units[0].health < 1.0e6, "{kind:?} from {start} at growth {growth}");
            // It stands where its blow is drawn: no farther from the dragon
            // than its reach past the dragon's drawn body.
            let gap = game.units[1].pos.x - game.units[0].pos.x;
            assert!(gap <= kind.stats().range + game.units[0].size().x * 0.5 + 0.01, "{kind:?}: {gap}");
        }
    }
}

#[test]
fn the_dragon_needs_more_xp_than_any_troop_spell_or_the_chief() {
    let dragon = UnitKind::Dragon.unlock_xp();
    for kind in UnitKind::ALL.into_iter().filter(|&kind| kind != UnitKind::Dragon) {
        assert!(dragon > kind.unlock_xp(), "{kind:?}");
    }
    for xp in [HERO_UNLOCK_XP, METEOR_UNLOCK_XP, spider::SPIDER_UNLOCK_XP] {
        assert!(dragon > xp);
    }
    let mut game = UnitesWar::new();
    game.start_battle();
    game.sides[Faction::Player].coins = 1000.0;
    game.clan.experience[0] = dragon - 1.0;
    assert!(!game.enqueue_player_recruit(UnitKind::Dragon));
    // Its own research waits for it too.
    assert!(!game.command(Order::Research(Research::Dragon)));
    assert_eq!(game.sides[Faction::Player].coins, 1000.0);
    game.clan.experience[0] = dragon;
    assert!(game.enqueue_player_recruit(UnitKind::Dragon));
    assert!(game.command(Order::Research(Research::Dragon)));
}

#[test]
fn dragon_research_grows_the_dragons_in_the_field_and_the_new_ones() {
    let mut game = UnitesWar::new();
    game.start_battle();
    game.clan.experience[0] = UnitKind::Dragon.unlock_xp();
    game.sides[Faction::Player].coins = 5000.0;
    assert!(game.spawn_unit(Faction::Player, UnitKind::Dragon, WORLD_WIDTH, WORLD_HEIGHT));
    // Other troops take no part in it.
    assert!(game.spawn_unit(Faction::Player, UnitKind::Brute, WORLD_WIDTH, WORLD_HEIGHT));
    let base = UnitKind::Dragon.stats();
    game.units[0].health = base.health * 0.5;
    for level in 1..=3 {
        assert!(game.command(Order::Research(Research::Dragon)));
        let dragon = &game.units[0];
        assert_eq!(dragon.growth, clan::dragon_growth(level));
        assert_eq!(dragon.size(), base.size * clan::dragon_growth(level));
        assert_eq!(dragon.stats().range, base.range * clan::dragon_growth(level));
        assert!((dragon.max_health - base.health * clan::dragon_power(level)).abs() < 0.01);
        // A wounded dragon keeps its share of health as it grows.
        assert!((dragon.health / dragon.max_health - 0.5).abs() < 0.0001);
    }
    assert!(!game.command(Order::Research(Research::Dragon)), "three levels at most");
    assert_eq!(game.units[1].growth, 1.0);
    assert_eq!(game.units[1].max_health, UnitKind::Brute.stats().health);
    assert!(game.spawn_unit(Faction::Player, UnitKind::Dragon, WORLD_WIDTH, WORLD_HEIGHT));
    let fresh = game.units.last().unwrap();
    assert_eq!(fresh.growth, clan::dragon_growth(3));
    assert!((fresh.health - base.health * clan::dragon_power(3)).abs() < 0.01);
    // The rival's dragons do not grow from the player's research.
    assert!(game.spawn_unit(Faction::Enemy, UnitKind::Dragon, WORLD_WIDTH, WORLD_HEIGHT));
    assert_eq!(game.units.last().unwrap().growth, 1.0);
}

#[test]
fn a_grown_dragon_strikes_harder() {
    let mut game = dragon_against_a_line();
    game.sides[Faction::Player].research[Research::Dragon.index()] = 2;
    let health = UnitKind::Guard.stats().health;
    for _ in 0..600 {
        for guard in &mut game.units[1..] {
            guard.attack_cooldown = 10.0;
        }
        game.update_units(1.0 / 60.0, WORLD_WIDTH);
        if game.units[1].health < health {
            break;
        }
    }
    let damage = UnitKind::Dragon.stats().damage * clan::dragon_power(2);
    assert!((game.units[1].health - (health - damage)).abs() < 0.01);
}

