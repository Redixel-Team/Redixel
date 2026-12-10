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
    for kind in [UnitKind::Runner, UnitKind::Guard, UnitKind::Brute, UnitKind::Knight] {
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
