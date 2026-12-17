use std::f32::consts::{FRAC_PI_2, PI, TAU};

use redixel::prelude::Vec2;

use crate::{
    arena::{Arena, FlowField, Slide},
    boss::{ATTACK_REST, Attack, Cast, FIRST_ATTACK},
    common::{
        BEAM_LENGTH, BOSS_EVERY, DAMAGE_GROWTH, ENEMY_FIRE_RANGE, FINAL_WAVE, HEALTH_GROWTH, LATE_EXTRA, MAX_ALIVE,
        PACE_GROWTH, PACE_LIMIT, Rgb, Rng, STUN_REST, STUN_TIME, SWARM_EXTRA, from_angle,
    },
    device::stop_at_domes,
    pace::{Paces, catch_up},
};

/// How close a burster gets before lighting its fuse, and how long the fuse burns.
const FUSE_RANGE: f32 = 80.0;
const FUSE_TIME: f32 = 0.6;

/// How long a gazer's aim stays put before it fires, leaving time to dodge.
const GAZER_LOCK: f32 = 0.3;

/// How long an enemy has to be left alone before it heals, if it does, in seconds.
const REGROWTH_REST: f32 = 2.5;

/// How much tougher and more valuable an elite is.
const ELITE_HEALTH: f32 = 2.2;
pub const ELITE_SCORE: u32 = 3;

/// The wave elites start to mix in with the others, how much likelier each
/// wave makes them, and the likeliest they get.
const ELITE_WAVE: u32 = 6;
const ELITE_CHANCE: f32 = 0.0125;
const ELITE_LIMIT: f32 = 0.25;

/// How long a boss is untouchable for between two phases.
pub const SHIFT_TIME: f32 = 2.0;

/// How long an egg takes to hatch, how much of a hive's damage each one soaks
/// up, and the least that gets through.
const HATCH_TIME: f32 = 8.0;
const EGG_COVER: f32 = 0.18;
const EGG_LIMIT: f32 = 0.25;

/// How many eggs a hive lays at once, how long until the next, and how many it
/// looks after at a time.
const CLUTCH: u32 = 2;
const CLUTCH_REST: f32 = 10.0;
pub const MAX_EGGS: u32 = 4;

/// How long a reaper rams for, how long it reels from hitting a rock, and how
/// much of a hit it takes while flying and while reeling.
const REAPER_RUSH: f32 = 0.6;
const DIZZY_TIME: f32 = 3.0;

/// How long a boss thrown back off a dome flies for, and how high it goes.
const BOUNCE_TIME: f32 = 0.55;
pub const BOUNCE_HEIGHT: f32 = 60.0;
/// How long a reaper winds up before ramming, before ramming again, and how fast
/// it rams; how long it still turns towards its target once on its way; and how
/// often it only pretends to, once it is at its fiercest.
const REAPER_WINDUP: f32 = 0.45;
const REAPER_AGAIN: f32 = 0.3;
const REAPER_SPEED: f32 = 1050.0;
const REAPER_TURN: f32 = 0.15;
const REAPER_FEINT: f32 = 0.25;
const REAPER_EXPOSURE: (f32, f32) = (0.45, 2.0);

/// How many mines a boss lays at once, how many copies of itself it calls up,
/// and how many pillars it raises and how far apart.
const MINEFIELD: usize = 7;
const CLONES: u32 = 2;
const PILLARS: usize = 5;
const PILLAR_SPACING: f32 = 70.0;

/// How close the ships can get to a bounty before it runs.
const FLEE_RANGE: f32 = 650.0;
/// How much faster than its kind a bounty runs.
const QUARRY_SPEED: f32 = 1.25;

/// How many pieces trail behind a leviathan's head, how far apart, and how big
/// each is.
const SEGMENTS: usize = 13;
/// How far into a dive a leviathan stops following the ship it will come up
/// under, as a share of it, and how fast its body pours down after it.
const DIVE_LOCK: f32 = 0.65;
const SINK_SPEED: f32 = 700.0;
/// How far a coiling leviathan circles a ship at first and at last, and how fast
/// it goes round, in radians a second.
const COIL_REACH: (f32, f32) = (380.0, 120.0);
const COIL_SPIN: f32 = 2.6;
/// How far a leviathan's breath sweeps to each side, and how fast.
const BREATH_SWEEP: f32 = 0.9;
const BREATH_RATE: f32 = 1.6;
pub const SEGMENT_GAP: f32 = 38.0;
pub const SEGMENT_SIZE: f32 = 54.0;

/// Which way a leviathan breathing `cast` points its head and its breath, as it
/// sweeps from side to side.
fn breath_angle(cast: &Cast, late: f32) -> f32 {
    cast.facing + BREATH_SWEEP * ((cast.elapsed() - late) * BREATH_RATE).sin()
}

/// How far a leviathan weaves to each side of its way, and how fast.
const WEAVE: f32 = 0.8;
const WEAVE_RATE: f32 = 2.2;

/// How far to each side of where it faces a mirror covers, in radians, and how
/// fast it turns to face the ships.
pub const MIRROR_SPAN: f32 = 1.2;
const MIRROR_TURN: f32 = 0.3;

/// How far ahead of a wall a ramming enemy brakes, how much of its speed it keeps
/// as it does, and how long one that lost sight of its target as it wound up waits
/// to try again.
const RAM_BRAKE: f32 = 50.0;
const RAM_SKID: f32 = 0.3;
const RAM_RETRY: f32 = 0.4;

/// How wide a gap a boss that rams has to see a ship through to go for it.
const RAM_SIGHT: f32 = 30.0;

/// How close it gets to one it lost sight of, looking for a way through.
const RAM_CLOSE: f32 = 150.0;

/// How close behind a ship a rock has to be for a reaper to be baited into it, and
/// how long after reeling it falls for that no more.
const BAIT_REACH: f32 = 180.0;
const WARY_TIME: f32 = 8.0;

/// How long a phasing boss stays in reach, flickers before fading, and stays out
/// of reach, in seconds.
const PHASE_SOLID: f32 = 4.0;
pub const PHASE_FLICKER: f32 = 0.8;
const PHASE_GONE: f32 = 2.0;

/// How far to each side the gap in a warden's armor opens, how fast it goes
/// around, both in radians, and how long until its beams come on.
pub const ARMOR_GAP: f32 = 1.1;
const ARMOR_SPIN: f32 = 0.36;
pub const BEAM_WARNING: f32 = 1.5;

/// - `Skitter`: runs straight at the player.
/// - `Spitter`: keeps its distance, strafes, and shoots.
/// - `Burster`: runs in and blows up, hurting other enemies too.
/// - `Behemoth`: slow and tough, firing in fans.
/// - `Amoeba`: breaks into three `Spore`s.
/// - `Gorer`: winds up, then rams.
/// - `Gazer`: takes aim from afar, then fires a single fast shot.
/// - `Mender`: stays back and heals the others, bosses aside.
/// - `Pylon`: stays put, making a boss untouchable.
/// - `Egg`: stays put, shielding a hive, and heals it as it hatches.
/// - `Overlord`, `Hive`, `Reaper`, `Warden`, `Nemesis`: bosses, which hover over
///   walls.
/// - `Twin`: a boss that comes as a pair, each bringing the other back unless both
///   go down close together.
/// - `Leviathan`: a boss with a long armored body trailing behind it, hurt only in
///   its head and the tip of its tail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnemyKind {
    Skitter,
    Spitter,
    Burster,
    Behemoth,
    Amoeba,
    Spore,
    Gorer,
    Gazer,
    Mender,
    Pylon,
    Egg,
    Overlord,
    Hive,
    Reaper,
    Warden,
    Nemesis,
    Twin,
    Leviathan,
}

/// What keeps a boss from being hurt just so.
///
/// - `Generators`: untouchable while its pylons stand.
/// - `Eggs`: shielded by the eggs it lays, which heal it as they hatch.
/// - `Ram`: hurt half as much while it flies, until it is baited into a rock and
///   reels.
/// - `Armor`: wears armor with a single gap, and sweeps the map with beams.
/// - `Mirror`: turns a mirror towards the ships that sends back whatever hits it.
/// - `Phase`: fades out of reach now and then, flickering first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Guard {
    Generators,
    Eggs,
    Ram,
    Armor,
    Mirror,
    Phase,
}

impl Guard {
    pub const ALL: [Guard; 6] = [
        Guard::Generators,
        Guard::Eggs,
        Guard::Ram,
        Guard::Armor,
        Guard::Mirror,
        Guard::Phase,
    ];

    /// Whether a boss of that `kind` can guard itself this way, other than its own,
    /// and still be fair: ramming takes rocks, the nemesis hits too hard to also
    /// hide behind armor, eggs or a mirror all fight long, and a reaper's moment of
    /// reeling is no time to fade away.
    pub fn suits(self, kind: EnemyKind, rocky: bool) -> bool {
        let unfair: bool = match self {
            Guard::Ram => !rocky,
            Guard::Armor | Guard::Eggs | Guard::Mirror => kind == EnemyKind::Nemesis,
            Guard::Phase => kind == EnemyKind::Reaper,
            Guard::Generators => false,
        };
        kind.is_boss() && Some(self) != kind.guard() && !unfair
    }

    /// What a boss guarded this way is called, before what it is.
    fn epithet(self) -> &'static str {
        match self {
            Guard::Generators => "WARDED",
            Guard::Eggs => "BROODING",
            Guard::Ram => "RAMPAGING",
            Guard::Armor => "IRONCLAD",
            Guard::Mirror => "MIRRORED",
            Guard::Phase => "PHASING",
        }
    }
}

/// What an enemy is worth and how it fights, before wave scaling.
///
/// `fire_interval` of zero means it never shoots; `cost` is what it takes out
/// of a wave's budget.
pub struct EnemyStats {
    pub health:        f32,
    pub speed:         f32,
    pub size:          f32,
    pub contact:       f32,
    pub shot_damage:   f32,
    pub fire_interval: f32,
    pub score:         u32,
    pub cost:          u32,
    pub color:         Rgb,
}

const SKITTER: EnemyStats = EnemyStats {
    health:        40.0,
    speed:         290.0,
    size:          24.0,
    contact:       10.0,
    shot_damage:   0.0,
    fire_interval: 0.0,
    score:         10,
    cost:          1,
    color:         (255, 110, 110),
};

impl EnemyKind {
    pub const ALL: [EnemyKind; 18] = [
        EnemyKind::Skitter,
        EnemyKind::Spitter,
        EnemyKind::Burster,
        EnemyKind::Behemoth,
        EnemyKind::Amoeba,
        EnemyKind::Spore,
        EnemyKind::Gorer,
        EnemyKind::Gazer,
        EnemyKind::Mender,
        EnemyKind::Pylon,
        EnemyKind::Egg,
        EnemyKind::Overlord,
        EnemyKind::Hive,
        EnemyKind::Reaper,
        EnemyKind::Warden,
        EnemyKind::Nemesis,
        EnemyKind::Twin,
        EnemyKind::Leviathan,
    ];

    /// The balance table.
    pub fn stats(self) -> EnemyStats {
        match self {
            EnemyKind::Skitter => SKITTER,
            EnemyKind::Spitter => EnemyStats {
                health: 50.0,
                speed: 180.0,
                contact: 8.0,
                shot_damage: 10.0,
                fire_interval: 1.4,
                score: 20,
                cost: 2,
                color: (206, 112, 255),
                ..SKITTER
            },
            EnemyKind::Burster => EnemyStats {
                health: 30.0,
                contact: 0.0,
                score: 20,
                cost: 2,
                color: (255, 80, 200),
                ..SKITTER
            },
            EnemyKind::Behemoth => EnemyStats {
                health:        200.0,
                speed:         95.0,
                size:          36.0,
                contact:       20.0,
                shot_damage:   12.0,
                fire_interval: 2.2,
                score:         50,
                cost:          4,
                color:         (110, 205, 125),
            },
            EnemyKind::Amoeba => EnemyStats {
                health: 90.0,
                speed: 150.0,
                size: 30.0,
                contact: 12.0,
                score: 30,
                cost: 3,
                color: (90, 220, 200),
                ..SKITTER
            },
            EnemyKind::Spore => EnemyStats {
                health: 14.0,
                speed: 310.0,
                size: 18.0,
                contact: 6.0,
                score: 5,
                cost: 0,
                color: (120, 240, 220),
                ..SKITTER
            },
            EnemyKind::Gorer => EnemyStats {
                health: 70.0,
                speed: 170.0,
                size: 30.0,
                contact: 18.0,
                score: 30,
                cost: 3,
                color: (255, 90, 60),
                ..SKITTER
            },
            EnemyKind::Gazer => EnemyStats {
                health: 45.0,
                speed: 150.0,
                contact: 6.0,
                shot_damage: 24.0,
                score: 35,
                cost: 3,
                color: (235, 225, 110),
                ..SKITTER
            },
            EnemyKind::Mender => EnemyStats {
                health: 60.0,
                speed: 190.0,
                contact: 5.0,
                score: 40,
                cost: 3,
                color: (190, 245, 210),
                ..SKITTER
            },
            EnemyKind::Pylon => EnemyStats {
                health: 80.0,
                speed: 0.0,
                size: 36.0,
                contact: 8.0,
                score: 40,
                cost: 0,
                color: (90, 220, 255),
                ..SKITTER
            },
            EnemyKind::Egg => EnemyStats {
                health: 30.0,
                speed: 0.0,
                size: 27.0,
                contact: 0.0,
                score: 15,
                cost: 0,
                color: (225, 240, 120),
                ..SKITTER
            },
            EnemyKind::Overlord => EnemyStats {
                health:        1050.0,
                speed:         130.0,
                size:          76.0,
                contact:       25.0,
                shot_damage:   12.0,
                fire_interval: 1.3,
                score:         500,
                cost:          0,
                color:         (255, 80, 140),
            },
            EnemyKind::Hive => EnemyStats {
                health:        1350.0,
                speed:         90.0,
                size:          84.0,
                contact:       25.0,
                shot_damage:   9.0,
                fire_interval: 0.16,
                score:         700,
                cost:          0,
                color:         (190, 220, 60),
            },
            EnemyKind::Reaper => EnemyStats {
                health:        1500.0,
                speed:         150.0,
                size:          72.0,
                contact:       28.0,
                shot_damage:   12.0,
                fire_interval: 1.1,
                score:         900,
                cost:          0,
                color:         (150, 130, 255),
            },
            EnemyKind::Warden => EnemyStats {
                health:        1200.0,
                speed:         35.0,
                size:          78.0,
                contact:       14.0,
                shot_damage:   10.0,
                fire_interval: 0.42,
                score:         1200,
                cost:          0,
                color:         (255, 200, 70),
            },
            EnemyKind::Nemesis => EnemyStats {
                health:        1600.0,
                speed:         140.0,
                size:          84.0,
                contact:       18.0,
                shot_damage:   12.0,
                fire_interval: 0.9,
                score:         3000,
                cost:          0,
                color:         (255, 60, 90),
            },
            EnemyKind::Twin => EnemyStats {
                health:        700.0,
                speed:         170.0,
                size:          66.0,
                contact:       18.0,
                shot_damage:   11.0,
                fire_interval: 1.0,
                score:         900,
                cost:          0,
                color:         (80, 225, 205),
            },
            EnemyKind::Leviathan => EnemyStats {
                health:        2600.0,
                speed:         230.0,
                size:          96.0,
                contact:       24.0,
                shot_damage:   12.0,
                fire_interval: 1.4,
                score:         1500,
                cost:          0,
                color:         (70, 140, 255),
            },
        }
    }

    pub fn is_boss(self) -> bool {
        self as usize >= EnemyKind::Overlord as usize
    }

    /// Whether it stays wherever it is put.
    pub fn is_rooted(self) -> bool {
        matches!(self, EnemyKind::Pylon | EnemyKind::Egg)
    }

    /// How many phases it fights in.
    pub fn phases(self) -> u32 {
        match self {
            EnemyKind::Overlord | EnemyKind::Hive => 2,
            EnemyKind::Reaper | EnemyKind::Warden | EnemyKind::Nemesis | EnemyKind::Leviathan => 3,
            _ => 1,
        }
    }

    /// The boss that ends `wave`, if one does: those of the campaign in turn.
    fn boss_of(wave: u32) -> Option<EnemyKind> {
        let bosses: &[EnemyKind] = &Self::ALL[EnemyKind::Overlord as usize..=EnemyKind::Nemesis as usize];
        (wave > 0 && wave.is_multiple_of(BOSS_EVERY)).then(|| bosses[(wave / BOSS_EVERY - 1) as usize % bosses.len()])
    }

    /// One of the bosses of the campaign, any of them.
    pub fn campaign_boss(rng: &mut Rng) -> EnemyKind {
        let bosses: &[EnemyKind] = &Self::ALL[EnemyKind::Overlord as usize..=EnemyKind::Nemesis as usize];
        bosses[rng.index(bosses.len())]
    }

    fn any_boss(rng: &mut Rng) -> EnemyKind {
        let bosses: &[EnemyKind] = &Self::ALL[EnemyKind::Overlord as usize..];
        bosses[rng.index(bosses.len())]
    }

    /// How it guards itself, for a boss that has a single way to. The nemesis
    /// goes through several.
    pub fn guard(self) -> Option<Guard> {
        match self {
            EnemyKind::Overlord => Some(Guard::Generators),
            EnemyKind::Hive => Some(Guard::Eggs),
            EnemyKind::Reaper => Some(Guard::Ram),
            EnemyKind::Warden => Some(Guard::Armor),
            _ => None,
        }
    }
}

/// What an enemy is in the middle of, and for how much longer.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Mode {
    Roam,
    Windup(f32),
    Rush(f32),
}

/// What an enemy did this step beyond moving: the velocities of the bullets it
/// fired, what it called in, whether it healed the others, how many eggs it
/// laid, and whether it crashed or fired the player's own charged shot.
/// `volleys` are shots fired from elsewhere than itself, where from and how fast,
/// and `seekers` orbs let go that chase the ships. `begun` is a move it started
/// warning of, and `struck` one that landed. `mines` and `pillars` are where it
/// lays mines and raises pillars, and `clones` how many copies of itself it
/// calls up.
#[derive(Default)]
pub struct Intent {
    pub shots:   Vec<Vec2>,
    pub summons: Vec<EnemyKind>,
    pub heals:   bool,
    pub eggs:    u32,
    pub crashed: bool,
    pub landed:  bool,
    pub mimics:  bool,
    pub volleys: Vec<(Vec2, Vec2)>,
    pub seekers: Vec<Vec2>,
    pub begun:   Option<Attack>,
    pub struck:  Option<Attack>,
    pub mines:   Vec<Vec2>,
    pub pillars: Vec<Vec2>,
    pub clones:  u32,
}

/// How much tougher, or stronger, than in the first wave enemies are in `wave`.
fn grown(wave: u32, (early, late, beyond): (f32, f32, f32)) -> f32 {
    let early_waves: f32 = wave.clamp(1, BOSS_EVERY) as f32 - 1.0;
    let late_waves: f32 = wave.clamp(BOSS_EVERY, FINAL_WAVE) as f32 - BOSS_EVERY as f32;
    let extra_waves: i32 = wave.saturating_sub(FINAL_WAVE) as i32;
    (1.0 + early * early_waves + late * late_waves) * beyond.powi(extra_waves)
}

/// What enemy health is multiplied by in `wave`.
pub fn toughness(wave: u32) -> f32 {
    grown(wave, HEALTH_GROWTH)
}

/// What enemy damage is multiplied by in `wave`.
pub fn ferocity(wave: u32) -> f32 {
    grown(wave, DAMAGE_GROWTH)
}

/// How much quicker to move and shoot enemies are in `wave`.
fn pace(wave: u32) -> f32 {
    (1.0 + PACE_GROWTH * wave.saturating_sub(BOSS_EVERY) as f32).min(PACE_LIMIT)
}

/// How likely an enemy of an ordinary `wave` is to be an elite.
pub fn elite_chance(wave: u32) -> f32 {
    ((wave + 1).saturating_sub(ELITE_WAVE) as f32 * ELITE_CHANCE).min(ELITE_LIMIT)
}

/// How long an enemy still shows that it lagged behind after time catches up.
const LAG_TIME: f32 = 0.45;

/// What a weapon can leave an enemy suffering from, or time running slow for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ailment {
    Burn,
    Chill,
    Stun,
    Venom,
    Lag,
}

impl Ailment {
    pub const ALL: [Ailment; 5] = [
        Ailment::Burn,
        Ailment::Chill,
        Ailment::Stun,
        Ailment::Venom,
        Ailment::Lag,
    ];
}

/// - `venom`, `venom_time`: the damage venom does each second, and for how long.
/// - `lag`: for how long it still shows that time runs slow for it.
/// - `devoured`: swallowed whole, falling without bursting or splitting.
/// - `bends`: how long the light of each of its beams, then of its jets, is held
///   back at each piece of the way, by fields it goes through or went through.
/// - `phase`: how far into the fight a boss is, from 1, and `shifting` how much
///   longer it is untouchable for, having just moved on to another. `broke` is
///   set as it does.
/// - `guard`: what keeps a boss from being hurt just so, if one thing does.
/// - `wards`: how many pylons or eggs protect it.
/// - `dizzy`: how much longer a reaper reels for.
/// - `bounce`: how much longer a boss thrown back off a dome is in the air, and
///   `hop` from and to where it flies.
/// - `baited`: whether the ram it is on is at a ship before a rock, and `wary` how
///   much longer it falls for that no more.
/// - `turn`: where the gap in a warden's armor is, in radians, and `beam_rest`
///   how long until its beams come on.
/// - `deflect_rest`: how long until its armor sends another shot back.
/// - `quarry`: runs from the ships with a bounty on it.
/// - `illusion`: a boss's copy, bursting at a touch and harming nobody.
/// - `barrier`: a pillar a boss raised, which nothing hurts.
/// - `trail`: where the pieces of a leviathan's body are, from its neck to the
///   tip of its tail.
/// - `attacks`: the moves a boss takes turns making, one more for each phase, and
///   `cast` the one it is making; `mark` is where it aimed that.
/// - `slayer`: which ship last hurt it, of those in [`World::players`](crate::world::World::players).
#[derive(Clone)]
pub struct Enemy {
    pub id:                u32,
    pub kind:              EnemyKind,
    pub pos:               Vec2,
    pub vel:               Vec2,
    pub health:            f32,
    pub max_health:        f32,
    pub flash:             f32,
    pub burn:              f32,
    pub chill:             f32,
    pub stun:              f32,
    pub venom:             f32,
    pub venom_time:        f32,
    pub lag:               f32,
    pub bends:             Vec<Vec<f32>>,
    pub devoured:          bool,
    pub fuse:              Option<f32>,
    pub elite:             bool,
    pub mode:              Mode,
    pub aim:               Vec2,
    pub phase:             u32,
    pub shifting:          f32,
    pub broke:             bool,
    pub guard:             Option<Guard>,
    pub wards:             u32,
    pub dizzy:             f32,
    pub bounce:            f32,
    hop:                   (Vec2, Vec2),
    baited:                bool,
    wary:                  f32,
    pub turn:              f32,
    pub beam_rest:         f32,
    pub deflect_rest:      f32,
    pace:                  f32,
    pub strafe:            f32,
    fire_timer:            f32,
    special_timer:         f32,
    summon_timer:          f32,
    clutch_timer:          f32,
    stun_rest:             f32,
    calm:                  f32,
    volley:                u32,
    summoned:              bool,
    pub slayer:            usize,
    pub attacks:           Vec<Attack>,
    pub trail:             Vec<Vec2>,
    pub burrow:            Vec2,
    pub quarry:            bool,
    pub illusion:          bool,
    pub barrier:           bool,
    pub cast:              Option<Cast>,
    pub mark:              Vec2,
    attack_timer:          f32,
    pub(crate) calm_clock: f32,
    pub(crate) casts:      u32,
    rushes:                u32,
}

impl Enemy {
    /// Spawns an enemy with its health scaled for `wave`. What guards a boss stops
    /// growing with the end of the campaign, for a boss beyond it to be laying eggs
    /// no faster than they can be broken.
    pub fn new(id: u32, kind: EnemyKind, pos: Vec2, wave: u32, rng: &mut Rng) -> Self {
        let stats: EnemyStats = kind.stats();
        let grown: u32 = if kind.is_rooted() { wave.min(FINAL_WAVE) } else { wave };
        let health: f32 = stats.health * toughness(grown);

        Self {
            id,
            kind,
            pos,
            vel: Vec2::ZERO,
            health,
            max_health: health,
            flash: 0.0,
            burn: 0.0,
            chill: 0.0,
            stun: 0.0,
            venom: 0.0,
            venom_time: 0.0,
            lag: 0.0,
            bends: Vec::new(),
            devoured: false,
            fuse: (kind == EnemyKind::Egg).then_some(HATCH_TIME),
            elite: false,
            slayer: 0,
            mode: Mode::Roam,
            aim: Vec2::X,
            phase: 1,
            shifting: 0.0,
            broke: false,
            guard: kind.guard(),
            wards: 0,
            dizzy: 0.0,
            bounce: 0.0,
            hop: (pos, pos),
            baited: false,
            wary: 0.0,
            turn: rng.unit() * TAU,
            beam_rest: 2.0 * BEAM_WARNING,
            deflect_rest: 0.0,
            pace: if kind.is_boss() { 1.0 } else { pace(wave) },
            strafe: if rng.unit() < 0.5 { 1.0 } else { -1.0 },
            fire_timer: stats.fire_interval * (0.5 + rng.unit() * 0.5),
            special_timer: 1.0 + rng.unit(),
            summon_timer: 1.5 + rng.unit(),
            clutch_timer: 2.0,
            stun_rest: 0.0,
            calm: 0.0,
            volley: 0,
            summoned: false,
            attacks: Vec::new(),
            quarry: false,
            illusion: false,
            barrier: false,
            burrow: pos,
            trail: if kind == EnemyKind::Leviathan {
                (1..=SEGMENTS)
                    .map(|i: usize| pos + Vec2::Y * (SEGMENT_GAP * i as f32))
                    .collect()
            } else {
                Vec::new()
            },
            cast: None,
            mark: pos,
            attack_timer: FIRST_ATTACK,
            calm_clock: 0.0,
            casts: 0,
            rushes: 0,
        }
    }

    /// Makes it an elite.
    pub fn promote(&mut self) {
        self.elite = true;
        self.max_health *= ELITE_HEALTH;
        self.health = self.max_health;
    }

    /// Makes it that much quicker, or a boss only a little.
    pub fn hasten(&mut self, by: f32) {
        self.pace *= 1.0 + if self.kind.is_boss() { by * 0.25 } else { by };
    }

    /// Makes it weaker.
    pub fn sicken(&mut self, share: f32) {
        self.max_health *= share;
        self.health = self.max_health;
    }

    /// Stops it for a moment, unless it is a boss or was just stopped.
    pub fn freeze(&mut self) {
        if !self.kind.is_boss() && self.stun_rest <= 0.0 {
            self.stun = STUN_TIME;
            self.stun_rest = STUN_REST;
        }
    }

    /// The most and the least health it can have in its current phase.
    fn phase_span(&self) -> (f32, f32) {
        let phases: u32 = self.kind.phases();
        let share = |left: u32| -> f32 { self.max_health * left as f32 / phases as f32 };
        (share(phases + 1 - self.phase), share(phases - self.phase))
    }

    /// Takes `damage` from something at `from`, or however much of it gets
    /// through, and reports whether any did. A boss never loses more than is
    /// left of its current phase.
    /// What is left of it once dealt its last blow, shaking and flickering for
    /// `agony` seconds before it blows up: it stays put, and nothing ails it.
    pub fn husk(&self, agony: f32) -> Self {
        Self {
            vel: Vec2::ZERO,
            shifting: agony,
            mode: Mode::Windup(agony),
            burn: 0.0,
            chill: 0.0,
            stun: 0.0,
            venom: 0.0,
            ..self.clone()
        }
    }

    pub fn hurt(&mut self, damage: f32, from: Vec2) -> bool {
        let damage: f32 = damage * self.exposure(from);
        if damage <= 0.0 {
            return false;
        }

        self.calm = 0.0;
        self.health -= damage;
        let (_, floor): (f32, f32) = self.phase_span();
        if self.phase < self.kind.phases() && self.health <= floor {
            self.health = floor;
            self.phase += 1;
            self.shifting = SHIFT_TIME;
            self.broke = true;
            self.dizzy = 0.0;
            self.mode = Mode::Roam;
            self.beam_rest = SHIFT_TIME + BEAM_WARNING;
            self.cast = None;
            self.attack_timer = self.attack_timer.max(SHIFT_TIME + 1.5);
        }
        true
    }

    /// Heals by that share of its health every second, once left alone for a while.
    pub fn regrow(&mut self, share: f32, dt: f32) {
        self.calm += dt;
        if self.calm > REGROWTH_REST && self.health > 0.0 && !self.kind.is_boss() && !self.kind.is_rooted() {
            self.mend(self.max_health * share * dt);
        }
    }

    /// Gets `amount` of health back, short of undoing a phase.
    pub fn mend(&mut self, amount: f32) {
        let (ceiling, _): (f32, f32) = self.phase_span();
        self.health = (self.health + amount).min(ceiling).max(self.health);
    }

    /// What it is called: a boss with another's way of guarding itself goes by
    /// both.
    pub fn name(&self) -> String {
        let kind: String = format!("{:?}", self.kind).to_uppercase();
        match self.guard {
            Some(guard) if self.guard != self.kind.guard() => format!("{} {kind}", guard.epithet()),
            _ => kind,
        }
    }

    /// Whether it is the nemesis, guarding itself one way after another.
    fn gauntlet(&self) -> bool {
        self.kind == EnemyKind::Nemesis && self.guard.is_none()
    }

    /// Whether pylons protect it, if there are any.
    pub fn needs_pylons(&self) -> bool {
        self.guard == Some(Guard::Generators) || (self.gauntlet() && self.phase == 1)
    }

    /// Whether it wears armor with a single gap in it.
    pub fn armored(&self) -> bool {
        self.guard == Some(Guard::Armor) || (self.gauntlet() && self.phase == 2)
    }

    /// Whether it lays eggs that shield it.
    pub fn broods(&self) -> bool {
        self.guard == Some(Guard::Eggs)
    }

    /// The special move it makes: how close it has to be, how long it winds up,
    /// and how long it rests afterwards.
    fn special(&self) -> Option<(f32, f32, f32)> {
        match self.kind {
            _ if self.guard == Some(Guard::Ram) => Some((600.0, REAPER_WINDUP, 2.6)),
            EnemyKind::Nemesis if self.gauntlet() => Some((700.0, 0.6, 2.2)),
            EnemyKind::Gorer => Some((430.0, 0.6, 1.6)),
            EnemyKind::Gazer => Some((ENEMY_FIRE_RANGE, 1.1, 1.8)),
            _ => None,
        }
    }

    /// Whether `from` faces the gap in its armor.
    fn faces_gap(&self, from: Vec2) -> bool {
        let gap: Vec2 = from - self.pos;
        let off: f32 = (gap.y.atan2(gap.x) - self.turn + PI).rem_euclid(TAU) - PI;
        gap.length_sq() < 1.0 || off.abs() < ARMOR_GAP
    }

    /// Whether its armor or its mirror stops whatever comes from `from`. Neither
    /// covers the tip of a leviathan's tail.
    pub fn deflects(&self, from: Vec2) -> bool {
        let bare: bool = self
            .trail
            .last()
            .is_some_and(|tail: &Vec2| (from - *tail).length() < 1.5 * SEGMENT_SIZE);
        !bare && ((self.armored() && !self.faces_gap(from)) || (self.mirrored() && self.faces_mirror(from)))
    }

    /// Has each piece of a leviathan's body keep up with the one before it.
    fn follow(&mut self) {
        let mut ahead: Vec2 = self.pos;
        for piece in &mut self.trail {
            let gap: Vec2 = *piece - ahead;
            if gap.length() > SEGMENT_GAP {
                *piece = ahead + gap.normalise() * SEGMENT_GAP;
            }
            ahead = *piece;
        }
    }

    /// Whether it turns a mirror towards the ships.
    pub fn mirrored(&self) -> bool {
        self.guard == Some(Guard::Mirror)
    }

    /// Whether `from` faces its mirror.
    fn faces_mirror(&self, from: Vec2) -> bool {
        let gap: Vec2 = from - self.pos;
        let off: f32 = (gap.y.atan2(gap.x) - self.turn + PI).rem_euclid(TAU) - PI;
        off.abs() < MIRROR_SPAN
    }

    /// Where it is in fading in and out of reach, for a boss that does: how long
    /// until it fades, flickering for the last of it, or else how long until it is
    /// back. None for one that never fades.
    fn phase_cycle(&self) -> Option<f32> {
        (self.guard == Some(Guard::Phase)).then(|| self.calm_clock.rem_euclid(PHASE_SOLID + PHASE_GONE))
    }

    /// Whether it is out of reach, shots and all going through it.
    pub fn phased(&self) -> bool {
        self.phase_cycle().is_some_and(|t: f32| t >= PHASE_SOLID)
    }

    /// Whether it is out of reach of shots and ships: up in the air leaping, or
    /// down in the void diving.
    pub fn airborne(&self) -> bool {
        self.bounce > 0.0 || self.cast.is_some_and(|c: Cast| c.airborne() || c.submerged())
    }

    /// Throws it back up off a dome, to come down at `to` and reel for `daze`
    /// once it does.
    pub fn throw_back(&mut self, to: Vec2, daze: f32) {
        self.hop = (self.pos, to);
        self.bounce = BOUNCE_TIME;
        self.cast = None;
        self.mode = Mode::Roam;
        self.dizzy = self.dizzy.max(daze);
    }

    /// How high it flies, thrown back off a dome.
    pub fn bounce_height(&self) -> f32 {
        let flown: f32 = 1.0 - self.bounce / BOUNCE_TIME;
        if self.bounce > 0.0 {
            BOUNCE_HEIGHT * 4.0 * flown * (1.0 - flown)
        } else {
            0.0
        }
    }

    /// Where the jets of plasma of a boss spinning them come out and point:
    /// one more for each phase, from two up, turning together.
    pub fn jets(&self) -> Vec<(Vec2, f32)> {
        (0..self.jet_count())
            .map(|i: usize| {
                let angle: f32 = self.jet_angle(i, 0.0);
                (self.pos + from_angle(angle) * (self.kind.stats().size * 0.45), angle)
            })
            .collect()
    }

    fn jet_count(&self) -> usize {
        match self.cast.map(|c: Cast| c.attack) {
            Some(Attack::Breath) => 1,
            Some(Attack::Spiral) => 1 + self.phase.clamp(1, 3) as usize,
            _ => 0,
        }
    }

    /// Where its jet `i` pointed `late` seconds ago.
    fn jet_angle(&self, i: usize, late: f32) -> f32 {
        match self.cast {
            Some(cast) if cast.attack == Attack::Breath => breath_angle(&cast, late),
            Some(cast) => {
                let spin: f32 = cast.facing + crate::boss::JET_SPIN * (cast.elapsed() - late);
                spin + TAU * i as f32 / self.jet_count() as f32
            }
            None => 0.0,
        }
    }

    /// The way each of its jets goes, bent where it goes through a field, as far
    /// as the first dome in its way.
    pub fn jet_paths(&self, paces: &Paces, domes: &[(Vec2, f32)]) -> Vec<Vec<Vec2>> {
        let beams: usize = self.beams().len();
        (0..self.jet_count())
            .map(|i: usize| self.line_path((paces, domes), beams + i, 0.0).0)
            .collect()
    }

    /// Where each of its beams and jets that is on leans on a dome, which of
    /// `domes` it is, and where on its rim.
    pub fn leaning_on_domes(&self, paces: &Paces, domes: &[(Vec2, f32)]) -> Vec<(usize, Vec2)> {
        let beams: usize = if self.beam_rest <= 0.0 { self.beams().len() } else { 0 };
        let jets: usize = if self.cast.is_some_and(|c: Cast| c.active) {
            self.jet_count()
        } else {
            0
        };
        let all: usize = self.beams().len();
        (0..beams)
            .chain(all..all + jets)
            .filter_map(|k: usize| {
                let (path, dome): (Vec<Vec2>, Option<usize>) = self.line_path((paces, domes), k, 0.0);
                dome.map(|dome: usize| (dome, path[path.len() - 1]))
            })
            .collect()
    }

    /// Where its line `k`, of its beams and then its jets, comes out and how far
    /// it reaches.
    fn line(&self, k: usize) -> (Vec2, f32) {
        let beams: usize = self.beams().len();
        if k < beams {
            return (self.pos, BEAM_LENGTH);
        }
        let length: f32 = self.cast.map_or(0.0, |c: Cast| c.jet_length());
        (self.jets()[k - beams].0, length)
    }

    /// Where its line `k` pointed `late` seconds ago, time running at `pace` for it.
    fn line_angle(&self, k: usize, late: f32, pace: f32) -> f32 {
        let beams: &[f32] = self.beams();
        match beams.get(k) {
            Some(beam) => self.turn + beam - self.beam_spin() * pace * late,
            None => self.jet_angle(k - beams.len(), late * pace),
        }
    }

    /// The way its line `k` goes from `start` away out to its end, or to the first
    /// dome in its way, and which of `domes` that is.
    fn line_path(&self, (paces, domes): (&Paces, &[(Vec2, f32)]), k: usize, start: f32) -> (Vec<Vec2>, Option<usize>) {
        let ((from, length), pace): ((Vec2, f32), f32) = (self.line(k), paces.around(self));
        let kept: &[f32] = self.bends.get(k).map_or(&[], |b: &Vec<f32>| b.as_slice());
        let path: Vec<Vec2> = Paces::path(from, (start, length), |late: f32| self.line_angle(k, late, pace), kept);
        stop_at_domes(path, domes, self.pos)
    }

    /// Bends each of its beams and jets as far as the fields they go through hold
    /// their light back, and lets them straighten out again no faster than it
    /// catches up.
    pub fn step_bends(&mut self, paces: &Paces, dt: f32) {
        let (lines, pace): (usize, f32) = (self.beams().len() + self.jet_count(), paces.around(self));
        self.bends.resize(lines, Vec::new());
        for k in 0..lines {
            let (from, length): (Vec2, f32) = self.line(k);
            let now: Vec<f32> =
                paces.lateness(from, length, |late: f32| self.line_angle(k, late, pace), &self.bends[k]);
            catch_up(&mut self.bends[k], &now, dt);
        }
    }

    /// How fast its beams turn, in radians a second.
    pub fn beam_spin(&self) -> f32 {
        if !self.armored() || self.stun > 0.0 || self.shifting > 0.0 || self.dizzy > 0.0 {
            return 0.0;
        }
        self.strafe * ARMOR_SPIN * (0.75 + 0.25 * self.phase as f32)
    }

    /// The way each of its beams goes from `start` away out to its end, bent where
    /// it goes through a field, as far as the first dome in its way.
    pub fn beam_paths(&self, paces: &Paces, domes: &[(Vec2, f32)], start: f32) -> Vec<Vec<Vec2>> {
        (0..self.beams().len())
            .map(|k: usize| self.line_path((paces, domes), k, start).0)
            .collect()
    }

    /// Whether it is about to fade out of reach.
    pub fn flickering(&self) -> bool {
        self.phase_cycle()
            .is_some_and(|t: f32| (PHASE_SOLID - PHASE_FLICKER..PHASE_SOLID).contains(&t))
    }

    /// The share of the damage coming from `from` that gets through.
    fn exposure(&self, from: Vec2) -> f32 {
        match self.guard {
            _ if self.shifting > 0.0 || self.deflects(from) || self.phased() || self.airborne() || self.barrier => 0.0,
            _ if self.needs_pylons() && self.wards > 0 => 0.0,
            Some(Guard::Eggs) => (1.0 - EGG_COVER * self.wards as f32).max(EGG_LIMIT),
            Some(Guard::Ram) if self.dizzy > 0.0 => REAPER_EXPOSURE.1,
            Some(Guard::Ram) => REAPER_EXPOSURE.0,
            _ => 1.0,
        }
    }

    /// What it is suffering from, and for how many more seconds.
    pub fn ailments(&self) -> impl Iterator<Item = (Ailment, f32)> {
        [self.burn, self.chill, self.stun, self.venom_time, self.lag]
            .into_iter()
            .zip(Ailment::ALL)
            .filter(|(left, _): &(f32, Ailment)| *left > 0.0)
            .map(|(left, ailment): (f32, Ailment)| (ailment, left))
    }

    /// What it takes to hurt it, for a boss that will not be hurt just so.
    pub fn hint(&self) -> Option<&'static str> {
        match self.guard {
            _ if self.shifting > 0.0 => None,
            _ if self.needs_pylons() && self.wards > 0 => Some("DESTROY THE GENERATORS"),
            Some(Guard::Eggs) if self.wards > 0 => Some("BREAK ITS EGGS"),
            Some(Guard::Ram) if self.dizzy > 0.0 => Some("NOW! HIT IT!"),
            Some(Guard::Ram) => Some("BAIT IT INTO A ROCK"),
            _ if self.armored() => Some("SHOOT THROUGH THE GAP"),
            Some(Guard::Mirror) => Some("HIT IT FROM THE SIDES"),
            Some(Guard::Phase) if self.phased() => Some("WAIT FOR IT TO COME BACK"),
            _ if self.kind == EnemyKind::Twin => Some("DOWN BOTH TOGETHER"),
            _ if self.kind == EnemyKind::Leviathan => Some("HIT ITS HEAD OR ITS TAIL"),
            _ => None,
        }
    }

    /// The angles its beams sweep the map at.
    pub fn beams(&self) -> &'static [f32] {
        match (self.kind, self.phase) {
            _ if !self.armored() || self.shifting > 0.0 => &[],
            (EnemyKind::Warden, 2) => &[PI - FRAC_PI_2 * 0.6, PI + FRAC_PI_2 * 0.6],
            (EnemyKind::Warden, 3) => &[PI, PI - FRAC_PI_2 * 0.9, PI + FRAC_PI_2 * 0.9],
            _ => &[PI],
        }
    }

    /// Whether a burster's fuse has burned out, or an egg has hatched.
    pub fn detonated(&self) -> bool {
        self.fuse.is_some_and(|fuse: f32| fuse <= 0.0)
    }

    /// Moves by `delta`: sliding along walls, or over them for a boss.
    pub fn shift(&mut self, arena: &Arena, delta: Vec2) {
        let size: f32 = self.kind.stats().size;

        if self.kind.is_boss() {
            self.pos = arena.confine(self.pos + delta, size / 2.0);
            return;
        }

        let slide: Slide = arena.slide(self.pos, size, delta);
        self.pos = slide.pos;
    }

    /// Runs the AI for one step against a player at `target`.
    pub fn step(&mut self, dt: f32, target: Vec2, arena: &Arena, flow: &FlowField) -> Intent {
        let stats: EnemyStats = self.kind.stats();
        let to_target: Vec2 = target - self.pos;
        let toward: Vec2 = to_target.normalise();
        let distance: f32 = to_target.length();
        let ram: bool = self.guard == Some(Guard::Ram);
        let clear: bool = match self.kind.is_boss() {
            true => !ram || arena.clear_path(self.pos, target, RAM_SIGHT),
            false => arena.clear_path(self.pos, target, stats.size),
        };
        let mut intent: Intent = Intent::default();
        if self.bounce > 0.0 {
            self.bounce = (self.bounce - dt).max(0.0);
            let flown: f32 = 1.0 - self.bounce / BOUNCE_TIME;
            self.pos = self.hop.0.lerp(self.hop.1, flown * (2.0 - flown));
            self.vel = Vec2::ZERO;
            intent.landed = self.bounce == 0.0;
            return intent;
        }

        self.flash = (self.flash - dt).max(0.0);
        self.burn = (self.burn - dt).max(0.0);
        self.chill = (self.chill - dt).max(0.0);
        self.venom_time = (self.venom_time - dt).max(0.0);
        self.stun_rest = (self.stun_rest - dt).max(0.0);
        self.deflect_rest = (self.deflect_rest - dt).max(0.0);
        self.beam_rest = (self.beam_rest - dt).max(0.0);
        if self.stun > 0.0 || self.shifting > 0.0 || self.dizzy > 0.0 {
            self.stun = (self.stun - dt).max(0.0);
            self.shifting = (self.shifting - dt).max(0.0);
            self.dizzy = (self.dizzy - dt).max(0.0);
            self.vel = Vec2::ZERO;
            return intent;
        }
        self.wary = (self.wary - dt).max(0.0);

        self.step_fuse(dt, clear && distance < FUSE_RANGE);
        if self.kind.is_rooted() {
            self.vel = Vec2::ZERO;
            return intent;
        }
        self.turn += self.beam_spin() * dt;
        if self.mirrored() {
            let off: f32 = (toward.y.atan2(toward.x) - self.turn + PI).rem_euclid(TAU) - PI;
            self.turn += off.clamp(-MIRROR_TURN * dt, MIRROR_TURN * dt);
        }
        self.calm_clock += dt;
        if self.step_cast(dt, target, arena, &mut intent) {
            let still: bool = self.cast.is_some_and(|c: Cast| {
                matches!(
                    c.attack,
                    Attack::Cataclysm | Attack::Slam | Attack::Pull | Attack::Dive | Attack::Coil
                )
            });
            let drift: Vec2 = if still {
                Vec2::ZERO
            } else {
                self.orbit(toward, distance, 280.0) * (stats.speed * 0.5)
            };
            self.vel = self.vel.lerp(drift, (dt * 8.0).min(1.0));
            self.shift(arena, self.vel * dt);
            if self.cast.is_some_and(|c: Cast| c.submerged()) {
                self.sink(dt);
            } else {
                self.follow();
            }
            let spinning: bool = self.cast.is_some_and(|c: Cast| c.attack == Attack::Spiral && c.active);
            if !spinning && !self.airborne() {
                self.fire(dt, target, arena, &stats, &mut intent);
            }
            self.summon(dt, &mut intent);
            return intent;
        }
        if ram && matches!(self.mode, Mode::Windup(_)) {
            let edge: Vec2 = target + toward * BAIT_REACH;
            self.baited = self.wary <= 0.0 && Self::meets_rock(arena, target, edge);
        }
        self.step_special(dt, toward, clear, distance, &mut intent);

        let heading: Vec2 = match self.kind {
            EnemyKind::Spitter if clear => self.orbit(toward, distance, 240.0),
            EnemyKind::Gazer if clear => self.orbit(toward, distance, 520.0),
            EnemyKind::Mender if clear => self.orbit(toward, distance, 420.0),
            _ if self.quarry && distance < FLEE_RANGE => -toward,
            _ if self.quarry => self.orbit(toward, distance, FLEE_RANGE),
            EnemyKind::Leviathan => {
                let side: Vec2 = Vec2::new(-toward.y, toward.x);
                (toward + side * (WEAVE * (self.calm_clock * WEAVE_RATE).sin())).normalise()
            }
            kind if kind.is_boss() && !clear => self.orbit(toward, distance, RAM_CLOSE),
            kind if kind.is_boss() => self.orbit(toward, distance, 280.0),
            _ if clear || !flow.is_stale(self.pos) => toward,
            _ => flow.direction(self.pos),
        };

        self.vel = match self.mode {
            Mode::Rush(_) if self.guard == Some(Guard::Ram) => self.aim * REAPER_SPEED,
            Mode::Rush(_) => self.aim * 820.0,
            Mode::Windup(_) => self.vel.lerp(Vec2::ZERO, (dt * 8.0).min(1.0)),
            Mode::Roam => {
                let lit: f32 = if self.fuse.is_some() { 0.4 } else { 1.0 };
                let chilled: f32 = match self.chill > 0.0 {
                    true if self.kind.is_boss() => 0.75,
                    true => 0.45,
                    false => 1.0,
                };
                let quick: f32 = 1.0 + (self.pace - 1.0) * 0.5;
                let running: f32 = if self.quarry { QUARRY_SPEED } else { 1.0 };
                let speed: f32 = stats.speed * quick * lit * chilled * running;
                self.vel.lerp(heading * speed, (dt * 8.0).min(1.0))
            }
        };
        self.crash(dt, arena, &stats, &mut intent);
        self.brake(arena, &stats);
        self.shift(arena, self.vel * dt);
        self.follow();

        if self.mode == Mode::Roam && !self.quarry {
            self.fire(dt, target, arena, &stats, &mut intent);
        }
        self.summon(dt, &mut intent);
        intent
    }

    /// Keeps what it suffers from going at the usual speed of time even where that
    /// is slower for it, and marks it as lagging behind there.
    pub fn linger(&mut self, dt: f32, paces: &Paces) {
        self.lag = (self.lag - dt).max(0.0);
        let pace: f32 = paces.around(self);
        if pace < 1.0 {
            self.lag = LAG_TIME;
            let behind: f32 = dt * (1.0 - pace);
            self.flash = (self.flash - behind).max(0.0);
            self.burn = (self.burn - behind).max(0.0);
            self.venom_time = (self.venom_time - behind).max(0.0);
        }
    }

    /// Whether something going straight from `from` to `to` runs into a wall, other
    /// than one it starts out over.
    fn meets_rock(arena: &Arena, from: Vec2, to: Vec2) -> bool {
        let way: Vec2 = to - from;
        let steps: usize = (way.length() / (crate::arena::CELL / 4.0)).ceil() as usize;
        let solid = |k: usize| -> bool { arena.solid_at(from + way * (k as f32 / steps.max(1) as f32)) };
        (1..=steps).any(|k: usize| solid(k) && !solid(k - 1))
    }

    /// Has an enemy on its way to ramming a wall brake short of it, unless it is a
    /// reaper baited into that.
    fn brake(&mut self, arena: &Arena, stats: &EnemyStats) {
        if self.baited || !matches!(self.mode, Mode::Rush(_)) {
            return;
        }
        let nose: Vec2 = self.pos + self.aim * (stats.size / 2.0);
        let ahead: Vec2 = self.aim * RAM_BRAKE;
        let stops: bool = match self.kind.is_boss() {
            true => Self::meets_rock(arena, nose, nose + ahead),
            false => !arena.clear_path(self.pos, nose + ahead, stats.size),
        };
        if stops {
            self.mode = Mode::Rush(0.0);
            self.vel *= RAM_SKID;
        }
    }

    /// Has a reaper baited into a rock, or the edge of the map, reel from ramming it.
    fn crash(&mut self, dt: f32, arena: &Arena, stats: &EnemyStats, intent: &mut Intent) {
        if !self.baited || !matches!(self.mode, Mode::Rush(_)) {
            return;
        }

        let nose: Vec2 = self.pos + self.aim * (stats.size / 2.0);
        if arena.solid_at(nose + self.vel * dt) && !arena.solid_at(nose) {
            self.mode = Mode::Roam;
            self.dizzy = DIZZY_TIME;
            self.wary = WARY_TIME;
            self.rushes = 0;
            self.vel = Vec2::ZERO;
            intent.crashed = true;
        }
    }

    /// Has an enemy that rams from `before` into a dome at `center`, `reach`
    /// across, stop short of its rim, a boss reeling from it as from a rock;
    /// whether it did.
    pub fn ram_dome(&mut self, before: Vec2, (center, reach): (Vec2, f32)) -> bool {
        let rim: f32 = reach + self.kind.stats().size / 2.0;
        let rushing: bool = matches!(self.mode, Mode::Rush(_));
        if !rushing || (before - center).length() < rim || (self.pos - center).length() >= rim {
            return false;
        }
        self.pos = before;
        self.mode = Mode::Roam;
        self.vel = Vec2::ZERO;
        if self.kind.is_boss() {
            self.dizzy = DIZZY_TIME;
        }
        true
    }

    fn step_fuse(&mut self, dt: f32, in_reach: bool) {
        if self.kind == EnemyKind::Burster && self.fuse.is_none() && in_reach {
            self.fuse = Some(FUSE_TIME);
        }
        if let Some(fuse) = &mut self.fuse {
            *fuse -= dt;
        }
    }

    /// Runs the ramming and sniping moves: wind up, act, rest.
    fn step_special(&mut self, dt: f32, toward: Vec2, clear: bool, distance: f32, intent: &mut Intent) {
        let Some((range, windup, rest)) = self.special() else {
            return;
        };
        if self.gauntlet() && self.phase < 3 {
            return;
        }

        self.mode = match self.mode {
            Mode::Roam => {
                self.special_timer -= dt * self.pace;
                if self.special_timer <= 0.0 && clear && distance < range {
                    self.aim = toward;
                    Mode::Windup(windup)
                } else {
                    Mode::Roam
                }
            }
            Mode::Windup(left) if left > dt => {
                if self.kind == EnemyKind::Gazer && left > GAZER_LOCK {
                    self.aim = toward;
                }
                Mode::Windup(left - dt)
            }
            Mode::Windup(_) if !clear && (self.kind == EnemyKind::Gorer || self.guard == Some(Guard::Ram)) => {
                self.rushes = 0;
                self.special_timer = RAM_RETRY;
                Mode::Roam
            }
            Mode::Windup(_) => {
                let ram: bool = self.guard == Some(Guard::Ram);
                self.special_timer = rest * if ram { self.haste() } else { 1.0 };
                let feint: bool = ram && self.phase >= 3 && self.rushes == 0 && (self.volley % 4 == 3);
                match self.kind {
                    _ if feint => {
                        self.volley += 1;
                        self.special_timer = REAPER_FEINT * rest;
                        Mode::Roam
                    }
                    _ if ram => {
                        if self.rushes == 0 {
                            self.rushes = self.phase.saturating_sub(1).max(1);
                            self.volley += 1;
                        }
                        self.rushes -= 1;
                        self.aim = toward;
                        Mode::Rush(REAPER_RUSH)
                    }
                    EnemyKind::Gazer => {
                        intent.shots.push(self.aim * 1100.0);
                        Mode::Roam
                    }
                    EnemyKind::Nemesis => {
                        intent.mimics = true;
                        Mode::Roam
                    }
                    _ => Mode::Rush(0.5),
                }
            }
            Mode::Rush(left) if left > dt => {
                if self.guard == Some(Guard::Ram) && left > REAPER_RUSH - REAPER_TURN {
                    self.aim = self.aim.lerp(toward, 0.12).normalise();
                }
                Mode::Rush(left - dt)
            }
            Mode::Rush(_) if self.rushes > 0 => {
                self.aim = toward;
                Mode::Windup(REAPER_AGAIN)
            }
            Mode::Rush(_) => {
                if self.kind.is_boss() {
                    intent.shots.extend(Self::radial(16, 0.0, 260.0));
                }
                Mode::Roam
            }
        };
    }

    /// Runs the moves a boss takes turns making, against a ship at `target`, and
    /// says whether one is under way.
    fn step_cast(&mut self, dt: f32, target: Vec2, arena: &Arena, intent: &mut Intent) -> bool {
        if self.attacks.is_empty() || self.mode != Mode::Roam {
            return false;
        }
        let Some(mut cast) = self.cast else {
            self.attack_timer -= dt * self.pace;
            if self.attack_timer > 0.0 {
                return false;
            }
            let known: usize = (self.phase as usize).clamp(1, self.attacks.len());
            let attack: Attack = self.attacks[self.casts as usize % known];
            self.casts += 1;
            let toward: Vec2 = target - self.pos;
            self.cast = Some(Cast::new(attack, toward.y.atan2(toward.x)));
            self.mark = target;
            intent.begun = Some(attack);
            return true;
        };

        cast.left -= dt;
        self.step_serpent(&mut cast, target, dt);
        if cast.attack == Attack::Slam {
            if cast.charge() < crate::boss::SLAM_LOCK {
                self.mark = target;
            }
            if cast.airborne() {
                let toward: Vec2 = (self.mark - self.pos) * (dt * 5.0).min(1.0);
                self.pos = arena.confine(self.pos + toward, self.kind.stats().size / 2.0);
            }
        }
        if cast.left > 0.0 {
            self.cast = Some(cast);
            return true;
        }

        let (_, lasting): (f32, f32) = cast.attack.timing();
        if !cast.active && lasting > 0.0 {
            cast.active = true;
            cast.left = lasting;
            self.cast = Some(cast);
            return true;
        }
        self.land(cast.attack, target, arena, intent);
        self.cast = None;
        self.attack_timer = ATTACK_REST * self.haste();
        true
    }

    /// Runs a leviathan's own moves: diving where it is and coming up under the
    /// ship it is after, circling a ship closer and closer, and turning its head
    /// to breathe at a ship, following it until the breath comes out.
    fn step_serpent(&mut self, cast: &mut Cast, target: Vec2, dt: f32) {
        match cast.attack {
            Attack::Breath => {
                if !cast.active {
                    let toward: Vec2 = target - self.pos;
                    cast.facing = toward.y.atan2(toward.x);
                }
                let neck: Vec2 = self.trail.first().copied().unwrap_or(self.pos);
                let goal: Vec2 = neck + from_angle(breath_angle(cast, 0.0)) * SEGMENT_GAP;
                self.pos += (goal - self.pos) * (dt * 10.0).min(1.0);
            }
            Attack::Dive if !cast.active => {
                self.mark = target;
                self.burrow = self.pos;
            }
            Attack::Dive if cast.progress() < DIVE_LOCK => self.mark = target,
            Attack::Coil if !cast.active => self.mark = target,
            Attack::Coil => {
                let spin: f32 = cast.facing + PI + COIL_SPIN * cast.elapsed();
                let reach: f32 = COIL_REACH.0 + (COIL_REACH.1 - COIL_REACH.0) * cast.progress();
                let goal: Vec2 = self.mark + from_angle(spin) * reach;
                self.pos += (goal - self.pos) * (dt * 6.0).min(1.0);
            }
            _ => {}
        }
    }

    /// Has a leviathan's body pour into the hole it dove into.
    fn sink(&mut self, dt: f32) {
        for piece in &mut self.trail {
            let gap: Vec2 = self.burrow - *piece;
            *piece += gap.normalise() * (SINK_SPEED * dt).min(gap.length());
        }
    }

    /// Has the move `attack` land, the ships being about `target`.
    fn land(&mut self, attack: Attack, target: Vec2, arena: &Arena, intent: &mut Intent) {
        intent.struck = Some(attack);
        let aim: Vec2 = (target - self.pos).normalise();
        match attack {
            Attack::Barrage => {
                const SHOTS: i32 = 17;
                const SPACING: f32 = 42.0;
                let side: Vec2 = Vec2::new(-aim.y, aim.x);
                let gap: i32 = 3 + (self.casts as i32 * 7) % (SHOTS - 6);
                let middle: Vec2 = self.pos + aim * 60.0;
                for i in (0..SHOTS).filter(|i: &i32| (i - gap).abs() > 1) {
                    let pos: Vec2 = middle + side * ((i - SHOTS / 2) as f32 * SPACING);
                    intent.volleys.push((pos, aim * 280.0));
                }
            }
            Attack::Seekers => {
                let heading: f32 = aim.y.atan2(aim.x);
                let count: u32 = 3 + self.phase.clamp(1, 3);
                for i in 0..count {
                    let out: f32 = heading + PI + TAU * (i as f32 + 0.5) / count as f32;
                    intent.seekers.push(from_angle(out) * 150.0);
                }
            }
            Attack::Slam => {
                self.pos = arena.confine(self.mark, self.kind.stats().size / 2.0);
                intent.shots.extend(Self::radial(16, 0.0, 260.0));
            }
            Attack::Pull => intent.shots.extend(Self::radial(28, 0.0, 300.0)),
            Attack::Minefield => {
                let turn: f32 = self.casts as f32 * 0.7;
                for i in 0..MINEFIELD {
                    let away: f32 = 120.0 + 60.0 * (i % 3) as f32;
                    intent
                        .mines
                        .push(target + from_angle(turn + TAU * i as f32 / MINEFIELD as f32) * away);
                }
            }
            Attack::Clones => intent.clones = CLONES,
            Attack::Walls => {
                let side: Vec2 = Vec2::new(-aim.y, aim.x);
                let middle: Vec2 = self.pos.lerp(target, 0.55);
                for i in 0..PILLARS {
                    let off: f32 = (i as f32 - (PILLARS - 1) as f32 / 2.0) * PILLAR_SPACING;
                    intent.pillars.push(middle + side * off);
                }
            }
            Attack::Dive => {
                self.pos = arena.confine(self.mark, self.kind.stats().size);
                self.trail.iter_mut().for_each(|piece: &mut Vec2| *piece = self.pos);
                intent.shots.extend(Self::radial(14, 0.0, 280.0));
            }
            Attack::Miasma | Attack::Cataclysm | Attack::Spiral | Attack::Rifts | Attack::Breath | Attack::Coil => {}
        }
    }

    /// What its move says to do about it, while it is coming.
    pub fn warning(&self) -> Option<&'static str> {
        self.cast.and_then(|cast: Cast| cast.attack.warning())
    }

    /// Steers to stay about `range` away while circling.
    fn orbit(&self, toward: Vec2, distance: f32, range: f32) -> Vec2 {
        if distance > range + 40.0 {
            toward
        } else if distance < range - 40.0 {
            -toward
        } else {
            Vec2::new(-toward.y, toward.x) * self.strafe
        }
    }

    fn enraged(&self) -> bool {
        self.phase > 1
    }

    /// What the time it takes between attacks is multiplied by.
    fn haste(&self) -> f32 {
        if self.enraged() { 0.7 } else { 1.0 }
    }

    /// `count` shots all around, the first along `angle`.
    fn radial(count: u32, angle: f32, speed: f32) -> impl Iterator<Item = Vec2> {
        (0..count).map(move |i: u32| from_angle(angle + TAU * i as f32 / count as f32) * speed)
    }

    /// `count` shots centered on `aim`.
    fn fan(count: u32, aim: f32, spread: f32, speed: f32) -> impl Iterator<Item = Vec2> {
        (0..count).map(move |i: u32| from_angle(aim + (i as f32 - (count - 1) as f32 / 2.0) * spread) * speed)
    }

    /// Shoots once reloaded, provided the player is in range and in sight.
    fn fire(&mut self, dt: f32, target: Vec2, arena: &Arena, stats: &EnemyStats, intent: &mut Intent) {
        self.fire_timer -= dt * self.pace;

        let in_range: bool = (target - self.pos).length() < ENEMY_FIRE_RANGE;
        let ready: bool = in_range && stats.fire_interval > 0.0 && self.fire_timer <= 0.0;
        let sees_target: bool = self.kind.is_boss() || arena.clear_path(self.pos, target, 10.0);
        if !ready || !sees_target {
            return;
        }

        self.fire_timer = match self.kind {
            EnemyKind::Nemesis if self.phase == 3 => 0.16,
            _ => stats.fire_interval * self.haste(),
        };
        self.volley += 1;
        if self.kind == EnemyKind::Spitter && self.volley.is_multiple_of(3) {
            self.strafe = -self.strafe;
        }

        let aim: f32 = (target.y - self.pos.y).atan2(target.x - self.pos.x);
        match self.kind {
            EnemyKind::Spitter => intent.shots.extend(Self::fan(1, aim, 0.0, 360.0)),
            EnemyKind::Behemoth => intent.shots.extend(Self::fan(3, aim, 0.22, 320.0)),
            EnemyKind::Overlord if self.volley.is_multiple_of(2) => {
                intent.shots.extend(Self::fan(5, aim, 0.16, 400.0));
            }
            EnemyKind::Overlord => intent.shots.extend(Self::radial(18, aim, 240.0)),
            EnemyKind::Hive => intent
                .shots
                .extend(Self::radial(2, self.volley as f32 * 0.3 % PI, 230.0)),
            EnemyKind::Reaper => intent.shots.extend(Self::fan(3, aim, 0.12, 440.0)),
            EnemyKind::Warden if self.volley.is_multiple_of(6) => {
                intent.shots.extend(Self::fan(3, aim, 0.15, 420.0));
            }
            EnemyKind::Warden => intent.shots.extend(Self::radial(4, self.volley as f32 * 0.2, 250.0)),
            EnemyKind::Nemesis if self.phase == 3 => {
                intent.shots.extend(Self::radial(3, self.volley as f32 * 0.23, 250.0));
            }
            EnemyKind::Nemesis if self.volley.is_multiple_of(2) => {
                intent.shots.extend(Self::fan(7, aim, 0.14, 380.0));
            }
            EnemyKind::Nemesis => intent.shots.extend(Self::radial(20, aim, 220.0)),
            EnemyKind::Twin => intent.shots.extend(Self::fan(3, aim, 0.18, 380.0)),
            EnemyKind::Leviathan => intent.shots.extend(Self::radial(6, self.volley as f32 * 0.4, 260.0)),
            _ => {}
        }
    }

    /// Calls in reinforcements, or for a mender heals the ones already there, and
    /// lays eggs if it broods.
    fn summon(&mut self, dt: f32, intent: &mut Intent) {
        if self.illusion {
            return;
        }
        if self.broods() {
            self.clutch_timer -= dt;
            if self.clutch_timer <= 0.0 {
                self.clutch_timer = CLUTCH_REST * self.haste();
                intent.eggs = CLUTCH;
            }
        }

        match self.kind {
            EnemyKind::Overlord if self.enraged() && !self.summoned => {
                self.summoned = true;
                intent.summons = vec![EnemyKind::Skitter; 4];
            }
            EnemyKind::Warden | EnemyKind::Nemesis | EnemyKind::Mender => {
                self.summon_timer -= dt;
                if self.summon_timer > 0.0 {
                    return;
                }

                let (rest, called): (f32, Vec<EnemyKind>) = match self.kind {
                    EnemyKind::Warden => (11.0, vec![EnemyKind::Spitter, EnemyKind::Skitter]),
                    EnemyKind::Nemesis if self.phase == 3 => (7.0, vec![EnemyKind::Spore; 4]),
                    EnemyKind::Nemesis => (9.0, vec![EnemyKind::Skitter; 2]),
                    _ => (2.0, Vec::new()),
                };
                self.summon_timer = rest * self.haste();
                intent.heals = self.kind == EnemyKind::Mender;
                intent.summons = called;
            }
            _ => {}
        }
    }
}

/// What sets a wave apart from the others.
///
/// - `Swarm`: a flood of small enemies.
/// - `Elite`: few enemies, but tough ones.
/// - `Asteroids`: rocks rain on everyone.
/// - `Ambush`: enemies show up all around the ships.
/// - `Hunt`: an elite runs off with a bounty, and gets away unless caught in time.
/// - `Escort`: a beacon has to be kept standing until the wave is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WaveEvent {
    None,
    Swarm,
    Elite,
    Asteroids,
    Boss,
    Ambush,
    Hunt,
    Escort,
}

impl WaveEvent {
    pub fn name(self) -> Option<&'static str> {
        match self {
            WaveEvent::None => None,
            WaveEvent::Swarm => Some("SWARM"),
            WaveEvent::Elite => Some("ELITE BROOD"),
            WaveEvent::Asteroids => Some("ASTEROID STORM"),
            WaveEvent::Boss => Some("WARNING! BOSS"),
            WaveEvent::Ambush => Some("AMBUSH"),
            WaveEvent::Hunt => Some("THE HUNT"),
            WaveEvent::Escort => Some("ESCORT"),
        }
    }

    /// How many enemies may be around at once in `wave`.
    pub fn max_alive(self, wave: u32) -> usize {
        let grown: usize = wave.clamp(BOSS_EVERY, FINAL_WAVE).abs_diff(BOSS_EVERY) as usize;
        let late: usize = LATE_EXTRA * grown / (FINAL_WAVE - BOSS_EVERY) as usize;
        let swarm: usize = if self == WaveEvent::Swarm { SWARM_EXTRA } else { 0 };
        MAX_ALIVE + late + swarm
    }

    fn roll(wave: u32, rng: &mut Rng) -> Self {
        if EnemyKind::boss_of(wave).is_some() {
            return WaveEvent::Boss;
        }
        if wave < 3 || rng.unit() < 0.45 {
            return WaveEvent::None;
        }

        const EVENTS: [WaveEvent; 6] = [
            WaveEvent::Swarm,
            WaveEvent::Elite,
            WaveEvent::Asteroids,
            WaveEvent::Ambush,
            WaveEvent::Hunt,
            WaveEvent::Escort,
        ];
        EVENTS[rng.index(EVENTS.len())]
    }

    fn budget(self, wave: u32) -> u32 {
        let usual: u32 = 4 + 2 * wave + wave.saturating_sub(BOSS_EVERY);
        match self {
            WaveEvent::None => usual,
            WaveEvent::Swarm => usual * 8 / 5,
            WaveEvent::Elite => usual / 2,
            WaveEvent::Boss => usual / 3,
            WaveEvent::Asteroids | WaveEvent::Hunt => usual * 4 / 5,
            WaveEvent::Ambush | WaveEvent::Escort => usual,
        }
    }
}

/// The common enemies, in the order they first appear, and the wave they do.
const UNLOCKS: [(u32, EnemyKind); 8] = [
    (1, EnemyKind::Skitter),
    (2, EnemyKind::Spitter),
    (3, EnemyKind::Burster),
    (4, EnemyKind::Gorer),
    (6, EnemyKind::Amoeba),
    (7, EnemyKind::Behemoth),
    (8, EnemyKind::Gazer),
    (9, EnemyKind::Mender),
];

/// Decides what `wave` is like and who is in it, in spawn order. Each wave
/// fields skitters and up to three other kinds, so no two feel the same, and
/// always whichever kind it introduces. Out in the `wild`, beyond the campaign,
/// its boss is any of them rather than the campaign's next.
pub fn plan_wave(wave: u32, wild: bool, rng: &mut Rng) -> (WaveEvent, Vec<EnemyKind>) {
    let event: WaveEvent = WaveEvent::roll(wave, rng);
    let mut roster: Vec<EnemyKind> = EnemyKind::boss_of(wave)
        .map(|boss: EnemyKind| if wild { EnemyKind::any_boss(rng) } else { boss })
        .into_iter()
        .collect();

    let mut pool: Vec<EnemyKind> = vec![EnemyKind::Skitter];
    if event == WaveEvent::Swarm {
        pool.push(EnemyKind::Burster);
    } else {
        let mut others: Vec<EnemyKind> = UNLOCKS[1..]
            .iter()
            .filter(|(first, _): &&(u32, EnemyKind)| *first <= wave)
            .map(|(_, kind): &(u32, EnemyKind)| *kind)
            .collect();
        while others.len() > 3 {
            let newest: usize = usize::from(UNLOCKS.iter().any(|(first, _): &(u32, EnemyKind)| *first == wave));
            others.remove(rng.index(others.len() - newest));
        }
        pool.extend(others);
    }

    let mut budget: u32 = event.budget(wave);
    while budget > 0 {
        let kind: EnemyKind = pool[rng.index(pool.len())];
        let cost: u32 = kind.stats().cost;
        if cost <= budget {
            budget -= cost;
            roster.push(kind);
        }
    }

    (event, roster)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_spend_their_whole_budget_and_bring_a_boss_every_fifth() {
        let mut rng: Rng = Rng::new(3);
        for wave in 1..=40 {
            let (event, roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(wave, wave > FINAL_WAVE, &mut rng);
            let spent: u32 = roster.iter().map(|k: &EnemyKind| k.stats().cost).sum();
            let bosses: usize = roster.iter().filter(|k: &&EnemyKind| k.is_boss()).count();

            assert_eq!(bosses, usize::from(wave % BOSS_EVERY == 0), "wave {wave}");
            assert_eq!(spent, event.budget(wave), "wave {wave}");
        }
    }

    #[test]
    fn every_boss_of_the_game_is_a_different_one() {
        let bosses: Vec<Option<EnemyKind>> = (1..=5).map(|i: u32| EnemyKind::boss_of(i * BOSS_EVERY)).collect();
        assert_eq!(bosses.last(), Some(&Some(EnemyKind::Nemesis)));
        for (i, boss) in bosses.iter().enumerate() {
            assert!(boss.is_some_and(EnemyKind::is_boss));
            assert!(!bosses[..i].contains(boss));
        }
    }

    #[test]
    fn an_enemy_shows_what_it_suffers_from_until_it_wears_off() {
        let mut enemy: Enemy = Enemy::new(0, EnemyKind::Spitter, Vec2::ZERO, 1, &mut Rng::new(1));
        assert_eq!(enemy.ailments().count(), 0);

        enemy.chill = 2.0;
        enemy.venom_time = 1.0;
        let shown: Vec<(Ailment, f32)> = enemy.ailments().collect();
        assert_eq!(shown, vec![(Ailment::Chill, 2.0), (Ailment::Venom, 1.0)]);
    }

    #[test]
    fn a_stunned_enemy_neither_moves_nor_fires_and_cannot_be_stunlocked() {
        let arena: Arena = Arena::open();
        let target: Vec2 = Vec2::new(300.0, 300.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let mut enemy: Enemy = Enemy::new(0, EnemyKind::Spitter, Vec2::new(800.0, 300.0), 1, &mut Rng::new(1));

        let mut still: u32 = 0;
        for _ in 0..600 {
            enemy.freeze();
            let before: Vec2 = enemy.pos;
            enemy.fire_timer = 0.0;
            let shots: usize = enemy.step(1.0 / 60.0, target, &arena, &flow).shots.len();
            if enemy.pos == before {
                still += 1;
                assert_eq!(shots, 0);
            }
        }
        assert!((100..300).contains(&still), "still for {still} steps");
    }

    fn boss(kind: EnemyKind) -> Enemy {
        Enemy::new(0, kind, Vec2::new(500.0, 500.0), 25, &mut Rng::new(1))
    }

    /// How many times in a row a reaper in `phase` rams, and how long the first
    /// one lasts, in steps.
    fn rams(phase: u32) -> (u32, u32) {
        let arena: Arena = Arena::open();
        let target: Vec2 = Vec2::new(900.0, 500.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let mut reaper: Enemy = boss(EnemyKind::Reaper);
        reaper.pos = Vec2::new(500.0, 500.0);
        reaper.phase = phase;
        reaper.special_timer = 0.0;
        let (mut rams, mut first, mut rushing): (u32, u32, bool) = (0, 0, false);
        for _ in 0..600 {
            reaper.step(1.0 / 60.0, target, &arena, &flow);
            let now: bool = matches!(reaper.mode, Mode::Rush(_));
            if now && !rushing {
                rams += 1;
            }
            if now && rams == 1 {
                first += 1;
            }
            rushing = now;
            if rams > 0 && reaper.rushes == 0 && reaper.mode == Mode::Roam {
                break;
            }
        }
        (rams, first)
    }

    #[test]
    fn a_reaper_rams_quickly_and_more_times_in_a_row_as_it_grows_fiercer() {
        for (phase, times) in [(1, 1), (2, 1), (3, 2)] {
            let (rams, first): (u32, u32) = rams(phase);
            assert_eq!(rams, times, "phase {phase}");
            assert!((first as f32) < 0.7 * 60.0, "{first} steps");
        }
    }

    fn expose(enemy: &mut Enemy) -> Vec2 {
        enemy.shifting = 0.0;
        enemy.wards = 0;
        enemy.dizzy = 1.0;
        enemy.pos + from_angle(enemy.turn) * 200.0
    }

    #[test]
    fn no_hit_ever_skips_a_phase() {
        for kind in EnemyKind::ALL.into_iter().filter(|k: &EnemyKind| k.is_boss()) {
            let mut boss: Enemy = boss(kind);
            for phase in 1..=kind.phases() {
                assert_eq!(boss.phase, phase, "{kind:?}");
                assert!(boss.health > 0.0);
                let from: Vec2 = expose(&mut boss);
                assert!(boss.hurt(1e9, from));
                if phase < kind.phases() {
                    assert!(boss.broke && !boss.hurt(1e9, from), "{kind:?} can be hurt between phases");
                }
            }
            assert!(boss.health <= 0.0);
        }
    }

    #[test]
    fn each_boss_is_only_hurt_its_own_way() {
        let shot = |boss: &mut Enemy, from: Vec2| -> f32 {
            let before: f32 = boss.health;
            boss.hurt(10.0, from);
            before - boss.health
        };
        let front = |boss: &Enemy| -> Vec2 { boss.pos + from_angle(boss.turn) * 200.0 };
        let back = |boss: &Enemy| -> Vec2 { boss.pos - from_angle(boss.turn) * 200.0 };

        for (kind, phase) in [(EnemyKind::Overlord, 2), (EnemyKind::Nemesis, 1)] {
            let mut guarded: Enemy = boss(kind);
            guarded.phase = phase;
            guarded.wards = 1;
            let from: Vec2 = front(&guarded);
            assert_eq!(shot(&mut guarded, from), 0.0, "{kind:?}");
            guarded.wards = 0;
            assert_eq!(shot(&mut guarded, from), 10.0, "{kind:?}");
        }

        let mut hive: Enemy = boss(EnemyKind::Hive);
        let mut last: f32 = f32::MAX;
        for eggs in 0..=MAX_EGGS {
            hive.wards = eggs;
            let from: Vec2 = front(&hive);
            let dealt: f32 = shot(&mut hive, from);
            assert!(dealt > 0.0 && dealt < last, "{eggs} eggs let {dealt} through");
            last = dealt;
        }

        let mut reaper: Enemy = boss(EnemyKind::Reaper);
        let from: Vec2 = front(&reaper);
        assert!(shot(&mut reaper, from) < 5.0);
        reaper.dizzy = 1.0;
        assert!(shot(&mut reaper, from) > 15.0);

        for (kind, phase) in [(EnemyKind::Warden, 1), (EnemyKind::Nemesis, 2)] {
            let mut armored: Enemy = boss(kind);
            armored.phase = phase;
            let (gap, plate): (Vec2, Vec2) = (front(&armored), back(&armored));
            assert_eq!(shot(&mut armored, gap), 10.0, "{kind:?}");
            assert_eq!(shot(&mut armored, plate), 0.0, "{kind:?}");
        }
    }

    #[test]
    fn any_boss_can_guard_itself_another_boss_s_way() {
        let arena: Arena = Arena::with_walls(&[(16, 10)]);
        let target: Vec2 = Vec2::new(760.0, 500.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let shot = |boss: &mut Enemy, from: Vec2| -> f32 {
            let before: f32 = boss.health;
            boss.hurt(10.0, from);
            before - boss.health
        };

        for kind in EnemyKind::ALL.into_iter().filter(|k: &EnemyKind| k.is_boss()) {
            for guard in Guard::ALL {
                let mut boss: Enemy = boss(kind);
                boss.guard = Some(guard);
                let (gap, plate): (Vec2, Vec2) = (
                    boss.pos + from_angle(boss.turn) * 200.0,
                    boss.pos - from_angle(boss.turn) * 200.0,
                );
                let both: String = format!("{kind:?} {guard:?}");
                assert_eq!(boss.name().contains(' '), kind.guard() != Some(guard), "{both}");
                match guard {
                    Guard::Generators => {
                        boss.wards = 1;
                        assert_eq!(shot(&mut boss, gap), 0.0, "{both}");
                        boss.wards = 0;
                        assert_eq!(shot(&mut boss, gap), 10.0, "{both}");
                    }
                    Guard::Eggs => {
                        boss.wards = 2;
                        assert!((0.1..10.0).contains(&shot(&mut boss, gap)), "{both}");
                        let laid: u32 = (0..200)
                            .map(|_: i32| boss.step(1.0 / 60.0, target, &arena, &flow).eggs)
                            .sum();
                        assert!(laid > 0, "{both}");
                    }
                    Guard::Ram => {
                        assert!(shot(&mut boss, gap) < 5.0, "{both}");
                        boss.special_timer = 0.0;
                        boss.pos = Vec2::new(500.0, 500.0);
                        let mut reeled: bool = false;
                        for _ in 0..120 {
                            boss.step(1.0 / 60.0, target, &arena, &flow);
                            reeled |= boss.dizzy > 0.0;
                        }
                        assert!(reeled, "{both}");
                        boss.dizzy = 1.0;
                        assert!(shot(&mut boss, gap) > 15.0, "{both}");
                    }
                    Guard::Armor => {
                        assert_eq!(shot(&mut boss, gap), 10.0, "{both}");
                        assert_eq!(shot(&mut boss, plate), 0.0, "{both}");
                    }
                    Guard::Mirror => {
                        assert_eq!(shot(&mut boss, gap), 0.0, "{both}");
                        assert!(boss.deflects(gap), "{both}");
                        assert_eq!(shot(&mut boss, plate), 10.0, "{both}");
                    }
                    Guard::Phase => {
                        assert_eq!(shot(&mut boss, gap), 10.0, "{both}");
                        boss.calm_clock = PHASE_SOLID - PHASE_FLICKER * 0.5;
                        assert!(boss.flickering() && !boss.phased(), "{both}");
                        boss.calm_clock = PHASE_SOLID + PHASE_GONE * 0.5;
                        assert!(boss.phased(), "{both}");
                        assert_eq!(shot(&mut boss, gap), 0.0, "{both}");
                    }
                }
                assert_eq!(boss.needs_pylons(), guard == Guard::Generators, "{both}");
                assert_eq!(boss.armored(), guard == Guard::Armor, "{both}");
            }
        }
    }

    #[test]
    fn what_guards_a_boss_stops_growing_with_the_campaign() {
        let health =
            |kind: EnemyKind, wave: u32| -> f32 { Enemy::new(0, kind, Vec2::ZERO, wave, &mut Rng::new(1)).max_health };
        for kind in [EnemyKind::Egg, EnemyKind::Pylon] {
            assert!(health(kind, FINAL_WAVE) > health(kind, 10));
            assert_eq!(health(kind, FINAL_WAVE + 15), health(kind, FINAL_WAVE));
        }
        assert!(health(EnemyKind::Spitter, FINAL_WAVE + 15) > health(EnemyKind::Spitter, FINAL_WAVE));
    }

    #[test]
    fn only_fair_mixes_are_allowed() {
        let bosses = EnemyKind::ALL.into_iter().filter(|k: &EnemyKind| k.is_boss());
        let count = |rocky: bool| -> usize {
            bosses
                .clone()
                .flat_map(|kind: EnemyKind| Guard::ALL.map(|guard: Guard| guard.suits(kind, rocky)))
                .filter(|fair: &bool| *fair)
                .count()
        };
        assert_eq!((count(true), count(false)), (34, 28));
        assert!(!Guard::Mirror.suits(EnemyKind::Nemesis, true) && !Guard::Phase.suits(EnemyKind::Reaper, true));
        assert!(!Guard::Armor.suits(EnemyKind::Nemesis, true) && !Guard::Eggs.suits(EnemyKind::Nemesis, true));
        assert!(!Guard::Ram.suits(EnemyKind::Hive, false) && !Guard::Generators.suits(EnemyKind::Skitter, true));
    }

    #[test]
    fn a_hive_heals_but_never_back_into_an_earlier_phase() {
        let mut hive: Enemy = boss(EnemyKind::Hive);
        let from: Vec2 = expose(&mut hive);
        hive.hurt(1e9, from);
        assert_eq!(hive.phase, 2);
        hive.mend(1e9);
        assert_eq!(hive.health, hive.max_health / 2.0);
    }

    #[test]
    fn a_reaper_reels_only_after_ramming_a_rock() {
        for (wall, reels) in [(true, true), (false, false)] {
            let arena: Arena = if wall {
                Arena::with_walls(&[(16, 10)])
            } else {
                Arena::open()
            };
            let target: Vec2 = Vec2::new(760.0, 500.0);
            let flow: FlowField = FlowField::new(&arena, target);
            let mut reaper: Enemy = boss(EnemyKind::Reaper);
            reaper.special_timer = 0.0;
            let mut dizzy: bool = false;
            for _ in 0..120 {
                reaper.step(1.0 / 60.0, target, &arena, &flow);
                dizzy |= reaper.dizzy > 0.0;
            }
            assert_eq!(dizzy, reels, "wall: {wall}");
        }
    }

    #[test]
    fn the_first_waves_stay_gentle_and_then_every_one_is_harder() {
        for wave in 1..=BOSS_EVERY {
            assert!((toughness(wave) - (1.0 + 0.1 * (wave - 1) as f32)).abs() < 0.001);
            assert!((ferocity(wave) - (1.0 + 0.05 * (wave - 1) as f32)).abs() < 0.001);
            assert_eq!(elite_chance(wave), 0.0);
            assert_eq!(WaveEvent::None.max_alive(wave), MAX_ALIVE);
        }
        for wave in 1..80 {
            assert!(toughness(wave + 1) > toughness(wave) && ferocity(wave + 1) > ferocity(wave));
            assert!(elite_chance(wave + 1) >= elite_chance(wave));
            assert!(WaveEvent::None.max_alive(wave + 1) >= WaveEvent::None.max_alive(wave));
        }
        assert!(toughness(FINAL_WAVE + 10) > toughness(FINAL_WAVE) * 2.5);
        assert_eq!(WaveEvent::None.max_alive(FINAL_WAVE), MAX_ALIVE + LATE_EXTRA);
    }

    #[test]
    fn the_first_wave_is_only_skitters() {
        let (event, roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(1, false, &mut Rng::new(1));
        assert_eq!(event, WaveEvent::None);
        assert!(roster.iter().all(|k: &EnemyKind| *k == EnemyKind::Skitter));
    }

    #[test]
    fn every_kind_and_event_turns_up_in_a_long_run() {
        let mut rng: Rng = Rng::new(5);
        let mut kinds: Vec<EnemyKind> = vec![EnemyKind::Spore, EnemyKind::Pylon, EnemyKind::Egg];
        let mut events: Vec<WaveEvent> = Vec::new();
        for wave in 1..=200 {
            let (event, roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(wave, wave > FINAL_WAVE, &mut rng);
            events.push(event);
            kinds.extend(roster);
        }

        assert!(EnemyKind::ALL.iter().all(|k: &EnemyKind| kinds.contains(k)));
        for event in [
            WaveEvent::Swarm,
            WaveEvent::Elite,
            WaveEvent::Asteroids,
            WaveEvent::Boss,
            WaveEvent::Ambush,
            WaveEvent::Hunt,
            WaveEvent::Escort,
        ] {
            assert!(events.contains(&event), "{event:?}");
        }
    }

    #[test]
    fn a_spitter_holds_fire_behind_a_wall() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let target: Vec2 = Vec2::new(340.0, 190.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let mut rng: Rng = Rng::new(1);

        let mut hidden: Enemy = Enemy::new(0, EnemyKind::Spitter, Vec2::new(100.0, 190.0), 1, &mut rng);
        hidden.fire_timer = 0.0;
        assert!(hidden.step(0.016, target, &arena, &flow).shots.is_empty());

        let mut exposed: Enemy = Enemy::new(1, EnemyKind::Spitter, Vec2::new(340.0, 330.0), 1, &mut rng);
        exposed.fire_timer = 0.0;
        assert_eq!(exposed.step(0.016, target, &arena, &flow).shots.len(), 1);
    }

    #[test]
    fn nobody_fires_from_out_of_range() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let target: Vec2 = Vec2::new(60.0, 60.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let pos: Vec2 = target + Vec2::X * (ENEMY_FIRE_RANGE + 50.0);

        for kind in EnemyKind::ALL {
            let mut enemy: Enemy = Enemy::new(0, kind, pos, 1, &mut Rng::new(1));
            enemy.fire_timer = 0.0;
            enemy.special_timer = 0.0;
            enemy.summon_timer = 9.0;
            assert!(enemy.step(0.016, target, &arena, &flow).shots.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn a_gazer_takes_aim_then_fires_once_and_a_gorer_rams() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let target: Vec2 = Vec2::new(60.0, 60.0);
        let flow: FlowField = FlowField::new(&arena, target);

        for (kind, shots, rammed) in [(EnemyKind::Gazer, 1, false), (EnemyKind::Gorer, 0, true)] {
            let mut enemy: Enemy = Enemy::new(0, kind, target + Vec2::X * 300.0, 1, &mut Rng::new(1));
            enemy.special_timer = 0.0;

            let mut fired: usize = 0;
            let mut rushed: bool = false;
            for step in 0..120 {
                fired += enemy.step(1.0 / 60.0, target, &arena, &flow).shots.len();
                rushed |= matches!(enemy.mode, Mode::Rush(_));
                assert!(step > 20 || (fired == 0 && !rushed), "{kind:?} gave no warning");
            }
            assert_eq!((fired, rushed), (shots, rammed), "{kind:?}");
        }
    }

    #[test]
    fn a_gorer_brakes_before_a_wall_and_does_not_ram_what_went_behind_one() {
        let walls: Vec<(usize, usize)> = (0..12).map(|row: usize| (10, row)).collect();
        let arena: Arena = Arena::with_walls(&walls);
        let face: f32 = 10.0 * crate::arena::CELL;
        let (near, behind): (Vec2, Vec2) = (Vec2::new(face - 60.0, 200.0), Vec2::new(face + 200.0, 200.0));
        let flow: FlowField = FlowField::new(&arena, behind);
        let gorer = |mode: Mode| -> Enemy {
            let mut gorer: Enemy = Enemy::new(0, EnemyKind::Gorer, near, 1, &mut Rng::new(1));
            (gorer.mode, gorer.aim, gorer.special_timer) = (mode, Vec2::X, 9.0);
            gorer
        };

        let mut ramming: Enemy = gorer(Mode::Rush(0.5));
        ramming.pos.x = face - 240.0;
        for _ in 0..30 {
            ramming.step(1.0 / 60.0, behind, &arena, &flow);
            let gap: f32 = face - ramming.pos.x - ramming.kind.stats().size / 2.0;
            assert!(!matches!(ramming.mode, Mode::Rush(_)) || gap > 10.0, "{gap}");
        }
        assert_eq!(ramming.mode, Mode::Roam);

        let mut winding: Enemy = gorer(Mode::Windup(0.1));
        for _ in 0..20 {
            winding.step(1.0 / 60.0, behind, &arena, &flow);
            assert!(!matches!(winding.mode, Mode::Rush(_)));
        }
    }

    #[test]
    fn a_ship_circling_a_mirrored_boss_gets_to_its_side() {
        let arena: Arena = Arena::open();
        for (range, slowest) in [(220.0, 280.0), (320.0, 280.0)] {
            for way in [1.0f32, -1.0] {
                let mut ship: Vec2 = crate::arena::center() + Vec2::X * range;
                let flow: FlowField = FlowField::new(&arena, ship);
                let mut boss: Enemy = Enemy::new(0, EnemyKind::Overlord, crate::arena::center(), 5, &mut Rng::new(1));
                (boss.guard, boss.turn) = (Some(Guard::Mirror), 0.0);
                boss.attacks.clear();
                let mut seconds: f32 = 0.0;
                while boss.deflects(ship) && seconds < 9.0 {
                    let out: Vec2 = (ship - boss.pos).normalise();
                    ship += Vec2::new(-out.y, out.x) * (way * slowest / 60.0);
                    boss.step(1.0 / 60.0, ship, &arena, &flow);
                    seconds += 1.0 / 60.0;
                }
                assert!((0.8..7.0).contains(&seconds), "{range} {way}: {seconds}");
            }
        }
    }

    /// How often in a minute a boss in `phase` rams and reels, what share of it it
    /// reels for, and how many times in all it sets off at a ship behind a rock, on
    /// maps with rocks and against a ship running across its way.
    fn rampage(phase: u32) -> (f32, f32, f32, u32) {
        const MAPS: u64 = 12;
        let (mut reels, mut reeling, mut blind, mut rams): (u32, u32, u32, u32) = (0, 0, 0, 0);
        for seed in 0..MAPS {
            let mut rng: Rng = Rng::new(seed);
            let shape: crate::arena::Shape =
                [crate::arena::Shape::Islands, crate::arena::Shape::Field][seed as usize % 2];
            let arena: Arena = Arena::shaped(shape, crate::arena::Outline::Full, &mut rng);
            let mut ship: Vec2 = crate::arena::center();
            let mut boss: Enemy = Enemy::new(0, EnemyKind::Reaper, ship + Vec2::X * 300.0, 15, &mut rng);
            boss.phase = phase;
            boss.attacks.clear();
            let flow: FlowField = FlowField::new(&arena, ship);
            let mut way: f32 = 1.0;
            for step in 0..3600 {
                let out: Vec2 = (ship - boss.pos).normalise();
                let delta: Vec2 = (Vec2::new(-out.y, out.x) * way + out * 0.3).normalise() * (320.0 / 60.0);
                let slide: Slide = arena.slide(ship, 34.0, delta);
                if slide.hit_x || slide.hit_y || step % 200 == 0 {
                    way = -way;
                }
                ship = slide.pos;
                let (rushing, dizzy): (bool, bool) = (matches!(boss.mode, Mode::Rush(_)), boss.dizzy > 0.0);
                let from: Vec2 = boss.pos;
                boss.step(1.0 / 60.0, ship, &arena, &flow);
                let set_off: bool = !rushing && matches!(boss.mode, Mode::Rush(_));
                rams += u32::from(set_off);
                blind += u32::from(set_off && !arena.clear_path(from, ship, 2.0));
                reels += u32::from(!dizzy && boss.dizzy > 0.0);
                reeling += u32::from(boss.dizzy > 0.0);
            }
        }
        let a_minute = |count: u32| -> f32 { count as f32 / MAPS as f32 };
        (a_minute(rams), a_minute(reels), reeling as f32 / (3600 * MAPS) as f32, blind)
    }

    #[test]
    fn a_ramming_boss_goes_only_for_ships_in_sight_and_is_not_forever_reeling() {
        for phase in 1..=3 {
            let (rams, reels, share, blind): (f32, f32, f32, u32) = rampage(phase);
            assert!(rams > 8.0 && blind == 0, "phase {phase}: {rams} rams, {blind} blind");
            assert!(
                (0.5..4.0).contains(&reels) && share < 0.18,
                "phase {phase}: {reels} reels, {share}"
            );
        }
    }
}
