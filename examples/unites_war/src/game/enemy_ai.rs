use hero_growth::HeroUpgrade;

use super::*;

/// The upgrades a thinking enemy takes for its chief, first come first.
const CHIEF_UPGRADE_PREFERENCE: [HeroUpgrade; 7] = [
    HeroUpgrade::Sharp,
    HeroUpgrade::Quick,
    HeroUpgrade::Armor,
    HeroUpgrade::Twin,
    HeroUpgrade::Blast,
    HeroUpgrade::Mend,
    HeroUpgrade::Rage,
];

struct Battlefield {
    own:            [f32; UnitKind::ALL.len()],
    opponent:       [f32; UnitKind::ALL.len()],
    own_power:      f32,
    opponent_power: f32,
    home_pressure:  f32,
    home_defense:   f32,
    nearest_threat: f32,
    hero_present:   bool,
}

impl Battlefield {
    fn emergency(&self) -> bool {
        self.nearest_threat < 220.0 || self.home_pressure > self.home_defense * 0.85 + 40.0
    }
}

impl Difficulty {
    fn reaction_seconds(self) -> f32 {
        match self {
            Self::Scout => 2.2,
            Self::Warrior => 1.05,
            Self::Warlord => 0.5,
        }
    }

    /// Seconds into the battle before the enemy calls its chief.
    fn chief_delay(self) -> f32 {
        match self {
            Self::Scout => 210.0,
            Self::Warrior => 150.0,
            Self::Warlord => 0.0,
        }
    }

    /// Share of health at which the enemy calls its chief home.
    fn chief_retreat_health(self) -> f32 {
        match self {
            Self::Scout => 0.25,
            Self::Warrior => 0.3,
            Self::Warlord => 0.4,
        }
    }

    fn investment_delay(self) -> f32 {
        match self {
            Self::Scout => 90.0,
            Self::Warrior => 55.0,
            Self::Warlord => 30.0,
        }
    }
}

impl UnitesWar {
    fn enemy_battlefield(&self, width: f32) -> Battlefield {
        let home = Self::castle_x(Faction::Enemy, width);
        let mut field = Battlefield {
            own:            [0.0; UnitKind::ALL.len()],
            opponent:       [0.0; UnitKind::ALL.len()],
            own_power:      0.0,
            opponent_power: 0.0,
            home_pressure:  0.0,
            home_defense:   0.0,
            nearest_threat: f32::INFINITY,
            hero_present:   self.sides[Faction::Player].hero.alive(),
        };
        // Units in training already answer the current threat; count them so
        // the composition logic does not order the same counter twice.
        for kind in &self.sides[Faction::Enemy].recruit_queue {
            field.own[*kind as usize] += 1.0;
        }
        for unit in self.units.iter().filter(|unit| unit.alive()) {
            let power = unit.health.sqrt() * unit.kind.stats().damage / unit.kind.stats().cooldown;
            let distance = (home - unit.pos.x).abs();
            if unit.faction == Faction::Enemy {
                field.own[unit.kind as usize] += 1.0;
                field.own_power += power;
                if distance < 450.0 {
                    field.home_defense += power;
                }
            } else {
                field.opponent[unit.kind as usize] += 1.0;
                field.opponent_power += power;
                field.nearest_threat = field.nearest_threat.min(distance);
                if distance < 450.0 {
                    field.home_pressure += power;
                }
            }
        }
        let chief = self.hero(Faction::Enemy);
        if chief.alive() {
            let power = chief.health.sqrt() * HERO_DAMAGE / HERO_ATTACK_COOLDOWN;
            field.own_power += power;
            if (home - chief.pos.x).abs() < 450.0 {
                field.home_defense += power;
            }
        }
        if self.sides[Faction::Player].hero.alive() {
            let power = self.sides[Faction::Player].hero.health.sqrt() * HERO_DAMAGE / HERO_ATTACK_COOLDOWN;
            let distance = (home - self.sides[Faction::Player].hero.pos.x).abs();
            field.opponent_power += power;
            field.nearest_threat = field.nearest_threat.min(distance);
            if distance < 500.0 {
                field.home_pressure += power;
            }
        }
        field
    }

    fn enemy_recruit_choice(&self, field: &Battlefield) -> Option<UnitKind> {
        let advanced = self.clan.difficulty != Difficulty::Scout;
        let [runners, guards, archers, brutes, _knights, dragons] = field.opponent;
        let ranged_pressure = archers + if field.hero_present { 2.0 } else { 0.0 };
        let mut weights = if advanced {
            [2.0, 3.5, 3.0, 1.5, 2.0, 1.2]
        } else {
            [4.0, 2.5, 1.5, 0.8, 1.0, 0.5]
        };
        if advanced {
            // Nobody defends: the quick raiders reach the tower first.
            if field.opponent_power <= 0.0 {
                weights[0] += 2.0;
            }
            weights[0] += ranged_pressure * 0.7;
            weights[1] += ranged_pressure * 1.3 + runners * 0.7;
            weights[2] += (guards + brutes) * 1.8;
            weights[3] += guards * 0.8 + runners * 0.4;
            // The quick knights run down archers before they can shoot much.
            weights[4] += archers * 1.2 + runners * 0.3;
            // A dragon answers the heavy troops.
            weights[5] += (brutes + dragons) * 0.8;
            // Archers pick the giant apart from behind their line.
            weights[2] += dragons * 1.5;
            if field.own[1] + field.own[3] + field.own[4] <= field.own[2] {
                weights[1] += 5.0;
                weights[2] *= 0.35;
            }
        }
        let available = POPULATION_CAP.saturating_sub(self.population(Faction::Enemy));
        UnitKind::ALL
            .into_iter()
            .filter(|kind| self.unit_unlocked(*kind, Faction::Enemy) && kind.population() <= available)
            .filter(|kind| !field.emergency() || kind.stats().cost <= self.sides[Faction::Enemy].coins)
            .max_by(|a, b| {
                let score = |kind: UnitKind| weights[kind as usize] / (field.own[kind as usize] + 1.0);
                score(*a).total_cmp(&score(*b))
            })
    }

    fn enemy_investment(&mut self, field: &Battlefield) -> bool {
        let difficulty = self.clan.difficulty;
        if field.emergency()
            || self.enemy_investment_timer > 0.0
            || self.clan.elapsed < difficulty.investment_delay()
            || field.own.iter().sum::<f32>() < 4.0
            || field.own_power < field.opponent_power * 0.75
        {
            return false;
        }

        let repair = self.sides[Faction::Enemy].castle.health < self.sides[Faction::Enemy].castle.max_health * 0.65;
        let tower = if repair {
            Some(TowerUpgrade::Repair)
        } else if difficulty == Difficulty::Scout {
            Some(TowerUpgrade::Health)
        } else {
            None
        };
        let tower = tower.filter(|upgrade| self.tower_level(Faction::Enemy, *upgrade) < 3);
        // Armour is worth nothing while no one fights back: an empty field
        // calls for sharper weapons.
        let opposed = field.opponent_power > 0.0;
        // Its own dragons come first: the research only grows them.
        let dragons = field.own[UnitKind::Dragon as usize] > 0.0
            && self.research_level(Faction::Enemy, Research::Dragon) < 3;
        let order = if dragons {
            [Research::Dragon, Research::Armor]
        } else if opposed
            && (difficulty == Difficulty::Warrior || field.hero_present || field.opponent[2] > field.opponent[0])
        {
            [Research::Armor, Research::Weapons]
        } else {
            [Research::Weapons, Research::Armor]
        };
        let research = order.into_iter().find(|r| self.research_level(Faction::Enemy, *r) < 3);
        let tower = tower.or_else(|| {
            research
                .is_none()
                .then(|| {
                    TowerUpgrade::ALL
                        .into_iter()
                        .find(|u| self.tower_level(Faction::Enemy, *u) < 3)
                })
                .flatten()
        });
        let cost = if let Some(upgrade) = tower {
            self.tower_upgrade_cost(Faction::Enemy, upgrade)
        } else if let Some(research) = research {
            self.faction_research_cost(Faction::Enemy, research)
        } else {
            return false;
        };
        // Save for the chosen improvement, retaining enough gold for an
        // emergency recruit. Reassess safety on every subsequent decision.
        if self.sides[Faction::Enemy].coins >= cost + UnitKind::Runner.stats().cost {
            let bought = self.issue(
                Faction::Enemy,
                match tower {
                    Some(upgrade) => Order::Tower(upgrade),
                    None => Order::Research(research.unwrap()),
                },
            );
            if bought {
                self.enemy_investment_timer = difficulty.investment_delay();
            }
        }
        true
    }

    /// The enemy's chief: called once troops hold the field or the base is
    /// threatened, sent home when badly hurt, back out once healed. It
    /// shouts its war cry in a fight and takes the upgrades it prefers.
    fn enemy_chief_choice(&mut self, field: &Battlefield) {
        let difficulty = self.clan.difficulty;
        let chief = self.hero(Faction::Enemy);
        if !chief.summoned {
            let troops = field.own.iter().sum::<f32>();
            if self.clan.elapsed >= difficulty.chief_delay() && (troops >= 2.0 || field.emergency()) {
                self.issue(Faction::Enemy, Order::SummonHero);
            }
        } else if chief.alive() {
            let health = chief.health / chief.max_health;
            // Retreating is watched every step; see enemy_chief_retreat.
            if chief.move_direction < 0.0 && health >= 0.8 {
                self.issue(Faction::Enemy, Order::HeroAdvance);
            }
            if difficulty != Difficulty::Scout
                && self.sides[Faction::Enemy].fury_cooldown <= 0.0
                && self.hero_in_combat(Faction::Enemy, WORLD_WIDTH)
            {
                self.issue(Faction::Enemy, Order::Fury);
            }
        }
        let offer = &self.sides[Faction::Enemy].growth.offer;
        let choice = if difficulty == Difficulty::Scout {
            (!offer.is_empty()).then_some(0)
        } else {
            CHIEF_UPGRADE_PREFERENCE
                .iter()
                .find_map(|wanted| offer.iter().position(|upgrade| upgrade == wanted))
        };
        if let Some(index) = choice {
            self.issue(Faction::Enemy, Order::HeroUpgrade(index));
        }
    }

    /// A badly hurt enemy chief turns for home at once, without waiting for
    /// the next decision: a moment later it could be dead.
    fn enemy_chief_retreat(&mut self) {
        let chief = self.hero(Faction::Enemy);
        if chief.alive()
            && chief.move_direction > 0.0
            && chief.health < chief.max_health * self.clan.difficulty.chief_retreat_health()
        {
            self.issue(Faction::Enemy, Order::HeroRetreat);
        }
    }

    pub(super) fn update_enemy_ai(&mut self, dt: f32, width: f32) {
        if self.state != BattleState::Playing || self.clan.paused {
            return;
        }
        self.enemy_chief_retreat();
        self.enemy_investment_timer = (self.enemy_investment_timer - dt).max(0.0);
        self.enemy_think_timer -= dt;
        if self.enemy_think_timer > 0.0 {
            return;
        }
        let jitter = (self.next_random() % 21) as f32 / 100.0;
        self.enemy_think_timer = self.clan.difficulty.reaction_seconds() + jitter;
        let field = self.enemy_battlefield(width);
        // The chief costs no gold either, so it never waits on the plans below.
        self.enemy_chief_choice(&field);
        if self.clan.difficulty != Difficulty::Scout
            && field.emergency()
            && self.sides[Faction::Enemy].castle.health < self.sides[Faction::Enemy].castle.max_health * 0.3
            && field.home_defense > 0.0
            && self.issue(Faction::Enemy, Order::Tower(TowerUpgrade::Health))
        {
            return;
        }
        // The spider costs no gold, so it never competes with the plans below.
        self.enemy_spider_choice();
        if self.enemy_investment(&field) {
            return;
        }
        if let Some(kind) = self.enemy_recruit_choice(&field) {
            // Do not squander savings on a runner just because the planned
            // guard/archer/ogre is not affordable yet.
            self.issue(Faction::Enemy, Order::Recruit(kind));
        }
    }

    pub(super) fn enemy_archer_waits_for_cover(&self, index: usize) -> bool {
        let unit = &self.units[index];
        unit.faction == Faction::Enemy
            && unit.kind == UnitKind::Archer
            && self.clan.difficulty != Difficulty::Scout
            && self.units.iter().any(|other| {
                other.alive()
                    && other.faction == Faction::Enemy
                    && matches!(other.kind, UnitKind::Guard | UnitKind::Brute)
                    && (0.0..90.0).contains(&(other.pos.x - unit.pos.x))
            })
    }

    pub(super) fn enemy_archer_focus(&self, index: usize) -> Option<(AttackTarget, f32, f32)> {
        let archer = &self.units[index];
        let mut targets: Vec<_> = self
            .units
            .iter()
            .enumerate()
            .filter(|(_, unit)| unit.faction == Faction::Player && unit.alive())
            .filter_map(|(i, unit)| {
                let distance = (unit.pos.x - archer.pos.x).abs();
                let size = unit.size().x;
                (distance <= archer.kind.stats().range + size * 0.5).then_some((
                    unit.health + distance * 0.1,
                    AttackTarget::Unit(i),
                    distance,
                    size,
                ))
            })
            .collect();
        let distance = (self.sides[Faction::Player].hero.pos.x - archer.pos.x).abs();
        if self.sides[Faction::Player].hero.alive() && distance <= archer.kind.stats().range + HERO_SIZE.x * 0.5 {
            targets.push((
                self.sides[Faction::Player].hero.health * 0.7 + distance * 0.1,
                AttackTarget::Hero(Faction::Player),
                distance,
                HERO_SIZE.x,
            ));
        }
        targets
            .into_iter()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, target, distance, size)| (target, distance, size))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(difficulty: Difficulty) -> UnitesWar {
        let mut game = UnitesWar::new();
        game.clan.difficulty = difficulty;
        game.start_battle();
        game.clan.experience[1] = METEOR_UNLOCK_XP;
        game.enemy_think_timer = 0.0;
        game
    }

    fn add(game: &mut UnitesWar, kind: UnitKind, faction: Faction, x: f32) {
        game.units.push(Unit::new(kind, faction, Vec2::new(x, 300.0)));
    }

    /// Fielded enemy units followed by those still in training.
    fn enemy_orders(game: &UnitesWar) -> Vec<UnitKind> {
        game.units
            .iter()
            .filter(|unit| unit.faction == Faction::Enemy)
            .map(|unit| unit.kind)
            .chain(game.sides[Faction::Enemy].recruit_queue.iter().copied())
            .collect()
    }

    fn decide(game: &mut UnitesWar) {
        game.enemy_think_timer = 0.0;
        game.update_enemy_ai(0.0, WORLD_WIDTH);
    }

    /// The enemy chief on the field at `x`, ready for the AI to steer.
    fn enemy_chief(difficulty: Difficulty, x: f32) -> UnitesWar {
        let mut game = game(difficulty);
        game.clan.elapsed = 1000.0;
        assert!(game.issue(Faction::Enemy, Order::SummonHero));
        game.hero_mut(Faction::Enemy).pos.x = x;
        game.align_forest_units();
        game
    }

    #[test]
    fn the_enemy_draws_its_chief_at_random_each_battle() {
        let mut game = UnitesWar::new();
        let mut seen = Vec::new();
        for _ in 0..12 {
            game.start_battle();
            seen.push(game.clan.rival_hero_kind);
        }
        for kind in HeroKind::ALL {
            assert!(seen.contains(&kind), "{kind:?} never drawn in {seen:?}");
        }
    }

    #[test]
    fn the_enemy_calls_its_chief_later_on_easier_difficulties() {
        assert!(Difficulty::Scout.chief_delay() > Difficulty::Warrior.chief_delay());
        assert!(Difficulty::Warrior.chief_delay() > Difficulty::Warlord.chief_delay());
        for difficulty in Difficulty::ALL {
            let mut game = game(difficulty);
            add(&mut game, UnitKind::Guard, Faction::Enemy, 1900.0);
            add(&mut game, UnitKind::Guard, Faction::Enemy, 1950.0);
            if difficulty.chief_delay() > 0.0 {
                game.clan.elapsed = difficulty.chief_delay() - 1.0;
                decide(&mut game);
                assert!(!game.hero(Faction::Enemy).summoned, "{difficulty:?} waits");
            }
            game.clan.elapsed = difficulty.chief_delay();
            decide(&mut game);
            assert!(game.hero(Faction::Enemy).alive(), "{difficulty:?}");
        }
    }

    #[test]
    fn the_enemy_chief_needs_xp_and_troops_or_a_threat() {
        let mut game = game(Difficulty::Warlord);
        game.clan.experience[1] = HERO_UNLOCK_XP - 1.0;
        add(&mut game, UnitKind::Guard, Faction::Enemy, 1900.0);
        add(&mut game, UnitKind::Guard, Faction::Enemy, 1950.0);
        decide(&mut game);
        assert!(!game.hero(Faction::Enemy).summoned, "not enough XP");
        game.clan.experience[1] = HERO_UNLOCK_XP;
        game.units.clear();
        decide(&mut game);
        assert!(!game.hero(Faction::Enemy).summoned, "nobody to lead");
        add(&mut game, UnitKind::Runner, Faction::Player, 2100.0);
        decide(&mut game);
        assert!(game.hero(Faction::Enemy).alive(), "it defends the base");
    }

    #[test]
    fn a_hurt_enemy_chief_goes_home_on_every_difficulty() {
        for difficulty in Difficulty::ALL {
            let mut game = enemy_chief(difficulty, 1500.0);
            let full = game.hero(Faction::Enemy).max_health;
            game.hero_mut(Faction::Enemy).health = full * (difficulty.chief_retreat_health() + 0.01);
            decide(&mut game);
            assert_eq!(game.hero(Faction::Enemy).move_direction, 1.0, "{difficulty:?}: still fit");
            game.hero_mut(Faction::Enemy).health = full * 0.2;
            // Long before its next decision: it turns at once.
            game.enemy_think_timer = 100.0;
            game.update_enemy_ai(1.0 / 60.0, WORLD_WIDTH);
            assert_eq!(game.hero(Faction::Enemy).move_direction, -1.0, "{difficulty:?}");
            game.update_hero_movement(Faction::Enemy, 100.0, WORLD_WIDTH, WORLD_HEIGHT);
            assert!(game.hero(Faction::Enemy).in_castle, "{difficulty:?}: safe at home");
        }
    }

    #[test]
    fn a_healed_enemy_chief_marches_again() {
        let mut game = enemy_chief(Difficulty::Warrior, 1500.0);
        let full = game.hero(Faction::Enemy).max_health;
        game.hero_mut(Faction::Enemy).health = full * 0.2;
        decide(&mut game);
        assert_eq!(game.hero(Faction::Enemy).move_direction, -1.0);
        game.hero_mut(Faction::Enemy).health = full * 0.9;
        decide(&mut game);
        assert_eq!(game.hero(Faction::Enemy).move_direction, 1.0);
    }

    #[test]
    fn the_enemy_chief_shouts_in_a_fight_except_on_scout() {
        for difficulty in Difficulty::ALL {
            let mut game = enemy_chief(difficulty, 1500.0);
            decide(&mut game);
            assert_eq!(game.sides[Faction::Enemy].fury_time, 0.0, "nobody to fight");
            add(&mut game, UnitKind::Guard, Faction::Player, 1450.0);
            decide(&mut game);
            let shouted = game.sides[Faction::Enemy].fury_time > 0.0;
            assert_eq!(shouted, difficulty != Difficulty::Scout, "{difficulty:?}");
        }
    }

    #[test]
    fn the_enemy_chief_takes_its_preferred_upgrade() {
        let mut game = enemy_chief(Difficulty::Warlord, 1500.0);
        game.gain_hero_xp(Faction::Enemy, HeroGrowth::xp_to_next(1));
        let offer = game.sides[Faction::Enemy].growth.offer.clone();
        assert_eq!(offer.len(), 3);
        let wanted = *CHIEF_UPGRADE_PREFERENCE.iter().find(|u| offer.contains(u)).unwrap();
        decide(&mut game);
        let growth = &game.sides[Faction::Enemy].growth;
        assert_eq!(growth.pending, 0);
        assert_eq!(growth.level_of(wanted), 1);
        assert_eq!(game.sides[Faction::Player].growth.level, 1, "the player's chief is untouched");
    }

    #[test]
    fn saves_for_a_counter_instead_of_spamming_cheap_units() {
        let mut game = game(Difficulty::Warrior);
        add(&mut game, UnitKind::Guard, Faction::Enemy, 1800.0);
        for x in [1100.0, 1200.0, 1300.0] {
            add(&mut game, UnitKind::Brute, Faction::Player, x);
        }
        game.sides[Faction::Enemy].coins = 30.0;
        decide(&mut game);
        assert_eq!(game.sides[Faction::Enemy].coins, 30.0);
        assert!(game.sides[Faction::Enemy].recruit_queue.is_empty());
        game.sides[Faction::Enemy].coins = 65.0;
        decide(&mut game);
        assert_eq!(enemy_orders(&game).last(), Some(&UnitKind::Archer));
        assert_eq!(game.sides[Faction::Enemy].coins, 0.0);
    }

    #[test]
    fn a_siege_cancels_saving_and_buys_an_affordable_defender() {
        let mut game = game(Difficulty::Warlord);
        add(&mut game, UnitKind::Guard, Faction::Enemy, 1500.0);
        let home = UnitesWar::castle_x(Faction::Enemy, WORLD_WIDTH);
        add(&mut game, UnitKind::Brute, Faction::Player, home - 100.0);
        game.sides[Faction::Enemy].coins = 30.0;
        game.clan.elapsed = 100.0;
        decide(&mut game);
        assert_eq!(enemy_orders(&game).last(), Some(&UnitKind::Runner));
        assert_eq!(game.sides[Faction::Enemy].coins, 0.0);
        assert_eq!(game.sides[Faction::Enemy].research, [0; Research::ALL.len()]);
    }

    #[test]
    fn compositions_change_with_the_opposing_army() {
        let mut counters = Vec::new();
        for opponent in [UnitKind::Brute, UnitKind::Archer] {
            let mut game = game(Difficulty::Warrior);
            for x in [1700.0, 1750.0] {
                add(&mut game, UnitKind::Guard, Faction::Enemy, x);
            }
            for i in 0..5 {
                add(&mut game, opponent, Faction::Player, 1000.0 + i as f32 * 40.0);
            }
            game.sides[Faction::Enemy].coins = 100.0;
            decide(&mut game);
            counters.push(*enemy_orders(&game).last().unwrap());
        }
        // Archers behind ogres; quick knights to run the archers down.
        assert_eq!(counters, vec![UnitKind::Archer, UnitKind::Knight]);
    }

    #[test]
    fn hard_difficulty_invests_earlier_but_spends_real_gold() {
        for difficulty in [Difficulty::Warrior, Difficulty::Warlord] {
            let mut game = game(difficulty);
            for i in 0..4 {
                add(&mut game, UnitKind::Guard, Faction::Enemy, 1700.0 + i as f32 * 40.0);
            }
            game.clan.elapsed = 31.0;
            game.sides[Faction::Enemy].coins = 130.0;
            decide(&mut game);
            if difficulty == Difficulty::Warlord {
                assert_eq!(game.sides[Faction::Enemy].research[Research::Weapons.index()], 1);
                assert_eq!(game.sides[Faction::Enemy].coins, 30.0);
                assert!(game.sides[Faction::Enemy].recruit_queue.is_empty());
            } else {
                assert_eq!(game.sides[Faction::Enemy].research, [0; Research::ALL.len()]);
                assert_eq!(game.sides[Faction::Enemy].recruit_queue.len(), 1);
            }
        }
    }

    #[test]
    fn upgrades_repair_a_critical_tower_with_defenders_present() {
        let mut game = game(Difficulty::Warlord);
        let home = UnitesWar::castle_x(Faction::Enemy, WORLD_WIDTH);
        add(&mut game, UnitKind::Guard, Faction::Enemy, home - 30.0);
        add(&mut game, UnitKind::Brute, Faction::Player, home - 100.0);
        game.sides[Faction::Enemy].castle.health = 50.0;
        game.sides[Faction::Enemy].coins = 130.0;
        decide(&mut game);
        assert_eq!(game.sides[Faction::Enemy].castle.upgrades[TowerUpgrade::Health.index()], 1);
        assert_eq!(game.sides[Faction::Enemy].castle.health, 250.0);
        assert_eq!(game.sides[Faction::Enemy].coins, 10.0);
    }

    #[test]
    fn enemy_research_preserves_costs_caps_and_faction_ownership() {
        let mut game = game(Difficulty::Warlord);
        add(&mut game, UnitKind::Guard, Faction::Enemy, 1000.0);
        add(&mut game, UnitKind::Guard, Faction::Player, 700.0);
        game.units[0].health *= 0.5;
        let enemy_health = game.units[0].health;
        let player_health = game.units[1].health;
        let player_coins = game.sides[Faction::Player].coins;
        game.sides[Faction::Enemy].coins = 100.0;
        assert!(game.buy_faction_research(Faction::Enemy, Research::Armor));
        assert!((game.units[0].health - enemy_health * 1.2).abs() < 0.001);
        assert_eq!(game.units[1].health, player_health);
        assert_eq!(game.sides[Faction::Player].coins, player_coins);
        assert_eq!(game.sides[Faction::Player].research, [0; Research::ALL.len()]);
        assert!(!game.buy_faction_research(Faction::Enemy, Research::Weapons));
        game.sides[Faction::Enemy].coins = 1000.0;
        assert!(game.buy_faction_research(Faction::Enemy, Research::Armor));
        assert!(game.buy_faction_research(Faction::Enemy, Research::Armor));
        assert_eq!(game.sides[Faction::Enemy].coins, 470.0);
        assert!(!game.buy_faction_research(Faction::Enemy, Research::Armor));
        assert!(game.spawn_unit(Faction::Enemy, UnitKind::Guard, WORLD_WIDTH, WORLD_HEIGHT));
        assert!((game.units.last().unwrap().max_health - UnitKind::Guard.stats().health * 1.6).abs() < 0.001);
    }

    #[test]
    fn hard_archers_focus_vulnerable_targets_in_range() {
        for difficulty in [Difficulty::Warrior, Difficulty::Warlord] {
            let mut game = game(difficulty);
            add(&mut game, UnitKind::Archer, Faction::Enemy, 600.0);
            add(&mut game, UnitKind::Guard, Faction::Player, 500.0);
            add(&mut game, UnitKind::Archer, Faction::Player, 470.0);
            game.units[0].attack_cooldown = 0.0;
            game.units[1].attack_cooldown = 100.0;
            game.units[2].attack_cooldown = 100.0;
            game.units[2].health = 10.0;
            game.update_units(0.0, WORLD_WIDTH);
            let windup = game.units[0].attack_duration * character_sprites::hit_fraction(UnitKind::Archer);
            game.update_units(windup, WORLD_WIDTH);
            game.update_arrows(0.5, WORLD_WIDTH, game.arrows.len());
            if difficulty == Difficulty::Warlord {
                assert!(!game.units[2].alive());
                assert_eq!(game.units[1].health, UnitKind::Guard.stats().health);
            } else {
                assert_eq!(game.units[2].health, 10.0);
                assert!(game.units[1].health < UnitKind::Guard.stats().health);
            }
        }
    }

    #[test]
    fn archers_wait_for_cover_without_blocking_the_front_line() {
        let mut game = game(Difficulty::Warrior);
        add(&mut game, UnitKind::Archer, Faction::Enemy, 1000.0);
        add(&mut game, UnitKind::Guard, Faction::Enemy, 1030.0);
        game.update_units(0.1, WORLD_WIDTH);
        assert_eq!(game.units[0].pos.x, 1000.0);
        assert!(game.units[1].pos.x < 1030.0);
    }

    #[test]
    fn ai_respects_unlocks_population_and_pause_on_every_difficulty() {
        for difficulty in Difficulty::ALL {
            let mut game = game(difficulty);
            game.clan.experience[1] = 0.0;
            game.sides[Faction::Enemy].coins = 10000.0;
            for _ in 0..50 {
                decide(&mut game);
            }
            assert!(game.population(Faction::Enemy) <= POPULATION_CAP);
            let orders = enemy_orders(&game);
            assert!(!orders.is_empty());
            assert!(
                orders
                    .iter()
                    .all(|kind| matches!(kind, UnitKind::Runner | UnitKind::Guard))
            );
            let coins = game.sides[Faction::Enemy].coins;
            game.clan.paused = true;
            game.update_enemy_ai(100.0, WORLD_WIDTH);
            assert_eq!(game.sides[Faction::Enemy].coins, coins);
        }
    }

    #[test]
    fn enemy_research_affects_combat_without_increasing_income() {
        let mut game = game(Difficulty::Warrior);
        game.sides[Faction::Enemy].coins = 200.0;
        assert!(game.buy_faction_research(Faction::Enemy, Research::Weapons));
        assert!(game.buy_faction_research(Faction::Enemy, Research::Armor));
        game.update_economy(10.0);
        assert_eq!(game.sides[Faction::Enemy].coins, 60.0);
        add(&mut game, UnitKind::Runner, Faction::Enemy, 600.0);
        add(&mut game, UnitKind::Guard, Faction::Player, 575.0);
        game.units[0].attack_cooldown = 0.0;
        game.units[1].attack_cooldown = 100.0;
        game.update_units(0.0, WORLD_WIDTH);
        let windup = game.units[0].attack_duration * character_sprites::hit_fraction(UnitKind::Runner);
        game.update_units(windup, WORLD_WIDTH);
        assert_eq!(game.units[1].health, UnitKind::Guard.stats().health - 12.0);
    }

    #[test]
    fn hard_ai_prioritizes_weapons_when_its_front_line_reaches_the_castle() {
        let mut game = game(Difficulty::Warlord);
        for x in [130.0, 170.0, 210.0, 250.0] {
            add(&mut game, UnitKind::Guard, Faction::Enemy, x);
        }
        game.clan.elapsed = 61.0;
        game.sides[Faction::Enemy].coins = 130.0;
        decide(&mut game);
        assert_eq!(game.sides[Faction::Enemy].research[Research::Weapons.index()], 1);
        assert_eq!(game.sides[Faction::Enemy].research[Research::Armor.index()], 0);
        assert_eq!(game.sides[Faction::Enemy].coins, 30.0);
    }

    #[test]
    fn harder_difficulties_put_pressure_on_an_undefended_base_sooner() {
        let mut totals = [0.0; 3];
        for (i, difficulty) in Difficulty::ALL.into_iter().enumerate() {
            for seed in [7, 71, 701] {
                let mut game = UnitesWar::new();
                game.clan.difficulty = difficulty;
                game.start_battle();
                game.rng = seed;
                for _ in 0..18000 {
                    game.update_battle(0.05, WORLD_WIDTH, WORLD_HEIGHT);
                    game.align_forest_units();
                    assert!(game.sides[Faction::Enemy].coins >= 0.0);
                    assert!(game.population(Faction::Enemy) <= POPULATION_CAP);
                    if game.state != BattleState::Playing {
                        break;
                    }
                }
                assert_eq!(game.state, BattleState::Defeat, "{difficulty:?}, seed {seed}");
                totals[i] += game.clan.elapsed;
            }
        }
        println!("Average undefended defeat times: {:?}", totals.map(|total| total / 3.0));
        assert!(totals[2] < totals[1] && totals[1] < totals[0], "{totals:?}");
    }
}
