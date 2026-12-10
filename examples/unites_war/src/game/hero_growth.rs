//! The hero grows during a battle. Damage dealt by his shots earns hero XP;
//! each new level offers three upgrades, and the player picks one. Growth
//! lasts the whole battle, through retreats and defeats, and resets with it.

use super::*;

pub(super) const MAX_HERO_LEVEL: u32 = 10;
/// Share of the damage dealt by extra arrows from Tiro duplo.
const TWIN_DAMAGE: f32 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeroUpgrade {
    Sharp,
    Quick,
    Armor,
    Mend,
    Twin,
    Blast,
    Rage,
}

impl HeroUpgrade {
    pub(super) const ALL: [Self; 7] = [
        Self::Sharp,
        Self::Quick,
        Self::Armor,
        Self::Mend,
        Self::Twin,
        Self::Blast,
        Self::Rage,
    ];

    fn index(self) -> usize {
        self as usize
    }

    /// Upgrade names follow the hero's weapon; the effects are the same.
    pub(super) fn name(self, hero: HeroKind) -> &'static str {
        match (self, hero) {
            (Self::Sharp, HeroKind::Archer) => "FLECHA AFIADA",
            (Self::Sharp, HeroKind::Mage) => "CHAMA INTENSA",
            (Self::Quick, HeroKind::Archer) => "ARCO VELOZ",
            (Self::Quick, HeroKind::Mage) => "CONJURO RAPIDO",
            (Self::Armor, HeroKind::Archer) => "COURO REFORCADO",
            (Self::Armor, HeroKind::Mage) => "MANTO REFORCADO",
            (Self::Mend, HeroKind::Archer) => "ERVAS DA MATA",
            (Self::Mend, HeroKind::Mage) => "BRASA VITAL",
            (Self::Twin, HeroKind::Archer) => "TIRO DUPLO",
            (Self::Twin, HeroKind::Mage) => "BOLA DUPLA",
            (Self::Blast, HeroKind::Archer) => "PONTA EXPLOSIVA",
            (Self::Blast, HeroKind::Mage) => "EXPLOSAO DE BRASAS",
            (Self::Rage, _) => "GRITO LONGO",
        }
    }

    pub(super) fn description(self, hero: HeroKind) -> &'static str {
        let mage = hero == HeroKind::Mage;
        match self {
            Self::Sharp => "+20% DE DANO",
            Self::Quick if mage => "LANCA 12% MAIS RAPIDO",
            Self::Quick => "DISPARA 12% MAIS RAPIDO",
            Self::Armor => "+25% DE VIDA MAXIMA",
            Self::Mend => "RECUPERA 2 DE VIDA POR SEGUNDO",
            Self::Twin if mage => "+1 BOLA EM OUTRO ALVO COM 60% DO DANO",
            Self::Twin => "+1 FLECHA EM OUTRO ALVO COM 60% DO DANO",
            Self::Blast if mage => "A BOLA EXPLODE: 30% DO DANO AO REDOR",
            Self::Blast => "A FLECHA EXPLODE: 30% DO DANO AO REDOR",
            Self::Rage => "FURIA DURA +3 S E RECARREGA 5 S ANTES",
        }
    }

    pub(super) fn max_level(self) -> u8 {
        match self {
            Self::Sharp => 5,
            Self::Quick | Self::Armor => 4,
            Self::Mend => 3,
            Self::Twin | Self::Blast | Self::Rage => 2,
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct HeroGrowth {
    pub(super) level:   u32,
    /// Progress towards the next level.
    pub(super) xp:      f32,
    pub(super) levels:  [u8; HeroUpgrade::ALL.len()],
    /// Levels gained whose upgrade is still to be chosen.
    pub(super) pending: u32,
    /// The upgrades on offer for the oldest pending level.
    pub(super) offer:   Vec<HeroUpgrade>,
}

impl Default for HeroGrowth {
    fn default() -> Self {
        Self {
            level:   1,
            xp:      0.0,
            levels:  [0; HeroUpgrade::ALL.len()],
            pending: 0,
            offer:   Vec::new(),
        }
    }
}

impl HeroGrowth {
    pub(super) fn xp_to_next(level: u32) -> f32 {
        250.0 + 100.0 * (level - 1) as f32
    }

    pub(super) fn level_of(&self, upgrade: HeroUpgrade) -> u8 {
        self.levels[upgrade.index()]
    }

    fn stacks(&self, upgrade: HeroUpgrade) -> f32 {
        self.level_of(upgrade) as f32
    }

    pub(super) fn damage(&self) -> f32 {
        1.0 + 0.2 * self.stacks(HeroUpgrade::Sharp)
    }

    /// Scales both the draw animation and the time between shots.
    pub(super) fn attack_time(&self) -> f32 {
        0.88_f32.powf(self.stacks(HeroUpgrade::Quick))
    }

    pub(super) fn health(&self) -> f32 {
        1.0 + 0.25 * self.stacks(HeroUpgrade::Armor)
    }

    pub(super) fn regeneration(&self) -> f32 {
        2.0 * self.stacks(HeroUpgrade::Mend)
    }

    pub(super) fn extra_arrows(&self) -> usize {
        self.level_of(HeroUpgrade::Twin) as usize
    }

    /// Radius and share of the arrow's damage dealt around its impact.
    pub(super) fn blast(&self) -> Option<(f32, f32)> {
        match self.level_of(HeroUpgrade::Blast) {
            0 => None,
            level => Some((30.0 + 15.0 * level as f32, 0.3 * level as f32)),
        }
    }

    pub(super) fn fury_bonus(&self) -> f32 {
        self.stacks(HeroUpgrade::Rage)
    }

    fn available(&self) -> Vec<HeroUpgrade> {
        HeroUpgrade::ALL
            .into_iter()
            .filter(|upgrade| self.level_of(*upgrade) < upgrade.max_level())
            .collect()
    }
}

impl UnitesWar {
    pub(super) fn hero_attack_cooldown(&self, faction: Faction) -> f32 {
        HERO_ATTACK_COOLDOWN * self.sides[faction].growth.attack_time()
    }

    pub(super) fn hero_attack_animation(&self, faction: Faction) -> f32 {
        self.hero_kind(faction).attack_animation() * self.sides[faction].growth.attack_time()
    }

    pub(super) fn hero_max_health(&self, faction: Faction) -> f32 {
        // Clan renown strengthens only the player's chief.
        let base = match faction {
            Faction::Player => self.profile.hero_health(),
            Faction::Enemy => HERO_MAX_HEALTH,
        };
        base * self.sides[faction].growth.health()
    }

    /// Damage the hero's arrows dealt becomes hero XP.
    pub(super) fn gain_hero_xp(&mut self, faction: Faction, amount: f32) {
        let growth = &mut self.sides[faction].growth;
        if growth.level >= MAX_HERO_LEVEL || amount <= 0.0 {
            return;
        }
        growth.xp += amount;
        let mut gained = false;
        while growth.level < MAX_HERO_LEVEL && growth.xp >= HeroGrowth::xp_to_next(growth.level) {
            growth.xp -= HeroGrowth::xp_to_next(growth.level);
            growth.level += 1;
            growth.pending += 1;
            gained = true;
        }
        if growth.level >= MAX_HERO_LEVEL {
            growth.xp = 0.0;
        }
        if gained {
            if self.sides[faction].growth.offer.is_empty() {
                self.roll_hero_offer(faction);
            }
            if faction == Faction::Player {
                let level = self.sides[faction].growth.level;
                self.announce(format!("CHEFE NO NIVEL {level}! ESCOLHA UMA MELHORIA"));
                self.play(Sfx::LevelUp, 1.0);
            }
        }
    }

    fn roll_hero_offer(&mut self, faction: Faction) {
        let mut pool = self.sides[faction].growth.available();
        let mut offer = Vec::new();
        while offer.len() < 3 && !pool.is_empty() {
            let pick = self.next_random() as usize % pool.len();
            offer.push(pool.swap_remove(pick));
        }
        if offer.is_empty() {
            // Everything is maxed out: nothing left to choose.
            self.sides[faction].growth.pending = 0;
        }
        self.sides[faction].growth.offer = offer;
    }

    pub(super) fn choose_hero_upgrade(&mut self, faction: Faction, index: usize) -> bool {
        let Some(&upgrade) = self.sides[faction].growth.offer.get(index) else {
            return false;
        };
        let before = self.hero_max_health(faction);
        self.sides[faction].growth.levels[upgrade.index()] += 1;
        self.sides[faction].growth.pending -= 1;
        self.sides[faction].growth.offer.clear();
        // Extra health arrives full, on the field or waiting in the castle.
        let gained = self.hero_max_health(faction) - before;
        self.sides[faction].hero.max_health += gained;
        if self.sides[faction].hero.alive() || !self.sides[faction].hero.summoned {
            self.sides[faction].hero.health += gained;
        }
        if self.sides[faction].growth.pending > 0 {
            self.roll_hero_offer(faction);
        }
        if faction == Faction::Player {
            let hero = self.hero_kind(faction);
            self.announce(format!("{}: {}", upgrade.name(hero), upgrade.description(hero)));
        }
        true
    }

    pub(super) fn update_hero_regeneration(&mut self, dt: f32) {
        for side in self.sides.iter_mut().filter(|side| side.hero.alive()) {
            let healed = side.hero.health + side.growth.regeneration() * dt;
            side.hero.health = healed.min(side.hero.max_health);
        }
    }

    /// Targets for the extra arrows of Tiro duplo: other enemies in range,
    /// nearest first, then the main target again.
    pub(super) fn hero_extra_targets(&self, faction: Faction, main: AttackTarget) -> Vec<AttackTarget> {
        let count = self.sides[faction].growth.extra_arrows();
        let main_index = match main {
            AttackTarget::Unit(index) => Some(index),
            _ => None,
        };
        let mut others: Vec<(usize, f32)> = self
            .units
            .iter()
            .enumerate()
            .filter(|(index, unit)| {
                Some(*index) != main_index
                    && unit.faction == faction.opposite()
                    && unit.alive()
                    && (0.0..=HERO_RANGE).contains(&self.ahead_of_hero(faction, unit.pos.x))
            })
            // Nearest to the chief first.
            .map(|(index, unit)| (index, unit.pos.x * faction.direction()))
            .collect();
        others.sort_by(|a, b| a.1.total_cmp(&b.1));
        others
            .into_iter()
            .map(|(index, _)| AttackTarget::Unit(index))
            .chain(std::iter::repeat(main))
            .take(count)
            .collect()
    }

    pub(super) fn twin_damage(damage: f32) -> f32 {
        damage * TWIN_DAMAGE
    }

    /// Ponta explosiva: damages enemies around an impact, except the one
    /// struck, and returns the damage dealt.
    pub(super) fn hero_blast(&mut self, faction: Faction, point: Vec2, damage: f32, struck: Option<u64>) -> f32 {
        let Some((radius, share)) = self.sides[faction].growth.blast() else {
            return 0.0;
        };
        let mut dealt = 0.0;
        for index in 0..self.units.len() {
            let unit = &self.units[index];
            if unit.faction != faction.opposite()
                || !unit.alive()
                || Some(unit.id) == struck
                || (unit.pos.x - point.x).abs() > radius
            {
                continue;
            }
            let health = unit.health;
            self.apply_damage(index, damage * share, 0.14);
            dealt += (damage * share).min(health);
        }
        self.effects.push(AttackEffect {
            start:    point,
            end:      point,
            life:     0.3,
            max_life: 0.3,
            color:    Color::from_rgba8(255, 170, 80, 255),
            kind:     AttackEffectKind::CannonImpact { radius },
        });
        self.kick(point.x, 0.12, 0.0, Some(Sfx::Explosion));
        dealt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hero_game() -> UnitesWar {
        let mut game = UnitesWar::new();
        game.start_battle();
        game.clan.experience[0] = HERO_UNLOCK_XP;
        assert!(game.summon_hero(Faction::Player, WORLD_WIDTH, WORLD_HEIGHT));
        game
    }

    #[test]
    fn damage_levels_the_hero_up_and_offers_three_upgrades() {
        let mut game = hero_game();
        game.gain_hero_xp(Faction::Player, HeroGrowth::xp_to_next(1) - 1.0);
        assert_eq!(game.sides[Faction::Player].growth.level, 1);
        assert!(game.sides[Faction::Player].growth.offer.is_empty());
        game.gain_hero_xp(Faction::Player, 1.0 + HeroGrowth::xp_to_next(2));
        assert_eq!(game.sides[Faction::Player].growth.level, 3);
        assert_eq!(game.sides[Faction::Player].growth.pending, 2);
        let offer = game.sides[Faction::Player].growth.offer.clone();
        assert_eq!(offer.len(), 3);
        assert!(
            offer
                .iter()
                .all(|upgrade| offer.iter().filter(|other| *other == upgrade).count() == 1)
        );
        // The second pending level offers again once the first is chosen.
        assert!(game.choose_hero_upgrade(Faction::Player, 0));
        assert_eq!(game.sides[Faction::Player].growth.pending, 1);
        assert_eq!(game.sides[Faction::Player].growth.offer.len(), 3);
        assert!(game.choose_hero_upgrade(Faction::Player, 2));
        assert_eq!(game.sides[Faction::Player].growth.pending, 0);
        assert!(game.sides[Faction::Player].growth.offer.is_empty());
        assert!(!game.choose_hero_upgrade(Faction::Player, 0));
        assert_eq!(game.sides[Faction::Player].growth.levels.iter().sum::<u8>(), 2);
    }

    #[test]
    fn upgrades_change_the_hero() {
        let mut game = hero_game();
        for upgrade in [HeroUpgrade::Armor, HeroUpgrade::Quick, HeroUpgrade::Sharp] {
            game.sides[Faction::Player].growth.pending = 1;
            game.sides[Faction::Player].growth.offer = vec![upgrade];
            assert!(game.choose_hero_upgrade(Faction::Player, 0));
        }
        assert_eq!(game.sides[Faction::Player].hero.max_health, HERO_MAX_HEALTH * 1.25);
        assert_eq!(
            game.sides[Faction::Player].hero.health,
            game.sides[Faction::Player].hero.max_health
        );
        assert!(game.hero_attack_cooldown(Faction::Player) < HERO_ATTACK_COOLDOWN);
        assert!(game.hero_attack_animation(Faction::Player) < HeroKind::Archer.attack_animation());
        assert!((game.sides[Faction::Player].growth.damage() - 1.2).abs() < 1e-6);
        // Growth survives the hero's defeat and recovery.
        game.sides[Faction::Player].hero.health = 0.0;
        game.update_clan(HERO_RETURN_COOLDOWN);
        assert_eq!(game.sides[Faction::Player].hero.max_health, HERO_MAX_HEALTH * 1.25);
    }

    #[test]
    fn maxed_upgrades_leave_the_offer() {
        let mut game = hero_game();
        for upgrade in HeroUpgrade::ALL {
            game.sides[Faction::Player].growth.levels[upgrade.index()] = upgrade.max_level();
        }
        game.sides[Faction::Player].growth.levels[HeroUpgrade::Rage.index()] = 0;
        game.gain_hero_xp(Faction::Player, HeroGrowth::xp_to_next(1));
        assert_eq!(game.sides[Faction::Player].growth.offer, vec![HeroUpgrade::Rage]);
        game.sides[Faction::Player].growth.levels[HeroUpgrade::Rage.index()] = 2;
        game.sides[Faction::Player].growth.offer.clear();
        game.gain_hero_xp(Faction::Player, HeroGrowth::xp_to_next(2) + HeroGrowth::xp_to_next(3));
        assert!(game.sides[Faction::Player].growth.offer.is_empty());
        assert_eq!(game.sides[Faction::Player].growth.pending, 0);
    }

    #[test]
    fn hero_level_stops_at_the_maximum() {
        let mut game = hero_game();
        game.gain_hero_xp(Faction::Player, 1_000_000.0);
        assert_eq!(game.sides[Faction::Player].growth.level, MAX_HERO_LEVEL);
        assert_eq!(game.sides[Faction::Player].growth.xp, 0.0);
        assert_eq!(game.sides[Faction::Player].growth.pending, MAX_HERO_LEVEL - 1);
    }

    #[test]
    fn mending_heals_up_to_the_maximum() {
        let mut game = hero_game();
        game.sides[Faction::Player].growth.levels[HeroUpgrade::Mend.index()] = 1;
        game.sides[Faction::Player].hero.health = 100.0;
        game.update_hero_regeneration(2.0);
        assert_eq!(game.sides[Faction::Player].hero.health, 104.0);
        game.update_hero_regeneration(HERO_MAX_HEALTH);
        assert_eq!(
            game.sides[Faction::Player].hero.health,
            game.sides[Faction::Player].hero.max_health
        );
    }

    #[test]
    fn blast_hurts_nearby_enemies_but_not_the_struck_one() {
        let mut game = hero_game();
        game.sides[Faction::Player].growth.levels[HeroUpgrade::Blast.index()] = 1;
        for x in [500.0, 530.0, 700.0] {
            game.units
                .push(Unit::new(UnitKind::Guard, Faction::Enemy, Vec2::new(x, 0.0)));
        }
        game.units
            .push(Unit::new(UnitKind::Guard, Faction::Player, Vec2::new(510.0, 0.0)));
        game.assign_unit_ids();
        let struck = game.units[0].id;
        let dealt = game.hero_blast(Faction::Player, Vec2::new(500.0, 0.0), 100.0, Some(struck));
        let burst = 100.0_f32 * 0.3;
        assert_eq!(dealt, burst);
        let health = UnitKind::Guard.stats().health;
        let healths: Vec<f32> = game.units.iter().map(|unit| unit.health).collect();
        assert_eq!(healths, vec![health, health - burst, health, health]);
    }
}
