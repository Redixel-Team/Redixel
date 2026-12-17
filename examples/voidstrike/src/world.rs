use std::f32::consts::{FRAC_PI_2, PI, TAU};

use redixel::prelude::Vec2;

use crate::{
    arena::{Arena, CELL, FlowField, Outline, Shape, Slide, center},
    boss::{self, Attack, CLOUD_HIT, CLOUD_LIFE, CLOUD_RADIUS, Cast, Cloud, SHELL_FLIGHT, Shell, ZONE_RADIUS},
    common::{
        AMBUSH_TIME, ASTEROID_DAMAGE, ASTEROID_INTERVAL, ASTEROID_WARNING, BEAM_DAMAGE, BEAM_WIDTH, BLAST_RADIUS,
        BOOST_DELAY, BOOST_KICK, BOOST_MINIMUM, BOOST_SPEED, BOOST_START, BOSS_EVERY, BOSS_REPAIR, BURN_DAMAGE,
        BURSTER_ENEMY_DAMAGE, BURSTER_PLAYER_DAMAGE, CHARGE_MINIMUM, COMBO_KILLS_PER_STEP, COMBO_MAX, COMBO_WINDOW,
        DECOY_DAMAGE, DECOY_FUSE, DODGE_MINIMUM, DODGE_TIME, ENEMY_BULLET_SIZE, FINAL_WAVE, FIRST_WEAPON_PICKUP,
        GUARD_RADIUS, GUARD_SPEED, HEAL_AMOUNT, HEAL_DROP_CHANCE, HEAL_PICKUP_LIFE, HURT_INVULNERABILITY, MENDER_HEAL,
        MENDER_RANGE, NOVA_DAMAGE, PHASE_SHIFT_TIME, PICKUP_SIZE, PLAYER_SIZE, RAM_DAMAGE, Rgb, Rng, SPAWN_INTERVAL,
        SPAWN_MAX_DISTANCE, SPAWN_MIN_DISTANCE, SPAWN_WARNING, SWARM_EXTRA, WARP_DISTANCE, WARP_TIME, WAVE_CLEAR_DELAY,
        WEAPON_PICKUP_INTERVAL, WEAPON_PICKUP_LIFE, WORST_HIT, distance_to_segment, from_angle, squares_overlap,
    },
    deck::{self, Card, Tier},
    device::{DOME_BEAM, Device, DeviceKind},
    effects::{Burn, Effects, ParticleProps, Size},
    enemy::{
        ELITE_SCORE, Enemy, EnemyKind, EnemyStats, Guard, Intent, MAX_EGGS, Mode, SEGMENT_SIZE, WaveEvent,
        elite_chance, ferocity, plan_wave, toughness,
    },
    pace::{Late, OPENING, Paces},
    quirk::{Flaw, Quirk},
    relic::Relic,
    rivet::Rivet,
    sector::{Mutation, Rule, Sector, Voyage},
    ship::Ship,
    stop::{REPAIR_SHARE, Stop, Ware},
    tongue::{Lash, Leech},
    upgrade::{Loadout, Upgrade},
    weapon::{Bullet, WeaponType},
};

const HEAL_COLOR: Rgb = (110, 255, 140);
const EXHAUST_COLOR: Rgb = (255, 150, 60);
const VENOM_COLOR: Rgb = (150, 255, 90);
const BOLT_COLOR: Rgb = (190, 220, 255);
const BOUNTY_COLOR: Rgb = (255, 210, 80);

/// What the player's own charged shot does to it, turned against it.
const MIMIC_DAMAGE: f32 = 18.0;

/// How hard enemies explode as they burn to death.
const CHAIN_DAMAGE: f32 = 45.0;

/// How often trails leave something behind, in seconds.
const TRAIL_INTERVAL: f32 = 0.04;

/// How far from a ship an ambush springs, how long a bounty takes to get away,
/// and what it is worth in score.
const AMBUSH_RING: f32 = 330.0;
pub const HUNT_TIME: f32 = 25.0;
const BOUNTY: u32 = 1500;
/// How much health a beacon has at first and more each wave, how big it is,
/// what keeping it standing is worth in score, and how much of each ship's hull
/// it repairs.
const BEACON_HEALTH: (f32, f32) = (300.0, 20.0);
pub const BEACON_SIZE: f32 = 60.0;
const BEACON_BONUS: u32 = 1500;
const BEACON_REPAIR: f32 = 0.3;

/// How long a boss's pillars stand, and its copies last; and how far from it the
/// copies show up.
const PILLAR_LIFE: f32 = 6.0;
const CLONE_LIFE: f32 = 9.0;
const CLONE_SPREAD: f32 = 220.0;

/// How long fire left by a boost burns, how far it reaches, and how hard.
const EMBER_LIFE: f32 = 1.4;
const EMBER_REACH: f32 = 46.0;
const EMBER_DAMAGE: f32 = 70.0;
/// How many shots a boost ends in, and how hard each hits.
const BROADSIDE_SHOTS: usize = 12;
const BROADSIDE_SHARE: f32 = 0.7;
/// How far a dropped shield throws enemies back from, and how hard.
const REPULSOR_REACH: f32 = 230.0;
const REPULSOR_PUSH: f32 = 1500.0;
/// How long what a shield rammed flies for, how hard it is sent off, how close to
/// the others it has to come, and how hard it hits them.
const HURL_TIME: f32 = 0.6;
const HURL_PUSH: f32 = 2000.0;
const HURL_REACH: f32 = 12.0;
const HURL_DAMAGE: f32 = 60.0;
/// How much of the energy bar a shot stopped by a shield gives back, and a kill
/// while boosting or within so long of a warp.
const ABSORBED: f32 = 0.04;
const ENERGY_PER_KILL: f32 = 0.2;
const HARVEST_WINDOW: f32 = 1.5;
/// How many needles a warp ends in.
const STORM_NEEDLES: usize = 14;
/// How far around a boosting ship enemy shots are wiped out by a slipstream.
const SLIPSTREAM_REACH: f32 = 54.0;
/// How much farther a bastion's shield reaches than a plain one.
pub const BASTION_REACH: f32 = 2.4;
/// How hard a rift hurts what lies on the way of a warp, and how wide it is.
const RIFT_HURT: f32 = 90.0;
const RIFT_WIDTH: f32 = 30.0;
/// How long a phantom can warp again for free after warping.
const ECHO_WINDOW: f32 = 1.0;
/// How long a singularity left by a charged shot lasts, and how far ahead of
/// the ship it is left.
pub const GRAVITON_LIFE: f32 = 2.2;
pub const GRAVITON_AHEAD: f32 = 240.0;
/// How long a kill keeps a ship faster, and by how much.
const RUSH_TIME: f32 = 2.0;
const RUSH_SPEED: f32 = 1.3;
/// How far lightning from a hit reaches, and how hard it hurts.
const VOLTAIC_REACH: f32 = 450.0;
const VOLTAIC_DAMAGE: f32 = 70.0;
/// How low a hull turns an hourglass, for how long it stops enemies, and the
/// wave it sends out to show it.
const HOURGLASS_HULL: f32 = 0.35;
const HOURGLASS_TIME: f32 = 2.5;
const HOURGLASS_WAVE: f32 = 620.0;
const HOURGLASS_COLOR: Rgb = (255, 220, 130);
/// How close enemy shots have to come for a lodestone to turn them away, and how
/// fast it does, in radians a second; and the same for a shield drawing them in.
const LODESTONE_REACH: f32 = 190.0;
const LODESTONE_TURN: f32 = 0.45;
const ROD_REACH: f32 = 380.0;
const ROD_TURN: f32 = 3.2;
/// How many kills light a soul lantern, how many enemies its lightning reaches,
/// and how hard it hits each.
const SOULS: u32 = 20;
const SOUL_BOLTS: usize = 8;
const SOUL_DAMAGE: f32 = 90.0;
/// How far from a ship its rock circles, how fast, in radians a second, how big
/// it is, and how hard it hits and shoves in a second of touching it.
const SATELLITE_ORBIT: f32 = 96.0;
const SATELLITE_SPIN: f32 = 2.6;
const SATELLITE_SIZE: f32 = 26.0;
const SATELLITE_DAMAGE: f32 = 260.0;
const SATELLITE_PUSH: f32 = 2600.0;
/// For how long a copy flies beside a ship, and how far to its side.
const WING_TIME: f32 = 2.0;

/// How far off and how long after it was fired a ship boosting can still catch its
/// comet, how fast it flies to it, how much of the comet's speed it keeps as it
/// gets off, and for how long nothing touches it then.
const RIDE_REACH: f32 = 320.0;
const RIDE_WINDOW: f32 = 0.5;
const RIDE_CATCH: f32 = 2000.0;
const RIDE_KEPT: f32 = 0.6;
const RIDE_GRACE: f32 = 0.25;
/// How much harm a shield has to stop for its grudge to be as big as it gets.
const GRUDGE_FULL: f32 = 120.0;
/// How long enemies take a phantom to still be where it warped from, and how much
/// sooner a boss sees through it.
const UNSEEN_TIME: f32 = 1.5;
pub const UNSEEN_BOSS: f32 = 0.75;
/// How far ahead at least a copy of a chrono takes it to be aiming.
const COPY_SIGHT: f32 = 160.0;
const WING_SIDE: f32 = 58.0;
/// How close to where a warp starts enemies are dragged along, and how fast for
/// each step of the way.
const UNDERTOW_REACH: f32 = 170.0;
const UNDERTOW_PULL: f32 = 7.0;
/// How long after a hit a chrono can still take back what it cost, and how long
/// it has to wait after doing so to do it again.
const WOUND_TIME: f32 = 2.0;
pub(crate) const REWIND_REST: f32 = 12.0;
/// How far apart allies can be for a tether to bind them, how close to it
/// something has to come to be hurt, and how hard.
pub const TETHER_RANGE: f32 = 520.0;
const TETHER_WIDTH: f32 = 28.0;
const TETHER_DAMAGE: f32 = 80.0;

/// How much of each ship's hull an altar takes, and the most it ever takes in
/// all.
const ALTAR_TOLL: f32 = 0.2;
const ALTAR_LIMIT: f32 = 0.6;
/// How many points make up for a relic when there is none left to give.
pub const SPARE_RELIC: u32 = 2;

/// How far apart twins show up, how long one that goes down alone takes to come
/// back, and with how much of its health.
const TWIN_APART: f32 = 260.0;
pub const TWIN_REVIVAL: f32 = 8.0;
const TWIN_RETURN: f32 = 0.5;

/// Where a boss's slam lands, how wide, and how hard it hits a ship.
pub const SLAM_RADIUS: f32 = 150.0;
/// How wide and how hard a leviathan coming up out of the void hits, and the
/// lash of its tail at the end of a coil.
const SURFACE_BLAST: f32 = 180.0;
const SURFACE_DAMAGE: f32 = 24.0;
const LASH_BLAST: f32 = 220.0;
const LASH_DAMAGE: f32 = 20.0;
const SLAM_DAMAGE: f32 = 24.0;
/// How many rifts a boss tears open in a chain towards a ship, at least how far
/// apart, how far past the ship the chain runs, how far aside each strays, how
/// wide each is, how hard it hits, and how long after the one before.
const RIFTS: usize = 6;
const RIFT_STEP: f32 = 130.0;
const RIFT_PAST: f32 = 220.0;
const RIFT_SWAY: f32 = 45.0;
const RIFT_RADIUS: f32 = 95.0;
const RIFT_DAMAGE: f32 = 18.0;
const RIFT_STAGGER: f32 = 0.16;
const RIFT_COLOR: Rgb = (170, 90, 255);
/// How far a boss's pull reaches, how fast it drags ships in, and how wide and
/// how hard the blow after it is.
const PULL_REACH: f32 = 900.0;
const PULL_SPEED: f32 = 300.0;
const PULL_BLAST: f32 = 170.0;
const PULL_DAMAGE: f32 = 22.0;
/// How much further than its blow the shockwave of a boss's pull reaches, in the
/// boss's own color, and how long it takes to fade.
const PULL_BURST: (f32, f32) = (2.4, 0.8);
/// How hard a cataclysm hits a ship caught outside the safe spots.
const CATACLYSM_DAMAGE: f32 = 55.0;
/// How close to a jet of plasma a ship gets burnt, and how badly each time.
const JET_WIDTH: f32 = 30.0;
const JET_HIT: f32 = 6.0;

/// How fast the wall of fire from a cataclysm sweeps out.
pub const SWEEP_SPEED: f32 = 900.0;
/// The color of the orbs a boss lets go to chase the ships, and of its smog.
/// How many shots past the first a wraith a boss lets go of can take.
const SEEKER_TOUGHNESS: u32 = 2;
const SMOG_COLOR: Rgb = (120, 170, 80);
/// How many canisters a boss lobs at least, and how far ahead of a ship one
/// lands, in seconds of its flight.
const SHELLS: usize = 3;
const SHELL_LEAD: f32 = 1.0;

/// How far `pos` is from the segment between `from` and `to`.
/// How much health a boss with `moves` has, as a share of its own, out in the
/// `wild` or not, in `wave`.
fn boss_health(wild: bool, wave: u32, moves: usize) -> f32 {
    match (wild, LATE_BOSS, WILD_BOSS) {
        (false, (from, share), _) if wave >= from => share,
        (true, _, (from, share)) if wave >= from && moves >= 2 => share,
        _ => 1.0,
    }
}

/// A boss's move that began or landed this step: the boss, where it was, where
/// it aimed, and the move.
type Move = (u32, Vec2, Vec2, Option<Attack>, Option<Attack>);

/// How far ahead of the ship what a test calls in shows up.
#[cfg(test)]
const SUMMON_DISTANCE: f32 = 360.0;

/// How long a boss takes to die once dealt its last blow, in seconds, and how
/// often it blows up on the way.
const AGONY: f32 = 3.0;
const AGONY_BEAT: f32 = 0.11;

/// The color of the dust a boss raises.
pub const DUST: Rgb = (150, 147, 155);

/// How many sparks the shield over a safe spot throws off a wall of fire.
const SHIELD_SPARKS: usize = 16;
const SHIELD_GREEN: Rgb = (90, 255, 150);

/// How far the shockwave of a boss going up reaches, and how many blasts go off
/// around it.
const DEATH_WAVE: f32 = 900.0;
const DEATH_BLASTS: usize = 7;
/// How much further than its blow the shockwave of a boss slamming down
/// reaches, and how long it takes to fade.
const SLAM_WAVE: (f32, f32) = (2.6, 0.7);
/// How much further than its reach a blast's shockwave goes, and how long it
/// takes to fade.
const BLAST_WAVE: (f32, f32) = (1.15, 0.75);

/// Which wave of a sector gives cards, besides the one with its boss.
const CARD_WAVE: u32 = 3;

/// The share of the hull a repair card gives back.
const CARD_REPAIR: f32 = 0.5;

/// How many pylons go up around a boss, and the final one.
const PYLONS: usize = 2;
const FINAL_PYLONS: usize = 3;

/// How far from a hive its eggs land.
const EGG_REACH: (f32, f32) = (90.0, 420.0);

/// How much of a hive an egg heals as it hatches, and what comes out of it.
const EGG_HEAL: f32 = 0.01;
const EGG_BROOD: usize = 2;

/// How quickly the ship gets up to speed and stops, as a rule and on ice.
const GRIP: f32 = 15.0;
const ICE_GRIP: f32 = 3.2;

/// How far away a black hole is from the middle of the map, how far it reaches, how
/// fast it pulls in what is about to fall, and what it does in there: to the ship,
/// and to the share of an enemy's health each second.
const HOLE_AWAY: (f32, f32) = (560.0, 1100.0);
const HOLE_REACH: f32 = 640.0;
const HOLE_PULL: f32 = 215.0;
pub const HOLE_CORE: f32 = 45.0;
const HOLE_DAMAGE: f32 = 14.0;
const HOLE_GRIND: f32 = 0.4;

/// How close an enemy has to get for a black hole not to let go of it, and how fast
/// it is drawn in until then, as a share of its own speed.
const HOLE_GRASP: f32 = 190.0;
const HOLE_LEEWAY: f32 = 0.75;

/// How many mines there are, how big they are, how often another shows up, and what
/// they do to the ship and, before growing along with it, to enemies.
const MINES: usize = 16;
const MINE_SIZE: f32 = 33.0;
const MINE_INTERVAL: f32 = 4.0;
const MINE_DAMAGE: (f32, f32) = (15.0, 45.0);

/// How often lightning strikes, how long after its warning, how much around it is
/// hit, and what it does to the ship and to enemies.
const STORM_INTERVAL: f32 = 1.0;
const STORM_WARNING: f32 = 0.95;
const STORM_RADIUS: f32 = 80.0;
const STORM_DAMAGE: (f32, f32) = (14.0, 30.0);

/// How many more enemies, as a share, a swarm has, and how tough each is.
const SWARM_SHARE: f32 = 0.75;
const SWARM_HEALTH: f32 = 0.5;

/// How much each mutation does every time over: how much faster enemies get, how
/// much health they get back each second, and how hard they explode.
const FRENZY: f32 = 0.12;
const REGROWTH: f32 = 0.01;
const VOLATILE_DAMAGE: f32 = 7.0;
const VOLATILE_RADIUS: f32 = 75.0;

/// How close an ally has to stay to a wreck to bring it back, for how long, and
/// with what share of its hull and how long untouchable it comes back.
pub const REVIVE_RADIUS: f32 = 110.0;
const REVIVE_TIME: f32 = 3.0;
const REVIVE_HEALTH: f32 = 0.3;
const REVIVE_GRACE: f32 = 2.0;

/// How much more health and how many more enemies each ship beyond the first
/// brings to a wave.
const CREW_HEALTH: f32 = 0.6;
const CREW_ENEMIES: f32 = 0.5;

/// From which wave, and by how much, the bosses of the campaign's last sectors
/// have more health, and those made up out in the wild with several moves less.
const LATE_BOSS: (u32, f32) = (15, 1.2);

/// The chance that a boss beaten pays a relic.
const BOSS_RELIC: f32 = 0.5;
const WILD_BOSS: (u32, f32) = (30, 0.8);
const VOLATILE_FUSE: f32 = 0.7;

/// The most of a mutation there is to feel.
const MUTATION_LIMIT: u32 = 3;

/// The color of the points a kill is worth, rising over it, and how far above
/// it they start, clear of the damage done to it.
const SCORE_COLOR: Rgb = (120, 190, 255);
const SCORE_LIFT: f32 = 28.0;

/// What the player wants to do this step. `aim` is an arena position. `swap` is
/// only set on the step it is asked for.
#[derive(Default)]
pub struct PlayerInput {
    pub direction: Vec2,
    pub aim:       Option<Vec2>,
    pub shoot:     bool,
    pub charge:    bool,
    pub ability:   bool,
    pub swap:      bool,
}

/// Something that happened and should be heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Cue {
    Shoot(WeaponType),
    ChargedShot,
    ChargeReady,
    Swap,
    EnemyShoot,
    Snipe,
    Boost,
    Guard,
    Warp,
    Hit,
    Kill,
    Hurt,
    Blocked,
    Explosion,
    BossDeath,
    BossBreak,
    Crash,
    Portal,
    Pickup,
    Heal,
    Warning,
    DiscHop,
    DiscCatch,
    Mirror,
    DomeUp,
    ParrySmall,
    ParryBig,
    DomeDown,
    RivetStick,
    Magnet,
    Hook,
    Suck,
    Gulp,
    FieldOn,
    FieldOff,
    Tick,
    DebtDue,
}

/// - `base`: the ship's own weapon.
/// - `special`, `ammo`: the weapon carried besides it, and what is left in it; `special_drawn` is whether it is the one in hand.
/// - `quirk`: what is odd about that weapon, if anything.
/// - `energy`: how much of the ship's ability is left, from 0 to 1, and
///   `energy_delay` how long until it starts coming back.
/// - `boosting`: whether the ability is in use, for the ships that hold it.
/// - `ambush`: how long a phantom hits harder for, having warped.
/// - `charge`: how charged the shot is, from 0 to 1. Once full it keeps until
///   fired; `spare_charge` is whether it then keeps once more, and `charge_kept`
///   how much of it did not come from holding the trigger.
/// - `charge_rest`: how long until another shot can be charged.
/// - `charge_spent`: whether holding the trigger is of no more use, the press
///   having already fired or filled the charge.
/// - `volley`: how many shots were fired so far.
/// - `aegis`: whether the next hit is blocked.
/// - `failsafe`: whether the next fatal hit is survived.
/// - `loadout`: its upgrades, and what it has to spend on more.
/// - `hurt`: fades from 1 to 0 after it is hit, for the screen to react to.
/// - `revive`: how long an ally has stayed by it since it was wrecked.
/// - `jolt`: how hard its pilot's screen is to shake, from what just happened to
///   it alone, until the game shakes it.
/// - `thrust`: the way its pilot is steering, if any, for its engine to show.
/// - `absent`: its pilot left the run, which goes on without the ship.
/// - `rush`: how much longer kills keep it faster, and `echo` how much longer it
///   can warp again for free.
/// - `mirror`: how much longer a sentinel holds its mirror up, and
///   `mirror_size` how big it is.
/// - `leech`: the boss a lamprey is latched onto, if any.
/// - `riding`: whether it is on the back of a comet of its own.
/// - `grudge`: how much stronger what its shield stopped makes its next shockwave,
///   from 0 to 1.
/// - `unseen`: where enemies still take it to be, having warped from there, and for
///   how much longer.
/// - `stats`: what it has done so far in the run.
pub struct Player {
    pub pos:            Vec2,
    pub vel:            Vec2,
    pub health:         f32,
    pub facing:         f32,
    pub base:           WeaponType,
    pub special:        Option<WeaponType>,
    pub special_drawn:  bool,
    pub quirk:          Option<Quirk>,
    pub ammo:           f32,
    pub energy:         f32,
    pub energy_delay:   f32,
    pub boosting:       bool,
    pub ability_held:   bool,
    pub invulnerable:   f32,
    pub ambush:         f32,
    pub charge:         f32,
    pub spare_charge:   bool,
    pub charge_kept:    f32,
    pub charge_rest:    f32,
    pub charge_held:    bool,
    pub charge_spent:   bool,
    pub shoot_cooldown: f32,
    pub volley:         u32,
    pub drone_cooldown: f32,
    pub aegis:          bool,
    pub aegis_timer:    f32,
    pub failsafe:       bool,
    pub loadout:        Loadout,
    pub hurt:           f32,
    pub revive:         f32,
    pub jolt:           f32,
    pub thrust:         Vec2,
    pub absent:         bool,
    pub rush:           f32,
    pub echo:           f32,
    pub warped:         f32,
    pub hourglass:      bool,
    pub wounds:         Vec<(f32, f32)>,
    pub rewind_rest:    f32,
    pub bite:           f32,
    pub gorged:         f32,
    pub maw:            f32,
    pub gulp:           f32,
    pub mirror:         f32,
    pub mirror_size:    f32,
    pub leech:          Option<Leech>,
    pub riding:         bool,
    pub grudge:         f32,
    pub unseen:         (Vec2, f32),
    pub deja:           Option<(f32, f32)>,
    pub scorched:       f32,
    pub sight:          f32,
    pub souls:          u32,
    pub stats:          Stats,
    passed:             (Vec<Card>, Vec<Relic>),
}

/// What a ship did over a run: the damage each weapon dealt, and `other` what
/// its ability, burns and poisons did; how many it killed; the ships it
/// `rescued`, by their place in [`World::players`]; and the damage it took.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Stats {
    pub damage:  [f32; WeaponType::ALL.len()],
    pub other:   f32,
    pub kills:   u32,
    pub rescued: Vec<u8>,
    pub taken:   f32,
}

impl Stats {
    /// All the damage dealt, however it was.
    pub fn dealt(&self) -> f32 {
        self.damage.iter().sum::<f32>() + self.other
    }
}

impl Player {
    fn new(ship: Ship) -> Self {
        Self {
            pos:            center(),
            vel:            Vec2::ZERO,
            health:         ship.stats().health,
            facing:         0.0,
            base:           ship.weapon(),
            special:        None,
            special_drawn:  false,
            quirk:          None,
            ammo:           0.0,
            energy:         1.0,
            energy_delay:   0.0,
            boosting:       false,
            ability_held:   false,
            invulnerable:   0.0,
            ambush:         0.0,
            charge:         0.0,
            spare_charge:   false,
            charge_kept:    0.0,
            charge_rest:    0.0,
            charge_held:    false,
            charge_spent:   false,
            shoot_cooldown: 0.0,
            volley:         0,
            drone_cooldown: 0.0,
            aegis:          false,
            aegis_timer:    0.0,
            failsafe:       true,
            loadout:        Loadout::new(ship),
            hurt:           0.0,
            revive:         0.0,
            jolt:           0.0,
            thrust:         Vec2::ZERO,
            absent:         false,
            rush:           0.0,
            echo:           0.0,
            warped:         0.0,
            hourglass:      true,
            wounds:         Vec::new(),
            rewind_rest:    0.0,
            bite:           0.0,
            gorged:         0.0,
            maw:            0.0,
            gulp:           0.0,
            mirror:         0.0,
            mirror_size:    0.0,
            leech:          None,
            riding:         false,
            grudge:         0.0,
            unseen:         (Vec2::ZERO, 0.0),
            deja:           None,
            scorched:       0.0,
            sight:          0.0,
            souls:          0,
            stats:          Stats::default(),
            passed:         (Vec::new(), Vec::new()),
        }
    }

    /// Whether it is still flying, rather than a wreck waiting to be revived or
    /// gone with its pilot.
    pub fn alive(&self) -> bool {
        self.health > 0.0 && !self.absent
    }

    /// Whether the trigger is being held to charge a shot.
    pub fn charging(&self) -> bool {
        self.charge_held && !self.charge_spent && self.charge_rest <= 0.0
    }

    /// The weapon in hand.
    pub fn weapon(&self) -> WeaponType {
        self.special
            .filter(|_: &WeaponType| self.special_drawn)
            .unwrap_or(self.base)
    }

    /// What is odd about the weapon in hand.
    pub fn quirk(&self) -> Option<Quirk> {
        self.quirk.filter(|_: &Quirk| self.special_drawn)
    }

    /// The share of something that is left with the weapon in hand.
    pub fn share(&self, flaw: Flaw) -> f32 {
        self.quirk().map_or(1.0, |quirk: Quirk| quirk.share(flaw))
    }

    /// Draws a full `weapon`, in place of any other but the ship's own.
    pub fn equip(&mut self, weapon: WeaponType) {
        self.special_drawn = weapon != self.base;
        if self.special_drawn {
            self.special = Some(weapon);
            self.quirk = None;
            self.ammo = weapon.stats().ammo;
        }
    }

    /// Uses up ammo of the weapon in hand, dropping it once empty.
    pub fn spend_ammo(&mut self, amount: f32) {
        if self.weapon() == self.base {
            return;
        }

        self.ammo -= amount;
        if self.ammo <= 0.001 {
            self.special = None;
            self.quirk = None;
            self.special_drawn = false;
        }
    }

    /// Gets ammo back, as long as there is `room` for it.
    pub fn reload(&mut self, amount: f32, room: f32) {
        if self.special.is_some() {
            self.ammo = (self.ammo + amount).min(room);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PickupKind {
    Weapon(WeaponType),
    Heal,
}

impl PickupKind {
    pub fn color(self) -> Rgb {
        match self {
            PickupKind::Weapon(weapon) => weapon.color(),
            PickupKind::Heal => HEAL_COLOR,
        }
    }
}

/// `quirk` is what is odd about the weapon it is, if anything.
pub struct Pickup {
    pub pos:   Vec2,
    pub kind:  PickupKind,
    pub life:  f32,
    pub quirk: Option<Quirk>,
}

impl Pickup {
    pub fn color(&self) -> Rgb {
        self.quirk.map_or(self.kind.color(), |quirk: Quirk| quirk.perk.color())
    }
}

/// A portal an enemy is about to come out of.
pub struct Portal {
    pub pos:   Vec2,
    pub timer: f32,
    pub kind:  EnemyKind,
}

/// An asteroid about to strike.
pub struct Asteroid {
    pub pos:   Vec2,
    pub timer: f32,
}

impl Asteroid {
    /// Which way it came from.
    pub const TRAIL: Vec2 = Vec2::new(0.447, -0.894);

    /// Where it is on its way down.
    pub fn in_flight(&self) -> Vec2 {
        self.pos + Self::TRAIL * (620.0 * self.timer / ASTEROID_WARNING)
    }
}

/// What a phantom leaves where it warped from, about to explode, and which
/// ship that was.
pub struct Decoy {
    pub pos:    Vec2,
    pub facing: f32,
    pub timer:  f32,
    pub owner:  usize,
}

/// What has to be kept standing through an escort.
pub struct Beacon {
    pub pos:    Vec2,
    pub health: f32,
    pub max:    f32,
}

/// Where a twin went down while the other still stands, and how long until it is
/// back unless the other goes down too.
pub struct Revival {
    pub pos:   Vec2,
    pub timer: f32,
}

/// An explosion, the ship it is credited to if it is any's and the weapon that
/// set it off if one did, what it is made of, and whether it is a boss's own
/// heavy blow, which wears a dome down more.
pub struct Blast {
    pub pos:           Vec2,
    pub radius:        f32,
    pub enemy_damage:  f32,
    pub player_damage: f32,
    pub color:         Rgb,
    pub owner:         Option<usize>,
    pub burn:          Burn,
    pub weapon:        Option<WeaponType>,
    pub heavy:         bool,
}

/// Somewhere about to be hit, by the `strike` it is. `lead` is how long the
/// warning lasts in all.
pub struct Hazard {
    pub pos:    Vec2,
    pub timer:  f32,
    pub lead:   f32,
    pub radius: f32,
    pub damage: (f32, f32),
    pub strike: Strike,
}

/// What is about to hit somewhere: lightning, what is left of an enemy going
/// up, or a rift a boss tore open erupting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Strike {
    Bolt,
    Exhaust,
    Rift,
}

/// What a run flown together is: the campaign, or AETERNUM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RunMode {
    Campaign,
    Aeternum,
}

impl RunMode {
    pub fn name(self) -> &'static str {
        match self {
            RunMode::Campaign => "CAMPAIGN",
            RunMode::Aeternum => "AETERNUM",
        }
    }

    /// The one after it, to choose between them in turn.
    pub fn next(self) -> Self {
        match self {
            RunMode::Campaign => RunMode::Aeternum,
            RunMode::Aeternum => RunMode::Campaign,
        }
    }
}

/// One run: the whole simulation, with no knowledge of windows, input devices
/// or audio. The game feeds it a [`PlayerInput`] and reads back state and cues.
///
/// `voyage` is set beyond known space, as may be `hole`, where a black hole is, and
/// `guard`, another boss's way of guarding itself for the boss of the wave.
/// `crossing` is set once a way on is chosen, until the next wave: whether it
/// leaves known space. A `risky` way brings a boss into the next wave, the
/// `risk_wave`, which pays a relic, as `relic_due` says one is. A boss pays one
/// only now and then; `boss_relic` says whether it did, until the next wave, so
/// that the way on does not offer another at an altar.
/// `clouds` and `zones` are what bosses' moves leave around: smog that hurts,
/// and the safe spots from a cataclysm; `sweeps` are the walls of fire a
/// cataclysm sends out, where from and how far they reached; `shells` the
/// canisters of poison bosses lob, each a cloud once it lands. `husks` are bosses dealt their last
/// blow, blowing up on their way out. `hurled` are the enemies a shield sent flying
/// into the others: which, for how long yet, and by whose ship. `wings` are the
/// copies that fly beside a ship for a while and fire along with it, `devices` what
/// abilities set up, and `echoes` the shots about to fire again, and when. `late` is
/// what blew up where time runs slow and has yet to open up, and when it will.
pub struct World {
    pub arena:               Arena,
    pub players:             Vec<Player>,
    pub enemies:             Vec<Enemy>,
    pub bullets:             Vec<Bullet>,
    pub pickups:             Vec<Pickup>,
    pub portals:             Vec<Portal>,
    pub asteroids:           Vec<Asteroid>,
    pub blasts:              Vec<Blast>,
    pub decoys:              Vec<Decoy>,
    pub wings:               Vec<Decoy>,
    pub devices:             Vec<Device>,
    pub(crate) echoes:       Vec<(f32, Bullet)>,
    pub late:                Vec<(f32, Late)>,
    pub(crate) caught:       Vec<usize>,
    pub lashes:              Vec<Lash>,
    pub rivets:              Vec<Rivet>,
    pub(crate) wire_clock:   f32,
    pub(crate) mirror_clock: f32,
    pub hazards:             Vec<Hazard>,
    pub mines:               Vec<Vec2>,
    pub hole:                Option<Vec2>,
    pub guard:               Option<Guard>,
    pub voyage:              Option<Voyage>,
    pub husks:               Vec<Enemy>,
    pub clouds:              Vec<Cloud>,
    pub zones:               Vec<Vec2>,
    pub sweeps:              Vec<(Vec2, f32)>,
    pub shells:              Vec<Shell>,
    pub revivals:            Vec<Revival>,
    pub beacon:              Option<Beacon>,
    pub embers:              Vec<(Vec2, f32, usize)>,
    pub hurled:              Vec<(u32, f32, usize)>,
    pub combos:              Vec<crate::combo::Combo>,
    pub hunt_timer:          f32,
    pub crossing:            Option<bool>,
    pub risky:               bool,
    pub risk_wave:           bool,
    pub relic_due:           bool,
    pub boss_relic:          bool,
    pub fx:                  Effects,
    pub cues:                Vec<Cue>,
    pub rng:                 Rng,
    pub event:               WaveEvent,
    pub wave:                u32,
    pub score:               u32,
    pub time:                f32,
    pub wave_time:           f32,
    pub demo:                bool,
    pub(crate) flow:         FlowField,
    queue:                   Vec<EnemyKind>,
    pub(crate) combo:        u32,
    pub(crate) combo_timer:  f32,
    pub best_combo:          u32,
    pub(crate) freeze:       f32,
    spawn_timer:             f32,
    asteroid_timer:          f32,
    pub(crate) clear_timer:  f32,
    pub(crate) arena_seed:   u64,
    weapon_timer:            f32,
    trail_timer:             f32,
    mine_timer:              f32,
    storm_timer:             f32,
    next_id:                 u32,
}

impl World {
    /// Sets up a run in `ship` at wave `wave`, determined entirely by `seed` and
    /// the inputs.
    pub fn new(seed: u64, ship: Ship, wave: u32) -> Self {
        Self::crew(seed, &[ship], wave)
    }

    /// Sets up a run for one ship of each of `ships` together, at wave `wave`.
    pub fn crew(seed: u64, ships: &[Ship], wave: u32) -> Self {
        let mut world: Self = Self::blank(seed, ships);
        world.start_wave(wave);
        world
    }

    /// Sets up a run of that `mode` for one ship of each of `ships` together.
    pub fn of(mode: RunMode, seed: u64, ships: &[Ship]) -> Self {
        match mode {
            RunMode::Campaign => Self::crew(seed, ships, 1),
            RunMode::Aeternum => Self::beyond_crew(seed, ships),
        }
    }

    /// Sets up a run beyond known space.
    pub fn beyond(seed: u64, ship: Ship) -> Self {
        Self::beyond_crew(seed, &[ship])
    }

    /// Sets up a run beyond known space for one ship of each of `ships` together.
    pub fn beyond_crew(seed: u64, ships: &[Ship]) -> Self {
        let mut world: Self = Self::blank(seed, ships);
        let sector: Sector = Sector::first(&mut world.rng);
        world.embark(sector);
        world.start_wave(1);
        world
    }

    fn blank(seed: u64, ships: &[Ship]) -> Self {
        let arena: Arena = Arena::open();
        let flow: FlowField = FlowField::new(&arena, center());

        Self {
            arena,
            players: ships.iter().map(|ship: &Ship| Player::new(*ship)).collect(),
            enemies: Vec::new(),
            bullets: Vec::new(),
            pickups: Vec::new(),
            portals: Vec::new(),
            asteroids: Vec::new(),
            blasts: Vec::new(),
            decoys: Vec::new(),
            wings: Vec::new(),
            devices: Vec::new(),
            echoes: Vec::new(),
            late: Vec::new(),
            caught: Vec::new(),
            lashes: Vec::new(),
            rivets: Vec::new(),
            wire_clock: 0.0,
            mirror_clock: 0.0,
            hazards: Vec::new(),
            mines: Vec::new(),
            hole: None,
            guard: None,
            voyage: None,
            husks: Vec::new(),
            clouds: Vec::new(),
            zones: Vec::new(),
            sweeps: Vec::new(),
            shells: Vec::new(),
            revivals: Vec::new(),
            beacon: None,
            hunt_timer: 0.0,
            crossing: None,
            risky: false,
            risk_wave: false,
            relic_due: false,
            boss_relic: false,
            embers: Vec::new(),
            hurled: Vec::new(),
            combos: Vec::new(),
            fx: Effects::new(),
            cues: Vec::new(),
            rng: Rng::new(seed),
            event: WaveEvent::None,
            wave: 0,
            score: 0,
            time: 0.0,
            wave_time: 0.0,
            demo: false,
            flow,
            queue: Vec::new(),
            combo: 0,
            combo_timer: 0.0,
            best_combo: 0,
            freeze: 0.0,
            spawn_timer: 0.0,
            asteroid_timer: 0.0,
            clear_timer: 0.0,
            arena_seed: 0,
            weapon_timer: FIRST_WEAPON_PICKUP,
            trail_timer: 0.0,
            mine_timer: 0.0,
            storm_timer: 0.0,
            next_id: 0,
        }
    }

    /// Sets up somewhere beyond known space for `ship` to try things in, with
    /// nothing to fight until it is called in.
    #[cfg(test)]
    pub fn sandbox(seed: u64, ship: Ship) -> Self {
        let mut world: Self = Self::blank(seed, &[ship]);
        world.voyage = Some(Voyage::new(Sector {
            seed,
            number: 1,
            rules: Vec::new(),
            mutation: None,
            shape: Shape::Open,
            prize: Tier::Void,
            stop: None,
            stopover: false,
        }));
        world.start_wave(1);
        world.event = WaveEvent::None;
        world.queue.clear();
        world.guard = None;
        world
    }

    /// The relics a boss leaves the ship `pilot` to choose one of.
    pub fn relics_for(&mut self, pilot: usize) -> Vec<Relic> {
        let crew: bool = self.players.len() > 1;
        let player: &mut Player = &mut self.players[pilot];
        let (ship, held, passed): (Ship, &[Relic], &[Relic]) =
            (player.loadout.ship, &player.loadout.relics, &player.passed.1);
        let relics: Vec<Relic> = crate::relic::offer(ship, held, passed, crew, &mut self.rng);
        player.passed.1 = relics.clone();
        relics
    }

    /// Makes up with points for a relic that is due to whoever has every one
    /// there is for them already.
    pub fn make_up_for_relics(&mut self) {
        let crew: bool = self.players.len() > 1;
        for player in &mut self.players {
            if crate::relic::left(player.loadout.ship, &player.loadout.relics, crew).is_empty() {
                player.loadout.points += SPARE_RELIC;
            }
        }
    }

    /// Gives the ship `pilot` a relic, unless it has it already or it is another
    /// ship's.
    pub fn take_relic(&mut self, pilot: usize, relic: Relic) -> bool {
        let loadout: &mut Loadout = &mut self.players[pilot].loadout;
        let fits: bool = relic.ship().is_none_or(|ship: Ship| ship == loadout.ship);
        if loadout.holds(relic) || !fits {
            return false;
        }
        loadout.relics.push(relic);
        true
    }

    /// Calls in an enemy of that `kind` a little ahead of the first ship, guarded
    /// another way than its own if it is a boss and `guard` says so, and making no
    /// other move than `attack` if there is one.
    #[cfg(test)]
    pub fn summon(&mut self, kind: EnemyKind, (guard, attack): (Option<Guard>, Option<Attack>)) {
        self.guard = guard.filter(|g: &Guard| kind.guard() != Some(*g));
        let player: &Player = &self.players[0];
        let ahead: Vec2 = player.pos + from_angle(player.facing) * SUMMON_DISTANCE;
        let edge: Vec2 = crate::common::ARENA_SIZE - Vec2::splat(CELL);
        let pos: Vec2 = Vec2::new(ahead.x.clamp(CELL, edge.x), ahead.y.clamp(CELL, edge.y));
        self.spawn(kind, pos);
        self.guard = None;
        if let Some(attack) = attack.filter(|_: &Attack| kind.is_boss()) {
            for boss in self.enemies.iter_mut().filter(|e: &&mut Enemy| e.kind == kind) {
                boss.attacks = vec![attack; kind.phases() as usize];
            }
        }
    }

    /// Gets rid of every enemy and of everything that is out to hurt the ships.
    #[cfg(test)]
    pub fn clear_arena(&mut self) {
        self.enemies.clear();
        self.husks.clear();
        self.portals.clear();
        self.queue.clear();
        self.hazards.clear();
        self.asteroids.clear();
        self.blasts.clear();
        self.bullets.retain(|b: &Bullet| b.friendly);
    }

    /// Sets course for a sector beyond known space.
    pub fn embark(&mut self, sector: Sector) {
        match &mut self.voyage {
            Some(voyage) => voyage.enter(sector),
            None => self.voyage = Some(Voyage::new(sector)),
        }
    }

    /// Whether the run is out past the campaign, beyond known space or after its
    /// last wave, where bosses are any of them, guarded and moving every which way.
    pub fn wild(&self) -> bool {
        self.wave > FINAL_WAVE || self.voyage.is_some()
    }

    /// Whether there is a way to choose, now that the boss of a sector is down.
    pub fn at_crossroads(&self) -> bool {
        self.event == WaveEvent::Boss && self.crossing.is_none()
    }

    /// The ways on from there.
    pub fn routes(&mut self) -> [Sector; 2] {
        let number: u32 = Sector::number_of(self.wave + 1);
        let without: Option<Stop> = self.boss_relic.then_some(Stop::Altar);
        if self.voyage.is_none() && self.wave < FINAL_WAVE {
            return Sector::stopovers(number, without, &mut self.rng);
        }
        Sector::routes(number, without, &mut self.rng)
    }

    /// Remakes the flaw of every weapon carried, at a workshop.
    pub fn rework(&mut self) {
        for pilot in 0..self.players.len() {
            let Some(quirk) = self.players[pilot].quirk else {
                continue;
            };
            let others: Vec<Flaw> = Flaw::ALL.into_iter().filter(|f: &Flaw| *f != quirk.flaw).collect();
            let flaw: Flaw = others[self.rng.index(others.len())];
            self.players[pilot].quirk = Some(Quirk { flaw, ..quirk });
            let pos: Vec2 = self.players[pilot].pos;
            self.fx.spawn_popup(
                pos - Vec2::Y * 40.0,
                format!("-{} BECOMES -{}", quirk.flaw.name(), flaw.name()),
                (255, 210, 80),
            );
        }
        self.cue(Cue::Pickup);
    }

    /// Takes a share of every ship's hull for good, at an altar.
    pub fn sacrifice(&mut self) {
        for pilot in 0..self.players.len() {
            let loadout: &mut Loadout = &mut self.players[pilot].loadout;
            loadout.sacrificed = (loadout.sacrificed + ALTAR_TOLL).min(ALTAR_LIMIT);
            let most: f32 = loadout.max_health();
            self.players[pilot].health = self.players[pilot].health.min(most);
            let pos: Vec2 = self.players[pilot].pos;
            self.fx.spawn_ring(pos, 140.0, (255, 90, 80));
        }
    }

    /// What a merchant has for the ship of `pilot`: cards from its deck, and a
    /// repair.
    pub fn wares(&mut self, pilot: usize) -> Vec<Ware> {
        let mut wares: Vec<Ware> = self.hand(pilot, false).into_iter().map(Ware::Card).collect();
        wares.push(Ware::Repair);
        wares
    }

    /// Buys `ware` for the ship of `pilot` with points of its tree, if it has
    /// enough. Reports whether it did.
    pub fn buy(&mut self, pilot: usize, ware: Ware) -> bool {
        let price: u32 = ware.price();
        let loadout: &mut Loadout = &mut self.players[pilot].loadout;
        if loadout.points < price {
            return false;
        }
        loadout.points -= price;
        match ware {
            Ware::Card(card) => self.play(pilot, card),
            Ware::Repair => self.heal(pilot, self.players[pilot].loadout.max_health() * REPAIR_SHARE),
        }
        true
    }

    /// What is different about the current sector.
    pub fn rules(&self) -> &[Rule] {
        self.voyage.as_ref().map_or(&[], |v: &Voyage| &v.sector.rules)
    }

    pub fn ruled_by(&self, rule: Rule) -> bool {
        self.rules().contains(&rule)
    }

    /// How far enemies have mutated a certain way.
    fn mutated(&self, mutation: Mutation) -> f32 {
        let level: u32 = self.voyage.as_ref().map_or(0, |v: &Voyage| v.level(mutation));
        level.min(MUTATION_LIMIT) as f32
    }

    /// Jumps to a new map and begins wave `wave` there. What was left lying
    /// around comes along: health as if collected, and weapons to the ship's side.
    /// Whether the boss just beaten pays a relic, as it does about half the time.
    pub fn roll_boss_relic(&mut self) -> bool {
        self.boss_relic = self.rng.unit() < BOSS_RELIC;
        self.boss_relic
    }

    pub fn start_wave(&mut self, wave: u32) {
        self.boss_relic = false;
        let heals: usize = self
            .pickups
            .iter()
            .filter(|p: &&Pickup| p.kind == PickupKind::Heal)
            .count();
        for pilot in 0..self.players.len() {
            self.heal(pilot, heals as f32 * HEAL_AMOUNT);
        }

        self.wave = wave;
        self.wave_time = 0.0;
        self.clear_timer = 0.0;
        self.spawn_timer = SPAWN_INTERVAL * 2.0;
        self.asteroid_timer = ASTEROID_INTERVAL * 3.0;
        self.bullets.clear();
        self.asteroids.clear();
        self.decoys.clear();
        self.wings.clear();
        self.devices.clear();
        self.echoes.clear();
        self.late.clear();
        self.blasts.clear();
        self.hazards.clear();
        self.husks.clear();
        self.clouds.clear();
        self.lashes.clear();
        self.rivets.clear();
        self.zones.clear();
        self.revivals.clear();
        self.embers.clear();
        self.hurled.clear();
        self.mines.clear();

        let wild: bool = self.wild();
        let (event, mut roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(wave, wild, &mut self.rng);
        let boss: Option<EnemyKind> = roster.iter().copied().find(|k: &EnemyKind| k.is_boss());
        self.guard = boss.filter(|_: &EnemyKind| wild).map(|kind: EnemyKind| self.mix(kind));
        if self.ruled_by(Rule::Swarm) {
            let common: Vec<EnemyKind> = roster.iter().copied().filter(|k: &EnemyKind| !k.is_boss()).collect();
            for _ in 0..(common.len() as f32 * SWARM_SHARE) as usize {
                roster.push(common[self.rng.index(common.len())]);
            }
        }
        let extra: usize = (roster.len() as f32 * CREW_ENEMIES * self.extra_ships()) as usize;
        let common: Vec<EnemyKind> = roster.iter().copied().filter(|k: &EnemyKind| !k.is_boss()).collect();
        for _ in 0..if common.is_empty() { 0 } else { extra } {
            roster.push(common[self.rng.index(common.len())]);
        }
        self.risk_wave = std::mem::take(&mut self.risky);
        if self.risk_wave {
            roster.push(EnemyKind::campaign_boss(&mut self.rng));
        }
        roster.reverse();
        self.event = event;
        self.queue = roster;
        self.crossing = None;

        self.arena_seed = self.rng.state();
        self.arena = Self::lay_arena(self.voyage.as_ref(), &mut self.rng);
        let count: usize = self.players.len();
        for (i, player) in self.players.iter_mut().enumerate() {
            let spread: Vec2 = if count > 1 {
                from_angle(TAU * i as f32 / count as f32) * CELL
            } else {
                Vec2::ZERO
            };
            player.pos = center() + spread;
            player.vel = Vec2::ZERO;
            player.failsafe = true;
            player.hourglass = true;
        }
        self.flow = FlowField::toward(&self.arena, &self.ships());
        for pilot in 0..count {
            self.fx
                .spawn_ring(self.players[pilot].pos, 260.0, self.ship_color(pilot));
        }

        self.pickups.clear();
        self.weapon_timer = FIRST_WEAPON_PICKUP;
        self.lay_rules();
        self.lay_event();
    }

    /// Sets up what the wave's event needs: the bounty of a hunt, or the beacon of
    /// an escort.
    fn lay_event(&mut self) {
        self.beacon = None;
        self.hunt_timer = 0.0;
        match self.event {
            WaveEvent::Hunt => {
                let pos: Vec2 = self.free_spot();
                self.spawn(EnemyKind::Gorer, pos);
                if let Some(quarry) = self.enemies.last_mut() {
                    quarry.quarry = true;
                    if !quarry.elite {
                        quarry.promote();
                    }
                }
                self.hunt_timer = HUNT_TIME;
            }
            WaveEvent::Escort => {
                let near: Vec2 = center() - Vec2::Y * (2.0 * CELL);
                let pos: Vec2 = if self.arena.blocked(near, BEACON_SIZE) {
                    center()
                } else {
                    near
                };
                let max: f32 = BEACON_HEALTH.0 + BEACON_HEALTH.1 * self.wave as f32;
                self.beacon = Some(Beacon { pos, health: max, max });
            }
            _ => {}
        }
    }

    /// Runs what the wave's event keeps doing: a bounty getting away, and enemies
    /// wearing a beacon down.
    fn step_event(&mut self, dt: f32) {
        if self.hunt_timer > 0.0 {
            self.hunt_timer -= dt;
            if self.hunt_timer <= 0.0
                && let Some(index) = self.enemies.iter().position(|e: &Enemy| e.quarry)
            {
                let quarry: Enemy = self.enemies.swap_remove(index);
                self.blow_up(quarry.pos, Size::Medium, Burn::Dust, (255, 210, 80));
                self.fx.spawn_popup(quarry.pos, "ESCAPED".into(), (255, 210, 80));
                self.cue(Cue::Portal);
            }
        }

        let Some(beacon) = &mut self.beacon else { return };
        for enemy in self.enemies.iter() {
            let stats: EnemyStats = enemy.kind.stats();
            if squares_overlap(enemy.pos, stats.size, beacon.pos, BEACON_SIZE) {
                beacon.health -= stats.contact * 2.0 * dt;
            }
        }
        if beacon.health <= 0.0 {
            let pos: Vec2 = beacon.pos;
            self.beacon = None;
            self.blow_up(pos, Size::Huge, Burn::Fire, (120, 200, 255));
            self.fx
                .spawn_popup(pos - Vec2::Y * 60.0, "BEACON LOST".into(), (255, 90, 80));
            self.fx.add_shake(16.0);
            self.cue(Cue::Explosion);
        }
    }

    /// Hurts the beacon of an escort by `damage`, if there is one at `pos`.
    pub(crate) fn hit_beacon(&mut self, pos: Vec2, size: f32, damage: f32) -> bool {
        match &mut self.beacon {
            Some(beacon) if squares_overlap(pos, size, beacon.pos, BEACON_SIZE) => {
                beacon.health -= damage;
                true
            }
            _ => false,
        }
    }

    /// Rewards a beacon kept standing through the wave.
    fn reward_escort(&mut self) {
        let Some(beacon) = self.beacon.take() else { return };
        let bonus: u32 = BEACON_BONUS * self.multiplier();
        self.score += bonus;
        self.fx
            .spawn_popup(beacon.pos - Vec2::Y * 60.0, format!("BEACON SAFE +{bonus}"), (120, 220, 255));
        self.fx.spawn_ring(beacon.pos, 300.0, (120, 220, 255));
        for pilot in 0..self.players.len() {
            self.heal(pilot, self.players[pilot].loadout.max_health() * BEACON_REPAIR);
        }
        self.cue(Cue::Heal);
    }

    /// The map of a wave, in known space or in the sector of `voyage`.
    pub(crate) fn lay_arena(voyage: Option<&Voyage>, rng: &mut Rng) -> Arena {
        match voyage {
            Some(voyage) => {
                let Sector { shape, .. } = voyage.sector;
                Arena::shaped(shape, Outline::Full, rng)
            }
            None => Arena::random(rng),
        }
    }

    /// Another way for a boss of that `kind` to guard itself than its own.
    fn mix(&mut self, kind: EnemyKind) -> Guard {
        let rocky: bool = self
            .voyage
            .as_ref()
            .is_none_or(|v: &Voyage| v.sector.shape != Shape::Open);
        let fits = |guard: &Guard| -> bool { guard.suits(kind, rocky) };
        let guards: Vec<Guard> = Guard::ALL.into_iter().filter(fits).collect();
        guards[self.rng.index(guards.len())]
    }

    /// Puts whatever the sector is known for on the map.
    fn lay_rules(&mut self) {
        self.mine_timer = MINE_INTERVAL;
        self.storm_timer = STORM_INTERVAL * 3.0;
        self.hole = None;
        if self.ruled_by(Rule::BlackHole) {
            let roomy = |cell: &Vec2| -> bool { !self.arena.blocked(*cell, 3.0 * CELL) };
            let spots: Vec<Vec2> = self
                .arena
                .cells(false)
                .filter(|cell: &Vec2| (HOLE_AWAY.0..HOLE_AWAY.1).contains(&(*cell - center()).length()))
                .filter(roomy)
                .collect();
            if !spots.is_empty() {
                self.hole = Some(spots[self.rng.index(spots.len())]);
            }
        }
        if self.ruled_by(Rule::Mines) {
            (0..MINES).for_each(|_: usize| self.lay_mine());
        }
    }

    /// The color of everything the ship itself gives off.
    pub fn ship_color(&self, pilot: usize) -> Rgb {
        self.players[pilot].loadout.ship.stats().color
    }

    /// Whether the wave just cleared is the one that wins the game.
    pub fn victorious(&self) -> bool {
        self.voyage.is_none() && self.wave == FINAL_WAVE && self.wave_cleared()
    }

    /// Rewards the wave just cleared, bringing back every wreck first.
    pub fn finish_wave(&mut self) {
        for pilot in 0..self.players.len() {
            if self.players[pilot].absent {
                continue;
            }
            if !self.players[pilot].alive() {
                self.raise(pilot);
            }
            self.players[pilot].loadout.points += 1;
            self.heal(pilot, self.players[pilot].loadout.repair());
        }
    }

    /// Whether the wave earns cards: the one with the boss of a sector does, and
    /// one halfway there.
    pub fn earns_cards(&self) -> bool {
        self.event == WaveEvent::Boss || self.risk_wave || self.wave % BOSS_EVERY == CARD_WAVE
    }

    /// The cards to choose from after the wave just cleared. Beyond known space a
    /// boss always leaves an ascension among them.
    pub fn deal(&mut self, pilot: usize) -> Vec<Card> {
        let boss: bool = self.event == WaveEvent::Boss || self.risk_wave;
        self.hand(pilot, self.voyage.is_some() && boss)
    }

    fn hand(&mut self, pilot: usize, ascends: bool) -> Vec<Card> {
        let best: Tier = self.voyage.as_ref().map_or(Tier::Void, |v: &Voyage| v.sector.prize);
        let prize: Option<Tier> = match self.event {
            _ if self.risk_wave => Some(Tier::Void),
            WaveEvent::Boss => Some(best),
            _ => None,
        };
        let player: &mut Player = &mut self.players[pilot];
        let hand: Vec<Card> =
            deck::deal(&player.loadout, player.special, prize, &player.passed.0, ascends, &mut self.rng);
        player.passed.0 = hand.clone();
        hand
    }

    /// Plays one of them.
    pub fn play(&mut self, pilot: usize, card: Card) {
        let before: f32 = self.players[pilot].loadout.max_health();
        self.players[pilot].loadout.play(card);
        self.heal(pilot, self.players[pilot].loadout.max_health() - before);
        self.players[pilot].passed.0.retain(|c: &Card| *c != card);
        if card == Card::Repair {
            self.heal(pilot, self.players[pilot].loadout.max_health() * CARD_REPAIR);
        }
    }

    /// Spends a point on `upgrade`, and reports whether that was possible.
    pub fn take_upgrade(&mut self, pilot: usize, upgrade: Upgrade) -> bool {
        let before: f32 = self.players[pilot].loadout.max_health();
        let taken: bool = self.players[pilot].loadout.take(upgrade);
        self.heal(pilot, self.players[pilot].loadout.max_health() - before);
        taken
    }

    /// Whether every enemy of the wave is dead and the dust has settled.
    pub fn wave_cleared(&self) -> bool {
        self.clear_timer >= WAVE_CLEAR_DELAY
    }

    /// How long ago the last enemy died, ahead of [`wave_cleared`](Self::wave_cleared),
    /// or zero.
    pub fn clear_time(&self) -> f32 {
        self.clear_timer
    }

    fn wave_clearing(&self) -> bool {
        self.clear_timer > 0.0
    }

    /// Whether every ship is a wreck, which ends the run.
    pub fn all_down(&self) -> bool {
        !self.players.iter().any(Player::alive)
    }

    /// Where every ship still flying is.
    pub fn ships(&self) -> Vec<Vec2> {
        self.players
            .iter()
            .filter(|p: &&Player| p.alive())
            .map(|p: &Player| p.pos)
            .collect()
    }

    /// The ship still flying nearest to `pos`, if any is.
    pub fn nearest_ship(&self, pos: Vec2) -> Option<usize> {
        (0..self.players.len())
            .filter(|&i: &usize| self.players[i].alive())
            .min_by(|&a: &usize, &b: &usize| {
                (self.players[a].pos - pos)
                    .length_sq()
                    .total_cmp(&(self.players[b].pos - pos).length_sq())
            })
    }

    /// Any one of the ships still flying, if any is.
    fn random_ship(&mut self) -> Option<usize> {
        let flying: Vec<usize> = (0..self.players.len())
            .filter(|&i: &usize| self.players[i].alive())
            .collect();
        (!flying.is_empty()).then(|| flying[self.rng.index(flying.len())])
    }

    /// How many ships there are beyond the first.
    fn extra_ships(&self) -> f32 {
        self.players.len().saturating_sub(1) as f32
    }

    /// Whether there is an enemy at `pos`, give or take.
    pub fn enemy_at(&self, pos: Vec2) -> bool {
        self.enemies
            .iter()
            .any(|e: &Enemy| squares_overlap(e.pos, e.kind.stats().size, pos, PLAYER_SIZE))
    }

    /// The score multiplier the current combo has earned.
    pub fn multiplier(&self) -> u32 {
        (1 + self.combo / COMBO_KILLS_PER_STEP).min(COMBO_MAX)
    }

    /// How much of the time to keep the combo going is left, from 0 to 1.
    pub fn combo_left(&self) -> f32 {
        (self.combo_timer / COMBO_WINDOW).clamp(0.0, 1.0)
    }

    /// Inputs that play the game passably by themselves: circle around, closing
    /// in on and shooting the nearest enemy, or first a boss and whatever protects
    /// it, from where there is a gap in its armor, charging and boosting now and then.
    pub fn autopilot(&self, pilot: usize) -> PlayerInput {
        let urgency = |e: &Enemy| -> u32 {
            match e.kind {
                kind if kind.is_rooted() => 0,
                kind if kind.is_boss() => 1,
                _ => 2,
            }
        };
        let target: Option<Vec2> = self
            .enemies
            .iter()
            .map(|e: &Enemy| (urgency(e), e.pos - self.players[pilot].pos))
            .min_by(|a: &(u32, Vec2), b: &(u32, Vec2)| a.0.cmp(&b.0).then(a.1.length_sq().total_cmp(&b.1.length_sq())))
            .map(|(_, gap): (u32, Vec2)| gap);
        let flank: Option<Vec2> = self
            .enemies
            .iter()
            .find(|e: &&Enemy| e.armored())
            .map(|e: &Enemy| e.pos + from_angle(e.turn) * 220.0 - self.players[pilot].pos);
        let ship: Vec2 = self.players[pilot].pos;
        let chase: Vec2 = flank
            .or(target.filter(|gap: &Vec2| gap.length() > 220.0))
            .map_or(Vec2::ZERO, |gap: Vec2| {
                if self.arena.clear_path(ship, ship + gap, PLAYER_SIZE) {
                    gap.normalise()
                } else {
                    FlowField::new(&self.arena, ship + gap).direction(ship) * 1.5
                }
            });

        PlayerInput {
            direction: from_angle(self.time * 1.5) + chase * 0.9,
            aim:       target.map(|gap: Vec2| self.players[pilot].pos + gap),
            shoot:     target.is_some(),
            charge:    (self.time * 0.3).fract() < 0.25 && (self.players[pilot].charge < 1.0 || target.is_some()),
            ability:   (self.time * 0.4).fract() < 0.2,
            swap:      self.players[pilot].special.is_some() && !self.players[pilot].special_drawn,
        }
    }

    /// Lets the visual effects play out without advancing the run.
    pub fn settle(&mut self, dt: f32) {
        self.fx.ships = self
            .players
            .iter()
            .filter(|p: &&Player| p.alive())
            .map(|p: &Player| p.pos)
            .collect();
        self.fx.update(dt, &self.paces());
        for player in &mut self.players {
            player.hurt = (player.hurt - dt * 2.5).max(0.0);
        }
    }

    /// Advances the run by `dt` seconds, for a single ship.
    pub fn step(&mut self, dt: f32, input: &PlayerInput) {
        self.step_crew(dt, std::slice::from_ref(input));
    }

    /// Advances the run by `dt` seconds, each ship doing what its own of `inputs`
    /// says, or nothing if it has none.
    pub fn step_crew(&mut self, dt: f32, inputs: &[PlayerInput]) {
        self.settle(dt);
        for (pilot, input) in inputs.iter().enumerate().take(self.players.len()) {
            if input.swap && self.players[pilot].alive() {
                self.swap_weapon(pilot);
            }
        }

        if self.freeze > 0.0 {
            self.freeze -= dt;
            return;
        }

        self.time += dt;
        self.wave_time += dt;
        self.trail_timer -= dt;
        self.combo_timer -= dt;
        if self.combo_timer <= 0.0 {
            self.combo = 0;
        }

        let trail_due: bool = self.trail_timer <= 0.0;
        if trail_due {
            self.trail_timer = TRAIL_INTERVAL;
        }

        self.step_spawns(dt, trail_due);
        self.step_asteroids(dt, trail_due);
        self.step_decoys(dt);
        self.step_wings(dt);
        self.step_echoes(dt);
        self.step_devices(dt);
        self.step_late(dt);
        self.step_bends(dt);
        self.step_rules(dt);
        self.step_hazards(dt);
        self.step_pickups(dt);
        let idle: PlayerInput = PlayerInput::default();
        for pilot in 0..self.players.len() {
            if self.players[pilot].alive() {
                self.step_player(pilot, dt, inputs.get(pilot).unwrap_or(&idle), trail_due);
            } else if !self.players[pilot].absent {
                self.step_wreck(pilot, dt);
            }
        }
        self.step_maws(dt);
        let ships: Vec<Vec2> = self.ships();
        if !ships.is_empty() && !self.flow.leads_to(&ships) {
            self.flow = FlowField::toward(&self.arena, &ships);
        }
        self.step_enemies(dt, trail_due);
        self.step_moves(dt);
        self.step_event(dt);
        self.step_embers(dt);
        self.step_hurled(dt);
        self.step_satellites(dt);
        self.step_tethers(dt);
        self.separate_enemies();
        self.step_combat(dt, trail_due);
        self.step_riders(dt);
        self.step_rivets(dt);
        for pilot in std::mem::take(&mut self.caught) {
            if inputs.get(pilot).is_some_and(|i: &PlayerInput| i.shoot) && self.players[pilot].alive() {
                self.shoot(pilot);
            }
        }
        self.resolve_deaths();
        self.step_husks(dt);

        let done: bool = self.queue.is_empty()
            && self.portals.is_empty()
            && self.enemies.is_empty()
            && self.husks.is_empty()
            && self.revivals.is_empty();
        if done && !self.wave_clearing() {
            self.bullets.retain(|b: &Bullet| b.friendly);
            self.asteroids.clear();
            self.hazards.clear();
            self.reward_escort();
        }
        self.clear_timer = if done { self.clear_timer + dt } else { 0.0 };
    }

    pub(crate) fn cue(&mut self, cue: Cue) {
        if !self.cues.contains(&cue) {
            self.cues.push(cue);
        }
    }

    pub(crate) fn burst(&mut self, pos: Vec2, color: Rgb, count: usize, speed: f32, life: f32, size: f32) {
        self.fx.spawn_burst(ParticleProps {
            pos,
            color,
            count,
            speed,
            seed: self.rng.unit() * 100.0,
            life,
            size,
        });
    }

    pub(crate) fn heal(&mut self, pilot: usize, amount: f32) {
        if self.players[pilot].alive() {
            self.players[pilot].health =
                (self.players[pilot].health + amount).min(self.players[pilot].loadout.max_health());
        }
    }

    /// Damages the player, harder each wave but never too much at once, unless
    /// invulnerable, shielded or done with the wave. Reports whether it landed.
    pub(crate) fn hurt_player(&mut self, pilot: usize, damage: f32) -> bool {
        let safe: bool = self.players[pilot].invulnerable > 0.0 || self.demo || self.wave_clearing();
        if damage <= 0.0 || safe || !self.players[pilot].alive() {
            return false;
        }

        self.players[pilot].invulnerable = HURT_INVULNERABILITY;
        if self.players[pilot].aegis {
            self.players[pilot].aegis = false;
            self.players[pilot].aegis_timer = self.players[pilot].loadout.aegis_time().unwrap_or_default();
            self.fx
                .spawn_ring(self.players[pilot].pos, 70.0, self.ship_color(pilot));
            self.burst(self.players[pilot].pos, (255, 255, 255), 20, 240.0, 0.4, 6.0);
            self.cue(Cue::Blocked);
            return false;
        }

        let taken: f32 = (damage * ferocity(self.wave)).min(self.players[pilot].loadout.max_health() * WORST_HIT);
        self.players[pilot].health -= taken;
        self.players[pilot].stats.taken += taken;
        self.players[pilot].wounds.push((taken, WOUND_TIME));
        if self.players[pilot].loadout.holds(Relic::Voltaic) {
            self.zap(pilot);
        }
        self.turn_hourglass(pilot);
        if !self.players[pilot].alive()
            && self.players[pilot].failsafe
            && self.players[pilot].loadout.has(Upgrade::Failsafe)
        {
            self.players[pilot].failsafe = false;
            self.players[pilot].health = self.players[pilot].loadout.max_health() * 0.3;
            self.players[pilot].invulnerable = 1.5;
            self.fx.spawn_ring(self.players[pilot].pos, 300.0, (255, 230, 140));
            self.fx
                .spawn_popup(self.players[pilot].pos - Vec2::Y * 50.0, "FAILSAFE!".into(), (255, 230, 140));
        }
        self.players[pilot].hurt = 1.0;
        self.freeze = self.freeze.max(0.08);
        self.jolt(pilot, 12.0);
        self.burst(self.players[pilot].pos, self.ship_color(pilot), 16, 280.0, 0.5, 6.0);
        self.cue(Cue::Hurt);

        if !self.players[pilot].alive() {
            self.players[pilot].revive = 0.0;
            self.players[pilot].boosting = false;
            self.jolt(pilot, 25.0);
            self.fx
                .spawn_ring(self.players[pilot].pos, 220.0, self.ship_color(pilot));
            self.burst(self.players[pilot].pos, self.ship_color(pilot), 80, 500.0, 1.2, 10.0);
            self.burst(self.players[pilot].pos, EXHAUST_COLOR, 50, 350.0, 1.4, 10.0);
            self.cue(Cue::Explosion);
        }

        true
    }

    /// A random open cell, neither on top of a ship nor far from the action.
    /// Somewhere close all around a ship, for an ambush, or else anywhere free.
    fn ambush_spot(&mut self) -> Vec2 {
        let Some(pilot) = self.random_ship() else {
            return self.free_spot();
        };
        let ship: Vec2 = self.players[pilot].pos;
        for _ in 0..12 {
            let spot: Vec2 = ship + from_angle(self.rng.unit() * TAU) * AMBUSH_RING;
            let edge: Vec2 = crate::common::ARENA_SIZE;
            let inside: bool = (0.0..edge.x).contains(&spot.x) && (0.0..edge.y).contains(&spot.y);
            if inside && !self.arena.blocked(spot, CELL) {
                return spot;
            }
        }
        self.free_spot()
    }

    fn free_spot(&mut self) -> Vec2 {
        let ship: Vec2 = self.random_ship().map_or_else(center, |i: usize| self.players[i].pos);
        let ships: Vec<Vec2> = self.ships();
        let spots: Vec<Vec2> = self
            .arena
            .cells(false)
            .filter(|cell: &Vec2| (SPAWN_MIN_DISTANCE..SPAWN_MAX_DISTANCE).contains(&(*cell - ship).length()))
            .filter(|cell: &Vec2| ships.iter().all(|s: &Vec2| (*cell - *s).length() >= SPAWN_MIN_DISTANCE))
            .collect();
        if spots.is_empty() {
            center()
        } else {
            spots[self.rng.index(spots.len())]
        }
    }

    /// A random open cell within `reach` of `pos`, if there is one.
    fn spot_around(&mut self, pos: Vec2, reach: (f32, f32)) -> Option<Vec2> {
        let spots: Vec<Vec2> = self
            .arena
            .cells(false)
            .filter(|cell: &Vec2| (reach.0..reach.1).contains(&(*cell - pos).length()))
            .collect();
        (!spots.is_empty()).then(|| spots[self.rng.index(spots.len())])
    }

    fn step_spawns(&mut self, dt: f32, trail_due: bool) {
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0
            && self.enemies.len() + self.portals.len() < self.max_alive()
            && let Some(kind) = self.queue.pop()
        {
            self.spawn_timer = if self.event == WaveEvent::Swarm {
                SPAWN_INTERVAL / 2.0
            } else {
                SPAWN_INTERVAL
            };
            self.open_portal(kind);
            self.cue(Cue::Portal);
        }

        let paces: Paces = self.paces();
        for portal in &mut self.portals {
            portal.timer -= dt * paces.at(portal.pos);
            if trail_due {
                let angle: f32 = self.rng.unit() * TAU;
                self.fx.spawn_inflow(portal.pos, 70.0, angle, portal.kind.stats().color);
            }
        }

        while let Some(index) = self.portals.iter().position(|p: &Portal| p.timer <= 0.0) {
            let portal: Portal = self.portals.swap_remove(index);
            let color: Rgb = portal.kind.stats().color;
            self.burst(portal.pos, color, 18, 220.0, 0.4, 6.0);
            self.fx.spawn_ring(portal.pos, 60.0, color);
            self.spawn(portal.kind, portal.pos);
        }
    }

    /// How many enemies may be around at once.
    fn max_alive(&self) -> usize {
        let extra: usize = if self.ruled_by(Rule::Swarm) { SWARM_EXTRA } else { 0 };
        self.event.max_alive(self.wave) + extra
    }

    fn open_portal(&mut self, kind: EnemyKind) {
        let pos: Vec2 = match self.event {
            WaveEvent::Ambush => self.ambush_spot(),
            _ => self.free_spot(),
        };
        self.portals.push(Portal {
            pos,
            kind,
            timer: SPAWN_WARNING,
        });
    }

    fn spawn(&mut self, kind: EnemyKind, pos: Vec2) {
        let mut enemy: Enemy = Enemy::new(self.next_id, kind, pos, self.wave, &mut self.rng);
        let common: bool = !kind.is_boss() && !kind.is_rooted();
        if self.event == WaveEvent::Elite || (common && self.rng.unit() < elite_chance(self.wave)) {
            enemy.promote();
        }
        if common && self.ruled_by(Rule::Swarm) {
            enemy.sicken(SWARM_HEALTH);
        }
        enemy.hasten(FRENZY * self.mutated(Mutation::Frenzy));
        enemy.sicken(1.0 + CREW_HEALTH * self.extra_ships());
        if kind.is_boss() && self.guard.is_some() {
            enemy.guard = self.guard;
        }
        if kind.is_boss() {
            let rules: Vec<Rule> = self.rules().to_vec();
            enemy.attacks = boss::draft(kind, enemy.guard, (self.wild(), &rules), &mut self.rng);
            enemy.sicken(boss_health(self.wild(), self.wave, enemy.attacks.len()));
        }

        let pylons: usize = if kind == EnemyKind::Nemesis {
            FINAL_PYLONS
        } else {
            PYLONS
        };
        let guarded: bool = enemy.needs_pylons();
        self.next_id += 1;
        self.enemies.push(enemy);
        if guarded {
            self.raise_pylons(pylons);
        }
        let twins: usize = self
            .enemies
            .iter()
            .filter(|e: &&Enemy| e.kind == EnemyKind::Twin)
            .count();
        if kind == EnemyKind::Twin && twins == 1 {
            self.spawn(kind, pos + Vec2::X * TWIN_APART);
        }
    }

    /// Puts up the pylons that make a boss untouchable.
    fn raise_pylons(&mut self, count: usize) {
        for _ in 0..count {
            let pos: Vec2 = self.free_spot();
            self.burst(pos, EnemyKind::Pylon.stats().color, 24, 260.0, 0.6, 8.0);
            self.spawn(EnemyKind::Pylon, pos);
        }
        self.count_wards();
    }

    /// Lays eggs around a hive at `pos`, as many as it can look after.
    fn lay_eggs(&mut self, pos: Vec2, count: u32) {
        let laid: u32 = self
            .enemies
            .iter()
            .filter(|e: &&Enemy| e.kind == EnemyKind::Egg)
            .count() as u32;
        for _ in 0..count.min(MAX_EGGS.saturating_sub(laid)) {
            if let Some(spot) = self.spot_around(pos, EGG_REACH) {
                self.fx.spawn_beam(pos, spot, EnemyKind::Egg.stats().color);
                self.spawn(EnemyKind::Egg, spot);
            }
        }
    }

    /// Tells the bosses how much there is to protect them.
    fn count_wards(&mut self) {
        let wards: u32 = self
            .enemies
            .iter()
            .filter(|e: &&Enemy| e.kind.is_rooted() && !e.barrier)
            .count() as u32;
        for boss in self.enemies.iter_mut().filter(|e: &&mut Enemy| e.kind.is_boss()) {
            boss.wards = wards;
        }
    }

    fn step_asteroids(&mut self, dt: f32, trail_due: bool) {
        self.asteroid_timer -= dt;
        let fighting: bool = !self.wave_clearing();
        if self.event == WaveEvent::Asteroids && fighting && self.asteroid_timer <= 0.0 {
            self.asteroid_timer = ASTEROID_INTERVAL;
            let away: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 380.0;
            let ship: Vec2 = self.random_ship().map_or_else(center, |i: usize| self.players[i].pos);
            self.asteroids.push(Asteroid {
                pos:   ship + away,
                timer: ASTEROID_WARNING,
            });
        }

        let paces: Paces = self.paces();
        for asteroid in &mut self.asteroids {
            asteroid.timer -= dt * paces.at(asteroid.pos);
            if trail_due {
                let scatter: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed());
                let start: Vec2 = asteroid.in_flight() + Asteroid::TRAIL * 30.0 + scatter * 12.0;
                let drift: Vec2 = Asteroid::TRAIL * 90.0 + scatter * 70.0;
                self.fx.spawn_spark(start, drift, EXHAUST_COLOR, 0.7, 7.0);
            }
        }
        while let Some(index) = self.asteroids.iter().position(|m: &Asteroid| m.timer <= 0.0) {
            let asteroid: Asteroid = self.asteroids.swap_remove(index);
            self.blasts.push(Blast {
                pos:           asteroid.pos,
                radius:        BLAST_RADIUS * 0.8,
                enemy_damage:  BURSTER_ENEMY_DAMAGE,
                player_damage: ASTEROID_DAMAGE,
                color:         (190, 130, 90),
                owner:         None,
                burn:          Burn::Meteor,
                weapon:        None,
                heavy:         false,
            });
        }
    }

    /// Runs whatever the sector is known for.
    fn step_rules(&mut self, dt: f32) {
        if self.wave_clearing() {
            return;
        }
        self.step_hole(dt);
        if self.ruled_by(Rule::Mines) || !self.mines.is_empty() {
            self.step_mines(dt);
        }
        if self.ruled_by(Rule::Storm) {
            self.step_storm(dt);
        }
    }

    /// Pulls everything but bosses, what is stuck and enemies behind walls into the
    /// black hole, and grinds down whatever gets there. An enemy pulled through a wall
    /// would be pinned to it for good.
    fn step_hole(&mut self, dt: f32) {
        let Some(hole) = self.hole else { return };
        let pull = |pos: Vec2| -> Vec2 {
            let gap: Vec2 = hole - pos;
            let near: f32 = (1.0 - gap.length() / HOLE_REACH).max(0.0);
            gap.normalise() * (HOLE_PULL * near.sqrt()).min(gap.length() / dt.max(0.001))
        };
        let inside = |pos: Vec2| -> bool { (pos - hole).length() < HOLE_CORE };

        let paces: Paces = self.paces();
        for player in self.players.iter_mut().filter(|p: &&mut Player| p.alive()) {
            let drawn: Vec2 = pull(player.pos) * (dt * paces.at_big(player.pos));
            player.pos = self.arena.slide(player.pos, PLAYER_SIZE, drawn).pos;
        }
        for enemy in &mut self.enemies {
            let shielded: bool = !self.arena.clear_path(enemy.pos, hole, enemy.kind.stats().size);
            if enemy.kind.is_boss() || enemy.kind.is_rooted() || shielded {
                continue;
            }
            let close: bool = (hole - enemy.pos).length() < HOLE_GRASP;
            let drawn: Vec2 = pull(enemy.pos);
            let most: f32 = enemy.kind.stats().speed * HOLE_LEEWAY;
            let eased: f32 = if close {
                1.0
            } else {
                (most / drawn.length().max(1.0)).min(1.0)
            };
            enemy.shift(&self.arena, drawn * (eased * dt * paces.at(enemy.pos)));
            if inside(enemy.pos) {
                enemy.hurt(enemy.max_health * HOLE_GRIND * dt, hole);
            }
        }
        for bullet in &mut self.bullets {
            bullet.vel += pull(bullet.pos) * (2.0 * dt);
            bullet.destroyed |= inside(bullet.pos);
        }
        for pilot in 0..self.players.len() {
            if inside(self.players[pilot].pos) {
                self.scorch(pilot, HOLE_DAMAGE, paces.at_big(self.players[pilot].pos));
            }
        }
    }

    /// Puts a mine somewhere out of every ship's way, if there is room for it.
    fn lay_mine(&mut self) {
        let Some(ship) = self.random_ship() else { return };
        let Some(spot) = self.spot_around(self.players[ship].pos, (SPAWN_MIN_DISTANCE, f32::MAX)) else {
            return;
        };
        let clear: bool = self
            .ships()
            .iter()
            .all(|s: &Vec2| (*s - spot).length() >= SPAWN_MIN_DISTANCE);
        if clear && self.mines.iter().all(|m: &Vec2| (*m - spot).length() > 2.0 * CELL) {
            self.mines.push(spot);
        }
    }

    /// Sets off the mines something runs into, and lays others in their place.
    fn step_mines(&mut self, dt: f32) {
        self.mine_timer -= dt;
        if self.mine_timer <= 0.0 && self.ruled_by(Rule::Mines) {
            self.mine_timer = MINE_INTERVAL;
            if self.mines.len() < MINES {
                self.lay_mine();
            }
        }

        let ships: Vec<Vec2> = self.ships();
        let bullets: &mut Vec<Bullet> = &mut self.bullets;
        let touched = |mine: &mut Vec2| -> bool {
            let shot: Option<&mut Bullet> = bullets
                .iter_mut()
                .find(|b: &&mut Bullet| !b.well && squares_overlap(b.pos, b.size, *mine, MINE_SIZE));
            let hit: bool = shot.is_some();
            if let Some(bullet) = shot {
                bullet.destroyed |= bullet.pierce == 0;
            }
            hit || ships
                .iter()
                .any(|s: &Vec2| squares_overlap(*s, PLAYER_SIZE, *mine, MINE_SIZE))
        };
        let spent: Vec<Vec2> = self.mines.extract_if(.., touched).collect();
        for mine in spent {
            self.set_off(mine);
        }
    }

    fn set_off(&mut self, mine: Vec2) {
        self.blasts.push(Blast {
            pos:           mine,
            radius:        BLAST_RADIUS,
            enemy_damage:  MINE_DAMAGE.1 * toughness(self.wave),
            player_damage: MINE_DAMAGE.0,
            color:         EXHAUST_COLOR,
            owner:         None,
            burn:          Burn::Fire,
            weapon:        None,
            heavy:         false,
        });
    }

    /// Calls lightning down, half of it where the ship is headed.
    fn step_storm(&mut self, dt: f32) {
        self.storm_timer -= dt;
        if self.storm_timer > 0.0 {
            return;
        }

        self.storm_timer = STORM_INTERVAL;
        let Some(ship) = self.random_ship() else { return };
        let jitter: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 60.0;
        let away: Vec2 = from_angle(self.rng.unit() * TAU) * (150.0 + 350.0 * self.rng.unit());
        let (pos, vel): (Vec2, Vec2) = (self.players[ship].pos, self.players[ship].vel);
        for pos in [pos + vel * 0.4 + jitter, pos + away] {
            self.hazards.push(Hazard {
                pos,
                timer: STORM_WARNING,
                lead: STORM_WARNING,
                radius: STORM_RADIUS,
                damage: (STORM_DAMAGE.0, STORM_DAMAGE.1 * toughness(self.wave)),
                strike: Strike::Bolt,
            });
        }
    }

    fn step_hazards(&mut self, dt: f32) {
        let paces: Paces = self.paces();
        for hazard in &mut self.hazards {
            hazard.timer -= dt * paces.at(hazard.pos);
        }

        let due: Vec<Hazard> = self.hazards.extract_if(.., |h: &mut Hazard| h.timer <= 0.0).collect();
        for hazard in due {
            let (color, burn): (Rgb, Burn) = match hazard.strike {
                Strike::Bolt => (BOLT_COLOR, Burn::Fire),
                Strike::Exhaust => (EXHAUST_COLOR, Burn::Fire),
                Strike::Rift => (RIFT_COLOR, Burn::Rift),
            };
            match hazard.strike {
                Strike::Bolt => self.fx.spawn_strike(hazard.pos, color),
                Strike::Rift => {
                    let big: f32 = hazard.radius / RIFT_RADIUS;
                    self.fx.add_shake(6.0 * big);
                }
                Strike::Exhaust => {}
            }
            self.blasts.push(Blast {
                pos: hazard.pos,
                radius: hazard.radius,
                enemy_damage: hazard.damage.1,
                player_damage: hazard.damage.0,
                color,
                owner: None,
                burn,
                weapon: None,
                heavy: hazard.strike == Strike::Rift,
            });
        }
    }

    /// The next weapon to appear. Those the player has invested in come up more.
    fn pick_weapon(&mut self) -> WeaponType {
        let mut pool: Vec<WeaponType> = Vec::new();
        for weapon in WeaponType::PICKUPS {
            let odds: usize = if self.players.iter().any(|p: &Player| p.loadout.invested_in(weapon)) {
                3
            } else {
                1
            };
            pool.extend(std::iter::repeat_n(weapon, odds));
        }
        pool[self.rng.index(pool.len())]
    }

    /// What is odd about the next one of `weapon`. There is nothing odd about those
    /// in known space.
    fn pick_quirk(&mut self, weapon: WeaponType) -> Option<Quirk> {
        self.voyage.as_ref()?;
        let usual: Bullet = self.plain_shot(0, weapon, Vec2::ZERO, Vec2::X);
        Quirk::random(&usual, &mut self.rng)
    }

    /// How many shots the weapon carried besides the ship's own holds.
    pub fn room(&self, pilot: usize) -> f32 {
        let left: f32 = self.players[pilot]
            .quirk
            .map_or(1.0, |quirk: Quirk| quirk.share(Flaw::Ammo));
        self.players[pilot]
            .special
            .map_or(0.0, |weapon: WeaponType| self.players[pilot].loadout.ammo(weapon) * left)
    }

    fn step_pickups(&mut self, dt: f32) {
        self.weapon_timer -= dt;
        let lying: bool = self
            .pickups
            .iter()
            .any(|p: &Pickup| matches!(p.kind, PickupKind::Weapon(_)));
        let due: bool = self.weapon_timer <= 0.0;
        if due {
            self.weapon_timer = WEAPON_PICKUP_INTERVAL;
        }
        if due && !lying {
            let weapon: WeaponType = self.pick_weapon();
            let quirk: Option<Quirk> = self.pick_quirk(weapon);
            let pos: Vec2 = self.free_spot();
            self.burst(pos, weapon.color(), 20, 150.0, 0.5, 4.0);
            self.pickups.push(Pickup {
                pos,
                kind: PickupKind::Weapon(weapon),
                life: WEAPON_PICKUP_LIFE,
                quirk,
            });
        }

        let tractors: Vec<(Vec2, f32)> = self
            .players
            .iter()
            .filter(|p: &&Player| p.alive())
            .map(|p: &Player| (p.pos, p.loadout.tractor_range()))
            .collect();
        for pickup in &mut self.pickups {
            pickup.life -= dt;
            let pull: Option<Vec2> = tractors
                .iter()
                .map(|&(pos, reach): &(Vec2, f32)| (pos - pickup.pos, reach))
                .filter(|&(gap, reach): &(Vec2, f32)| gap.length() < reach)
                .map(|(gap, _): (Vec2, f32)| gap)
                .min_by(|a: &Vec2, b: &Vec2| a.length_sq().total_cmp(&b.length_sq()));
            if let Some(gap) = pull {
                pickup.pos += gap.normalise() * (360.0 * dt).min(gap.length());
            }
        }
        self.pickups.retain(|p: &Pickup| p.life > 0.0);

        for pilot in 0..self.players.len() {
            let ship: Vec2 = self.players[pilot].pos;
            let touching = |p: &Pickup| -> bool { squares_overlap(p.pos, PICKUP_SIZE, ship, PLAYER_SIZE) };
            while self.players[pilot].alive()
                && let Some(index) = self.pickups.iter().position(touching)
            {
                let pickup: Pickup = self.pickups.swap_remove(index);
                self.collect(pilot, &pickup);
            }
        }
    }

    fn collect(&mut self, pilot: usize, pickup: &Pickup) {
        let color: Rgb = pickup.color();
        match pickup.kind {
            PickupKind::Heal => {
                self.heal(pilot, HEAL_AMOUNT);
                self.fx.spawn_popup(pickup.pos, format!("+{HEAL_AMOUNT}"), color);
                self.cue(Cue::Heal);
            }
            PickupKind::Weapon(weapon) => {
                self.players[pilot].equip(weapon);
                self.players[pilot].quirk = pickup.quirk;
                self.players[pilot].ammo = self.room(pilot);
                self.players[pilot].shoot_cooldown = 0.0;
                let name: String = match pickup.quirk {
                    Some(quirk) => format!("{} {}", quirk.perk.name(), weapon.name()),
                    None => weapon.name().into(),
                };
                self.fx.spawn_popup(pickup.pos, name, color);
                self.cue(Cue::Pickup);
            }
        }

        self.burst(pickup.pos, color, 30, 350.0, 0.6, 8.0);
        self.fx.spawn_ring(pickup.pos, 60.0, color);
        if self.players[pilot].loadout.holds(Relic::ScrapShield) {
            self.players[pilot].aegis = true;
        }
        if matches!(pickup.kind, PickupKind::Weapon(_)) && self.players[pilot].loadout.holds(Relic::HairTrigger) {
            self.fire_at_once(pilot, 1.0);
        }
    }

    /// Fires the charged shot of the weapon in hand for nothing, as if charged to
    /// `charge`, leaving whatever charge the ship had as it was.
    fn fire_at_once(&mut self, pilot: usize, charge: f32) {
        let player: &mut Player = &mut self.players[pilot];
        let kept: (f32, f32, f32, bool) = (player.charge, player.charge_rest, player.ammo, player.spare_charge);
        player.charge = charge;
        player.spare_charge = false;
        self.release_charge(pilot);
        let player: &mut Player = &mut self.players[pilot];
        (player.charge, player.charge_rest, player.ammo, player.spare_charge) = kept;
    }

    /// Counts down to what a ship does over again by itself: a lamprey's pulse, and
    /// a charged shot.
    fn step_repeats(&mut self, pilot: usize, dt: f32) {
        if let Some((charge, left)) = self.players[pilot].deja {
            self.players[pilot].deja = Some((charge, left - dt));
            if left <= dt {
                self.fire_at_once(pilot, charge);
                self.players[pilot].deja = None;
            }
        }
    }

    /// Switches between the ship's own weapon and the one carried besides it.
    fn swap_weapon(&mut self, pilot: usize) {
        if self.players[pilot].special.is_some() {
            self.players[pilot].special_drawn = !self.players[pilot].special_drawn;
            self.cue(Cue::Swap);
        }
    }

    fn step_player(&mut self, pilot: usize, dt: f32, input: &PlayerInput, trail_due: bool) {
        let player: &mut Player = &mut self.players[pilot];
        player.shoot_cooldown -= dt;
        player.invulnerable = (player.invulnerable - dt).max(0.0);
        player.ambush = (player.ambush - dt).max(0.0);
        player.charge_rest = (player.charge_rest - dt).max(0.0);
        player.rush = (player.rush - dt).max(0.0);
        player.gulp = (player.gulp - dt * 4.0).max(0.0);
        player.echo = (player.echo - dt).max(0.0);
        player.warped = (player.warped - dt).max(0.0);
        player.gorged = (player.gorged - dt).max(0.0);
        player.unseen.1 = (player.unseen.1 - dt).max(0.0);
        player.scorched = (player.scorched - dt).max(0.0);
        player.wounds.retain_mut(|wound: &mut (f32, f32)| {
            wound.1 -= dt;
            wound.1 > 0.0
        });
        let resting: bool = player.rewind_rest > 0.0;
        player.rewind_rest = (player.rewind_rest - dt).max(0.0);
        if resting && player.rewind_rest == 0.0 {
            let above: Vec2 = player.pos - Vec2::Y * 40.0;
            let color: Rgb = self.ship_color(pilot);
            self.fx.spawn_popup(above, "REWIND READY".into(), color);
        }
        self.step_repeats(pilot, dt);
        let player: &mut Player = &mut self.players[pilot];

        if let Some(aim) = input.aim
            && (aim - player.pos).length_sq() > 1.0
        {
            player.facing = (aim.y - player.pos.y).atan2(aim.x - player.pos.x);
            player.sight = (aim - player.pos).length();
        }

        let dir: Vec2 = input.direction.normalise();
        self.players[pilot].thrust = dir;
        self.step_ability(pilot, dt, dir, input.ability);
        self.step_charge(pilot, dt, input.charge, trail_due);
        self.step_aegis(pilot, dt);
        self.step_drones(pilot, dt);

        let faster: f32 = match self.players[pilot].loadout.ship {
            _ if !self.players[pilot].boosting => 1.0,
            Ship::Chrono | Ship::Lamprey => 1.0,
            Ship::Bulwark => GUARD_SPEED,
            _ => BOOST_SPEED,
        };
        let rushing: f32 = if self.players[pilot].rush > 0.0 {
            RUSH_SPEED
        } else {
            1.0
        };
        let speed: f32 =
            self.players[pilot].loadout.ship.stats().speed * faster * rushing * self.players[pilot].share(Flaw::Speed);
        self.step_boost_relics(pilot, trail_due);
        self.bend_shots(pilot, dt);
        let grip: f32 = if self.ruled_by(Rule::Ice) { ICE_GRIP } else { GRIP };
        self.players[pilot].vel = self.players[pilot].vel.lerp(dir * speed, (dt * grip).min(1.0));
        if input.shoot && self.players[pilot].shoot_cooldown <= 0.0 && !self.players[pilot].charging() {
            self.shoot(pilot);
        }

        let player: &mut Player = &mut self.players[pilot];
        let slide: Slide = self.arena.slide(player.pos, PLAYER_SIZE, player.vel * dt);
        player.pos = slide.pos;
        if slide.hit_x {
            player.vel.x *= -0.3;
        }
        if slide.hit_y {
            player.vel.y *= -0.3;
        }

        if trail_due && dir != Vec2::ZERO {
            self.exhaust(pilot, dir);
        }
    }

    /// Has a boosting vanguard leave fire behind, and wipe out the shots it flies
    /// through, if relics say so.
    fn step_boost_relics(&mut self, pilot: usize, trail_due: bool) {
        let player: &Player = &self.players[pilot];
        if !player.boosting || player.loadout.ship != Ship::Vanguard {
            return;
        }
        let pos: Vec2 = player.pos;
        if trail_due && player.loadout.holds(Relic::CometTrail) {
            self.embers.push((pos, EMBER_LIFE, pilot));
        }
        if player.loadout.holds(Relic::Slipstream) {
            let wiped: Vec<Bullet> = self
                .bullets
                .extract_if(.., |b: &mut Bullet| {
                    !b.friendly && !b.charged && (b.pos - pos).length() < SLIPSTREAM_REACH
                })
                .collect();
            for bullet in wiped {
                self.fx
                    .spawn_spark(bullet.pos, bullet.vel * -0.3, self.ship_color(pilot), 0.3, 5.0);
            }
        }
    }

    /// Turns the enemy shots around a ship a little away from it, or into its
    /// shield, if relics say so.
    fn bend_shots(&mut self, pilot: usize, dt: f32) {
        let player: &Player = &self.players[pilot];
        let draws: bool = player.boosting && player.loadout.holds(Relic::LightningRod);
        let (reach, turn): (f32, f32) = match draws {
            true => (ROD_REACH, ROD_TURN),
            false if player.loadout.holds(Relic::Lodestone) => (LODESTONE_REACH, -LODESTONE_TURN),
            false => return,
        };
        let pos: Vec2 = player.pos;
        for bullet in self.bullets.iter_mut().filter(|b: &&mut Bullet| !b.friendly) {
            let gap: Vec2 = pos - bullet.pos;
            let ahead: f32 = bullet.vel.x * gap.x + bullet.vel.y * gap.y;
            if gap.length() > reach || (ahead <= 0.0 && !draws) {
                continue;
            }
            let across: f32 = bullet.vel.x * gap.y - bullet.vel.y * gap.x;
            let side: f32 = if across < 0.0 { -1.0 } else { 1.0 };
            let most: f32 = if draws { across.abs().atan2(ahead) } else { PI };
            let angle: f32 = bullet.vel.y.atan2(bullet.vel.x) + side * (turn * dt).min(most);
            bullet.vel = from_angle(angle) * bullet.vel.length();
        }
    }

    /// Flies the copies of ships beside them until they fade, but for those of a
    /// chrono, which stay where it left them, aiming at what it does.
    fn step_wings(&mut self, dt: f32) {
        for wing in &mut self.wings {
            let leader: &Player = &self.players[wing.owner];
            let dir: Vec2 = from_angle(leader.facing);
            if leader.loadout.ship == Ship::Chrono {
                let aim: Vec2 = leader.pos + dir * leader.sight.max(COPY_SIGHT);
                wing.facing = (aim.y - wing.pos.y).atan2(aim.x - wing.pos.x);
                wing.timer = if leader.alive() { wing.timer - dt } else { 0.0 };
                continue;
            }
            let place: Vec2 = leader.pos + Vec2::new(-dir.y, dir.x) * WING_SIDE - dir * 18.0;
            wing.pos = wing.pos.lerp(place, (dt * 9.0).min(1.0));
            wing.facing = leader.facing;
            wing.timer = if leader.alive() { wing.timer - dt } else { 0.0 };
        }
        self.wings.retain(|w: &Decoy| w.timer > 0.0);
    }

    /// Where the rock circling a ship is, if it has one.
    pub fn satellite(&self, pilot: usize) -> Option<Vec2> {
        let player: &Player = &self.players[pilot];
        let circled: bool = player.alive() && player.loadout.holds(Relic::Satellite);
        circled.then(|| player.pos + from_angle(self.time * SATELLITE_SPIN) * SATELLITE_ORBIT)
    }

    /// Hurts and shoves aside whatever the rocks circling ships touch.
    fn step_satellites(&mut self, dt: f32) {
        for pilot in 0..self.players.len() {
            let Some(rock) = self.satellite(pilot) else { continue };
            let damage: f32 = SATELLITE_DAMAGE * self.damage_multiplier(pilot) * dt;
            let mut dealt: f32 = 0.0;
            for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.illusion) {
                let gap: Vec2 = enemy.pos - rock;
                if gap.length() > SATELLITE_SIZE + enemy.kind.stats().size / 2.0 {
                    continue;
                }
                let before: f32 = enemy.health.max(0.0);
                if enemy.hurt(damage, rock) {
                    enemy.flash = 0.05;
                    enemy.slayer = pilot;
                    dealt += before - enemy.health.max(0.0);
                }
                if !enemy.kind.is_boss() {
                    enemy.vel += gap.normalise() * (SATELLITE_PUSH * dt);
                }
            }
            self.credit(pilot, None, dealt);
        }
    }

    /// Stops every enemy but bosses for a ship low on hull, once a wave.
    fn turn_hourglass(&mut self, pilot: usize) {
        let player: &mut Player = &mut self.players[pilot];
        let low: bool = player.alive() && player.health < player.loadout.max_health() * HOURGLASS_HULL;
        if !low || !player.hourglass || !player.loadout.holds(Relic::Hourglass) {
            return;
        }
        player.hourglass = false;
        let pos: Vec2 = player.pos;
        for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.kind.is_boss()) {
            enemy.stun = enemy.stun.max(HOURGLASS_TIME);
        }
        self.fx.spawn_wave(pos, HOURGLASS_WAVE, 0.7, HOURGLASS_COLOR);
        self.fx
            .spawn_popup(pos - Vec2::Y * 50.0, "HOURGLASS!".into(), HOURGLASS_COLOR);
    }

    /// Burns whatever stands in fire left by a boost, and the fire out.
    fn step_embers(&mut self, dt: f32) {
        for ember in &mut self.embers {
            ember.1 -= dt;
        }
        self.embers.retain(|e: &(Vec2, f32, usize)| e.1 > 0.0);
        let mut burnt: Vec<(usize, f32)> = Vec::new();
        for &(pos, _, owner) in &self.embers {
            let damage: f32 = EMBER_DAMAGE * self.might(owner) * dt;
            for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.illusion) {
                if (enemy.pos - pos).length() < EMBER_REACH + enemy.kind.stats().size / 2.0 {
                    let before: f32 = enemy.health.max(0.0);
                    if enemy.hurt(damage, pos) {
                        enemy.slayer = owner;
                        enemy.burn = enemy.burn.max(0.5);
                        burnt.push((owner, before - enemy.health.max(0.0)));
                    }
                }
            }
        }
        for (owner, dealt) in burnt {
            self.credit(owner, None, dealt);
        }
    }

    /// Hurts whatever comes between two allies bound by a tether.
    fn step_tethers(&mut self, dt: f32) {
        let mut bound: Vec<(usize, Vec2, Vec2)> = Vec::new();
        for (a, b) in self.tethers() {
            let holder: usize = if self.players[a].loadout.holds(Relic::TetherLink) {
                a
            } else {
                b
            };
            bound.push((holder, self.players[a].pos, self.players[b].pos));
        }
        let mut hurt: Vec<(usize, f32)> = Vec::new();
        for (holder, from, to) in bound {
            let damage: f32 = TETHER_DAMAGE * self.might(holder) * dt;
            for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.illusion) {
                let reach: f32 = TETHER_WIDTH + enemy.kind.stats().size / 2.0;
                if distance_to_segment(enemy.pos, from, to) < reach {
                    let before: f32 = enemy.health.max(0.0);
                    if enemy.hurt(damage, from) {
                        enemy.slayer = holder;
                        hurt.push((holder, before - enemy.health.max(0.0)));
                    }
                }
            }
        }
        for (holder, dealt) in hurt {
            self.credit(holder, None, dealt);
        }
    }

    /// The pairs of ships bound by a tether: close enough, and one of them
    /// holding it.
    pub fn tethers(&self) -> Vec<(usize, usize)> {
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for a in 0..self.players.len() {
            for b in (a + 1)..self.players.len() {
                let (pa, pb): (&Player, &Player) = (&self.players[a], &self.players[b]);
                let holds: bool = pa.loadout.holds(Relic::TetherLink) || pb.loadout.holds(Relic::TetherLink);
                if holds && pa.alive() && pb.alive() && (pa.pos - pb.pos).length() < TETHER_RANGE {
                    pairs.push((a, b));
                }
            }
        }
        pairs
    }

    /// Lets a wreck come back once an ally has stayed by it for long enough.
    fn step_wreck(&mut self, pilot: usize, dt: f32) {
        let pos: Vec2 = self.players[pilot].pos;
        let tended: bool = (0..self.players.len()).any(|i: usize| {
            i != pilot && self.players[i].alive() && (self.players[i].pos - pos).length() < REVIVE_RADIUS
        });
        let wreck: &mut Player = &mut self.players[pilot];
        wreck.vel = Vec2::ZERO;
        wreck.revive = if tended {
            wreck.revive + dt
        } else {
            (wreck.revive - dt).max(0.0)
        };
        if wreck.revive >= REVIVE_TIME {
            self.raise(pilot);
        }
    }

    /// Leaves on a crew member's own copy of the run the trails that the host
    /// does not send, from what there is to see: engine flames, charging shots,
    /// the wakes of bullets, singularities, portals, falling asteroids, and burning,
    /// poisoned or charging enemies. Charged shots' rings do come from the host.
    pub(crate) fn shed_trails(&mut self, dt: f32) {
        for well in self.bullets.iter().filter(|b: &&Bullet| b.well) {
            let sparks: usize = (crate::combat::WELL_SPARKS * dt + self.rng.unit()) as usize;
            for _ in 0..sparks {
                let angle: f32 = self.rng.unit() * TAU;
                self.fx.spawn_inflow(well.pos, 120.0, angle, well.color());
            }
        }

        self.trail_timer -= dt;
        if self.trail_timer > 0.0 {
            return;
        }
        self.trail_timer = TRAIL_INTERVAL;

        for pilot in 0..self.players.len() {
            let player: &Player = &self.players[pilot];
            if !player.alive() {
                continue;
            }
            let (thrust, charging): (Vec2, bool) = (player.thrust, player.charging());
            let (pos, color): (Vec2, Rgb) = (player.pos, player.weapon().color());
            if thrust != Vec2::ZERO {
                self.exhaust(pilot, thrust);
            }
            if charging {
                let angle: f32 = self.rng.unit() * TAU;
                self.fx.spawn_inflow(pos, 60.0, angle, color);
            }
        }

        for bullet in self.bullets.iter().filter(|b: &&Bullet| !b.well) {
            let side: f32 = self.rng.signed();
            let drift: Vec2 = Vec2::new(side, self.rng.signed()) * 25.0;
            if bullet.charged {
                let dir: Vec2 = bullet.vel.normalise();
                let stern: Vec2 = bullet.pos - dir * (bullet.size * 0.8);
                let thrown: Vec2 = Vec2::new(-dir.y, dir.x) * (side * 200.0) - dir * 60.0;
                self.fx.spawn_spark(stern, thrown, bullet.color(), 0.45, 6.0);
            } else {
                self.fx
                    .spawn_spark(bullet.pos, drift, bullet.color(), 0.25, bullet.spark_size());
            }
        }

        for portal in &self.portals {
            let angle: f32 = self.rng.unit() * TAU;
            self.fx.spawn_inflow(portal.pos, 70.0, angle, portal.kind.stats().color);
        }
        for asteroid in &self.asteroids {
            let scatter: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed());
            let start: Vec2 = asteroid.in_flight() + Asteroid::TRAIL * 30.0 + scatter * 12.0;
            let drift: Vec2 = Asteroid::TRAIL * 90.0 + scatter * 70.0;
            self.fx.spawn_spark(start, drift, EXHAUST_COLOR, 0.7, 7.0);
        }
        for enemy in &self.enemies {
            if enemy.venom_time > 0.0 && enemy.venom > 0.0 {
                let drift: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 50.0;
                self.fx.spawn_spark(enemy.pos, drift, VENOM_COLOR, 0.4, 6.0);
            }
            if enemy.burn > 0.0 || matches!(enemy.mode, Mode::Rush(_)) {
                let drift: Vec2 = Vec2::new(self.rng.signed() * 40.0, -60.0);
                self.fx.spawn_spark(enemy.pos, drift, EXHAUST_COLOR, 0.4, 8.0);
            }
        }
    }

    /// Shakes the screen of the pilot of `pilot`'s ship alone, by `amount`.
    pub(crate) fn jolt(&mut self, pilot: usize, amount: f32) {
        let player: &mut Player = &mut self.players[pilot];
        player.jolt = player.jolt.max(amount);
    }

    /// Brings a wreck back with a share of its hull, untouchable for a moment.
    fn raise(&mut self, pilot: usize) {
        let pos: Vec2 = self.players[pilot].pos;
        for i in 0..self.players.len() {
            let near: bool = (self.players[i].pos - pos).length() < REVIVE_RADIUS;
            if i != pilot && near && self.players[i].alive() {
                self.players[i].stats.rescued.push(pilot as u8);
            }
        }
        let player: &mut Player = &mut self.players[pilot];
        player.health = player.loadout.max_health() * REVIVE_HEALTH;
        player.invulnerable = REVIVE_GRACE;
        player.revive = 0.0;
        let (pos, color): (Vec2, Rgb) = (player.pos, self.ship_color(pilot));
        self.fx.spawn_ring(pos, 160.0, color);
        self.burst(pos, color, 40, 300.0, 0.6, 8.0);
        self.cue(Cue::Heal);
    }

    /// How far along a wreck is to being brought back, from 0 to 1.
    pub fn revival(&self, pilot: usize) -> f32 {
        (self.players[pilot].revive / REVIVE_TIME).clamp(0.0, 1.0)
    }

    /// Leaves engine flames behind the ship, and after-images while boosting.
    fn exhaust(&mut self, pilot: usize, dir: Vec2) {
        let player: &Player = &self.players[pilot];
        let jitter: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 50.0;
        let dashing: bool = player.boosting && !matches!(player.loadout.ship, Ship::Chrono | Ship::Lamprey);
        let (color, speed): (Rgb, f32) = if dashing {
            (self.players[pilot].loadout.ship.stats().color, 320.0)
        } else {
            (EXHAUST_COLOR, 160.0)
        };
        self.fx
            .spawn_spark(player.pos - dir * 18.0, -dir * speed + jitter, color, 0.3, 7.0);

        if dashing {
            self.fx.spawn_afterimage(player.pos, player.facing);
        }
    }

    /// Runs whatever the space bar does on this ship. They all draw on the same
    /// energy, which comes back a moment after.
    fn step_ability(&mut self, pilot: usize, dt: f32, dir: Vec2, held: bool) {
        let pressed: bool = held && !self.players[pilot].ability_held;
        self.players[pilot].ability_held = held;

        match self.players[pilot].loadout.ship {
            Ship::Vanguard => {
                self.hold_ability(pilot, dt, held && (dir != Vec2::ZERO || self.players[pilot].riding), dir)
            }
            Ship::Bulwark => {
                self.hold_ability(pilot, dt, held, dir);
                if self.players[pilot].boosting {
                    self.guard(pilot, dt);
                }
            }
            Ship::Phantom => {
                let free: bool = self.players[pilot].echo > 0.0;
                if pressed && (free || self.players[pilot].energy >= self.players[pilot].loadout.warp_cost()) {
                    self.warp(pilot, dir);
                }
            }
            Ship::Chrono | Ship::Lamprey => self.hold_ability(pilot, dt, held, dir),
            Ship::Sentinel | Ship::Engineer if pressed => self.invoke(pilot),
            Ship::Sentinel | Ship::Engineer => {}
        }

        if self
            .devices
            .iter()
            .any(|d: &Device| d.kind == DeviceKind::Dome && d.owner == pilot)
        {
            self.players[pilot].energy_delay = BOOST_DELAY;
        }
        self.players[pilot].energy_delay -= dt;
        if self.players[pilot].energy_delay <= 0.0 {
            self.players[pilot].energy =
                (self.players[pilot].energy + self.players[pilot].loadout.energy_regen() * dt).min(1.0);
        }
    }

    /// Spends energy for as long as an ability is held down.
    fn hold_ability(&mut self, pilot: usize, dt: f32, wanted: bool, dir: Vec2) {
        if wanted && !self.players[pilot].boosting && self.players[pilot].energy >= BOOST_MINIMUM {
            self.players[pilot].boosting = true;
            match self.players[pilot].loadout.ship {
                Ship::Vanguard => self.start_boost(pilot, dir),
                Ship::Chrono => self.open_field(pilot),
                Ship::Lamprey => self.open_maw(pilot),
                _ => {
                    self.fx
                        .spawn_ring(self.players[pilot].pos, GUARD_RADIUS * 1.5, self.ship_color(pilot));
                    self.cue(Cue::Guard);
                }
            }
        }

        let player: &mut Player = &mut self.players[pilot];
        let before: bool = player.boosting;
        player.boosting &= wanted && player.energy > 0.0;
        let ended: bool = before && !player.boosting;
        if player.boosting {
            player.energy = (player.energy - player.loadout.energy_drain() * dt).max(0.0);
            player.energy_delay = BOOST_DELAY;
        }
        if player.boosting && player.loadout.has(Upgrade::HotCore) {
            self.warm_charge(pilot, dt);
        }
        if ended {
            self.end_ability(pilot);
        }
    }

    /// Charges the shot of a ship boosting with a hot core, as holding the
    /// trigger would.
    fn warm_charge(&mut self, pilot: usize, dt: f32) {
        let player: &mut Player = &mut self.players[pilot];
        if player.charge >= 1.0 || player.charge_rest > 0.0 {
            return;
        }
        let gain: f32 = dt / player.loadout.charge_time();
        player.charge += gain;
        player.charge_kept += gain;
        if player.charge >= 1.0 {
            player.charge_spent = true;
            self.fill_charge(pilot);
        }
    }

    /// What a ship learnt to do as its boost ends or its shield drops.
    fn end_ability(&mut self, pilot: usize) {
        let (pos, color): (Vec2, Rgb) = (self.players[pilot].pos, self.ship_color(pilot));
        if self.players[pilot].loadout.has(Upgrade::Broadside) {
            let weapon: WeaponType = self.players[pilot].weapon();
            self.volley_round(pilot, (weapon, BROADSIDE_SHOTS), BROADSIDE_SHARE);
            self.fx.spawn_ring(pos, 90.0, color);
        }
        if self.players[pilot].loadout.has(Upgrade::Repulsor) {
            for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.kind.is_boss()) {
                let gap: Vec2 = enemy.pos - pos;
                if gap.length() < REPULSOR_REACH {
                    enemy.vel += gap.normalise() * REPULSOR_PUSH;
                }
            }
            self.fx.spawn_wave(pos, REPULSOR_REACH, 0.45, color);
            self.jolt(pilot, 6.0);
        }
    }

    /// Fires `count` shots of `weapon` all round a ship, each doing `share` of its
    /// usual damage.
    fn volley_round(&mut self, pilot: usize, (weapon, count): (WeaponType, usize), share: f32) {
        let pos: Vec2 = self.players[pilot].pos;
        for i in 0..count {
            let dir: Vec2 = from_angle(self.players[pilot].facing + TAU * i as f32 / count as f32);
            let mut shot: Bullet = self.plain_shot(pilot, weapon, pos + dir * PLAYER_SIZE, dir);
            shot.damage *= share;
            self.bullets.push(shot);
        }
    }

    /// Has whatever was rammed and sent flying hit what it flies into, once.
    fn step_hurled(&mut self, dt: f32) {
        if self.hurled.is_empty() {
            return;
        }
        let might: Vec<f32> = (0..self.players.len())
            .map(|pilot: usize| HURL_DAMAGE * self.damage_multiplier(pilot))
            .collect();
        let mut landed: Vec<(usize, f32)> = Vec::new();
        for (id, left, pilot) in &mut self.hurled {
            *left -= dt;
            let Some(flying) = self.enemies.iter().find(|e: &&Enemy| e.id == *id) else {
                *left = 0.0;
                continue;
            };
            let (pos, size): (Vec2, f32) = (flying.pos, flying.kind.stats().size);
            for other in self
                .enemies
                .iter_mut()
                .filter(|e: &&mut Enemy| e.id != *id && !e.illusion)
            {
                let gap: Vec2 = other.pos - pos;
                if gap.length() > (size + other.kind.stats().size) / 2.0 + HURL_REACH || *left <= 0.0 {
                    continue;
                }
                let before: f32 = other.health.max(0.0);
                if other.hurt(might[*pilot], pos) {
                    other.flash = 0.1;
                    other.slayer = *pilot;
                    other.vel += gap.normalise() * 300.0;
                    landed.push((*pilot, before - other.health.max(0.0)));
                    self.fx.spawn_ring(other.pos, 50.0, (255, 220, 160));
                    *left = 0.0;
                }
            }
        }
        self.hurled.retain(|h: &(u32, f32, usize)| h.1 > 0.0);
        for (pilot, dealt) in landed {
            self.credit(pilot, None, dealt);
        }
    }

    /// The comet of the ship `pilot` closest to it and within `reach`, not one of
    /// the smaller ones it let go of: where it is, how fast it goes, and how long
    /// ago it was fired.
    fn own_comet(&self, pilot: usize, reach: f32) -> Option<(Vec2, Vec2, f32)> {
        let pos: Vec2 = self.players[pilot].pos;
        let own = |b: &&Bullet| -> bool {
            b.friendly && b.owner == pilot && b.charged && b.weapon == WeaponType::Pulse && !b.destroyed
        };
        let biggest: f32 = self
            .bullets
            .iter()
            .filter(own)
            .map(|b: &Bullet| b.size)
            .fold(0.0, f32::max);
        self.bullets
            .iter()
            .filter(own)
            .filter(|b: &&Bullet| b.size > biggest * 0.9 && (b.pos - pos).length() < reach)
            .min_by(|a: &&Bullet, b: &&Bullet| (a.pos - pos).length_sq().total_cmp(&(b.pos - pos).length_sq()))
            .map(|b: &Bullet| (b.pos, b.vel, b.max_life - b.life))
    }

    /// Has a ship that just started boosting jump on the back of the comet it just
    /// fired, if it did and can.
    fn mount_comet(&mut self, pilot: usize) {
        let fresh = |comet: &(Vec2, Vec2, f32)| -> bool { comet.2 < RIDE_WINDOW };
        if !self.players[pilot].loadout.has(Upgrade::CometRider) {
            return;
        }
        let Some((at, _, _)) = self.own_comet(pilot, RIDE_REACH).filter(fresh) else {
            return;
        };
        self.players[pilot].riding = true;
        let (pos, color): (Vec2, Rgb) = (self.players[pilot].pos, WeaponType::Pulse.color());
        self.fx.spawn_warp(pos, at, self.players[pilot].facing);
        self.fx.spawn_ring(at, 70.0, color);
        self.fx.spawn_popup(at - Vec2::Y * 50.0, "RIDE IT!".into(), color);
        self.jolt(pilot, 6.0);
    }

    /// Carries every ship riding a comet along with it, untouchable, until it
    /// bursts or the ship lets go, which throws it on ahead.
    fn step_riders(&mut self, dt: f32) {
        for pilot in 0..self.players.len() {
            if !self.players[pilot].riding {
                continue;
            }
            let held: bool = self.players[pilot].boosting && self.players[pilot].alive();
            let comet: Option<(Vec2, Vec2, f32)> = self.own_comet(pilot, RIDE_REACH).filter(|_| held);
            let Some((at, vel, _)) = comet else {
                let player: &mut Player = &mut self.players[pilot];
                player.riding = false;
                player.invulnerable = player.invulnerable.max(RIDE_GRACE);
                let pos: Vec2 = player.pos;
                self.fx.spawn_ring(pos, 80.0, WeaponType::Pulse.color());
                self.burst(pos, WeaponType::Pulse.color(), 18, 300.0, 0.4, 6.0);
                continue;
            };
            let player: &mut Player = &mut self.players[pilot];
            let gap: Vec2 = at - player.pos;
            let step: Vec2 = gap.normalise() * gap.length().min(RIDE_CATCH * dt);
            player.pos = self.arena.slide(player.pos, PLAYER_SIZE, step).pos;
            player.vel = vel * RIDE_KEPT;
            player.invulnerable = player.invulnerable.max(2.0 * dt);
            let (pos, back): (Vec2, Vec2) = (player.pos, vel.normalise() * -1.0);
            let side: Vec2 = Vec2::new(-back.y, back.x) * (self.rng.signed() * 18.0);
            self.fx
                .spawn_spark(pos + side, back * 260.0, WeaponType::Pulse.color(), 0.3, 5.0);
        }
    }

    fn start_boost(&mut self, pilot: usize, dir: Vec2) {
        let player: &mut Player = &mut self.players[pilot];
        let dodges: bool = player.energy >= DODGE_MINIMUM;
        if dodges {
            player.invulnerable = player.invulnerable.max(DODGE_TIME);
        }
        player.energy -= BOOST_START;
        player.vel += dir * BOOST_KICK;

        let color: Rgb = self.ship_color(pilot);
        self.jolt(pilot, 4.0);
        self.burst(self.players[pilot].pos, color, 15, 250.0, 0.4, 6.0);
        self.cue(Cue::Boost);

        if self.players[pilot].loadout.holds(Relic::Wingman) {
            self.wings.retain(|w: &Decoy| w.owner != pilot);
            self.wings.push(Decoy {
                pos:    self.players[pilot].pos,
                facing: self.players[pilot].facing,
                timer:  WING_TIME,
                owner:  pilot,
            });
        }

        self.mount_comet(pilot);

        let nova: u32 = self.players[pilot].loadout.rank(Upgrade::Nova);
        if nova > 0 && dodges {
            self.blasts.push(Blast {
                pos: self.players[pilot].pos,
                radius: BLAST_RADIUS,
                enemy_damage: NOVA_DAMAGE * nova as f32 * self.might(pilot),
                player_damage: 0.0,
                color,
                owner: Some(pilot),
                burn: Burn::Fire,
                weapon: None,
                heavy: false,
            });
        }
    }

    /// Rams whatever the shield touches and takes bullets out of the air,
    /// sending them back where they came from if it can.
    fn guard(&mut self, pilot: usize, dt: f32) {
        let pos: Vec2 = self.players[pilot].pos;
        let damage: f32 = RAM_DAMAGE
            * (self.damage_multiplier(pilot) + self.players[pilot].loadout.ram_bonus() * self.might(pilot))
            * dt;
        let mut rammed: f32 = 0.0;
        let shocks: bool = self.players[pilot].loadout.holds(Relic::Shockplate);
        let hurls: bool = self.players[pilot].loadout.has(Upgrade::WreckingBall);
        let cover: f32 = if self.players[pilot].loadout.holds(Relic::Bastion) {
            GUARD_RADIUS * BASTION_REACH
        } else {
            GUARD_RADIUS
        };
        for enemy in &mut self.enemies {
            let gap: Vec2 = enemy.pos - pos;
            if gap.length() < GUARD_RADIUS + enemy.kind.stats().size / 2.0 {
                let before: f32 = enemy.health.max(0.0);
                if enemy.hurt(damage, pos) {
                    enemy.flash = 0.05;
                    enemy.slayer = pilot;
                    if shocks {
                        enemy.freeze();
                    }
                    rammed += before - enemy.health.max(0.0);
                }
                if !enemy.kind.is_boss() {
                    enemy.vel += gap.normalise() * (2600.0 * dt);
                    if hurls && enemy.stun <= 0.0 && !self.hurled.iter().any(|h: &(u32, f32, usize)| h.0 == enemy.id) {
                        enemy.vel += gap.normalise() * HURL_PUSH;
                        self.hurled.push((enemy.id, HURL_TIME, pilot));
                    }
                }
            }
        }
        self.credit(pilot, None, rammed);

        let reflects: bool = self.players[pilot].loadout.has(Upgrade::Mirror);
        let color: Rgb = self.ship_color(pilot);
        let mut caught: Vec<Vec2> = Vec::new();
        let mut held: f32 = 0.0;
        for bullet in self.bullets.iter_mut().filter(|b: &&mut Bullet| !b.friendly) {
            if (bullet.pos - pos).length() > cover {
                continue;
            }

            caught.push(bullet.pos);
            held += bullet.damage;
            if reflects {
                bullet.friendly = true;
                bullet.owner = pilot;
                bullet.vel = (bullet.pos - pos).normalise() * bullet.vel.length() * 1.3;
                bullet.damage *= 3.0;
                bullet.tint = Some(color);
            } else {
                bullet.destroyed = true;
            }
        }
        let player: &mut Player = &mut self.players[pilot];
        if player.loadout.has(Upgrade::Grudge) {
            player.grudge = (player.grudge + held / GRUDGE_FULL).min(1.0);
        }
        if player.loadout.has(Upgrade::Absorber) {
            player.energy = (player.energy + ABSORBED * caught.len() as f32).min(1.0);
        }
        let soaks: bool = self.players[pilot].loadout.has(Upgrade::Grudge);
        for spot in caught {
            if soaks {
                self.fx.spawn_wisp(spot, pos, (255, 90, 60));
            }
            self.burst(spot, color, 6, 160.0, 0.3, 5.0);
            self.cue(Cue::Blocked);
        }
    }

    /// Warps along `dir`, or ahead if there is none, to the farthest spot
    /// that is not inside a rock.
    fn warp(&mut self, pilot: usize, dir: Vec2) {
        let from: Vec2 = self.players[pilot].pos;
        let dir: Vec2 = if dir == Vec2::ZERO {
            from_angle(self.players[pilot].facing)
        } else {
            dir
        };
        let landing: Option<Vec2> = (1..=20)
            .rev()
            .map(|i: i32| from + dir * (WARP_DISTANCE * i as f32 / 20.0))
            .find(|spot: &Vec2| !self.arena.blocked(*spot, PLAYER_SIZE));
        let Some(to) = landing else { return };

        let color: Rgb = self.ship_color(pilot);
        let untouchable: f32 = if self.players[pilot].loadout.has(Upgrade::PhaseShift) {
            PHASE_SHIFT_TIME
        } else {
            WARP_TIME
        };
        self.fx.spawn_warp(from, to, self.players[pilot].facing);
        for spot in [from, to] {
            self.fx.spawn_ring(spot, 60.0, color);
            self.burst(spot, color, 16, 240.0, 0.4, 6.0);
        }

        let decoy: u32 = self.players[pilot].loadout.rank(Upgrade::Decoy);
        if decoy > 0 {
            self.decoys.push(Decoy {
                pos:    from,
                facing: self.players[pilot].facing,
                timer:  DECOY_FUSE,
                owner:  pilot,
            });
        }

        if self.players[pilot].loadout.holds(Relic::Rift) {
            self.tear(pilot, from, to);
        }
        if self.players[pilot].loadout.holds(Relic::Undertow) {
            for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.kind.is_boss()) {
                if (enemy.pos - from).length() < UNDERTOW_REACH {
                    enemy.vel += (to - from) * UNDERTOW_PULL;
                    self.fx.spawn_wisp(enemy.pos, to, color);
                }
            }
        }
        let player: &mut Player = &mut self.players[pilot];
        player.pos = to;
        if player.echo > 0.0 {
            player.echo = 0.0;
        } else {
            player.energy -= player.loadout.warp_cost();
            if player.loadout.holds(Relic::Echo) {
                player.echo = ECHO_WINDOW;
            }
        }
        player.energy_delay = BOOST_DELAY;
        player.invulnerable = player.invulnerable.max(untouchable);
        player.warped = HARVEST_WINDOW;
        if player.loadout.has(Upgrade::Blackout) {
            player.unseen = (from, UNSEEN_TIME);
        }
        if player.loadout.has(Upgrade::ColdJump) {
            player.charge_rest = 0.0;
        }
        if player.loadout.has(Upgrade::Ambush) {
            player.ambush = AMBUSH_TIME;
        }
        if player.loadout.has(Upgrade::NeedleStorm) {
            self.volley_round(pilot, (WeaponType::Needle, STORM_NEEDLES), 1.0);
        }
        self.cue(Cue::Warp);
    }

    /// Sends lightning from a ship just hit into the nearest enemy.
    fn zap(&mut self, pilot: usize) {
        let from: Vec2 = self.players[pilot].pos;
        let nearest: Option<usize> = (0..self.enemies.len())
            .filter(|&i: &usize| !self.enemies[i].illusion && (self.enemies[i].pos - from).length() < VOLTAIC_REACH)
            .min_by(|&a: &usize, &b: &usize| {
                let gap = |i: usize| -> f32 { (self.enemies[i].pos - from).length_sq() };
                gap(a).total_cmp(&gap(b))
            });
        let Some(index) = nearest else { return };
        let damage: f32 = VOLTAIC_DAMAGE * self.damage_multiplier(pilot);
        let enemy: &mut Enemy = &mut self.enemies[index];
        let before: f32 = enemy.health.max(0.0);
        if enemy.hurt(damage, from) {
            enemy.flash = 0.08;
            enemy.slayer = pilot;
        }
        let (to, dealt): (Vec2, f32) = (self.enemies[index].pos, before - self.enemies[index].health.max(0.0));
        self.credit(pilot, None, dealt);
        self.fx.spawn_beam(from, to, (190, 220, 255));
        self.cue(Cue::Hit);
    }

    /// Hurts whatever lies on the way a phantom warped along.
    fn tear(&mut self, pilot: usize, from: Vec2, to: Vec2) {
        let damage: f32 = RIFT_HURT * self.damage_multiplier(pilot);
        let mut dealt: f32 = 0.0;
        for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.illusion) {
            let reach: f32 = RIFT_WIDTH + enemy.kind.stats().size / 2.0;
            if distance_to_segment(enemy.pos, from, to) < reach {
                let before: f32 = enemy.health.max(0.0);
                if enemy.hurt(damage, from) {
                    enemy.flash = 0.08;
                    enemy.slayer = pilot;
                    dealt += before - enemy.health.max(0.0);
                }
            }
        }
        self.credit(pilot, None, dealt);
        self.fx.spawn_beam(from, to, self.ship_color(pilot));
    }

    fn step_decoys(&mut self, dt: f32) {
        for decoy in &mut self.decoys {
            decoy.timer -= dt;
        }
        while let Some(index) = self.decoys.iter().position(|e: &Decoy| e.timer <= 0.0) {
            let decoy: Decoy = self.decoys.swap_remove(index);
            self.blasts.push(Blast {
                pos:           decoy.pos,
                radius:        BLAST_RADIUS,
                enemy_damage:  DECOY_DAMAGE
                    * self.players[decoy.owner].loadout.rank(Upgrade::Decoy) as f32
                    * self.might(decoy.owner),
                player_damage: 0.0,
                color:         self.ship_color(decoy.owner),
                owner:         Some(decoy.owner),
                burn:          Burn::Fire,
                weapon:        None,
                heavy:         false,
            });
        }
    }

    /// Holding the trigger charges a shot and letting go fires it, the stronger
    /// the longer it was held. Held until full, the shot keeps instead, and
    /// fires at the next press. A tap fires nothing, whatever kills have charged.
    fn step_charge(&mut self, pilot: usize, dt: f32, held: bool, trail_due: bool) {
        let pressed: bool = held && !self.players[pilot].charge_held;
        let released: bool = !held && self.players[pilot].charge_held;
        self.players[pilot].charge_held = held;

        if pressed {
            self.players[pilot].charge_kept = self.players[pilot].charge;
            self.players[pilot].charge_spent = self.players[pilot].charge >= 1.0;
            if self.players[pilot].charge_spent && self.players[pilot].charge_rest <= 0.0 {
                self.release_charge(pilot);
            }
        }

        if released && !self.players[pilot].charge_spent {
            if self.players[pilot].charge - self.players[pilot].charge_kept >= CHARGE_MINIMUM {
                self.release_charge(pilot);
            } else {
                self.players[pilot].charge = self.players[pilot].charge_kept;
            }
        }

        if !self.players[pilot].charging() {
            return;
        }
        self.players[pilot].charge =
            (self.players[pilot].charge + dt / self.players[pilot].loadout.charge_time()).min(1.0);
        if trail_due {
            let angle: f32 = self.rng.unit() * TAU;
            let color: Rgb = self.players[pilot].weapon().color();
            self.fx.spawn_inflow(self.players[pilot].pos, 60.0, angle, color);
        }
        if self.players[pilot].charge >= 1.0 {
            self.players[pilot].charge_spent = true;
            self.fill_charge(pilot);
        }
    }

    /// Leaves a full charge in store.
    pub(crate) fn fill_charge(&mut self, pilot: usize) {
        let color: Rgb = self.players[pilot].weapon().color();
        self.players[pilot].charge = 1.0;
        self.players[pilot].spare_charge = self.players[pilot].loadout.has(Upgrade::TwinCell);
        self.fx.spawn_ring(self.players[pilot].pos, 60.0, color);
        self.fx.spawn_popup(self.players[pilot].pos, "READY!".into(), color);
        self.cue(Cue::ChargeReady);
    }

    fn step_aegis(&mut self, pilot: usize, dt: f32) {
        if self.players[pilot].aegis || self.players[pilot].loadout.aegis_time().is_none() {
            return;
        }

        self.players[pilot].aegis_timer -= dt;
        if self.players[pilot].aegis_timer <= 0.0 {
            self.players[pilot].aegis = true;
            self.fx
                .spawn_ring(self.players[pilot].pos, 50.0, self.ship_color(pilot));
        }
    }

    fn step_enemies(&mut self, dt: f32, trail_due: bool) {
        let ships: Vec<(Vec2, bool)> = self
            .players
            .iter()
            .map(|p: &Player| {
                (
                    p.pos,
                    p.alive() && p.leech.is_none() && !(p.loadout.ship == Ship::Bulwark && p.boosting),
                )
            })
            .collect();
        let flying: Vec<bool> = self.players.iter().map(Player::alive).collect();
        let unseen: Vec<(Vec2, f32)> = self.players.iter().map(|p: &Player| p.unseen).collect();
        let maws: Vec<(Vec2, f32)> = (0..self.players.len())
            .filter(|&pilot: &usize| self.players[pilot].maw > 0.0)
            .map(|pilot: usize| (self.players[pilot].pos, self.maw_reach(pilot)))
            .collect();
        let beacon: Option<Vec2> = self.beacon.as_ref().map(|b: &Beacon| b.pos);
        let mut contact: Vec<(f32, f32)> = vec![(0.0, 1.0); self.players.len()];
        let paces: Paces = self.paces();
        let domes: Vec<(Vec2, f32)> = self.domes();
        let shields: Vec<(Vec2, f32)> = self.shields();
        let mut summons: Vec<EnemyKind> = Vec::new();
        let mut healers: Vec<Vec2> = Vec::new();
        let mut clutches: Vec<(Vec2, u32)> = Vec::new();
        let mut mimics: Vec<(Vec2, Vec2)> = Vec::new();
        let mut crashes: Vec<Vec2> = Vec::new();
        let mut rams: Vec<(Vec2, Vec2, bool)> = Vec::new();
        let mut landings: Vec<Vec2> = Vec::new();
        let mut ailing: Vec<(usize, f32)> = Vec::new();
        let mut moves: Vec<Move> = Vec::new();
        let mut pillars: Vec<Vec2> = Vec::new();
        let mut copies: Vec<(EnemyKind, Vec2)> = Vec::new();
        let mut shot: bool = false;
        let mut sniped: bool = false;
        self.count_wards();
        let regrowth: f32 = REGROWTH * self.mutated(Mutation::Regrowth);
        let forks: u32 = self.mutated(Mutation::Forking) as u32;

        for enemy in &mut self.enemies {
            let stats: EnemyStats = enemy.kind.stats();
            let fooled: f32 = if enemy.kind.is_boss() { UNSEEN_BOSS } else { 0.0 };
            let target: Vec2 = (0..ships.len())
                .filter(|&i: &usize| flying[i])
                .map(|i: usize| if unseen[i].1 > fooled { unseen[i].0 } else { ships[i].0 })
                .chain(beacon)
                .min_by(|a: &Vec2, b: &Vec2| (*a - enemy.pos).length_sq().total_cmp(&(*b - enemy.pos).length_sq()))
                .unwrap_or(enemy.pos);
            let pace: f32 = paces.around(enemy);
            let before: Vec2 = enemy.pos;
            let mut intent: Intent = enemy.step(dt * pace, target, &self.arena, &self.flow);
            if let Some(&dome) = domes.iter().find(|&&dome: &&(Vec2, f32)| enemy.ram_dome(before, dome)) {
                rams.push((dome.0, enemy.pos, enemy.kind.is_boss()));
                intent.crashed |= enemy.kind.is_boss();
            }
            if intent.struck == Some(Attack::Slam)
                && domes
                    .iter()
                    .any(|&(at, reach): &(Vec2, f32)| (enemy.pos - at).length() < reach)
            {
                intent.shots.clear();
            }
            if intent.landed {
                landings.push(enemy.pos);
            }
            enemy.linger(dt, &paces);
            summons.extend(intent.summons);
            sniped |= enemy.kind == EnemyKind::Gazer && !intent.shots.is_empty();
            shot |= !intent.shots.is_empty();
            if intent.heals {
                healers.push(enemy.pos);
            }
            if intent.eggs > 0 {
                clutches.push((enemy.pos, intent.eggs));
            }
            if intent.mimics {
                mimics.push((enemy.pos, enemy.aim));
            }
            if intent.crashed {
                crashes.push(enemy.pos);
            }
            for (pos, vel) in intent.volleys {
                self.bullets.push(Bullet::hostile(pos, vel, stats.shot_damage));
            }
            for vel in intent.seekers {
                self.bullets.push(Bullet {
                    seeks: true,
                    toughness: SEEKER_TOUGHNESS,
                    size: ENEMY_BULLET_SIZE * 1.8,
                    life: 7.0,
                    max_life: 7.0,
                    tint: Some(crate::combat::SEEKER_COLOR),
                    ..Bullet::hostile(enemy.pos, vel, stats.shot_damage * 1.5)
                });
            }
            if intent.begun.is_some() || intent.struck.is_some() {
                moves.push((enemy.id, enemy.pos, enemy.mark, intent.begun, intent.struck));
            }
            self.mines.extend(intent.mines);
            pillars.extend(intent.pillars);
            for _ in 0..intent.clones {
                copies.push((enemy.kind, enemy.pos));
            }
            let damage: f32 = if enemy.illusion { 0.0 } else { stats.shot_damage };
            for vel in intent.shots {
                self.bullets.push(Bullet {
                    forks: if enemy.kind.is_boss() { 0 } else { forks },
                    ..Bullet::hostile(enemy.pos, vel, damage)
                });
            }

            let eaten: f32 = if enemy.venom_time > 0.0 { enemy.venom } else { 0.0 };
            enemy.venom = eaten;
            let burning: f32 = if enemy.burn > 0.0 { BURN_DAMAGE } else { 0.0 };
            let before: f32 = enemy.health.max(0.0);
            if enemy.hurt((burning + eaten) * dt, enemy.pos) {
                ailing.push((enemy.slayer, before - enemy.health.max(0.0)));
            }
            enemy.regrow(regrowth, dt);
            if trail_due && eaten > 0.0 {
                let drift: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 50.0;
                self.fx.spawn_spark(enemy.pos, drift, VENOM_COLOR, 0.4, 6.0);
            }
            if trail_due && enemy.quarry && enemy.vel.length() > 40.0 {
                let drift: Vec2 = -enemy.vel * 0.15 + from_angle(self.time * 7.0 + enemy.id as f32) * 30.0;
                self.fx.spawn_spark(enemy.pos, drift, BOUNTY_COLOR, 0.45, 4.0);
            }
            if trail_due && (enemy.burn > 0.0 || matches!(enemy.mode, Mode::Rush(_))) {
                let drift: Vec2 = Vec2::new(self.rng.signed() * 40.0, -60.0);
                self.fx.spawn_spark(enemy.pos, drift, EXHAUST_COLOR, 0.4, 8.0);
            }

            if enemy.detonated() {
                enemy.health = 0.0;
            }
            let solid: bool = !enemy.phased() && !enemy.airborne() && !enemy.illusion;
            for (pilot, &(pos, exposed)) in ships.iter().enumerate().filter(|_| solid) {
                let body: bool = enemy
                    .trail
                    .iter()
                    .any(|piece: &Vec2| squares_overlap(*piece, SEGMENT_SIZE, pos, PLAYER_SIZE));
                let sucked: bool = !enemy.kind.is_boss()
                    && maws
                        .iter()
                        .any(|&(at, reach): &(Vec2, f32)| (enemy.pos - at).length() < reach);
                if exposed && !sucked && (body || squares_overlap(enemy.pos, stats.size, pos, PLAYER_SIZE)) {
                    contact[pilot] = worst(contact[pilot], (stats.contact, pace));
                }
                if flying[pilot] && enemy.beam_rest <= 0.0 && swept(enemy, pos, (&paces, &shields)) {
                    contact[pilot] = worst(contact[pilot], (BEAM_DAMAGE, paces.at_big(pos)));
                }
            }
        }

        let room: usize = self.max_alive().saturating_sub(self.enemies.len() + self.portals.len());
        for kind in summons.into_iter().take(room) {
            self.open_portal(kind);
        }
        for pos in healers {
            self.heal_enemies(pos);
        }
        for (pos, count) in clutches {
            self.lay_eggs(pos, count);
        }
        for (pos, aim) in mimics {
            self.mimic(pos, aim);
        }
        for pos in pillars {
            self.raise_pillar(pos);
        }
        for (kind, pos) in copies {
            self.copy_boss(kind, pos);
        }
        for (id, pos, mark, begun, struck) in moves {
            if let Some(attack) = begun {
                self.begin_move((pos, mark), attack);
            }
            if let Some(attack) = struck {
                self.land_move(id, pos, attack);
            }
        }
        for (center, pos, boss) in rams {
            self.rammed_dome(center, pos, boss);
        }
        for pos in landings {
            self.fx.add_shake(8.0);
            self.fx.spawn_ring(pos, 90.0, DUST);
            self.burst(pos, (200, 190, 180), 24, 240.0, 0.5, 7.0);
        }
        for pos in crashes {
            self.fx.add_shake(16.0);
            self.fx.spawn_ring(pos, 160.0, EXHAUST_COLOR);
            self.burst(pos, (200, 190, 180), 50, 380.0, 0.7, 9.0);
            self.cue(Cue::Crash);
        }
        self.step_breaks();
        if sniped {
            self.cue(Cue::Snipe);
        } else if shot {
            self.cue(Cue::EnemyShoot);
        }
        for (pilot, (damage, pace)) in contact.into_iter().enumerate() {
            self.scorch(pilot, damage, pace);
        }
        for (pilot, dealt) in ailing {
            self.credit(pilot, None, dealt);
        }
    }

    /// Has the bosses that just moved on to another phase make a show of it.
    fn step_breaks(&mut self) {
        let broken: Vec<(Vec2, Rgb, bool)> = self
            .enemies
            .iter_mut()
            .filter_map(|e: &mut Enemy| {
                std::mem::take(&mut e.broke).then(|| (e.pos, e.kind.stats().color, e.needs_pylons()))
            })
            .collect();

        for (pos, color, guarded) in broken {
            self.bullets.retain(|b: &Bullet| b.friendly);
            self.freeze = self.freeze.max(0.15);
            self.fx.add_shake(20.0);
            for radius in [160.0, 300.0, 440.0] {
                self.fx.spawn_ring(pos, radius, color);
            }
            self.burst(pos, color, 90, 520.0, 0.8, 9.0);
            self.cue(Cue::BossBreak);
            if guarded {
                self.raise_pylons(PYLONS);
            }
        }
    }

    /// Turns the charged shot of the ship nearest to `pos` against it, along `aim`.
    fn mimic(&mut self, pos: Vec2, aim: Vec2) {
        let angle: f32 = aim.y.atan2(aim.x);
        let target: usize = self.nearest_ship(pos).unwrap_or(0);
        let (count, spread, size, speed): (i32, f32, f32, f32) = match self.players[target].base {
            WeaponType::Hammer => (9, 0.14, 24.0, 430.0),
            WeaponType::Needle => (3, 0.3, 27.0, 620.0),
            _ => (1, 0.0, 45.0, 560.0),
        };
        for i in 0..count {
            let dir: Vec2 = from_angle(angle + (i as f32 - (count - 1) as f32 / 2.0) * spread);
            self.bullets.push(Bullet {
                size,
                charged: true,
                ..Bullet::hostile(pos, dir * speed, MIMIC_DAMAGE)
            });
        }
        self.fx.add_shake(8.0);
        self.fx.spawn_ring(pos, 120.0, EnemyKind::Nemesis.stats().color);
        self.cue(Cue::ChargedShot);
    }

    fn heal_enemies(&mut self, pos: Vec2) {
        self.fx.spawn_ring(pos, MENDER_RANGE, HEAL_COLOR);
        for enemy in &mut self.enemies {
            let near: bool = (enemy.pos - pos).length() < MENDER_RANGE;
            let patient: bool = enemy.kind != EnemyKind::Mender && !enemy.kind.is_boss();
            if near && patient && enemy.health > 0.0 && enemy.health < enemy.max_health {
                enemy.mend(MENDER_HEAL);
                self.fx.spawn_popup(enemy.pos, "+".into(), HEAL_COLOR);
            }
        }
    }

    /// Pushes overlapping enemies apart.
    fn separate_enemies(&mut self) {
        for i in 0..self.enemies.len() {
            for j in (i + 1)..self.enemies.len() {
                let gap: Vec2 = self.enemies[i].pos - self.enemies[j].pos;
                let reach: f32 = (self.enemies[i].kind.stats().size + self.enemies[j].kind.stats().size) / 2.0;
                let distance: f32 = gap.length();

                if distance < reach && distance > 0.01 {
                    let push: Vec2 = gap / distance * ((reach - distance) * 0.5);
                    self.enemies[i].shift(&self.arena, push);
                    self.enemies[j].shift(&self.arena, -push);
                }
            }
        }
    }

    /// Sets off pending blasts and removes the dead, repeating while the dead
    /// set off blasts of their own.
    pub(crate) fn resolve_deaths(&mut self) {
        loop {
            while let Some(blast) = self.blasts.pop() {
                if blast.player_damage > 0.0 && self.paces().at(blast.pos) < 1.0 {
                    self.late.push((OPENING, Late::Blast(blast)));
                } else {
                    self.explode(&blast);
                }
            }

            while let Some(index) = self.enemies.iter().position(|e: &Enemy| e.health <= 0.0) {
                let enemy: Enemy = self.enemies.swap_remove(index);
                self.on_kill(&enemy);
            }

            if self.blasts.is_empty() {
                break;
            }
        }
    }

    /// Counts `dealt` damage to the ship `pilot`, done with `weapon` if it was.
    pub(crate) fn credit(&mut self, pilot: usize, weapon: Option<WeaponType>, dealt: f32) {
        let Some(player) = self.players.get_mut(pilot).filter(|_: &&mut Player| dealt > 0.0) else {
            return;
        };
        match weapon {
            Some(weapon) => player.stats.damage[weapon as usize] += dealt,
            None => player.stats.other += dealt,
        }
    }

    /// Sets off an explosion at `pos`, made up anew each time.
    pub(crate) fn blow_up(&mut self, pos: Vec2, size: Size, burn: Burn, color: Rgb) {
        let seed: f32 = self.rng.unit() * 100.0;
        self.fx.spawn_explosion(pos, size, burn, color, seed);
    }

    /// Lays out what a boss's move `attack`, aimed at `mark`, warns of: the safe
    /// spots from a cataclysm, where a slam lands, or where rifts erupt.
    fn begin_move(&mut self, (from, mark): (Vec2, Vec2), attack: Attack) {
        let (lead, _): (f32, f32) = attack.timing();
        match attack {
            Attack::Cataclysm => {
                let ships: Vec<Vec2> = self.ships();
                self.zones = boss::safe_spots(&ships, lead, &self.arena, &mut self.rng);
                self.cue(Cue::Warning);
            }
            Attack::Rifts => {
                let gap: Vec2 = mark - from;
                let dir: Vec2 = gap.normalise();
                let side: Vec2 = Vec2::new(-dir.y, dir.x);
                let step: f32 = ((gap.length() + RIFT_PAST) / RIFTS as f32).max(RIFT_STEP);
                for i in 0..RIFTS {
                    let last: bool = i + 1 == RIFTS;
                    let sway: f32 = (self.rng.unit() - 0.5) * 2.0 * RIFT_SWAY;
                    let timer: f32 = lead + RIFT_STAGGER * i as f32;
                    let grow: f32 = if last { 1.6 } else { 1.0 };
                    self.hazards.push(Hazard {
                        pos: from + dir * (step * (i + 1) as f32) + side * sway,
                        timer,
                        lead: timer,
                        radius: RIFT_RADIUS * grow,
                        damage: (RIFT_DAMAGE * grow, 0.0),
                        strike: Strike::Rift,
                    });
                }
            }
            _ => {}
        }
    }

    /// Has a boss's move `attack` land, the boss `id` being at `pos`.
    pub(crate) fn land_move(&mut self, id: u32, pos: Vec2, attack: Attack) {
        let pos: Vec2 = if matches!(attack, Attack::Slam | Attack::Dive) {
            self.repel(id, pos)
        } else {
            pos
        };
        match attack {
            Attack::Miasma => {
                let phase: u32 = self
                    .enemies
                    .iter()
                    .find(|e: &&Enemy| e.id == id)
                    .map_or(1, |e: &Enemy| e.phase);
                let mut marks: Vec<Vec2> = Vec::new();
                for player in self.players.iter().filter(|p: &&Player| p.alive()) {
                    marks.push(player.pos);
                    marks.push(player.pos + player.vel * SHELL_LEAD);
                }
                let wanted: usize = SHELLS + phase.min(3) as usize;
                while !marks.is_empty() && marks.len() < wanted {
                    let around: Vec2 = marks[self.rng.index(marks.len())];
                    marks.push(around + from_angle(self.rng.unit() * TAU) * (CLOUD_RADIUS * 1.6));
                }
                for to in marks {
                    self.shells.push(Shell {
                        from: pos,
                        to,
                        left: SHELL_FLIGHT,
                        flight: SHELL_FLIGHT,
                    });
                }
                self.blow_up(pos, Size::Large, Burn::Dust, SMOG_COLOR);
                self.cue(Cue::Explosion);
            }
            Attack::Cataclysm => {
                self.sweeps.push((pos, 0.0));
                self.fx.spawn_wave(pos, 420.0, 0.6, (255, 90, 60));
                self.fx.spawn_glare(0.7);
                self.fx.add_shake(30.0);
                self.cue(Cue::BossBreak);
            }
            Attack::Pull => {
                let color: Rgb = self
                    .enemies
                    .iter()
                    .find(|e: &&Enemy| e.id == id)
                    .map_or(DUST, |e: &Enemy| e.kind.stats().color);
                let (reach, life): (f32, f32) = PULL_BURST;
                self.fx.spawn_glare(0.3);
                self.fx.add_shake(14.0);
                self.fx.spawn_wave(pos, PULL_BLAST * reach, life, color);
                self.fx
                    .spawn_explosion(pos, Size::Huge, Burn::Fire, color, pos.x * 0.37 + pos.y * 0.71);
                self.blasts.push(Blast {
                    pos,
                    radius: PULL_BLAST,
                    enemy_damage: 0.0,
                    player_damage: PULL_DAMAGE,
                    color,
                    owner: None,
                    burn: Burn::Fire,
                    weapon: None,
                    heavy: true,
                });
            }
            Attack::Dive => {
                self.blasts.push(Blast {
                    pos,
                    radius: SURFACE_BLAST,
                    enemy_damage: 0.0,
                    player_damage: SURFACE_DAMAGE,
                    color: EnemyKind::Leviathan.stats().color,
                    owner: None,
                    burn: Burn::Goo,
                    weapon: None,
                    heavy: true,
                });
                self.fx
                    .spawn_ring(pos, SURFACE_BLAST * 1.6, EnemyKind::Leviathan.stats().color);
                self.fx.add_shake(20.0);
            }
            Attack::Coil => {
                let tail: Option<Vec2> = self
                    .enemies
                    .iter()
                    .find(|e: &&Enemy| e.id == id)
                    .and_then(|e: &Enemy| e.trail.last().copied());
                if let Some(tail) = tail {
                    self.blasts.push(Blast {
                        pos:           tail,
                        radius:        LASH_BLAST,
                        enemy_damage:  0.0,
                        player_damage: LASH_DAMAGE,
                        color:         EnemyKind::Leviathan.stats().color,
                        owner:         None,
                        burn:          Burn::Goo,
                        weapon:        None,
                        heavy:         true,
                    });
                    self.fx
                        .spawn_ring(tail, LASH_BLAST * 1.4, EnemyKind::Leviathan.stats().color);
                    self.fx.add_shake(14.0);
                }
            }
            Attack::Slam => {
                if self.paces().at(pos) < 1.0 {
                    self.late.push((OPENING, Late::Slam(pos)));
                } else {
                    self.slam(pos);
                }
            }
            _ => {}
        }
    }

    /// Has a boss come down at `pos`, on whatever ship is there.
    pub(crate) fn slam(&mut self, pos: Vec2) {
        let blow: Blast = Blast {
            pos,
            radius: SLAM_RADIUS,
            enemy_damage: 0.0,
            player_damage: SLAM_DAMAGE,
            color: DUST,
            owner: None,
            burn: Burn::Dust,
            weapon: None,
            heavy: true,
        };
        for pilot in self.shield_from(&blow) {
            self.hurt_player(pilot, SLAM_DAMAGE);
        }
        let (reach, life): (f32, f32) = SLAM_WAVE;
        self.fx.spawn_wave(pos, SLAM_RADIUS * reach, life, DUST);
        self.blow_up(pos, Size::Large, Burn::Dust, DUST);
        self.fx.add_shake(24.0);
        self.cue(Cue::Crash);
    }

    /// Raises a pillar a boss called up at `pos`, for a while.
    fn raise_pillar(&mut self, pos: Vec2) {
        let mut pillar: Enemy = Enemy::new(self.next_id, EnemyKind::Pylon, pos, self.wave, &mut self.rng);
        pillar.barrier = true;
        pillar.fuse = Some(PILLAR_LIFE);
        self.next_id += 1;
        self.enemies.push(pillar);
        self.fx.spawn_ring(pos, 50.0, EnemyKind::Pylon.stats().color);
    }

    /// Calls up a copy of a boss of that `kind` near `pos`, which bursts at a touch.
    fn copy_boss(&mut self, kind: EnemyKind, pos: Vec2) {
        let away: Vec2 = from_angle(self.rng.unit() * TAU) * CLONE_SPREAD;
        let mut copy: Enemy = Enemy::new(self.next_id, kind, pos + away, self.wave, &mut self.rng);
        copy.illusion = true;
        copy.max_health = 1.0;
        copy.health = 1.0;
        copy.guard = None;
        copy.trail.clear();
        copy.fuse = Some(CLONE_LIFE);
        self.next_id += 1;
        self.enemies.push(copy);
        self.fx.spawn_ring(pos + away, 120.0, kind.stats().color);
    }

    /// Runs what bosses' moves keep doing: pulls dragging ships in, smog hurting
    /// those in it, and safe spots lasting only while a cataclysm is coming.
    fn step_moves(&mut self, dt: f32) {
        let pulling: Vec<Vec2> = self
            .enemies
            .iter()
            .filter(|e: &&Enemy| {
                matches!(
                    e.cast,
                    Some(Cast {
                        attack: Attack::Pull,
                        active: true,
                        ..
                    })
                )
            })
            .map(|e: &Enemy| e.pos)
            .collect();
        let paces: Paces = self.paces();
        for boss in pulling {
            for player in self.players.iter_mut().filter(|p: &&mut Player| p.alive()) {
                let gap: Vec2 = boss - player.pos;
                if gap.length() < PULL_REACH {
                    let speed: f32 = PULL_SPEED * paces.at_big(player.pos);
                    let drawn: Vec2 = gap.normalise() * (speed * dt).min(gap.length());
                    player.pos = self.arena.slide(player.pos, PLAYER_SIZE, drawn).pos;
                }
            }
        }

        for shell in &mut self.shells {
            let over: Vec2 = shell.from.lerp(shell.to, shell.progress());
            shell.left -= dt * paces.at(over);
        }
        let landed: Vec<Shell> = self.shells.extract_if(.., |s: &mut Shell| s.left <= 0.0).collect();
        for shell in landed {
            let at: Vec2 = self.burst_on_dome(shell.from, shell.to);
            self.clouds.push(Cloud {
                pos:    at,
                radius: CLOUD_RADIUS,
                life:   CLOUD_LIFE,
                anchor: u32::MAX,
            });
            self.blow_up(at, Size::Medium, Burn::Goo, SMOG_COLOR);
        }
        for cloud in &mut self.clouds {
            cloud.life -= dt;
            let anchor: Option<&Enemy> = self.enemies.iter().find(|e: &&Enemy| e.id == cloud.anchor);
            if let Some(anchor) = anchor {
                cloud.pos = anchor.pos;
            }
        }
        self.clouds.retain(|c: &Cloud| c.life > 0.0);
        for pilot in 0..self.players.len() {
            let ship: Vec2 = self.players[pilot].pos;
            let gassed: bool = self.clouds.iter().any(|c: &Cloud| (c.pos - ship).length() < c.radius);
            if gassed && self.dome_over(ship).is_none() {
                self.scorch(pilot, CLOUD_HIT, paces.at_big(ship));
            }
        }

        self.step_sweeps(dt);
        let domes: usize = self.domes().len();
        let shields: Vec<(Vec2, f32)> = self.shields();
        let leaning: Vec<(usize, Vec2)> = self
            .enemies
            .iter()
            .flat_map(|e: &Enemy| e.leaning_on_domes(&paces, &shields))
            .filter(|&(shield, _): &(usize, Vec2)| shield < domes)
            .collect();
        for (dome, at) in leaning {
            if let Some(index) = self.dome_over(shields[dome].0) {
                self.wear_dome(index, at, DOME_BEAM * dt);
            }
        }
        let jets: Vec<Vec<Vec2>> = self
            .enemies
            .iter()
            .flat_map(|e: &Enemy| e.jet_paths(&paces, &shields))
            .filter(|path: &Vec<Vec2>| path[0] != path[path.len() - 1])
            .collect();
        for pilot in 0..self.players.len() {
            let ship: Vec2 = self.players[pilot].pos;
            if jets.iter().any(|path: &Vec<Vec2>| near_path(ship, path, JET_WIDTH)) {
                self.scorch(pilot, JET_HIT, paces.at_big(ship));
            }
        }
        let charging: bool = self
            .enemies
            .iter()
            .any(|e: &Enemy| e.cast.is_some_and(|c: Cast| c.attack == Attack::Cataclysm));
        if !charging && self.sweeps.is_empty() {
            self.zones.clear();
        }
        self.step_revivals(dt);
    }

    /// Drives the walls of fire from cataclysms out across the map, burning each
    /// ship they pass over but for those in a safe spot.
    fn step_sweeps(&mut self, dt: f32) {
        let paces: Paces = self.paces();
        let mut sweeps: Vec<(Vec2, f32)> = std::mem::take(&mut self.sweeps);
        for (from, reach) in &mut sweeps {
            let next: f32 = *reach + SWEEP_SPEED * dt * paces.ring(*from, *reach);
            for pilot in 0..self.players.len() {
                let ship: Vec2 = self.players[pilot].pos;
                let passing: bool = (*reach..next).contains(&(ship - *from).length());
                let safe: bool = self.zones.iter().any(|z: &Vec2| (*z - ship).length() < ZONE_RADIUS);
                if passing && !safe && !self.shelter_from_fire(ship, *from) {
                    self.hurt_player(pilot, CATACLYSM_DAMAGE);
                    self.blow_up(ship, Size::Medium, Burn::Fire, (255, 120, 40));
                }
            }
            for zone in self.zones.clone() {
                let edge: f32 = (zone - *from).length() - ZONE_RADIUS;
                if (*reach..next).contains(&edge) {
                    self.fx_shield(zone, *from);
                }
            }
            *reach = next;
        }
        sweeps.retain(|&(_, reach): &(Vec2, f32)| reach < crate::common::ARENA_SIZE.length());
        self.sweeps = sweeps;
    }

    /// Has the shield over a safe spot at `zone` throw off a wall of fire coming
    /// from `from`: sparks glancing off it and running round its edge.
    fn fx_shield(&mut self, zone: Vec2, from: Vec2) {
        let facing: f32 = (from - zone).y.atan2((from - zone).x);
        for i in 0..SHIELD_SPARKS {
            let spread: f32 = (i as f32 / (SHIELD_SPARKS - 1) as f32 - 0.5) * PI;
            let angle: f32 = facing + spread;
            let side: f32 = if spread < 0.0 { -1.0 } else { 1.0 };
            let around: Vec2 = from_angle(angle + side * FRAC_PI_2) * 260.0;
            let color: Rgb = if i % 3 == 0 { (255, 240, 170) } else { SHIELD_GREEN };
            self.fx
                .spawn_spark(zone + from_angle(angle) * ZONE_RADIUS, around, color, 0.45, 4.0);
        }
        self.fx.add_shake(4.0);
    }

    /// Brings back a twin that went down alone, once the other has stood long
    /// enough, or lets it go for good once the other is down too.
    fn step_revivals(&mut self, dt: f32) {
        if !self.enemies.iter().any(|e: &Enemy| e.kind == EnemyKind::Twin) {
            self.revivals.clear();
            return;
        }
        for revival in &mut self.revivals {
            revival.timer -= dt;
        }
        let back: Vec<Revival> = self.revivals.extract_if(.., |r: &mut Revival| r.timer <= 0.0).collect();
        for revival in back {
            let mut twin: Enemy = Enemy::new(self.next_id, EnemyKind::Twin, revival.pos, self.wave, &mut self.rng);
            twin.sicken(TWIN_RETURN * (1.0 + CREW_HEALTH * self.extra_ships()));
            twin.health = twin.max_health;
            let rules: Vec<Rule> = self.rules().to_vec();
            twin.attacks = boss::draft(EnemyKind::Twin, twin.guard, (self.wild(), &rules), &mut self.rng);
            self.next_id += 1;
            self.enemies.push(twin);
            self.fx.spawn_ring(revival.pos, 160.0, EnemyKind::Twin.stats().color);
            self.cue(Cue::Portal);
        }
    }

    /// Has the bosses dealt their last blow blow up bit by bit, then all at once.
    fn step_husks(&mut self, dt: f32) {
        for i in 0..self.husks.len() {
            let before: f32 = self.husks[i].shifting;
            let left: f32 = before - dt;
            self.husks[i].shifting = left;
            self.husks[i].mode = Mode::Windup(left.max(0.0));
            if left > 0.0 && (before / AGONY_BEAT).floor() != (left / AGONY_BEAT).floor() {
                let (pos, stats): (Vec2, EnemyStats) = (self.husks[i].pos, self.husks[i].kind.stats());
                if let Some(piece) = self.husks[i].trail.pop() {
                    self.blow_up(piece, Size::Large, Burn::Fire, stats.color);
                    self.fx.add_shake(6.0);
                    self.cue(Cue::Explosion);
                    continue;
                }
                let spot: Vec2 = pos + from_angle(self.rng.unit() * TAU) * (stats.size * 0.45 * self.rng.unit());
                let size: Size = if self.rng.unit() < 0.25 {
                    Size::Large
                } else {
                    Size::Medium
                };
                self.blow_up(spot, size, Burn::Fire, stats.color);
                self.fx.add_shake(5.0);
                self.cue(Cue::Explosion);
            }
        }

        let gone: Vec<Enemy> = self.husks.extract_if(.., |h: &mut Enemy| h.shifting <= 0.0).collect();
        for husk in gone {
            let (pos, stats): (Vec2, EnemyStats) = (husk.pos, husk.kind.stats());
            self.blow_up(pos, Size::Huge, Burn::Fire, stats.color);
            self.blow_up(pos, Size::Large, Burn::Goo, stats.color);
            self.fx.spawn_wave(pos, DEATH_WAVE, 0.9, stats.color);
            self.fx.spawn_wave(pos, DEATH_WAVE * 0.6, 1.5, DUST);
            let seed: f32 = pos.x * 0.37 + pos.y * 0.71;
            let roll = |k: f32| -> f32 { ((seed * 12.9898 + k * 78.233).sin() * 43_758.547).fract().abs() };
            for i in 0..DEATH_BLASTS {
                let dir: Vec2 = from_angle((i as f32 + roll(i as f32)) / DEATH_BLASTS as f32 * TAU);
                let spot: Vec2 = pos + dir * stats.size * (0.3 + 0.5 * roll(i as f32 + 20.0));
                self.fx
                    .spawn_explosion(spot, Size::Medium, Burn::Fire, stats.color, seed + i as f32);
            }
            self.fx.spawn_burst(ParticleProps {
                pos,
                color: (255, 150, 60),
                count: 30,
                speed: 260.0,
                seed,
                life: 1.6,
                size: 5.0,
            });
            self.fx.add_shake(25.0);
            self.cue(Cue::BossDeath);
        }
    }

    pub(crate) fn explode(&mut self, blast: &Blast) {
        let mut blasted: f32 = 0.0;
        for enemy in &mut self.enemies {
            let reach: f32 = blast.radius + enemy.kind.stats().size / 2.0;
            let gap: Vec2 = enemy.pos - blast.pos;
            if gap.length() < reach {
                let before: f32 = enemy.health.max(0.0);
                if enemy.hurt(blast.enemy_damage, blast.pos) {
                    enemy.flash = 0.08;
                    enemy.slayer = blast.owner.unwrap_or(enemy.slayer);
                    blasted += before - enemy.health.max(0.0);
                }
                if !enemy.kind.is_boss() {
                    enemy.vel += gap.normalise() * 400.0;
                }
            }
        }

        if let Some(owner) = blast.owner {
            self.credit(owner, blast.weapon, blasted);
        }
        if blast.player_damage > 0.0 {
            for pilot in self.shield_from(blast) {
                self.hurt_player(pilot, blast.player_damage);
            }
        }

        let caught = |mine: &mut Vec2| -> bool { (*mine - blast.pos).length() < blast.radius + MINE_SIZE / 2.0 };
        let caught: Vec<Vec2> = self.mines.extract_if(.., caught).collect();
        for mine in caught {
            self.set_off(mine);
        }

        let size: Size = match blast.radius {
            r if r < 70.0 => Size::Small,
            r if r < 130.0 => Size::Medium,
            r if r < 220.0 => Size::Large,
            _ => Size::Huge,
        };
        self.fx.add_shake(blast.radius * 0.07);
        let (reach, life): (f32, f32) = BLAST_WAVE;
        self.fx.spawn_wave(blast.pos, blast.radius * reach, life, blast.color);
        self.blow_up(blast.pos, size, blast.burn, blast.color);
        self.cue(Cue::Explosion);
    }

    fn on_kill(&mut self, enemy: &Enemy) {
        if enemy.illusion || enemy.barrier {
            let size: Size = if enemy.illusion { Size::Medium } else { Size::Small };
            self.blow_up(enemy.pos, size, Burn::Dust, enemy.kind.stats().color);
            self.cue(Cue::Blocked);
            return;
        }
        let stats: EnemyStats = enemy.kind.stats();
        let boss: bool = enemy.kind.is_boss();
        let slayer: usize = enemy.slayer.min(self.players.len() - 1);
        self.players[slayer].stats.kills += 1;
        if self.players[slayer].loadout.holds(Relic::Bloodlust) {
            self.players[slayer].rush = RUSH_TIME;
        }
        self.spare_devices(slayer);
        if self.players[slayer].loadout.holds(Relic::SoulLantern) {
            self.players[slayer].souls += 1;
            if self.players[slayer].souls >= SOULS {
                self.players[slayer].souls = 0;
                self.storm(slayer, SOUL_BOLTS, SOUL_DAMAGE * self.damage_multiplier(slayer));
            }
        }
        let killer: &mut Player = &mut self.players[slayer];
        let refuels: bool = killer.boosting && killer.loadout.has(Upgrade::Refuel);
        let harvests: bool = killer.warped > 0.0 && killer.loadout.has(Upgrade::Harvest);
        if refuels || harvests {
            killer.energy = (killer.energy + ENERGY_PER_KILL).min(1.0);
            let (to, color): (Vec2, Rgb) = (killer.pos, self.ship_color(slayer));
            self.fx.spawn_wisp(enemy.pos, to, color);
        }

        let partnered: bool = enemy.kind == EnemyKind::Twin
            && self
                .enemies
                .iter()
                .any(|e: &Enemy| e.kind == EnemyKind::Twin && e.health > 0.0);
        if partnered {
            self.revivals.push(Revival {
                pos:   enemy.pos,
                timer: TWIN_REVIVAL,
            });
            self.blow_up(enemy.pos, Size::Large, Burn::Goo, stats.color);
            self.fx.add_shake(10.0);
            self.cue(Cue::Kill);
        } else if enemy.devoured {
            self.cue(Cue::Kill);
        } else if boss {
            self.bullets.retain(|b: &Bullet| b.friendly);
            self.freeze = self.freeze.max(0.25);
            self.fx.add_shake(14.0);
            self.fx.spawn_ring(enemy.pos, stats.size * 1.6, stats.color);
            self.cue(Cue::BossBreak);
            self.husks.push(enemy.husk(AGONY));
            for pilot in 0..self.players.len() {
                self.heal(pilot, self.players[pilot].loadout.max_health() * BOSS_REPAIR);
            }
            for ward in self
                .enemies
                .iter_mut()
                .filter(|e: &&mut Enemy| e.kind.is_rooted() || e.illusion)
            {
                ward.fuse = None;
                ward.health = 0.0;
            }
        } else {
            let size: Size = if enemy.elite || stats.size >= 33.0 {
                Size::Medium
            } else {
                Size::Small
            };
            let burn: Burn = if enemy.kind == EnemyKind::Pylon {
                Burn::Fire
            } else {
                Burn::Goo
            };
            self.blow_up(enemy.pos, size, burn, stats.color);
            self.fx.spawn_ring(enemy.pos, stats.size * 1.6, stats.color);
            self.cue(Cue::Kill);
        }

        let volatile: f32 = self.mutated(Mutation::Volatile);
        if volatile > 0.0 && !boss && !enemy.kind.is_rooted() && !enemy.devoured {
            self.hazards.push(Hazard {
                pos:    enemy.pos,
                timer:  VOLATILE_FUSE,
                lead:   VOLATILE_FUSE,
                radius: VOLATILE_RADIUS,
                damage: (VOLATILE_DAMAGE * volatile, 0.0),
                strike: Strike::Exhaust,
            });
        }

        match enemy.kind {
            _ if enemy.devoured => {}
            EnemyKind::Egg if enemy.detonated() => {
                for _ in 0..EGG_BROOD {
                    self.spawn(EnemyKind::Spore, enemy.pos);
                }
                for hive in self.enemies.iter_mut().filter(|e: &&mut Enemy| e.broods()) {
                    hive.mend(hive.max_health * EGG_HEAL);
                    self.fx.spawn_beam(enemy.pos, hive.pos, HEAL_COLOR);
                }
            }
            EnemyKind::Burster => self.blasts.push(Blast {
                pos:           enemy.pos,
                radius:        BLAST_RADIUS,
                enemy_damage:  BURSTER_ENEMY_DAMAGE,
                player_damage: BURSTER_PLAYER_DAMAGE,
                color:         stats.color,
                owner:         None,
                burn:          Burn::Flare,
                weapon:        None,
                heavy:         false,
            }),
            EnemyKind::Amoeba => {
                for i in 0..3 {
                    let away: Vec2 = from_angle(TAU * i as f32 / 3.0);
                    let spot: Vec2 = self
                        .arena
                        .slide(enemy.pos, EnemyKind::Spore.stats().size, away * 22.0)
                        .pos;
                    self.spawn(EnemyKind::Spore, spot);
                }
            }
            _ if enemy.burn > 0.0 && self.players[slayer].loadout.has(Upgrade::ChainReaction) => {
                self.blasts.push(Blast {
                    pos:           enemy.pos,
                    radius:        BLAST_RADIUS * 0.8,
                    enemy_damage:  CHAIN_DAMAGE * self.damage_multiplier(slayer),
                    player_damage: 0.0,
                    color:         EXHAUST_COLOR,
                    owner:         Some(slayer),
                    burn:          Burn::Fire,
                    weapon:        None,
                    heavy:         false,
                })
            }
            _ => {}
        }

        if enemy.detonated() || self.all_down() {
            return;
        }

        self.combo += 1;
        self.best_combo = self.best_combo.max(self.combo);
        self.combo_timer = COMBO_WINDOW;
        let worth: u32 = stats.score * if enemy.elite { ELITE_SCORE } else { 1 } * self.multiplier();
        self.score += worth;
        self.fx
            .spawn_popup(enemy.pos - Vec2::Y * SCORE_LIFT, format!("+{worth}"), SCORE_COLOR);
        if self.players[slayer].alive() && self.players[slayer].loadout.has(Upgrade::Salvage) {
            self.heal(slayer, self.players[slayer].loadout.health_per_kill());
            self.fx.spawn_wisp(enemy.pos, self.players[slayer].pos, HEAL_COLOR);
        }
        if self.players[slayer].alive() {
            self.siphon(slayer);
        }

        if enemy.quarry {
            self.pay_bounty(enemy.pos);
        }
        if boss || self.rng.unit() < HEAL_DROP_CHANCE {
            let reachable: bool = !self.arena.blocked(enemy.pos, PICKUP_SIZE);
            let pos: Vec2 = if reachable { enemy.pos } else { self.free_spot() };
            self.pickups.push(Pickup {
                pos,
                kind: PickupKind::Heal,
                quirk: None,
                life: HEAL_PICKUP_LIFE,
            });
        }
    }

    /// Pays out the bounty of a hunt where it was caught: score, a weapon and
    /// repairs.
    fn pay_bounty(&mut self, pos: Vec2) {
        self.hunt_timer = 0.0;
        let bonus: u32 = BOUNTY * self.multiplier();
        self.score += bonus;
        self.fx
            .spawn_popup(pos - Vec2::Y * 40.0, format!("BOUNTY +{bonus}"), (255, 210, 80));
        self.fx.spawn_ring(pos, 200.0, (255, 210, 80));
        let weapon: WeaponType = self.pick_weapon();
        let quirk: Option<Quirk> = self.pick_quirk(weapon);
        let reachable: bool = !self.arena.blocked(pos, PICKUP_SIZE);
        let spot: Vec2 = if reachable { pos } else { self.free_spot() };
        self.pickups.push(Pickup {
            pos: spot,
            kind: PickupKind::Weapon(weapon),
            life: WEAPON_PICKUP_LIFE,
            quirk,
        });
        for side in [-1.0, 1.0] {
            self.pickups.push(Pickup {
                pos:   spot + Vec2::X * (side * 60.0),
                kind:  PickupKind::Heal,
                quirk: None,
                life:  HEAL_PICKUP_LIFE,
            });
        }
        self.cue(Cue::Pickup);
    }

    /// Charges the player's shot a little, for a kill.
    fn siphon(&mut self, pilot: usize) {
        let gain: f32 = self.players[pilot].loadout.charge_per_kill();
        if gain <= 0.0 || self.players[pilot].charge >= 1.0 {
            return;
        }

        self.players[pilot].charge += gain;
        self.players[pilot].charge_kept += gain;
        if self.players[pilot].charge >= 1.0 {
            self.players[pilot].charge_spent = true;
            self.fill_charge(pilot);
        }
    }
}

/// Of two things touching a ship, each with how hard it hurts and how fast time
/// runs for it, the one that hurts more.
fn worst(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    if b.0 > a.0 { b } else { a }
}

/// Whether one of `enemy`'s beams is on `pos`.
fn swept(enemy: &Enemy, pos: Vec2, (paces, domes): (&Paces, &[(Vec2, f32)])) -> bool {
    let reach: f32 = (BEAM_WIDTH + PLAYER_SIZE) / 2.0;
    enemy
        .beam_paths(paces, domes, 0.0)
        .iter()
        .any(|path: &Vec<Vec2>| near_path(pos, path, reach))
}

/// Whether `pos` is closer than `reach` to any piece of `path`.
fn near_path(pos: Vec2, path: &[Vec2], reach: f32) -> bool {
    path.windows(2)
        .any(|piece: &[Vec2]| distance_to_segment(pos, piece[0], piece[1]) < reach)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{
        common::{ARENA_SIZE, GUARD_RADIUS},
        deck::Ascent,
        quirk::Perk,
        stop::Stop,
    };

    pub const DT: f32 = 1.0 / 60.0;

    #[test]
    fn the_points_a_kill_is_worth_rise_above_it_in_their_own_color() {
        use crate::effects::Fx;

        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Skitter, center() + Vec2::new(300.0, 0.0));
        let pos: Vec2 = world.enemies[0].pos;
        world.enemies[0].health = -1.0;
        world.fx.record();
        world.step(DT, &PlayerInput::default());
        let points: Vec<([f32; 2], String, Rgb)> = world
            .fx
            .take_recorded()
            .into_iter()
            .filter_map(|f: Fx| match f {
                Fx::Popup { pos, text, color } if text.starts_with('+') => Some((pos, text, color)),
                _ => None,
            })
            .collect();
        assert_eq!(points.len(), 1);
        assert_eq!(points[0].2, SCORE_COLOR);
        assert!(points[0].0[1] < pos.y - SCORE_LIFT / 2.0);
    }

    pub fn empty_world() -> World {
        world_with(Ship::Vanguard)
    }

    pub fn world_with(ship: Ship) -> World {
        let mut world: World = World::new(1, ship, 1);
        world.queue.clear();
        world.arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        world.flow = FlowField::new(&world.arena, world.players[0].pos);
        world
    }

    pub fn add_enemy(world: &mut World, kind: EnemyKind, pos: Vec2) {
        world.spawn(kind, pos);
    }

    fn reward(world: &mut World, likes: impl Fn(&Card) -> bool) {
        if world.earns_cards() {
            let cards: Vec<Card> = world.deal(0);
            let card: Option<&Card> = cards.iter().find(|c: &&Card| likes(c)).or(cards.first());
            world.play(0, *card.unwrap_or(&Card::Repair));
        }
        let upgrades: Vec<Upgrade> = Upgrade::tree(world.players[0].loadout.ship).collect();
        while world.players[0].loadout.points > 0 {
            let start: usize = world.rng.index(upgrades.len());
            let open: Option<Upgrade> = (0..upgrades.len())
                .map(|i: usize| upgrades[(start + i) % upgrades.len()])
                .find(|u: &Upgrade| world.players[0].loadout.obstacle(*u).is_none());
            let Some(upgrade) = open else { break };
            world.take_upgrade(0, upgrade);
        }
    }

    fn assert_sane(world: &World) {
        let player: &Player = &world.players[0];
        assert!(player.pos.x.is_finite() && player.pos.y.is_finite() && player.health.is_finite());
        assert!(
            !world.arena.blocked(player.pos, PLAYER_SIZE),
            "player in a wall at {:?}",
            player.pos
        );
        assert!(player.health <= world.players[0].loadout.max_health());
        assert!((0.0..=1.0).contains(&player.energy) && (0.0..=1.0).contains(&player.charge));
        assert!(world.bullets.len() < 2000);

        for enemy in &world.enemies {
            let size: f32 = enemy.kind.stats().size;
            assert!(enemy.pos.x.is_finite() && enemy.pos.y.is_finite());
            if enemy.kind.is_boss() {
                assert!((0.0..=ARENA_SIZE.x).contains(&enemy.pos.x) && (0.0..=ARENA_SIZE.y).contains(&enemy.pos.y));
            } else {
                assert!(
                    !world.arena.blocked(enemy.pos, size),
                    "{:?} in a wall at {:?}",
                    enemy.kind,
                    enemy.pos
                );
            }
        }
    }

    fn world_under(rule: Rule, mutations: &[Mutation]) -> World {
        let mut world: World = empty_world();
        let sector: Sector = Sector {
            rules: vec![rule],
            ..Sector::first(&mut Rng::new(5))
        };
        world.embark(sector);
        world
            .voyage
            .iter_mut()
            .for_each(|v: &mut Voyage| v.mutations.extend(mutations));
        world
    }

    #[test]
    fn every_rule_with_every_ship_lets_waves_be_finished() {
        let alone = Rule::ALL.into_iter().map(|rule: Rule| vec![rule]);
        let both = Rule::ALL.into_iter().flat_map(|a: Rule| {
            let fair = move |b: &Rule| -> bool { a < *b && a.mixes_with(*b) };
            Rule::ALL.into_iter().filter(fair).map(move |b: Rule| vec![a, b])
        });
        for (i, rules) in alone.chain(both).enumerate() {
            let ships: &[Ship] = if rules.len() == 1 {
                &Ship::ALL
            } else {
                std::slice::from_ref(&Ship::ALL[i % Ship::ALL.len()])
            };
            for &ship in ships {
                let mut world: World = World::beyond(i as u64, ship);
                if let Some(voyage) = &mut world.voyage {
                    voyage.sector.rules = rules.clone();
                    voyage.mutations = Mutation::ALL.into();
                }
                world.demo = true;
                world.start_wave(6);
                while world.wave < BOSS_EVERY * 2 {
                    world.step(DT, &world.autopilot(0));
                    world.cues.clear();
                    assert_sane(&world);
                    assert!(world.wave_time < 360.0, "{rules:?} {ship:?} stuck on wave {}", world.wave);
                    if world.wave_cleared() {
                        world.start_wave(world.wave + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn a_voyage_goes_through_sectors_without_end_or_victory() {
        let mut world: World = World::beyond(3, Ship::Vanguard);
        world.demo = true;
        for wave in 1..=60 {
            world.start_wave(wave);
            assert!(!world.victorious());
            assert_eq!(world.at_crossroads(), wave % BOSS_EVERY == 0);
            if world.at_crossroads() {
                let [a, _]: [Sector; 2] = world.routes();
                assert_eq!(a.number, wave / BOSS_EVERY + 1);
                world.embark(a);
            }
        }
        assert_eq!(world.voyage.map(|v: Voyage| v.mutations.len()), Some(12));

        let mut known: World = World::new(3, Ship::Vanguard, FINAL_WAVE);
        assert!(known.at_crossroads() && known.rules().is_empty());
        assert_eq!(known.routes()[0].number, 6);
        known.start_wave(4);
        assert!(!known.at_crossroads());
        known.start_wave(5);
        assert!(known.at_crossroads());
        let stops: [Sector; 2] = known.routes();
        assert!(
            stops
                .iter()
                .all(|s: &Sector| s.stopover && s.stop.is_some_and(|t: Stop| t != Stop::Workshop))
        );
        known.crossing = Some(false);
        assert!(!known.at_crossroads());
        known.start_wave(6);
        assert!(known.crossing.is_none());
    }

    #[test]
    fn every_way_beyond_known_space_stops_somewhere() {
        let mut world: World = World::beyond(3, Ship::Vanguard);
        world.start_wave(BOSS_EVERY);
        for _ in 0..20 {
            assert!(world.routes().iter().all(|s: &Sector| s.stop.is_some() && !s.stopover));
        }
    }

    #[test]
    fn stops_charge_and_pay_what_they_say() {
        let mut world: World = World::new(3, Ship::Vanguard, 1);
        world.players[0].loadout.points = 4;
        world.players[0].health = 10.0;
        let wares: Vec<Ware> = world.wares(0);
        assert_eq!(wares.last(), Some(&Ware::Repair));
        assert!(world.buy(0, Ware::Repair));
        assert_eq!(world.players[0].loadout.points, 3);
        assert!(world.players[0].health > 10.0);
        let void: Ware = Ware::Card(Card::Mastery(WeaponType::Plasma));
        assert_eq!(void.price(), 3);
        assert!(world.buy(0, void));
        assert_eq!(world.players[0].loadout.points, 0);
        assert!(!world.buy(0, Ware::Repair), "nothing is bought without the points");
        assert_eq!(world.players[0].loadout.points, 0);

        let mut crew: World = World::crew(3, &[Ship::Vanguard, Ship::Phantom], 1);
        crew.players[1].loadout.points = 1;
        assert!(!crew.buy(0, Ware::Repair));
        assert!(crew.buy(1, Ware::Repair));
        assert_eq!(crew.players[1].loadout.points, 0);

        let whole: f32 = world.players[0].loadout.max_health();
        world.sacrifice();
        assert!((world.players[0].loadout.max_health() - whole * (1.0 - ALTAR_TOLL)).abs() < 1e-3);
        assert!(world.players[0].health <= world.players[0].loadout.max_health());

        world.players[0].quirk = Some(Quirk {
            perk: Perk::Seeking,
            flaw: Flaw::Rate,
        });
        world.rework();
        let quirk: Quirk = world.players[0].quirk.unwrap();
        assert!(quirk.perk == Perk::Seeking && quirk.flaw != Flaw::Rate);

        world.risky = true;
        world.start_wave(2);
        assert!(world.risk_wave && !world.risky);
        assert!(world.queue.iter().any(|k: &EnemyKind| k.is_boss()));
        assert!(world.earns_cards());
        let cards: Vec<Card> = world.deal(0);
        assert!(cards.iter().any(|c: &Card| c.tier() == Tier::Void) || cards.is_empty());
    }

    #[test]
    fn a_black_hole_pulls_all_but_bosses_yet_every_ship_outruns_it() {
        let mut world: World = world_under(Rule::BlackHole, &[]);
        let hole: Vec2 = center() + Vec2::X * 300.0;
        world.hole = Some(hole);
        add_enemy(&mut world, EnemyKind::Pylon, center() + Vec2::Y * 200.0);
        let pylon: Vec2 = world.enemies[0].pos;
        world.step(DT, &PlayerInput::default());
        assert!(world.players[0].pos.x > center().x);
        assert_eq!(world.enemies[0].pos, pylon);

        world.players[0].pos = hole - Vec2::X * (HOLE_CORE / 2.0);
        world.enemies.clear();
        add_enemy(&mut world, EnemyKind::Behemoth, hole + Vec2::Y * 3.0);
        let (health, armor): (f32, f32) = (world.players[0].health, world.enemies[0].health);
        world.step(DT, &PlayerInput::default());
        assert!(world.players[0].health < health && world.enemies[0].health < armor);

        for ship in Ship::ALL {
            assert!(ship.stats().speed > HOLE_PULL * 1.2);
            for seed in 0..40 {
                let mut far: World = World::beyond(seed, ship);
                if let Some(voyage) = &mut far.voyage {
                    voyage.sector.rules = vec![Rule::BlackHole];
                }
                far.start_wave(2);
                let hole: Vec2 = far.hole.unwrap();
                assert!((hole - center()).length() >= HOLE_AWAY.0);
            }
        }
    }

    #[test]
    fn a_black_hole_pins_nothing_to_a_wall_or_a_corner() {
        let walls: Vec<(usize, usize)> = (12..=18).map(|row: usize| (18, row)).collect();
        let hole: Vec2 = Vec2::new(17.0 * CELL, 11.5 * CELL);
        let mut starts: Vec<Vec2> = vec![Vec2::new(17.5 * CELL, 15.5 * CELL)];
        for x in -2..=2 {
            for y in 0..=3 {
                starts.push(Vec2::new(19.0 * CELL + x as f32 * 20.0, 12.5 * CELL + y as f32 * 20.0));
            }
        }

        for start in starts {
            let mut world: World = world_under(Rule::BlackHole, &[]);
            world.arena = Arena::with_walls(&walls);
            if world.arena.blocked(start, EnemyKind::Behemoth.stats().size) {
                continue;
            }
            world.flow = FlowField::new(&world.arena, world.players[0].pos);
            world.hole = Some(hole);
            add_enemy(&mut world, EnemyKind::Behemoth, start);
            for _ in 0..600 {
                world.players[0].pos = center();
                world.players[0].health = world.players[0].loadout.max_health();
                world.step(DT, &PlayerInput::default());
            }
            let gone: bool = world.enemies.iter().all(|e: &Enemy| e.kind != EnemyKind::Behemoth);
            assert!(gone || (world.enemies[0].pos - start).length() > 2.0 * CELL, "{start:?}");
        }
    }

    #[test]
    fn mines_blow_up_when_shot_or_touched_and_set_each_other_off() {
        let spot: Vec2 = center() + Vec2::X * 400.0;
        let mut world: World = world_under(Rule::Mines, &[]);
        world.mines = vec![spot, spot + Vec2::X * 90.0, spot + Vec2::X * 600.0];
        add_enemy(&mut world, EnemyKind::Behemoth, spot + Vec2::Y * 60.0);
        let health: f32 = world.enemies[0].health;
        world.bullets.push(Bullet::hostile(spot, Vec2::X, 5.0));
        world.step(DT, &PlayerInput::default());
        assert_eq!(world.mines.len(), 1);
        assert!(world.enemies[0].health < health && world.bullets.is_empty());

        world.mines[0] = world.players[0].pos;
        let health: f32 = world.players[0].health;
        world.step(DT, &PlayerInput::default());
        assert!(world.mines.is_empty() && world.players[0].health < health);
    }

    #[test]
    fn lightning_strikes_only_after_a_warning() {
        let mut world: World = world_under(Rule::Storm, &[]);
        add_enemy(&mut world, EnemyKind::Pylon, center() + Vec2::splat(700.0));
        let health: f32 = world.players[0].health;
        while world.hazards.is_empty() {
            world.step(DT, &PlayerInput::default());
        }
        assert!(
            world
                .hazards
                .iter()
                .all(|h: &Hazard| h.strike == Strike::Bolt && h.timer > 0.9)
        );
        for hazard in &mut world.hazards {
            hazard.pos = world.players[0].pos;
        }
        world.step(DT * 10.0, &PlayerInput::default());
        assert_eq!(world.players[0].health, health);
        for _ in 0..70 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.players[0].health < health);
    }

    #[test]
    fn ships_slide_on_ice() {
        let coast = |rule: Rule| -> f32 {
            let mut world: World = world_under(rule, &[]);
            world.players[0].vel = Vec2::X * 300.0;
            for _ in 0..30 {
                world.step(DT, &PlayerInput::default());
            }
            world.players[0].pos.x - center().x
        };
        assert!(coast(Rule::Ice) > 3.0 * coast(Rule::Darkness));
    }

    #[test]
    fn a_swarm_is_bigger_and_weaker() {
        let (mut swarm, mut usual): (World, World) =
            (World::beyond(1, Ship::Vanguard), World::beyond(1, Ship::Vanguard));
        for (world, rule) in [(&mut swarm, Rule::Swarm), (&mut usual, Rule::Ice)] {
            if let Some(voyage) = &mut world.voyage {
                voyage.sector.rules = vec![rule];
            }
            world.rng = Rng::new(8);
            world.start_wave(7);
            world.spawn(EnemyKind::Amoeba, center() + Vec2::X * 300.0);
        }
        assert!(swarm.queue.len() as f32 > usual.queue.len() as f32 * 1.5);
        assert!(swarm.max_alive() > usual.max_alive());
        assert_eq!(swarm.enemies[0].max_health, usual.enemies[0].max_health / 2.0);
    }

    #[test]
    fn weapons_found_beyond_known_space_are_unlike_others() {
        let found = |mut world: World| -> World {
            world.demo = true;
            world.weapon_timer = 0.0;
            world.step(DT, &PlayerInput::default());
            world
        };
        assert!(found(World::new(1, Ship::Vanguard, 3)).pickups[0].quirk.is_none());

        for seed in 0..60 {
            let mut world: World = found(World::beyond(seed, Ship::Vanguard));
            let quirk: Quirk = world.pickups[0].quirk.unwrap();
            world.pickups[0].pos = world.players[0].pos;
            world.step(DT, &PlayerInput::default());
            assert_eq!(world.players[0].quirk(), Some(quirk));
            let full: f32 = world.players[0].loadout.ammo(world.players[0].weapon());
            assert_eq!(world.players[0].ammo < full, quirk.flaw == Flaw::Ammo);
            assert_eq!(world.players[0].ammo, world.room(0));
            assert_eq!(world.players[0].share(Flaw::Speed) < 1.0, quirk.flaw == Flaw::Speed);

            world.swap_weapon(0);
            assert_eq!(world.players[0].quirk(), None);
            world.players[0].equip(WeaponType::Ion);
            assert_eq!(world.players[0].quirk(), None);
        }
    }

    #[test]
    fn mutations_change_what_enemies_do() {
        let mut forking: World = world_under(Rule::Darkness, &[Mutation::Forking]);
        add_enemy(&mut forking, EnemyKind::Pylon, center() + Vec2::splat(700.0));
        forking.bullets.push(Bullet {
            forks: 1,
            ..Bullet::hostile(Vec2::new(300.0, 900.0), Vec2::X * 100.0, 10.0)
        });
        for _ in 0..40 {
            forking.step(DT, &PlayerInput::default());
        }
        assert_eq!(forking.bullets.len(), 2);
        assert!(forking.bullets.iter().all(|b: &Bullet| b.damage < 10.0 && b.forks == 0));

        let mut volatile: World = world_under(Rule::Darkness, &[Mutation::Volatile]);
        add_enemy(&mut volatile, EnemyKind::Skitter, center() + Vec2::X * 40.0);
        add_enemy(&mut volatile, EnemyKind::Pylon, center() + Vec2::splat(700.0));
        volatile.enemies[0].health = 0.0;
        let health: f32 = volatile.players[0].health;
        volatile.step(DT, &PlayerInput::default());
        assert!(volatile.hazards.len() == 1 && volatile.players[0].health == health);
        for _ in 0..60 {
            volatile.step(DT, &PlayerInput::default());
        }
        assert!(volatile.players[0].health < health);

        let mut regrowth: World = world_under(Rule::Darkness, &[Mutation::Regrowth]);
        for kind in [EnemyKind::Behemoth, EnemyKind::Behemoth, EnemyKind::Pylon] {
            let x: f32 = 400.0 + 100.0 * regrowth.enemies.len() as f32;
            add_enemy(&mut regrowth, kind, center() + Vec2::new(x, 500.0));
        }
        regrowth.demo = true;
        regrowth.enemies.iter_mut().for_each(|e: &mut Enemy| e.health *= 0.5);
        regrowth.enemies[1].burn = 60.0;
        let before: Vec<f32> = regrowth.enemies.iter().map(|e: &Enemy| e.health).collect();
        for _ in 0..240 {
            regrowth.step(DT, &PlayerInput::default());
        }
        let healed: Vec<bool> = (0..3).map(|i: usize| regrowth.enemies[i].health > before[i]).collect();
        assert_eq!(healed, vec![true, false, false]);

        let chased = |mutations: &[Mutation]| -> f32 {
            let mut world: World = world_under(Rule::Darkness, mutations);
            add_enemy(&mut world, EnemyKind::Skitter, center() + Vec2::X * 500.0);
            for _ in 0..40 {
                world.step(DT, &PlayerInput::default());
            }
            world.enemies[0].pos.x
        };
        assert!(chased(&[Mutation::Frenzy]) < chased(&[]) - 5.0);
    }

    #[test]
    fn late_campaign_bosses_are_tougher_and_wild_ones_with_many_moves_softer() {
        assert_eq!(boss_health(false, 10, 2), 1.0);
        assert_eq!(boss_health(false, 15, 1), LATE_BOSS.1);
        assert_eq!(boss_health(false, FINAL_WAVE, 3), LATE_BOSS.1);
        assert_eq!(boss_health(true, 26, 3), 1.0);
        assert_eq!(boss_health(true, 30, 1), 1.0);
        assert_eq!(boss_health(true, 30, 2), WILD_BOSS.1);

        let mut world: World = World::new(3, Ship::Vanguard, 15);
        world.enemies.clear();
        world.spawn(EnemyKind::Reaper, center());
        let reaper: &Enemy = world
            .enemies
            .iter()
            .find(|e: &&Enemy| e.kind == EnemyKind::Reaper)
            .unwrap();
        let plain: Enemy = Enemy::new(0, EnemyKind::Reaper, center(), 15, &mut Rng::new(1));
        assert!((reaper.max_health / plain.max_health - LATE_BOSS.1).abs() < 1e-3);
    }

    #[test]
    fn a_boss_pays_a_relic_about_half_the_time_and_then_no_altar_is_offered() {
        let mut world: World = World::new(7, Ship::Vanguard, 5);
        let paid: usize = (0..1000).filter(|_: &i32| world.roll_boss_relic()).count();
        assert!((400..600).contains(&paid), "{paid} of 1000");

        while !world.roll_boss_relic() {}
        for _ in 0..40 {
            let ways: [Sector; 2] = world.routes();
            assert!(ways.iter().all(|s: &Sector| s.stop != Some(Stop::Altar)));
        }
        world.start_wave(6);
        assert!(!world.boss_relic);
    }

    #[test]
    fn weapons_turn_up_late_one_at_a_time_and_never_carry_over() {
        let mut world: World = empty_world();
        world.start_wave(2);
        world.queue.clear();
        let weapons = |world: &World| -> usize {
            world
                .pickups
                .iter()
                .filter(|p: &&Pickup| matches!(p.kind, PickupKind::Weapon(_)))
                .count()
        };
        let mut first: Option<f32> = None;
        for step in 0..(200.0 / DT) as usize {
            world.step(DT, &PlayerInput::default());
            assert!(weapons(&world) <= 1);
            if first.is_none() && weapons(&world) == 1 {
                first = Some(step as f32 * DT);
            }
        }
        assert!(first.is_some_and(|t: f32| t >= FIRST_WEAPON_PICKUP - 1.0), "{first:?}");

        world.start_wave(3);
        assert_eq!(weapons(&world), 0);
    }

    #[test]
    fn a_long_run_in_every_ship_stays_sane_and_always_progresses() {
        for (seed, ship) in Ship::ALL.into_iter().enumerate() {
            let mut world: World = World::new(seed as u64, ship, 1);
            world.demo = true;
            let mut armed: usize = 0;

            for dt in [DT, 1.0 / 30.0, 1.0 / 144.0].into_iter().cycle().take(400_000) {
                world.step(dt, &world.autopilot(0));
                world.cues.clear();
                assert_sane(&world);
                assert!(world.wave_time < 360.0, "{ship:?} stuck on wave {}", world.wave);

                if world.players[0].special.is_none() {
                    armed += 1;
                    world.players[0].equip(WeaponType::PICKUPS[armed % WeaponType::PICKUPS.len()]);
                }
                if world.wave_cleared() {
                    world.finish_wave();
                    reward(&mut world, |_: &Card| true);
                    world.start_wave(world.wave + 1);
                }
                if world.wave > FINAL_WAVE + 1 {
                    break;
                }
            }

            assert!(world.wave > FINAL_WAVE, "{ship:?} only reached wave {}", world.wave);
            assert!(armed > WeaponType::PICKUPS.len());
        }
    }

    #[test]
    fn nothing_hurts_once_the_wave_is_cleared() {
        let mut world: World = empty_world();
        world.asteroids.push(Asteroid {
            pos:   world.players[0].pos,
            timer: 0.5,
        });
        world
            .bullets
            .push(Bullet::hostile(world.players[0].pos, Vec2::ZERO, 50.0));
        world.step(DT, &PlayerInput::default());
        let after: f32 = world.players[0].health;

        for _ in 0..120 {
            world.step(DT, &PlayerInput::default());
            world.players[0].invulnerable = 0.0;
            assert!(!world.hurt_player(0, 50.0));
        }
        assert_eq!(world.players[0].health, after);
        assert!(world.asteroids.is_empty());
    }

    #[test]
    fn the_game_is_won_only_by_clearing_the_final_wave() {
        for (wave, won) in [(FINAL_WAVE - 1, false), (FINAL_WAVE, true), (FINAL_WAVE + 1, false)] {
            let mut world: World = World::new(1, Ship::Vanguard, wave);
            assert!(!world.victorious());
            world.queue.clear();
            for _ in 0..240 {
                world.step(DT, &PlayerInput::default());
            }
            assert_eq!(world.victorious(), won, "wave {wave}");
        }
    }

    fn crew_of_two() -> World {
        let mut world: World = World::crew(1, &[Ship::Vanguard, Ship::Phantom], 1);
        world.queue.clear();
        world.arena = Arena::open();
        world.players[0].pos = center() - Vec2::X * 600.0;
        world.players[1].pos = center() + Vec2::X * 600.0;
        world.flow = FlowField::toward(&world.arena, &world.ships());
        world
    }

    fn idle_crew(world: &mut World, steps: usize) {
        let inputs: [PlayerInput; 2] = [PlayerInput::default(), PlayerInput::default()];
        for _ in 0..steps {
            world.step_crew(DT, &inputs);
        }
    }

    #[test]
    fn enemies_go_for_the_nearest_ship() {
        let mut world: World = crew_of_two();
        let near: Vec2 = world.players[1].pos;
        add_enemy(&mut world, EnemyKind::Skitter, near - Vec2::X * 300.0);
        idle_crew(&mut world, 30);
        assert!((world.enemies[0].pos - near).length() < 290.0);
    }

    #[test]
    fn a_hit_is_credited_to_the_ship_that_fired() {
        let mut world: World = crew_of_two();
        let ship: Vec2 = world.players[1].pos;
        add_enemy(&mut world, EnemyKind::Behemoth, ship + Vec2::Y * 200.0);
        let shot: Bullet = world.plain_shot(1, WeaponType::Pulse, ship, Vec2::Y);
        assert_eq!(shot.owner, 1);
        world.bullets.push(shot);
        idle_crew(&mut world, 30);
        assert_eq!(world.enemies[0].slayer, 1);
        assert!(world.enemies[0].health < world.enemies[0].max_health);
    }

    #[test]
    fn a_pickup_goes_to_whoever_touches_it() {
        let mut world: World = crew_of_two();
        world.pickups.push(Pickup {
            pos:   world.players[1].pos,
            kind:  PickupKind::Weapon(WeaponType::Ion),
            quirk: None,
            life:  5.0,
        });
        idle_crew(&mut world, 1);
        assert_eq!(world.players[1].special, Some(WeaponType::Ion));
        assert_eq!(world.players[0].special, None);
    }

    #[test]
    fn a_wreck_comes_back_only_while_an_ally_stays_by_it() {
        let mut world: World = crew_of_two();
        world.players[1].health = 0.0;
        assert!(!world.all_down());

        idle_crew(&mut world, (REVIVE_TIME * 1.5 / DT) as usize);
        assert!(!world.players[1].alive());

        world.players[0].pos = world.players[1].pos - Vec2::X * (REVIVE_RADIUS / 2.0);
        idle_crew(&mut world, (REVIVE_TIME * 0.5 / DT) as usize);
        assert!(!world.players[1].alive() && world.revival(1) > 0.4);
        idle_crew(&mut world, (REVIVE_TIME * 0.6 / DT) as usize);
        let max: f32 = world.players[1].loadout.max_health();
        assert!((world.players[1].health - max * REVIVE_HEALTH).abs() < 1e-3);
        assert_eq!(world.players[0].stats.rescued, vec![1]);
        assert!(world.players[1].stats.rescued.is_empty());

        world.players[0].health = 0.0;
        world.players[1].health = 0.0;
        assert!(world.all_down());
    }

    /// A sandbox with a boss of that `kind` making `attack` only and not
    /// guarding itself, the ship some way off.
    fn facing(kind: EnemyKind, attack: Attack) -> World {
        let mut world: World = World::sandbox(4, Ship::Vanguard);
        world.arena = Arena::open();
        world.players[0].pos = center();
        world.demo = false;
        world.summon(kind, (None, Some(attack)));
        let boss: usize = world
            .enemies
            .iter()
            .position(|e: &Enemy| e.kind == kind)
            .expect("no boss");
        world.enemies.swap(0, boss);
        world.enemies.truncate(1);
        world.enemies[0].pos = center() + Vec2::X * 420.0;
        world.enemies[0].guard = None;
        world
    }

    #[test]
    fn every_move_warns_lands_and_ends() {
        for attack in Attack::ALL {
            let mut world: World = facing(EnemyKind::Warden, attack);
            let (mut warned, mut ended, mut most): (bool, bool, usize) = (false, false, 0);
            for _ in 0..(12.0 / DT) as usize {
                world.players[0].health = world.players[0].loadout.max_health();
                world.step(DT, &PlayerInput::default());
                let hostile: usize = world.bullets.iter().filter(|b: &&Bullet| !b.friendly).count();
                let called: usize = world.enemies.len() - 1;
                let laid: usize = world.hazards.len() + world.clouds.len() + world.zones.len() + world.mines.len();
                most = most.max(hostile + laid + called);
                match world.enemies[0].cast {
                    Some(cast) if cast.attack == attack => warned = true,
                    None if warned => ended = true,
                    _ => {}
                }
                if ended {
                    break;
                }
            }
            assert!(warned && ended, "{attack:?} warned {warned} ended {ended}");
            assert!(most > 0 || attack == Attack::Pull, "{attack:?} did nothing");
        }
    }

    #[test]
    fn a_wall_of_fire_burns_a_ship_only_as_it_goes_over_it_and_never_in_a_dome() {
        for sheltered in [false, true] {
            let mut world: World = World::sandbox(4, Ship::Vanguard);
            world.demo = false;
            world.summon(EnemyKind::Behemoth, (None, None));
            world.enemies[0].pos = Vec2::splat(CELL);
            let ship: Vec2 = world.players[0].pos;
            if sheltered {
                world.zones.push(ship);
            }
            world.sweeps.push((ship + Vec2::X * 600.0, 0.0));
            let mut burnt_at: Option<f32> = None;
            for _ in 0..(2.0 / DT) as usize {
                world.players[0].pos = ship;
                world.step(DT, &PlayerInput::default());
                if burnt_at.is_none() && world.players[0].stats.taken > 0.0 {
                    burnt_at = world.sweeps.first().map(|&(_, reach): &(Vec2, f32)| reach);
                }
            }
            match burnt_at {
                Some(reach) => assert!(!sheltered && (600.0..700.0).contains(&reach), "{reach}"),
                None => assert!(sheltered, "the fire went by"),
            }
            assert!(world.sweeps.is_empty() || world.sweeps[0].1 > 600.0);
        }
    }

    #[test]
    fn a_jet_of_plasma_burns_what_is_along_it_and_nothing_beside_it() {
        for (aside, burnt) in [(0.0, true), (std::f32::consts::FRAC_PI_2, false)] {
            let mut world: World = facing(EnemyKind::Warden, Attack::Spiral);
            world.summon(EnemyKind::Behemoth, (None, None));
            world.enemies[1].pos = Vec2::splat(CELL);
            let gap: Vec2 = world.players[0].pos - world.enemies[0].pos;
            world.players[0].pos = world.enemies[0].pos + from_angle(gap.y.atan2(gap.x) + aside) * 300.0;
            world.enemies[0].cast = Some(Cast {
                attack: Attack::Spiral,
                left:   2.0,
                active: true,
                facing: gap.y.atan2(gap.x) - crate::boss::JET_SPIN,
            });
            world.players[0].invulnerable = 0.0;
            world.step(DT, &PlayerInput::default());
            assert_eq!(world.players[0].stats.taken > 0.0, burnt, "aside {aside}");
        }
    }

    #[test]
    fn a_leaping_boss_is_out_of_reach_in_the_air_and_lands_on_the_ship() {
        let mut world: World = facing(EnemyKind::Warden, Attack::Slam);
        let ship: Vec2 = world.players[0].pos;
        let mut aloft: bool = false;
        for _ in 0..(12.0 / DT) as usize {
            world.players[0].pos = ship;
            world.players[0].invulnerable = 0.0;
            world.step(DT, &PlayerInput::default());
            if world.enemies[0].airborne() && !aloft {
                aloft = true;
                let before: f32 = world.enemies[0].health;
                world.bullets.push(Bullet {
                    damage: 50.0,
                    ..Bullet::new(WeaponType::Pulse, world.enemies[0].pos, Vec2::ZERO)
                });
                world.step_combat(DT, false);
                assert_eq!(world.enemies[0].health, before, "hit in the air");
            }
            if aloft && world.enemies[0].cast.is_none() {
                break;
            }
        }
        assert!(aloft, "never leapt");
        assert!((world.enemies[0].pos - ship).length() < SLAM_RADIUS, "landed far off");
        assert!(world.players[0].stats.taken > 0.0, "the landing hurt nobody");
    }

    #[test]
    fn a_diving_leviathan_comes_up_under_the_ship_inside_the_map() {
        let mut world: World = facing(EnemyKind::Leviathan, Attack::Dive);
        let ship: Vec2 = world.players[0].pos;
        let mut dove: bool = false;
        for _ in 0..(12.0 / DT) as usize {
            world.players[0].pos = ship;
            world.players[0].health = world.players[0].loadout.max_health();
            world.step(DT, &PlayerInput::default());
            dove |= world.enemies[0].airborne();
            if dove && world.enemies[0].cast.is_none() {
                break;
            }
        }
        let head: Vec2 = world.enemies[0].pos;
        assert!(dove, "never dove");
        assert!(
            (head - ship).length() < SURFACE_BLAST,
            "came up at {head:?}, the ship at {ship:?}"
        );
        let edge: Vec2 = crate::common::ARENA_SIZE;
        assert!((0.0..=edge.x).contains(&head.x) && (0.0..=edge.y).contains(&head.y));
    }

    #[test]
    fn a_leviathan_breathes_out_of_its_mouth_at_the_ship_it_turned_to() {
        let mut world: World = facing(EnemyKind::Leviathan, Attack::Breath);
        let ship: Vec2 = world.players[0].pos + Vec2::new(-150.0, 300.0);
        let lair: Vec2 = world.enemies[0].pos;
        let off =
            |a: f32, b: f32| -> f32 { ((a - b + std::f32::consts::PI).rem_euclid(TAU) - std::f32::consts::PI).abs() };
        let mut worst: Option<f32> = None;
        for _ in 0..(12.0 / DT) as usize {
            if world.enemies[0].cast.is_none() {
                let back: Vec2 = (ship - lair).normalise() * crate::enemy::SEGMENT_GAP;
                world.enemies[0].pos = lair;
                for (k, piece) in world.enemies[0].trail.iter_mut().enumerate() {
                    *piece = lair + back * (k + 1) as f32;
                }
            }
            world.players[0].pos = ship;
            world.players[0].health = world.players[0].loadout.max_health();
            world.step(DT, &PlayerInput::default());
            let leviathan: &Enemy = &world.enemies[0];
            let Some(cast) = leviathan.cast.filter(|c: &Cast| c.active && c.attack == Attack::Breath) else {
                if worst.is_some() {
                    break;
                }
                continue;
            };
            let (_, breath): (Vec2, f32) = leviathan.jets()[0];
            if worst.is_none() {
                let toward: Vec2 = ship - leviathan.pos;
                assert!(off(cast.facing, toward.y.atan2(toward.x)) < 0.2, "breathed away from the ship");
            }
            let neck: Vec2 = leviathan.pos - leviathan.trail[0];
            let out: f32 = off(breath, neck.y.atan2(neck.x));
            worst = Some(worst.map_or(out, |w: f32| w.max(out)));
        }
        let worst: f32 = worst.expect("never breathed");
        assert!(worst < 0.5, "breathed {worst} radians off the way its head faced");
    }

    #[test]
    fn a_coiling_leviathan_always_leaves_a_way_out() {
        let mut world: World = facing(EnemyKind::Leviathan, Attack::Coil);
        let ship: Vec2 = world.players[0].pos;
        let mut tightest: Option<f32> = None;
        for _ in 0..(12.0 / DT) as usize {
            world.players[0].pos = ship;
            world.players[0].health = world.players[0].loadout.max_health();
            world.step(DT, &PlayerInput::default());
            let leviathan: &Enemy = &world.enemies[0];
            let Some(cast) = leviathan.cast.filter(|c: &Cast| c.active && c.attack == Attack::Coil) else {
                continue;
            };
            let mut bearings: Vec<f32> = std::iter::once(leviathan.pos)
                .chain(leviathan.trail.iter().copied())
                .map(|p: Vec2| (p - leviathan.mark).y.atan2((p - leviathan.mark).x).rem_euclid(TAU))
                .collect();
            bearings.sort_by(f32::total_cmp);
            let widest: f32 = bearings
                .windows(2)
                .map(|w: &[f32]| w[1] - w[0])
                .fold(TAU - bearings[bearings.len() - 1] + bearings[0], f32::max);
            if cast.progress() > 0.8 {
                tightest = Some(tightest.map_or(widest, |t: f32| t.min(widest)));
            }
        }
        let gap: f32 = tightest.expect("never coiled");
        assert!(gap * 120.0 > PLAYER_SIZE * 2.0, "the coil closed to {gap} radians");
    }

    #[test]
    fn a_leviathan_goes_up_a_piece_at_a_time_from_its_tail() {
        let mut world: World = World::sandbox(4, Ship::Vanguard);
        world.demo = true;
        world.summon(EnemyKind::Leviathan, (None, None));
        world.step(DT, &PlayerInput::default());
        let pieces: usize = world.enemies[0].trail.len();
        world.enemies[0].health = 0.0;
        world.step(DT, &PlayerInput::default());
        let mut shrank: bool = false;
        while let Some(husk) = world.husks.first() {
            shrank |= husk.trail.len() < pieces;
            world.step(DT, &PlayerInput::default());
        }
        assert!(shrank, "its body never went up");
        assert!(world.enemies.is_empty());
    }

    #[test]
    fn a_twin_down_alone_comes_back_but_not_if_both_go_down_together() {
        let mut world: World = World::sandbox(4, Ship::Vanguard);
        world.demo = true;
        world.summon(EnemyKind::Twin, (None, None));
        let twins = |w: &World| -> usize { w.enemies.iter().filter(|e: &&Enemy| e.kind == EnemyKind::Twin).count() };
        assert_eq!(twins(&world), 2);

        world.enemies[0].health = 0.0;
        world.step(DT, &PlayerInput::default());
        assert_eq!((twins(&world), world.revivals.len()), (1, 1));
        assert!(world.husks.is_empty());
        for _ in 0..((TWIN_REVIVAL + 0.5) / DT) as usize {
            world.step(DT, &PlayerInput::default());
        }
        assert_eq!((twins(&world), world.revivals.len()), (2, 0));

        for twin in world
            .enemies
            .iter_mut()
            .filter(|e: &&mut Enemy| e.kind == EnemyKind::Twin)
        {
            twin.health = 0.0;
        }
        for _ in 0..((TWIN_REVIVAL + 0.5) / DT) as usize {
            world.step(DT, &PlayerInput::default());
        }
        assert_eq!((twins(&world), world.revivals.len()), (0, 0));
    }

    #[test]
    fn a_leviathan_is_hurt_only_in_its_head_and_its_tail() {
        let mut world: World = World::sandbox(4, Ship::Vanguard);
        world.demo = true;
        world.summon(EnemyKind::Leviathan, (None, None));
        world.step(DT, &PlayerInput::default());
        let shot_at = |world: &mut World, piece: Option<usize>| -> f32 {
            let leviathan: &Enemy = &world.enemies[0];
            let pos: Vec2 = piece.map_or(leviathan.pos, |k: usize| leviathan.trail[k]);
            let before: f32 = leviathan.health;
            world.bullets.clear();
            world.bullets.push(Bullet {
                damage: 10.0,
                ..Bullet::new(WeaponType::Pulse, pos, Vec2::ZERO)
            });
            world.step_combat(DT, false);
            before - world.enemies[0].health
        };
        let last: usize = world.enemies[0].trail.len() - 1;
        assert!(shot_at(&mut world, None) > 0.0);
        assert_eq!(shot_at(&mut world, Some(last / 2)), 0.0);
        assert!(shot_at(&mut world, Some(last)) > 0.0);
    }

    /// A quiet wave of `event`, nothing in it but what the event brings.
    fn eventful(event: WaveEvent) -> World {
        let mut world: World = empty_world();
        world.demo = true;
        world.event = event;
        world.lay_event();
        world
    }

    #[test]
    fn an_ambush_springs_all_around_a_ship() {
        let mut world: World = eventful(WaveEvent::Ambush);
        let ship: Vec2 = world.players[0].pos;
        for _ in 0..30 {
            world.open_portal(EnemyKind::Skitter);
        }
        let close: usize = world
            .portals
            .iter()
            .filter(|p: &&Portal| ((p.pos - ship).length() - AMBUSH_RING).abs() < 1.0)
            .count();
        assert!(close > 20, "{close} of 30 close by");
    }

    #[test]
    fn a_bounty_runs_pays_out_when_caught_and_gets_away_when_not() {
        let mut world: World = eventful(WaveEvent::Hunt);
        let quarry: &Enemy = world.enemies.iter().find(|e: &&Enemy| e.quarry).expect("no bounty");
        assert!(quarry.elite);
        let id: u32 = quarry.id;
        let away = |w: &World| -> f32 {
            w.enemies
                .iter()
                .find(|e: &&Enemy| e.id == id)
                .map_or(0.0, |e: &Enemy| (e.pos - w.players[0].pos).length())
        };
        world.enemies.iter_mut().find(|e: &&mut Enemy| e.id == id).unwrap().pos =
            world.players[0].pos + Vec2::X * 200.0;
        let start: f32 = away(&world);
        for _ in 0..60 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(away(&world) > start, "{start} {}", away(&world));

        let score: u32 = world.score;
        world
            .enemies
            .iter_mut()
            .find(|e: &&mut Enemy| e.id == id)
            .unwrap()
            .health = 0.0;
        world.step(DT, &PlayerInput::default());
        assert!(world.score >= score + BOUNTY);
        assert!(
            world
                .pickups
                .iter()
                .any(|p: &Pickup| matches!(p.kind, PickupKind::Weapon(_)))
        );
        assert_eq!(world.hunt_timer, 0.0);

        let mut world: World = eventful(WaveEvent::Hunt);
        for _ in 0..((HUNT_TIME + 1.0) / DT) as usize {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.enemies.iter().all(|e: &Enemy| !e.quarry));
    }

    #[test]
    fn a_beacon_wears_down_falls_or_pays_off_if_it_stands() {
        let mut world: World = eventful(WaveEvent::Escort);
        let pos: Vec2 = world.beacon.as_ref().expect("no beacon").pos;
        let full: f32 = world.beacon.as_ref().unwrap().health;
        add_enemy(&mut world, EnemyKind::Behemoth, pos);
        for _ in 0..30 {
            world.enemies[0].pos = pos;
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.beacon.as_ref().unwrap().health < full);
        world.beacon.as_mut().unwrap().health = 0.1;
        world.enemies[0].pos = pos;
        world.step(DT, &PlayerInput::default());
        assert!(world.beacon.is_none());

        let mut world: World = eventful(WaveEvent::Escort);
        let score: u32 = world.score;
        world.step(DT, &PlayerInput::default());
        assert!(world.beacon.is_none() && world.score >= score + BEACON_BONUS);
    }

    #[test]
    fn copies_burst_at_a_touch_for_nothing_and_pillars_stand_then_crumble() {
        let mut world: World = facing(EnemyKind::Overlord, Attack::Clones);
        world.demo = true;
        while world.enemies.len() < 3 {
            world.step(DT, &PlayerInput::default());
            world.enemies.retain(|e: &Enemy| e.kind != EnemyKind::Pylon);
        }
        let copies: Vec<u32> = world
            .enemies
            .iter()
            .filter(|e: &&Enemy| e.illusion)
            .map(|e: &Enemy| e.id)
            .collect();
        assert_eq!(copies.len(), 2);
        while !world.bullets.iter().any(|b: &Bullet| !b.friendly && b.damage == 0.0) {
            world.step(DT, &PlayerInput::default());
            assert!(world.wave_time < 30.0, "the copies never fired");
        }
        let score: u32 = world.score;
        world
            .enemies
            .iter_mut()
            .find(|e: &&mut Enemy| e.illusion)
            .unwrap()
            .health = 0.0;
        world.step(DT, &PlayerInput::default());
        assert_eq!(world.score, score);
        assert_eq!(world.enemies.iter().filter(|e: &&Enemy| e.illusion).count(), 1);

        let mut world: World = facing(EnemyKind::Overlord, Attack::Walls);
        world.demo = true;
        while !world.enemies.iter().any(|e: &Enemy| e.barrier) {
            world.step(DT, &PlayerInput::default());
        }
        let pillar: &Enemy = world.enemies.iter().find(|e: &&Enemy| e.barrier).unwrap();
        let (id, pos): (u32, Vec2) = (pillar.id, pillar.pos);
        assert!(
            !world
                .enemies
                .iter_mut()
                .find(|e: &&mut Enemy| e.id == id)
                .unwrap()
                .hurt(50.0, pos + Vec2::X)
        );
        for _ in 0..(7.0 / DT) as usize {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.enemies.iter().all(|e: &Enemy| e.id != id));
    }

    /// A quiet open map for `ship` holding `relic`, with nothing else in it.
    fn holding(ship: Ship, relic: Relic) -> World {
        let mut world: World = World::sandbox(6, ship);
        world.arena = Arena::open();
        world.players[0].pos = center();
        world.players[0].energy = 1.0;
        assert!(world.take_relic(0, relic));
        world
    }

    fn boosting(dir: Vec2) -> PlayerInput {
        PlayerInput {
            direction: dir,
            ability: true,
            ..PlayerInput::default()
        }
    }

    #[test]
    fn a_vanguard_s_relics_leave_fire_and_wipe_shots_out() {
        let mut world: World = holding(Ship::Vanguard, Relic::CometTrail);
        for _ in 0..20 {
            world.step(DT, &boosting(Vec2::X));
        }
        assert!(!world.embers.is_empty());
        let spot: Vec2 = world.embers[0].0;
        add_enemy(&mut world, EnemyKind::Behemoth, spot);
        let full: f32 = world.enemies[0].health;
        world.step_embers(0.1);
        assert!(world.enemies[0].health < full);

        let mut world: World = holding(Ship::Vanguard, Relic::Slipstream);
        world.step(DT, &boosting(Vec2::X));
        let near: Vec2 = world.players[0].pos + Vec2::Y * 20.0;
        world.bullets.push(Bullet::hostile(near, Vec2::ZERO, 10.0));
        world.step(DT, &boosting(Vec2::X));
        assert!(world.bullets.iter().all(|b: &Bullet| b.friendly));
    }

    #[test]
    fn a_bulwark_s_relics_cover_allies_and_stun() {
        for (relic, caught) in [(Relic::Bastion, true), (Relic::Shockplate, false)] {
            let mut world: World = holding(Ship::Bulwark, relic);
            world.step(DT, &boosting(Vec2::ZERO));
            let far: Vec2 = world.players[0].pos + Vec2::X * (GUARD_RADIUS * 1.8);
            world.bullets.push(Bullet::hostile(far, Vec2::ZERO, 10.0));
            world.step(DT, &boosting(Vec2::ZERO));
            assert_eq!(world.bullets.iter().all(|b: &Bullet| b.friendly), caught, "{relic:?}");
        }

        let mut world: World = holding(Ship::Bulwark, Relic::Shockplate);
        let spot: Vec2 = world.players[0].pos + Vec2::X * 40.0;
        add_enemy(&mut world, EnemyKind::Behemoth, spot);
        world.enemies[0].health = 1e6;
        world.step(DT, &boosting(Vec2::ZERO));
        world.step(DT, &boosting(Vec2::ZERO));
        assert!(world.enemies[0].stun > 0.0);
    }

    #[test]
    fn a_phantom_s_relics_tear_through_and_warp_again_for_free() {
        let mut world: World = holding(Ship::Phantom, Relic::Rift);
        let spot: Vec2 = world.players[0].pos + Vec2::X * 120.0;
        add_enemy(&mut world, EnemyKind::Behemoth, spot);
        world.enemies[0].health = 1e6;
        world.step(DT, &boosting(Vec2::X));
        assert!(world.enemies[0].health < 1e6);

        let mut world: World = holding(Ship::Phantom, Relic::Echo);
        world.step(DT, &boosting(Vec2::X));
        let spent: f32 = world.players[0].energy;
        let start: Vec2 = world.players[0].pos;
        world.step(DT, &PlayerInput::default());
        world.step(DT, &boosting(Vec2::Y));
        assert!(world.players[0].pos != start);
        assert!(world.players[0].energy >= spent);
    }

    #[test]
    fn relics_for_any_ship_do_what_they_say() {
        let mut world: World = holding(Ship::Vanguard, Relic::Graviton);
        world.players[0].charge = 1.0;
        let start: Vec2 = world.players[0].pos;
        world.release_charge(0);
        let mixed: Rgb = (255 / 2 + 235 / 2, 255 / 2 + 110 / 2, 120 / 2 + 255 / 2);
        assert!(
            world
                .bullets
                .iter()
                .any(|b: &Bullet| b.charged && b.tint == Some(mixed))
        );
        for _ in 0..90 {
            world.step(DT, &PlayerInput::default());
        }
        let well: &Bullet = world.bullets.iter().find(|b: &&Bullet| b.well).unwrap();
        assert!(((well.pos - start).length() - GRAVITON_AHEAD).abs() < 30.0 && well.vel.length() < 20.0);

        let mut world: World = holding(Ship::Vanguard, Relic::ScrapShield);
        let pickup: Pickup = Pickup {
            pos:   world.players[0].pos,
            kind:  PickupKind::Heal,
            life:  5.0,
            quirk: None,
        };
        world.collect(0, &pickup);
        assert!(world.players[0].aegis);

        let mut world: World = holding(Ship::Vanguard, Relic::Bloodlust);
        let spot: Vec2 = world.players[0].pos + Vec2::X * 500.0;
        add_enemy(&mut world, EnemyKind::Skitter, spot);
        world.enemies[0].health = 0.0;
        world.step(DT, &PlayerInput::default());
        assert!(world.players[0].rush > 0.0);

        let mut world: World = holding(Ship::Vanguard, Relic::Voltaic);
        let spot: Vec2 = world.players[0].pos + Vec2::X * 200.0;
        add_enemy(&mut world, EnemyKind::Behemoth, spot);
        world.enemies[0].health = 1e6;
        world.players[0].invulnerable = 0.0;
        assert!(world.hurt_player(0, 5.0));
        assert!(world.enemies[0].health < 1e6);

        let mut world: World = crew_of_two();
        world.players[1].pos = world.players[0].pos + Vec2::X * 300.0;
        assert!(world.take_relic(0, Relic::TetherLink));
        let spot: Vec2 = world.players[0].pos + Vec2::X * 150.0;
        add_enemy(&mut world, EnemyKind::Behemoth, spot);
        world.enemies[0].health = 1e6;
        world.step_tethers(0.1);
        assert_eq!(world.tethers(), vec![(0, 1)]);
        assert!(world.enemies[0].health < 1e6);
    }

    #[test]
    fn an_hourglass_stops_enemies_once_a_wave_and_only_low_on_hull() {
        let mut world: World = holding(Ship::Vanguard, Relic::Hourglass);
        world.demo = false;
        let spot: Vec2 = world.players[0].pos + Vec2::X * 500.0;
        add_enemy(&mut world, EnemyKind::Behemoth, spot);
        let full: f32 = world.players[0].loadout.max_health();
        for (health, stops) in [(full, false), (full * 0.4, true), (full * 0.4, false)] {
            world.enemies[0].stun = 0.0;
            world.players[0].health = health;
            world.players[0].invulnerable = 0.0;
            assert!(world.hurt_player(0, full * 0.1));
            assert_eq!(world.enemies[0].stun > 0.0, stops, "at {health}");
        }
    }

    #[test]
    fn shots_bend_away_from_a_lodestone_and_into_a_lightning_rod() {
        let closest = |ship: Ship, relic: Option<Relic>, aside: f32| -> f32 {
            let mut world: World = relic.map_or_else(|| world_with(ship), |r: Relic| holding(ship, r));
            world.demo = true;
            let pos: Vec2 = world.players[0].pos;
            world.players[0].boosting = true;
            world
                .bullets
                .push(Bullet::hostile(pos + Vec2::new(300.0, aside), -Vec2::X * 300.0, 10.0));
            let mut best: f32 = f32::MAX;
            for _ in 0..90 {
                world.bend_shots(0, DT);
                let bullet: &mut Bullet = &mut world.bullets[0];
                bullet.pos += bullet.vel * DT;
                assert!((bullet.vel.length() - 300.0).abs() < 0.1);
                best = best.min((bullet.pos - pos).length());
            }
            best
        };
        assert!(closest(Ship::Vanguard, Some(Relic::Lodestone), 12.0) > closest(Ship::Vanguard, None, 12.0) + 5.0);
        assert!(closest(Ship::Vanguard, Some(Relic::Lodestone), 0.0) < 40.0);
        assert!(closest(Ship::Bulwark, None, 150.0) > 140.0);
        assert!(closest(Ship::Bulwark, Some(Relic::LightningRod), 150.0) < GUARD_RADIUS);
    }

    #[test]
    fn a_hair_trigger_fires_what_is_picked_up_for_nothing() {
        let mut world: World = holding(Ship::Vanguard, Relic::HairTrigger);
        world.players[0].charge = 0.4;
        let pickup = |kind: PickupKind| -> Pickup {
            Pickup {
                pos: center(),
                kind,
                life: 5.0,
                quirk: None,
            }
        };
        world.collect(0, &pickup(PickupKind::Heal));
        assert!(world.bullets.is_empty());
        world.collect(0, &pickup(PickupKind::Weapon(WeaponType::Railgun)));
        assert!(world.bullets.iter().any(|b: &Bullet| b.charged));
        assert_eq!(world.players[0].charge, 0.4);
        assert_eq!(world.players[0].ammo, world.room(0));
        assert_eq!(world.players[0].weapon(), WeaponType::Railgun);
    }

    #[test]
    fn a_soul_lantern_strikes_every_so_many_kills() {
        let mut world: World = holding(Ship::Vanguard, Relic::SoulLantern);
        let ship: Vec2 = world.players[0].pos;
        add_enemy(&mut world, EnemyKind::Behemoth, ship + Vec2::X * 200.0);
        world.enemies[0].health = 1e6;
        for kill in 1..=SOULS {
            assert_eq!(world.enemies[0].health, 1e6, "before kill {kill}");
            add_enemy(&mut world, EnemyKind::Skitter, ship + Vec2::Y * 400.0);
            world.enemies[1].health = 0.0;
            world.resolve_deaths();
        }
        assert!(world.enemies[0].health < 1e6);
    }

    #[test]
    fn an_anchored_ship_pierces_only_while_it_stands_still() {
        let mut world: World = holding(Ship::Vanguard, Relic::Anchor);
        let mut pierce = |direction: Vec2| -> u32 {
            world.bullets.clear();
            world.players[0].shoot_cooldown = 0.0;
            let input: PlayerInput = PlayerInput {
                direction,
                shoot: true,
                ..PlayerInput::default()
            };
            world.step(DT, &input);
            world.bullets[0].pierce
        };
        let moving: u32 = pierce(Vec2::X);
        assert!(pierce(Vec2::ZERO) > moving);
    }

    #[test]
    fn a_satellite_hurts_what_it_touches_as_much_at_any_frame_rate() {
        let hurt = |rate: u32| -> f32 {
            let mut world: World = holding(Ship::Vanguard, Relic::Satellite);
            for _ in 0..rate {
                world.enemies.clear();
                let rock: Vec2 = world.satellite(0).expect("no rock");
                add_enemy(&mut world, EnemyKind::Behemoth, rock);
                world.enemies[0].health = 1e6;
                world.step_satellites(1.0 / rate as f32);
            }
            world.players[0].stats.other
        };
        assert!(hurt(60) > 100.0);
        assert!((hurt(60) - hurt(600)).abs() < hurt(60) * 0.1);
        assert!(world_with(Ship::Vanguard).satellite(0).is_none());
    }

    #[test]
    fn boosting_right_after_a_comet_rides_it_untouchable_until_it_ends() {
        let ride = |tricks: &[Upgrade], wait: usize| -> (f32, bool, bool) {
            let mut world: World = world_with(Ship::Vanguard);
            world.arena = Arena::open();
            world.enemies.clear();
            world.demo = false;
            let start: Vec2 = Vec2::new(500.0, 700.0);
            (world.players[0].pos, world.players[0].facing) = (start, 0.0);
            for trick in tricks {
                world.players[0].loadout.grant(*trick);
            }
            world.players[0].charge = 1.0;
            world.release_charge(0);
            for _ in 0..wait {
                world.step(DT, &PlayerInput::default());
            }
            let (mut rode, mut hurt): (bool, bool) = (false, false);
            for _ in 0..40 {
                world.step(DT, &boosting(Vec2::X));
                if world.players[0].riding {
                    rode = true;
                    hurt |= world.hurt_player(0, 5.0);
                }
            }
            let far: f32 = world.players[0].pos.x - start.x;
            for _ in 0..90 {
                world.step(DT, &PlayerInput::default());
            }
            assert!(!world.players[0].riding);
            (far, rode, hurt)
        };
        let (plain, rider): ((f32, bool, bool), (f32, bool, bool)) = (ride(&[], 2), ride(&[Upgrade::CometRider], 2));
        assert!(
            !plain.1 && rider.1 && !rider.2 && rider.0 > plain.0 + 60.0,
            "{plain:?} {rider:?}"
        );
        assert!(!ride(&[Upgrade::CometRider], 45).1);
    }

    #[test]
    fn a_grudge_grows_with_what_the_shield_stops_and_goes_into_one_shockwave() {
        let mut world: World = world_with(Ship::Bulwark);
        world.players[0].loadout.grant(Upgrade::Grudge);
        world.enemies.clear();
        let strength = |world: &mut World| -> f32 {
            world.bullets.clear();
            world.players[0].charge = 1.0;
            world.release_charge(0);
            world.bullets[0].damage
        };
        let plain: f32 = strength(&mut world);
        world.bullets.clear();
        let pos: Vec2 = world.players[0].pos;
        for _ in 0..40 {
            world
                .bullets
                .push(Bullet::hostile(pos + Vec2::X * 30.0, Vec2::ZERO, 12.0));
        }
        world.step(DT, &boosting(Vec2::ZERO));
        assert_eq!(world.players[0].grudge, 1.0);
        assert!((strength(&mut world) / plain - 2.0).abs() < 1e-3);
        assert!((strength(&mut world) / plain - 1.0).abs() < 1e-3);
    }

    #[test]
    fn a_blackout_has_enemies_go_for_where_a_phantom_warped_from() {
        let heads_back = |tricks: &[Upgrade]| -> bool {
            let mut world: World = world_with(Ship::Phantom);
            world.arena = Arena::open();
            world.players[0].pos = Vec2::new(900.0, 600.0);
            for trick in tricks {
                world.players[0].loadout.grant(*trick);
            }
            world.enemies.clear();
            world.warp(0, Vec2::X);
            add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(1020.0, 600.0));
            let before: f32 = world.enemies[0].pos.x;
            for _ in 0..20 {
                world.step(DT, &PlayerInput::default());
            }
            world.enemies[0].pos.x < before
        };
        assert!(heads_back(&[Upgrade::Blackout]) && !heads_back(&[]));
    }

    #[test]
    fn a_wingman_fires_along_for_a_while() {
        let mut world: World = holding(Ship::Vanguard, Relic::Wingman);
        world.shoot(0);
        let alone: usize = world.bullets.len();
        world.step(DT, &boosting(Vec2::X));
        assert_eq!(world.wings.len(), 1);
        world.bullets.clear();
        world.shoot(0);
        assert_eq!(world.bullets.len(), alone * 2);
        for _ in 0..130 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.wings.is_empty());
    }

    #[test]
    fn an_undertow_drags_enemies_along_a_warp() {
        let dragged = |relic: Relic| -> f32 {
            let mut world: World = holding(Ship::Phantom, relic);
            let spot: Vec2 = world.players[0].pos - Vec2::X * 80.0;
            add_enemy(&mut world, EnemyKind::Skitter, spot);
            world.step(DT, &boosting(Vec2::X));
            for _ in 0..30 {
                world.step(DT, &PlayerInput::default());
            }
            world.enemies[0].pos.x - spot.x
        };
        assert!(dragged(Relic::Undertow) > dragged(Relic::Echo) + 80.0);
    }

    #[test]
    fn a_relic_is_kept_once_and_only_by_its_ship() {
        let mut world: World = World::sandbox(6, Ship::Vanguard);
        assert!(world.take_relic(0, Relic::Bloodlust));
        assert!(!world.take_relic(0, Relic::Bloodlust));
        assert!(!world.take_relic(0, Relic::Echo));
        let offer: Vec<Relic> = world.relics_for(0);
        assert!(offer.iter().all(|r: &Relic| *r != Relic::Bloodlust));
    }

    #[test]
    fn points_make_up_for_relics_once_there_are_none_left() {
        let mut world: World = World::crew(6, &[Ship::Vanguard, Ship::Phantom], 1);
        let before: Vec<u32> = world.players.iter().map(|p: &Player| p.loadout.points).collect();
        for relic in Relic::ALL {
            world.take_relic(0, relic);
        }
        assert!(world.relics_for(0).is_empty() && !world.relics_for(1).is_empty());
        world.make_up_for_relics();
        assert_eq!(world.players[0].loadout.points, before[0] + SPARE_RELIC);
        assert_eq!(world.players[1].loadout.points, before[1]);
    }

    #[test]
    fn the_tip_of_a_leviathans_tail_is_hurt_however_it_guards_its_head() {
        for guard in [Guard::Armor, Guard::Mirror] {
            for side in 0..8 {
                let mut world: World = World::sandbox(3, Ship::Vanguard);
                world.summon(EnemyKind::Leviathan, (Some(guard), None));
                let boss: &mut Enemy = world
                    .enemies
                    .iter_mut()
                    .find(|e: &&mut Enemy| e.kind.is_boss())
                    .unwrap();
                boss.shifting = 0.0;
                boss.turn = side as f32 * TAU / 8.0;
                let tail: Vec2 = *boss.trail.last().unwrap();
                let before: f32 = boss.health;
                assert!(!boss.deflects(tail + Vec2::X * 20.0), "{guard:?}");
                boss.hurt(10.0, tail + Vec2::X * 20.0);
                assert!(boss.health < before, "{guard:?} turned {side}");
            }
        }
    }

    #[test]
    fn bosses_beyond_known_space_are_any_of_them_from_the_first_sector_on() {
        let mut met: Vec<EnemyKind> = Vec::new();
        for seed in 0..40 {
            let mut world: World = World::beyond(seed, Ship::Vanguard);
            world.start_wave(BOSS_EVERY);
            let boss: EnemyKind = world
                .queue
                .iter()
                .copied()
                .find(|k: &EnemyKind| k.is_boss())
                .expect("no boss");
            assert!(world.guard.is_some(), "{boss:?} guards itself its own way");
            if !met.contains(&boss) {
                met.push(boss);
            }
        }
        assert!(met.len() >= 5, "only {met:?}");
    }

    #[test]
    fn poison_canisters_land_on_a_ship_and_ahead_of_it_and_turn_to_gas_there() {
        let mut world: World = facing(EnemyKind::Hive, Attack::Miasma);
        world.players[0].vel = Vec2::new(200.0, 0.0);
        let mut aimed: Vec<Vec2> = Vec::new();
        for _ in 0..(12.0 / DT) as usize {
            world.players[0].health = world.players[0].loadout.max_health();
            world.step(DT, &PlayerInput::default());
            if aimed.is_empty() {
                aimed = world.shells.iter().map(|s: &Shell| s.to).collect();
            } else if world.shells.is_empty() {
                break;
            }
        }
        assert!(aimed.len() >= SHELLS, "{} shells", aimed.len());
        let ship: Vec2 = world.players[0].pos;
        assert!(aimed.iter().any(|to: &Vec2| (*to - ship).length() < CLOUD_RADIUS));
        for to in &aimed {
            assert!(world.clouds.iter().any(|c: &Cloud| c.pos == *to), "no gas at {to:?}");
        }
    }

    #[test]
    fn smog_hurts_those_in_it_and_no_one_else() {
        let mut world: World = crew_of_two();
        world.players[0].invulnerable = 0.0;
        world.players[1].invulnerable = 0.0;
        world.clouds.push(Cloud {
            pos:    world.players[0].pos,
            radius: CLOUD_RADIUS,
            life:   CLOUD_LIFE,
            anchor: u32::MAX,
        });
        idle_crew(&mut world, 30);
        assert!(world.players[0].stats.taken > 0.0);
        assert_eq!(world.players[1].stats.taken, 0.0);
    }

    #[test]
    fn a_pull_draws_ships_in_and_a_cataclysm_sends_fire_out_past_its_safe_spots() {
        let mut world: World = facing(EnemyKind::Warden, Attack::Pull);
        let start: f32 = (world.enemies[0].pos - world.players[0].pos).length();
        let mut closest: f32 = start;
        for _ in 0..(8.0 / DT) as usize {
            world.players[0].health = world.players[0].loadout.max_health();
            world.step(DT, &PlayerInput::default());
            closest = closest.min((world.enemies[0].pos - world.players[0].pos).length());
        }
        assert!(closest < start - 150.0, "{start} {closest}");

        let mut world: World = facing(EnemyKind::Warden, Attack::Cataclysm);
        for _ in 0..(16.0 / DT) as usize {
            world.players[0].health = world.players[0].loadout.max_health();
            world.step(DT, &PlayerInput::default());
            if world.enemies[0].cast.is_none() && world.enemies[0].casts > 0 {
                break;
            }
        }
        assert_eq!(world.sweeps.len(), 1, "no wall of fire went out");
        assert!(!world.zones.is_empty(), "the safe spots went before the fire did");
    }

    #[test]
    fn a_hit_shakes_only_the_screen_of_the_ship_hit() {
        let mut world: World = crew_of_two();
        world.players[1].invulnerable = 0.0;
        assert!(world.hurt_player(1, 10.0));
        assert!(world.players[1].jolt > 0.0);
        assert_eq!(world.players[0].jolt, 0.0);
        assert_eq!(world.fx.shake_offset(1.0), Vec2::ZERO);
    }

    #[test]
    fn a_ship_whose_pilot_left_is_out_of_the_run_for_good() {
        let mut world: World = crew_of_two();
        world.players[1].absent = true;
        world.players[0].pos = world.players[1].pos;
        idle_crew(&mut world, (REVIVE_TIME * 1.5 / DT) as usize);
        assert!(!world.players[1].alive());
        assert_eq!(world.revival(1), 0.0);

        world.finish_wave();
        assert!(!world.players[1].alive());
        assert!(world.ships().len() == 1 && world.nearest_ship(world.players[1].pos) == Some(0));

        world.players[0].health = 0.0;
        assert!(world.all_down());
    }

    #[test]
    fn a_ship_keeps_the_way_its_pilot_steers_for_its_engine() {
        let mut world: World = crew_of_two();
        let left: PlayerInput = PlayerInput {
            direction: Vec2::new(-3.0, 0.0),
            ..PlayerInput::default()
        };
        world.step_crew(DT, &[left, PlayerInput::default()]);
        assert_eq!(world.players[0].thrust, Vec2::new(-1.0, 0.0));
        assert_eq!(world.players[1].thrust, Vec2::ZERO);
    }

    #[test]
    fn a_warp_leaves_its_trail_for_the_crew_to_see() {
        let mut world: World = World::crew(1, &[Ship::Phantom, Ship::Vanguard], 1);
        world.arena = Arena::open();
        world.fx.record();
        world.players[0].energy = 1.0;
        world.warp(0, Vec2::X);
        let warped: bool = world
            .fx
            .take_recorded()
            .iter()
            .any(|fx: &crate::effects::Fx| matches!(fx, crate::effects::Fx::Warp { .. }));
        assert!(warped);
    }

    #[test]
    fn every_wreck_is_back_for_the_next_wave() {
        let mut world: World = crew_of_two();
        world.players[0].health = 0.0;
        world.finish_wave();
        assert!(world.players[0].alive());
    }

    #[test]
    fn each_ship_beyond_the_first_makes_a_wave_bigger_and_tougher() {
        let lone: World = World::new(3, Ship::Vanguard, 4);
        let mut pair: World = World::crew(3, &[Ship::Vanguard, Ship::Bulwark], 4);
        assert!(pair.queue.len() > lone.queue.len());

        let mut solo: World = World::new(3, Ship::Vanguard, 4);
        for world in [&mut solo, &mut pair] {
            world.enemies.clear();
            add_enemy(world, EnemyKind::Pylon, center());
        }
        let ratio: f32 = pair.enemies[0].max_health / solo.enemies[0].max_health;
        assert!((ratio - (1.0 + CREW_HEALTH)).abs() < 1e-4);
    }

    #[test]
    fn the_weapon_in_hand_swaps_and_refills() {
        let mut world: World = empty_world();
        let swap: PlayerInput = PlayerInput {
            swap: true,
            ..PlayerInput::default()
        };
        world.step(DT, &swap);
        assert_eq!(world.players[0].weapon(), WeaponType::Pulse);

        world.players[0].equip(WeaponType::Plasma);
        world.players[0].ammo = 3.0;
        world.step(DT, &swap);
        assert_eq!(world.players[0].weapon(), WeaponType::Pulse);
        world.step(DT, &swap);
        assert_eq!((world.players[0].weapon(), world.players[0].ammo), (WeaponType::Plasma, 3.0));

        world.players[0].equip(WeaponType::Plasma);
        assert_eq!(world.players[0].ammo, WeaponType::Plasma.stats().ammo);
    }

    #[test]
    fn weapons_invested_in_turn_up_more() {
        let mut world: World = empty_world();
        world.players[0].loadout.grant(Upgrade::Stasis);
        let found: usize = (0..600)
            .filter(|_: &i32| world.pick_weapon() == WeaponType::Ion)
            .count();
        assert!((160..290).contains(&found), "{found} out of 600");
    }

    #[test]
    fn a_bulwark_destroys_bullets_rams_and_takes_no_contact_damage() {
        let hold: PlayerInput = PlayerInput {
            ability: true,
            ..PlayerInput::default()
        };
        for reflects in [false, true] {
            let mut world: World = world_with(Ship::Bulwark);
            if reflects {
                world.players[0].loadout.grant(Upgrade::Mirror);
            }
            let pos: Vec2 = world.players[0].pos;
            add_enemy(&mut world, EnemyKind::Behemoth, pos + Vec2::X * 20.0);
            world
                .bullets
                .push(Bullet::hostile(pos + Vec2::Y * 40.0, Vec2::ZERO - Vec2::Y * 100.0, 10.0));
            for _ in 0..10 {
                world.step(DT, &hold);
            }
            assert_eq!(world.players[0].health, Ship::Bulwark.stats().health);
            assert!(world.enemies[0].health < world.enemies[0].max_health);
            assert!(world.bullets.iter().all(|b: &Bullet| b.friendly));
            assert_eq!(!world.bullets.is_empty(), reflects);
        }
    }

    /// A quiet map with a ship that learnt `trick`.
    fn taught(ship: Ship, trick: Upgrade) -> World {
        let mut world: World = world_with(ship);
        world.demo = true;
        world.play(0, Card::Ability(trick));
        assert!(world.players[0].loadout.has(trick));
        world
    }

    #[test]
    fn a_vanguard_s_tricks_refuel_charge_and_end_in_a_ring_of_shots() {
        for (trick, refuels) in [(Upgrade::Refuel, true), (Upgrade::Broadside, false)] {
            let mut world: World = taught(Ship::Vanguard, trick);
            world.step(DT, &boosting(Vec2::X));
            let spot: Vec2 = world.players[0].pos + Vec2::Y * 400.0;
            add_enemy(&mut world, EnemyKind::Skitter, spot);
            world.enemies[0].health = 0.0;
            let before: f32 = world.players[0].energy;
            world.step(DT, &boosting(Vec2::X));
            assert_eq!(world.players[0].energy > before, refuels, "{trick:?}");
        }

        let mut world: World = taught(Ship::Vanguard, Upgrade::Broadside);
        world.step(DT, &boosting(Vec2::X));
        assert!(world.bullets.is_empty());
        world.step(DT, &PlayerInput::default());
        assert_eq!(world.bullets.len(), BROADSIDE_SHOTS);
        world.step(DT, &PlayerInput::default());
        assert_eq!(world.bullets.len(), BROADSIDE_SHOTS);

        let mut world: World = taught(Ship::Vanguard, Upgrade::HotCore);
        for _ in 0..20 {
            world.step(DT, &boosting(Vec2::X));
        }
        assert!(world.players[0].charge > 0.1);
    }

    #[test]
    fn a_bulwark_s_tricks_feed_throw_back_and_hurl() {
        let gained = |learnt: bool| -> f32 {
            let mut world: World = world_with(Ship::Bulwark);
            if learnt {
                world.play(0, Card::Ability(Upgrade::Absorber));
            }
            world.step(DT, &boosting(Vec2::ZERO));
            world.players[0].energy = 0.5;
            for _ in 0..4 {
                let near: Vec2 = world.players[0].pos + Vec2::Y * 30.0;
                world.bullets.push(Bullet::hostile(near, Vec2::ZERO, 10.0));
            }
            world.step(DT, &boosting(Vec2::ZERO));
            world.players[0].energy
        };
        assert!((gained(true) - gained(false) - ABSORBED * 4.0).abs() < 1e-4);

        let mut world: World = taught(Ship::Bulwark, Upgrade::Repulsor);
        let spot: Vec2 = world.players[0].pos + Vec2::X * (REPULSOR_REACH * 0.8);
        add_enemy(&mut world, EnemyKind::Skitter, spot);
        world.step(DT, &boosting(Vec2::ZERO));
        world.step(DT, &PlayerInput::default());
        assert!(world.enemies[0].vel.x > REPULSOR_PUSH * 0.7);

        let mut world: World = taught(Ship::Bulwark, Upgrade::WreckingBall);
        let ship: Vec2 = world.players[0].pos;
        add_enemy(&mut world, EnemyKind::Skitter, ship + Vec2::X * 40.0);
        add_enemy(&mut world, EnemyKind::Behemoth, ship + Vec2::X * 190.0);
        world.enemies[0].health = 1e6;
        let full: f32 = world.enemies[1].health;
        for _ in 0..30 {
            world.step(DT, &boosting(Vec2::ZERO));
        }
        assert!(world.enemies[1].health < full);
    }

    #[test]
    fn a_phantom_s_tricks_cool_it_down_burst_and_feed_on_kills() {
        let mut world: World = taught(Ship::Phantom, Upgrade::ColdJump);
        world.players[0].charge_rest = 5.0;
        world.step(DT, &boosting(Vec2::X));
        assert_eq!(world.players[0].charge_rest, 0.0);

        let mut world: World = taught(Ship::Phantom, Upgrade::NeedleStorm);
        world.step(DT, &boosting(Vec2::X));
        assert_eq!(world.bullets.len(), STORM_NEEDLES);

        for (wait, fed) in [(1, true), (120, false)] {
            let mut world: World = taught(Ship::Phantom, Upgrade::Harvest);
            world.step(DT, &boosting(Vec2::X));
            for _ in 0..wait {
                world.step(DT, &PlayerInput::default());
            }
            world.players[0].energy = 0.3;
            world.players[0].energy_delay = 1.0;
            let spot: Vec2 = world.players[0].pos + Vec2::Y * 400.0;
            add_enemy(&mut world, EnemyKind::Skitter, spot);
            world.enemies[0].health = 0.0;
            world.step(DT, &PlayerInput::default());
            assert_eq!(world.players[0].energy > 0.4, fed, "{wait} steps after");
        }
    }

    #[test]
    fn a_phantom_warps_over_rocks_but_never_into_one() {
        for seed in 0..40 {
            let mut world: World = World::new(seed, Ship::Phantom, 1);
            world.demo = true;
            for step in 0..400 {
                let before: Vec2 = world.players[0].pos;
                let input: PlayerInput = PlayerInput {
                    direction: from_angle(step as f32 * 0.7),
                    ability: step % 2 == 0,
                    ..PlayerInput::default()
                };
                world.players[0].energy = 1.0;
                world.step(DT, &input);
                assert!(!world.arena.blocked(world.players[0].pos, PLAYER_SIZE), "seed {seed}");
                assert!((world.players[0].pos - before).length() < WARP_DISTANCE + 20.0);
            }
        }
    }

    #[test]
    fn a_warp_spends_energy_dodges_and_sets_up_its_upgrades() {
        let mut world: World = world_with(Ship::Phantom);
        for upgrade in [Upgrade::Ambush, Upgrade::Decoy, Upgrade::PhaseShift] {
            world.players[0].loadout.grant(upgrade);
        }
        let start: Vec2 = world.players[0].pos;
        add_enemy(&mut world, EnemyKind::Behemoth, start + Vec2::X * 60.0);
        let jump: PlayerInput = PlayerInput {
            direction: Vec2::ZERO - Vec2::X,
            ability: true,
            ..PlayerInput::default()
        };
        world.step(DT, &jump);
        assert!(world.players[0].pos.x < start.x - WARP_DISTANCE * 0.9);
        assert!(world.players[0].energy < 0.7);
        assert!(world.players[0].invulnerable > 0.4 && world.players[0].ambush > 0.9);

        for _ in 0..60 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.enemies[0].health < world.enemies[0].max_health);
    }

    #[test]
    fn abilities_are_worth_the_same_at_any_frame_rate() {
        for ship in [Ship::Vanguard, Ship::Bulwark] {
            let outcome = |rate: u32| -> (f32, f32) {
                let mut world: World = world_with(ship);
                let pos: Vec2 = world.players[0].pos;
                add_enemy(&mut world, EnemyKind::Warden, pos);
                let hold: PlayerInput = PlayerInput {
                    direction: Vec2::X,
                    ability: true,
                    ..PlayerInput::default()
                };
                for _ in 0..rate / 2 {
                    world.players[0].pos = pos;
                    world.enemies[0].pos = pos;
                    world.players[0].invulnerable = 1.0;
                    world.step(1.0 / rate as f32, &hold);
                }
                (world.players[0].energy, world.enemies[0].max_health - world.enemies[0].health)
            };

            let (slow, fast): ((f32, f32), (f32, f32)) = (outcome(60), outcome(6000));
            assert!((slow.0 - fast.0).abs() < 0.03, "{ship:?} energy {slow:?} {fast:?}");
            assert!((slow.1 - fast.1).abs() <= slow.1 * 0.1, "{ship:?} damage {slow:?} {fast:?}");
        }
    }

    #[test]
    fn a_failsafe_survives_once_per_wave() {
        let mut world: World = empty_world();
        world.players[0].loadout.grant(Upgrade::Failsafe);
        world.players[0].health = 1.0;
        world.hurt_player(0, 9999.0);
        assert!(!world.all_down());

        world.players[0].invulnerable = 0.0;
        world.players[0].health = 1.0;
        world.hurt_player(0, 9999.0);
        assert!(world.all_down());
    }

    #[test]
    fn siphoning_kills_fill_the_charge() {
        let mut world: World = empty_world();
        world.players[0].loadout.grant(Upgrade::Siphon);
        for _ in 0..25 {
            add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(60.0, 60.0));
            world.enemies[0].health = 0.0;
            world.resolve_deaths();
        }
        assert_eq!(world.players[0].charge, 1.0);
    }

    #[test]
    fn there_is_always_somewhere_to_spawn() {
        for seed in 1..=24 {
            let mut world: World = World::new(seed, Ship::Vanguard, 1);
            let cells: Vec<Vec2> = world.arena.cells(false).collect();
            for cell in cells {
                world.players[0].pos = cell;
                let spot: Vec2 = world.free_spot();
                assert!(!world.arena.solid_at(spot));
            }
        }
    }

    #[test]
    fn an_idle_player_dies() {
        let mut world: World = World::new(9, Ship::Vanguard, 1);
        for _ in 0..60 * 60 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.all_down());
        assert_eq!(world.score, 0);
    }

    #[test]
    fn a_boss_dealt_its_last_blow_blows_up_for_a_while_before_the_wave_clears() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Overlord, Vec2::new(900.0, 300.0));
        world.step(DT, &PlayerInput::default());
        for enemy in &mut world.enemies {
            enemy.health = 0.0;
        }
        world.step(DT, &PlayerInput::default());
        assert_eq!(world.husks.len(), 1);

        let mut steps: usize = 0;
        while !world.husks.is_empty() {
            assert!(!world.wave_cleared());
            world.step(DT, &PlayerInput::default());
            steps += 1;
            assert!(steps < 600, "the boss never blew up");
        }
        assert!(steps as f32 * DT > AGONY, "{steps}");
        for _ in 0..240 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.wave_cleared());
    }

    #[test]
    fn a_wave_clears_only_after_its_last_enemy_and_pays_a_point() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(60.0, 60.0));
        for _ in 0..90 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(!world.wave_cleared());

        world.enemies[0].health = 0.0;
        for _ in 0..240 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.wave_cleared());

        world.finish_wave();
        assert_eq!(world.players[0].loadout.points, 1);
        assert!(world.take_upgrade(0, Upgrade::PowerCore));
        assert!(!world.take_upgrade(0, Upgrade::PowerCore));
    }

    #[test]
    fn only_bosses_beyond_known_space_leave_an_ascension_and_merchants_never_sell_one() {
        let rises =
            |hand: &[Card]| -> usize { hand.iter().filter(|c: &&Card| matches!(c, Card::Ascension(_))).count() };
        for seed in 0..40 {
            for (mut world, beyond) in [
                (World::new(seed, Ship::Phantom, 1), false),
                (World::beyond(seed, Ship::Phantom), true),
            ] {
                world.event = WaveEvent::None;
                assert_eq!(rises(&world.deal(0)), 0);
                world.event = WaveEvent::Boss;
                assert_eq!(rises(&world.deal(0)), usize::from(beyond));
                let wares: Vec<Ware> = world.wares(0);
                assert!(!wares.iter().any(|w: &Ware| matches!(w, Ware::Card(Card::Ascension(_)))));
            }
        }
    }

    #[test]
    fn ascensions_multiply_and_keep_piling_up() {
        let mut world: World = World::beyond(3, Ship::Vanguard);
        let damage = |w: &World| -> f32 { w.plain_shot(0, WeaponType::Pulse, center(), Vec2::X).damage };
        world.play(0, Card::Tune(WeaponType::Pulse, crate::deck::Tuning::Damage));
        let (hit, hull): (f32, f32) = (damage(&world), world.players[0].loadout.max_health());
        for _ in 0..10 {
            world.play(0, Card::Ascension(Ascent::Guns));
            world.play(0, Card::Ascension(Ascent::Hull));
        }
        let most: f32 = 1.2_f32.powi(10);
        assert!((damage(&world) / hit - most).abs() < 0.01);
        assert!((world.players[0].loadout.max_health() / hull - most).abs() < 0.01);
        assert!((world.players[0].health - world.players[0].loadout.max_health()).abs() < 0.1);

        let state: crate::upgrade::LoadoutState = (&world.players[0].loadout).into();
        let copy: Loadout = (&state).into();
        assert_eq!(copy.ascended(Ascent::Guns), 10);
        assert_eq!(copy.max_health(), world.players[0].loadout.max_health());
    }

    #[test]
    fn cards_come_with_bosses_and_halfway_to_them() {
        let earned: Vec<u32> = (1..=FINAL_WAVE)
            .filter(|wave: &u32| World::new(1, Ship::Vanguard, *wave).earns_cards())
            .collect();
        assert_eq!(earned, [3, 5, 8, 10, 13, 15, 18, 20, 23, 25]);
    }

    #[test]
    fn no_single_hit_takes_too_much() {
        for wave in [1, 25, 90] {
            for ship in Ship::ALL {
                let mut world: World = world_with(ship);
                world.wave = wave;
                world.hurt_player(0, 9999.0);
                let left: f32 = world.players[0].health / world.players[0].loadout.max_health();
                assert!((left - (1.0 - WORST_HIT)).abs() < 0.001, "{ship:?} kept {left} in wave {wave}");
            }
        }
    }

    #[test]
    fn reinforcements_never_crowd_the_map_past_its_limit() {
        let mut world: World = empty_world();
        world.start_wave(20);
        world.queue.clear();
        add_enemy(&mut world, EnemyKind::Warden, center() + Vec2::X * 400.0);
        while world.enemies.len() < world.max_alive() - 1 {
            let x: f32 = 100.0 + 60.0 * world.enemies.len() as f32;
            add_enemy(&mut world, EnemyKind::Pylon, Vec2::new(x, 100.0));
        }
        for _ in 0..60 * 60 {
            world.players[0].health = world.players[0].loadout.max_health();
            world.step(DT, &PlayerInput::default());
            assert!(world.enemies.len() + world.portals.len() <= world.max_alive());
        }
    }

    #[test]
    fn bosses_beyond_the_campaign_guard_themselves_another_boss_s_way() {
        let mut mixed: Vec<(EnemyKind, Guard)> = Vec::new();
        for seed in 0..800 {
            let known: bool = seed % 4 == 0;
            let mut world: World = if known {
                World::new(seed, Ship::Vanguard, FINAL_WAVE)
            } else {
                World::beyond(seed, Ship::Vanguard)
            };
            world.demo = true;
            world.start_wave(if known {
                FINAL_WAVE
            } else {
                BOSS_EVERY * (1 + seed as u32 % 9)
            });
            let kind: EnemyKind = world.queue.iter().copied().find(|k: &EnemyKind| k.is_boss()).unwrap();
            world.spawn(kind, center() + Vec2::X * 400.0);
            let boss: &Enemy = world.enemies.iter().find(|e: &&Enemy| e.kind.is_boss()).unwrap();

            if known {
                assert_eq!(boss.guard, kind.guard());
                continue;
            }
            let guard: Guard = boss.guard.unwrap();
            let rocky: bool = world.voyage.as_ref().unwrap().sector.shape != Shape::Open;
            assert!(guard.suits(kind, rocky));
            assert_eq!(
                boss.needs_pylons(),
                world.enemies.iter().any(|e: &Enemy| e.kind == EnemyKind::Pylon)
            );
            if !mixed.contains(&(kind, guard)) {
                mixed.push((kind, guard));
            }
        }
        assert_eq!(mixed.len(), 34);
    }

    #[test]
    fn a_boss_takes_its_wards_along_and_patches_up_the_ship() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Overlord, Vec2::new(900.0, 300.0));
        assert_eq!(world.enemies.len(), 1 + PYLONS);
        assert!(!world.enemies[0].hurt(50.0, Vec2::ZERO));

        world.players[0].health = 10.0;
        world.enemies[0].health = 0.0;
        world.resolve_deaths();
        assert!(world.enemies.is_empty());
        assert!(world.players[0].health >= 10.0 + world.players[0].loadout.max_health() * BOSS_REPAIR);
    }

    #[test]
    fn an_overlord_puts_its_pylons_back_up_in_every_phase() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Overlord, Vec2::new(900.0, 300.0));
        world.enemies.truncate(1);
        world.count_wards();
        assert!(world.enemies[0].hurt(1e9, Vec2::ZERO));
        world.step(DT, &PlayerInput::default());
        assert_eq!(world.enemies[0].phase, 2);
        assert_eq!(
            world
                .enemies
                .iter()
                .filter(|e: &&Enemy| e.kind == EnemyKind::Pylon)
                .count(),
            PYLONS
        );
    }

    #[test]
    fn eggs_hatch_into_spores_and_heal_the_hive_unless_broken() {
        for broken in [false, true] {
            let mut world: World = empty_world();
            add_enemy(&mut world, EnemyKind::Hive, Vec2::new(900.0, 300.0));
            world.enemies[0].hurt(200.0, Vec2::ZERO);
            let before: f32 = world.enemies[0].health;
            add_enemy(&mut world, EnemyKind::Egg, Vec2::new(900.0, 500.0));
            if broken {
                world.enemies[1].health = 0.0;
            } else {
                world.enemies[1].fuse = Some(0.0);
                world.enemies[1].health = 0.0;
            }
            world.resolve_deaths();
            let spores: usize = world
                .enemies
                .iter()
                .filter(|e: &&Enemy| e.kind == EnemyKind::Spore)
                .count();
            assert_eq!(spores, if broken { 0 } else { EGG_BROOD });
            assert_eq!(world.enemies[0].health > before, !broken);
        }
    }

    #[test]
    fn a_wardens_beam_hurts_on_its_line_and_leaves_the_gap_alone() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Warden, Vec2::new(900.0, 700.0));
        let boss: &Enemy = &world.enemies[0];
        let at = |angle: f32| -> Vec2 { boss.pos + from_angle(boss.turn + angle) * 400.0 };
        assert!(swept(boss, at(std::f32::consts::PI), (&Paces::default(), &[])));
        assert!(!swept(boss, at(0.0), (&Paces::default(), &[])) && !swept(boss, at(1.5), (&Paces::default(), &[])));
    }

    #[test]
    fn cooling_down_takes_as_long_at_any_frame_rate_and_nothing_charges_meanwhile() {
        let hold: PlayerInput = PlayerInput {
            charge: true,
            ..PlayerInput::default()
        };
        let cooling = |rate: u32| -> f32 {
            let dt: f32 = 1.0 / rate as f32;
            let mut world: World = empty_world();
            world.players[0].charge = 1.0;
            world.step(dt, &hold);
            assert!(world.players[0].charge_rest > 1.0);
            world.step(dt, &PlayerInput::default());

            let mut steps: u32 = 0;
            while world.players[0].charge_rest > 0.0 {
                world.step(dt, &hold);
                steps += 1;
                assert!(world.players[0].charge_rest <= 0.0 || world.players[0].charge <= 0.0);
            }
            steps as f32 / rate as f32
        };
        let (slow, fast): (f32, f32) = (cooling(60), cooling(3000));
        assert!((slow - fast).abs() < 0.05, "{slow} {fast}");
    }

    #[test]
    fn a_stored_shot_waits_for_the_cooldown() {
        let mut world: World = empty_world();
        world.players[0].charge = 1.0;
        world.players[0].charge_rest = 1.0;
        let hold: PlayerInput = PlayerInput {
            charge: true,
            ..PlayerInput::default()
        };
        world.step(DT, &hold);
        assert!(world.bullets.is_empty());
    }

    #[test]
    fn a_tap_never_fires_what_kills_charged() {
        let mut world: World = empty_world();
        world.players[0].charge = 0.5;
        for charge in [true, false] {
            let input: PlayerInput = PlayerInput {
                charge,
                ..PlayerInput::default()
            };
            world.step(DT, &input);
        }
        assert!(world.bullets.is_empty());
        assert_eq!(world.players[0].charge, 0.5);
    }

    #[test]
    fn even_the_strongest_build_takes_a_while_to_beat_a_boss() {
        for ship in Ship::ALL {
            for wave in (1..=5).map(|i: u32| i * BOSS_EVERY) {
                let mut world: World = World::new(9, ship, wave);
                world.demo = true;
                for past in 1..wave {
                    world.wave = past;
                    world.event = if past % BOSS_EVERY == 0 {
                        WaveEvent::Boss
                    } else {
                        WaveEvent::None
                    };
                    world.players[0].loadout.points += 1;
                    for upgrade in [
                        Upgrade::PowerCore,
                        Upgrade::Overclock,
                        Upgrade::Targeting,
                        Upgrade::Drone,
                    ] {
                        world.take_upgrade(0, upgrade);
                    }
                    let own: WeaponType = ship.weapon();
                    reward(&mut world, |c: &Card| {
                        matches!(c, Card::Mastery(w) | Card::Tune(w, _) if *w == own)
                            || matches!(c, Card::Fusion(u) if u.weapon() == Some(own))
                    });
                }
                world.wave = wave;
                world.event = WaveEvent::Boss;
                let mut fought: f32 = 0.0;
                while !world.wave_clearing() && fought < 300.0 {
                    let fighting: bool = world.enemies.iter().any(|e: &Enemy| e.kind.is_boss());
                    fought += if fighting { DT } else { 0.0 };
                    world.step(DT, &world.autopilot(0));
                }
                assert!(fought > 15.0, "{ship:?} beat wave {wave} in {fought}");
                assert!(world.wave_clearing(), "{ship:?} never beat wave {wave}");
            }
        }
    }

    #[test]
    fn weapons_do_as_much_at_any_frame_rate() {
        for ship in Ship::ALL {
            let dealt = |rate: u32| -> f32 {
                let mut world: World = world_with(ship);
                let pos: Vec2 = world.players[0].pos + Vec2::X * 120.0;
                add_enemy(&mut world, EnemyKind::Behemoth, pos);
                world.enemies[0].health = 100_000.0;
                let input: PlayerInput = PlayerInput {
                    aim: Some(pos),
                    shoot: true,
                    ..PlayerInput::default()
                };
                for _ in 0..rate * 3 {
                    world.players[0].pos = pos - Vec2::X * 120.0;
                    world.enemies[0].pos = pos;
                    world.players[0].invulnerable = 1.0;
                    world.bullets.retain(|b: &Bullet| b.friendly);
                    world.step(1.0 / rate as f32, &input);
                }
                100_000.0 - world.enemies[0].health
            };
            let (slow, fast): (f32, f32) = (dealt(60), dealt(2000));
            assert!(slow > 50.0 && (slow - fast).abs() < fast * 0.15, "{ship:?}: {slow} {fast}");
        }
    }

    #[test]
    fn every_ship_fires_its_own_weapon_and_charged_shot() {
        let mut shots: Vec<(WeaponType, &str)> = Vec::new();
        for ship in Ship::ALL {
            let mut world: World = world_with(ship);
            world.shoot(0);
            assert!(world.bullets.iter().all(|b: &Bullet| b.weapon == ship.weapon()));
            world.players[0].equip(WeaponType::Railgun);
            world.players[0].ammo = 0.0;
            world.players[0].spend_ammo(1.0);
            assert_eq!(world.players[0].weapon(), ship.weapon());
            let shot: (WeaponType, &str) = (ship.weapon(), ship.weapon().charged_name());
            assert!(!shots.contains(&shot));
            shots.push(shot);
        }
    }

    #[test]
    fn invulnerability_absorbs_repeat_hits_and_a_shield_the_first() {
        let mut world: World = empty_world();
        assert!(world.hurt_player(0, 10.0));
        assert!(!world.hurt_player(0, 10.0));
        assert_eq!(world.players[0].health, world.players[0].loadout.max_health() - 10.0);

        world.players[0].invulnerable = 0.0;
        world.players[0].aegis = true;
        assert!(!world.hurt_player(0, 10.0));
        assert!(!world.players[0].aegis);
        assert_eq!(world.players[0].health, world.players[0].loadout.max_health() - 10.0);
    }

    #[test]
    fn burster_deaths_chain_and_terminate() {
        let mut world: World = empty_world();
        for i in 0..8 {
            add_enemy(&mut world, EnemyKind::Burster, Vec2::new(60.0 + i as f32 * 60.0, 60.0));
        }
        world.enemies[0].health = 0.0;
        world.resolve_deaths();

        assert!(world.enemies.is_empty());
        assert_eq!(world.players[0].health, world.players[0].loadout.max_health());
    }

    #[test]
    fn an_amoeba_leaves_three_spores() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Amoeba, Vec2::new(60.0, 60.0));
        world.enemies[0].health = 0.0;
        world.resolve_deaths();

        assert_eq!(world.enemies.len(), 3);
        assert!(world.enemies.iter().all(|e: &Enemy| e.kind == EnemyKind::Spore));
    }

    #[test]
    fn combos_multiply_the_score() {
        let mut world: World = empty_world();
        for _ in 0..COMBO_KILLS_PER_STEP {
            add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(60.0, 60.0));
            world.enemies[0].health = 0.0;
            world.resolve_deaths();
        }
        assert_eq!(world.multiplier(), 2);
        assert_eq!(world.score, 10 * (COMBO_KILLS_PER_STEP - 1) + 20);
    }

    #[test]
    fn boosting_drains_until_empty_then_recovers() {
        let mut world: World = empty_world();
        let boosting: PlayerInput = PlayerInput {
            direction: Vec2::Y,
            ability: true,
            ..PlayerInput::default()
        };
        world.step(DT, &boosting);
        assert!(world.players[0].boosting);

        let mut longest: u32 = 0;
        while world.players[0].boosting {
            world.step(DT, &boosting);
            longest += 1;
        }
        assert!((45..120).contains(&longest), "lasted {longest} steps");
        assert!(world.players[0].energy < BOOST_MINIMUM);

        for _ in 0..240 {
            world.step(DT, &PlayerInput::default());
        }
        assert_eq!(world.players[0].energy, 1.0);
    }

    #[test]
    fn letting_go_early_fires_and_the_longer_held_the_stronger() {
        let hold: PlayerInput = PlayerInput {
            charge: true,
            ..PlayerInput::default()
        };
        let mut last: f32 = 0.0;
        for steps in [5, 20, 40, 60, 80] {
            let mut world: World = empty_world();
            for _ in 0..steps {
                world.step(DT, &hold);
                assert!(world.bullets.is_empty());
            }
            world.step(DT, &PlayerInput::default());
            assert_eq!(world.players[0].charge, 0.0);

            let damage: f32 = world.bullets.first().map_or(0.0, |b: &Bullet| b.damage);
            assert!(damage > last || steps == 5, "{steps} steps did {damage}");
            last = damage;
        }
        assert!(last > 0.0);

        let mut world: World = empty_world();
        world.players[0].charge = 1.0;
        world.release_charge(0);
        assert!(world.bullets[0].damage > last * 1.3);
    }

    #[test]
    fn a_full_charge_keeps_until_the_next_press() {
        let mut world: World = empty_world();
        let hold: PlayerInput = PlayerInput {
            charge: true,
            ..PlayerInput::default()
        };
        for _ in 0..180 {
            world.step(DT, &hold);
        }
        for _ in 0..180 {
            world.step(DT, &PlayerInput::default());
        }
        assert_eq!(world.players[0].charge, 1.0);
        assert!(world.bullets.is_empty());

        world.step(DT, &hold);
        assert_eq!(world.players[0].charge, 0.0);
        assert!(!world.bullets.is_empty());

        for _ in 0..60 {
            world.step(DT, &hold);
        }
        assert_eq!(world.players[0].charge, 0.0);
    }

    #[test]
    fn armor_raises_and_heals_health() {
        let mut world: World = empty_world();
        world.players[0].health = 50.0;
        world.players[0].loadout.points = 1;
        assert!(world.take_upgrade(0, Upgrade::Bulkheads));
        assert_eq!(world.players[0].health, 75.0);
        assert_eq!(world.players[0].loadout.max_health(), 125.0);
    }
}
