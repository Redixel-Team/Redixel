//! What crosses the network in a run flown together: the host runs the
//! [`World`], the others send what they want to do and get back what there is to
//! see.

use redixel::prelude::Vec2;
use serde::{Deserialize, Serialize};

use crate::{
    common::Rgb,
    deck::Card,
    device::{Device, DeviceKind},
    effects::Fx,
    enemy::{Enemy, EnemyKind, Guard, Mode},
    pace::{Late, Paces},
    quirk::Quirk,
    rivet::Rivet,
    sector::{Sector, Voyage},
    ship::Ship,
    tongue::{Lash, Reach},
    upgrade::{LoadoutState, Upgrade},
    weapon::{Bullet, WeaponType},
    world::{Asteroid, Cue, Decoy, Hazard, Pickup, PickupKind, PlayerInput, Portal, Stats, World},
};

/// The port a host listens on unless told otherwise.
pub const PORT: u16 = 5000;

/// Tells this game's builds apart from any other's on the same port.
pub const PROTOCOL: u64 = 0x564F_4944_5354_5206;

/// How many ships can fly together.
pub const CREW: usize = 4;

/// How often the host sends what there is to see, in fixed steps.
pub const SNAPSHOT_EVERY: u64 = 2;

type Point = [f32; 2];

fn point(v: Vec2) -> Point {
    [v.x, v.y]
}

fn vec(p: Point) -> Vec2 {
    Vec2::new(p[0], p[1])
}

/// What a crew member sends the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToHost {
    /// Joins, wanting to fly `ship`.
    Hello { ship: Ship },
    /// Changes the ship it wants to fly, before the run starts.
    Choose { ship: Ship },
    /// What it wants its ship to do, sent every step while it plays.
    Input(InputState),
    /// Plays the card at this place of the hand it was dealt.
    Pick(usize),
    /// Spends a point on the tree.
    Take(Upgrade),
    /// Wants to go on to the next wave, or would rather wait.
    Ready(bool),
    /// Wants to go this way out of the sector.
    Vote(usize),
    /// Keeps this relic a boss left.
    Relic(crate::relic::Relic),
    /// Buys the ware at this place of the stall it was shown.
    Buy(usize),
}

/// What the host sends its crew.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ToCrew {
    /// Who is aboard so far, the ship each has and whether each is ready, and
    /// which of them this member is.
    Lobby { berths: Vec<Berth>, seat: usize },
    /// The run starts, with this member in seat `seat`.
    Start {
        seat:  usize,
        ships: Vec<Ship>,
        mode:  crate::world::RunMode,
    },
    /// A wave starts.
    Wave(WaveState),
    /// What there is to see, sent over and over while a wave is fought.
    Snapshot(Box<Snapshot>),
    /// What there is to hear and the bigger effects, since the last of these.
    Events { cues: Vec<Cue>, fx: Vec<Fx> },
    /// Every ship's upgrades, as they now stand.
    Loadouts(Vec<LoadoutState>),
    /// Cards for this member to pick one of, and whether a relic comes after.
    Deal { cards: Vec<Card>, relics: bool },
    /// What a merchant shows this seat, to buy any of with its points.
    Shop(Vec<crate::stop::Ware>),
    /// Where the way on stopped, for those that need every member to choose.
    Stop(crate::stop::Stop),
    /// The ways out of the sector to vote between.
    Routes(Box<[Sector; 2]>),
    /// The way each seat voted for so far, if it has.
    Votes(Vec<Option<usize>>),
    /// What every ship did over the run, and the best combo, as it ends.
    Stats { stats: Vec<Stats>, best_combo: u32 },
    /// What everyone moves on to.
    Stage(Stage),
}

/// A seat in the lobby.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Berth {
    pub ship:  Ship,
    pub ready: bool,
}

/// The screen everyone is on, as far as the run is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    Lobby,
    Playing,
    Upgrades,
    Ended { won: bool },
}

/// A [`PlayerInput`] as it crosses the network. `swaps` counts every swap asked
/// for so far, so that one is never lost with the step that asked for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct InputState {
    pub direction: Point,
    pub aim:       Option<Point>,
    pub shoot:     bool,
    pub charge:    bool,
    pub ability:   bool,
    pub swaps:     u8,
}

impl InputState {
    /// What `input` wants, `swaps` swaps asked for so far.
    pub fn new(input: &PlayerInput, swaps: u8) -> Self {
        Self {
            direction: point(input.direction),
            aim: input.aim.map(point),
            shoot: input.shoot,
            charge: input.charge,
            ability: input.ability,
            swaps,
        }
    }

    /// The input for a step, given how many swaps were seen before it.
    pub fn input(&self, seen: u8) -> PlayerInput {
        PlayerInput {
            direction: vec(self.direction),
            aim:       self.aim.map(vec),
            shoot:     self.shoot,
            charge:    self.charge,
            ability:   self.ability,
            swap:      self.swaps != seen,
        }
    }
}

/// Everything a wave is fought on, for a crew member to lay it out the same.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaveState {
    pub wave:   u32,
    pub voyage: Option<VoyageState>,
    pub arena:  u64,
    pub event:  crate::enemy::WaveEvent,
    pub risky:  bool,
}

/// A [`Voyage`] as it crosses the network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoyageState {
    pub sector:    Sector,
    pub mutations: Vec<crate::sector::Mutation>,
}

impl From<&Voyage> for VoyageState {
    fn from(voyage: &Voyage) -> Self {
        Self {
            sector:    voyage.sector.clone(),
            mutations: voyage.mutations.clone(),
        }
    }
}

/// Everything there is to see of a wave being fought.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub time:        f32,
    pub wave_time:   f32,
    pub score:       u32,
    pub combo:       u32,
    pub combo_timer: f32,
    pub clear_timer: f32,
    pub hole:        Option<Point>,
    pub guard:       Option<Guard>,
    pub mines:       Vec<Point>,
    pub ships:       Vec<ShipState>,
    pub enemies:     Vec<EnemyState>,
    pub husks:       Vec<EnemyState>,
    pub clouds:      Vec<(Point, f32, f32, u32)>,
    pub zones:       Vec<Point>,
    pub sweeps:      Vec<(Point, f32)>,
    pub shells:      Vec<(Point, Point, f32)>,
    pub revivals:    Vec<(Point, f32)>,
    pub beacon:      Option<(Point, f32, f32)>,
    pub hunt_timer:  f32,
    pub embers:      Vec<(Point, f32)>,
    pub bullets:     Vec<BulletState>,
    pub pickups:     Vec<PickupState>,
    pub portals:     Vec<(Point, f32, EnemyKind)>,
    pub asteroids:   Vec<(Point, f32)>,
    pub hazards:     Vec<HazardState>,
    pub decoys:      Vec<(Point, f32)>,
    pub wings:       Vec<(Point, f32, u8, f32)>,
    pub devices:     Vec<DeviceState>,
    pub late:        Vec<(Point, f32, Rgb, f32)>,
    pub rivets:      Vec<(Point, u8, f32)>,
    pub lashes:      Vec<(u8, f32, f32, bool)>,
}

/// What there is to see of what an ability set up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceState {
    pub kind:   DeviceKind,
    pub pos:    Point,
    pub facing: f32,
    pub reach:  f32,
    pub timer:  f32,
    pub life:   f32,
    pub owner:  u8,
    pub stops:  bool,
    pub held:   f32,
    pub owed:   f32,
    pub again:  bool,
}

/// What there is to see of a ship.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShipState {
    pub pos:            Point,
    pub vel:            Point,
    pub facing:         f32,
    pub health:         f32,
    pub energy:         f32,
    pub charge:         f32,
    pub charge_rest:    f32,
    pub ammo:           f32,
    pub invulnerable:   f32,
    pub shoot_cooldown: f32,
    pub boosting:       bool,
    pub charging:       bool,
    pub aegis:          bool,
    pub base:           WeaponType,
    pub special:        Option<WeaponType>,
    pub special_drawn:  bool,
    pub quirk:          Option<Quirk>,
    pub hurt:           f32,
    pub revive:         f32,
    pub jolt:           f32,
    pub thrust:         Point,
    pub absent:         bool,
    pub maw:            f32,
    pub mirror:         f32,
    pub mirror_size:    f32,
    pub leech:          Option<u32>,
    pub grudge:         f32,
    pub riding:         bool,
    pub unseen:         (Point, f32),
}

/// What there is to see of an enemy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemyState {
    pub id:         u32,
    pub kind:       EnemyKind,
    pub pos:        Point,
    pub vel:        Point,
    pub health:     f32,
    pub max_health: f32,
    pub flash:      f32,
    pub burn:       f32,
    pub chill:      f32,
    pub stun:       f32,
    pub venom:      f32,
    pub venom_time: f32,
    pub lag:        f32,
    pub elite:      bool,
    pub mode:       Mode,
    pub aim:        Point,
    pub phase:      u32,
    pub shifting:   f32,
    pub guard:      Option<Guard>,
    pub wards:      u32,
    pub dizzy:      f32,
    pub bounce:     f32,
    pub turn:       f32,
    pub beam_rest:  f32,
    pub cast:       Option<crate::boss::Cast>,
    pub mark:       Point,
    pub clock:      f32,
    pub trail:      Vec<Point>,
    pub burrow:     Point,
    pub quarry:     bool,
}

/// What there is to see of a bullet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BulletState {
    pub pos:      Point,
    pub vel:      Point,
    pub size:     f32,
    pub weapon:   WeaponType,
    pub friendly: bool,
    pub life:     f32,
    pub max_life: f32,
    pub charged:  bool,
    pub well:     bool,
    pub chills:   bool,
    pub tint:     Option<Rgb>,
    pub seeks:    bool,
    pub orbit:    f32,
}

/// What there is to see of a pickup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PickupState {
    pub pos:   Point,
    pub kind:  PickupKind,
    pub life:  f32,
    pub quirk: Option<Quirk>,
}

/// What there is to see of a hazard.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HazardState {
    pub pos:    Point,
    pub timer:  f32,
    pub lead:   f32,
    pub radius: f32,
    pub strike: crate::world::Strike,
}

/// What there is to see of an enemy.
fn enemy_state(e: &Enemy) -> EnemyState {
    EnemyState {
        id:         e.id,
        kind:       e.kind,
        pos:        point(e.pos),
        vel:        point(e.vel),
        health:     e.health,
        max_health: e.max_health,
        flash:      e.flash,
        burn:       e.burn,
        chill:      e.chill,
        stun:       e.stun,
        venom:      e.venom,
        venom_time: e.venom_time,
        lag:        e.lag,
        elite:      e.elite,
        mode:       e.mode,
        aim:        point(e.aim),
        phase:      e.phase,
        shifting:   e.shifting,
        guard:      e.guard,
        wards:      e.wards,
        dizzy:      e.dizzy,
        bounce:     e.bounce,
        turn:       e.turn,
        beam_rest:  e.beam_rest,
        cast:       e.cast,
        mark:       point(e.mark),
        clock:      e.calm_clock,
        trail:      e.trail.iter().copied().map(point).collect(),
        burrow:     point(e.burrow),
        quarry:     e.quarry,
    }
}

/// An enemy as `state` shows it, carrying on from what it was in `old` if it was
/// there already.
fn restore(state: &EnemyState, old: &mut Vec<Enemy>, wave: u32, rng: &mut crate::common::Rng) -> Enemy {
    let mut enemy: Enemy = match old.iter().position(|e: &Enemy| e.id == state.id) {
        Some(index) => old.swap_remove(index),
        None => Enemy::new(state.id, state.kind, vec(state.pos), wave, rng),
    };
    enemy.kind = state.kind;
    enemy.pos = vec(state.pos);
    enemy.vel = vec(state.vel);
    enemy.health = state.health;
    enemy.max_health = state.max_health;
    enemy.flash = state.flash;
    enemy.burn = state.burn;
    enemy.chill = state.chill;
    enemy.stun = state.stun;
    enemy.venom = state.venom;
    enemy.venom_time = state.venom_time;
    enemy.lag = state.lag;
    enemy.elite = state.elite;
    enemy.mode = state.mode;
    enemy.aim = vec(state.aim);
    enemy.phase = state.phase;
    enemy.shifting = state.shifting;
    enemy.guard = state.guard;
    enemy.wards = state.wards;
    enemy.dizzy = state.dizzy;
    enemy.bounce = state.bounce;
    enemy.turn = state.turn;
    enemy.beam_rest = state.beam_rest;
    enemy.cast = state.cast;
    enemy.burrow = vec(state.burrow);
    enemy.mark = vec(state.mark);
    enemy.calm_clock = state.clock;
    enemy.trail = state.trail.iter().copied().map(vec).collect();
    enemy.quarry = state.quarry;
    enemy
}

impl World {
    /// Everything there is to see of the wave being fought.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            time:        self.time,
            wave_time:   self.wave_time,
            score:       self.score,
            combo:       self.combo,
            combo_timer: self.combo_timer,
            clear_timer: self.clear_timer,
            hole:        self.hole.map(point),
            guard:       self.guard,
            mines:       self.mines.iter().copied().map(point).collect(),
            ships:       self
                .players
                .iter()
                .map(|p: &crate::world::Player| ShipState {
                    pos:            point(p.pos),
                    vel:            point(p.vel),
                    facing:         p.facing,
                    health:         p.health,
                    energy:         p.energy,
                    charge:         p.charge,
                    charge_rest:    p.charge_rest,
                    ammo:           p.ammo,
                    invulnerable:   p.invulnerable,
                    shoot_cooldown: p.shoot_cooldown,
                    boosting:       p.boosting,
                    charging:       p.charging(),
                    aegis:          p.aegis,
                    base:           p.base,
                    special:        p.special,
                    special_drawn:  p.special_drawn,
                    quirk:          p.quirk,
                    hurt:           p.hurt,
                    revive:         p.revive,
                    jolt:           p.jolt,
                    thrust:         point(p.thrust),
                    absent:         p.absent,
                    maw:            p.maw,
                    mirror:         p.mirror,
                    mirror_size:    p.mirror_size,
                    leech:          p.leech.map(|l: crate::tongue::Leech| l.boss),
                    grudge:         p.grudge,
                    riding:         p.riding,
                    unseen:         (point(p.unseen.0), p.unseen.1),
                })
                .collect(),
            enemies:     self.enemies.iter().map(enemy_state).collect(),
            husks:       self.husks.iter().map(enemy_state).collect(),
            clouds:      self
                .clouds
                .iter()
                .map(|c: &crate::boss::Cloud| (point(c.pos), c.radius, c.life, c.anchor))
                .collect(),
            zones:       self.zones.iter().copied().map(point).collect(),
            sweeps:      self.sweeps.iter().map(|&(p, r): &(Vec2, f32)| (point(p), r)).collect(),
            shells:      self
                .shells
                .iter()
                .map(|s: &crate::boss::Shell| (point(s.from), point(s.to), s.left))
                .collect(),
            beacon:      self
                .beacon
                .as_ref()
                .map(|b: &crate::world::Beacon| (point(b.pos), b.health, b.max)),
            hunt_timer:  self.hunt_timer,
            embers:      self
                .embers
                .iter()
                .map(|&(pos, life, _): &(Vec2, f32, usize)| (point(pos), life))
                .collect(),
            revivals:    self
                .revivals
                .iter()
                .map(|r: &crate::world::Revival| (point(r.pos), r.timer))
                .collect(),
            bullets:     self
                .bullets
                .iter()
                .map(|b: &Bullet| BulletState {
                    pos:      point(b.pos),
                    vel:      point(b.vel),
                    size:     b.size,
                    weapon:   b.weapon,
                    friendly: b.friendly,
                    life:     b.life,
                    max_life: b.max_life,
                    charged:  b.charged,
                    well:     b.well,
                    chills:   b.chills,
                    tint:     b.tint,
                    seeks:    b.seeks,
                    orbit:    b.orbit,
                })
                .collect(),
            pickups:     self
                .pickups
                .iter()
                .map(|p: &Pickup| PickupState {
                    pos:   point(p.pos),
                    kind:  p.kind,
                    life:  p.life,
                    quirk: p.quirk,
                })
                .collect(),
            portals:     self
                .portals
                .iter()
                .map(|p: &Portal| (point(p.pos), p.timer, p.kind))
                .collect(),
            asteroids:   self
                .asteroids
                .iter()
                .map(|a: &Asteroid| (point(a.pos), a.timer))
                .collect(),
            hazards:     self
                .hazards
                .iter()
                .map(|h: &Hazard| HazardState {
                    pos:    point(h.pos),
                    timer:  h.timer,
                    lead:   h.lead,
                    radius: h.radius,
                    strike: h.strike,
                })
                .collect(),
            decoys:      self.decoys.iter().map(|d: &Decoy| (point(d.pos), d.facing)).collect(),
            wings:       self
                .wings
                .iter()
                .map(|w: &Decoy| (point(w.pos), w.facing, w.owner as u8, w.timer))
                .collect(),
            devices:     self
                .devices
                .iter()
                .map(|d: &Device| DeviceState {
                    kind:   d.kind,
                    pos:    point(d.pos),
                    facing: d.facing,
                    reach:  d.reach,
                    timer:  d.timer,
                    life:   d.life,
                    owner:  d.owner as u8,
                    stops:  d.stops,
                    held:   d.held,
                    owed:   d.owed,
                    again:  d.again,
                })
                .collect(),
            lashes:      self
                .lashes
                .iter()
                .map(|l: &Lash| (l.owner as u8, l.angle, l.tip, l.hook.is_some()))
                .collect(),
            rivets:      self
                .rivets
                .iter()
                .map(|r: &Rivet| (point(r.pos), r.owner as u8, r.life))
                .collect(),
            late:        self
                .late
                .iter()
                .map(|(left, late): &(f32, Late)| {
                    let (pos, radius): (Vec2, f32) = late.place();
                    (point(pos), radius, late.color(), *left)
                })
                .collect(),
        }
    }

    /// Shows what `snapshot` says there is to see, for a crew member's own copy
    /// of a run the host is running.
    pub fn apply(&mut self, snapshot: &Snapshot) {
        self.time = snapshot.time;
        self.wave_time = snapshot.wave_time;
        self.score = snapshot.score;
        self.combo = snapshot.combo;
        self.combo_timer = snapshot.combo_timer;
        self.clear_timer = snapshot.clear_timer;
        self.hole = snapshot.hole.map(vec);
        self.guard = snapshot.guard;
        self.mines = snapshot.mines.iter().copied().map(vec).collect();

        for (player, ship) in self.players.iter_mut().zip(&snapshot.ships) {
            player.pos = vec(ship.pos);
            player.vel = vec(ship.vel);
            player.facing = ship.facing;
            player.health = ship.health;
            player.energy = ship.energy;
            player.charge = ship.charge;
            player.charge_rest = ship.charge_rest;
            player.ammo = ship.ammo;
            player.invulnerable = ship.invulnerable;
            player.shoot_cooldown = ship.shoot_cooldown;
            player.boosting = ship.boosting;
            player.charge_held = ship.charging;
            player.charge_spent = false;
            player.aegis = ship.aegis;
            player.base = ship.base;
            player.special = ship.special;
            player.special_drawn = ship.special_drawn;
            player.quirk = ship.quirk;
            player.hurt = player.hurt.max(ship.hurt);
            player.revive = ship.revive;
            player.jolt = player.jolt.max(ship.jolt);
            player.thrust = vec(ship.thrust);
            player.absent = ship.absent;
            player.maw = ship.maw;
            player.mirror = ship.mirror;
            player.mirror_size = ship.mirror_size;
            player.grudge = ship.grudge;
            player.riding = ship.riding;
            player.unseen = (vec(ship.unseen.0), ship.unseen.1);
            player.leech = ship.leech.map(|boss: u32| crate::tongue::Leech {
                boss,
                offset: Vec2::ZERO,
                left: 1.0,
                bite: 1.0,
                health: player.health,
            });
        }

        let wave: u32 = self.wave;
        let mut old: Vec<Enemy> = std::mem::take(&mut self.enemies);
        for state in &snapshot.enemies {
            let enemy: Enemy = restore(state, &mut old, wave, &mut self.rng);
            self.enemies.push(enemy);
        }
        self.clouds = snapshot
            .clouds
            .iter()
            .map(|&(pos, radius, life, anchor): &(Point, f32, f32, u32)| crate::boss::Cloud {
                pos: vec(pos),
                radius,
                life,
                anchor,
            })
            .collect();
        self.zones = snapshot.zones.iter().copied().map(vec).collect();
        self.sweeps = snapshot
            .sweeps
            .iter()
            .map(|&(p, r): &(Point, f32)| (vec(p), r))
            .collect();
        self.shells = snapshot
            .shells
            .iter()
            .map(|&(from, to, left): &(Point, Point, f32)| crate::boss::Shell {
                from: vec(from),
                to: vec(to),
                left,
                flight: crate::boss::SHELL_FLIGHT,
            })
            .collect();
        self.beacon = snapshot
            .beacon
            .map(|(pos, health, max): (Point, f32, f32)| crate::world::Beacon {
                pos: vec(pos),
                health,
                max,
            });
        self.hunt_timer = snapshot.hunt_timer;
        self.embers = snapshot
            .embers
            .iter()
            .map(|&(pos, life): &(Point, f32)| (vec(pos), life, 0))
            .collect();
        self.revivals = snapshot
            .revivals
            .iter()
            .map(|&(pos, timer): &(Point, f32)| crate::world::Revival { pos: vec(pos), timer })
            .collect();
        let mut old: Vec<Enemy> = std::mem::take(&mut self.husks);
        for state in &snapshot.husks {
            let husk: Enemy = restore(state, &mut old, wave, &mut self.rng);
            self.husks.push(husk);
        }

        self.bullets = snapshot
            .bullets
            .iter()
            .map(|b: &BulletState| Bullet {
                vel: vec(b.vel),
                size: b.size,
                friendly: b.friendly,
                life: b.life,
                max_life: b.max_life,
                charged: b.charged,
                well: b.well,
                chills: b.chills,
                tint: b.tint,
                seeks: b.seeks,
                orbit: b.orbit,
                ..Bullet::new(b.weapon, vec(b.pos), Vec2::ZERO)
            })
            .collect();
        self.pickups = snapshot
            .pickups
            .iter()
            .map(|p: &PickupState| Pickup {
                pos:   vec(p.pos),
                kind:  p.kind,
                life:  p.life,
                quirk: p.quirk,
            })
            .collect();
        self.portals = snapshot
            .portals
            .iter()
            .map(|&(pos, timer, kind): &(Point, f32, EnemyKind)| Portal {
                pos: vec(pos),
                timer,
                kind,
            })
            .collect();
        self.asteroids = snapshot
            .asteroids
            .iter()
            .map(|&(pos, timer): &(Point, f32)| Asteroid { pos: vec(pos), timer })
            .collect();
        self.hazards = snapshot
            .hazards
            .iter()
            .map(|h: &HazardState| Hazard {
                pos:    vec(h.pos),
                timer:  h.timer,
                lead:   h.lead,
                radius: h.radius,
                damage: (0.0, 0.0),
                strike: h.strike,
            })
            .collect();
        let copies = |states: &[(Point, f32)]| -> Vec<Decoy> {
            states
                .iter()
                .map(|&(pos, facing): &(Point, f32)| Decoy {
                    pos: vec(pos),
                    facing,
                    timer: 0.0,
                    owner: 0,
                })
                .collect()
        };
        self.decoys = copies(&snapshot.decoys);
        let crew: usize = self.players.len();
        self.wings = snapshot
            .wings
            .iter()
            .map(|&(pos, facing, owner, timer): &(Point, f32, u8, f32)| Decoy {
                pos: vec(pos),
                facing,
                timer,
                owner: (owner as usize).min(crew - 1),
            })
            .collect();
        self.devices = snapshot
            .devices
            .iter()
            .filter(|d: &&DeviceState| usize::from(d.owner) < crew)
            .map(|d: &DeviceState| {
                let mut device: Device =
                    Device::new(d.kind, (vec(d.pos), d.facing), (d.reach, d.life), usize::from(d.owner));
                device.timer = d.timer;
                (device.stops, device.held, device.owed, device.again) = (d.stops, d.held, d.owed, d.again);
                device
            })
            .collect();
        self.lashes = snapshot
            .lashes
            .iter()
            .map(|&(owner, angle, tip, hook): &(u8, f32, f32, bool)| Lash {
                owner: usize::from(owner).min(self.players.len().saturating_sub(1)),
                angle,
                reach: tip,
                hook: hook.then_some(1.0),
                age: self.time,
                tip,
                turned: tip,
                phase: Reach::Out,
                held: None,
                struck: Vec::new(),
            })
            .collect();
        self.rivets = snapshot
            .rivets
            .iter()
            .map(|&(pos, owner, life): &(Point, u8, f32)| Rivet {
                pos: vec(pos),
                owner: usize::from(owner).min(self.players.len().saturating_sub(1)),
                life,
                host: None,
                prick: 0.0,
            })
            .collect();
        self.late = snapshot
            .late
            .iter()
            .map(|&(pos, radius, color, left): &(Point, f32, Rgb, f32)| (left, Late::Shown(vec(pos), radius, color)))
            .collect();
    }

    /// Carries a crew member's own copy of the run on between snapshots: what
    /// moves keeps moving, and what counts down keeps counting.
    pub fn drift(&mut self, dt: f32) {
        self.settle(dt);
        self.shed_trails(dt);
        self.time += dt;
        self.wave_time += dt;
        for player in self
            .players
            .iter_mut()
            .filter(|p: &&mut crate::world::Player| p.alive())
        {
            player.pos += player.vel * dt;
        }
        let paces: Paces = self.paces();
        for enemy in &mut self.enemies {
            enemy.pos += enemy.vel * (dt * paces.around(enemy));
            enemy.flash = (enemy.flash - dt).max(0.0);
        }
        for bullet in &mut self.bullets {
            let dt: f32 = if bullet.friendly { dt } else { dt * paces.at(bullet.pos) };
            bullet.pos += bullet.vel * dt;
            bullet.life -= dt;
        }
        for portal in &mut self.portals {
            portal.timer -= dt * paces.at(portal.pos);
        }
        for asteroid in &mut self.asteroids {
            asteroid.timer -= dt * paces.at(asteroid.pos);
        }
        for hazard in &mut self.hazards {
            hazard.timer -= dt * paces.at(hazard.pos);
        }
        for late in &mut self.late {
            late.0 -= dt;
        }
        self.step_bends(dt);
    }

    /// What a wave is fought on, for a crew member to lay it out the same.
    pub fn wave_state(&self) -> WaveState {
        WaveState {
            wave:   self.wave,
            voyage: self.voyage.as_ref().map(VoyageState::from),
            arena:  self.arena_seed,
            event:  self.event,
            risky:  self.risk_wave,
        }
    }

    /// Lays out the wave the host started, for a crew member's own copy.
    pub fn lay_out(&mut self, state: &WaveState) {
        self.voyage = state.voyage.as_ref().map(|v: &VoyageState| Voyage {
            sector:    v.sector.clone(),
            mutations: v.mutations.clone(),
        });
        self.wave = state.wave;
        self.event = state.event;
        self.risk_wave = state.risky;
        self.arena_seed = state.arena;
        self.arena = World::lay_arena(self.voyage.as_ref(), &mut crate::common::Rng::new(state.arena));
        self.wave_time = 0.0;
        self.clear_timer = 0.0;
        self.enemies.clear();
        self.bullets.clear();
        self.portals.clear();
        self.asteroids.clear();
        self.hazards.clear();
        self.decoys.clear();
        self.wings.clear();
        self.devices.clear();
        self.late.clear();
        self.mines.clear();
        self.rivets.clear();
        self.lashes.clear();
    }
}

/// Packs a message for the network.
pub fn pack<T: Serialize>(message: &T) -> Vec<u8> {
    postcard::to_allocvec(message).unwrap_or_default()
}

/// Unpacks a message from the network, if it is one.
pub fn unpack<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Option<T> {
    postcard::from_bytes(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{upgrade::Loadout, world::tests::DT};

    fn busy_crew(wave: u32, steps: usize) -> World {
        let mut world: World = World::crew(9, &[Ship::Vanguard, Ship::Phantom], wave);
        world.demo = true;
        for _ in 0..steps {
            let inputs: [PlayerInput; 2] = [world.autopilot(0), world.autopilot(1)];
            world.step_crew(DT, &inputs);
        }
        world
    }

    fn replica_of(host: &World) -> World {
        let mut replica: World = World::crew(1, &[Ship::Vanguard, Ship::Phantom], 1);
        replica.lay_out(&unpack::<WaveState>(&pack(&host.wave_state())).unwrap());
        replica
    }

    #[test]
    fn a_crew_member_sees_what_the_host_runs() {
        let host: World = busy_crew(6, 500);
        assert!(!host.enemies.is_empty() && !host.bullets.is_empty());

        let mut replica: World = replica_of(&host);
        assert_eq!(replica.arena.rocks.len(), host.arena.rocks.len());
        let sent: Snapshot = unpack(&pack(&host.snapshot())).unwrap();
        replica.apply(&sent);

        for (mine, theirs) in replica.players.iter().zip(&host.players) {
            assert_eq!(mine.pos, theirs.pos);
            assert_eq!(mine.health, theirs.health);
        }
        assert_eq!(replica.enemies.len(), host.enemies.len());
        for (mine, theirs) in replica.enemies.iter().zip(&host.enemies) {
            assert_eq!((mine.id, mine.pos, mine.health), (theirs.id, theirs.pos, theirs.health));
        }
        assert_eq!(replica.bullets.len(), host.bullets.len());
        assert_eq!(replica.bullets[0].color(), host.bullets[0].color());
        assert_eq!(replica.score, host.score);
    }

    #[test]
    fn a_crew_member_s_game_leaves_the_trails_the_host_does_not_send() {
        let host: World = busy_crew(6, 600);
        let mut replica: World = replica_of(&host);
        replica.apply(&host.snapshot());
        let before: usize = replica.fx.particle_count();
        replica.drift(0.05);
        assert!(replica.fx.particle_count() > before + host.bullets.len() / 2);
    }

    #[test]
    fn what_there_is_to_see_fits_the_network() {
        let host: World = busy_crew(12, 1500);
        let size: usize = pack(&host.snapshot()).len();
        assert!(size < 24 * 1024, "{size} bytes for {} bullets", host.bullets.len());
    }

    #[test]
    fn a_swap_is_seen_once_however_many_steps_repeat_it() {
        let ask: PlayerInput = PlayerInput {
            swap: true,
            ..PlayerInput::default()
        };
        let state: InputState = unpack(&pack(&InputState::new(&ask, 3))).unwrap();
        assert!(state.input(2).swap);
        assert!(!state.input(3).swap);
    }

    #[test]
    fn upgrades_cross_the_network_whole() {
        let mut world: World = busy_crew(2, 1);
        world.players[1].loadout.points = 5;
        world.play(1, Card::Repair);
        for upgrade in Upgrade::tree(Ship::Phantom).take(3) {
            world.take_upgrade(1, upgrade);
        }
        let sent: LoadoutState = unpack(&pack(&LoadoutState::from(&world.players[1].loadout))).unwrap();
        assert_eq!(LoadoutState::from(&Loadout::from(&sent)), sent);
    }

    #[test]
    fn a_merchant_s_wares_and_a_purchase_cross_the_network_whole() {
        let mut world: World = busy_crew(2, 1);
        let wares: Vec<crate::stop::Ware> = world.wares(1);
        let shown: ToCrew = ToCrew::Shop(wares.clone());
        assert_eq!(unpack::<ToCrew>(&pack(&shown)), Some(shown));
        let bought: ToHost = ToHost::Buy(wares.len() - 1);
        assert_eq!(unpack::<ToHost>(&pack(&bought)), Some(bought));
    }

    #[test]
    fn what_each_ship_did_crosses_the_network_whole() {
        let mut host: World = busy_crew(4, 1);
        for _ in 0..600 {
            let inputs: [PlayerInput; 2] = [host.autopilot(0), host.autopilot(1)];
            host.step_crew(DT, &inputs);
        }
        let stats: Vec<Stats> = host
            .players
            .iter()
            .map(|p: &crate::world::Player| p.stats.clone())
            .collect();
        assert!(stats.iter().any(|s: &Stats| s.dealt() > 0.0));
        let message: ToCrew = ToCrew::Stats {
            stats:      stats.clone(),
            best_combo: host.best_combo,
        };
        let Some(ToCrew::Stats {
            stats: sent,
            best_combo,
        }) = unpack::<ToCrew>(&pack(&message))
        else {
            panic!("the stats did not cross");
        };
        assert_eq!((sent, best_combo), (stats, host.best_combo));
    }

    #[test]
    fn the_bigger_effects_are_shown_again_elsewhere() {
        let mut host: World = busy_crew(3, 1);
        host.fx.record();
        for _ in 0..300 {
            let inputs: [PlayerInput; 2] = [host.autopilot(0), host.autopilot(1)];
            host.step_crew(DT, &inputs);
        }
        let fx: Vec<Fx> = unpack(&pack(&host.fx.take_recorded())).unwrap();
        assert!(!fx.is_empty());
        assert!(host.fx.take_recorded().is_empty());

        let mut replica: World = replica_of(&host);
        let before: usize = replica.fx.particle_count();
        replica.fx.replay(fx);
        assert!(replica.fx.particle_count() > before);
    }
}
