use std::f32::consts::{PI, TAU};

use redixel::prelude::Vec2;

use crate::{
    common::{
        ARENA_SIZE, BURN_TIME, CHARGE_FULL_BONUS, CHILL_TIME, PLAYER_SIZE, Rgb, Rng, from_angle, squares_overlap,
    },
    effects::Effects,
    enemy::{Enemy, EnemyKind},
    upgrade::Upgrade,
    weapon::{Bullet, CRYO_COLOR, Split, WeaponStats, WeaponType},
    world::{Blast, Cue, World},
};

/// How far ahead of the ship's middle its guns are.
pub const MUZZLE: f32 = 27.0;

/// How far a homing bullet looks for a target.
const HOMING_RANGE: f32 = 420.0;

/// How hard a pulse laser's bolts turn once they seek, and how often they bounce
/// once they rebound.
const TRACKER_TURN: f32 = 3.5;
const REBOUNDS: u32 = 2;

/// How hard, and from how far, a plasma bolt drags enemies along.
const GRAVITY_PULL: f32 = 900.0;
const GRAVITY_REACH: f32 = 170.0;

/// How many enemies a railgun's hit arcs to, and the share of its damage.
const RAIL_ARCS: usize = 2;
const RAIL_ARC_SHARE: f32 = 0.4;

/// How many shots a railgun gets back for a kill.
const RECLAIMED: f32 = 2.0;

/// The share of a pickup's ammo that a full charge takes.
const CHARGED_AMMO: f32 = 0.2;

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
const WELL_SPARKS: f32 = 6000.0;

/// How many sparks fly off each enemy a lance goes through.
const LANCE_SPARKS: usize = 200;

/// How far a bullet may move between two checks for a hit.
const HIT_STEP: f32 = 20.0;

const DRONE_COOLDOWN: f32 = 0.7;
const DRONE_DAMAGE: f32 = 10.0;

impl World {
    /// Where the player's drones are.
    pub fn drones(&self) -> impl Iterator<Item = Vec2> + use<> {
        let (count, time, pos): (u32, f32, Vec2) = (self.loadout.rank(Upgrade::Drone), self.time, self.player.pos);
        (0..count).map(move |i: u32| pos + from_angle(time * 2.0 + PI * i as f32) * 44.0)
    }

    pub(crate) fn step_drones(&mut self, dt: f32) {
        self.player.drone_cooldown -= dt;
        if self.player.drone_cooldown > 0.0 {
            return;
        }

        self.player.drone_cooldown = DRONE_COOLDOWN;
        for pos in self.drones() {
            if let Some(index) = self.nearest_enemy(pos, 450.0, &[]) {
                let dir: Vec2 = (self.enemies[index].pos - pos).normalise();
                self.bullets.push(Bullet {
                    damage: DRONE_DAMAGE * self.damage_multiplier(),
                    size: 6.0,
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
    pub fn muzzle(&self) -> Vec2 {
        self.arena
            .raycast(self.player.pos, from_angle(self.player.facing), MUZZLE)
    }

    /// What everything the player does is multiplied by right now.
    pub fn damage_multiplier(&self) -> f32 {
        self.loadout.damage_multiplier() * self.situation()
    }

    /// The part of it that comes and goes.
    fn situation(&self) -> f32 {
        let desperate: bool = self.player.health < self.loadout.max_health() * 0.4;
        let mut factor: f32 = 1.0;
        if desperate && self.loadout.has(Upgrade::Meltdown) {
            factor *= 1.6;
        }
        if self.player.charge >= 1.0 && self.loadout.has(Upgrade::Overdrive) {
            factor *= 1.4;
        }
        if self.player.ambush > 0.0 {
            factor *= self.loadout.ambush_multiplier();
        }
        factor
    }

    /// A plain shot of `weapon`, with every upgrade that bears on it.
    fn forge(&self, weapon: WeaponType, pos: Vec2, dir: Vec2) -> Bullet {
        let plain: Bullet = Bullet::new(weapon, pos, dir);
        let has = |upgrade: Upgrade| -> bool { self.loadout.has(upgrade) };
        let multiplier: f32 = self.damage_multiplier();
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
            blast_damage: plain.blast_damage * multiplier,
            ..plain
        };
        match weapon {
            WeaponType::Pulse if has(Upgrade::Tracker) => bullet.homing = TRACKER_TURN,
            WeaponType::Pulse if has(Upgrade::Rebound) => bullet.bounces = REBOUNDS,
            WeaponType::Scatter if has(Upgrade::MassDriver) => {
                let stats: WeaponStats = weapon.stats();
                bullet.damage = damage * stats.pellets as f32 * 1.15;
                bullet.size = 21.0;
                bullet.life = 1.3;
                bullet.max_life = bullet.life;
                bullet.pierce = 1;
            }
            WeaponType::Scatter if has(Upgrade::Molten) => bullet.ignites = true,
            WeaponType::Flare if has(Upgrade::Cryo) => {
                bullet.ignites = false;
                bullet.chills = true;
                bullet.tint = Some(CRYO_COLOR);
            }
            WeaponType::Missiles if has(Upgrade::Cluster) => bullet.split = split(0.4),
            WeaponType::Missiles if has(Upgrade::Warhead) => {
                bullet.blast = 110.0;
                bullet.blast_damage = 35.0 * multiplier;
            }
            WeaponType::Railgun => bullet.arcs = has(Upgrade::Conductor),
            WeaponType::Plasma if has(Upgrade::Fission) => bullet.split = split(0.5),
            WeaponType::Plasma if has(Upgrade::Gravity) => bullet.pull = GRAVITY_PULL,
            _ => {}
        }
        bullet
    }

    pub(crate) fn shoot(&mut self) {
        let weapon: WeaponType = self.player.weapon();
        let stats: WeaponStats = weapon.stats();
        let facing: Vec2 = from_angle(self.player.facing);
        let muzzle: Vec2 = self.muzzle();

        if weapon == WeaponType::Ion {
            let extra: usize = if self.loadout.has(Upgrade::Relay) { 3 } else { 0 };
            self.arc(ARC_JUMPS + extra, stats.damage * self.damage_multiplier());
        } else {
            let single: bool = weapon == WeaponType::Scatter && self.loadout.has(Upgrade::MassDriver);
            let pellets: usize = if single { 1 } else { stats.pellets };
            for i in 0..pellets {
                let fan: f32 = (i as f32 - (pellets - 1) as f32 / 2.0) * stats.spread;
                let angle: f32 = self.player.facing + fan + self.rng.signed() * stats.jitter;
                let bullet: Bullet = self.forge(weapon, muzzle, from_angle(angle));
                self.bullets.push(bullet);
            }
        }

        let rush: f32 = if self.player.boosting && self.loadout.has(Upgrade::Afterburner) {
            1.4
        } else {
            1.0
        };
        self.player.shoot_cooldown = stats.cooldown / (self.loadout.fire_rate_multiplier() * rush);
        self.player.vel -= facing * stats.recoil;
        self.player.spend_ammo(self.loadout.ammo_per_shot());
        self.fx.add_shake(stats.recoil * 0.015);
        self.burst(muzzle, weapon.color(), 3, 110.0, 0.15, 8.0);
        self.cue(Cue::Shoot(weapon));
    }

    /// Lightning from the ship to the nearest enemy ahead of it, and on from
    /// there, each jump in sight of the last.
    fn arc(&mut self, jumps: usize, damage: f32) {
        let color: Rgb = WeaponType::Ion.color();
        let facing: Vec2 = from_angle(self.player.facing);
        let mut from: Vec2 = self.player.pos;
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
            if self.loadout.has(Upgrade::Stasis) {
                self.enemies[index].freeze();
            }
            self.damage_enemy(index, damage, Vec2::ZERO);
            from = to;
        }
    }

    /// Lightning from the ship to every enemy around, walls or not.
    fn storm(&mut self, targets: usize, damage: f32) {
        let from: Vec2 = self.player.pos;
        let mut struck: Vec<u32> = Vec::new();
        self.fx.spawn_ring(from, STORM_REACH, WeaponType::Ion.color());

        while struck.len() < targets
            && let Some(index) = self.nearest_enemy(from, STORM_REACH, &struck)
        {
            struck.push(self.enemies[index].id);
            self.fx
                .spawn_beam(from, self.enemies[index].pos, WeaponType::Ion.color());
            self.fx.spawn_beam(from, self.enemies[index].pos, (255, 255, 255));
            self.damage_enemy(index, damage, Vec2::ZERO);
        }
    }

    /// Fires the charged shot. The weapon in hand decides what it is, and the
    /// charge how big and strong: damage grows faster than the time spent on
    /// it, and jumps at the end, so that charging longer always pays.
    pub(crate) fn release_charge(&mut self) {
        let charge: f32 = self.player.charge;
        let again: bool = charge >= 1.0 && std::mem::take(&mut self.player.spare_charge);
        self.player.charge = if again { 1.0 } else { 0.0 };
        let growth: f32 = if charge >= 1.0 { CHARGE_FULL_BONUS } else { charge };
        let each: f32 = growth * self.loadout.charged_multiplier() * self.situation();
        let power: f32 = each * charge;
        let count = |full: u32| -> u32 { (full as f32 * charge).ceil() as u32 };
        let (pos, facing): (Vec2, f32) = (self.muzzle(), self.player.facing);
        let weapon: WeaponType = self.player.weapon();
        let plain: Bullet = Bullet {
            charged: true,
            ..Bullet::new(weapon, pos, from_angle(facing))
        };

        match weapon {
            WeaponType::Pulse => self.bullets.push(Bullet {
                size: 18.0 + 24.0 * charge,
                damage: 110.0 * power,
                pierce: count(3),
                blast: 40.0 + 60.0 * charge,
                blast_damage: 60.0 * power,
                ..plain
            }),
            WeaponType::Scatter => {
                let pellets: u32 = count(32);
                for i in 0..pellets {
                    let dir: Vec2 = from_angle(facing + TAU * i as f32 / pellets as f32);
                    self.bullets.push(Bullet {
                        damage: 22.0 * each,
                        life: 0.6,
                        ignites: self.loadout.has(Upgrade::Molten),
                        ..Bullet::new(weapon, pos, dir)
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
                    damage: plain.damage * self.loadout.charged_multiplier(),
                }),
                ignites: !self.loadout.has(Upgrade::Cryo),
                chills: self.loadout.has(Upgrade::Cryo),
                tint: self.loadout.has(Upgrade::Cryo).then_some(CRYO_COLOR),
                ..plain
            }),
            WeaponType::Missiles => {
                let missiles: u32 = count(10);
                for i in 0..missiles {
                    let fan: f32 = (i as f32 - (missiles - 1) as f32 / 2.0) * 0.28;
                    self.bullets.push(Bullet {
                        damage: 32.0 * each,
                        ..Bullet::new(weapon, pos, from_angle(facing + fan))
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
                pull: WELL_PULL,
                life: 0.8 + 1.2 * charge,
                blast: 60.0 + 100.0 * charge,
                blast_damage: 110.0 * power,
                ..plain
            }),
            WeaponType::Ion => self.storm(count(STORM_TARGETS as u32) as usize, 65.0 * each),
        }

        let color: Rgb = weapon.color();
        self.player.vel -= from_angle(facing) * (350.0 * charge);
        self.fx.add_shake(4.0 + 8.0 * charge);
        self.fx.spawn_ring(pos, 50.0 + 60.0 * charge, color);
        if charge >= 1.0 {
            self.fx
                .spawn_popup(self.player.pos - Vec2::Y * 60.0, weapon.charged_name().into(), color);
        }
        self.player.shoot_cooldown = weapon.stats().cooldown;
        self.player.spend_ammo(weapon.stats().ammo * CHARGED_AMMO * charge);
        self.burst(pos, color, 24, 320.0, 0.4, 8.0);
        self.cue(Cue::ChargedShot);
    }

    /// Moves every bullet and resolves what it hits, in steps short enough for
    /// the fastest not to skip over anything.
    pub(crate) fn step_combat(&mut self, dt: f32, trail_due: bool) {
        let fastest: f32 = self.bullets.iter().map(|b: &Bullet| b.vel.length()).fold(0.0, f32::max);
        let steps: usize = ((fastest * dt / HIT_STEP).ceil() as usize).max(1);

        self.step_wells(dt);
        for step in 0..steps {
            self.step_bullets(dt / steps as f32, trail_due && step == 0);
            self.resolve_hits();
        }
    }

    /// Has the bullets that pull drag enemies along, singularities hardest of
    /// all as they slow to a halt.
    fn step_wells(&mut self, dt: f32) {
        for well in self.bullets.iter_mut().filter(|b: &&mut Bullet| b.pull > 0.0) {
            let reach: f32 = if well.well { WELL_REACH } else { GRAVITY_REACH };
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
        let mut sparks: Vec<(Vec2, Rgb)> = Vec::new();

        for bullet in &mut self.bullets {
            if bullet.friendly && bullet.homing > 0.0 {
                Self::home_in(bullet, &self.enemies, dt);
            }

            let from: Vec2 = bullet.pos;
            let to: Vec2 = from + bullet.vel * dt;
            bullet.life -= dt;

            if !bullet.ghost && self.arena.solid_at(to) && !self.arena.solid_at(from) {
                sparks.push((from, bullet.color()));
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
            }

            let inside: bool =
                (0.0..=ARENA_SIZE.x).contains(&bullet.pos.x) && (0.0..=ARENA_SIZE.y).contains(&bullet.pos.y);
            if bullet.life <= 0.0 || !inside {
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

        for (pos, color) in sparks {
            self.burst(pos, color, 4, 140.0, 0.25, 4.0);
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
            .filter(|gap: &Vec2| gap.length() < HOMING_RANGE)
            .min_by(|a: &Vec2, b: &Vec2| a.length_sq().total_cmp(&b.length_sq()));

        if let Some(gap) = target {
            let speed: f32 = bullet.vel.length();
            let turned: Vec2 = bullet.vel.lerp(gap.normalise() * speed, (dt * bullet.homing).min(1.0));
            if turned.length_sq() > 1.0 {
                bullet.vel = turned.normalise() * speed;
            }
        }
    }

    /// Hurts an enemy, sometimes doubly, and knocks it by `push`.
    fn damage_enemy(&mut self, index: usize, damage: f32, push: Vec2) {
        let critical: bool = self.rng.unit() < self.loadout.crit_chance();
        let multiplier: f32 = self.loadout.crit_multiplier();
        let enemy: &mut Enemy = &mut self.enemies[index];
        enemy.health -= if critical { damage * multiplier } else { damage };
        enemy.flash = 0.08;
        if !enemy.kind.is_boss() {
            enemy.vel += push;
        }

        let (pos, kind): (Vec2, EnemyKind) = (enemy.pos, enemy.kind);
        self.burst(pos, kind.stats().color, 5, 200.0, 0.3, 5.0);
        if critical {
            self.fx.spawn_popup(pos, "CRIT!".into(), (255, 220, 90));
        }
        self.cue(Cue::Hit);
    }

    /// Resolves bullets against enemies, the player, and each other.
    pub(crate) fn resolve_hits(&mut self) {
        let mut damage_taken: f32 = 0.0;

        for i in 0..self.bullets.len() {
            let bullet: &mut Bullet = &mut self.bullets[i];
            if bullet.destroyed || bullet.well {
                continue;
            }

            if bullet.friendly {
                self.hit_enemies(i);
            } else if self.player.invulnerable <= 0.0
                && squares_overlap(bullet.pos, bullet.size, self.player.pos, PLAYER_SIZE)
            {
                bullet.destroyed = true;
                damage_taken = damage_taken.max(bullet.damage);
            }
        }

        self.cancel_bullets();
        self.hurt_player(damage_taken);
        self.sweep_bullets();
    }

    /// Lands the bullet at `index` on the first enemy it touches anew.
    fn hit_enemies(&mut self, index: usize) {
        let bullet: &mut Bullet = &mut self.bullets[index];
        let touched: Option<usize> = self.enemies.iter().position(|e: &Enemy| {
            squares_overlap(bullet.pos, bullet.size, e.pos, e.kind.stats().size) && !bullet.struck.contains(&e.id)
        });
        let Some(target) = touched else { return };

        bullet.struck.push(self.enemies[target].id);
        if bullet.pierce == 0 {
            bullet.destroyed = true;
        } else {
            bullet.pierce -= 1;
        }

        let enemy: &mut Enemy = &mut self.enemies[target];
        let (pos, kind): (Vec2, EnemyKind) = (enemy.pos, enemy.kind);
        if bullet.ignites {
            enemy.burn = BURN_TIME;
        }
        if bullet.chills {
            enemy.chill = CHILL_TIME;
        }

        let damage: f32 = bullet.current_damage();
        let force: f32 = 300.0 * (damage / 20.0).min(1.5) * (PLAYER_SIZE / kind.stats().size);
        let push: Vec2 = bullet.vel.normalise() * force;
        let (lance, arcs, rail): (bool, bool, bool) = (bullet.ghost, bullet.arcs, bullet.weapon == WeaponType::Railgun);
        if lance {
            self.burst(pos, kind.stats().color, LANCE_SPARKS, 260.0, 0.4, 5.0);
        }
        self.damage_enemy(target, damage, push);
        if rail && self.loadout.has(Upgrade::Recycler) && self.enemies[target].health <= 0.0 {
            self.player.reload(RECLAIMED);
        }
        if arcs {
            self.arc_from(target, damage * RAIL_ARC_SHARE);
        }
    }

    /// Lightning from an enemy just hit to the ones nearest to it.
    fn arc_from(&mut self, index: usize, damage: f32) {
        let from: Vec2 = self.enemies[index].pos;
        let mut struck: Vec<u32> = vec![self.enemies[index].id];

        while struck.len() <= RAIL_ARCS
            && let Some(next) = self.nearest_enemy(from, ARC_JUMP, &struck)
        {
            struck.push(self.enemies[next].id);
            self.fx
                .spawn_beam(from, self.enemies[next].pos, WeaponType::Railgun.color());
            self.damage_enemy(next, damage, Vec2::ZERO);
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
                    let spent: (bool, bool) = (!a.charged, !b.charged);
                    sparks.push(a.pos);
                    self.bullets[i].destroyed = spent.0;
                    self.bullets[j].destroyed = spent.1;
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
            if bullet.friendly && bullet.blast > 0.0 {
                self.blasts.push(Blast {
                    pos:           bullet.pos,
                    radius:        bullet.blast,
                    enemy_damage:  bullet.blast_damage,
                    player_damage: 0.0,
                    color:         bullet.color(),
                });
            }
            if let Some(split) = bullet.split {
                self.burst_apart(&bullet, split);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::tests::{DT, add_enemy, empty_world};

    fn fly(world: &mut World, steps: usize) {
        for _ in 0..steps {
            world.step_combat(DT, false);
            world.resolve_deaths();
        }
    }

    #[test]
    fn a_piercing_bullet_hits_each_enemy_once() {
        let mut world: World = empty_world();
        world.player.pos = Vec2::new(100.0, 60.0);
        world.player.equip(WeaponType::Railgun);
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(200.0, 60.0));
        world.shoot();

        fly(&mut world, 60);
        assert_eq!(world.enemies[0].health, 200.0 - WeaponType::Railgun.stats().damage);
    }

    #[test]
    fn a_lance_hits_neighbours_once_each_at_any_frame_rate() {
        for rate in [30, 60, 6000] {
            let mut world: World = empty_world();
            world.player.pos = Vec2::new(100.0, 60.0);
            world.player.equip(WeaponType::Railgun);
            world.player.charge = 1.0;
            for y in [42.0, 78.0] {
                add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(260.0, y));
            }
            for enemy in &mut world.enemies {
                enemy.health = 10_000.0;
            }
            world.release_charge();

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
                world.loadout.grant(Upgrade::Rebound);
            }
            world.player.pos = Vec2::new(100.0, 190.0);
            world.shoot();
            fly(&mut world, 10);
            assert_eq!(!world.bullets.is_empty(), survives);
        }
    }

    #[test]
    fn shots_never_start_inside_a_wall() {
        let mut world: World = empty_world();
        for step in 0..64 {
            world.player.facing = TAU * step as f32 / 64.0;
            world.player.pos = Vec2::new(179.0, 190.0);
            assert!(!world.arena.solid_at(world.muzzle()), "facing {}", world.player.facing);
        }
    }

    #[test]
    fn the_fastest_bullet_never_skips_the_smallest_enemy() {
        for offset in 0..20 {
            let mut world: World = empty_world();
            world.player.pos = Vec2::new(100.0, 60.0);
            world.player.equip(WeaponType::Railgun);
            add_enemy(&mut world, EnemyKind::Spore, Vec2::new(400.0 + offset as f32 * 3.0, 60.0));
            world.shoot();
            for _ in 0..20 {
                world.step_combat(1.0 / 30.0, false);
                world.resolve_deaths();
            }
            assert!(world.enemies.is_empty(), "missed at offset {offset}");
        }
    }

    #[test]
    fn every_weapon_kills_with_plain_and_charged_shots() {
        for weapon in WeaponType::ALL {
            for charged in [false, true] {
                let mut world: World = empty_world();
                world.player.pos = Vec2::new(100.0, 60.0);
                add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(220.0, 60.0));

                for _ in 0..40 {
                    world.player.equip(weapon);
                    if charged {
                        world.player.charge = 1.0;
                        world.release_charge();
                    } else {
                        world.shoot();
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
            world.player.pos = Vec2::new(100.0, 190.0);
            world.player.equip(weapon);
            world.player.charge = 1.0;
            add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(420.0, 190.0));
            world.release_charge();
            fly(&mut world, 60);
            assert_eq!(world.enemies.is_empty(), through, "{weapon:?}");
        }
    }

    #[test]
    fn a_singularity_drags_enemies_in() {
        let mut world: World = empty_world();
        world.player.pos = Vec2::new(100.0, 60.0);
        world.player.equip(WeaponType::Plasma);
        world.player.charge = 1.0;
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(300.0, 60.0));
        world.release_charge();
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
        world.player.pos = Vec2::new(100.0, 60.0);
        world.player.charge = 1.0;
        world.release_charge();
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
        world.player.pos = Vec2::new(100.0, 60.0);
        world.player.equip(WeaponType::Flare);
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(180.0, 60.0));
        world.shoot();
        fly(&mut world, 20);
        assert!(world.enemies[0].burn > 0.0);
    }

    fn after_one_shot(weapon: WeaponType, fusion: Option<Upgrade>, kinds: &[(EnemyKind, Vec2)]) -> World {
        let mut world: World = empty_world();
        world.player.pos = Vec2::new(100.0, 60.0);
        world.player.equip(weapon);
        if let Some(fusion) = fusion {
            world.loadout.grant(fusion);
        }
        for &(kind, pos) in kinds {
            add_enemy(&mut world, kind, pos);
        }
        world.shoot();
        world
    }

    #[test]
    fn ammo_runs_out_and_the_pulse_never_does() {
        let mut world: World = empty_world();
        world.player.equip(WeaponType::Railgun);
        for _ in 0..WeaponType::Railgun.stats().ammo as u32 {
            assert_eq!(world.player.weapon(), WeaponType::Railgun);
            world.shoot();
        }
        assert_eq!(world.player.weapon(), WeaponType::Pulse);
        assert_eq!(world.player.special, None);

        for _ in 0..1000 {
            world.shoot();
        }
        assert_eq!(world.player.weapon(), WeaponType::Pulse);
    }

    #[test]
    fn a_hypercycle_fires_faster_on_the_same_ammo() {
        let mut world: World = empty_world();
        world.player.equip(WeaponType::Missiles);
        world.shoot();
        let (plain_rest, plain_ammo): (f32, f32) = (world.player.shoot_cooldown, world.player.ammo);

        world.loadout.grant(Upgrade::Hypercycle);
        world.player.equip(WeaponType::Missiles);
        world.shoot();
        let full: f32 = WeaponType::Missiles.stats().ammo;
        let per_second = |rest: f32, ammo: f32| -> f32 { (full - ammo) / rest };
        assert!(world.player.shoot_cooldown < plain_rest);
        assert!(
            (per_second(world.player.shoot_cooldown, world.player.ammo) - per_second(plain_rest, plain_ammo)).abs()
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
        let before: f32 = reclaim.player.ammo;
        fly(&mut reclaim, 30);
        assert!(reclaim.player.ammo > before);
        assert!(reclaim.player.ammo <= WeaponType::Railgun.stats().ammo);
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

    #[test]
    fn circumstances_raise_damage() {
        let mut world: World = empty_world();
        for upgrade in [Upgrade::Meltdown, Upgrade::Overdrive, Upgrade::Ambush] {
            world.loadout.grant(upgrade);
        }
        assert_eq!(world.damage_multiplier(), 1.0);

        world.player.health = 10.0;
        assert_eq!(world.damage_multiplier(), 1.6);
        world.player.charge = 1.0;
        assert!((world.damage_multiplier() - 1.6 * 1.4).abs() < 0.001);
        world.player.ambush = 1.0;
        assert!((world.damage_multiplier() - 1.6 * 1.4 * 1.25).abs() < 0.001);
    }

    #[test]
    fn a_twin_cell_fires_a_full_charge_twice() {
        let mut world: World = empty_world();
        world.loadout.grant(Upgrade::TwinCell);
        world.fill_charge();
        world.release_charge();
        assert_eq!(world.player.charge, 1.0);
        world.release_charge();
        assert_eq!(world.player.charge, 0.0);
    }
}
