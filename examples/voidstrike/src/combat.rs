use std::f32::consts::{PI, TAU};

use redixel::prelude::Vec2;

use crate::{
    combo::{Combo, Traits},
    common::{ARENA_SIZE, CHARGE_FULL_BONUS, PLAYER_SIZE, Rgb, Rng, distance_to_segment, from_angle, squares_overlap},
    deck::Ascent,
    effects::{Burn, CRIT_COLOR, CRIT_WORD, Effects},
    enemy::{Enemy, EnemyKind, SEGMENT_SIZE},
    pace::Paces,
    quirk::{Flaw, Quirk},
    relic::Relic,
    ship::Ship,
    upgrade::Upgrade,
    weapon::{Bullet, CRYO_COLOR, Split, WeaponStats, WeaponType},
    world::{Blast, Cue, Decoy, GRAVITON_AHEAD, GRAVITON_LIFE, Player, World},
};

/// How far ahead of the ship's middle its guns are.
pub const MUZZLE: f32 = 27.0;

/// How far a homing bullet looks for a target.
const HOMING_RANGE: f32 = 420.0;

/// How far around a combo reaches, how long the fire of an inferno burns, and
/// how many shards a shatter or shrapnel bursts into, each with what share of
/// the shot's damage.
const COMBO_REACH: f32 = 140.0;
const COMBO_FIRE: f32 = 2.2;
const SHARDS: usize = 6;
const SHARD_SHARE: f32 = 0.3;

/// How fast an enemy wraith that chases the ships turns towards them, in
/// radians a second; how fast it speeds up, and how fast it goes at most.
const SEEK_TURN: f32 = 1.9;
const SEEK_ACCEL: f32 = 240.0;
const SEEK_TOP: f32 = 470.0;
/// How far around a wraith that reaches a ship goes off, and its color.
const SEEKER_BLAST: f32 = 80.0;
pub const SEEKER_COLOR: Rgb = (200, 120, 255);

/// How hard a pulse laser's bolts turn once they seek, and how often they bounce
/// once they rebound.
const TRACKER_TURN: f32 = 3.5;
const REBOUNDS: u32 = 2;

/// How hard, and from how far, a plasma bolt drags enemies along.
const GRAVITY_PULL: f32 = 900.0;
const GRAVITY_REACH: f32 = 170.0;

/// How many enemies a railgun's hit arcs to, and the share of its damage, or of
/// its lance's.
const RAIL_ARCS: usize = 2;
const RAIL_ARC_SHARE: f32 = 0.4;
const LANCE_ARC_SHARE: f32 = 0.12;

/// How big a hammer's shells explode once they do, and how hard.
const QUAKE_BLAST: f32 = 75.0;
const QUAKE_DAMAGE: f32 = 18.0;

/// How many enemies a skewering needle goes through.
const SKEWER_PIERCE: u32 = 2;

/// How long a shot flies before it forks, how far apart its halves go, in radians,
/// and the share of its damage each does.
const FORK_TIME: f32 = 0.45;
const FORK_SPREAD: f32 = 0.35;
const FORK_DAMAGE: f32 = 0.75;

/// How much bigger each power core makes shots.
const CORE_SIZE: f32 = 0.1;

/// How far a critical hit hurts the enemies around, and the share of its damage.
const CRIT_REACH: f32 = 90.0;
const CRIT_SHARE: f32 = 0.4;

/// How fast armor sends a shot back, and how long until the next.
const DEFLECT_SPEED: f32 = 360.0;
const DEFLECT_REST: f32 = 0.15;

/// How many shots a railgun gets back for a kill.
const RECLAIMED: f32 = 2.0;

/// The share of a pickup's ammo that a full charge takes.
const CHARGED_AMMO: f32 = 0.2;
/// How many more enemies a shot fired standing still goes through with an anchor.
const ANCHOR_PIERCE: u32 = 2;
/// How hard the copy beside a ship hits for what the ship does.
const WING_SHARE: f32 = 0.6;
/// How hard those of the copy a chrono leaves hit instead.
const COPY_SHARE: f32 = 0.5;

/// How many rivets a recall fans out, how far apart, and how far its magnet
/// reaches, with no charge and more for a full one.
const RECALL_FAN: u32 = 5;
const RECALL_SPREAD: f32 = 0.18;
const RECALL_REACH: (f32, f32) = (300.0, 450.0);
/// How far a shield disc looks for the next foe to go on to, and how hard it
/// turns onto it; how far apart split discs fly, how big and how hard each is;
/// how long a saw-edged one grinds a foe, how often it bites and how hard.
const DISC_REACH: f32 = 260.0;
const DISC_HOMING: f32 = 14.0;
const SPLIT_FAN: f32 = 0.16;
const SPLIT_SIZE: f32 = 0.75;
const SPLIT_SHARE: f32 = 0.6;
const SAW_TIME: f32 = 0.4;
const SAW_BITE: f32 = 0.1;
const SAW_SHARE: f32 = 0.35;
/// How far to each side of its way the smaller comets a split one lets go of fly,
/// and how big they are and how hard they hit, next to it.
const COMET_FAN: f32 = 0.5;
const COMET_SIZE: f32 = 0.6;
const COMET_SHARE: f32 = 0.4;
/// How many stretches make up a shockwave going all around its ship, and how far
/// from its middle they start.
const WAVE_AROUND: u32 = 36;
const WAVE_START: f32 = 40.0;
/// How fast a phase blade flies.
const BLADE_SPEED: f32 = 760.0;
/// How long phase blades dance round their ship before they fly off, how far out,
/// how fast they get there, how fast they turn, in radians a second, and how far
/// ahead at least they are thrown to cross.
const DANCE_TIME: f32 = 0.7;
pub const DANCE_REACH: f32 = 72.0;
const DANCE_OUT: f32 = 0.15;
const DANCE_SPIN: f32 = 11.0;
const DANCE_AHEAD: f32 = 280.0;
/// The color of what a grudge lets out.
const GRUDGE_COLOR: Rgb = (255, 90, 60);
/// The color of a shot fired again by itself.
const ECHO_TINT: Rgb = (170, 140, 255);

/// How long after a shot of an echo gun it fires again, and how hard, and how far
/// off its charged shot opens, at least and at most.
const ECHO_DELAY: f32 = 0.22;
const ECHO_SHARE: f32 = 0.45;
const DEBT_RANGE: (f32, f32) = (90.0, 460.0);
/// How much of the damage done a hemophage mends, and the most for a hit.
const HEMOPHAGE: (f32, f32) = (0.01, 1.0);
/// How long after a charged shot it fires again by itself.
const DEJA_VU: f32 = 0.7;

/// How far lightning reaches from the ship, and then from enemy to enemy.
const ARC_REACH: f32 = 340.0;
const ARC_JUMP: f32 = 200.0;
const ARC_JUMPS: usize = 3;

/// How far a storm strikes, and how many enemies.
const STORM_REACH: f32 = 520.0;
const STORM_TARGETS: usize = 10;

/// How far a singularity pulls from, and how hard.
const WELL_REACH: f32 = 300.0;
const WELL_PULL: f32 = 1800.0;

/// How quickly it stops moving.
const WELL_DRAG: f32 = 2.5;

/// How many sparks fall into it each second.
pub(crate) const WELL_SPARKS: f32 = 6000.0;

/// How wide a cut a lance leaves through rock, for how wide it is.
const SCAR_SHARE: f32 = 0.6;

/// How many sparks fly off each enemy a lance goes through.
const LANCE_SPARKS: usize = 200;

/// How far a bullet may move between two checks for a hit.
const HIT_STEP: f32 = 20.0;

/// How far to each side the halves of a double shot leave.
const DOUBLE_SIDE: f32 = 8.0;

const DRONE_COOLDOWN: f32 = 0.7;
const DRONE_DAMAGE: f32 = 10.0;

/// `facing` turned towards `aim`, the short way round, by at most `most`.
pub(crate) fn spin(facing: f32, aim: f32, most: f32) -> f32 {
    let off: f32 = (aim - facing + PI).rem_euclid(TAU) - PI;
    facing + off.clamp(-most, most)
}

/// `from` turned `share` of the way into `to`.
fn heated((r, g, b): Rgb, (to_r, to_g, to_b): Rgb, share: f32) -> Rgb {
    let mix = |from: u8, to: u8| -> u8 { (f32::from(from) + (f32::from(to) - f32::from(from)) * share) as u8 };
    (mix(r, to_r), mix(g, to_g), mix(b, to_b))
}

impl World {
    /// Where the player's drones are.
    pub fn drones(&self, pilot: usize) -> impl Iterator<Item = Vec2> + use<> {
        let (count, time, pos): (u32, f32, Vec2) = (
            self.players[pilot].loadout.rank(Upgrade::Drone),
            self.time,
            self.players[pilot].pos,
        );
        (0..count).map(move |i: u32| pos + from_angle(time * 2.0 + PI * i as f32) * 44.0)
    }

    pub(crate) fn step_drones(&mut self, pilot: usize, dt: f32) {
        self.players[pilot].drone_cooldown -= dt;
        if self.players[pilot].drone_cooldown > 0.0 {
            return;
        }

        self.players[pilot].drone_cooldown = DRONE_COOLDOWN;
        for pos in self.drones(pilot) {
            if let Some(index) = self.nearest_enemy(pos, 450.0, &[]) {
                let dir: Vec2 = (self.enemies[index].pos - pos).normalise();
                self.bullets.push(Bullet {
                    damage: DRONE_DAMAGE * self.damage_multiplier(pilot),
                    size: 6.0,
                    owner: pilot,
                    ..Bullet::new(WeaponType::Pulse, pos, dir)
                });
            }
        }
    }

    /// The enemy nearest to `pos` that is within `reach` and not in `skipped`.
    fn nearest_enemy(&self, pos: Vec2, reach: f32, skipped: &[u32]) -> Option<usize> {
        (0..self.enemies.len())
            .filter(|&i: &usize| !skipped.contains(&self.enemies[i].id))
            .map(|i: usize| (i, (self.enemies[i].pos - pos).length()))
            .filter(|&(_, distance): &(usize, f32)| distance < reach)
            .min_by(|a: &(usize, f32), b: &(usize, f32)| a.1.total_cmp(&b.1))
            .map(|(i, _): (usize, f32)| i)
    }

    /// Where shots leave the ship, short of any wall it is pressed against.
    pub fn muzzle(&self, pilot: usize) -> Vec2 {
        self.arena
            .raycast(self.players[pilot].pos, from_angle(self.players[pilot].facing), MUZZLE)
    }

    /// What everything the player does is multiplied by right now. Bonuses add
    /// up rather than multiply each other.
    pub fn damage_multiplier(&self, pilot: usize) -> f32 {
        let desperate: bool = self.players[pilot].health < self.players[pilot].loadout.max_health() * 0.4;
        let mut factor: f32 = 1.0 + self.players[pilot].loadout.damage_bonus();
        if desperate && self.players[pilot].loadout.has(Upgrade::Meltdown) {
            factor += 0.6;
        }
        if self.players[pilot].charge >= 1.0 && self.players[pilot].loadout.has(Upgrade::Overdrive) {
            factor += 0.4;
        }
        if self.players[pilot].ambush > 0.0 {
            factor += self.players[pilot].loadout.ambush_bonus();
        }
        if self.players[pilot].gorged > 0.0 {
            factor += 0.25;
        }
        factor * self.might(pilot)
    }

    /// What everything a ship does is multiplied by for how far it ascended.
    pub fn might(&self, pilot: usize) -> f32 {
        self.players[pilot].loadout.ascension(Ascent::Guns)
    }

    /// What everything the player does with `weapon` is multiplied by right now.
    fn weapon_multiplier(&self, pilot: usize, weapon: WeaponType) -> f32 {
        self.damage_multiplier(pilot) + self.players[pilot].loadout.weapon_bonus(weapon) * self.might(pilot)
    }

    /// How long the weapon in hand takes between shots, in seconds.
    pub fn cooldown(&self, pilot: usize) -> f32 {
        self.players[pilot].loadout.cooldown(self.players[pilot].weapon()) / self.players[pilot].share(Flaw::Rate)
    }

    /// A shot of the weapon in hand, with everything that bears on it.
    pub(crate) fn forge(&self, pilot: usize, pos: Vec2, dir: Vec2) -> Bullet {
        let mut bullet: Bullet = self.plain_shot(pilot, self.players[pilot].weapon(), pos, dir);
        bullet.damage *= self.players[pilot].share(Flaw::Power);
        bullet.blast_damage *= self.players[pilot].share(Flaw::Power);
        if let Some(Quirk { perk, .. }) = self.players[pilot].quirk() {
            perk.lend(&mut bullet);
        }
        let player: &Player = &self.players[pilot];
        if player.loadout.holds(Relic::Anchor) && player.thrust == Vec2::ZERO && !player.boosting {
            bullet.pierce += ANCHOR_PIERCE;
        }
        bullet
    }

    /// A shot of any `weapon`, with every upgrade that bears on it.
    pub(crate) fn plain_shot(&self, pilot: usize, weapon: WeaponType, pos: Vec2, dir: Vec2) -> Bullet {
        let plain: Bullet = Bullet::new(weapon, pos, dir);
        let has = |upgrade: Upgrade| -> bool { self.players[pilot].loadout.has(upgrade) };
        let multiplier: f32 = self.weapon_multiplier(pilot, weapon);
        let damage: f32 = plain.damage * multiplier;
        let split = |share: f32| -> Option<Split> {
            Some(Split {
                weapon,
                count: 3,
                damage: damage * share,
            })
        };

        let mut bullet: Bullet = Bullet {
            damage,
            owner: pilot,
            size: plain.size * (1.0 + CORE_SIZE * self.players[pilot].loadout.rank(Upgrade::PowerCore) as f32),
            blast_damage: plain.blast_damage * multiplier,
            ..plain
        };
        for fusion in weapon.fusions().into_iter().filter(|u: &Upgrade| has(*u)) {
            match fusion {
                Upgrade::Tracker => bullet.homing = TRACKER_TURN,
                Upgrade::Rebound => bullet.bounces = REBOUNDS,
                Upgrade::Quake => {
                    bullet.blast = QUAKE_BLAST;
                    bullet.blast_damage = QUAKE_DAMAGE * multiplier;
                }
                Upgrade::Concussion => bullet.stuns = true,
                Upgrade::Skewer => bullet.pierce = SKEWER_PIERCE,
                Upgrade::Venom => bullet.venom = true,
                Upgrade::MassDriver => {
                    let stats: WeaponStats = weapon.stats();
                    bullet.damage = damage * stats.pellets as f32 * 1.15;
                    bullet.size = 21.0;
                    bullet.life = 1.3;
                    bullet.max_life = bullet.life;
                    bullet.pierce = 1;
                }
                Upgrade::Molten => bullet.ignites = true,
                Upgrade::Cryo => {
                    bullet.ignites = has(Upgrade::ChainReaction);
                    bullet.chills = true;
                    bullet.tint = Some(CRYO_COLOR);
                }
                Upgrade::Cluster => bullet.split = split(0.4),
                Upgrade::Warhead => {
                    bullet.blast = 110.0;
                    bullet.blast_damage = 35.0 * multiplier;
                }
                Upgrade::Conductor => bullet.arcs = true,
                Upgrade::Stasis => bullet.stuns = true,
                Upgrade::Fission => bullet.split = split(0.5),
                Upgrade::Gravity | Upgrade::Hooked => bullet.pull = GRAVITY_PULL,
                Upgrade::SplitDisc => {
                    bullet.damage = damage * SPLIT_SHARE;
                    bullet.size *= SPLIT_SIZE;
                }
                Upgrade::HotRivets => bullet.ignites = true,
                Upgrade::LiveWire => bullet.arcs = true,
                Upgrade::Barbed => bullet.venom = true,
                Upgrade::Phased => {
                    bullet.ghost = true;
                    bullet.pierce += 1;
                }
                _ => {}
            }
        }
        bullet
    }

    pub(crate) fn shoot(&mut self, pilot: usize) {
        let weapon: WeaponType = self.players[pilot].weapon();
        if weapon == WeaponType::Disc && self.discs_out(pilot) > 0 {
            return;
        }
        let stats: WeaponStats = weapon.stats();
        let facing: Vec2 = from_angle(self.players[pilot].facing);
        let muzzle: Vec2 = self.muzzle(pilot);

        self.players[pilot].volley += 1;
        if weapon == WeaponType::Tongue {
            self.lash(pilot, None);
            self.players[pilot].shoot_cooldown = self.cooldown(pilot);
            self.cue(Cue::Shoot(weapon));
            return;
        }
        let doubled: bool = self.players[pilot]
            .loadout
            .double_every()
            .is_some_and(|every: u32| self.players[pilot].volley.is_multiple_of(every));
        if doubled {
            let side: Vec2 = Vec2::new(-facing.y, facing.x) * DOUBLE_SIDE;
            self.volley(pilot, weapon, muzzle + side);
            self.volley(pilot, weapon, muzzle - side);
        } else {
            self.volley(pilot, weapon, muzzle);
        }
        let (first, again): (usize, usize) = (self.bullets.len(), self.echoes.len());
        let wings: Vec<(Vec2, f32)> = self
            .wings
            .iter()
            .filter(|w: &&Decoy| w.owner == pilot)
            .map(|w: &Decoy| (w.pos, w.facing))
            .collect();
        let aim: f32 = self.players[pilot].facing;
        for (wing, way) in wings {
            self.players[pilot].facing = way;
            self.volley(pilot, weapon, wing + from_angle(way) * PLAYER_SIZE);
        }
        self.players[pilot].facing = aim;
        let share: f32 = if self.players[pilot].loadout.ship == Ship::Chrono {
            COPY_SHARE
        } else {
            WING_SHARE
        };
        let late = self.echoes[again..]
            .iter_mut()
            .map(|echo: &mut (f32, Bullet)| &mut echo.1);
        for bullet in self.bullets[first..].iter_mut().chain(late) {
            bullet.damage *= share;
            bullet.blast_damage *= share;
        }

        let rush: f32 = if self.players[pilot].boosting && self.players[pilot].loadout.has(Upgrade::Afterburner) {
            1.4
        } else {
            1.0
        } * self.device_haste(pilot);
        self.players[pilot].shoot_cooldown = self.cooldown(pilot) / rush;
        self.players[pilot].vel -= facing * stats.recoil;
        let cost: f32 = self.players[pilot].loadout.ammo_per_shot();
        self.players[pilot].spend_ammo(cost);
        self.jolt(pilot, stats.recoil * 0.015);
        self.burst(muzzle, weapon.color(), 3, 110.0, 0.15, 8.0);
        self.cue(Cue::Shoot(weapon));
    }

    /// Fires everything a single shot of `weapon` takes, from `muzzle`, or for a
    /// beam, which cuts whatever is right up against the ship, from its middle.
    fn volley(&mut self, pilot: usize, weapon: WeaponType, muzzle: Vec2) {
        let stats: WeaponStats = weapon.stats();
        if weapon == WeaponType::Ion {
            let extra: usize = if self.players[pilot].loadout.has(Upgrade::Relay) {
                3
            } else {
                0
            };
            self.arc(pilot, ARC_JUMPS + extra);
            return;
        }

        let single: bool = weapon == WeaponType::Scatter && self.players[pilot].loadout.has(Upgrade::MassDriver);
        let split: bool = weapon == WeaponType::Disc && self.players[pilot].loadout.has(Upgrade::SplitDisc);
        let (pellets, spread): (usize, f32) = match () {
            _ if single => (1, stats.spread),
            _ if split => (2, SPLIT_FAN),
            _ => (stats.pellets, stats.spread),
        };
        for i in 0..pellets {
            let fan: f32 = (i as f32 - (pellets - 1) as f32 / 2.0) * spread;
            let angle: f32 = self.players[pilot].facing + fan + self.rng.signed() * stats.jitter;
            let bullet: Bullet = self.forge(pilot, muzzle, from_angle(angle));
            if weapon == WeaponType::Echo {
                self.echo(&bullet, ECHO_SHARE, ECHO_DELAY);
            }
            self.bullets.push(bullet);
        }
    }

    /// Has `shot` fire again by itself after `delay`, doing `share` of what it does,
    /// and once more after as long again if its ship's shots reverberate.
    fn echo(&mut self, shot: &Bullet, share: f32, delay: f32) {
        let again: bool = self.players[shot.owner].loadout.has(Upgrade::Reverb);
        for k in 0..if again { 2 } else { 1 } {
            self.echoes.push((
                delay * (k + 1) as f32,
                Bullet {
                    damage: shot.damage * share,
                    blast_damage: shot.blast_damage * share,
                    tint: Some(ECHO_TINT),
                    ..shot.clone()
                },
            ));
        }
    }

    /// Fires the echoes that are due.
    pub(crate) fn step_echoes(&mut self, dt: f32) {
        for echo in &mut self.echoes {
            echo.0 -= dt;
        }
        let due: Vec<(f32, Bullet)> = self
            .echoes
            .extract_if(.., |echo: &mut (f32, Bullet)| echo.0 <= 0.0)
            .collect();
        for (_, shot) in due {
            self.fx.spawn_ring(shot.pos, 24.0, shot.color());
            self.bullets.push(shot);
        }
    }

    /// Where the nearest enemy in sight of `pos` is, at most `reach` away.
    pub(crate) fn sighted(&self, pos: Vec2, reach: f32) -> Option<Vec2> {
        self.enemies
            .iter()
            .filter(|e: &&Enemy| !e.illusion && (e.pos - pos).length() < reach)
            .filter(|e: &&Enemy| self.arena.clear_path(pos, e.pos, 4.0))
            .min_by(|a: &&Enemy, b: &&Enemy| (a.pos - pos).length_sq().total_cmp(&(b.pos - pos).length_sq()))
            .map(|e: &Enemy| e.pos)
    }

    /// Lightning from the ship to the nearest enemy ahead of it, and on from
    /// there, each jump in sight of the last.
    fn arc(&mut self, pilot: usize, jumps: usize) {
        let facing: Vec2 = from_angle(self.players[pilot].facing);
        let mut from: Vec2 = self.players[pilot].pos;
        let bolt: Bullet = self.forge(pilot, from, facing);
        let color: Rgb = bolt.color();
        let mut struck: Vec<u32> = self
            .enemies
            .iter()
            .filter(|e: &&Enemy| (e.pos - from).normalise().dot(facing) < 0.4)
            .map(|e: &Enemy| e.id)
            .collect();

        for jump in 0..jumps {
            let reach: f32 = if jump == 0 { ARC_REACH } else { ARC_JUMP };
            let target: Option<usize> = self
                .nearest_enemy(from, reach, &struck)
                .filter(|&i: &usize| self.arena.clear_path(from, self.enemies[i].pos, 4.0));
            let Some(index) = target else {
                if jump == 0 {
                    self.fx.spawn_beam(from, self.arena.raycast(from, facing, 120.0), color);
                }
                return;
            };

            let to: Vec2 = self.enemies[index].pos;
            if jump == 0 {
                struck.clear();
            }
            struck.push(self.enemies[index].id);
            self.fx.spawn_beam(from, to, color);
            bolt.afflict(&mut self.enemies[index]);
            self.damage_enemy((pilot, Some(bolt.weapon)), index, bolt.damage, from, Vec2::ZERO);
            from = to;
        }
    }

    /// Lightning from the ship to every enemy around, walls or not.
    pub(crate) fn storm(&mut self, pilot: usize, targets: usize, damage: f32) {
        let from: Vec2 = self.players[pilot].pos;
        let bolt: Bullet = self.forge(pilot, from, Vec2::ZERO);
        let mut struck: Vec<u32> = Vec::new();
        self.fx.spawn_ring(from, STORM_REACH, bolt.color());

        while struck.len() < targets
            && let Some(index) = self.nearest_enemy(from, STORM_REACH, &struck)
        {
            struck.push(self.enemies[index].id);
            self.fx.spawn_beam(from, self.enemies[index].pos, bolt.color());
            self.fx.spawn_beam(from, self.enemies[index].pos, (255, 255, 255));
            bolt.afflict(&mut self.enemies[index]);
            self.damage_enemy((pilot, Some(bolt.weapon)), index, damage, from, Vec2::ZERO);
        }
    }

    /// Fires the charged shot. The weapon in hand decides what it is, and the
    /// charge how big and strong: damage grows faster than the time spent on
    /// it, and jumps at the end, so that charging longer always pays. Whatever
    /// the weapon has been fused with goes for this shot too.
    pub(crate) fn release_charge(&mut self, pilot: usize) {
        let charge: f32 = self.players[pilot].charge;
        let again: bool = charge >= 1.0 && std::mem::take(&mut self.players[pilot].spare_charge);
        self.players[pilot].charge = if again { 1.0 } else { 0.0 };
        self.players[pilot].charge_rest = if again {
            0.0
        } else {
            self.players[pilot].loadout.charge_rest() * charge
        };
        let growth: f32 = if charge >= 1.0 { CHARGE_FULL_BONUS } else { charge };
        let weapon: WeaponType = self.players[pilot].weapon();
        let charged: f32 = self.players[pilot].loadout.charged_bonus() * self.might(pilot);
        let multiplier: f32 =
            (self.weapon_multiplier(pilot, weapon) + charged) * self.players[pilot].share(Flaw::Power);
        let each: f32 = growth * multiplier;
        let spite: f32 = if weapon == WeaponType::Hammer && self.players[pilot].loadout.has(Upgrade::Grudge) {
            1.0 + std::mem::take(&mut self.players[pilot].grudge)
        } else {
            1.0
        };
        let power: f32 = each * charge * spite;
        let count = |full: u32| -> u32 { (full as f32 * charge).ceil() as u32 };
        let (pos, facing): (Vec2, f32) = (self.muzzle(pilot), self.players[pilot].facing);
        let graviton: bool = self.players[pilot].loadout.holds(Relic::Graviton);
        if graviton {
            self.bullets.push(Bullet {
                vel: from_angle(facing) * (GRAVITON_AHEAD * WELL_DRAG),
                size: 30.0,
                well: true,
                pull: WELL_PULL,
                life: GRAVITON_LIFE,
                max_life: GRAVITON_LIFE,
                damage: 0.0,
                charged: false,
                ..Bullet::new(WeaponType::Plasma, pos, Vec2::ZERO)
            });
        }
        let has = |upgrade: Upgrade| -> bool { self.players[pilot].loadout.has(upgrade) };
        let extra = |upgrade: Upgrade, amount: u32| -> u32 { if has(upgrade) { amount } else { 0 } };
        let (slugs, relays, blades): (bool, u32, u32) =
            (has(Upgrade::MassDriver), extra(Upgrade::Relay, 3), extra(Upgrade::Skewer, 2));
        let wider: f32 = if has(Upgrade::Gravity) { 1.5 } else { 1.0 };
        let fission: bool = has(Upgrade::Fission);
        let mut plain: Bullet = Bullet {
            charged: true,
            ..self.forge(pilot, pos, from_angle(facing))
        };
        if graviton {
            let ((r, g, b), (wr, wg, wb)): (Rgb, Rgb) = (plain.color(), WeaponType::Plasma.color());
            plain.tint = Some((r / 2 + wr / 2, g / 2 + wg / 2, b / 2 + wb / 2));
        }
        let towards = |angle: f32| -> Vec2 { from_angle(facing + angle) };
        let fanned = |i: u32, count: u32, spread: f32| -> f32 { (i as f32 - (count - 1) as f32 / 2.0) * spread };

        match weapon {
            WeaponType::Pulse => self.bullets.push(Bullet {
                size: 18.0 + 24.0 * charge,
                damage: 110.0 * power,
                pierce: count(3),
                blast: 40.0 + 60.0 * charge,
                blast_damage: 60.0 * power,
                hops: extra(Upgrade::SplitComet, 1),
                ..plain
            }),
            WeaponType::Hammer => {
                let around: bool = has(Upgrade::FullCircle);
                let shells: u32 = if around { WAVE_AROUND } else { count(9) };
                for i in 0..shells {
                    let (way, from): (Vec2, Vec2) = if around {
                        let way: Vec2 = towards(TAU * i as f32 / shells as f32);
                        (way, self.players[pilot].pos + way * WAVE_START)
                    } else {
                        (towards(fanned(i, shells, 0.15)), plain.pos)
                    };
                    self.bullets.push(Bullet {
                        pos: from,
                        vel: way * 620.0,
                        size: 30.0,
                        damage: 32.0 * power,
                        life: 0.55,
                        max_life: 0.55,
                        pierce: 99,
                        blast: plain.blast * 0.6,
                        blast_damage: plain.blast_damage * 0.5,
                        tint: if spite > 1.05 {
                            Some(heated(plain.color(), GRUDGE_COLOR, spite - 1.0))
                        } else {
                            plain.tint
                        },
                        ..plain.clone()
                    });
                }
            }
            WeaponType::Needle => {
                let blades: u32 = count(3) + blades;
                let dances: bool = has(Upgrade::BladeDance);
                let ship: Vec2 = self.players[pilot].pos;
                for i in 0..blades {
                    let round: Vec2 = towards(TAU * i as f32 / blades as f32);
                    self.bullets.push(Bullet {
                        pos: if dances { ship + round } else { plain.pos },
                        orbit: if dances { DANCE_TIME } else { 0.0 },
                        vel: if dances {
                            Vec2::new(-round.y, round.x) * BLADE_SPEED
                        } else {
                            towards(fanned(i, blades, 0.24)) * BLADE_SPEED
                        },
                        size: 24.0,
                        damage: 27.0 * power,
                        life: 1.0,
                        max_life: 1.0,
                        pierce: 99,
                        returns: true,
                        ..plain.clone()
                    });
                }
            }
            WeaponType::Scatter => {
                let pellets: u32 = count(if slugs { 8 } else { 32 });
                for i in 0..pellets {
                    self.bullets.push(Bullet {
                        vel: towards(TAU * i as f32 / pellets as f32) * plain.vel.length(),
                        damage: if slugs { 80.0 } else { 22.0 } * each,
                        life: 0.6,
                        max_life: 0.6,
                        charged: false,
                        ..plain.clone()
                    });
                }
            }
            WeaponType::Flare => self.bullets.push(Bullet {
                vel: from_angle(facing) * 430.0,
                size: 18.0 + 15.0 * charge,
                damage: 50.0 * power,
                life: 0.9,
                max_life: 0.9,
                blast: 40.0 + 60.0 * charge,
                blast_damage: 45.0 * power,
                split: Some(Split {
                    weapon,
                    count: count(18),
                    damage: weapon.stats().damage * multiplier,
                }),
                ..plain
            }),
            WeaponType::Missiles => {
                let missiles: u32 = count(10);
                for i in 0..missiles {
                    self.bullets.push(Bullet {
                        vel: towards(fanned(i, missiles, 0.28)) * plain.vel.length(),
                        damage: 32.0 * each,
                        blast_damage: plain.blast_damage * 0.6,
                        charged: false,
                        ..plain.clone()
                    });
                }
            }
            WeaponType::Railgun => self.bullets.push(Bullet {
                size: 12.0 + 18.0 * charge,
                damage: 240.0 * power,
                pierce: 99,
                ghost: true,
                life: 1.2,
                ..plain
            }),
            WeaponType::Plasma => self.bullets.push(Bullet {
                vel: from_angle(facing) * 420.0,
                size: 18.0 + 21.0 * charge,
                well: true,
                pull: WELL_PULL * wider,
                split: fission.then_some(Split {
                    weapon,
                    count: 3,
                    damage: 40.0 * power,
                }),
                life: 0.8 + 1.2 * charge,
                blast: 60.0 + 100.0 * charge,
                blast_damage: 110.0 * power,
                ..plain
            }),
            WeaponType::Ion => self.storm(pilot, (count(STORM_TARGETS as u32) + relays) as usize, 65.0 * each),
            WeaponType::Disc => self.raise_mirror(pilot, charge),
            WeaponType::Rivet => {
                for i in 0..RECALL_FAN {
                    self.bullets.push(Bullet {
                        vel: towards(fanned(i, RECALL_FAN, RECALL_SPREAD)) * plain.vel.length(),
                        damage: 30.0 * power,
                        charged: false,
                        ..plain.clone()
                    });
                }
                let (least, more): (f32, f32) = RECALL_REACH;
                self.recall_rivets(pilot, least + more * charge, 14.0 * power);
            }
            WeaponType::Tongue => self.lash(pilot, Some(charge)),
            WeaponType::Echo => {
                let speed: f32 = 560.0;
                let range: f32 = self.players[pilot].sight.clamp(DEBT_RANGE.0, DEBT_RANGE.1);
                self.bullets.push(Bullet {
                    vel: from_angle(facing) * speed,
                    size: 15.0 + 9.0 * charge,
                    damage: 24.0 * power,
                    blast: charge,
                    blast_damage: 45.0 * power,
                    life: range / speed,
                    max_life: range / speed,
                    ..plain
                });
            }
        }

        let color: Rgb = weapon.color();
        self.players[pilot].vel -= from_angle(facing) * (350.0 * charge);
        self.jolt(pilot, 4.0 + 8.0 * charge);
        self.fx.spawn_ring(pos, 50.0 + 60.0 * charge, color);
        if spite > 1.05 {
            let above: Vec2 = self.players[pilot].pos + Vec2::Y * 50.0;
            self.fx.spawn_popup(above, format!("GRUDGE X{spite:.1}"), GRUDGE_COLOR);
            self.fx
                .spawn_wave(self.players[pilot].pos, 130.0 * spite, 0.4, GRUDGE_COLOR);
            self.fx.spawn_glare(0.25 * (spite - 1.0));
            self.jolt(pilot, 8.0 * (spite - 1.0));
        }
        if again {
            self.fx.spawn_popup(self.players[pilot].pos, "ONE MORE!".into(), color);
        }
        if charge >= 1.0 {
            self.fx
                .spawn_popup(self.players[pilot].pos - Vec2::Y * 60.0, weapon.charged_name().into(), color);
        }
        self.players[pilot].shoot_cooldown = weapon.stats().cooldown;
        self.players[pilot].spend_ammo(weapon.stats().ammo * CHARGED_AMMO * charge);
        self.burst(pos, color, 24, 320.0, 0.4, 8.0);
        self.cue(match weapon {
            WeaponType::Disc => Cue::Mirror,
            WeaponType::Rivet => Cue::Magnet,
            WeaponType::Tongue => Cue::Hook,
            _ => Cue::ChargedShot,
        });
        let player: &mut Player = &mut self.players[pilot];
        if player.loadout.holds(Relic::DejaVu) && player.deja.is_none() {
            player.deja = Some((charge, DEJA_VU));
        }
    }

    /// Moves every bullet and resolves what it hits, in steps short enough for
    /// the fastest not to skip over anything.
    pub(crate) fn step_combat(&mut self, dt: f32, trail_due: bool) {
        let fastest: f32 = self.bullets.iter().map(|b: &Bullet| b.vel.length()).fold(0.0, f32::max);
        let steps: usize = ((fastest * dt / HIT_STEP).ceil() as usize).max(1);

        self.step_wells(dt);
        self.step_lashes(dt);
        self.step_leeches(dt);
        self.step_mirrors(dt);
        for step in 0..steps {
            self.step_bullets(dt / steps as f32, trail_due && step == 0);
            self.resolve_hits();
        }
    }

    /// Has the bullets that pull drag enemies along, singularities hardest of
    /// all as they slow to a halt.
    fn step_wells(&mut self, dt: f32) {
        for well in self.bullets.iter_mut().filter(|b: &&mut Bullet| b.pull > 0.0) {
            let reach: f32 = if well.well {
                WELL_REACH * well.pull / WELL_PULL
            } else {
                GRAVITY_REACH
            };
            for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.kind.is_boss()) {
                let gap: Vec2 = well.pos - enemy.pos;
                if gap.length() < reach {
                    enemy.vel += gap.normalise() * (well.pull * dt);
                }
            }
            if !well.well {
                continue;
            }

            well.vel *= (1.0 - WELL_DRAG * dt).max(0.0);
            let sparks: usize = (WELL_SPARKS * dt + self.rng.unit()) as usize;
            for _ in 0..sparks {
                let angle: f32 = self.rng.unit() * TAU;
                self.fx.spawn_inflow(well.pos, 120.0, angle, well.color());
            }
        }
    }

    pub(crate) fn step_bullets(&mut self, dt: f32, trail_due: bool) {
        let mut sparks: Vec<(Vec2, Vec2, Rgb)> = Vec::new();
        let mut scars: Vec<(Vec2, Vec2, f32)> = Vec::new();
        let mut ripples: Vec<(Vec2, Vec2, Rgb)> = Vec::new();
        let mut caught: Vec<usize> = Vec::new();
        let mut bites: Vec<(usize, usize)> = Vec::new();
        let mut moving_on: Vec<usize> = Vec::new();
        let mut driven: Vec<(usize, Vec2)> = Vec::new();
        let mut thrown: Vec<(Vec2, Rgb)> = Vec::new();
        let ships: Vec<Vec2> = self.players.iter().map(|p: &Player| p.pos).collect();
        let homes: Vec<Option<Vec2>> = self
            .players
            .iter()
            .map(|p: &Player| p.alive().then_some(p.pos))
            .collect();
        let on_map =
            |pos: Vec2| -> bool { (0.0..=ARENA_SIZE.x).contains(&pos.x) && (0.0..=ARENA_SIZE.y).contains(&pos.y) };

        let paces: Paces = self.paces();
        for (index, bullet) in self.bullets.iter_mut().enumerate() {
            let dt: f32 = if bullet.friendly { dt } else { dt * paces.at(bullet.pos) };
            if bullet.orbit > 0.0 {
                let owner: &Player = &self.players[bullet.owner.min(self.players.len() - 1)];
                bullet.destroyed |= !owner.alive();
                if Self::dance(bullet, (owner.pos, owner.facing, owner.sight), dt) {
                    thrown.push((bullet.pos, bullet.color()));
                }
                continue;
            }
            if bullet.grind > 0.0 {
                let on: Option<usize> = bullet
                    .struck
                    .last()
                    .and_then(|id: &u32| self.enemies.iter().position(|e: &Enemy| e.id == *id));
                let before: f32 = bullet.grind;
                bullet.grind = if on.is_some() {
                    (bullet.grind - dt).max(0.0)
                } else {
                    0.0
                };
                if let Some(target) = on {
                    bullet.pos = self.enemies[target].pos;
                    if (before / SAW_BITE).ceil() != (bullet.grind / SAW_BITE).ceil() {
                        bites.push((index, target));
                    }
                }
                if bullet.grind <= 0.0 {
                    moving_on.push(index);
                }
                continue;
            }
            let ahead: Vec2 = bullet.pos + bullet.vel * dt;
            let walled: bool = !bullet.ghost && self.arena.solid_at(ahead) && !self.arena.solid_at(bullet.pos);
            if walled && !bullet.returns && !bullet.back && bullet.weapon == WeaponType::Disc && !bullet.charged {
                bullet.back = true;
                bullet.homing = 0.0;
                bullet.struck.clear();
            }
            let halfway: bool = bullet.life < bullet.max_life / 2.0 || !on_map(ahead) || walled;
            if bullet.returns && halfway {
                bullet.returns = false;
                bullet.back = true;
                let ship: Vec2 = ships[bullet.owner.min(ships.len() - 1)];
                bullet.vel = (ship - bullet.pos).normalise() * bullet.vel.length();
                bullet.struck.clear();
            }
            if bullet.back {
                match homes[bullet.owner.min(homes.len() - 1)] {
                    Some(ship) if distance_to_segment(ship, bullet.pos, bullet.pos + bullet.vel * dt) < PLAYER_SIZE => {
                        bullet.destroyed = true;
                        if bullet.weapon == WeaponType::Disc && !bullet.charged {
                            caught.push(bullet.owner);
                        }
                    }
                    Some(ship) => {
                        bullet.vel = (ship - bullet.pos).normalise() * bullet.vel.length();
                        bullet.life += dt;
                    }
                    None => bullet.back = false,
                }
            }
            if bullet.friendly && bullet.homing > 0.0 {
                Self::home_in(bullet, &self.enemies, dt);
            }
            if bullet.seeks {
                let nearest: Option<Vec2> = homes.iter().flatten().copied().min_by(|a: &Vec2, b: &Vec2| {
                    (*a - bullet.pos).length_sq().total_cmp(&(*b - bullet.pos).length_sq())
                });
                if let Some(ship) = nearest {
                    let speed: f32 = (bullet.vel.length() + SEEK_ACCEL * dt).min(SEEK_TOP);
                    let (now, want): (f32, Vec2) = (bullet.vel.y.atan2(bullet.vel.x), ship - bullet.pos);
                    let off: f32 = (want.y.atan2(want.x) - now + PI).rem_euclid(TAU) - PI;
                    bullet.vel = from_angle(now + off.clamp(-SEEK_TURN * dt, SEEK_TURN * dt)) * speed;
                }
            }

            let from: Vec2 = bullet.pos;
            let to: Vec2 = from + bullet.vel * dt;
            bullet.life -= dt;

            if !bullet.ghost && self.arena.solid_at(to) && !self.arena.solid_at(from) {
                sparks.push((from, -bullet.vel.normalise(), bullet.color()));
                if bullet.weapon == WeaponType::Rivet && !bullet.charged && !bullet.back {
                    driven.push((bullet.owner, from));
                }
                if bullet.bounces > 0 {
                    bullet.bounces -= 1;
                    bullet.struck.clear();
                    let hit_x: bool = self.arena.solid_at(Vec2::new(to.x, from.y));
                    let hit_y: bool = self.arena.solid_at(Vec2::new(from.x, to.y));
                    let corner: bool = !hit_x && !hit_y;
                    if hit_x || corner {
                        bullet.vel.x = -bullet.vel.x;
                    }
                    if hit_y || corner {
                        bullet.vel.y = -bullet.vel.y;
                    }
                } else {
                    bullet.destroyed = true;
                }
            } else {
                bullet.pos = to;
                let (inside, was): (bool, bool) = (self.arena.solid_at(to), self.arena.solid_at(from));
                let lance: bool = bullet.charged && bullet.weapon == WeaponType::Railgun;
                if bullet.ghost && lance && (inside || was) {
                    scars.push((from, to, bullet.size * SCAR_SHARE));
                } else if bullet.ghost && inside != was {
                    ripples.push((if inside { to } else { from }, bullet.vel.normalise(), bullet.color()));
                }
            }

            if bullet.life <= 0.0 || !on_map(bullet.pos) {
                bullet.destroyed = true;
            }

            if trail_due && bullet.charged && !bullet.well {
                Self::shed_wake(bullet, &mut self.fx, &mut self.rng);
            } else if trail_due {
                let drift: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 25.0;
                self.fx
                    .spawn_spark(bullet.pos, drift, bullet.color(), 0.25, bullet.spark_size());
            }
        }

        for (pos, back, color) in sparks {
            let seed: f32 = self.rng.unit() * 100.0;
            self.fx.spawn_spray(pos, back, color, seed);
        }
        for (from, to, width) in scars {
            self.fx.spawn_scar(from, to, width);
        }
        for (index, target) in bites {
            let bullet: &Bullet = &self.bullets[index];
            let (pilot, damage, from): (usize, f32, Vec2) =
                (bullet.owner.min(self.players.len() - 1), bullet.damage * SAW_SHARE, bullet.pos);
            let color: Rgb = bullet.color();
            self.damage_enemy((pilot, Some(WeaponType::Disc)), target, damage, from, Vec2::ZERO);
            self.burst(from, color, 4, 240.0, 0.2, 3.0);
        }
        for index in moving_on {
            self.next_hop(index);
        }
        if !thrown.is_empty() {
            self.cue(Cue::Shoot(WeaponType::Needle));
        }
        for (pos, color) in thrown {
            self.fx.spawn_ring(pos, 30.0, color);
            self.burst(pos, color, 8, 220.0, 0.3, 4.0);
        }
        for (owner, pos) in driven {
            self.drive_rivet(owner.min(self.players.len() - 1), pos, None);
        }
        for pilot in caught {
            self.players[pilot].shoot_cooldown = 0.0;
            self.caught.push(pilot);
            self.cue(Cue::DiscCatch);
        }
        for (pos, along, color) in ripples {
            self.fx.spawn_ripple(pos, along, color);
        }
        self.fork_bullets();
    }

    /// Turns a phase blade on round its ship, at `ship`, cutting whatever it has not
    /// yet this half turn; once its dance is over, throws it at what the ship aims
    /// at, `sight` away along `facing`, by then. Whether it just did.
    fn dance(blade: &mut Bullet, (ship, facing, sight): (Vec2, f32, f32), dt: f32) -> bool {
        let before: f32 = blade.orbit;
        blade.orbit = (blade.orbit - dt).max(0.0);
        let danced: f32 = DANCE_TIME - blade.orbit;
        let angle: f32 = blade.vel.y.atan2(blade.vel.x) - std::f32::consts::FRAC_PI_2 + DANCE_SPIN * dt;
        let out: Vec2 = from_angle(angle);
        blade.pos = ship + out * (DANCE_REACH * (danced / DANCE_OUT).min(1.0)).max(1.0);
        blade.vel = Vec2::new(-out.y, out.x) * (DANCE_SPIN * DANCE_REACH);
        let half: f32 = std::f32::consts::PI / DANCE_SPIN;
        if (before / half).ceil() != (blade.orbit / half).ceil() {
            blade.struck.clear();
        }
        if blade.orbit > 0.0 {
            return false;
        }
        let aim: Vec2 = ship + from_angle(facing) * sight.max(DANCE_AHEAD);
        blade.vel = (aim - blade.pos).normalise() * BLADE_SPEED;
        blade.struck.clear();
        true
    }

    /// How many shield discs of the ship `pilot` are out, which it has to catch
    /// before it throws another.
    pub(crate) fn discs_out(&self, pilot: usize) -> usize {
        self.bullets
            .iter()
            .filter(|b: &&Bullet| b.friendly && b.owner == pilot && b.weapon == WeaponType::Disc && !b.charged)
            .filter(|b: &&Bullet| !b.destroyed)
            .count()
    }

    /// Has the shield disc at `index`, having just hit a foe, grind it first if
    /// it is saw-edged, or go on to the next.
    fn hop_disc(&mut self, index: usize) {
        let pilot: usize = self.bullets[index].owner.min(self.players.len() - 1);
        let saw: bool = self.players[pilot].loadout.has(Upgrade::SawEdge);
        self.cue(Cue::DiscHop);
        let disc: &mut Bullet = &mut self.bullets[index];
        disc.returns = false;
        disc.life = disc.max_life;
        if saw {
            disc.grind = SAW_TIME;
            return;
        }
        self.next_hop(index);
    }

    /// Sends the shield disc at `index` on to the nearest foe it has not hit yet
    /// close enough, if it has hops left, or back to its ship.
    fn next_hop(&mut self, index: usize) {
        let speed: f32 = WeaponType::Disc.stats().speed;
        let disc: &Bullet = &self.bullets[index];
        let next: Option<Vec2> = self
            .enemies
            .iter()
            .filter(|e: &&Enemy| !e.illusion && !e.barrier && !disc.struck.contains(&e.id))
            .map(|e: &Enemy| e.pos)
            .filter(|pos: &Vec2| (*pos - disc.pos).length() < DISC_REACH)
            .min_by(|a: &Vec2, b: &Vec2| (*a - disc.pos).length_sq().total_cmp(&(*b - disc.pos).length_sq()));
        let disc: &mut Bullet = &mut self.bullets[index];
        match next.filter(|_| disc.hops > 0) {
            Some(pos) => {
                disc.hops -= 1;
                disc.vel = (pos - disc.pos).normalise() * speed;
                disc.homing = DISC_HOMING;
            }
            None => {
                disc.back = true;
                disc.homing = 0.0;
                disc.vel = disc.vel.normalise() * speed;
            }
        }
    }

    /// Splits the shots that do so in flight, once they are well on their way.
    fn fork_bullets(&mut self) {
        let ripe = |b: &mut Bullet| -> bool { b.forks > 0 && b.max_life - b.life > FORK_TIME && !b.destroyed };
        let forking: Vec<Bullet> = self.bullets.extract_if(.., ripe).collect();

        for bullet in forking {
            let angle: f32 = bullet.vel.y.atan2(bullet.vel.x);
            let count: u32 = bullet.forks + 1;
            for i in 0..count {
                let turn: f32 = (i as f32 - (count - 1) as f32 / 2.0) * FORK_SPREAD;
                self.bullets.push(Bullet {
                    vel: from_angle(angle + turn) * bullet.vel.length(),
                    damage: bullet.damage * FORK_DAMAGE,
                    forks: 0,
                    ..bullet.clone()
                });
            }
        }
    }

    /// Leaves what a charged shot does to the space it crosses: rings spreading
    /// out, and sparks thrown to both sides like the wake of a ship.
    fn shed_wake(bullet: &Bullet, fx: &mut Effects, rng: &mut Rng) {
        let dir: Vec2 = bullet.vel.normalise();
        let side: Vec2 = Vec2::new(-dir.y, dir.x);
        let stern: Vec2 = bullet.pos - dir * (bullet.size * 0.8);
        fx.spawn_ring(stern, bullet.size * 0.9, bullet.color());

        for direction in [-1.0, 1.0] {
            let thrown: Vec2 = side * (direction * (70.0 + rng.unit() * 130.0)) - dir * (rng.unit() * 120.0);
            let color: Rgb = if rng.unit() < 0.4 {
                (255, 255, 255)
            } else {
                bullet.color()
            };
            fx.spawn_spark(stern, thrown, color, 0.45, 6.0);
        }
    }

    fn home_in(bullet: &mut Bullet, enemies: &[Enemy], dt: f32) {
        let target: Option<Vec2> = enemies
            .iter()
            .filter(|e: &&Enemy| !bullet.struck.contains(&e.id))
            .map(|e: &Enemy| e.pos - bullet.pos)
            .filter(|gap: &Vec2| gap.length() < HOMING_RANGE && gap.dot(bullet.vel) > 0.0)
            .min_by(|a: &Vec2, b: &Vec2| a.length_sq().total_cmp(&b.length_sq()));

        if let Some(gap) = target {
            let speed: f32 = bullet.vel.length();
            let turned: Vec2 = bullet.vel.lerp(gap.normalise() * speed, (dt * bullet.homing).min(1.0));
            if turned.length_sq() > 1.0 {
                bullet.vel = turned.normalise() * speed;
            }
        }
    }

    /// Hurts an enemy from `from`, sometimes doubly, and knocks it by `push`,
    /// counting it to the ship `pilot` and the `weapon` it was dealt with.
    pub(crate) fn damage_enemy(
        &mut self,
        (pilot, weapon): (usize, Option<WeaponType>),
        index: usize,
        damage: f32,
        from: Vec2,
        push: Vec2,
    ) {
        let critical: bool = self.rng.unit() < self.players[pilot].loadout.crit_chance();
        let damage: f32 = if critical {
            damage * self.players[pilot].loadout.crit_multiplier()
        } else {
            damage
        };
        let enemy: &mut Enemy = &mut self.enemies[index];
        let late: bool = (enemy.chill > 0.0 || enemy.lag > 0.0) && self.players[pilot].loadout.has(Upgrade::Paradox);
        let damage: f32 = if late { damage * 1.3 } else { damage };
        let (id, pos, kind): (u32, Vec2, EnemyKind) = (enemy.id, enemy.pos, enemy.kind);
        let before: f32 = enemy.health.max(0.0);
        if !enemy.hurt(damage, from) {
            let edge: Vec2 = pos + (from - pos).normalise() * (kind.stats().size / 2.0);
            self.burst(edge, (200, 220, 255), 4, 220.0, 0.25, 4.0);
            self.cue(Cue::Blocked);
            return;
        }

        enemy.flash = 0.08;
        enemy.slayer = pilot;
        if !kind.is_boss() {
            enemy.vel += push;
        }
        let dealt: f32 = before - enemy.health.max(0.0);
        self.fx.spawn_number(id, pos, dealt, critical);
        self.credit(pilot, weapon, dealt);
        if self.players[pilot].loadout.holds(Relic::Hemophage) {
            self.heal(pilot, (dealt * HEMOPHAGE.0).min(HEMOPHAGE.1));
        }
        self.burst(pos, kind.stats().color, 5, 200.0, 0.3, 5.0);
        if critical {
            self.spread_critical((pilot, weapon), id, pos, damage * CRIT_SHARE);
        }
        self.cue(Cue::Hit);
    }

    /// Has a critical hit on the enemy `id` at `pos` hurt the ones around it.
    fn spread_critical(&mut self, (pilot, weapon): (usize, Option<WeaponType>), id: u32, pos: Vec2, damage: f32) {
        self.fx.spawn_popup(pos, CRIT_WORD.into(), CRIT_COLOR);
        self.fx.spawn_ring(pos, CRIT_REACH, CRIT_COLOR);
        let mut spread: f32 = 0.0;
        for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| e.id != id) {
            let before: f32 = enemy.health.max(0.0);
            if (enemy.pos - pos).length() < CRIT_REACH && enemy.hurt(damage, pos) {
                enemy.flash = 0.08;
                enemy.slayer = pilot;
                let dealt: f32 = before - enemy.health.max(0.0);
                self.fx.spawn_number(enemy.id, enemy.pos, dealt, false);
                spread += dealt;
            }
        }
        self.credit(pilot, weapon, spread);
    }

    /// Resolves bullets against enemies, the ships, and each other.
    pub(crate) fn resolve_hits(&mut self) {
        let mut damage_taken: Vec<f32> = vec![0.0; self.players.len()];

        for i in 0..self.bullets.len() {
            let bullet: &mut Bullet = &mut self.bullets[i];
            if bullet.destroyed || bullet.well {
                continue;
            }

            if bullet.friendly {
                self.hit_enemies(i);
                continue;
            }
            let (pos, size, damage): (Vec2, f32, f32) = (bullet.pos, bullet.size, bullet.damage);
            if self.hit_beacon(pos, size, damage) {
                self.bullets[i].destroyed = true;
                continue;
            }
            let bullet: &mut Bullet = &mut self.bullets[i];
            let struck: Option<usize> = self.players.iter().position(|p: &Player| {
                p.alive() && p.invulnerable <= 0.0 && squares_overlap(bullet.pos, bullet.size, p.pos, PLAYER_SIZE)
            });
            if let Some(pilot) = struck {
                bullet.destroyed = true;
                if bullet.seeks {
                    let (pos, damage): (Vec2, f32) = (bullet.pos, bullet.damage);
                    self.blasts.push(Blast {
                        pos,
                        radius: SEEKER_BLAST,
                        enemy_damage: 0.0,
                        player_damage: damage,
                        color: SEEKER_COLOR,
                        owner: None,
                        burn: Burn::Goo,
                        weapon: None,
                        heavy: false,
                    });
                } else {
                    damage_taken[pilot] = damage_taken[pilot].max(bullet.damage);
                }
            }
        }

        self.cancel_bullets();
        for (pilot, damage) in damage_taken.into_iter().enumerate() {
            self.hurt_player(pilot, damage);
        }
        self.sweep_bullets();
    }

    /// Lands the bullet at `index` on the first enemy it touches anew.
    fn hit_enemies(&mut self, index: usize) {
        let bullet: &mut Bullet = &mut self.bullets[index];
        let touched: Option<usize> = self.enemies.iter().position(|e: &Enemy| {
            let solid: bool = !e.phased() && !e.airborne();
            solid
                && squares_overlap(bullet.pos, bullet.size, e.pos, e.kind.stats().size)
                && !bullet.struck.contains(&e.id)
        });
        let body: Option<(usize, bool)> = self.enemies.iter().enumerate().find_map(|(i, e): (usize, &Enemy)| {
            let last: usize = e.trail.len().saturating_sub(1);
            e.trail
                .iter()
                .position(|piece: &Vec2| squares_overlap(bullet.pos, bullet.size, *piece, SEGMENT_SIZE))
                .filter(|_: &usize| !bullet.struck.contains(&e.id))
                .map(|k: usize| (i, k == last))
        });
        let touched: Option<usize> = match body {
            Some((i, true)) => Some(i),
            Some((_, false)) => {
                let pos: Vec2 = bullet.pos;
                bullet.destroyed = true;
                self.burst(pos, (200, 220, 255), 4, 220.0, 0.25, 4.0);
                self.cue(Cue::Blocked);
                return;
            }
            None => touched,
        };
        let Some(target) = touched else { return };
        if self.enemies[target].deflects(bullet.pos) {
            self.deflect(index, target);
            return;
        }

        bullet.struck.push(self.enemies[target].id);
        if bullet.pierce == 0 {
            bullet.destroyed = true;
        } else {
            bullet.pierce -= 1;
        }

        let enemy: &mut Enemy = &mut self.enemies[target];
        let (pos, kind): (Vec2, EnemyKind) = (enemy.pos, enemy.kind);
        bullet.afflict(enemy);

        let damage: f32 = bullet.current_damage();
        let shove: f32 = bullet.weapon.stats().shove
            * match (bullet.charged, bullet.weapon) {
                (true, _) => 1.5,
                _ => 1.0,
            };
        let disc: bool = bullet.weapon == WeaponType::Disc && !bullet.charged && !bullet.back;
        let rivet: bool = bullet.weapon == WeaponType::Rivet && !bullet.charged && !bullet.back;
        let force: f32 = 300.0 * (damage / 20.0).min(1.5) * (PLAYER_SIZE / kind.stats().size) * shove;
        let (from, color): (Vec2, Rgb) = (bullet.pos, bullet.color());
        let push: Vec2 = bullet.vel.normalise() * force;
        let (lance, arcs, rail): (bool, bool, bool) = (bullet.ghost, bullet.arcs, bullet.weapon == WeaponType::Railgun);
        let pilot: usize = bullet.owner.min(self.players.len() - 1);
        let shot: WeaponType = bullet.weapon;
        let combos: Vec<Combo> = if bullet.shard {
            Vec::new()
        } else {
            Traits::of(bullet).combos()
        };
        if shot == WeaponType::Pulse && self.bullets[index].charged && self.bullets[index].hops > 0 {
            self.split_comet(index);
        }
        if lance && rail {
            self.burst(pos, kind.stats().color, LANCE_SPARKS, 260.0, 0.4, 5.0);
        }
        self.damage_enemy((pilot, Some(shot)), target, damage, from, push);
        if rivet {
            let (id, size): (u32, f32) = (self.enemies[target].id, kind.stats().size);
            self.drive_rivet(pilot, from, Some((id, pos, size)));
        }
        if disc {
            let reach: f32 = (self.bullets[index].size + kind.stats().size) / 2.0;
            let away: Vec2 = (self.bullets[index].pos - pos).normalise();
            self.bullets[index].pos = pos + away * reach;
            self.hop_disc(index);
        }
        if rail && self.players[pilot].loadout.has(Upgrade::Recycler) && self.enemies[target].health <= 0.0 {
            let room: f32 = self.room(pilot);
            self.players[pilot].reload(RECLAIMED, room);
        }
        if arcs {
            let share: f32 = if lance { LANCE_ARC_SHARE } else { RAIL_ARC_SHARE };
            self.arc_from((pilot, Some(shot)), target, damage * share, color);
        }
        for combo in combos {
            self.set_off_combo(combo, (pilot, shot), pos, damage);
        }
    }

    /// Has the comet at `index` let go of two smaller ones, one to each side of its
    /// way, which leave alone whatever it hit.
    fn split_comet(&mut self, index: usize) {
        self.bullets[index].hops = 0;
        let comet: Bullet = self.bullets[index].clone();
        let heading: f32 = comet.vel.y.atan2(comet.vel.x);
        for side in [-COMET_FAN, COMET_FAN] {
            self.bullets.push(Bullet {
                vel: from_angle(heading + side) * comet.vel.length(),
                size: comet.size * COMET_SIZE,
                damage: comet.damage * COMET_SHARE,
                blast: comet.blast * COMET_SIZE,
                blast_damage: comet.blast_damage * COMET_SHARE,
                pierce: 1,
                life: comet.max_life,
                destroyed: false,
                ..comet.clone()
            });
        }
    }

    /// Has `combo` happen where a shot of the ship `pilot` hit, at `pos`, for
    /// `damage`: the first time in the run, with its name for all to see.
    fn set_off_combo(&mut self, combo: Combo, (pilot, weapon): (usize, WeaponType), pos: Vec2, damage: f32) {
        if !self.combos.contains(&combo) {
            self.combos.push(combo);
            self.fx
                .spawn_popup(pos - Vec2::Y * 50.0, combo.name().into(), combo.color());
        }
        self.fx.spawn_ring(pos, COMBO_REACH * 0.7, combo.color());
        let near = |e: &Enemy| -> bool { (e.pos - pos).length() < COMBO_REACH && !e.illusion };
        match combo {
            Combo::Inferno => {
                for k in 0..3 {
                    let spot: Vec2 = pos + from_angle(k as f32 * TAU / 3.0) * 30.0;
                    self.embers.push((spot, COMBO_FIRE, pilot));
                }
            }
            Combo::Shatter | Combo::Shrapnel => {
                let seeking: bool = combo == Combo::Shrapnel;
                for k in 0..SHARDS {
                    let dir: Vec2 = from_angle(k as f32 * TAU / SHARDS as f32 + 0.3);
                    self.bullets.push(Bullet {
                        damage: damage * SHARD_SHARE,
                        size: 9.0,
                        life: 0.6,
                        max_life: 0.6,
                        homing: if seeking { 8.0 } else { 0.0 },
                        owner: pilot,
                        shard: true,
                        tint: Some(combo.color()),
                        ..Bullet::new(weapon, pos + dir * 30.0, dir)
                    });
                }
            }
            Combo::Plague => {
                for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| near(e)) {
                    enemy.venom = enemy.venom.max(damage * 0.2);
                    enemy.venom_time = enemy.venom_time.max(3.0);
                }
            }
            Combo::Superconductor => {
                for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| near(e)) {
                    enemy.freeze();
                    enemy.chill = enemy.chill.max(1.5);
                }
            }
            Combo::Wildfire => {
                for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| near(e)) {
                    enemy.burn = enemy.burn.max(2.5);
                    enemy.slayer = pilot;
                }
            }
        }
    }

    /// Has the armor of the enemy at `target` stop the bullet at `index`, and
    /// now and then send it back.
    fn deflect(&mut self, index: usize, target: usize) {
        let bullet: &mut Bullet = &mut self.bullets[index];
        let enemy: &mut Enemy = &mut self.enemies[target];
        let away: Vec2 = (bullet.pos - enemy.pos).normalise();
        let pos: Vec2 = bullet.pos;
        bullet.destroyed = true;
        bullet.blast = 0.0;
        bullet.split = None;

        if enemy.deflect_rest <= 0.0 {
            enemy.deflect_rest = DEFLECT_REST;
            let damage: f32 = enemy.kind.stats().shot_damage;
            self.bullets.push(Bullet::hostile(pos, away * DEFLECT_SPEED, damage));
        }
        self.burst(pos, (255, 240, 200), 5, 240.0, 0.25, 5.0);
        self.cue(Cue::Blocked);
    }

    /// Lightning from an enemy just hit to the ones nearest to it.
    fn arc_from(&mut self, (pilot, weapon): (usize, Option<WeaponType>), index: usize, damage: f32, color: Rgb) {
        let from: Vec2 = self.enemies[index].pos;
        let mut struck: Vec<u32> = vec![self.enemies[index].id];

        while struck.len() <= RAIL_ARCS
            && let Some(next) = self.nearest_enemy(from, ARC_JUMP, &struck)
        {
            struck.push(self.enemies[next].id);
            self.fx.spawn_beam(from, self.enemies[next].pos, color);
            self.damage_enemy((pilot, weapon), next, damage, from, Vec2::ZERO);
        }
    }

    /// Destroys bullets of opposite sides that meet. Charged ones survive it.
    fn cancel_bullets(&mut self) {
        let mut sparks: Vec<Vec2> = Vec::new();

        for i in 0..self.bullets.len() {
            for j in (i + 1)..self.bullets.len() {
                let (a, b): (&Bullet, &Bullet) = (&self.bullets[i], &self.bullets[j]);
                if a.friendly != b.friendly
                    && !a.destroyed
                    && !b.destroyed
                    && squares_overlap(a.pos, a.size, b.pos, b.size)
                {
                    let spent: (bool, bool) = (!a.charged && a.toughness == 0, !b.charged && b.toughness == 0);
                    sparks.push(a.pos);
                    for (k, gone) in [(i, spent.0), (j, spent.1)] {
                        let bullet: &mut Bullet = &mut self.bullets[k];
                        bullet.destroyed = gone;
                        if !gone && !bullet.friendly {
                            bullet.toughness = bullet.toughness.saturating_sub(1);
                        }
                    }
                }
            }
        }

        for pos in sparks {
            self.burst(pos, (255, 255, 168), 6, 200.0, 0.3, 5.0);
        }
    }

    /// Sends the pieces of a bullet flying all around. They leave alone
    /// whatever it hit.
    fn burst_apart(&mut self, bullet: &Bullet, split: Split) {
        let start: f32 = self.rng.unit() * TAU;
        for i in 0..split.count {
            let dir: Vec2 = from_angle(start + TAU * i as f32 / split.count as f32);
            let whole: Bullet = Bullet::new(split.weapon, bullet.pos, dir);
            self.bullets.push(Bullet {
                damage: split.damage,
                size: whole.size * 0.8,
                life: whole.life * 0.6,
                blast: whole.blast * 0.6,
                blast_damage: split.damage,
                ignites: bullet.ignites,
                chills: bullet.chills,
                tint: bullet.tint,
                struck: bullet.struck.clone(),
                ..whole
            });
        }
    }

    /// Removes spent bullets, setting off those that explode.
    fn sweep_bullets(&mut self) {
        let spent: Vec<Bullet> = self.bullets.extract_if(.., |b: &mut Bullet| b.destroyed).collect();

        for bullet in spent {
            let debt: bool = bullet.weapon == WeaponType::Echo && bullet.charged;
            if debt {
                self.open_debt(bullet.owner, bullet.pos, (bullet.blast, bullet.blast_damage));
            } else if bullet.friendly && bullet.blast > 0.0 {
                self.blasts.push(Blast {
                    pos:           bullet.pos,
                    radius:        bullet.blast,
                    enemy_damage:  bullet.blast_damage,
                    player_damage: 0.0,
                    color:         bullet.color(),
                    owner:         Some(bullet.owner),
                    burn:          Burn::Fire,
                    weapon:        Some(bullet.weapon),
                    heavy:         false,
                });
            }
            if let Some(split) = bullet.split {
                self.burst_apart(&bullet, split);
            }
            if bullet.seeks {
                self.blow_up(bullet.pos, crate::effects::Size::Small, Burn::Goo, SEEKER_COLOR);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arena::Arena,
        common::VENOM_LIMIT,
        deck::{Card, Tuning},
        quirk::Perk,
        upgrade::Loadout,
        world::{
            Stats,
            tests::{DT, add_enemy, empty_world},
        },
    };

    fn fly(world: &mut World, steps: usize) {
        for _ in 0..steps {
            world.step_combat(DT, false);
            world.resolve_deaths();
        }
    }

    #[test]
    fn a_homing_shot_turns_towards_what_is_ahead_and_goes_on_past_what_it_missed() {
        let mut rng: Rng = Rng::new(1);
        let mut shot: Bullet = Bullet::new(WeaponType::Pulse, Vec2::ZERO, Vec2::X);
        shot.homing = 3.0;
        let ahead: Vec<Enemy> = vec![Enemy::new(1, EnemyKind::Skitter, Vec2::new(200.0, 80.0), 1, &mut rng)];
        let behind: Vec<Enemy> = vec![Enemy::new(2, EnemyKind::Skitter, Vec2::new(-60.0, 40.0), 1, &mut rng)];
        let before: Vec2 = shot.vel;

        World::home_in(&mut shot, &behind, DT);
        assert_eq!(shot.vel, before);
        World::home_in(&mut shot, &ahead, DT);
        assert!(shot.vel.y > 0.0 && (shot.vel.length() - before.length()).abs() < 1e-3);
    }

    /// A boss's wraith at `pos`, heading along `vel`.
    fn wraith(pos: Vec2, vel: Vec2) -> Bullet {
        Bullet {
            seeks: true,
            toughness: 2,
            ..Bullet::hostile(pos, vel, 10.0)
        }
    }

    #[test]
    fn a_wraith_speeds_up_but_cannot_turn_on_the_spot() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(400.0, 400.0);
        world
            .bullets
            .push(wraith(Vec2::new(400.0, 200.0), Vec2::new(300.0, 0.0)));
        world.step_combat(DT, false);
        let vel: Vec2 = world.bullets[0].vel;
        assert!(vel.length() > 300.0);
        assert!(vel.y.atan2(vel.x).abs() <= SEEK_TURN * DT + 1e-4, "{vel:?}");
    }

    #[test]
    fn a_wraith_takes_three_shots_to_bring_down() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(900.0, 900.0);
        world.bullets.push(wraith(Vec2::new(300.0, 300.0), Vec2::ZERO));
        for shot in 1..=3 {
            world
                .bullets
                .push(Bullet::new(WeaponType::Pulse, world.bullets[0].pos, Vec2::ZERO));
            world.step_combat(DT, false);
            let standing: bool = world.bullets.iter().any(|b: &Bullet| b.seeks);
            assert_eq!(standing, shot < 3, "shot {shot}");
        }
    }

    #[test]
    fn two_traits_together_set_off_a_combo_and_one_alone_does_not() {
        for (blast, combo) in [(0.0, false), (60.0, true)] {
            let mut world: World = empty_world();
            add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(300.0, 60.0));
            world.enemies[0].health = 1e6;
            world.bullets.push(Bullet {
                ignites: true,
                blast,
                ..Bullet::new(WeaponType::Pulse, Vec2::new(300.0, 60.0), Vec2::ZERO)
            });
            fly(&mut world, 2);
            assert_eq!(world.combos.contains(&Combo::Inferno), combo, "blast {blast}");
            assert_eq!(!world.embers.is_empty(), combo, "blast {blast}");
        }

        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(300.0, 60.0));
        world.enemies[0].health = 1e6;
        world.bullets.push(Bullet {
            chills: true,
            bounces: 2,
            ..Bullet::new(WeaponType::Pulse, Vec2::new(300.0, 60.0), Vec2::ZERO)
        });
        fly(&mut world, 1);
        let shards: usize = world.bullets.iter().filter(|b: &&Bullet| b.shard).count();
        assert_eq!(shards, SHARDS);
    }

    #[test]
    fn a_piercing_bullet_hits_each_enemy_once() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(100.0, 60.0);
        world.players[0].equip(WeaponType::Railgun);
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(200.0, 60.0));
        world.shoot(0);

        fly(&mut world, 60);
        assert_eq!(world.enemies[0].health, 200.0 - WeaponType::Railgun.stats().damage);
    }

    #[test]
    fn damage_counts_to_the_weapon_and_the_ship_that_dealt_it() {
        let mut world: World = World::crew(1, &[Ship::Vanguard, Ship::Phantom], 1);
        world.clear_arena();
        world.arena = Arena::open();
        world.players[0].pos = Vec2::new(100.0, 400.0);
        world.players[1].pos = Vec2::new(100.0, 60.0);
        world.players[1].equip(WeaponType::Railgun);
        world.players[1].loadout = Loadout::new(Ship::Phantom);
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(200.0, 60.0));
        world.enemies[0].health = 10_000.0;
        world.shoot(1);
        fly(&mut world, 60);

        let dealt: f32 = 10_000.0 - world.enemies[0].health;
        let stats: &Stats = &world.players[1].stats;
        assert!(dealt > 0.0);
        assert!((stats.damage[WeaponType::Railgun as usize] - dealt).abs() < 0.01, "{stats:?}");
        assert_eq!(stats.dealt(), stats.damage[WeaponType::Railgun as usize]);
        assert_eq!(world.players[0].stats.dealt(), 0.0);
    }

    #[test]
    fn a_lance_hits_neighbours_once_each_at_any_frame_rate() {
        for rate in [30, 60, 6000] {
            let mut world: World = empty_world();
            world.players[0].pos = Vec2::new(100.0, 60.0);
            world.players[0].equip(WeaponType::Railgun);
            world.players[0].charge = 1.0;
            for y in [42.0, 78.0] {
                add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(260.0, y));
            }
            for enemy in &mut world.enemies {
                enemy.health = 10_000.0;
            }
            world.release_charge(0);

            let damage: f32 = world.bullets[0].damage;
            for _ in 0..rate {
                world.step_combat(1.0 / rate as f32, false);
            }
            for enemy in &world.enemies {
                assert!(
                    (enemy.health - (10_000.0 - damage)).abs() < 0.1,
                    "{rate} FPS left {}",
                    enemy.health
                );
            }
        }
    }

    #[test]
    fn bullets_stop_at_walls_and_ricochet_once_upgraded() {
        for (bounces, survives) in [(0, false), (1, true)] {
            let mut world: World = empty_world();
            for _ in 0..bounces {
                world.players[0].loadout.grant(Upgrade::Rebound);
            }
            world.players[0].pos = Vec2::new(100.0, 190.0);
            world.shoot(0);
            fly(&mut world, 10);
            assert_eq!(!world.bullets.is_empty(), survives);
        }
    }

    #[test]
    fn shots_never_start_inside_a_wall() {
        let mut world: World = empty_world();
        for step in 0..64 {
            world.players[0].facing = TAU * step as f32 / 64.0;
            world.players[0].pos = Vec2::new(179.0, 190.0);
            assert!(!world.arena.solid_at(world.muzzle(0)), "facing {}", world.players[0].facing);
        }
    }

    #[test]
    fn the_fastest_bullet_never_skips_the_smallest_enemy() {
        for offset in 0..20 {
            let mut world: World = empty_world();
            world.players[0].pos = Vec2::new(100.0, 60.0);
            world.players[0].equip(WeaponType::Railgun);
            add_enemy(&mut world, EnemyKind::Spore, Vec2::new(400.0 + offset as f32 * 3.0, 60.0));
            world.shoot(0);
            for _ in 0..20 {
                world.step_combat(1.0 / 30.0, false);
                world.resolve_deaths();
            }
            assert!(world.enemies.is_empty(), "missed at offset {offset}");
        }
    }

    /// A shield disc's charged shot, its mirror, only sends back what comes at it.
    #[test]
    fn every_weapon_kills_with_plain_and_charged_shots() {
        for weapon in WeaponType::ALL {
            let mirror: bool = weapon == WeaponType::Disc;
            for charged in [false, true].into_iter().filter(|&c: &bool| !(c && mirror)) {
                let mut world: World = empty_world();
                world.players[0].pos = Vec2::new(100.0, 60.0);
                add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(220.0, 60.0));

                for _ in 0..40 {
                    world.players[0].equip(weapon);
                    if charged {
                        world.players[0].charge = 1.0;
                        world.release_charge(0);
                    } else {
                        world.shoot(0);
                    }
                    fly(&mut world, 20);
                }
                fly(&mut world, 200);
                assert!(world.enemies.is_empty(), "{weapon:?}, charged: {charged}");
            }
        }
    }

    #[test]
    fn only_the_lance_goes_through_walls() {
        for (weapon, through) in [(WeaponType::Railgun, true), (WeaponType::Pulse, false)] {
            let mut world: World = empty_world();
            world.players[0].pos = Vec2::new(100.0, 190.0);
            world.players[0].equip(weapon);
            world.players[0].charge = 1.0;
            add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(420.0, 190.0));
            world.release_charge(0);
            fly(&mut world, 60);
            assert_eq!(world.enemies.is_empty(), through, "{weapon:?}");
        }
    }

    #[test]
    fn a_singularity_drags_enemies_in() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(100.0, 60.0);
        world.players[0].equip(WeaponType::Plasma);
        world.players[0].charge = 1.0;
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(300.0, 60.0));
        world.release_charge(0);
        world.step_combat(DT, false);
        assert!(world.enemies[0].vel.x < 0.0);
    }

    #[test]
    fn a_singularity_looks_the_same_at_any_frame_rate() {
        for rate in [30, 60, 144, 3000] {
            let mut world: World = empty_world();
            world.bullets.push(Bullet {
                well: true,
                pull: WELL_PULL,
                ..Bullet::new(WeaponType::Plasma, Vec2::new(100.0, 60.0), Vec2::ZERO)
            });
            for _ in 0..rate {
                world.step_wells(1.0 / rate as f32);
            }

            let sparks: usize = world.fx.particle_count();
            assert!(sparks.abs_diff(WELL_SPARKS as usize) < 150, "{sparks} at {rate} FPS");
        }
    }

    #[test]
    fn a_charged_shot_swallows_enemy_bullets() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(100.0, 60.0);
        world.players[0].charge = 1.0;
        world.release_charge(0);
        world
            .bullets
            .push(Bullet::hostile(Vec2::new(160.0, 60.0), Vec2::ZERO, 10.0));
        fly(&mut world, 10);

        assert_eq!(world.bullets.len(), 1);
        assert!(world.bullets[0].charged);
    }

    #[test]
    fn fire_keeps_burning_after_the_flame() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(100.0, 60.0);
        world.players[0].equip(WeaponType::Flare);
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(180.0, 60.0));
        world.shoot(0);
        fly(&mut world, 20);
        assert!(world.enemies[0].burn > 0.0);
    }

    fn after_one_shot(weapon: WeaponType, fusion: Option<Upgrade>, kinds: &[(EnemyKind, Vec2)]) -> World {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(100.0, 60.0);
        world.players[0].equip(weapon);
        if let Some(fusion) = fusion {
            world.players[0].loadout.grant(fusion);
        }
        for &(kind, pos) in kinds {
            add_enemy(&mut world, kind, pos);
        }
        world.shoot(0);
        world
    }

    #[test]
    fn ammo_runs_out_and_the_pulse_never_does() {
        let mut world: World = empty_world();
        world.players[0].equip(WeaponType::Railgun);
        for _ in 0..WeaponType::Railgun.stats().ammo as u32 {
            assert_eq!(world.players[0].weapon(), WeaponType::Railgun);
            world.shoot(0);
        }
        assert_eq!(world.players[0].weapon(), WeaponType::Pulse);
        assert_eq!(world.players[0].special, None);

        for _ in 0..1000 {
            world.shoot(0);
        }
        assert_eq!(world.players[0].weapon(), WeaponType::Pulse);
    }

    #[test]
    fn a_hypercycle_fires_faster_on_the_same_ammo() {
        let mut world: World = empty_world();
        world.players[0].equip(WeaponType::Missiles);
        world.shoot(0);
        let (plain_rest, plain_ammo): (f32, f32) = (world.players[0].shoot_cooldown, world.players[0].ammo);

        world.players[0].loadout.grant(Upgrade::Hypercycle);
        world.players[0].equip(WeaponType::Missiles);
        world.shoot(0);
        let full: f32 = WeaponType::Missiles.stats().ammo;
        let per_second = |rest: f32, ammo: f32| -> f32 { (full - ammo) / rest };
        assert!(world.players[0].shoot_cooldown < plain_rest);
        assert!(
            (per_second(world.players[0].shoot_cooldown, world.players[0].ammo) - per_second(plain_rest, plain_ammo))
                .abs()
                < 0.01
        );
    }

    #[test]
    fn pulse_fusions_seek_and_rebound() {
        let seeker: World = after_one_shot(WeaponType::Pulse, Some(Upgrade::Tracker), &[]);
        assert!(seeker.bullets[0].homing > 0.0);
        let rebound: World = after_one_shot(WeaponType::Pulse, Some(Upgrade::Rebound), &[]);
        assert_eq!(rebound.bullets[0].bounces, REBOUNDS);
    }

    #[test]
    fn scatter_fusions_merge_or_burn() {
        let plain: World = after_one_shot(WeaponType::Scatter, None, &[]);
        let slug: World = after_one_shot(WeaponType::Scatter, Some(Upgrade::MassDriver), &[]);
        assert_eq!(slug.bullets.len(), 1);
        assert!(slug.bullets[0].damage > plain.bullets.iter().map(|b: &Bullet| b.damage).sum::<f32>());
        assert!(slug.bullets[0].life > plain.bullets[0].life);

        let target: [(EnemyKind, Vec2); 1] = [(EnemyKind::Behemoth, Vec2::new(180.0, 60.0))];
        let mut molten: World = after_one_shot(WeaponType::Scatter, Some(Upgrade::Molten), &target);
        fly(&mut molten, 20);
        assert!(molten.enemies[0].burn > 0.0);
    }

    #[test]
    fn flare_fusions_freeze_or_explode() {
        let target: [(EnemyKind, Vec2); 2] = [
            (EnemyKind::Behemoth, Vec2::new(180.0, 60.0)),
            (EnemyKind::Behemoth, Vec2::new(250.0, 60.0)),
        ];
        let mut cryo: World = after_one_shot(WeaponType::Flare, Some(Upgrade::Cryo), &target);
        fly(&mut cryo, 20);
        assert!(cryo.enemies[0].chill > 0.0 && cryo.enemies[0].burn <= 0.0);

        let mut chained: World = after_one_shot(WeaponType::Flare, Some(Upgrade::ChainReaction), &target);
        fly(&mut chained, 20);
        chained.enemies[0].health = 0.0;
        chained.resolve_deaths();
        assert_eq!(chained.enemies.len(), 1);
        assert!(chained.enemies[0].health < 200.0);
    }

    #[test]
    fn homing_fusions_split_or_explode() {
        let target: [(EnemyKind, Vec2); 2] = [
            (EnemyKind::Behemoth, Vec2::new(200.0, 60.0)),
            (EnemyKind::Behemoth, Vec2::new(270.0, 60.0)),
        ];
        for fusion in [Upgrade::Cluster, Upgrade::Warhead] {
            let mut world: World = after_one_shot(WeaponType::Missiles, Some(fusion), &target);
            fly(&mut world, 90);
            assert!(world.enemies[1].health < 200.0, "{fusion:?} never reached the one behind");
        }
    }

    #[test]
    fn railgun_fusions_arc_or_reload() {
        let target: [(EnemyKind, Vec2); 2] = [
            (EnemyKind::Behemoth, Vec2::new(220.0, 60.0)),
            (EnemyKind::Behemoth, Vec2::new(220.0, 180.0)),
        ];
        let mut arc: World = after_one_shot(WeaponType::Railgun, Some(Upgrade::Conductor), &target);
        fly(&mut arc, 30);
        assert!(arc.enemies[1].health < 200.0);

        let weak: [(EnemyKind, Vec2); 1] = [(EnemyKind::Spore, Vec2::new(220.0, 60.0))];
        let mut reclaim: World = after_one_shot(WeaponType::Railgun, Some(Upgrade::Recycler), &weak);
        let before: f32 = reclaim.players[0].ammo;
        fly(&mut reclaim, 30);
        assert!(reclaim.players[0].ammo > before);
        assert!(reclaim.players[0].ammo <= WeaponType::Railgun.stats().ammo);
    }

    #[test]
    fn plasma_fusions_split_or_drag() {
        let target: [(EnemyKind, Vec2); 1] = [(EnemyKind::Behemoth, Vec2::new(220.0, 60.0))];
        let mut fission: World = after_one_shot(WeaponType::Plasma, Some(Upgrade::Fission), &target);
        let mut most: usize = 0;
        for _ in 0..60 {
            fly(&mut fission, 1);
            most = most.max(fission.bullets.len());
        }
        assert_eq!(most, 3);

        let aside: [(EnemyKind, Vec2); 1] = [(EnemyKind::Behemoth, Vec2::new(220.0, 150.0))];
        let mut gravity: World = after_one_shot(WeaponType::Plasma, Some(Upgrade::Gravity), &aside);
        fly(&mut gravity, 12);
        assert!(gravity.enemies[0].vel.y < 0.0);
    }

    #[test]
    fn ion_fusions_freeze_or_jump_farther() {
        let crowd: Vec<(EnemyKind, Vec2)> = (0..6)
            .map(|i: i32| (EnemyKind::Behemoth, Vec2::new(200.0 + i as f32 * 60.0, 60.0)))
            .collect();
        let struck = |world: &World| -> usize { world.enemies.iter().filter(|e: &&Enemy| e.health < 200.0).count() };

        let plain: World = after_one_shot(WeaponType::Ion, None, &crowd);
        let relay: World = after_one_shot(WeaponType::Ion, Some(Upgrade::Relay), &crowd);
        assert_eq!((struck(&plain), struck(&relay)), (3, 6));

        let stasis: World = after_one_shot(WeaponType::Ion, Some(Upgrade::Stasis), &crowd);
        assert!(stasis.enemies[0].stun > 0.0);
    }

    /// A shield disc's fusions change its mirror only in what it sends back, as
    /// the mirror's own tests show.
    #[test]
    fn every_fusion_changes_the_charged_shot_too() {
        let outcome = |weapon: WeaponType, fusion: Option<Upgrade>| -> String {
            let mut world: World = empty_world();
            world.players[0].pos = Vec2::new(100.0, 60.0);
            for i in 0..10 {
                let kind: EnemyKind = if i % 2 == 0 {
                    EnemyKind::Spore
                } else {
                    EnemyKind::Behemoth
                };
                add_enemy(
                    &mut world,
                    kind,
                    Vec2::new(190.0 + i as f32 * 45.0, 60.0 + (i % 3) as f32 * 40.0),
                );
            }
            for i in 0..12 {
                add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(250.0 + i as f32 * 25.0, 180.0));
            }
            if let Some(fusion) = fusion {
                world.players[0].loadout.grant(fusion);
            }
            if WeaponType::PICKUPS.contains(&weapon) {
                world.players[0].special = Some(weapon);
                world.players[0].special_drawn = true;
                world.players[0].ammo = weapon.stats().ammo;
            } else {
                world.players[0].base = weapon;
            }
            let mut seen: String = String::new();
            for step in 0..420 {
                if step % 210 == 0 {
                    world.players[0].facing = if step == 0 { 0.0 } else { -PI / 2.0 };
                    world.players[0].charge = 1.0;
                    world.release_charge(0);
                }
                fly(&mut world, 1);
                world.step_devices(DT);
                let health: f32 = world.enemies.iter().map(|e: &Enemy| e.health).sum();
                let held: f32 = world
                    .enemies
                    .iter()
                    .map(|e: &Enemy| e.stun + e.chill + 2.0 * e.burn + e.venom + e.vel.length())
                    .sum();
                let shots: usize = world.bullets.len() + world.echoes.len();
                seen += &format!("{shots} {health} {held} {}\n", world.players[0].ammo);
            }
            seen
        };

        for weapon in WeaponType::ALL
            .into_iter()
            .filter(|&w: &WeaponType| w != WeaponType::Disc)
        {
            for fusion in weapon.fusions() {
                assert!(outcome(weapon, Some(fusion)) != outcome(weapon, None), "{fusion:?}");
            }
        }
    }

    #[test]
    fn a_mastered_weapon_is_fused_both_ways() {
        let forged = |weapon: WeaponType| -> Bullet {
            let mut world: World = empty_world();
            world.players[0].loadout.play(Card::Mastery(weapon));
            world.plain_shot(0, weapon, Vec2::ZERO, Vec2::X)
        };
        let pulse: Bullet = forged(WeaponType::Pulse);
        assert!(pulse.homing > 0.0 && pulse.bounces > 0);
        let hammer: Bullet = forged(WeaponType::Hammer);
        assert!(hammer.blast > 0.0 && hammer.stuns);
        let needle: Bullet = forged(WeaponType::Needle);
        assert!(needle.venom && needle.pierce > 0);
        let scatter: Bullet = forged(WeaponType::Scatter);
        assert!(scatter.ignites && scatter.size > 20.0);
        let flare: Bullet = forged(WeaponType::Flare);
        assert!(flare.ignites && flare.chills);
        let missile: Bullet = forged(WeaponType::Missiles);
        assert!(missile.split.is_some() && missile.blast > 0.0);
        let plasma: Bullet = forged(WeaponType::Plasma);
        assert!(plasma.split.is_some() && plasma.pull > 0.0);
    }

    #[test]
    fn tuning_raises_plain_and_charged_damage() {
        let damage = |tuned: bool, charged: bool| -> f32 {
            let mut world: World = empty_world();
            if tuned {
                world.players[0]
                    .loadout
                    .play(Card::Tune(WeaponType::Pulse, Tuning::Damage));
            }
            if charged {
                world.players[0].charge = 1.0;
                world.release_charge(0);
            } else {
                world.shoot(0);
            }
            world.bullets[0].damage
        };
        for charged in [false, true] {
            assert!((damage(true, charged) / damage(false, charged) - 1.25).abs() < 0.001);
        }
    }

    #[test]
    fn hammers_throw_enemies_back_and_needles_poison_more_and_more() {
        let shoved = |weapon: WeaponType| -> f32 {
            let mut world: World = after_one_shot(weapon, None, &[(EnemyKind::Behemoth, Vec2::new(180.0, 60.0))]);
            fly(&mut world, 15);
            world.enemies[0].vel.x
        };
        assert!(shoved(WeaponType::Hammer) > 2.0 * shoved(WeaponType::Pulse));
        assert!(shoved(WeaponType::Needle) < shoved(WeaponType::Pulse));

        let target: [(EnemyKind, Vec2); 1] = [(EnemyKind::Behemoth, Vec2::new(180.0, 60.0))];
        let mut venom: World = after_one_shot(WeaponType::Needle, Some(Upgrade::Venom), &target);
        fly(&mut venom, 15);
        let once: f32 = venom.enemies[0].venom;
        venom.shoot(0);
        fly(&mut venom, 15);
        assert!(once > 0.0 && venom.enemies[0].venom > once);
        assert!(venom.enemies[0].venom <= VENOM_LIMIT);
    }

    #[test]
    fn a_split_comet_lets_go_of_two_smaller_ones_once_as_it_hits() {
        for (tricks, comets) in [(&[][..], 1), (&[Upgrade::SplitComet][..], 3)] {
            let mut world: World = empty_world();
            world.enemies.clear();
            (world.players[0].pos, world.players[0].facing) = (Vec2::new(600.0, 600.0), 0.0);
            for trick in tricks {
                world.players[0].loadout.grant(*trick);
            }
            for away in [150.0, 190.0] {
                add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(600.0 + away, 600.0));
                let foe: &mut Enemy = world.enemies.last_mut().unwrap();
                (foe.health, foe.max_health, foe.stun) = (1e6, 1e6, 99.0);
            }
            world.players[0].charge = 1.0;
            world.release_charge(0);
            let whole: f32 = world.bullets[0].damage;
            let mut most: usize = 0;
            for _ in 0..30 {
                fly(&mut world, 1);
                most = most.max(world.bullets.len());
            }
            assert_eq!(most, comets);
            assert!(
                world
                    .bullets
                    .iter()
                    .filter(|b: &&Bullet| b.damage < whole * 0.5)
                    .count()
                    <= 2
            );
        }
    }

    #[test]
    fn a_full_circle_sends_one_shockwave_all_around_the_ship_as_strong_as_ever() {
        let wave = |tricks: &[Upgrade]| -> (f32, Vec<bool>, bool) {
            let mut world: World = empty_world();
            world.enemies.clear();
            world.arena = Arena::open();
            let ship: Vec2 = Vec2::new(900.0, 600.0);
            (world.players[0].pos, world.players[0].facing) = (ship, 0.0);
            world.players[0].base = WeaponType::Hammer;
            for trick in tricks {
                world.players[0].loadout.grant(*trick);
            }
            for k in 0..16 {
                let way: Vec2 = from_angle(TAU * (k as f32 + 0.3) / 16.0);
                add_enemy(&mut world, EnemyKind::Behemoth, ship + way * 300.0);
                let foe: &mut Enemy = world.enemies.last_mut().unwrap();
                (foe.health, foe.max_health, foe.stun) = (1e6, 1e6, 99.0);
            }
            world.players[0].charge = 1.0;
            world.release_charge(0);
            let strong: f32 = world.bullets[0].damage;
            fly(&mut world, 40);
            let hit: Vec<bool> = world.enemies.iter().map(|e: &Enemy| e.health < e.max_health).collect();
            (strong, hit, world.echoes.is_empty() && world.bullets.is_empty())
        };
        let (plain, ahead, _): (f32, Vec<bool>, bool) = wave(&[]);
        let (round, all, over): (f32, Vec<bool>, bool) = wave(&[Upgrade::FullCircle]);
        assert!(ahead[0] && !ahead[8] && all.iter().all(|hit: &bool| *hit));
        assert!(plain == round && over);
    }

    #[test]
    fn blades_that_dance_cut_all_around_their_ship_first_then_fly_where_it_aims_and_come_back() {
        let cut = |tricks: &[Upgrade]| -> (f32, f32, usize) {
            let mut world: World = empty_world();
            world.enemies.clear();
            world.arena = Arena::open();
            let ship: Vec2 = Vec2::new(900.0, 600.0);
            (world.players[0].pos, world.players[0].facing) = (ship, 0.0);
            world.players[0].base = WeaponType::Needle;
            for trick in tricks {
                world.players[0].loadout.grant(*trick);
            }
            for spot in [Vec2::new(-72.0, 0.0), Vec2::new(0.0, 280.0)] {
                add_enemy(&mut world, EnemyKind::Behemoth, ship + spot);
                let foe: &mut Enemy = world.enemies.last_mut().unwrap();
                (foe.health, foe.max_health, foe.stun) = (1e6, 1e6, 99.0);
            }
            world
                .bullets
                .push(Bullet::hostile(ship - Vec2::X * 190.0, Vec2::X * 300.0, 5.0));
            world.players[0].charge = 1.0;
            world.release_charge(0);
            let blades: usize = world.bullets.iter().filter(|b: &&Bullet| b.friendly).count();
            world.players[0].facing = std::f32::consts::FRAC_PI_2;
            world.players[0].pos = ship + Vec2::X * 12.0;
            fly(&mut world, 1);
            world.players[0].pos = ship;
            fly(&mut world, (DANCE_TIME / DT) as usize - 2);
            let out: Vec2 = world
                .bullets
                .iter()
                .filter(|b: &&Bullet| b.orbit > 0.0)
                .map(|b: &Bullet| b.pos - ship)
                .fold(Vec2::ZERO, |sum: Vec2, gap: Vec2| sum + gap);
            assert!(out.length() < 1.0, "they keep apart evenly all round: {out:?}");
            let near: f32 = 1e6 - world.enemies[0].health;
            let early: f32 = 1e6 - world.enemies[1].health;
            fly(&mut world, 180);
            assert!(world.bullets.iter().all(|b: &Bullet| !b.friendly));
            (near, 1e6 - world.enemies[1].health - early, blades)
        };
        let (plain, dance): ((f32, f32, usize), (f32, f32, usize)) = (cut(&[]), cut(&[Upgrade::BladeDance]));
        assert_eq!((plain.0, plain.1, plain.2), (0.0, 0.0, dance.2));
        assert!(dance.0 > 0.0 && dance.1 > 0.0, "{dance:?}");
    }

    #[test]
    fn phase_blades_come_back_and_hit_on_the_way() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(100.0, 60.0);
        world.players[0].base = WeaponType::Needle;
        world.players[0].charge = 1.0;
        add_enemy(&mut world, EnemyKind::Warden, Vec2::new(300.0, 60.0));
        world.enemies[0].turn = PI;
        world.enemies[0].health = 100_000.0;
        world.release_charge(0);
        let start: f32 = world.enemies[0].health;
        let damage: f32 = world.bullets[1].damage;
        fly(&mut world, 70);
        assert!(start - world.enemies[0].health > damage * 1.5 || world.bullets.is_empty());
        assert!(world.bullets.iter().all(|b: &Bullet| !b.returns));
    }

    /// A world with a Sentinel at `(600, 600)` facing a line of tough, still foes
    /// 100 apart, holding `fusions`.
    fn disc_range(fusions: &[Upgrade]) -> World {
        let mut world: World = empty_world();
        world.enemies.clear();
        world.players[0].pos = Vec2::new(600.0, 600.0);
        world.players[0].facing = 0.0;
        world.players[0].base = WeaponType::Disc;
        for fusion in fusions {
            world.players[0].loadout.grant(*fusion);
        }
        for k in 0..6 {
            add_enemy(
                &mut world,
                EnemyKind::Behemoth,
                Vec2::new(700.0 + 100.0 * k as f32, 600.0 + 20.0 * (k % 2) as f32),
            );
        }
        for enemy in &mut world.enemies {
            (enemy.health, enemy.max_health, enemy.stun) = (50_000.0, 50_000.0, 99.0);
        }
        world
    }

    fn hurt(world: &World) -> Vec<bool> {
        world.enemies.iter().map(|e: &Enemy| e.health < 50_000.0).collect()
    }

    #[test]
    fn a_shield_disc_goes_on_to_four_more_foes_and_back_to_be_caught_before_another() {
        let mut world: World = disc_range(&[]);
        world.shoot(0);
        assert_eq!(world.discs_out(0), 1);
        world.shoot(0);
        assert_eq!(world.discs_out(0), 1);
        let mut out: bool = true;
        for _ in 0..240 {
            fly(&mut world, 1);
            world.players[0].pos = Vec2::new(600.0, 600.0);
            for enemy in &mut world.enemies {
                enemy.vel = Vec2::ZERO;
            }
            out &= world.discs_out(0) > 0 || world.bullets.is_empty();
            if world.discs_out(0) == 0 {
                break;
            }
        }
        assert_eq!(hurt(&world), [true, true, true, true, true, false]);
        assert_eq!(world.discs_out(0), 0);
        assert!(out && world.players[0].shoot_cooldown <= 0.0);
    }

    #[test]
    fn a_saw_edged_disc_bites_a_foe_again_and_again_and_split_discs_fly_in_pairs() {
        let mut world: World = disc_range(&[Upgrade::SawEdge]);
        world.shoot(0);
        let mut bites: u32 = 0;
        let mut last: f32 = world.enemies[0].health;
        for _ in 0..30 {
            fly(&mut world, 1);
            bites += u32::from(world.enemies[0].health < last);
            last = world.enemies[0].health;
        }
        assert!(bites >= 3, "{bites}");

        let mut world: World = disc_range(&[Upgrade::SplitDisc]);
        world.shoot(0);
        assert_eq!(world.discs_out(0), 2);
        assert!(
            world
                .bullets
                .iter()
                .all(|b: &Bullet| b.size < WeaponType::Disc.stats().size)
        );
    }

    #[test]
    fn every_hit_shows_how_much_it_did_on_its_own() {
        use crate::effects::Fx;

        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(600.0, 400.0));
        world.enemies[0].health = 10_000.0;
        world.fx.record();
        for damage in [30.0, 45.0] {
            world.damage_enemy((0, None), 0, damage, Vec2::new(500.0, 400.0), Vec2::ZERO);
        }
        let shown: Vec<(f32, bool)> = world
            .fx
            .take_recorded()
            .into_iter()
            .filter_map(|f: Fx| match f {
                Fx::Number { amount, crit, .. } => Some((amount, crit)),
                _ => None,
            })
            .collect();
        assert_eq!(shown.len(), 2);
        for ((amount, crit), damage) in shown.into_iter().zip([30.0, 45.0]) {
            let most: f32 = damage * world.players[0].loadout.crit_multiplier();
            assert!(if crit {
                amount <= most + 1e-3
            } else {
                (amount - damage).abs() < 1e-3
            });
        }
    }

    #[test]
    fn a_lance_leaves_a_glowing_cut_through_rock_and_a_phased_shot_ripples_its_face() {
        use crate::effects::Fx;

        let shoot = |weapon: WeaponType, phased: bool| -> Vec<Fx> {
            let mut world: World = empty_world();
            world.enemies.clear();
            world.fx.record();
            world.players[0].pos = Vec2::new(100.0, 190.0);
            world.players[0].facing = 0.0;
            world.players[0].base = weapon;
            if phased {
                world.players[0].loadout.grant(Upgrade::Phased);
                world.shoot(0);
            } else {
                world.players[0].charge = 1.0;
                world.release_charge(0);
            }
            fly(&mut world, 30);
            world.fx.take_recorded()
        };
        let lance: Vec<Fx> = shoot(WeaponType::Railgun, false);
        assert!(lance.iter().filter(|f: &&Fx| matches!(f, Fx::Scar { .. })).count() > 3);
        assert!(!lance.iter().any(|f: &Fx| matches!(f, Fx::Ripple { .. })));

        let phased: Vec<Fx> = shoot(WeaponType::Echo, true);
        assert!(phased.iter().filter(|f: &&Fx| matches!(f, Fx::Ripple { .. })).count() >= 2);
        assert!(!phased.iter().any(|f: &Fx| matches!(f, Fx::Scar { .. })));
    }

    #[test]
    fn phase_blades_turn_back_at_a_wall_instead_of_going_through_it() {
        let mut world: World = empty_world();
        world.enemies.clear();
        world.players[0].pos = Vec2::new(100.0, 190.0);
        world.players[0].facing = 0.0;
        world.players[0].base = WeaponType::Needle;
        world.players[0].charge = 1.0;
        world.release_charge(0);
        assert!(!world.bullets.is_empty());
        let mut came_back: bool = false;
        for _ in 0..90 {
            fly(&mut world, 1);
            world.players[0].pos = Vec2::new(100.0, 190.0);
            assert!(world.bullets.iter().all(|b: &Bullet| !world.arena.solid_at(b.pos)));
            came_back |= world.bullets.iter().any(|b: &Bullet| b.back);
        }
        assert!(came_back);
    }

    #[test]
    fn phase_blades_find_their_way_back_however_far_the_ship_warped() {
        let mut world: World = empty_world();
        world.players[0].pos = Vec2::new(300.0, 300.0);
        world.players[0].base = WeaponType::Needle;
        world.players[0].charge = 1.0;
        world.release_charge(0);
        let blades: usize = world.bullets.len();
        assert!(blades > 0);

        fly(&mut world, 35);
        world.players[0].pos = Vec2::new(1700.0, 1000.0);
        for _ in 0..400 {
            if world.bullets.is_empty() {
                break;
            }
            fly(&mut world, 1);
            let ship: Vec2 = world.players[0].pos;
            for blade in world.bullets.iter().filter(|b: &&Bullet| b.back) {
                assert!(blade.vel.normalise().dot((ship - blade.pos).normalise()) > 0.99);
            }
        }
        assert!(world.bullets.is_empty(), "{} blades never came back", world.bullets.len());
    }

    #[test]
    fn armor_sends_shots_back_except_through_its_gap() {
        for (turn, hurt) in [(PI, true), (0.0, false)] {
            let mut world: World = empty_world();
            world.players[0].pos = Vec2::new(100.0, 60.0);
            add_enemy(&mut world, EnemyKind::Warden, Vec2::new(260.0, 60.0));
            world.enemies[0].turn = turn;
            world.shoot(0);
            fly(&mut world, 20);
            assert_eq!(world.enemies[0].health < world.enemies[0].max_health, hurt);
            assert_eq!(world.bullets.iter().any(|b: &Bullet| !b.friendly), !hurt);
        }
    }

    #[test]
    fn overclocking_doubles_every_so_many_shots() {
        let mut world: World = empty_world();
        for _ in 0..5 {
            world.players[0].loadout.grant(Upgrade::Overclock);
        }
        let every: u32 = world.players[0].loadout.double_every().unwrap_or_default();
        for shot in 1..=12 {
            let before: usize = world.bullets.len();
            world.shoot(0);
            let fired: usize = world.bullets.len() - before;
            assert_eq!(fired, if shot % every == 0 { 2 } else { 1 });
        }
    }

    #[test]
    fn circumstances_raise_damage() {
        let mut world: World = empty_world();
        for upgrade in [Upgrade::Meltdown, Upgrade::Overdrive, Upgrade::Ambush] {
            world.players[0].loadout.grant(upgrade);
        }
        assert_eq!(world.damage_multiplier(0), 1.0);

        world.players[0].health = 10.0;
        assert_eq!(world.damage_multiplier(0), 1.6);
        world.players[0].charge = 1.0;
        assert!((world.damage_multiplier(0) - 2.0).abs() < 0.001);
        world.players[0].ambush = 1.0;
        assert!((world.damage_multiplier(0) - 2.15).abs() < 0.001);
    }

    #[test]
    fn a_twin_cell_fires_a_full_charge_twice() {
        let mut world: World = empty_world();
        world.players[0].loadout.grant(Upgrade::TwinCell);
        world.fill_charge(0);
        world.release_charge(0);
        assert_eq!(world.players[0].charge, 1.0);
        world.release_charge(0);
        assert_eq!(world.players[0].charge, 0.0);
    }

    fn with_quirk(weapon: WeaponType, perk: Perk, flaw: Flaw) -> World {
        let mut world: World = empty_world();
        world.players[0].equip(weapon);
        world.players[0].quirk = Some(Quirk { perk, flaw });
        world
    }

    #[test]
    fn quirks_change_every_kind_of_shot_for_better_and_worse() {
        let mut usual: World = empty_world();
        usual.players[0].equip(WeaponType::Railgun);
        let shot: Bullet = usual.forge(0, Vec2::ZERO, Vec2::X);

        let cold: World = with_quirk(WeaponType::Railgun, Perk::Freezing, Flaw::Power);
        let odd: Bullet = cold.forge(0, Vec2::ZERO, Vec2::X);
        assert!(odd.chills && !shot.chills && odd.damage < shot.damage);
        assert_ne!(odd.color(), shot.color());
        assert_eq!(cold.cooldown(0), usual.cooldown(0));

        let mut slow: World = with_quirk(WeaponType::Railgun, Perk::Freezing, Flaw::Rate);
        assert_eq!(slow.forge(0, Vec2::ZERO, Vec2::X).damage, shot.damage);
        assert!(slow.cooldown(0) > usual.cooldown(0));
        slow.players[0].special_drawn = false;
        assert!(!slow.forge(0, Vec2::ZERO, Vec2::X).chills && slow.players[0].quirk.is_some());

        let mut spent: World = with_quirk(WeaponType::Railgun, Perk::Freezing, Flaw::Rate);
        spent.players[0].spend_ammo(f32::MAX);
        assert!(spent.players[0].quirk.is_none());

        let mut ion: World = with_quirk(WeaponType::Ion, Perk::Venomous, Flaw::Rate);
        let ahead: Vec2 = ion.players[0].pos + Vec2::X * 100.0;
        add_enemy(&mut ion, EnemyKind::Behemoth, ahead);
        ion.players[0].facing = 0.0;
        ion.shoot(0);
        assert!(ion.enemies[0].venom > 0.0);

        let mut charged: World = with_quirk(WeaponType::Scatter, Perk::Ricochet, Flaw::Power);
        charged.players[0].charge = 1.0;
        charged.release_charge(0);
        assert!(charged.bullets.iter().all(|b: &Bullet| b.bounces > 0));
    }
}
