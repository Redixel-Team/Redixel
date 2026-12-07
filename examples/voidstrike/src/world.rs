use std::f32::consts::TAU;

use redixel::prelude::Vec2;

use crate::{
    arena::{Arena, FlowField, Slide, center},
    common::{
        AMBUSH_TIME, ASTEROID_DAMAGE, ASTEROID_INTERVAL, ASTEROID_WARNING, BLAST_RADIUS, BOOST_DELAY, BOOST_KICK,
        BOOST_MINIMUM, BOOST_SPEED, BOOST_START, BURN_DAMAGE, BURSTER_ENEMY_DAMAGE, BURSTER_PLAYER_DAMAGE,
        CHARGE_MINIMUM, COMBO_KILLS_PER_STEP, COMBO_MAX, COMBO_WINDOW, DECOY_DAMAGE, DECOY_FUSE, DODGE_MINIMUM,
        DODGE_TIME, ENEMY_DAMAGE_PER_WAVE, FINAL_WAVE, GUARD_RADIUS, GUARD_SPEED, HEAL_AMOUNT, HEAL_DROP_CHANCE,
        HEAL_PICKUP_LIFE, HURT_INVULNERABILITY, MENDER_HEAL, MENDER_RANGE, NOVA_DAMAGE, PHASE_SHIFT_TIME, PICKUP_SIZE,
        PLAYER_SIZE, RAM_DAMAGE, Rgb, Rng, SPAWN_INTERVAL, SPAWN_MAX_DISTANCE, SPAWN_MIN_DISTANCE, SPAWN_WARNING,
        WARP_DISTANCE, WARP_TIME, WAVE_CLEAR_DELAY, WEAPON_PICKUP_INTERVAL, WEAPON_PICKUP_LIFE, from_angle,
        squares_overlap,
    },
    effects::{Effects, ParticleProps},
    enemy::{ELITE_SCORE, Enemy, EnemyKind, EnemyStats, Intent, Mode, WaveEvent, plan_wave},
    ship::Ship,
    upgrade::{Loadout, Upgrade},
    weapon::{Bullet, WeaponType},
};

const HEAL_COLOR: Rgb = (110, 255, 140);
const EXHAUST_COLOR: Rgb = (255, 150, 60);

/// How hard enemies explode as they burn to death.
const CHAIN_DAMAGE: f32 = 45.0;

/// How often trails leave something behind, in seconds.
const TRAIL_INTERVAL: f32 = 0.04;

/// Points earned by clearing a wave, and by one with a boss.
const WAVE_POINTS: u32 = 1;
const BOSS_POINTS: u32 = 3;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    Portal,
    Pickup,
    Heal,
}

/// - `special`, `ammo`: the weapon carried besides the pulse laser, and what is left
///   in it; `special_drawn` is whether it is the one in hand.
/// - `energy`: how much of the ship's ability is left, from 0 to 1, and
///   `energy_delay` how long until it starts coming back.
/// - `boosting`: whether the ability is in use, for the ships that hold it.
/// - `ambush`: how long a phantom hits harder for, having warped.
/// - `charge`: how charged the shot is, from 0 to 1. Once full it keeps until
///   fired; `spare_charge` is whether it then keeps once more.
/// - `charge_spent`: whether holding the trigger is of no more use, the press
///   having already fired or filled the charge.
/// - `aegis`: whether the next hit is blocked.
/// - `failsafe`: whether the next fatal hit is survived.
pub struct Player {
    pub pos:            Vec2,
    pub vel:            Vec2,
    pub health:         f32,
    pub facing:         f32,
    pub special:        Option<WeaponType>,
    pub special_drawn:  bool,
    pub ammo:           f32,
    pub energy:         f32,
    pub energy_delay:   f32,
    pub boosting:       bool,
    pub ability_held:   bool,
    pub invulnerable:   f32,
    pub ambush:         f32,
    pub charge:         f32,
    pub spare_charge:   bool,
    pub charge_held:    bool,
    pub charge_spent:   bool,
    pub shoot_cooldown: f32,
    pub drone_cooldown: f32,
    pub aegis:          bool,
    pub aegis_timer:    f32,
    pub failsafe:       bool,
}

impl Player {
    fn new(ship: Ship) -> Self {
        Self {
            pos:            center(),
            vel:            Vec2::ZERO,
            health:         ship.stats().health,
            facing:         0.0,
            special:        None,
            special_drawn:  false,
            ammo:           0.0,
            energy:         1.0,
            energy_delay:   0.0,
            boosting:       false,
            ability_held:   false,
            invulnerable:   0.0,
            ambush:         0.0,
            charge:         0.0,
            spare_charge:   false,
            charge_held:    false,
            charge_spent:   false,
            shoot_cooldown: 0.0,
            drone_cooldown: 0.0,
            aegis:          false,
            aegis_timer:    0.0,
            failsafe:       true,
        }
    }

    /// Whether the trigger is being held to charge a shot.
    pub fn charging(&self) -> bool {
        self.charge_held && !self.charge_spent
    }

    /// The weapon in hand.
    pub fn weapon(&self) -> WeaponType {
        self.special
            .filter(|_: &WeaponType| self.special_drawn)
            .unwrap_or(WeaponType::Pulse)
    }

    /// Draws a full `weapon`, in place of any other but the pulse laser.
    pub fn equip(&mut self, weapon: WeaponType) {
        self.special_drawn = weapon != WeaponType::Pulse;
        if self.special_drawn {
            self.special = Some(weapon);
            self.ammo = weapon.stats().ammo;
        }
    }

    /// Uses up ammo of the weapon in hand, dropping it once empty.
    pub fn spend_ammo(&mut self, amount: f32) {
        if self.weapon() == WeaponType::Pulse {
            return;
        }

        self.ammo -= amount;
        if self.ammo <= 0.001 {
            self.special = None;
            self.special_drawn = false;
        }
    }

    /// Gets ammo back, up to what the weapon holds.
    pub fn reload(&mut self, amount: f32) {
        if let Some(weapon) = self.special {
            self.ammo = (self.ammo + amount).min(weapon.stats().ammo);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

pub struct Pickup {
    pub pos:  Vec2,
    pub kind: PickupKind,
    pub life: f32,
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

/// What a phantom leaves where it warped from, about to explode.
pub struct Decoy {
    pub pos:    Vec2,
    pub facing: f32,
    pub timer:  f32,
}

pub struct Blast {
    pub pos:           Vec2,
    pub radius:        f32,
    pub enemy_damage:  f32,
    pub player_damage: f32,
    pub color:         Rgb,
}

/// One run: the whole simulation, with no knowledge of windows, input devices
/// or audio. The game feeds it a [`PlayerInput`] and reads back state and cues.
///
/// `hurt` fades from 1 to 0 after the player is hit, for the screen to react to.
pub struct World {
    pub arena:         Arena,
    pub player:        Player,
    pub enemies:       Vec<Enemy>,
    pub bullets:       Vec<Bullet>,
    pub pickups:       Vec<Pickup>,
    pub portals:       Vec<Portal>,
    pub asteroids:     Vec<Asteroid>,
    pub blasts:        Vec<Blast>,
    pub decoys:        Vec<Decoy>,
    pub fx:            Effects,
    pub loadout:       Loadout,
    pub cues:          Vec<Cue>,
    pub rng:           Rng,
    pub event:         WaveEvent,
    pub wave:          u32,
    pub score:         u32,
    pub time:          f32,
    pub wave_time:     f32,
    pub hurt:          f32,
    pub demo:          bool,
    pub(crate) flow:   FlowField,
    queue:             Vec<EnemyKind>,
    combo:             u32,
    combo_timer:       f32,
    pub(crate) freeze: f32,
    spawn_timer:       f32,
    asteroid_timer:    f32,
    clear_timer:       f32,
    weapon_timer:      f32,
    trail_timer:       f32,
    next_id:           u32,
}

impl World {
    /// Sets up a run in `ship` at wave `wave`, determined entirely by `seed` and
    /// the inputs.
    pub fn new(seed: u64, ship: Ship, wave: u32) -> Self {
        let arena: Arena = Arena::open();
        let flow: FlowField = FlowField::new(&arena, center());

        let mut world: Self = Self {
            arena,
            player: Player::new(ship),
            enemies: Vec::new(),
            bullets: Vec::new(),
            pickups: Vec::new(),
            portals: Vec::new(),
            asteroids: Vec::new(),
            blasts: Vec::new(),
            decoys: Vec::new(),
            fx: Effects::new(),
            loadout: Loadout::new(ship),
            cues: Vec::new(),
            rng: Rng::new(seed),
            event: WaveEvent::None,
            wave: 0,
            score: 0,
            time: 0.0,
            wave_time: 0.0,
            hurt: 0.0,
            demo: false,
            flow,
            queue: Vec::new(),
            combo: 0,
            combo_timer: 0.0,
            freeze: 0.0,
            spawn_timer: 0.0,
            asteroid_timer: 0.0,
            clear_timer: 0.0,
            weapon_timer: WEAPON_PICKUP_INTERVAL / 2.0,
            trail_timer: 0.0,
            next_id: 0,
        };

        world.start_wave(wave);
        world
    }

    /// Jumps to a new map and begins wave `wave` there. What was left lying
    /// around comes along: health as if collected, and weapons to the ship's side.
    pub fn start_wave(&mut self, wave: u32) {
        let heals: usize = self
            .pickups
            .iter()
            .filter(|p: &&Pickup| p.kind == PickupKind::Heal)
            .count();
        self.heal(heals as f32 * HEAL_AMOUNT);

        self.wave = wave;
        self.wave_time = 0.0;
        self.clear_timer = 0.0;
        self.spawn_timer = SPAWN_INTERVAL * 2.0;
        self.asteroid_timer = ASTEROID_INTERVAL * 3.0;
        self.bullets.clear();
        self.asteroids.clear();
        self.decoys.clear();
        self.blasts.clear();

        let (event, mut roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(wave, &mut self.rng);
        roster.reverse();
        self.event = event;
        self.queue = roster;

        self.arena = Arena::random(&mut self.rng);
        self.player.pos = center();
        self.player.vel = Vec2::ZERO;
        self.player.failsafe = true;
        self.flow = FlowField::new(&self.arena, self.player.pos);
        self.fx.spawn_ring(self.player.pos, 260.0, self.ship_color());

        self.pickups.retain(|p: &Pickup| p.kind != PickupKind::Heal);
        let count: f32 = self.pickups.len() as f32;
        for (i, pickup) in self.pickups.iter_mut().enumerate() {
            pickup.pos = center() + from_angle(TAU * i as f32 / count - TAU / 4.0) * 120.0;
            pickup.life = WEAPON_PICKUP_LIFE;
        }
    }

    /// The color of everything the ship itself gives off.
    pub fn ship_color(&self) -> Rgb {
        self.loadout.ship.stats().color
    }

    /// Whether the wave just cleared is the one that wins the game.
    pub fn victorious(&self) -> bool {
        self.wave == FINAL_WAVE && self.wave_cleared()
    }

    /// Rewards the wave just cleared.
    pub fn finish_wave(&mut self) {
        self.loadout.points += self.reward();
        self.heal(self.loadout.repair());
    }

    /// Spends a point on `upgrade`, and reports whether that was possible.
    pub fn take_upgrade(&mut self, upgrade: Upgrade) -> bool {
        let before: f32 = self.loadout.max_health();
        let taken: bool = self.loadout.take(upgrade);
        self.heal(self.loadout.max_health() - before);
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

    /// How many upgrade points the wave is worth.
    pub fn reward(&self) -> u32 {
        if self.event == WaveEvent::Boss {
            BOSS_POINTS
        } else {
            WAVE_POINTS
        }
    }

    pub fn player_dead(&self) -> bool {
        self.player.health <= 0.0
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

    /// Inputs that play the game passably by themselves: circle around, shooting
    /// the nearest enemy, charging and boosting now and then.
    pub fn autopilot(&self) -> PlayerInput {
        let nearest: Option<&Enemy> = self.enemies.iter().min_by(|a: &&Enemy, b: &&Enemy| {
            let distance = |e: &Enemy| -> f32 { (e.pos - self.player.pos).length_sq() };
            distance(a).total_cmp(&distance(b))
        });

        PlayerInput {
            direction: from_angle(self.time * 1.5),
            aim:       nearest.map(|e: &Enemy| e.pos),
            shoot:     nearest.is_some(),
            charge:    (self.time * 0.3).fract() < 0.25 && (self.player.charge < 1.0 || nearest.is_some()),
            ability:   (self.time * 0.4).fract() < 0.2,
            swap:      self.player.special.is_some() && !self.player.special_drawn,
        }
    }

    /// Lets the visual effects play out without advancing the run.
    pub fn settle(&mut self, dt: f32) {
        self.fx.update(dt);
        self.hurt = (self.hurt - dt * 2.5).max(0.0);
    }

    /// Advances the run by `dt` seconds.
    pub fn step(&mut self, dt: f32, input: &PlayerInput) {
        self.settle(dt);
        if input.swap {
            self.swap_weapon();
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
        self.step_pickups(dt);
        self.step_player(dt, input, trail_due);
        self.step_enemies(dt, trail_due);
        self.separate_enemies();
        self.step_combat(dt, trail_due);
        self.resolve_deaths();

        let done: bool = self.queue.is_empty() && self.portals.is_empty() && self.enemies.is_empty();
        if done && !self.wave_clearing() {
            self.bullets.retain(|b: &Bullet| b.friendly);
            self.asteroids.clear();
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

    fn heal(&mut self, amount: f32) {
        if !self.player_dead() {
            self.player.health = (self.player.health + amount).min(self.loadout.max_health());
        }
    }

    /// Damages the player, harder each wave, unless invulnerable, shielded or
    /// done with the wave. Reports whether it landed.
    pub(crate) fn hurt_player(&mut self, damage: f32) -> bool {
        let safe: bool = self.player.invulnerable > 0.0 || self.demo || self.wave_clearing();
        if damage <= 0.0 || safe || self.player_dead() {
            return false;
        }

        self.player.invulnerable = HURT_INVULNERABILITY;
        if self.player.aegis {
            self.player.aegis = false;
            self.player.aegis_timer = self.loadout.aegis_time().unwrap_or_default();
            self.fx.spawn_ring(self.player.pos, 70.0, self.ship_color());
            self.burst(self.player.pos, (255, 255, 255), 20, 240.0, 0.4, 6.0);
            self.cue(Cue::Blocked);
            return false;
        }

        let growth: f32 = 1.0 + ENEMY_DAMAGE_PER_WAVE * self.wave.saturating_sub(1) as f32;
        self.player.health -= damage * growth;
        if self.player_dead() && self.player.failsafe && self.loadout.has(Upgrade::Failsafe) {
            self.player.failsafe = false;
            self.player.health = self.loadout.max_health() * 0.3;
            self.player.invulnerable = 1.5;
            self.fx.spawn_ring(self.player.pos, 300.0, (255, 230, 140));
            self.fx
                .spawn_popup(self.player.pos - Vec2::Y * 50.0, "FAILSAFE!".into(), (255, 230, 140));
        }
        self.hurt = 1.0;
        self.freeze = self.freeze.max(0.08);
        self.fx.add_shake(12.0);
        self.burst(self.player.pos, self.ship_color(), 16, 280.0, 0.5, 6.0);
        self.cue(Cue::Hurt);

        if self.player_dead() {
            self.fx.add_shake(25.0);
            self.fx.spawn_ring(self.player.pos, 220.0, self.ship_color());
            self.burst(self.player.pos, self.ship_color(), 80, 500.0, 1.2, 10.0);
            self.burst(self.player.pos, EXHAUST_COLOR, 50, 350.0, 1.4, 10.0);
            self.cue(Cue::Explosion);
        }

        true
    }

    /// A random open cell, neither on top of the player nor far from the action.
    fn free_spot(&mut self) -> Vec2 {
        let player_pos: Vec2 = self.player.pos;
        let spots: Vec<Vec2> = self
            .arena
            .cells(false)
            .filter(|cell: &Vec2| (SPAWN_MIN_DISTANCE..SPAWN_MAX_DISTANCE).contains(&(*cell - player_pos).length()))
            .collect();
        spots[self.rng.index(spots.len())]
    }

    fn step_spawns(&mut self, dt: f32, trail_due: bool) {
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0
            && self.enemies.len() + self.portals.len() < self.event.max_alive()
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

        for portal in &mut self.portals {
            portal.timer -= dt;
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

    fn open_portal(&mut self, kind: EnemyKind) {
        let pos: Vec2 = self.free_spot();
        self.portals.push(Portal {
            pos,
            kind,
            timer: SPAWN_WARNING,
        });
    }

    fn spawn(&mut self, kind: EnemyKind, pos: Vec2) {
        let mut enemy: Enemy = Enemy::new(self.next_id, kind, pos, self.wave, &mut self.rng);
        if self.event == WaveEvent::Elite {
            enemy.promote();
        }

        self.next_id += 1;
        self.enemies.push(enemy);
    }

    fn step_asteroids(&mut self, dt: f32, trail_due: bool) {
        self.asteroid_timer -= dt;
        let fighting: bool = !self.wave_clearing();
        if self.event == WaveEvent::Asteroids && fighting && self.asteroid_timer <= 0.0 {
            self.asteroid_timer = ASTEROID_INTERVAL;
            let away: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 380.0;
            self.asteroids.push(Asteroid {
                pos:   self.player.pos + away,
                timer: ASTEROID_WARNING,
            });
        }

        for asteroid in &mut self.asteroids {
            asteroid.timer -= dt;
            if trail_due {
                let scatter: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed());
                let start: Vec2 = asteroid.in_flight() + Asteroid::TRAIL * 30.0 + scatter * 12.0;
                let drift: Vec2 = Asteroid::TRAIL * 90.0 + scatter * 70.0;
                self.fx.spawn_spark(start, drift, EXHAUST_COLOR, 0.7, 7.0);
            }
        }
        while let Some(index) = self.asteroids.iter().position(|m: &Asteroid| m.timer <= 0.0) {
            let asteroid: Asteroid = self.asteroids.swap_remove(index);
            self.burst(asteroid.pos, (190, 130, 90), 24, 260.0, 0.8, 9.0);
            self.blasts.push(Blast {
                pos:           asteroid.pos,
                radius:        BLAST_RADIUS * 0.8,
                enemy_damage:  BURSTER_ENEMY_DAMAGE,
                player_damage: ASTEROID_DAMAGE,
                color:         EXHAUST_COLOR,
            });
        }
    }

    /// The next weapon to appear. Those the player has invested in come up more.
    fn pick_weapon(&mut self) -> WeaponType {
        let mut pool: Vec<WeaponType> = Vec::new();
        for weapon in WeaponType::PICKUPS {
            let odds: usize = if self.loadout.invested_in(weapon) { 3 } else { 1 };
            pool.extend(std::iter::repeat_n(weapon, odds));
        }
        pool[self.rng.index(pool.len())]
    }

    fn step_pickups(&mut self, dt: f32) {
        self.weapon_timer -= dt;
        if self.weapon_timer <= 0.0 {
            self.weapon_timer = WEAPON_PICKUP_INTERVAL;
            let weapon: WeaponType = self.pick_weapon();
            let pos: Vec2 = self.free_spot();
            self.burst(pos, weapon.color(), 20, 150.0, 0.5, 4.0);
            self.pickups.push(Pickup {
                pos,
                kind: PickupKind::Weapon(weapon),
                life: WEAPON_PICKUP_LIFE,
            });
        }

        let player_pos: Vec2 = self.player.pos;
        let reach: f32 = self.loadout.tractor_range();
        for pickup in &mut self.pickups {
            pickup.life -= dt;
            let gap: Vec2 = player_pos - pickup.pos;
            if gap.length() < reach {
                pickup.pos += gap.normalise() * (360.0 * dt).min(gap.length());
            }
        }
        self.pickups.retain(|p: &Pickup| p.life > 0.0);

        let touching = |p: &Pickup| -> bool { squares_overlap(p.pos, PICKUP_SIZE, player_pos, PLAYER_SIZE) };
        while let Some(index) = self.pickups.iter().position(touching) {
            let pickup: Pickup = self.pickups.swap_remove(index);
            self.collect(&pickup);
        }
    }

    fn collect(&mut self, pickup: &Pickup) {
        let color: Rgb = pickup.kind.color();
        match pickup.kind {
            PickupKind::Heal => {
                self.heal(HEAL_AMOUNT);
                self.fx.spawn_popup(pickup.pos, format!("+{HEAL_AMOUNT}"), color);
                self.cue(Cue::Heal);
            }
            PickupKind::Weapon(weapon) => {
                self.player.equip(weapon);
                self.player.shoot_cooldown = 0.0;
                self.fx.spawn_popup(pickup.pos, weapon.name().into(), color);
                self.cue(Cue::Pickup);
            }
        }

        self.burst(pickup.pos, color, 30, 350.0, 0.6, 8.0);
        self.fx.spawn_ring(pickup.pos, 60.0, color);
    }

    /// Switches between the pulse laser and the weapon carried besides it.
    fn swap_weapon(&mut self) {
        if self.player.special.is_some() {
            self.player.special_drawn = !self.player.special_drawn;
            self.cue(Cue::Swap);
        }
    }

    fn step_player(&mut self, dt: f32, input: &PlayerInput, trail_due: bool) {
        let player: &mut Player = &mut self.player;
        player.shoot_cooldown -= dt;
        player.invulnerable = (player.invulnerable - dt).max(0.0);
        player.ambush = (player.ambush - dt).max(0.0);

        if let Some(aim) = input.aim
            && (aim - player.pos).length_sq() > 1.0
        {
            player.facing = (aim.y - player.pos.y).atan2(aim.x - player.pos.x);
        }

        let dir: Vec2 = input.direction.normalise();
        self.step_ability(dt, dir, input.ability);
        self.step_charge(dt, input.charge, trail_due);
        self.step_aegis(dt);
        self.step_drones(dt);

        let faster: f32 = match self.loadout.ship {
            _ if !self.player.boosting => 1.0,
            Ship::Bulwark => GUARD_SPEED,
            _ => BOOST_SPEED,
        };
        let speed: f32 = self.loadout.ship.stats().speed * faster;
        self.player.vel = self.player.vel.lerp(dir * speed, (dt * 15.0).min(1.0));
        if input.shoot && self.player.shoot_cooldown <= 0.0 && !self.player.charging() {
            self.shoot();
        }

        let player: &mut Player = &mut self.player;
        let slide: Slide = self.arena.slide(player.pos, PLAYER_SIZE, player.vel * dt);
        player.pos = slide.pos;
        if slide.hit_x {
            player.vel.x *= -0.3;
        }
        if slide.hit_y {
            player.vel.y *= -0.3;
        }

        if trail_due && dir != Vec2::ZERO {
            self.exhaust(dir);
        }
        if self.flow.is_stale(self.player.pos) {
            self.flow = FlowField::new(&self.arena, self.player.pos);
        }
    }

    /// Leaves engine flames behind the ship, and after-images while boosting.
    fn exhaust(&mut self, dir: Vec2) {
        let player: &Player = &self.player;
        let jitter: Vec2 = Vec2::new(self.rng.signed(), self.rng.signed()) * 50.0;
        let (color, speed): (Rgb, f32) = if player.boosting {
            (self.loadout.ship.stats().color, 320.0)
        } else {
            (EXHAUST_COLOR, 160.0)
        };
        self.fx
            .spawn_spark(player.pos - dir * 18.0, -dir * speed + jitter, color, 0.3, 7.0);

        if player.boosting {
            self.fx.spawn_afterimage(player.pos, player.facing);
        }
    }

    /// Runs whatever the space bar does on this ship. They all draw on the same
    /// energy, which comes back a moment after.
    fn step_ability(&mut self, dt: f32, dir: Vec2, held: bool) {
        let pressed: bool = held && !self.player.ability_held;
        self.player.ability_held = held;

        match self.loadout.ship {
            Ship::Vanguard => self.hold_ability(dt, held && dir != Vec2::ZERO, dir),
            Ship::Bulwark => {
                self.hold_ability(dt, held, dir);
                if self.player.boosting {
                    self.guard(dt);
                }
            }
            Ship::Phantom => {
                if pressed && self.player.energy >= self.loadout.warp_cost() {
                    self.warp(dir);
                }
            }
        }

        self.player.energy_delay -= dt;
        if self.player.energy_delay <= 0.0 {
            self.player.energy = (self.player.energy + self.loadout.energy_regen() * dt).min(1.0);
        }
    }

    /// Spends energy for as long as an ability is held down.
    fn hold_ability(&mut self, dt: f32, wanted: bool, dir: Vec2) {
        if wanted && !self.player.boosting && self.player.energy >= BOOST_MINIMUM {
            self.player.boosting = true;
            if self.loadout.ship == Ship::Vanguard {
                self.start_boost(dir);
            } else {
                self.fx
                    .spawn_ring(self.player.pos, GUARD_RADIUS * 1.5, self.ship_color());
                self.cue(Cue::Guard);
            }
        }

        let player: &mut Player = &mut self.player;
        player.boosting &= wanted && player.energy > 0.0;
        if player.boosting {
            player.energy = (player.energy - self.loadout.energy_drain() * dt).max(0.0);
            player.energy_delay = BOOST_DELAY;
        }
    }

    fn start_boost(&mut self, dir: Vec2) {
        let player: &mut Player = &mut self.player;
        let dodges: bool = player.energy >= DODGE_MINIMUM;
        if dodges {
            player.invulnerable = player.invulnerable.max(DODGE_TIME);
        }
        player.energy -= BOOST_START;
        player.vel += dir * BOOST_KICK;

        let color: Rgb = self.ship_color();
        self.fx.add_shake(4.0);
        self.burst(self.player.pos, color, 15, 250.0, 0.4, 6.0);
        self.cue(Cue::Boost);

        let nova: u32 = self.loadout.rank(Upgrade::Nova);
        if nova > 0 && dodges {
            self.blasts.push(Blast {
                pos: self.player.pos,
                radius: BLAST_RADIUS,
                enemy_damage: NOVA_DAMAGE * nova as f32,
                player_damage: 0.0,
                color,
            });
        }
    }

    /// Rams whatever the shield touches and takes bullets out of the air,
    /// sending them back where they came from if it can.
    fn guard(&mut self, dt: f32) {
        let pos: Vec2 = self.player.pos;
        let damage: f32 = RAM_DAMAGE * self.loadout.ram_multiplier() * self.loadout.damage_multiplier() * dt;
        for enemy in &mut self.enemies {
            let gap: Vec2 = enemy.pos - pos;
            if gap.length() < GUARD_RADIUS + enemy.kind.stats().size / 2.0 {
                enemy.health -= damage;
                enemy.flash = 0.05;
                if !enemy.kind.is_boss() {
                    enemy.vel += gap.normalise() * (2600.0 * dt);
                }
            }
        }

        let reflects: bool = self.loadout.has(Upgrade::Mirror);
        let color: Rgb = self.ship_color();
        let mut caught: Vec<Vec2> = Vec::new();
        for bullet in self.bullets.iter_mut().filter(|b: &&mut Bullet| !b.friendly) {
            if (bullet.pos - pos).length() > GUARD_RADIUS {
                continue;
            }

            caught.push(bullet.pos);
            if reflects {
                bullet.friendly = true;
                bullet.vel = (bullet.pos - pos).normalise() * bullet.vel.length() * 1.3;
                bullet.damage *= 3.0;
                bullet.tint = Some(color);
            } else {
                bullet.destroyed = true;
            }
        }
        for spot in caught {
            self.burst(spot, color, 6, 160.0, 0.3, 5.0);
            self.cue(Cue::Blocked);
        }
    }

    /// Warps along `dir`, or ahead if there is none, to the farthest spot
    /// that is not inside a rock.
    fn warp(&mut self, dir: Vec2) {
        let from: Vec2 = self.player.pos;
        let dir: Vec2 = if dir == Vec2::ZERO {
            from_angle(self.player.facing)
        } else {
            dir
        };
        let landing: Option<Vec2> = (1..=20)
            .rev()
            .map(|i: i32| from + dir * (WARP_DISTANCE * i as f32 / 20.0))
            .find(|spot: &Vec2| !self.arena.blocked(*spot, PLAYER_SIZE));
        let Some(to) = landing else { return };

        let color: Rgb = self.ship_color();
        let untouchable: f32 = if self.loadout.has(Upgrade::PhaseShift) {
            PHASE_SHIFT_TIME
        } else {
            WARP_TIME
        };
        for i in 0..6 {
            self.fx
                .spawn_afterimage(from.lerp(to, i as f32 / 6.0), self.player.facing);
        }
        for spot in [from, to] {
            self.fx.spawn_ring(spot, 60.0, color);
            self.burst(spot, color, 16, 240.0, 0.4, 6.0);
        }

        let decoy: u32 = self.loadout.rank(Upgrade::Decoy);
        if decoy > 0 {
            self.decoys.push(Decoy {
                pos:    from,
                facing: self.player.facing,
                timer:  DECOY_FUSE,
            });
        }

        let player: &mut Player = &mut self.player;
        player.pos = to;
        player.energy -= self.loadout.warp_cost();
        player.energy_delay = BOOST_DELAY;
        player.invulnerable = player.invulnerable.max(untouchable);
        if self.loadout.has(Upgrade::Ambush) {
            player.ambush = AMBUSH_TIME;
        }
        self.cue(Cue::Warp);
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
                enemy_damage:  DECOY_DAMAGE * self.loadout.rank(Upgrade::Decoy) as f32,
                player_damage: 0.0,
                color:         self.ship_color(),
            });
        }
    }

    /// Holding the trigger charges a shot and letting go fires it, the stronger
    /// the longer it was held. Held until full, the shot keeps instead, and
    /// fires at the next press.
    fn step_charge(&mut self, dt: f32, held: bool, trail_due: bool) {
        let pressed: bool = held && !self.player.charge_held;
        let released: bool = !held && self.player.charge_held;
        self.player.charge_held = held;

        if pressed {
            self.player.charge_spent = self.player.charge >= 1.0;
            if self.player.charge_spent {
                self.release_charge();
            }
        }

        if released && !self.player.charge_spent {
            if self.player.charge >= CHARGE_MINIMUM {
                self.release_charge();
            }
            self.player.charge = 0.0;
        }

        if !self.player.charging() {
            return;
        }
        self.player.charge = (self.player.charge + dt / self.loadout.charge_time()).min(1.0);
        if trail_due {
            let angle: f32 = self.rng.unit() * TAU;
            let color: Rgb = self.player.weapon().color();
            self.fx.spawn_inflow(self.player.pos, 60.0, angle, color);
        }
        if self.player.charge >= 1.0 {
            self.player.charge_spent = true;
            self.fill_charge();
        }
    }

    /// Leaves a full charge in store.
    pub(crate) fn fill_charge(&mut self) {
        let color: Rgb = self.player.weapon().color();
        self.player.charge = 1.0;
        self.player.spare_charge = self.loadout.has(Upgrade::TwinCell);
        self.fx.spawn_ring(self.player.pos, 60.0, color);
        self.fx.spawn_popup(self.player.pos, "READY!".into(), color);
        self.cue(Cue::ChargeReady);
    }

    fn step_aegis(&mut self, dt: f32) {
        if self.player.aegis || self.loadout.aegis_time().is_none() {
            return;
        }

        self.player.aegis_timer -= dt;
        if self.player.aegis_timer <= 0.0 {
            self.player.aegis = true;
            self.fx.spawn_ring(self.player.pos, 50.0, self.ship_color());
        }
    }

    fn step_enemies(&mut self, dt: f32, trail_due: bool) {
        let target: Vec2 = self.player.pos;
        let mut contact: f32 = 0.0;
        let mut summons: Vec<EnemyKind> = Vec::new();
        let mut healers: Vec<Vec2> = Vec::new();
        let mut shot: bool = false;
        let mut sniped: bool = false;
        let guarding: bool = self.loadout.ship == Ship::Bulwark && self.player.boosting;

        for enemy in &mut self.enemies {
            let stats: EnemyStats = enemy.kind.stats();
            let intent: Intent = enemy.step(dt, target, &self.arena, &self.flow);
            summons.extend(intent.summons);
            sniped |= enemy.kind == EnemyKind::Gazer && !intent.shots.is_empty();
            shot |= !intent.shots.is_empty();
            if intent.heals {
                healers.push(enemy.pos);
            }
            for vel in intent.shots {
                self.bullets.push(Bullet::hostile(enemy.pos, vel, stats.shot_damage));
            }

            if enemy.burn > 0.0 {
                enemy.health -= BURN_DAMAGE * dt;
            }
            if trail_due && (enemy.burn > 0.0 || matches!(enemy.mode, Mode::Rush(_))) {
                let drift: Vec2 = Vec2::new(self.rng.signed() * 40.0, -60.0);
                self.fx.spawn_spark(enemy.pos, drift, EXHAUST_COLOR, 0.4, 8.0);
            }

            if enemy.detonated() {
                enemy.health = 0.0;
            }
            if !guarding && squares_overlap(enemy.pos, stats.size, target, PLAYER_SIZE) {
                contact = contact.max(stats.contact);
            }
        }

        for kind in summons {
            self.open_portal(kind);
        }
        for pos in healers {
            self.heal_enemies(pos);
        }
        if sniped {
            self.cue(Cue::Snipe);
        } else if shot {
            self.cue(Cue::EnemyShoot);
        }
        self.hurt_player(contact);
    }

    fn heal_enemies(&mut self, pos: Vec2) {
        self.fx.spawn_ring(pos, MENDER_RANGE, HEAL_COLOR);
        for enemy in &mut self.enemies {
            let near: bool = (enemy.pos - pos).length() < MENDER_RANGE;
            if near && enemy.kind != EnemyKind::Mender && enemy.health > 0.0 && enemy.health < enemy.max_health {
                enemy.health = (enemy.health + MENDER_HEAL).min(enemy.max_health);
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
                self.explode(&blast);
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

    fn explode(&mut self, blast: &Blast) {
        for enemy in &mut self.enemies {
            let reach: f32 = blast.radius + enemy.kind.stats().size / 2.0;
            let gap: Vec2 = enemy.pos - blast.pos;
            if gap.length() < reach {
                enemy.health -= blast.enemy_damage;
                enemy.flash = 0.08;
                if !enemy.kind.is_boss() {
                    enemy.vel += gap.normalise() * 400.0;
                }
            }
        }

        if (self.player.pos - blast.pos).length() < blast.radius {
            self.hurt_player(blast.player_damage);
        }

        self.fx.add_shake(blast.radius * 0.07);
        self.fx.spawn_ring(blast.pos, blast.radius, blast.color);
        self.burst(blast.pos, blast.color, 40, blast.radius * 4.0, 0.5, 12.0);
        self.cue(Cue::Explosion);
    }

    fn on_kill(&mut self, enemy: &Enemy) {
        let stats: EnemyStats = enemy.kind.stats();
        let boss: bool = enemy.kind.is_boss();

        self.burst(enemy.pos, stats.color, if boss { 120 } else { 28 }, 380.0, 0.7, 9.0);
        self.fx.spawn_ring(enemy.pos, stats.size * 1.6, stats.color);
        self.cue(if boss { Cue::BossDeath } else { Cue::Kill });
        if boss {
            self.freeze = self.freeze.max(0.25);
            self.fx.add_shake(25.0);
            self.fx.spawn_ring(enemy.pos, 400.0, stats.color);
        }

        match enemy.kind {
            EnemyKind::Burster => self.blasts.push(Blast {
                pos:           enemy.pos,
                radius:        BLAST_RADIUS,
                enemy_damage:  BURSTER_ENEMY_DAMAGE,
                player_damage: BURSTER_PLAYER_DAMAGE,
                color:         (255, 190, 90),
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
            _ if enemy.burn > 0.0 && self.loadout.has(Upgrade::ChainReaction) => self.blasts.push(Blast {
                pos:           enemy.pos,
                radius:        BLAST_RADIUS * 0.8,
                enemy_damage:  CHAIN_DAMAGE * self.loadout.damage_multiplier(),
                player_damage: 0.0,
                color:         EXHAUST_COLOR,
            }),
            _ => {}
        }

        if enemy.detonated() || self.player_dead() {
            return;
        }

        self.combo += 1;
        self.combo_timer = COMBO_WINDOW;
        let worth: u32 = stats.score * if enemy.elite { ELITE_SCORE } else { 1 } * self.multiplier();
        self.score += worth;
        self.fx.spawn_popup(enemy.pos, format!("{worth}"), (255, 255, 255));
        self.heal(self.loadout.health_per_kill());
        self.siphon();

        if boss || self.rng.unit() < HEAL_DROP_CHANCE {
            let reachable: bool = !self.arena.blocked(enemy.pos, PICKUP_SIZE);
            let pos: Vec2 = if reachable { enemy.pos } else { self.free_spot() };
            self.pickups.push(Pickup {
                pos,
                kind: PickupKind::Heal,
                life: HEAL_PICKUP_LIFE,
            });
        }
    }

    /// Charges the player's shot a little, for a kill.
    fn siphon(&mut self) {
        let gain: f32 = self.loadout.charge_per_kill();
        if gain <= 0.0 || self.player.charge >= 1.0 {
            return;
        }

        self.player.charge += gain;
        if self.player.charge >= 1.0 {
            self.player.charge_spent = true;
            self.fill_charge();
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::common::ARENA_SIZE;

    pub const DT: f32 = 1.0 / 60.0;

    pub fn empty_world() -> World {
        world_with(Ship::Vanguard)
    }

    pub fn world_with(ship: Ship) -> World {
        let mut world: World = World::new(1, ship, 1);
        world.queue.clear();
        world.arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        world.flow = FlowField::new(&world.arena, world.player.pos);
        world
    }

    pub fn add_enemy(world: &mut World, kind: EnemyKind, pos: Vec2) {
        world.spawn(kind, pos);
    }

    fn assert_sane(world: &World) {
        let player: &Player = &world.player;
        assert!(player.pos.x.is_finite() && player.pos.y.is_finite() && player.health.is_finite());
        assert!(
            !world.arena.blocked(player.pos, PLAYER_SIZE),
            "player in a wall at {:?}",
            player.pos
        );
        assert!(player.health <= world.loadout.max_health());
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

    #[test]
    fn a_long_run_in_every_ship_stays_sane_and_always_progresses() {
        for (seed, ship) in Ship::ALL.into_iter().enumerate() {
            let mut world: World = World::new(seed as u64, ship, 1);
            world.demo = true;
            let mut armed: usize = 0;

            for dt in [DT, 1.0 / 30.0, 1.0 / 144.0].into_iter().cycle().take(120_000) {
                world.step(dt, &world.autopilot());
                world.cues.clear();
                assert_sane(&world);
                assert!(world.wave_time < 240.0, "{ship:?} stuck on wave {}", world.wave);

                if world.player.special.is_none() {
                    armed += 1;
                    world
                        .player
                        .equip(WeaponType::PICKUPS[armed % WeaponType::PICKUPS.len()]);
                }
                if world.wave_cleared() {
                    world.finish_wave();
                    for upgrade in Upgrade::ALL.into_iter().rev() {
                        world.take_upgrade(upgrade);
                    }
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
            pos:   world.player.pos,
            timer: 0.5,
        });
        world.bullets.push(Bullet::hostile(world.player.pos, Vec2::ZERO, 50.0));
        world.step(DT, &PlayerInput::default());
        let after: f32 = world.player.health;

        for _ in 0..120 {
            world.step(DT, &PlayerInput::default());
            world.player.invulnerable = 0.0;
            assert!(!world.hurt_player(50.0));
        }
        assert_eq!(world.player.health, after);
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

    #[test]
    fn weapons_left_behind_come_along() {
        let mut world: World = empty_world();
        world.pickups.push(Pickup {
            pos:  Vec2::new(60.0, 60.0),
            kind: PickupKind::Weapon(WeaponType::Ion),
            life: 1.0,
        });
        world.start_wave(2);
        assert_eq!(world.pickups.len(), 1);
        assert!((world.pickups[0].pos - world.player.pos).length() < 200.0);
        assert!(!world.arena.solid_at(world.pickups[0].pos));
    }

    #[test]
    fn the_weapon_in_hand_swaps_and_refills() {
        let mut world: World = empty_world();
        let swap: PlayerInput = PlayerInput {
            swap: true,
            ..PlayerInput::default()
        };
        world.step(DT, &swap);
        assert_eq!(world.player.weapon(), WeaponType::Pulse);

        world.player.equip(WeaponType::Plasma);
        world.player.ammo = 3.0;
        world.step(DT, &swap);
        assert_eq!(world.player.weapon(), WeaponType::Pulse);
        world.step(DT, &swap);
        assert_eq!((world.player.weapon(), world.player.ammo), (WeaponType::Plasma, 3.0));

        world.player.equip(WeaponType::Plasma);
        assert_eq!(world.player.ammo, WeaponType::Plasma.stats().ammo);
    }

    #[test]
    fn weapons_invested_in_turn_up_more() {
        let mut world: World = empty_world();
        world.loadout.grant(Upgrade::Stasis);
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
                world.loadout.grant(Upgrade::Mirror);
            }
            let pos: Vec2 = world.player.pos;
            add_enemy(&mut world, EnemyKind::Behemoth, pos + Vec2::X * 20.0);
            world
                .bullets
                .push(Bullet::hostile(pos + Vec2::Y * 40.0, Vec2::ZERO - Vec2::Y * 100.0, 10.0));
            for _ in 0..10 {
                world.step(DT, &hold);
            }
            assert_eq!(world.player.health, Ship::Bulwark.stats().health);
            assert!(world.enemies[0].health < world.enemies[0].max_health);
            assert!(world.bullets.iter().all(|b: &Bullet| b.friendly));
            assert_eq!(!world.bullets.is_empty(), reflects);
        }
    }

    #[test]
    fn a_phantom_warps_over_rocks_but_never_into_one() {
        for seed in 0..40 {
            let mut world: World = World::new(seed, Ship::Phantom, 1);
            world.demo = true;
            for step in 0..400 {
                let before: Vec2 = world.player.pos;
                let input: PlayerInput = PlayerInput {
                    direction: from_angle(step as f32 * 0.7),
                    ability: step % 2 == 0,
                    ..PlayerInput::default()
                };
                world.player.energy = 1.0;
                world.step(DT, &input);
                assert!(!world.arena.blocked(world.player.pos, PLAYER_SIZE), "seed {seed}");
                assert!((world.player.pos - before).length() < WARP_DISTANCE + 20.0);
            }
        }
    }

    #[test]
    fn a_warp_spends_energy_dodges_and_sets_up_its_upgrades() {
        let mut world: World = world_with(Ship::Phantom);
        for upgrade in [Upgrade::Ambush, Upgrade::Decoy, Upgrade::PhaseShift] {
            world.loadout.grant(upgrade);
        }
        let start: Vec2 = world.player.pos;
        add_enemy(&mut world, EnemyKind::Behemoth, start + Vec2::X * 60.0);
        let jump: PlayerInput = PlayerInput {
            direction: Vec2::ZERO - Vec2::X,
            ability: true,
            ..PlayerInput::default()
        };
        world.step(DT, &jump);
        assert!(world.player.pos.x < start.x - WARP_DISTANCE * 0.9);
        assert!(world.player.energy < 0.7);
        assert!(world.player.invulnerable > 0.9 && world.player.ambush > 1.0);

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
                let pos: Vec2 = world.player.pos;
                add_enemy(&mut world, EnemyKind::Warden, pos);
                let hold: PlayerInput = PlayerInput {
                    direction: Vec2::X,
                    ability: true,
                    ..PlayerInput::default()
                };
                for _ in 0..rate / 2 {
                    world.player.pos = pos;
                    world.enemies[0].pos = pos;
                    world.player.invulnerable = 1.0;
                    world.step(1.0 / rate as f32, &hold);
                }
                (world.player.energy, world.enemies[0].max_health - world.enemies[0].health)
            };

            let (slow, fast): ((f32, f32), (f32, f32)) = (outcome(60), outcome(6000));
            assert!((slow.0 - fast.0).abs() < 0.03, "{ship:?} energy {slow:?} {fast:?}");
            assert!((slow.1 - fast.1).abs() <= slow.1 * 0.1, "{ship:?} damage {slow:?} {fast:?}");
        }
    }

    #[test]
    fn a_failsafe_survives_once_per_wave() {
        let mut world: World = empty_world();
        world.loadout.grant(Upgrade::Failsafe);
        world.hurt_player(9999.0);
        assert!(!world.player_dead());

        world.player.invulnerable = 0.0;
        world.hurt_player(9999.0);
        assert!(world.player_dead());
    }

    #[test]
    fn siphoning_kills_fill_the_charge() {
        let mut world: World = empty_world();
        world.loadout.grant(Upgrade::Siphon);
        for _ in 0..25 {
            add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(60.0, 60.0));
            world.enemies[0].health = 0.0;
            world.resolve_deaths();
        }
        assert_eq!(world.player.charge, 1.0);
    }

    #[test]
    fn there_is_always_somewhere_to_spawn() {
        for seed in 1..=24 {
            let mut world: World = World::new(seed, Ship::Vanguard, 1);
            let cells: Vec<Vec2> = world.arena.cells(false).collect();
            for cell in cells {
                world.player.pos = cell;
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
        assert!(world.player_dead());
        assert_eq!(world.score, 0);
    }

    #[test]
    fn a_wave_clears_only_after_its_last_enemy_and_pays_points() {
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
        assert_eq!(world.loadout.points, WAVE_POINTS);
        assert!(world.take_upgrade(Upgrade::PowerCore));
        assert!(!world.take_upgrade(Upgrade::PowerCore));
    }

    #[test]
    fn invulnerability_absorbs_repeat_hits_and_a_shield_the_first() {
        let mut world: World = empty_world();
        assert!(world.hurt_player(10.0));
        assert!(!world.hurt_player(10.0));
        assert_eq!(world.player.health, world.loadout.max_health() - 10.0);

        world.player.invulnerable = 0.0;
        world.player.aegis = true;
        assert!(!world.hurt_player(10.0));
        assert!(!world.player.aegis);
        assert_eq!(world.player.health, world.loadout.max_health() - 10.0);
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
        assert_eq!(world.player.health, world.loadout.max_health());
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
        assert!(world.player.boosting);

        let mut longest: u32 = 0;
        while world.player.boosting {
            world.step(DT, &boosting);
            longest += 1;
        }
        assert!((45..120).contains(&longest), "lasted {longest} steps");
        assert!(world.player.energy < BOOST_MINIMUM);

        for _ in 0..240 {
            world.step(DT, &PlayerInput::default());
        }
        assert_eq!(world.player.energy, 1.0);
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
            assert_eq!(world.player.charge, 0.0);

            let damage: f32 = world.bullets.first().map_or(0.0, |b: &Bullet| b.damage);
            assert!(damage > last || steps == 5, "{steps} steps did {damage}");
            last = damage;
        }
        assert!(last > 0.0);

        let mut world: World = empty_world();
        world.player.charge = 1.0;
        world.release_charge();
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
        assert_eq!(world.player.charge, 1.0);
        assert!(world.bullets.is_empty());

        world.step(DT, &hold);
        assert_eq!(world.player.charge, 0.0);
        assert!(!world.bullets.is_empty());

        for _ in 0..60 {
            world.step(DT, &hold);
        }
        assert_eq!(world.player.charge, 0.0);
    }

    #[test]
    fn armor_raises_and_heals_health() {
        let mut world: World = empty_world();
        world.player.health = 50.0;
        world.loadout.points = 1;
        assert!(world.take_upgrade(Upgrade::Bulkheads));
        assert_eq!(world.player.health, 70.0);
        assert_eq!(world.loadout.max_health(), 120.0);
    }
}
