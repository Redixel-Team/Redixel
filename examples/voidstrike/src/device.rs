//! What the newer ships' abilities do: the domes, turrets and fields they set up
//! on the map for a while, and a lamprey's pulse.

use redixel::prelude::Vec2;

use crate::{
    combat::spin,
    common::{BOOST_DELAY, PLAYER_SIZE, Rgb, VENOM_LIMIT, VENOM_TIME, from_angle},
    effects::Burn,
    enemy::Enemy,
    relic::Relic,
    ship::Ship,
    upgrade::Upgrade,
    weapon::{Bullet, WeaponType},
    world::{Blast, Cue, Player, World},
};

/// What an ability sets up.
///
/// - `Dome`: no enemy shot gets into it.
/// - `Turret`: fires at whatever is nearest.
/// - `Field`: goes with its ship, and slows down the enemies and the shots in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeviceKind {
    Dome,
    Turret,
    Field,
}

/// Something an ability set up, how far it reaches, how much longer it lasts and
/// for how long it does in all, and whose it is. A turret also has how long until
/// it fires and zaps again, and how many shots it fired.
pub struct Device {
    pub kind:   DeviceKind,
    pub pos:    Vec2,
    pub facing: f32,
    pub reach:  f32,
    pub timer:  f32,
    pub life:   f32,
    pub owner:  usize,
    cooldown:   f32,
    zap:        f32,
    shots:      u32,
}

impl Device {
    /// Brand new, lasting `life` seconds.
    pub fn new(kind: DeviceKind, (pos, facing): (Vec2, f32), (reach, life): (f32, f32), owner: usize) -> Self {
        Self {
            kind,
            pos,
            facing,
            reach,
            timer: life,
            life,
            owner,
            cooldown: 0.0,
            zap: ZAP_EVERY,
            shots: 0,
        }
    }

    pub fn covers(&self, pos: Vec2) -> bool {
        (pos - self.pos).length() < self.reach
    }
}

/// How much of the energy bar each of the newer abilities takes.
const DOME_COST: f32 = 0.6;
const TURRET_COST: f32 = 0.65;
const PULSE_COST: f32 = 0.5;
const FIELD_COST: f32 = 0.6;

/// How far a dome reaches and how long it stands, how quickly one that follows
/// its ship does, how much harder a shot it sends back hits, and how much it
/// burns, and repairs for each rank, in a second.
const DOME_REACH: f32 = 135.0;
const DOME_TIME: f32 = 4.0;
const DOME_PACE: f32 = 190.0;
const DOME_RETURN: f32 = 3.0;
const DOME_HEAT: f32 = 55.0;
const DOME_REPAIR: f32 = 4.0;
const DOME_SHOCK: f32 = 110.0;

/// How far a turret sees and how long it runs, how often and how hard it fires,
/// and how far from its ship one that follows it lets it get.
const TURRET_REACH: f32 = 430.0;
const TURRET_TIME: f32 = 8.0;
const TURRET_COOLDOWN: f32 = 0.28;
const TURRET_DAMAGE: f32 = 10.0;
const TURRET_LEASH: f32 = 90.0;
const TURRET_PACE: f32 = 260.0;
/// Which of a turret's shots are missiles, and how hard those hit and blow up.
const MISSILE_EVERY: u32 = 4;
const MISSILE_DAMAGE: f32 = 24.0;
const MISSILE_BLAST: (f32, f32) = (60.0, 22.0);
/// How often a turret zaps, how far, how many and how hard, how close it repairs
/// its ship and how much in a second, and what it goes out with.
const ZAP_EVERY: f32 = 1.8;
const ZAP_REACH: f32 = 230.0;
const ZAP_TARGETS: usize = 4;
const ZAP_DAMAGE: f32 = 28.0;
const REPAIR_REACH: f32 = 150.0;
const REPAIR_RATE: f32 = 3.0;
const SCUTTLE: (f32, f32) = (130.0, 90.0);

/// How far a pulse reaches, how hard it hits and pulls, how much hull each enemy
/// it catches mends and how much they do at most, how much of a charge each is
/// worth, and how long until it comes back.
const PULSE_REACH: f32 = 230.0;
const PULSE_DAMAGE: f32 = 32.0;
const PULSE_PULL: f32 = 6.5;
const PULSE_MEND: f32 = 2.0;
const PULSE_MOST: f32 = 14.0;
const PULSE_CHARGE: f32 = 0.08;
const PULSE_AGAIN: f32 = 0.6;
/// How long a lamprey stays gorged, and how much venom its pulse leaves.
const GORGED_TIME: f32 = 3.0;
const PULSE_VENOM: f32 = 12.0;

/// How far a field reaches and how long it lasts, how much of their speed shots
/// in it lose, or all but lose, and what it ends with.
const FIELD_REACH: f32 = 235.0;
const FIELD_TIME: f32 = 3.0;
const FIELD_DRAG: f32 = 0.65;
const FIELD_STOP: f32 = 0.93;
const FIELD_BLAST: f32 = 90.0;

/// How long enemies stay slow after leaving what slows them.
const SLOWED: f32 = 0.25;

/// How much longer each kill keeps a turret or a field going.
const SPARED: f32 = 0.6;
const HOUR_SPARED: f32 = 0.3;

impl World {
    /// Uses the ability of a ship whose key was just pressed, if it has the
    /// energy for it.
    pub(crate) fn invoke(&mut self, pilot: usize) {
        let ship: Ship = self.players[pilot].loadout.ship;
        let cost: f32 = match ship {
            Ship::Sentinel => DOME_COST,
            Ship::Engineer => TURRET_COST,
            Ship::Lamprey => PULSE_COST,
            Ship::Chrono => FIELD_COST,
            Ship::Vanguard | Ship::Bulwark | Ship::Phantom => return,
        };
        let player: &mut Player = &mut self.players[pilot];
        if player.energy < cost {
            return;
        }
        player.energy -= cost;
        player.energy_delay = BOOST_DELAY;

        match ship {
            Ship::Lamprey => {
                self.bite(pilot);
                if self.players[pilot].loadout.has(Upgrade::SecondBite) {
                    self.players[pilot].bite = PULSE_AGAIN;
                }
            }
            Ship::Engineer => self.set_up(pilot, DeviceKind::Turret, (TURRET_REACH, TURRET_TIME)),
            Ship::Sentinel => self.set_up(pilot, DeviceKind::Dome, (DOME_REACH, DOME_TIME)),
            _ => {
                self.set_up(pilot, DeviceKind::Field, (FIELD_REACH, FIELD_TIME));
                if self.players[pilot].loadout.has(Upgrade::Rewind) {
                    let lost: f32 = std::mem::take(&mut self.players[pilot].wound.0);
                    self.heal(pilot, lost);
                }
            }
        }
    }

    /// Sets up what an ability does where the ship is, in place of the oldest of
    /// its kind if there are as many as it can have.
    fn set_up(&mut self, pilot: usize, kind: DeviceKind, (reach, life): (f32, f32)) {
        let player: &Player = &self.players[pilot];
        let (lasting, reaching): (f32, f32) = player.loadout.device_scale();
        let twins: bool = player.loadout.has(Upgrade::TwinDomes) || player.loadout.has(Upgrade::TwinTurrets);
        let most: usize = if twins { 2 } else { 1 };
        let size: (f32, f32) = (reach * reaching, life * lasting);
        let place: (Vec2, f32) = (player.pos, player.facing);

        let own = |d: &Device| -> bool { d.owner == pilot && d.kind == kind };
        while self.devices.iter().filter(|d: &&Device| own(d)).count() >= most
            && let Some(oldest) = self.devices.iter().position(own)
        {
            self.devices.remove(oldest);
        }
        self.devices.push(Device::new(kind, place, size, pilot));

        let color: Rgb = self.ship_color(pilot);
        let ring: f32 = if kind == DeviceKind::Turret { 70.0 } else { size.0 };
        self.fx.spawn_ring(place.0, ring, color);
        self.burst(place.0, color, 16, 220.0, 0.4, 5.0);
        self.cue(Cue::Guard);
    }

    /// Pulls in the enemies around a lamprey, hurting them and mending it.
    pub(crate) fn bite(&mut self, pilot: usize) {
        let player: &Player = &self.players[pilot];
        let (pos, color): (Vec2, Rgb) = (player.pos, self.ship_color(pilot));
        let rank = |upgrade: Upgrade| -> f32 { player.loadout.rank(upgrade) as f32 };
        let reach: f32 = PULSE_REACH * (1.0 + 0.15 * rank(Upgrade::WideMaw));
        let damage: f32 = PULSE_DAMAGE * (1.0 + 0.4 * rank(Upgrade::Bloodletting)) * self.damage_multiplier(pilot);
        let each: f32 = PULSE_MEND + rank(Upgrade::Transfusion);
        let (numbs, feasts): (bool, bool) = (player.loadout.has(Upgrade::Numbing), player.loadout.has(Upgrade::Feast));
        let (gorges, sours): (bool, bool) = (player.loadout.has(Upgrade::Gorged), player.loadout.holds(Relic::Brine));
        let swallows: bool = player.loadout.holds(Relic::Riptide);

        let (mut caught, mut dealt): (usize, f32) = (0, 0.0);
        for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.illusion) {
            let gap: Vec2 = pos - enemy.pos;
            if gap.length() > reach + enemy.kind.stats().size / 2.0 {
                continue;
            }
            let before: f32 = enemy.health.max(0.0);
            if !enemy.hurt(damage, pos) {
                continue;
            }
            caught += 1;
            dealt += before - enemy.health.max(0.0);
            enemy.flash = 0.1;
            enemy.slayer = pilot;
            if sours {
                enemy.venom = (enemy.venom + PULSE_VENOM).min(VENOM_LIMIT);
                enemy.venom_time = VENOM_TIME;
            }
            if numbs {
                enemy.freeze();
            }
            if !enemy.kind.is_boss() {
                enemy.vel += gap.normalise() * ((gap.length() - 60.0).max(0.0) * PULSE_PULL);
            }
            self.fx.spawn_wisp(enemy.pos, pos, color);
        }
        self.credit(pilot, None, dealt);
        if swallows {
            let eaten: Vec<Bullet> = self
                .bullets
                .extract_if(.., |b: &mut Bullet| !b.friendly && (b.pos - pos).length() < reach)
                .collect();
            for bullet in eaten {
                self.fx
                    .spawn_spark(bullet.pos, (pos - bullet.pos) * 2.5, bullet.color(), 0.35, 5.0);
            }
        }

        self.heal(pilot, (each * caught as f32).min(PULSE_MOST));
        if caught > 0 && gorges {
            self.players[pilot].gorged = GORGED_TIME;
        }
        if feasts {
            self.top_up(pilot, PULSE_CHARGE * caught as f32);
        }
        for step in 0..48 {
            let angle: f32 = std::f32::consts::TAU * step as f32 / 48.0;
            self.fx.spawn_inflow(pos, reach, angle, color);
        }
        self.fx.spawn_ring(pos, reach, color);
        self.jolt(pilot, 5.0);
        self.cue(Cue::Warp);
    }

    /// Adds to the charge of a ship's shot, filling it if that is enough.
    fn top_up(&mut self, pilot: usize, amount: f32) {
        let player: &mut Player = &mut self.players[pilot];
        if player.charge >= 1.0 || amount <= 0.0 {
            return;
        }
        player.charge += amount;
        player.charge_kept = player.charge;
        if player.charge >= 1.0 {
            self.fill_charge(pilot);
        }
    }

    /// Whether a ship is inside a `kind` of its crew's, and fires faster for it.
    fn inside(&self, pilot: usize, kind: DeviceKind) -> bool {
        let pos: Vec2 = self.players[pilot].pos;
        self.devices.iter().any(|d: &Device| d.kind == kind && d.covers(pos))
    }

    /// How much faster a ship fires for what its ability set up around it.
    pub(crate) fn device_haste(&self, pilot: usize) -> f32 {
        let player: &Player = &self.players[pilot];
        let dug_in: bool = player.loadout.has(Upgrade::Emplacement) && self.inside(pilot, DeviceKind::Dome);
        let borrowed: u32 = player.loadout.rank(Upgrade::BorrowedTime);
        let hurried: bool = borrowed > 0 && self.inside(pilot, DeviceKind::Field);
        (if dug_in { 1.35 } else { 1.0 }) * if hurried { 1.0 + 0.15 * borrowed as f32 } else { 1.0 }
    }

    /// Keeps what a ship's ability set up going a little longer for a kill.
    pub(crate) fn spare_devices(&mut self, pilot: usize) {
        let player: &Player = &self.players[pilot];
        let (parts, hours): (bool, bool) =
            (player.loadout.holds(Relic::SpareParts), player.loadout.holds(Relic::HourHand));
        for device in self.devices.iter_mut().filter(|d: &&mut Device| d.owner == pilot) {
            let more: f32 = match device.kind {
                DeviceKind::Turret if parts => SPARED,
                DeviceKind::Field if hours => HOUR_SPARED,
                _ => 0.0,
            };
            device.timer = (device.timer + more).min(device.life);
        }
    }

    /// Runs everything abilities set up, until it is done.
    pub(crate) fn step_devices(&mut self, dt: f32) {
        let mut devices: Vec<Device> = std::mem::take(&mut self.devices);
        for device in &mut devices {
            device.timer -= dt;
            if self.players[device.owner].absent {
                device.timer = 0.0;
                continue;
            }
            match device.kind {
                DeviceKind::Dome => self.step_dome(device, dt),
                DeviceKind::Turret => self.step_turret(device, dt),
                DeviceKind::Field => self.step_field(device, dt),
            }
            if device.timer <= 0.0 {
                self.take_down(device);
            }
        }
        devices.retain(|d: &Device| d.timer > 0.0);
        self.devices = devices;
    }

    fn step_dome(&mut self, dome: &mut Device, dt: f32) {
        let owner: &Player = &self.players[dome.owner];
        let holds = |relic: Relic| -> bool { owner.loadout.holds(relic) };
        let (returns, burns): (bool, bool) = (holds(Relic::Bramble), holds(Relic::Hearth));
        let slows: bool = owner.loadout.has(Upgrade::TarField);
        let repairs: f32 = owner.loadout.rank(Upgrade::Sanctuary) as f32 * DOME_REPAIR * dt;
        if holds(Relic::Pilgrim) && owner.alive() {
            let gap: Vec2 = owner.pos - dome.pos;
            dome.pos += gap.normalise() * (DOME_PACE * dt).min(gap.length());
        }

        let color: Rgb = self.ship_color(dome.owner);
        let mut stopped: Vec<Vec2> = Vec::new();
        for bullet in self.bullets.iter_mut().filter(|b: &&mut Bullet| !b.friendly) {
            let gap: Vec2 = bullet.pos - dome.pos;
            if gap.length() > dome.reach {
                continue;
            }
            stopped.push(bullet.pos);
            if returns {
                bullet.friendly = true;
                bullet.owner = dome.owner;
                bullet.vel = gap.normalise() * bullet.vel.length();
                bullet.damage *= DOME_RETURN;
                bullet.tint = Some(color);
            } else {
                bullet.destroyed = true;
            }
        }
        for spot in stopped {
            self.burst(spot, color, 4, 140.0, 0.25, 4.0);
            self.cue(Cue::Blocked);
        }

        let heat: f32 = DOME_HEAT * self.might(dome.owner) * dt;
        let mut dealt: f32 = 0.0;
        for enemy in self
            .enemies
            .iter_mut()
            .filter(|e: &&mut Enemy| !e.illusion && dome.covers(e.pos))
        {
            if slows {
                enemy.chill = enemy.chill.max(SLOWED);
            }
            let before: f32 = enemy.health.max(0.0);
            if burns && enemy.hurt(heat, dome.pos) {
                enemy.slayer = dome.owner;
                enemy.burn = enemy.burn.max(0.3);
                dealt += before - enemy.health.max(0.0);
            }
        }
        self.credit(dome.owner, None, dealt);
        for pilot in 0..self.players.len() {
            if repairs > 0.0 && dome.covers(self.players[pilot].pos) {
                self.heal(pilot, repairs);
            }
        }
    }

    fn step_turret(&mut self, turret: &mut Device, dt: f32) {
        let pilot: usize = turret.owner;
        let owner: &Player = &self.players[pilot];
        let (ship, flying): (Vec2, bool) = (owner.pos, owner.alive());
        let rank = |upgrade: Upgrade| -> f32 { owner.loadout.rank(upgrade) as f32 };
        let pace: f32 = TURRET_COOLDOWN / (1.0 + 0.2 * rank(Upgrade::Autoloader));
        let heavy: f32 = 1.0 + 0.3 * rank(Upgrade::HeavyBarrel);
        let (rockets, zaps): (bool, bool) =
            (owner.loadout.has(Upgrade::RocketPod), owner.loadout.has(Upgrade::TeslaCoil));
        let (follows, mends): (bool, bool) =
            (owner.loadout.holds(Relic::Treads), owner.loadout.holds(Relic::RepairArm));

        let leash: Vec2 = ship - turret.pos;
        if follows && flying && leash.length() > TURRET_LEASH {
            let step: Vec2 = leash.normalise() * (TURRET_PACE * dt);
            turret.pos = self.arena.slide(turret.pos, PLAYER_SIZE, step).pos;
        }
        if mends && leash.length() < REPAIR_REACH {
            self.heal(pilot, REPAIR_RATE * dt);
        }
        if zaps {
            turret.zap -= dt;
            if turret.zap <= 0.0 {
                turret.zap = ZAP_EVERY;
                let damage: f32 = ZAP_DAMAGE * self.damage_multiplier(pilot);
                self.zap_around(pilot, turret.pos, (ZAP_REACH, ZAP_TARGETS), damage);
            }
        }

        turret.cooldown -= dt;
        let Some(target) = self.sighted(turret.pos, turret.reach) else {
            return;
        };
        let aim: f32 = (target - turret.pos).y.atan2((target - turret.pos).x);
        turret.facing = spin(turret.facing, aim, dt * 12.0);
        if turret.cooldown > 0.0 {
            return;
        }
        turret.cooldown += pace;
        turret.cooldown = turret.cooldown.max(0.0);
        turret.shots += 1;
        let power: f32 = self.damage_multiplier(pilot) * heavy;
        let dir: Vec2 = from_angle(aim);
        let muzzle: Vec2 = turret.pos + dir * 20.0;
        let shot: Bullet = if rockets && turret.shots.is_multiple_of(MISSILE_EVERY) {
            Bullet {
                owner: pilot,
                damage: MISSILE_DAMAGE * power,
                blast: MISSILE_BLAST.0,
                blast_damage: MISSILE_BLAST.1 * power,
                ..Bullet::new(WeaponType::Missiles, muzzle, dir)
            }
        } else {
            Bullet {
                owner: pilot,
                damage: TURRET_DAMAGE * power,
                size: 6.0,
                tint: Some(self.ship_color(pilot)),
                ..Bullet::new(WeaponType::Pulse, muzzle, dir)
            }
        };
        self.bullets.push(shot);
    }

    /// Has a field go with its ship and slow down what is in it, shots by taking
    /// back most of the way they are about to go.
    fn step_field(&mut self, field: &mut Device, dt: f32) {
        let owner: &Player = &self.players[field.owner];
        if !owner.alive() {
            field.timer = 0.0;
            return;
        }
        field.pos = owner.pos;
        let drag: f32 = if owner.loadout.has(Upgrade::FullStop) {
            FIELD_STOP
        } else {
            FIELD_DRAG
        };
        for bullet in self.bullets.iter_mut().filter(|b: &&mut Bullet| !b.friendly) {
            if field.covers(bullet.pos) {
                bullet.pos -= bullet.vel * (drag * dt);
            }
        }
        for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| field.covers(e.pos)) {
            enemy.chill = enemy.chill.max(SLOWED);
        }
    }

    /// Ends what an ability set up, with whatever its ship learnt to end it in.
    fn take_down(&mut self, device: &Device) {
        let (pilot, color): (usize, Rgb) = (device.owner, self.ship_color(device.owner));
        let owner: &Player = &self.players[pilot];
        let last: Option<(f32, f32)> = match device.kind {
            DeviceKind::Dome => owner
                .loadout
                .has(Upgrade::Aftershock)
                .then_some((device.reach, DOME_SHOCK)),
            DeviceKind::Turret => owner.loadout.has(Upgrade::Scuttle).then_some(SCUTTLE),
            DeviceKind::Field => owner
                .loadout
                .holds(Relic::Pendulum)
                .then_some((device.reach, FIELD_BLAST)),
        };
        if device.kind == DeviceKind::Field && owner.loadout.has(Upgrade::Stopwatch) && owner.alive() {
            self.players[pilot].charge_rest = 0.0;
            self.top_up(pilot, 0.5);
        }
        match last {
            Some((radius, damage)) => self.blasts.push(Blast {
                pos: device.pos,
                radius,
                enemy_damage: damage * self.damage_multiplier(pilot),
                player_damage: 0.0,
                color,
                owner: Some(pilot),
                burn: Burn::Fire,
                weapon: None,
            }),
            None => self.burst(device.pos, color, 12, 160.0, 0.4, 5.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arena::{Arena, center},
        deck::Card,
        enemy::EnemyKind,
        world::{
            PlayerInput,
            tests::{DT, add_enemy},
        },
    };

    /// A quiet, open map with `ship` in the middle, its ability learnt and kept so.
    fn aboard(ship: Ship, upgrades: &[Upgrade], relic: Option<Relic>) -> World {
        let mut world: World = World::sandbox(6, ship);
        world.arena = Arena::open();
        world.players[0].pos = center();
        world.demo = true;
        for upgrade in upgrades {
            world.players[0].loadout.grant(*upgrade);
        }
        if let Some(relic) = relic {
            assert!(world.take_relic(0, relic));
        }
        world
    }

    fn press(world: &mut World) {
        world.players[0].energy = 1.0;
        world.step(DT, &PlayerInput::default());
        world.step(
            DT,
            &PlayerInput {
                ability: true,
                ..PlayerInput::default()
            },
        );
    }

    fn wait(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            world.step(DT, &PlayerInput::default());
        }
    }

    /// Something that stands there and takes it, `away` from the ship.
    fn dummy(world: &mut World, away: Vec2) {
        let spot: Vec2 = world.players[0].pos + away;
        add_enemy(world, EnemyKind::Behemoth, spot);
        let enemy: &mut Enemy = world.enemies.last_mut().unwrap();
        (enemy.health, enemy.max_health, enemy.stun) = (1e6, 1e6, 1e6);
        enemy.pos = spot;
    }

    fn lost(world: &World) -> f32 {
        1e6 - world.enemies[0].health
    }

    /// An enemy shot on its way to the ship, and someone far away to go on with the
    /// wave for.
    fn shot_at(world: &mut World, from: Vec2) {
        if world.enemies.is_empty() {
            dummy(world, Vec2::new(-1100.0, -600.0));
        }
        let pos: Vec2 = world.players[0].pos;
        world
            .bullets
            .push(Bullet::hostile(pos + from, -from.normalise() * 300.0, 10.0));
    }

    #[test]
    fn an_ability_takes_energy_and_nothing_comes_of_it_without_enough() {
        for (ship, kind) in [
            (Ship::Sentinel, Some(DeviceKind::Dome)),
            (Ship::Engineer, Some(DeviceKind::Turret)),
            (Ship::Lamprey, None),
            (Ship::Chrono, Some(DeviceKind::Field)),
        ] {
            let mut world: World = aboard(ship, &[], None);
            press(&mut world);
            let left: f32 = world.players[0].energy;
            assert!(left < 0.6, "{ship:?} has {left} left");
            assert_eq!(world.devices.first().map(|d: &Device| d.kind), kind);

            let mut world: World = aboard(ship, &[], None);
            world.players[0].energy = 0.2;
            world.invoke(0);
            assert!(world.devices.is_empty() && world.players[0].energy == 0.2);
        }
    }

    #[test]
    fn no_shot_gets_into_a_dome_until_it_fades() {
        let mut world: World = aboard(Ship::Sentinel, &[], None);
        press(&mut world);
        shot_at(&mut world, Vec2::X * 250.0);
        wait(&mut world, 0.6);
        assert!(world.bullets.is_empty());
        wait(&mut world, DOME_TIME);
        assert!(world.devices.is_empty());

        let mut world: World = aboard(Ship::Sentinel, &[], Some(Relic::Bramble));
        press(&mut world);
        shot_at(&mut world, Vec2::X * 250.0);
        wait(&mut world, 0.6);
        assert!(world.bullets[0].friendly && world.bullets[0].vel.x > 0.0);
    }

    #[test]
    fn a_dome_does_what_its_ship_learnt() {
        let lasting = |upgrades: &[Upgrade]| -> Device {
            let mut world: World = aboard(Ship::Sentinel, upgrades, None);
            press(&mut world);
            world.devices.remove(0)
        };
        assert!(lasting(&[Upgrade::LongWatch]).life > lasting(&[]).life + 0.9);
        assert!(lasting(&[Upgrade::WideDome]).reach > lasting(&[]).reach * 1.1);

        let mut world: World = aboard(Ship::Sentinel, &[Upgrade::Sanctuary], None);
        world.players[0].health = 50.0;
        press(&mut world);
        wait(&mut world, 1.0);
        assert!(world.players[0].health > 53.0);

        let mut world: World = aboard(Ship::Sentinel, &[Upgrade::Emplacement], None);
        assert_eq!(world.device_haste(0), 1.0);
        press(&mut world);
        assert!(world.device_haste(0) > 1.3);

        let mut world: World = aboard(Ship::Sentinel, &[Upgrade::TarField], None);
        press(&mut world);
        dummy(&mut world, Vec2::X * 80.0);
        world.step(DT, &PlayerInput::default());
        assert!(world.enemies[0].chill > 0.0);

        let mut world: World = aboard(Ship::Sentinel, &[Upgrade::TwinDomes], None);
        for _ in 0..3 {
            press(&mut world);
        }
        assert_eq!(world.devices.len(), 2);

        let mut world: World = aboard(Ship::Sentinel, &[Upgrade::Aftershock], None);
        press(&mut world);
        dummy(&mut world, Vec2::X * 80.0);
        wait(&mut world, DOME_TIME - 0.5);
        assert_eq!(lost(&world), 0.0);
        wait(&mut world, 1.0);
        assert!(lost(&world) >= DOME_SHOCK);

        let mut world: World = aboard(Ship::Sentinel, &[], Some(Relic::Hearth));
        press(&mut world);
        dummy(&mut world, Vec2::X * 80.0);
        wait(&mut world, 1.0);
        assert!(lost(&world) > DOME_HEAT * 0.8);

        let mut world: World = aboard(Ship::Sentinel, &[], Some(Relic::Pilgrim));
        press(&mut world);
        world.players[0].pos += Vec2::X * 100.0;
        wait(&mut world, 1.0);
        assert!((world.devices[0].pos - world.players[0].pos).length() < 5.0);
    }

    #[test]
    fn a_turret_fires_on_its_own_and_better_with_what_its_ship_learnt() {
        let dealt = |upgrades: &[Upgrade]| -> f32 {
            let mut world: World = aboard(Ship::Engineer, upgrades, None);
            dummy(&mut world, Vec2::X * 200.0);
            press(&mut world);
            wait(&mut world, 5.0);
            lost(&world)
        };
        let plain: f32 = dealt(&[]);
        assert!(plain > 100.0, "{plain}");
        for upgrade in [
            Upgrade::Autoloader,
            Upgrade::HeavyBarrel,
            Upgrade::RocketPod,
            Upgrade::TeslaCoil,
        ] {
            assert!(dealt(&[upgrade]) > plain * 1.1, "{upgrade:?}");
        }

        let mut world: World = aboard(Ship::Engineer, &[Upgrade::TwinTurrets], None);
        press(&mut world);
        press(&mut world);
        assert_eq!(world.devices.len(), 2);

        let mut world: World = aboard(Ship::Engineer, &[Upgrade::Scuttle], None);
        press(&mut world);
        world.arena = Arena::with_walls(&[]);
        world.devices[0].reach = 0.0;
        dummy(&mut world, Vec2::X * 80.0);
        wait(&mut world, TURRET_TIME + 0.2);
        assert!(lost(&world) >= SCUTTLE.1);
    }

    #[test]
    fn an_engineer_s_relics_lead_repair_and_keep_its_turret() {
        let mut world: World = aboard(Ship::Engineer, &[], Some(Relic::Treads));
        press(&mut world);
        world.players[0].pos += Vec2::X * 300.0;
        wait(&mut world, 2.0);
        assert!((world.devices[0].pos - world.players[0].pos).length() < TURRET_LEASH + 5.0);

        let mut world: World = aboard(Ship::Engineer, &[], Some(Relic::RepairArm));
        press(&mut world);
        world.players[0].health = 40.0;
        wait(&mut world, 2.0);
        assert!(world.players[0].health > 45.0);

        let mut world: World = aboard(Ship::Engineer, &[], Some(Relic::SpareParts));
        press(&mut world);
        wait(&mut world, 3.0);
        let left: f32 = world.devices[0].timer;
        world.spare_devices(0);
        assert!(world.devices[0].timer > left + 0.5);
    }

    #[test]
    fn a_pulse_hurts_pulls_and_mends_by_what_it_catches() {
        let mut world: World = aboard(Ship::Lamprey, &[], None);
        let spot: Vec2 = world.players[0].pos + Vec2::X * 200.0;
        for aside in [-60.0, 60.0] {
            add_enemy(&mut world, EnemyKind::Behemoth, spot + Vec2::Y * aside);
        }
        world.players[0].health = 40.0;
        world.bite(0);
        assert_eq!(world.players[0].health, 40.0 + 2.0 * PULSE_MEND);
        assert!(world.enemies.iter().all(|e: &Enemy| e.vel.x < -300.0));
        assert!(world.enemies.iter().all(|e: &Enemy| e.health < e.max_health));

        let after = |upgrades: &[Upgrade], relic: Option<Relic>| -> World {
            let mut world: World = aboard(Ship::Lamprey, upgrades, relic);
            dummy(&mut world, Vec2::X * 150.0);
            world.enemies[0].stun = 0.0;
            world.players[0].health = 40.0;
            world.bite(0);
            world
        };
        let plain: World = after(&[], None);
        assert!(lost(&after(&[Upgrade::Bloodletting], None)) > lost(&plain) * 1.3);
        assert!(after(&[Upgrade::Transfusion], None).players[0].health > plain.players[0].health);
        assert!(after(&[Upgrade::Feast], None).players[0].charge > 0.0);
        assert!(after(&[Upgrade::Numbing], None).enemies[0].stun > 0.0);
        assert!(after(&[], Some(Relic::Brine)).enemies[0].venom > 0.0);
        let gorged: World = after(&[Upgrade::Gorged], None);
        assert!(gorged.damage_multiplier(0) > plain.damage_multiplier(0) + 0.2);

        let mut world: World = aboard(Ship::Lamprey, &[Upgrade::WideMaw], None);
        dummy(&mut world, Vec2::X * (PULSE_REACH + 50.0));
        world.bite(0);
        assert!(lost(&world) > 0.0);

        let mut world: World = aboard(Ship::Lamprey, &[Upgrade::SecondBite], None);
        dummy(&mut world, Vec2::X * 150.0);
        press(&mut world);
        let first: f32 = lost(&world);
        wait(&mut world, 1.5);
        assert!((lost(&world) - 2.0 * first).abs() < 1.0);
    }

    #[test]
    fn a_lamprey_s_relics_swallow_shots_and_mend_by_the_damage_done() {
        let mut world: World = aboard(Ship::Lamprey, &[], Some(Relic::Riptide));
        shot_at(&mut world, Vec2::X * 120.0);
        shot_at(&mut world, Vec2::X * 600.0);
        world.bite(0);
        assert_eq!(world.bullets.len(), 1);

        let mut world: World = aboard(Ship::Lamprey, &[], Some(Relic::Hemophage));
        dummy(&mut world, Vec2::X * 120.0);
        world.players[0].health = 40.0;
        world.players[0].facing = 0.0;
        world.shoot(0);
        wait(&mut world, 0.6);
        assert!(world.players[0].health > 40.1);
    }

    #[test]
    fn a_field_slows_shots_and_enemies_and_goes_with_its_ship() {
        let travelled = |upgrades: &[Upgrade], field: bool| -> f32 {
            let mut world: World = aboard(Ship::Chrono, upgrades, None);
            if field {
                press(&mut world);
            }
            shot_at(&mut world, Vec2::X * 180.0);
            let from: f32 = world.bullets[0].pos.x;
            for _ in 0..20 {
                world.step(DT, &PlayerInput::default());
            }
            from - world.bullets[0].pos.x
        };
        let free: f32 = travelled(&[], false);
        let slowed: f32 = travelled(&[], true);
        assert!(slowed < free * 0.45, "{slowed} of {free}");
        assert!(travelled(&[Upgrade::FullStop], true) < slowed * 0.4);

        let mut world: World = aboard(Ship::Chrono, &[Upgrade::BorrowedTime, Upgrade::Paradox], None);
        press(&mut world);
        assert!(world.device_haste(0) > 1.1);
        world.players[0].pos += Vec2::Y * 120.0;
        dummy(&mut world, Vec2::X * 100.0);
        world.step(DT, &PlayerInput::default());
        assert_eq!(world.devices[0].pos, world.players[0].pos);
        assert!(world.enemies[0].chill > 0.0);
    }

    #[test]
    fn a_chrono_takes_back_what_it_lost_and_ends_its_field_with_what_it_learnt() {
        let mut world: World = aboard(Ship::Chrono, &[Upgrade::Rewind], None);
        world.demo = false;
        world.players[0].invulnerable = 0.0;
        let full: f32 = world.players[0].health;
        assert!(world.hurt_player(0, 12.0));
        assert!(world.players[0].health < full);
        world.players[0].energy = 1.0;
        world.invoke(0);
        assert!((world.players[0].health - full).abs() < 0.01);

        let mut world: World = aboard(Ship::Chrono, &[Upgrade::Stopwatch], None);
        press(&mut world);
        wait(&mut world, FIELD_TIME + 0.1);
        assert!(world.players[0].charge >= 0.5);

        let mut world: World = aboard(Ship::Chrono, &[], Some(Relic::Pendulum));
        press(&mut world);
        dummy(&mut world, Vec2::X * 150.0);
        wait(&mut world, FIELD_TIME + 0.2);
        assert!(lost(&world) >= FIELD_BLAST);

        let mut world: World = aboard(Ship::Chrono, &[], Some(Relic::HourHand));
        press(&mut world);
        wait(&mut world, 1.0);
        let left: f32 = world.devices[0].timer;
        world.spare_devices(0);
        assert!(world.devices[0].timer > left + 0.2);

        let mut world: World = aboard(Ship::Chrono, &[], Some(Relic::DejaVu));
        world.players[0].charge = 1.0;
        world.release_charge(0);
        let fired = |w: &World| -> usize { w.bullets.iter().filter(|b: &&Bullet| b.charged).count() };
        wait(&mut world, 0.5);
        let before: usize = fired(&world);
        wait(&mut world, 0.3);
        assert!(fired(&world) > before);
        wait(&mut world, 3.0);
        assert!(world.bullets.is_empty() && world.players[0].deja.is_none());
    }

    #[test]
    fn an_echo_gun_fires_again_by_itself_once_or_twice() {
        for (upgrades, times) in [(&[][..], 2), (&[Upgrade::Reverb][..], 3)] {
            let mut world: World = aboard(Ship::Chrono, upgrades, None);
            world.shoot(0);
            wait(&mut world, 0.5);
            assert_eq!(world.bullets.len(), times);
        }
    }

    #[test]
    fn every_trick_and_relic_of_the_newer_ships_crosses_the_network_with_its_devices() {
        for ship in [Ship::Sentinel, Ship::Engineer, Ship::Chrono] {
            let mut world: World = aboard(ship, &[], None);
            for trick in Upgrade::tricks(ship) {
                world.play(0, Card::Ability(trick));
            }
            press(&mut world);
            let bytes: Vec<u8> = crate::net::pack(&world.snapshot());
            let mut copy: World = World::sandbox(6, ship);
            copy.apply(&crate::net::unpack(&bytes).expect("lost"));
            assert_eq!(copy.devices.len(), 1);
            assert_eq!(copy.devices[0].kind, world.devices[0].kind);
            assert!((copy.devices[0].reach - world.devices[0].reach).abs() < 0.1);
        }
    }
}
