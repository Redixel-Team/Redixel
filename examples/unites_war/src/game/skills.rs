//! The skills of each tower kind's tree, and what the learned ones do in
//! battle.
//!
//! Every tree has three branches, ARMA, MURALHAS and SUPORTE, of three skills
//! each. A branch's first skill takes up to three points, the second up to
//! two and the last, the kind's own, one. A skill opens once the one before
//! it in its branch is full. Points come from the tower's level (one for each
//! level past the first, see tower_levels.rs) and the learned ranks are kept
//! in the profile, per kind. Only the player's tower uses them.

use super::*;

/// Skills in each branch, from the trunk outwards.
pub(super) const SKILL_TIERS: usize = 3;
pub(super) const BRANCHES: usize = 3;
pub(super) const BRANCH_NAMES: [&str; BRANCHES] = ["ARMA", "MURALHAS", "SUPORTE"];

/// Ranks learned in a tree, by branch and tier.
pub(super) type SkillRanks = [[u8; SKILL_TIERS]; BRANCHES];

/// Última muralha: below this share of its health, once a battle...
pub(super) const LAST_STAND_BELOW: f32 = 0.25;
/// ...the tower gets back this share of its health.
pub(super) const LAST_STAND_HEAL: f32 = 0.3;
/// Abalo: how far a shot shoves the troops it hits.
pub(super) const KNOCKBACK: f32 = 18.0;
/// Muralha viva: the repair triples below half health.
pub(super) const DEEP_REPAIR_BELOW: f32 = 0.5;
pub(super) const DEEP_REPAIR_FACTOR: f32 = 3.0;
/// Caçador de chefes: extra damage on chiefs and spiders.
pub(super) const CHIEF_BANE: f32 = 0.5;
/// Estacas afiadas: share of a blow on the tower its striker takes back.
pub(super) const SPIKES: f32 = 0.3;
/// Recompensa: gold for every enemy a shot hits.
pub(super) const BOUNTY: f32 = 2.0;
/// Carga dupla: every third volley deals double damage.
pub(super) const HEAVY_VOLLEY: u32 = 3;
/// Raiz sedenta: share of its shots' damage the tower heals.
pub(super) const SAP: f32 = 0.25;
/// Bosque protetor: allies this close to the tower heal this much a second.
pub(super) const HEAL_AURA_RANGE: f32 = 180.0;
pub(super) const HEAL_AURA_RATE: f32 = 4.0;

/// What one rank of a skill does. The numbers are per rank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum SkillEffect {
    /// Share more weapon damage.
    Damage(f32),
    /// Share less time between volleys.
    Reload(f32),
    Range(f32),
    Blast(f32),
    /// Share more maximum health.
    Health(f32),
    /// Health mended per second.
    Repair(f32),
    /// Share less damage taken.
    Armor(f32),
    StartGold(f32),
    /// Gold per second.
    Income(f32),
    /// Share off the Torre tab's upgrades.
    UpgradeDiscount(f32),
    /// Share off the troops' upgrades (Melhorias tab).
    ResearchDiscount(f32),
    /// Share less training time.
    Recruit(f32),
    ExtraShot,
    LastStand,
    Knockback,
    DeepRepair,
    ChiefBane,
    Spikes,
    Bounty,
    HeavyVolley,
    Arsenal,
    Sap,
    HealAura,
}

pub(super) struct Skill {
    pub(super) name:        &'static str,
    pub(super) description: &'static str,
    pub(super) max_rank:    u8,
    pub(super) effect:      SkillEffect,
}

const fn skill(name: &'static str, description: &'static str, max_rank: u8, effect: SkillEffect) -> Skill {
    Skill {
        name,
        description,
        max_rank,
        effect,
    }
}

/// A tree's skills, by branch (ARMA, MURALHAS, SUPORTE) and tier.
pub(super) type SkillTree = [[Skill; SKILL_TIERS]; BRANCHES];

use SkillEffect::*;

static FORTRESS: SkillTree = [
    [
        skill("POLVORA FINA", "+8% DE DANO DO CANHAO POR PONTO.", 3, Damage(0.08)),
        skill("MIRA DE ARTILHEIRO", "+15 DE ALCANCE POR PONTO.", 2, Range(15.0)),
        skill("SALVA DUPLA", "+1 DISPARO EM CADA SALVA.", 1, ExtraShot),
    ],
    [
        skill("PEDRA TALHADA", "+6% DE VIDA MAXIMA POR PONTO.", 3, Health(0.06)),
        skill("PEDREIROS", "+2 DE REPARO POR SEGUNDO POR PONTO.", 2, Repair(2.0)),
        skill(
            "ULTIMA MURALHA",
            "UMA VEZ POR BATALHA, AO CAIR ABAIXO DE 25% DA VIDA, A TORRE RECUPERA 30% DELA.",
            1,
            LastStand,
        ),
    ],
    [
        skill("COFRE DO CLA", "+25 DE OURO INICIAL POR PONTO.", 3, StartGold(25.0)),
        skill("OFICINA", "MELHORIAS DA TORRE 8% MAIS BARATAS POR PONTO.", 2, UpgradeDiscount(0.08)),
        skill("TRIBUTO", "+0,5 DE OURO POR SEGUNDO.", 1, Income(0.5)),
    ],
];

static BASTION: SkillTree = [
    [
        skill("PEDRAS MAIORES", "+8 NO RAIO DA EXPLOSAO POR PONTO.", 3, Blast(8.0)),
        skill("CARGA PESADA", "+10% DE DANO DO MORTEIRO POR PONTO.", 2, Damage(0.1)),
        skill("ABALO", "CADA IMPACTO EMPURRA PARA TRAS AS TROPAS ATINGIDAS.", 1, Knockback),
    ],
    [
        skill("MURO DUPLO", "+8% DE VIDA MAXIMA POR PONTO.", 3, Health(0.08)),
        skill("ARGAMASSA", "+2 DE REPARO POR SEGUNDO POR PONTO.", 2, Repair(2.0)),
        skill("MURALHA VIVA", "ABAIXO DE 50% DA VIDA, O REPARO DA TORRE TRIPLICA.", 1, DeepRepair),
    ],
    [
        skill("PEDREIRA", "+25 DE OURO INICIAL POR PONTO.", 3, StartGold(25.0)),
        skill("MESTRES DE OBRA", "MELHORIAS DA TORRE 8% MAIS BARATAS POR PONTO.", 2, UpgradeDiscount(0.08)),
        skill("QUARTEL", "AS TROPAS TREINAM 15% MAIS RAPIDO.", 1, Recruit(0.15)),
    ],
];

static WATCHTOWER: SkillTree = [
    [
        skill("CORDA TENSA", "DISPAROS 6% MAIS RAPIDOS POR PONTO.", 3, Reload(0.06)),
        skill("OLHO DE AGUIA", "+20 DE ALCANCE POR PONTO.", 2, Range(20.0)),
        skill("CACADOR DE CHEFES", "+50% DE DANO EM CHEFES E ARANHAS.", 1, ChiefBane),
    ],
    [
        skill("TABUAS DE CARVALHO", "+6% DE VIDA MAXIMA POR PONTO.", 3, Health(0.06)),
        skill("TELHADO DE ARDOSIA", "-6% DE DANO RECEBIDO POR PONTO.", 2, Armor(0.06)),
        skill("ESTACAS AFIADAS", "QUEM GOLPEIA A TORRE SOFRE 30% DO DANO DO GOLPE.", 1, Spikes),
    ],
    [
        skill("BATEDORES", "+25 DE OURO INICIAL POR PONTO.", 3, StartGold(25.0)),
        skill("MENSAGEIROS", "+0,2 DE OURO POR SEGUNDO POR PONTO.", 2, Income(0.2)),
        skill("RECOMPENSA", "+2 DE OURO POR INIMIGO ATINGIDO PELA TORRE.", 1, Bounty),
    ],
];

static BOMBARD: SkillTree = [
    [
        skill("POLVORA NEGRA", "+10% DE DANO DA BOMBARDA POR PONTO.", 3, Damage(0.1)),
        skill("PAVIO LONGO", "+10 NO RAIO DA EXPLOSAO POR PONTO.", 2, Blast(10.0)),
        skill("CARGA DUPLA", "A CADA TERCEIRA SALVA, O DANO DOBRA.", 1, HeavyVolley),
    ],
    [
        skill("CINTAS DE FERRO", "+6% DE VIDA MAXIMA POR PONTO.", 3, Health(0.06)),
        skill("PAIOL BLINDADO", "-6% DE DANO RECEBIDO POR PONTO.", 2, Armor(0.06)),
        skill(
            "ULTIMA MURALHA",
            "UMA VEZ POR BATALHA, AO CAIR ABAIXO DE 25% DA VIDA, A TORRE RECUPERA 30% DELA.",
            1,
            LastStand,
        ),
    ],
    [
        skill("OFICINA DE POLVORA", "MELHORIAS DA TORRE 8% MAIS BARATAS POR PONTO.", 3, UpgradeDiscount(0.08)),
        skill("BOLSA DE GUERRA", "+30 DE OURO INICIAL POR PONTO.", 2, StartGold(30.0)),
        skill("ARSENAL", "A BATALHA COMECA COM A MELHORIA AREA DE DANO NO NIVEL 1.", 1, Arsenal),
    ],
];

static SANCTUARY: SkillTree = [
    [
        skill("ESPINHOS DE RAIZ", "+8% DE DANO DO CAJADO POR PONTO.", 3, Damage(0.08)),
        skill("SEIVA RAPIDA", "DISPAROS 6% MAIS RAPIDOS POR PONTO.", 2, Reload(0.06)),
        skill("RAIZ SEDENTA", "A TORRE RECUPERA 25% DO DANO QUE SEUS DISPAROS CAUSAM.", 1, Sap),
    ],
    [
        skill("CASCA GROSSA", "+6% DE VIDA MAXIMA POR PONTO.", 3, Health(0.06)),
        skill("BROTOS", "+2 DE REPARO POR SEGUNDO POR PONTO.", 2, Repair(2.0)),
        skill(
            "BOSQUE PROTETOR",
            "TROPAS E CHEFE ALIADOS PERTO DA TORRE RECUPERAM 4 DE VIDA POR SEGUNDO.",
            1,
            HealAura,
        ),
    ],
    [
        skill("OFERENDAS", "+25 DE OURO INICIAL POR PONTO.", 3, StartGold(25.0)),
        skill("SEIVA DOURADA", "+0,2 DE OURO POR SEGUNDO POR PONTO.", 2, Income(0.2)),
        skill("RAIZES DO SABER", "AS MELHORIAS DAS TROPAS FICAM 20% MAIS BARATAS.", 1, ResearchDiscount(0.2)),
    ],
];

impl TowerKind {
    pub(super) fn skill_tree(self) -> &'static SkillTree {
        match self {
            Self::Fortress => &FORTRESS,
            Self::Bastion => &BASTION,
            Self::Watchtower => &WATCHTOWER,
            Self::Bombard => &BOMBARD,
            Self::Sanctuary => &SANCTUARY,
        }
    }
}

/// Why a skill cannot be learned now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LearnBlock {
    Maxed,
    /// The skill before it in the branch is not full yet.
    Locked,
    NoPoints,
}

impl LearnBlock {
    pub(super) fn text(self) -> &'static str {
        match self {
            Self::Maxed => "HABILIDADE COMPLETA",
            Self::Locked => "COMPLETE A HABILIDADE ANTERIOR DO RAMO",
            Self::NoPoints => "SEM PONTOS. SUBA O NIVEL DA TORRE NAS BATALHAS",
        }
    }
}

/// Points spent in a tree.
pub(super) fn spent(ranks: &SkillRanks) -> u32 {
    ranks.iter().flatten().map(|&rank| rank as u32).sum()
}

/// Whether `ranks` of `kind`'s tree may take one more point in a skill, with
/// `points` earned in all.
pub(super) fn can_learn(kind: TowerKind, ranks: &SkillRanks, points: u32, branch: usize, tier: usize) -> Result<(), LearnBlock> {
    let tree = kind.skill_tree();
    if ranks[branch][tier] >= tree[branch][tier].max_rank {
        return Err(LearnBlock::Maxed);
    }
    if tier > 0 && ranks[branch][tier - 1] < tree[branch][tier - 1].max_rank {
        return Err(LearnBlock::Locked);
    }
    if spent(ranks) >= points {
        return Err(LearnBlock::NoPoints);
    }
    Ok(())
}

/// Everything a tower's learned skills add in battle. The default is a tower
/// with none, as the rival's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct SkillBonuses {
    pub(super) damage:            f32,
    pub(super) reload:            f32,
    pub(super) range:             f32,
    pub(super) blast:             f32,
    pub(super) health:            f32,
    pub(super) repair:            f32,
    pub(super) armor:             f32,
    pub(super) start_gold:        f32,
    pub(super) income:            f32,
    pub(super) upgrade_discount:  f32,
    pub(super) research_discount: f32,
    pub(super) recruit:           f32,
    pub(super) extra_shots:       usize,
    pub(super) last_stand:        bool,
    pub(super) knockback:         bool,
    pub(super) deep_repair:       bool,
    pub(super) chief_bane:        bool,
    pub(super) spikes:            bool,
    pub(super) bounty:            bool,
    pub(super) heavy_volley:      bool,
    pub(super) arsenal:           bool,
    pub(super) sap:               bool,
    pub(super) heal_aura:         bool,
}

impl SkillBonuses {
    pub(super) fn of(kind: TowerKind, ranks: &SkillRanks) -> Self {
        let mut bonuses = Self::default();
        for (branch, skills) in kind.skill_tree().iter().enumerate() {
            for (tier, skill) in skills.iter().enumerate() {
                let rank = ranks[branch][tier].min(skill.max_rank);
                if rank > 0 {
                    bonuses.add(skill.effect, rank as f32);
                }
            }
        }
        bonuses
    }

    fn add(&mut self, effect: SkillEffect, rank: f32) {
        match effect {
            Damage(v) => self.damage += v * rank,
            Reload(v) => self.reload += v * rank,
            Range(v) => self.range += v * rank,
            Blast(v) => self.blast += v * rank,
            Health(v) => self.health += v * rank,
            Repair(v) => self.repair += v * rank,
            Armor(v) => self.armor += v * rank,
            StartGold(v) => self.start_gold += v * rank,
            Income(v) => self.income += v * rank,
            UpgradeDiscount(v) => self.upgrade_discount += v * rank,
            ResearchDiscount(v) => self.research_discount += v * rank,
            Recruit(v) => self.recruit += v * rank,
            ExtraShot => self.extra_shots += 1,
            LastStand => self.last_stand = true,
            Knockback => self.knockback = true,
            DeepRepair => self.deep_repair = true,
            ChiefBane => self.chief_bane = true,
            Spikes => self.spikes = true,
            Bounty => self.bounty = true,
            HeavyVolley => self.heavy_volley = true,
            Arsenal => self.arsenal = true,
            Sap => self.sap = true,
            HealAura => self.heal_aura = true,
        }
    }
}

impl UnitesWar {
    pub(super) fn skills(&self, faction: Faction) -> &SkillBonuses {
        &self.sides[faction].castle.skills
    }

    /// Seconds to train a troop; Quartel shortens it.
    pub(super) fn recruit_interval(&self, faction: Faction) -> f32 {
        RECRUIT_INTERVAL * (1.0 - self.skills(faction).recruit)
    }

    /// `amount` of damage on `faction`'s tower, less its armour. Returns what
    /// the walls took.
    pub(super) fn damage_castle(&mut self, faction: Faction, amount: f32) -> f32 {
        let castle = &mut self.sides[faction].castle;
        let taken = amount * (1.0 - castle.skills.armor).max(0.0);
        let dealt = taken.min(castle.health.max(0.0));
        castle.health -= taken;
        dealt
    }

    /// The learned skills' gifts at the start of a battle.
    pub(super) fn apply_tower_skills(&mut self, faction: Faction) {
        let side = &mut self.sides[faction];
        let skills = side.castle.skills;
        side.coins += skills.start_gold;
        let castle = &mut side.castle;
        castle.max_health *= 1.0 + skills.health;
        castle.health = castle.max_health;
        if skills.arsenal {
            castle.upgrades[TowerUpgrade::BlastArea.index()] = castle.upgrades[TowerUpgrade::BlastArea.index()].max(1);
        }
    }

    /// Última muralha and Bosque protetor, each frame of battle.
    pub(super) fn update_tower_skills(&mut self, dt: f32, width: f32) {
        for faction in [Faction::Player, Faction::Enemy] {
            let skills = *self.skills(faction);
            let castle = &mut self.sides[faction].castle;
            if castle.health <= 0.0 {
                continue;
            }
            if skills.last_stand && !castle.last_stand_used && castle.health < castle.max_health * LAST_STAND_BELOW {
                castle.last_stand_used = true;
                castle.health = (castle.health + castle.max_health * LAST_STAND_HEAL).min(castle.max_health);
                if faction == Faction::Player {
                    self.announce("ULTIMA MURALHA! A TORRE SE REERGUE");
                }
            }
            if skills.heal_aura {
                let x = Self::castle_x(faction, width);
                let heal = HEAL_AURA_RATE * dt.max(0.0);
                for unit in &mut self.units {
                    if unit.faction == faction && unit.alive() && (unit.pos.x - x).abs() <= HEAL_AURA_RANGE {
                        unit.health = (unit.health + heal).min(unit.max_health);
                    }
                }
                let hero = &mut self.sides[faction].hero;
                if hero.alive() && (hero.pos.x - x).abs() <= HEAL_AURA_RANGE {
                    hero.health = (hero.health + heal).min(hero.max_health);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full(kind: TowerKind) -> SkillRanks {
        let tree = kind.skill_tree();
        std::array::from_fn(|b| std::array::from_fn(|t| tree[b][t].max_rank))
    }

    #[test]
    fn every_tree_has_its_own_skills_with_short_known_texts() {
        let mut capstones = Vec::new();
        for kind in TowerKind::ALL {
            let tree = kind.skill_tree();
            for skills in tree {
                assert_eq!(skills.each_ref().map(|s| s.max_rank), [3, 2, 1]);
                for skill in skills {
                    assert!(skill.name.chars().chain(skill.description.chars()).all(UnitesWar::has_glyph));
                    assert!(UnitesWar::text_width(skill.name, 0.85) <= 140.0, "{}", skill.name);
                    assert!(UnitesWar::text_width(skill.description, 0.9) <= 760.0, "{}", skill.description);
                }
            }
            capstones.push(tree.each_ref().map(|skills| skills[2].effect));
            // The whole tree takes 18 points: the top level gives 19.
            assert_eq!(spent(&full(kind)), 18);
            assert!(TowerLevel::of(u32::MAX).skill_points() >= 18);
        }
        for (i, own) in capstones.iter().enumerate() {
            assert!(capstones[..i].iter().all(|other| other != own), "every kind ends its tree its own way");
        }
    }

    #[test]
    fn a_skill_opens_when_the_one_before_it_is_full() {
        let kind = TowerKind::Fortress;
        let mut ranks = SkillRanks::default();
        assert_eq!(can_learn(kind, &ranks, 0, 0, 0), Err(LearnBlock::NoPoints));
        assert_eq!(can_learn(kind, &ranks, 5, 0, 1), Err(LearnBlock::Locked));
        assert_eq!(can_learn(kind, &ranks, 5, 0, 0), Ok(()));
        ranks[0][0] = 2;
        assert_eq!(can_learn(kind, &ranks, 5, 0, 1), Err(LearnBlock::Locked));
        ranks[0][0] = 3;
        assert_eq!(can_learn(kind, &ranks, 5, 0, 0), Err(LearnBlock::Maxed));
        assert_eq!(can_learn(kind, &ranks, 5, 0, 1), Ok(()));
        assert_eq!(can_learn(kind, &ranks, 3, 0, 1), Err(LearnBlock::NoPoints));
        assert!(LearnBlock::NoPoints.text().chars().all(UnitesWar::has_glyph));
    }

    #[test]
    fn ranks_add_up_their_effects() {
        let mut ranks = SkillRanks::default();
        ranks[0] = [3, 2, 1];
        ranks[2][0] = 2;
        let bonuses = SkillBonuses::of(TowerKind::Fortress, &ranks);
        assert!((bonuses.damage - 0.24).abs() < 1e-6);
        assert_eq!((bonuses.range, bonuses.extra_shots, bonuses.start_gold), (30.0, 1, 50.0));
        assert!(!bonuses.last_stand);
        let all = SkillBonuses::of(TowerKind::Sanctuary, &full(TowerKind::Sanctuary));
        assert!(all.sap && all.heal_aura);
        assert!((all.research_discount - 0.2).abs() < 1e-6);
        assert_eq!(SkillBonuses::of(TowerKind::Bombard, &SkillRanks::default()), SkillBonuses::default());
    }

    /// A battle with the player's tower of `kind` and all of its skills.
    fn skilled(kind: TowerKind) -> UnitesWar {
        let mut game = UnitesWar::new();
        game.clan.tower_kind = kind;
        let progress = &mut game.profile.towers[kind.index()];
        progress.xp = 1_000_000;
        progress.skills = full(kind);
        game.start_battle();
        game.enemy_think_timer = 60.0;
        game
    }

    fn enemy_at(game: &mut UnitesWar, x: f32) -> usize {
        game.units.push(Unit::new(UnitKind::Brute, Faction::Enemy, Vec2::new(x, UnitesWar::ground_at(x) - 20.0)));
        game.units.len() - 1
    }

    #[test]
    fn the_players_learned_skills_shape_the_battle_and_the_rivals_has_none() {
        let game = skilled(TowerKind::Fortress);
        let player = &game.sides[Faction::Player];
        assert_eq!(player.coins, STARTING_COINS + 75.0);
        assert!((player.castle.max_health - 2_000.0 * 1.18).abs() < 0.01);
        assert!((game.cannon_damage(Faction::Player) - 20.0 * 1.24).abs() < 0.001);
        assert_eq!(game.cannon_range(Faction::Player), 265.0);
        assert!((game.tower_upgrade_cost(Faction::Player, TowerUpgrade::Repair) - 120.0 * 0.84).abs() < 0.001);
        assert_eq!(game.repair_rate(Faction::Player), 4.0);
        let enemy = &game.sides[Faction::Enemy];
        assert_eq!(enemy.coins, STARTING_COINS);
        assert_eq!(enemy.castle.skills, SkillBonuses::default());
        // A restart keeps them.
        let mut game = game;
        game.reset();
        assert_eq!(game.sides[Faction::Player].coins, STARTING_COINS + 75.0);
    }

    #[test]
    fn salva_dupla_adds_a_shot_and_carga_dupla_doubles_every_third_volley() {
        let mut game = skilled(TowerKind::Fortress);
        let x = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH) + 150.0;
        enemy_at(&mut game, x);
        game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
        assert_eq!(game.cannonballs.len(), 2);

        let mut game = skilled(TowerKind::Bombard);
        enemy_at(&mut game, x);
        let damage = game.cannon_damage(Faction::Player);
        let mut volleys = Vec::new();
        for _ in 0..3 {
            game.cannonballs.clear();
            game.sides[Faction::Player].castle.attack_cooldown = 0.0;
            game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
            volleys.push(game.cannonballs[0].damage);
        }
        assert_eq!(volleys, [damage, damage, damage * 2.0]);
    }

    #[test]
    fn ultima_muralha_lifts_the_tower_once() {
        let mut game = skilled(TowerKind::Fortress);
        let max = game.sides[Faction::Player].castle.max_health;
        game.sides[Faction::Player].castle.health = max * 0.2;
        game.update_tower_skills(0.0, WORLD_WIDTH);
        assert!((game.sides[Faction::Player].castle.health - max * 0.5).abs() < 0.01);
        game.sides[Faction::Player].castle.health = max * 0.1;
        game.update_tower_skills(0.0, WORLD_WIDTH);
        assert_eq!(game.sides[Faction::Player].castle.health, max * 0.1);
    }

    #[test]
    fn armour_and_spikes_answer_blows_on_the_tower() {
        let mut game = skilled(TowerKind::Watchtower);
        let before = game.sides[Faction::Player].castle.health;
        assert!((game.damage_castle(Faction::Player, 100.0) - 88.0).abs() < 0.001);
        assert!((before - game.sides[Faction::Player].castle.health - 88.0).abs() < 0.001);
        assert_eq!(game.damage_castle(Faction::Enemy, 100.0), 100.0);
    }

    #[test]
    fn shots_shove_pay_and_heal_with_their_skills() {
        let x = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH) + 150.0;
        let fire = |kind| {
            let mut game = skilled(kind);
            let index = enemy_at(&mut game, x);
            game.sides[Faction::Player].castle.health = 500.0;
            let coins = game.sides[Faction::Player].coins;
            game.update_castle_attack(Faction::Player, 0.0, WORLD_WIDTH);
            let count = game.cannonballs.len();
            game.update_cannonballs(10.0, count);
            (game.units[index].pos.x, game.sides[Faction::Player].coins - coins, game.sides[Faction::Player].castle.health)
        };
        let (pushed, _, _) = fire(TowerKind::Bastion);
        assert!((pushed - (x + KNOCKBACK)).abs() < 0.001, "Abalo shoves the troop back");
        let (_, paid, _) = fire(TowerKind::Watchtower);
        assert_eq!(paid, BOUNTY);
        let (_, _, health) = fire(TowerKind::Sanctuary);
        assert!(health > 500.0, "Raiz sedenta heals the tower");
    }

    #[test]
    fn bosque_protetor_heals_allies_near_the_tower() {
        let mut game = skilled(TowerKind::Sanctuary);
        let x = UnitesWar::castle_x(Faction::Player, WORLD_WIDTH);
        for offset in [100.0, 400.0] {
            game.units.push(Unit::new(UnitKind::Guard, Faction::Player, Vec2::new(x + offset, 300.0)));
            let unit = game.units.last_mut().unwrap();
            unit.health = 10.0;
        }
        game.update_tower_skills(1.0, WORLD_WIDTH);
        assert_eq!(game.units[0].health, 10.0 + HEAL_AURA_RATE);
        assert_eq!(game.units[1].health, 10.0);
    }

    #[test]
    fn the_rest_of_the_support_skills_apply() {
        let game = skilled(TowerKind::Bastion);
        assert!((game.recruit_interval(Faction::Player) - RECRUIT_INTERVAL * 0.85).abs() < 1e-6);
        let mut game = skilled(TowerKind::Bastion);
        let max = game.sides[Faction::Player].castle.max_health;
        game.sides[Faction::Player].castle.health = max * 0.4;
        assert_eq!(game.repair_rate(Faction::Player), 4.0 * DEEP_REPAIR_FACTOR);
        let game = skilled(TowerKind::Bombard);
        assert_eq!(game.tower_level(Faction::Player, TowerUpgrade::BlastArea), 1);
        let game = skilled(TowerKind::Sanctuary);
        assert!((game.faction_research_cost(Faction::Player, Research::Weapons) - 80.0).abs() < 0.001);
        assert_eq!(game.faction_research_cost(Faction::Enemy, Research::Weapons), 100.0);
    }
}
