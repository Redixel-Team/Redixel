//! A lamprey's tongue and maw: a lash that whips everything in a short line, a
//! hook that sticks in the first foe it reaches and reels it in to be swallowed
//! if it is weak enough, and a maw that opens for a moment to suck foes in,
//! swallowing the weak ones whole and draining the rest.

use redixel::prelude::Vec2;

use crate::{
    common::{PLAYER_SIZE, VENOM_LIMIT, VENOM_TIME, distance_to_segment, from_angle},
    enemy::{Enemy, EnemyKind},
    relic::Relic,
    upgrade::Upgrade,
    weapon::{Bullet, WeaponType},
    world::{Cue, World},
};

/// How far a lash reaches, how long it takes to go out and back, how wide it
/// is, and how hard it hits.
const LASH_REACH: f32 = 190.0;
const LASH_TIME: f32 = 0.2;
const TONGUE_WIDTH: f32 = 10.0;
const LASH_DAMAGE: f32 = 32.0;
/// How far a hook reaches with no charge and more for a full one, how fast it
/// flies out, how hard it hits for a full charge, how long it holds still once
/// it sticks, how long reeling a foe in takes, and how long it takes to come
/// back limp or snapping.
const HOOK_REACH: (f32, f32) = (270.0, 180.0);
const HOOK_SPEED: f32 = 1600.0;
const HOOK_DAMAGE: f32 = 100.0;
const HOOK_HOLD: f32 = 0.08;
pub const HOOK_REEL: f32 = 0.28;
const HOOK_BACK: f32 = 0.18;
/// How hard a hooked foe too strong to swallow is dragged in, and how hard the
/// ship kicks back when it swallows one.
const HOOK_DRAG: f32 = 520.0;
const GULP_KICK: f32 = 260.0;
/// How much of its health a foe may have left to be swallowed.
pub const EDIBLE: f32 = 0.25;
/// How much a swallowed foe heals, for nothing and for each pixel across.
const GULP_MEND: (f32, f32) = (6.0, 0.25);
/// How quickly a maw opens and closes, how far it sucks, how fast it pulls foes
/// in at its edge and at its mouth, how much it drains a second and how much
/// less of a boss, how long each foe swallowed keeps the ship from harm, and how
/// much it heals of what it drains.
const MAW_OPENING: f32 = 6.0;
const MAW_REACH: f32 = 260.0;
const MAW_SUCK: (f32, f32) = (240.0, 620.0);
const MAW_DRAIN: f32 = 80.0;
const MAW_BOSS_DRAIN: f32 = 0.4;
const MAW_GULP_GUARD: f32 = 0.3;
const MAW_MEND: f32 = 0.15;
/// How far apart the three lashes of a forked tongue go, and how much of a
/// lash each does.
const FORK: f32 = 0.38;
const FORK_SHARE: f32 = 0.7;
/// How many foes a hydra hook seizes at most.
const HYDRA_HEADS: usize = 5;
/// How long a lamprey stays latched onto a boss before it is shaken off, how
/// much it drains a second and how often it bites, how much of that it heals,
/// how big a blow in one step shakes it off, and how hard it is flung off.
const LEECH_TIME: f32 = 3.5;
const LEECH_DRAIN: f32 = 70.0;
const LEECH_BITE: f32 = 0.25;
const LEECH_MEND: f32 = 0.3;
const LEECH_SHAKE: f32 = 12.0;
const LEECH_FLING: f32 = 520.0;
/// How much venom a barbed tongue leaves in what it hits, and how far around
/// what a hook sticks in its venom splashes, if barbed, and foes are dragged in
/// along with it, if hooked.
const BARB_VENOM: f32 = 10.0;
const BARB_SPLASH: f32 = 70.0;

/// Where a lamprey's tongue is in its lash or hook: going out, stuck in a foe it
/// holds still for a moment, reeling a foe in, or coming back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Reach {
    Out,
    Stuck(f32),
    Reel(f32),
    Back(f32),
}

/// A lamprey's tongue out: whose it is, which way it goes, how far it reaches,
/// whether it is a hook and how charged, how long it has been out, how far out
/// its tip is, how far it was when it started back, where it is in its reach, the
/// foe it holds if any, and those it already hit.
#[derive(Debug, Clone)]
pub struct Lash {
    pub owner:  usize,
    pub angle:  f32,
    pub reach:  f32,
    pub hook:   Option<f32>,
    pub age:    f32,
    pub tip:    f32,
    pub turned: f32,
    pub phase:  Reach,
    pub held:   Option<u32>,
    pub struck: Vec<u32>,
}

/// A lamprey latched onto a boss: which boss, where on it relative to its
/// middle, how much longer until it is shaken off, how long until it bites
/// again, and the ship's health a step ago.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leech {
    pub boss:   u32,
    pub offset: Vec2,
    pub left:   f32,
    pub bite:   f32,
    pub health: f32,
}

impl Lash {
    /// Where its tip is, from its ship at `mouth`.
    pub fn end(&self, mouth: Vec2) -> Vec2 {
        mouth + from_angle(self.angle) * self.tip
    }
}

/// How far out a lash is, from 0 to a little past 1 and back, `t` of the way
/// through it: fast out, overshooting, and snapping back.
fn lashing(t: f32) -> f32 {
    let t: f32 = t.clamp(0.0, 1.0);
    if t < 0.45 {
        let out: f32 = t / 0.45;
        1.1 * (1.0 - (1.0 - out).powi(3))
    } else {
        let back: f32 = (t - 0.45) / 0.55;
        1.1 * (1.0 - back * back)
    }
}

impl World {
    /// Whether `enemy` can be swallowed: weak enough, or one that bursts, and
    /// never a boss, a pillar or a copy.
    pub fn edible(enemy: &Enemy) -> bool {
        let weak: bool = enemy.health <= enemy.max_health * EDIBLE;
        !enemy.kind.is_boss() && !enemy.barrier && !enemy.illusion && (weak || enemy.kind == EnemyKind::Burster)
    }

    /// Where a lamprey's mouth is.
    pub fn mouth(&self, pilot: usize) -> Vec2 {
        let player = &self.players[pilot];
        player.pos + from_angle(player.facing) * (PLAYER_SIZE * 0.45)
    }

    /// Has the ship `pilot` lash out with its tongue, or throw it as a hook with
    /// so much `charge`: a forked tongue lashes three ways, and a hydra hook goes
    /// for every foe around at once instead of where the ship aims.
    pub(crate) fn lash(&mut self, pilot: usize, hook: Option<f32>) {
        let facing: f32 = self.players[pilot].facing;
        let has = |upgrade: Upgrade| -> bool { self.players[pilot].loadout.has(upgrade) };
        let angles: Vec<f32> = match hook {
            Some(charge) if has(Upgrade::HydraHook) => {
                let heads: Vec<f32> = self.hydra_heads(pilot, HOOK_REACH.0 + HOOK_REACH.1 * charge);
                if heads.is_empty() { vec![facing] } else { heads }
            }
            None if has(Upgrade::ForkedTongue) => vec![facing - FORK, facing, facing + FORK],
            _ => vec![facing],
        };
        let reach: f32 = match hook {
            Some(charge) => HOOK_REACH.0 + HOOK_REACH.1 * charge,
            None => LASH_REACH,
        };
        self.lashes.retain(|l: &Lash| l.owner != pilot);
        for angle in angles {
            self.lashes.push(Lash {
                owner: pilot,
                angle,
                reach,
                hook,
                age: 0.0,
                tip: 0.0,
                turned: 0.0,
                phase: Reach::Out,
                held: None,
                struck: Vec::new(),
            });
        }
    }

    /// Which ways a hydra hook of the ship `pilot` reaching that far goes: to the
    /// foes around it, those weak enough to swallow first, then the nearest, but
    /// never a boss.
    fn hydra_heads(&self, pilot: usize, reach: f32) -> Vec<f32> {
        let mouth: Vec2 = self.mouth(pilot);
        let mut foes: Vec<&Enemy> = self
            .enemies
            .iter()
            .filter(|e: &&Enemy| !e.kind.is_boss() && !e.illusion && !e.barrier && !e.airborne())
            .filter(|e: &&Enemy| (e.pos - mouth).length() < reach)
            .filter(|e: &&Enemy| self.arena.clear_path(mouth, e.pos, TONGUE_WIDTH))
            .collect();
        foes.sort_by(|a: &&Enemy, b: &&Enemy| {
            let key = |e: &Enemy| -> (bool, f32) { (!World::edible(e), (e.pos - mouth).length()) };
            key(a).partial_cmp(&key(b)).unwrap_or(std::cmp::Ordering::Equal)
        });
        foes.iter()
            .take(HYDRA_HEADS)
            .map(|e: &&Enemy| crate::common::angle_to(mouth, e.pos))
            .collect()
    }

    /// Moves every tongue on along its lash or hook, hitting, holding, reeling and
    /// swallowing as it goes.
    pub(crate) fn step_lashes(&mut self, dt: f32) {
        let mut lashes: Vec<Lash> = std::mem::take(&mut self.lashes);
        for lash in &mut lashes {
            lash.age += dt;
            let mouth: Vec2 = self.mouth(lash.owner);
            match (lash.phase, lash.hook) {
                (Reach::Out, None) => {
                    let wall: f32 = self.wall_ahead(lash, mouth);
                    lash.tip = (lash.reach * lashing(lash.age / LASH_TIME)).min(wall);
                    self.whip(lash, mouth);
                    if lash.age >= LASH_TIME {
                        lash.phase = Reach::Back(0.0);
                        lash.tip = 0.0;
                    }
                }
                (Reach::Out, Some(_)) => {
                    let wall: f32 = self.wall_ahead(lash, mouth);
                    lash.tip = (lash.tip + HOOK_SPEED * dt).min(lash.reach).min(wall);
                    if self.snag(lash, mouth).is_none() && lash.tip >= lash.reach.min(wall) {
                        if wall < lash.reach {
                            let end: Vec2 = lash.end(mouth);
                            let color = self.ship_color(lash.owner);
                            self.burst(end, color, 6, 160.0, 0.25, 4.0);
                        }
                        lash.turned = lash.tip;
                        lash.phase = Reach::Back(0.0);
                    }
                }
                (Reach::Stuck(left), _) => {
                    let left: f32 = left - dt;
                    lash.phase = Reach::Stuck(left);
                    if left <= 0.0 {
                        self.hooked(lash);
                    }
                }
                (Reach::Reel(spent), _) => {
                    let spent: f32 = spent + dt;
                    lash.phase = Reach::Reel(spent);
                    let pull: f32 = (spent / HOOK_REEL).min(1.0);
                    lash.tip = lash.turned * (1.0 - pull * pull * pull);
                    let end: Vec2 = lash.end(mouth);
                    let boss: Option<(u32, Vec2, f32)> = lash
                        .held
                        .and_then(|id: u32| self.enemies.iter().find(|e: &&Enemy| e.id == id))
                        .filter(|e: &&Enemy| e.kind.is_boss())
                        .map(|e: &Enemy| (e.id, e.pos, e.kind.stats().size));
                    match boss {
                        Some((_, at, size)) => self.ride_in(lash.owner, (at, size), lash.angle, (spent, dt)),
                        None => {
                            if let Some(foe) = lash
                                .held
                                .and_then(|id: u32| self.enemies.iter_mut().find(|e: &&mut Enemy| e.id == id))
                            {
                                foe.pos = self.arena.slide(foe.pos, foe.kind.stats().size, end - foe.pos).pos;
                                foe.vel = Vec2::ZERO;
                                foe.stun = foe.stun.max(0.1);
                            }
                        }
                    }
                    if pull >= 1.0 {
                        match (lash.held.take(), boss) {
                            (Some(id), Some((_, at, _))) => self.latch(lash.owner, id, at),
                            (Some(id), None) => self.gulp(lash.owner, id, false),
                            _ => {}
                        }
                        lash.phase = Reach::Back(HOOK_BACK);
                    }
                }
                (Reach::Back(spent), _) => {
                    let spent: f32 = spent + dt;
                    lash.phase = Reach::Back(spent);
                    lash.tip = lash.turned * (1.0 - (spent / HOOK_BACK).min(1.0)).powi(2);
                }
            }
        }
        lashes.retain(|l: &Lash| !matches!(l.phase, Reach::Back(spent) if spent >= HOOK_BACK));
        self.lashes.append(&mut lashes);
    }

    /// How far out from `mouth` a tongue can go before a wall stops it.
    fn wall_ahead(&self, lash: &Lash, mouth: Vec2) -> f32 {
        (self.arena.raycast(mouth, from_angle(lash.angle), lash.reach) - mouth).length()
    }

    /// Hits every foe along a lash from `mouth` out to its tip it did not hit yet.
    fn whip(&mut self, lash: &mut Lash, mouth: Vec2) {
        let end: Vec2 = lash.end(mouth);
        let pilot: usize = lash.owner;
        let hits: Vec<usize> = (0..self.enemies.len())
            .filter(|&k: &usize| {
                let foe: &Enemy = &self.enemies[k];
                !foe.illusion
                    && !foe.phased()
                    && !foe.airborne()
                    && !lash.struck.contains(&foe.id)
                    && distance_to_segment(foe.pos, mouth, end) < foe.kind.stats().size / 2.0 + TONGUE_WIDTH
            })
            .collect();
        let forked: f32 = if self.players[pilot].loadout.has(Upgrade::ForkedTongue) {
            FORK_SHARE
        } else {
            1.0
        };
        let damage: f32 = LASH_DAMAGE * forked * self.damage_multiplier(pilot);
        for index in hits {
            lash.struck.push(self.enemies[index].id);
            self.lick(pilot, index, damage, mouth);
        }
    }

    /// Sticks a hook going out into the first foe its tip reaches, holding still a
    /// moment; which one, if any.
    fn snag(&mut self, lash: &mut Lash, mouth: Vec2) -> Option<u32> {
        let end: Vec2 = lash.end(mouth);
        let index: usize = (0..self.enemies.len())
            .filter(|&k: &usize| {
                let foe: &Enemy = &self.enemies[k];
                !foe.illusion
                    && !foe.phased()
                    && !foe.airborne()
                    && distance_to_segment(foe.pos, mouth, end) < foe.kind.stats().size / 2.0 + TONGUE_WIDTH
            })
            .min_by(|&a: &usize, &b: &usize| {
                let (da, db): (f32, f32) =
                    ((self.enemies[a].pos - mouth).length(), (self.enemies[b].pos - mouth).length());
                da.total_cmp(&db)
            })?;
        let charge: f32 = lash.hook.unwrap_or(1.0);
        let damage: f32 = HOOK_DAMAGE * charge.max(0.3) * self.damage_multiplier(lash.owner);
        let id: u32 = self.enemies[index].id;
        lash.tip = (self.enemies[index].pos - mouth).length();
        lash.turned = lash.tip;
        lash.held = Some(id);
        lash.phase = Reach::Stuck(HOOK_HOLD);
        let at: Vec2 = self.enemies[index].pos;
        self.lick(lash.owner, index, damage, mouth);
        let foe: &mut Enemy = &mut self.enemies[index];
        if foe.health <= 0.0 && !foe.kind.is_boss() && !foe.barrier && !foe.illusion {
            foe.health = 1.0;
        }
        let loadout: &crate::upgrade::Loadout = &self.players[lash.owner].loadout;
        let (barbed, hooked): (bool, bool) = (loadout.has(Upgrade::Barbed), loadout.has(Upgrade::Hooked));
        let ship: Vec2 = self.players[lash.owner].pos;
        for foe in self
            .enemies
            .iter_mut()
            .filter(|e: &&mut Enemy| (e.pos - at).length() < BARB_SPLASH)
        {
            if barbed {
                foe.venom = (foe.venom + BARB_VENOM).min(VENOM_LIMIT);
                foe.venom_time = VENOM_TIME;
            }
            if hooked && !foe.kind.is_boss() && foe.id != id {
                foe.vel += (ship - foe.pos).normalise() * (HOOK_DRAG * 0.6);
            }
        }
        self.fx.add_shake(5.0);
        Some(id)
    }

    /// Decides what a hook stuck in a foe does once it held still long enough:
    /// reels it in to be swallowed if it can be, or lets go, dragging it along if
    /// its ship's tongue is hooked.
    fn hooked(&mut self, lash: &mut Lash) {
        let Some(id) = lash.held else {
            lash.phase = Reach::Back(0.0);
            return;
        };
        let pilot: usize = lash.owner;
        match self.enemies.iter_mut().find(|e: &&mut Enemy| e.id == id) {
            Some(foe) if World::edible(foe) || foe.kind.is_boss() => lash.phase = Reach::Reel(0.0),
            Some(foe) => {
                if self.players[pilot].loadout.has(Upgrade::Hooked) && !foe.kind.is_boss() {
                    let toward: Vec2 = (self.players[pilot].pos - foe.pos).normalise();
                    foe.vel += toward * HOOK_DRAG;
                }
                lash.held = None;
                lash.phase = Reach::Back(0.0);
            }
            None => {
                lash.held = None;
                lash.phase = Reach::Back(0.0);
            }
        }
    }

    /// Pulls the ship `pilot` in along its tongue towards a boss at `at`, `size`
    /// across, which its hook stuck in along `angle`, `spent` of the reel in, to
    /// sit against its side by the end of it.
    fn ride_in(&mut self, pilot: usize, (at, size): (Vec2, f32), angle: f32, (spent, dt): (f32, f32)) {
        let seat: Vec2 = at - from_angle(angle) * (size / 2.0 + PLAYER_SIZE * 0.4);
        let ship: Vec2 = self.players[pilot].pos;
        let share: f32 = (dt / (HOOK_REEL - spent + dt).max(dt)).min(1.0);
        self.players[pilot].pos = self.arena.slide(ship, PLAYER_SIZE, (seat - ship) * share).pos;
        self.players[pilot].vel = Vec2::ZERO;
    }

    /// Latches the ship `pilot` onto the boss `boss` at `at`, where it was pulled
    /// in to.
    fn latch(&mut self, pilot: usize, boss: u32, at: Vec2) {
        let player = &mut self.players[pilot];
        player.leech = Some(Leech {
            boss,
            offset: player.pos - at,
            left: LEECH_TIME,
            bite: LEECH_BITE,
            health: player.health,
        });
        let color = self.ship_color(pilot);
        self.fx.spawn_ring(self.mouth(pilot), 30.0, color);
        self.fx.add_shake(5.0);
        self.cue(Cue::Gulp);
    }

    /// Carries each lamprey latched onto a boss along with it, draining it and
    /// healing, until the boss shakes it off: in time, with a heavy enough blow,
    /// leaping or diving, or falling.
    pub(crate) fn step_leeches(&mut self, dt: f32) {
        for pilot in 0..self.players.len() {
            let Some(mut leech) = self.players[pilot].leech else {
                continue;
            };
            let boss: Option<(usize, Vec2, bool)> = self
                .enemies
                .iter()
                .position(|e: &Enemy| e.id == leech.boss)
                .map(|i: usize| (i, self.enemies[i].pos, self.enemies[i].airborne()));
            let health: f32 = self.players[pilot].health;
            leech.left -= dt;
            let shaken: bool = leech.left <= 0.0 || leech.health - health >= LEECH_SHAKE;
            match boss {
                Some((index, at, false)) if !shaken && self.players[pilot].alive() => {
                    let ship: Vec2 = self.players[pilot].pos;
                    let seat: Vec2 = at + leech.offset;
                    self.players[pilot].pos = self.arena.slide(ship, PLAYER_SIZE, seat - ship).pos;
                    self.players[pilot].vel = Vec2::ZERO;
                    leech.health = health;
                    leech.bite -= dt;
                    if leech.bite <= 0.0 {
                        leech.bite += LEECH_BITE;
                        self.leech_bite(pilot, index);
                    }
                    self.players[pilot].leech = Some(leech);
                }
                Some((_, at, _)) => self.shake_off(pilot, at),
                None => self.players[pilot].leech = None,
            }
        }
    }

    /// Has the lamprey `pilot` latched onto the boss at `index` drain it for one
    /// bite, healing for some of it.
    fn leech_bite(&mut self, pilot: usize, index: usize) {
        let at: Vec2 = self.enemies[index].pos;
        let before: f32 = self.enemies[index].health.max(0.0);
        let damage: f32 = LEECH_DRAIN * LEECH_BITE * self.damage_multiplier(pilot);
        self.damage_enemy((pilot, Some(WeaponType::Tongue)), index, damage, at, Vec2::ZERO);
        let dealt: f32 = before - self.enemies[index].health.max(0.0);
        self.heal(pilot, dealt * LEECH_MEND);
    }

    /// Has the boss at `at` shake off the lamprey `pilot` latched onto it, which
    /// is flung away from it.
    fn shake_off(&mut self, pilot: usize, at: Vec2) {
        let player = &mut self.players[pilot];
        player.leech = None;
        let away: Vec2 = (player.pos - at).normalise();
        player.vel = away * LEECH_FLING;
        player.invulnerable = player.invulnerable.max(0.3);
        let pos: Vec2 = player.pos;
        let color = self.ship_color(pilot);
        self.burst(pos, color, 12, 220.0, 0.35, 5.0);
    }

    /// Hurts the foe at `index` with the tongue of the ship `pilot`, poisoning it
    /// if the tongue is barbed.
    fn lick(&mut self, pilot: usize, index: usize, damage: f32, from: Vec2) {
        if self.players[pilot].loadout.has(Upgrade::Barbed) {
            let foe: &mut Enemy = &mut self.enemies[index];
            foe.venom = (foe.venom + BARB_VENOM).min(VENOM_LIMIT);
            foe.venom_time = VENOM_TIME;
        }
        self.damage_enemy((pilot, Some(WeaponType::Tongue)), index, damage, from, Vec2::ZERO);
    }

    /// Has the ship `pilot` swallow the foe `id` whole: it falls without bursting,
    /// splitting or leaving anything behind, and heals the ship the more the
    /// bigger it was; from its maw, it keeps the ship from harm a moment.
    pub(crate) fn gulp(&mut self, pilot: usize, id: u32, maw: bool) {
        let Some(index) = self.enemies.iter().position(|e: &Enemy| e.id == id) else {
            return;
        };
        let (size, kind, from): (f32, EnemyKind, Vec2) = {
            let foe: &Enemy = &self.enemies[index];
            (foe.kind.stats().size, foe.kind, foe.pos)
        };
        let mouth: Vec2 = self.mouth(pilot);
        self.fx.spawn_swallow(kind, from, mouth);
        let foe: &mut Enemy = &mut self.enemies[index];
        foe.devoured = true;
        foe.health = 0.0;
        foe.slayer = pilot;
        let (mend, per): (f32, f32) = GULP_MEND;
        let extra: f32 = self.players[pilot].loadout.rank(Upgrade::Transfusion) as f32;
        self.heal(pilot, mend + per * size + extra);
        let facing: Vec2 = from_angle(self.players[pilot].facing);
        self.players[pilot].vel -= facing * GULP_KICK;
        self.players[pilot].gulp = 1.0;
        if maw {
            let player = &mut self.players[pilot];
            player.invulnerable = player.invulnerable.max(MAW_GULP_GUARD);
        }
        if self.players[pilot].loadout.has(Upgrade::Feast) {
            self.top_up(pilot, crate::device::GULP_CHARGE);
        }
        if self.players[pilot].loadout.has(Upgrade::Gorged) {
            self.players[pilot].gorged = crate::device::GORGED_TIME;
        }
        let color = self.ship_color(pilot);
        self.fx.spawn_ring(mouth, 26.0, color);
        self.fx.add_shake(4.0);
        self.cue(Cue::Gulp);
    }

    /// Starts the maw of the ship `pilot` opening, as its ability is held down.
    pub(crate) fn open_maw(&mut self, pilot: usize) {
        let color = self.ship_color(pilot);
        self.fx.spawn_ring(self.mouth(pilot), 40.0, color);
        self.cue(Cue::Suck);
    }

    /// Whether the maw of the ship `pilot` is open to suck foes in.
    pub fn maw_open(&self, pilot: usize) -> bool {
        let player = &self.players[pilot];
        player.loadout.ship == crate::ship::Ship::Lamprey && player.boosting && player.alive()
    }

    /// How far the maw of the ship `pilot` sucks.
    pub fn maw_reach(&self, pilot: usize) -> f32 {
        MAW_REACH * (1.0 + 0.15 * self.players[pilot].loadout.rank(Upgrade::WideMaw) as f32)
    }

    /// Opens or closes every maw as its ability is held or let go, and has those
    /// open suck foes into their mouths, swallow the weak ones reaching them and
    /// drain the rest.
    pub(crate) fn step_maws(&mut self, dt: f32) {
        for pilot in 0..self.players.len() {
            let open: bool = self.maw_open(pilot);
            let opening: f32 = if open { MAW_OPENING } else { -MAW_OPENING };
            let player = &mut self.players[pilot];
            player.maw = (player.maw + opening * dt).clamp(0.0, 1.0);
            if !open {
                continue;
            }
            self.players[pilot].invulnerable = self.players[pilot].invulnerable.max(dt * 2.0);
            let (ship, mouth, reach): (Vec2, Vec2, f32) =
                (self.players[pilot].pos, self.mouth(pilot), self.maw_reach(pilot));
            let loadout = &self.players[pilot].loadout;
            let drain: f32 = MAW_DRAIN
                * (1.0 + 0.4 * loadout.rank(Upgrade::Bloodletting) as f32)
                * self.damage_multiplier(pilot)
                * dt;
            let (numbs, sours, swallows): (bool, bool, bool) = (
                loadout.has(Upgrade::Numbing),
                loadout.holds(Relic::Brine),
                loadout.holds(Relic::Riptide),
            );
            let mut swallowed: Vec<u32> = Vec::new();
            let mut drained: Vec<(usize, f32)> = Vec::new();
            for (index, foe) in self.enemies.iter_mut().enumerate() {
                if foe.illusion || foe.barrier {
                    continue;
                }
                let gap: Vec2 = ship - foe.pos;
                let far: f32 = gap.length();
                if far > reach + foe.kind.stats().size / 2.0 {
                    continue;
                }
                let size: f32 = foe.kind.stats().size;
                let lips: f32 = size / 2.0 + PLAYER_SIZE * 0.6;
                if !foe.kind.is_boss() {
                    let to_mouth: Vec2 = mouth - foe.pos;
                    let near: f32 = (1.0 - far / reach).clamp(0.0, 1.0);
                    let speed: f32 = MAW_SUCK.0 + (MAW_SUCK.1 - MAW_SUCK.0) * near;
                    let swirl: Vec2 = Vec2::new(-to_mouth.y, to_mouth.x).normalise() * 0.3;
                    let step: f32 = (speed * dt).min((to_mouth.length() - lips * 0.8).max(0.0));
                    let way: Vec2 = (to_mouth.normalise() + swirl * (1.0 - near)).normalise();
                    foe.pos = self.arena.slide(foe.pos, size, way * step).pos;
                    foe.vel = Vec2::ZERO;
                    if numbs {
                        foe.stun = foe.stun.max(0.1);
                    }
                }
                let touching: bool = (foe.pos - mouth).length() < lips;
                if !touching {
                    continue;
                }
                if World::edible(foe) {
                    swallowed.push(foe.id);
                } else {
                    let share: f32 = if foe.kind.is_boss() { MAW_BOSS_DRAIN } else { 1.0 };
                    if sours {
                        foe.venom = (foe.venom + BARB_VENOM * dt).min(VENOM_LIMIT);
                        foe.venom_time = VENOM_TIME;
                    }
                    drained.push((index, drain * share));
                }
            }
            for (index, damage) in drained {
                let before: f32 = self.enemies[index].health.max(0.0);
                if self.enemies[index].hurt(damage, mouth) {
                    let foe: &mut Enemy = &mut self.enemies[index];
                    foe.slayer = pilot;
                    let dealt: f32 = before - foe.health.max(0.0);
                    self.credit(pilot, Some(WeaponType::Tongue), dealt);
                    self.heal(pilot, dealt * MAW_MEND);
                }
            }
            for id in swallowed {
                self.gulp(pilot, id, true);
            }
            if swallows {
                let eaten: Vec<Bullet> = self
                    .bullets
                    .extract_if(.., |b: &mut Bullet| !b.friendly && (b.pos - ship).length() < reach)
                    .collect();
                let color = self.ship_color(pilot);
                for bullet in eaten {
                    self.fx
                        .spawn_spark(bullet.pos, (mouth - bullet.pos) * 2.5, color, 0.35, 5.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ship::Ship,
        world::{
            PlayerInput,
            tests::{DT, add_enemy, world_with},
        },
    };

    /// A lamprey at `(600, 600)` facing right, with foes of those kinds at those
    /// spots, each as tough as the others and at that share of its health.
    fn feeding(foes: &[(EnemyKind, Vec2, f32)]) -> World {
        let mut world: World = world_with(Ship::Lamprey);
        world.enemies.clear();
        world.arena = crate::arena::Arena::open();
        world.players[0].pos = Vec2::new(600.0, 600.0);
        world.players[0].facing = 0.0;
        for &(kind, spot, share) in foes {
            add_enemy(&mut world, kind, spot);
            let foe: &mut Enemy = world.enemies.last_mut().unwrap();
            (foe.pos, foe.stun, foe.max_health) = (spot, 99.0, 600.0);
            foe.health = foe.max_health * share;
        }
        world
            .enemies
            .retain(|e: &Enemy| foes.iter().any(|f: &(EnemyKind, Vec2, f32)| f.0 == e.kind));
        world
    }

    fn settle(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            world.players[0].pos = Vec2::new(600.0, 600.0);
            world.step_combat(DT, false);
            world.resolve_deaths();
        }
    }

    #[test]
    fn a_lash_whips_every_foe_in_a_short_line_ahead_and_none_past_it() {
        let mut world: World = feeding(&[
            (EnemyKind::Behemoth, Vec2::new(680.0, 600.0), 1.0),
            (EnemyKind::Behemoth, Vec2::new(760.0, 605.0), 1.0),
            (EnemyKind::Behemoth, Vec2::new(950.0, 600.0), 1.0),
            (EnemyKind::Behemoth, Vec2::new(500.0, 600.0), 1.0),
        ]);
        world.lash(0, None);
        settle(&mut world, 0.4);
        let hit: Vec<bool> = world.enemies.iter().map(|e: &Enemy| e.health < e.max_health).collect();
        assert_eq!(hit, [true, true, false, false]);
    }

    #[test]
    fn a_hook_swallows_a_weak_foe_whole_and_only_hurts_a_strong_one_or_a_boss() {
        let mut world: World = feeding(&[(EnemyKind::Behemoth, Vec2::new(800.0, 600.0), 0.3)]);
        world.players[0].health = 40.0;
        let kills: u32 = world.players[0].stats.kills;
        world.lash(0, Some(1.0));
        settle(&mut world, 1.0);
        assert!(world.enemies.is_empty());
        assert!(world.players[0].health > 40.0 && world.players[0].stats.kills == kills + 1);

        let mut world: World = feeding(&[(EnemyKind::Behemoth, Vec2::new(800.0, 600.0), 1.0)]);
        world.lash(0, Some(1.0));
        settle(&mut world, 1.0);
        assert!(world.enemies.len() == 1 && world.enemies[0].health < world.enemies[0].max_health);

        let mut world: World = feeding(&[(EnemyKind::Reaper, Vec2::new(800.0, 600.0), 0.05)]);
        world.lash(0, Some(1.0));
        settle(&mut world, 1.0);
        assert_eq!(world.enemies.len(), 1);
    }

    #[test]
    fn a_tongue_stops_at_a_wall_and_a_foe_a_hook_would_kill_is_still_swallowed_whole() {
        let wall: usize = (700.0 / crate::arena::CELL) as usize;
        let row: usize = (600.0 / crate::arena::CELL) as usize;
        for hook in [None, Some(1.0)] {
            let mut world: World = feeding(&[(EnemyKind::Behemoth, Vec2::new(780.0, 600.0), 1.0)]);
            world.arena = crate::arena::Arena::with_walls(&[(wall, row - 1), (wall, row), (wall, row + 1)]);
            world.lash(0, hook);
            settle(&mut world, 0.6);
            assert_eq!(world.enemies[0].health, world.enemies[0].max_health, "{hook:?}");
        }

        let mut world: World = feeding(&[(EnemyKind::Behemoth, Vec2::new(800.0, 600.0), 0.05)]);
        world.players[0].health = 40.0;
        world.lash(0, Some(1.0));
        settle(&mut world, 1.0);
        assert!(world.enemies.is_empty() && world.players[0].health > 40.0);
    }

    #[test]
    fn a_forked_tongue_lashes_three_ways_and_a_hydra_hook_seizes_every_foe_around() {
        let spots: [Vec2; 3] = [-0.38f32, 0.0, 0.38].map(|a: f32| Vec2::new(600.0, 600.0) + from_angle(a) * 140.0);
        let mut world: World = feeding(&spots.map(|at: Vec2| (EnemyKind::Behemoth, at, 1.0)));
        world.players[0].loadout.grant(Upgrade::ForkedTongue);
        world.lash(0, None);
        settle(&mut world, 0.4);
        assert!(world.enemies.iter().all(|e: &Enemy| e.health < e.max_health));

        let mut world: World = feeding(&[
            (EnemyKind::Behemoth, Vec2::new(800.0, 600.0), 0.2),
            (EnemyKind::Behemoth, Vec2::new(420.0, 600.0), 0.2),
            (EnemyKind::Behemoth, Vec2::new(600.0, 780.0), 0.2),
            (EnemyKind::Behemoth, Vec2::new(600.0, 420.0), 1.0),
        ]);
        world.players[0].loadout.grant(Upgrade::HydraHook);
        world.players[0].health = 40.0;
        let strong: u32 = world.enemies[3].id;
        world.lash(0, Some(1.0));
        settle(&mut world, 1.2);
        assert_eq!(world.enemies.len(), 1);
        assert!(world.enemies[0].id == strong && world.enemies[0].health < world.enemies[0].max_health);
        assert!(world.players[0].health > 40.0);
    }

    #[test]
    fn a_hook_in_a_boss_latches_the_ship_on_to_drain_it_until_it_is_shaken_off() {
        let mut world: World = feeding(&[(EnemyKind::Overlord, Vec2::new(850.0, 600.0), 1.0)]);
        (world.enemies[0].guard, world.enemies[0].wards) = (None, 0);
        world.enemies[0].attacks.clear();
        world.players[0].health = 40.0;
        world.lash(0, Some(1.0));
        let mut latched: f32 = 0.0;
        for _ in 0..(5.0 / DT) as usize {
            world.enemies[0].pos = Vec2::new(850.0, 600.0);
            world.step_combat(DT, false);
            if world.players[0].leech.is_some() {
                latched += DT;
                let gap: f32 = (world.players[0].pos - world.enemies[0].pos).length();
                assert!(gap < world.enemies[0].kind.stats().size);
            }
        }
        assert!((LEECH_TIME - 0.1..LEECH_TIME + 0.1).contains(&latched), "{latched}");
        assert!(world.players[0].leech.is_none() && world.players[0].health > 40.0);
        assert!(world.enemies[0].health < world.enemies[0].max_health);

        let mut world: World = feeding(&[(EnemyKind::Overlord, Vec2::new(850.0, 600.0), 1.0)]);
        world.enemies[0].attacks.clear();
        world.lash(0, Some(1.0));
        while world.players[0].leech.is_none() {
            world.step_combat(DT, false);
        }
        world.players[0].health -= LEECH_SHAKE;
        world.step_combat(DT, false);
        assert!(world.players[0].leech.is_none());
    }

    #[test]
    fn a_burster_is_always_swallowed_and_neither_it_nor_an_amoeba_leaves_anything_behind() {
        for kind in [EnemyKind::Burster, EnemyKind::Amoeba] {
            let share: f32 = if kind == EnemyKind::Burster { 1.0 } else { 0.2 };
            let mut world: World = feeding(&[(kind, Vec2::new(800.0, 600.0), share)]);
            world.lash(0, Some(1.0));
            settle(&mut world, 1.0);
            assert!(world.enemies.is_empty(), "{kind:?}");
            assert!(world.blasts.is_empty() && world.players[0].health == world.players[0].loadout.max_health());
        }
    }

    #[test]
    fn a_maw_held_open_sucks_foes_to_its_mouth_swallows_the_weak_drains_the_rest_and_spares_the_ship() {
        let mut world: World = feeding(&[
            (EnemyKind::Behemoth, Vec2::new(760.0, 600.0), 0.2),
            (EnemyKind::Behemoth, Vec2::new(600.0, 760.0), 1.0),
        ]);
        for foe in &mut world.enemies {
            foe.stun = 0.0;
        }
        let tough: u32 = world.enemies[1].id;
        world.players[0].health = world.players[0].loadout.max_health();
        let (mut guarded, mut spared): (bool, bool) = (false, true);
        for k in 0..(1.6 / DT) as usize {
            world.players[0].pos = Vec2::new(600.0, 600.0);
            let held: PlayerInput = PlayerInput {
                ability: k < (1.4 / DT) as usize,
                ..PlayerInput::default()
            };
            world.step(DT, &held);
            let open: bool = world.players[0].maw > 0.0;
            guarded |= world.players[0].invulnerable > 0.0;
            spared &= !open || world.players[0].health == world.players[0].loadout.max_health();
        }
        assert!(world.enemies.iter().all(|e: &Enemy| e.id == tough));
        assert!(world.enemies[0].health < world.enemies[0].max_health);
        let size: f32 = world.enemies[0].kind.stats().size;
        assert!((world.enemies[0].pos - world.mouth(0)).length() < size);
        assert!(guarded && spared);
        assert!(world.players[0].maw <= 0.0 && world.players[0].energy < 0.6);
    }
}
