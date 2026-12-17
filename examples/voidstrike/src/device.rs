//! What the newer ships' abilities do: the domes, turrets and fields they set up
//! on the map for a while, and a lamprey's pulse.

use std::f32::consts::TAU;

use redixel::prelude::Vec2;

use crate::{
    boss::{CLOUD_RADIUS, Cloud},
    combat::spin,
    common::{BOOST_DELAY, PLAYER_SIZE, Rgb, angle_to, from_angle},
    effects::Burn,
    enemy::Enemy,
    relic::Relic,
    ship::Ship,
    upgrade::{Loadout, Upgrade},
    weapon::{Bullet, WeaponType},
    world::{Blast, Cue, Decoy, Player, REWIND_REST, World},
};

/// What an ability sets up.
///
/// - `Dome`: no enemy shot gets into it.
/// - `Turret`: fires at whatever is nearest.
/// - `Field`: goes with its ship for as long as that holds it up, and slows time
///   down in it.
/// - `Debt`: notes the harm done to the enemies in it, to do it over again at once
///   as it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum DeviceKind {
    Dome,
    Turret,
    Field,
    Debt,
}

/// Something an ability set up, how far it reaches, how much longer it lasts and
/// for how long it does in all, and whose it is. A turret also has how long until
/// it fires and zaps again, and how many shots it fired. A field `stops` time if it
/// all but does, and `held` is how long it has been held up. A debt has what it
/// does besides, what each enemy in it owes, with the health it had last, what
/// those that died in it did, what it all adds up to, and whether it came due
/// once. `cut` is whom the disc on a dome's edge just cut, and for how long it
/// leaves them be.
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
    pub stops:  bool,
    pub held:   f32,
    power:      f32,
    debts:      Vec<(u32, f32, f32)>,
    lost:       f32,
    pub owed:   f32,
    pub again:  bool,
    cut:        Vec<(u32, f32)>,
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
            zap: SPIKE_EVERY,
            shots: 0,
            stops: false,
            held: 0.0,
            power: 0.0,
            debts: Vec::new(),
            lost: 0.0,
            owed: 0.0,
            again: false,
            cut: Vec::new(),
        }
    }

    pub fn covers(&self, pos: Vec2) -> bool {
        (pos - self.pos).length() < self.reach
    }
}

/// How much of the energy bar each of the newer abilities takes.
const DOME_COST: f32 = 0.6;
const TURRET_COST: f32 = 0.65;

/// How fast the disc on a dome's edge runs round it, in radians a second, how big
/// it is, how hard it cuts, and how long until it can cut the same enemy again.
const SENTRY_SPIN: f32 = 4.0;
pub const SENTRY_SIZE: f32 = 30.0;
const SENTRY_DAMAGE: f32 = 30.0;
const SENTRY_REST: f32 = 0.4;

/// How long a field has to be held up to leave a copy of its ship, and how long
/// that stays.
const COPY_HELD: f32 = 0.5;
pub const COPY_TIME: f32 = 3.0;

/// How far a dome reaches and how long it stands, how quickly one that follows
/// its ship does, how much harder a shot it sends back hits, and how much it
/// burns, and repairs for each rank, in a second.
const DOME_REACH: f32 = 135.0;
const DOME_TIME: f32 = 4.5;
const DOME_PACE: f32 = 190.0;
const DOME_RETURN: f32 = 3.0;
const DOME_HEAT: f32 = 55.0;
const DOME_REPAIR: f32 = 4.0;
const DOME_SHOCK: f32 = 110.0;

/// How much of a dome's time each blow it takes wears away, in seconds: a shot; a
/// canister of poison bursting on it; gas pressing on all of its rim for a second;
/// a blast; a boss's own heavy blow; a beam or a jet leaning on it for a second;
/// and a wall of fire washing over it.
const DOME_SHOT: f32 = 0.05;
const DOME_SHELL: f32 = 0.3;
const DOME_GAS: f32 = 0.4;
const DOME_BLAST: f32 = 0.6;
const DOME_HEAVY: f32 = 1.0;
pub const DOME_BEAM: f32 = 1.2;
const DOME_FIRE: f32 = 2.0;
/// How long a boss that came down on a dome reels from bouncing off it.
const DOME_DAZE: f32 = 0.6;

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
const SPIKE_EVERY: f32 = 2.2;
const SPIKES: usize = 8;
const SPIKE_SPEED: f32 = 560.0;
const SPIKE_FLIGHT: f32 = 0.45;
const REPAIR_REACH: f32 = 150.0;
const REPAIR_RATE: f32 = 3.0;
const SCUTTLE: (f32, f32) = (130.0, 90.0);

/// How much of a charge each foe a lamprey swallows is worth, and how long it
/// stays gorged after.
pub(crate) const GULP_CHARGE: f32 = 0.08;
pub(crate) const GORGED_TIME: f32 = 3.0;

/// How far a field reaches, how long a full bar of energy holds it up, what it
/// ends with if it was held up for as long, and what part of that it does at
/// least.
const FIELD_REACH: f32 = 235.0;
const FIELD_TIME: f32 = 2.4;
const FIELD_BLAST: f32 = 110.0;
const FIELD_LEAST: f32 = 0.35;

/// How far a debt of time reaches from a tap and how much more from a full charge,
/// how long it runs, what share of the harm done it does again, how much that is
/// besides, and how soon and how much of it comes around again if it does.
const DEBT_REACH: (f32, f32) = (80.0, 60.0);
const DEBT_TIME: f32 = 2.0;
const DEBT_SHARE: f32 = 0.45;
const DEBT_AGAIN: (f32, f32) = (0.5, 0.5);

/// How long a debt that bears interest runs, and what share of the harm it does
/// again.
const INTEREST_TIME: f32 = 3.0;
const INTEREST_SHARE: f32 = 0.6;

/// How long enemies stay slow after leaving a field of tar.
const SLOWED: f32 = 0.25;

/// How much longer each kill keeps a turret or a field going.
const SPARED: f32 = 0.6;
const HOUR_SPARED: f32 = 0.08;

impl World {
    /// Uses the ability of a ship whose key was just pressed, if it has the
    /// energy for it.
    pub(crate) fn invoke(&mut self, pilot: usize) {
        let ship: Ship = self.players[pilot].loadout.ship;
        let cost: f32 = match ship {
            Ship::Sentinel => DOME_COST,
            Ship::Engineer => TURRET_COST,
            Ship::Vanguard | Ship::Bulwark | Ship::Phantom | Ship::Chrono | Ship::Lamprey => return,
        };
        let player: &mut Player = &mut self.players[pilot];
        if player.energy < cost {
            return;
        }
        player.energy -= cost;
        player.energy_delay = BOOST_DELAY;

        match ship {
            Ship::Engineer => self.set_up(pilot, DeviceKind::Turret, (TURRET_REACH, TURRET_TIME)),
            _ => self.set_up(pilot, DeviceKind::Dome, (DOME_REACH, DOME_TIME)),
        }
    }

    /// Has a chrono slow time down around it, for as long as it holds that up.
    pub(crate) fn open_field(&mut self, pilot: usize) {
        self.set_up(pilot, DeviceKind::Field, (FIELD_REACH, FIELD_TIME));
        let loadout: &Loadout = &self.players[pilot].loadout;
        let (stops, rewinds): (bool, bool) = (loadout.has(Upgrade::FullStop), loadout.has(Upgrade::Rewind));
        if let Some(field) = self.devices.last_mut() {
            field.stops = stops;
        }
        if rewinds && self.players[pilot].rewind_rest <= 0.0 {
            self.rewind(pilot);
        }
    }

    /// Gives the ship `pilot` back the hull it just lost, if any, after which it
    /// has to wait to do so again.
    fn rewind(&mut self, pilot: usize) {
        let player: &mut Player = &mut self.players[pilot];
        let lost: f32 = player.wounds.drain(..).map(|wound: (f32, f32)| wound.0).sum();
        if lost <= 0.0 {
            return;
        }
        player.rewind_rest = REWIND_REST;
        let above: Vec2 = player.pos - Vec2::Y * 40.0;
        self.heal(pilot, lost);
        let color: Rgb = self.ship_color(pilot);
        self.fx.spawn_popup(above, format!("REWIND +{}", lost.ceil()), color);
    }

    /// Opens a debt of time at `pos` for the ship `pilot`, from a shot charged that
    /// much that does `power` besides.
    pub(crate) fn open_debt(&mut self, pilot: usize, pos: Vec2, (charge, power): (f32, f32)) {
        let reach: f32 = DEBT_REACH.0 + DEBT_REACH.1 * charge;
        let time: f32 = if self.players[pilot].loadout.has(Upgrade::Interest) {
            INTEREST_TIME
        } else {
            DEBT_TIME
        };
        let mut debt: Device = Device::new(DeviceKind::Debt, (pos, 0.0), (reach, time), pilot);
        debt.power = power;
        self.devices.push(debt);
        self.fx.spawn_ring(pos, reach, WeaponType::Echo.color());
        self.cue(Cue::Tick);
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
        self.cue(match kind {
            DeviceKind::Dome => Cue::DomeUp,
            DeviceKind::Field => Cue::FieldOn,
            _ => Cue::Guard,
        });
    }

    /// Adds to the charge of a ship's shot, filling it if that is enough.
    pub(crate) fn top_up(&mut self, pilot: usize, amount: f32) {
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
        if hours && player.boosting {
            let player: &mut Player = &mut self.players[pilot];
            player.energy = (player.energy + HOUR_SPARED).min(1.0);
        }
        let own = |d: &&mut Device| -> bool { d.owner == pilot && d.kind == DeviceKind::Turret };
        for turret in self.devices.iter_mut().filter(own).filter(|_: &&mut Device| parts) {
            turret.timer = (turret.timer + SPARED).min(turret.life);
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
                DeviceKind::Debt => self.step_debt(device),
            }
            if device.timer <= 0.0 {
                self.take_down(device);
                if device.kind == DeviceKind::Debt {
                    self.collect_debt(device);
                }
            }
        }
        devices.retain(|d: &Device| d.timer > 0.0);
        self.devices = devices;
    }

    /// The domes standing: where each is and how far it reaches.
    pub fn domes(&self) -> Vec<(Vec2, f32)> {
        self.devices
            .iter()
            .filter(|d: &&Device| d.kind == DeviceKind::Dome)
            .map(|d: &Device| (d.pos, d.reach))
            .collect()
    }

    /// Which of the devices, if any, is a dome `pos` is under.
    pub(crate) fn dome_over(&self, pos: Vec2) -> Option<usize> {
        self.devices
            .iter()
            .position(|d: &Device| d.kind == DeviceKind::Dome && d.covers(pos))
    }

    /// Has the dome at `index` take a blow coming from `from`, which wears away
    /// `cost` seconds of it, lighting it up where it struck.
    pub(crate) fn wear_dome(&mut self, index: usize, from: Vec2, cost: f32) {
        let color: Rgb = self.ship_color(self.devices[index].owner);
        let dome: &mut Device = &mut self.devices[index];
        dome.timer -= cost;
        let (pos, reach): (Vec2, f32) = (dome.pos, dome.reach);
        if cost >= DOME_BLAST {
            self.cue(Cue::ParryBig);
        } else if cost >= DOME_SHOT {
            self.cue(Cue::ParrySmall);
        }
        self.fx.spawn_parry(pos, reach, angle_to(pos, from), cost, color);
    }

    /// Takes a blast for whoever of the ships it reaches is under a dome, wearing
    /// each such dome down once; the ships it is left to hurt.
    pub(crate) fn shield_from(&mut self, blast: &Blast) -> Vec<usize> {
        let mut worn: Vec<usize> = Vec::new();
        let mut hurt: Vec<usize> = Vec::new();
        for pilot in 0..self.players.len() {
            if (self.players[pilot].pos - blast.pos).length() >= blast.radius {
                continue;
            }
            match self.dome_over(self.players[pilot].pos) {
                Some(dome) if !worn.contains(&dome) => worn.push(dome),
                Some(_) => {}
                None => hurt.push(pilot),
            }
        }
        let cost: f32 = if blast.heavy { DOME_HEAVY } else { DOME_BLAST };
        for dome in worn {
            self.wear_dome(dome, blast.pos, cost);
        }
        hurt
    }

    /// Takes a wall of fire washing over a dome, wearing it down; whether one did.
    pub(crate) fn shelter_from_fire(&mut self, pos: Vec2, from: Vec2) -> bool {
        let Some(dome) = self.dome_over(pos) else { return false };
        self.wear_dome(dome, from, DOME_FIRE);
        true
    }

    /// Bursts a canister of poison that would land at `to` under a dome on its rim
    /// instead, wearing it down, so the gas stays outside; where it bursts.
    pub(crate) fn burst_on_dome(&mut self, from: Vec2, to: Vec2) -> Vec2 {
        let Some(dome) = self.dome_over(to) else { return to };
        let (pos, reach): (Vec2, f32) = (self.devices[dome].pos, self.devices[dome].reach);
        self.wear_dome(dome, from, DOME_SHELL);
        let out: Vec2 = (to - pos).normalise();
        let out: Vec2 = if out == Vec2::ZERO {
            (from - pos).normalise()
        } else {
            out
        };
        pos + out * (reach + CLOUD_RADIUS * 0.5)
    }

    /// Bounces a boss coming down at `pos` on a dome off it: it is thrown back up
    /// to land just past its rim, as clear of walls as it can, and reel. Where the
    /// blow falls.
    pub(crate) fn repel(&mut self, id: u32, pos: Vec2) -> Vec2 {
        let Some(dome) = self.dome_over(pos) else { return pos };
        let Some(index) = self.enemies.iter().position(|e: &Enemy| e.id == id) else {
            return pos;
        };
        let (center, reach): (Vec2, f32) = (self.devices[dome].pos, self.devices[dome].reach);
        let size: f32 = self.enemies[index].kind.stats().size;
        let out: Vec2 = (pos - center).normalise();
        let out: Vec2 = if out == Vec2::ZERO {
            from_angle(self.enemies[index].turn)
        } else {
            out
        };
        let landing: Vec2 = self.arena.confine(center + out * (reach + size * 0.6), size / 2.0);
        let landing: Vec2 = if (landing - center).length() < reach {
            self.arena.confine(center - out * (reach + size * 0.6), size / 2.0)
        } else {
            landing
        };
        let color: Rgb = self.ship_color(self.devices[dome].owner);
        self.fx
            .spawn_parry(center, reach, angle_to(center, pos), DOME_HEAVY, color);
        self.enemies[index].throw_back(landing, DOME_DAZE);
        pos
    }

    /// Has the dome at `center` take an enemy, a boss or not, ramming it at
    /// `from`.
    pub(crate) fn rammed_dome(&mut self, center: Vec2, from: Vec2, boss: bool) {
        if let Some(index) = self
            .devices
            .iter()
            .position(|d: &Device| d.kind == DeviceKind::Dome && d.pos == center)
        {
            self.wear_dome(index, from, if boss { DOME_HEAVY } else { DOME_SHELL });
        }
    }

    fn step_dome(&mut self, dome: &mut Device, dt: f32) {
        dome.held += dt;
        self.step_sentry(dome, dt);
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
            dome.timer -= DOME_SHOT;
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
            self.fx
                .spawn_parry(dome.pos, dome.reach, angle_to(dome.pos, spot), DOME_SHOT, color);
            self.cue(Cue::Blocked);
        }
        let pressing: f32 = self
            .clouds
            .iter()
            .map(|c: &Cloud| {
                let over: f32 = c.radius + dome.reach - (c.pos - dome.pos).length();
                (over / (2.0 * c.radius.min(dome.reach))).clamp(0.0, 1.0)
            })
            .fold(0.0, f32::max);
        dome.timer -= DOME_GAS * pressing * dt;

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

    /// Where the disc running round the edge of `dome` is, if its ship learnt to
    /// set one off there.
    pub fn sentry(&self, dome: &Device) -> Option<Vec2> {
        (dome.kind == DeviceKind::Dome && self.players[dome.owner].loadout.has(Upgrade::SentryDisc))
            .then(|| dome.pos + from_angle(dome.held * SENTRY_SPIN) * dome.reach)
    }

    /// Has the disc on the edge of a dome cut every enemy it runs into.
    fn step_sentry(&mut self, dome: &mut Device, dt: f32) {
        let Some(disc) = self.sentry(dome) else { return };
        dome.cut.retain_mut(|cut: &mut (u32, f32)| {
            cut.1 -= dt;
            cut.1 > 0.0
        });
        let damage: f32 = SENTRY_DAMAGE * self.damage_multiplier(dome.owner);
        let met: Vec<usize> = (0..self.enemies.len())
            .filter(|&k: &usize| {
                let foe: &Enemy = &self.enemies[k];
                !foe.illusion
                    && !foe.airborne()
                    && (foe.pos - disc).length() < (SENTRY_SIZE + foe.kind.stats().size) / 2.0
                    && !dome.cut.iter().any(|cut: &(u32, f32)| cut.0 == foe.id)
            })
            .collect();
        for index in met {
            dome.cut.push((self.enemies[index].id, SENTRY_REST));
            self.damage_enemy((dome.owner, Some(WeaponType::Disc)), index, damage, disc, Vec2::ZERO);
            let round: Vec2 = from_angle(dome.held * SENTRY_SPIN + std::f32::consts::FRAC_PI_2);
            for k in 0..6 {
                let fly: Vec2 = round * (220.0 + 60.0 * k as f32) + (disc - dome.pos).normalise() * (40.0 * k as f32);
                self.fx.spawn_spark(disc, fly, (255, 250, 210), 0.3, 4.0);
            }
            self.cue(Cue::DiscHop);
        }
    }

    fn step_turret(&mut self, turret: &mut Device, dt: f32) {
        let pilot: usize = turret.owner;
        let owner: &Player = &self.players[pilot];
        let (ship, flying): (Vec2, bool) = (owner.pos, owner.alive());
        let rank = |upgrade: Upgrade| -> f32 { owner.loadout.rank(upgrade) as f32 };
        let pace: f32 = TURRET_COOLDOWN / (1.0 + 0.2 * rank(Upgrade::Autoloader));
        let heavy: f32 = 1.0 + 0.3 * rank(Upgrade::HeavyBarrel);
        let (rockets, spikes): (bool, bool) =
            (owner.loadout.has(Upgrade::RocketPod), owner.loadout.has(Upgrade::SpikeStrip));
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
        if spikes {
            turret.zap -= dt;
            if turret.zap <= 0.0 {
                turret.zap = SPIKE_EVERY;
                let turn: f32 = turret.facing;
                for k in 0..SPIKES {
                    let dir: Vec2 = from_angle(turn + TAU * k as f32 / SPIKES as f32);
                    self.bullets.push(Bullet {
                        owner: pilot,
                        damage: TURRET_DAMAGE * self.damage_multiplier(pilot),
                        vel: dir * SPIKE_SPEED,
                        life: SPIKE_FLIGHT,
                        max_life: SPIKE_FLIGHT,
                        ..Bullet::new(WeaponType::Rivet, turret.pos + dir * 16.0, dir)
                    });
                }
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
                ..Bullet::new(WeaponType::Rivet, muzzle, dir)
            }
        };
        self.bullets.push(shot);
    }

    /// Has a field go with its ship until that lets go of it.
    fn step_field(&mut self, field: &mut Device, dt: f32) {
        let owner: &Player = &self.players[field.owner];
        if !owner.alive() || !owner.boosting {
            field.timer = 0.0;
            return;
        }
        field.pos = owner.pos;
        field.held += dt;
        field.timer = (owner.energy * field.life).max(dt);
    }

    /// What share of the harm done in them the debts of the ship `pilot` do again.
    fn debt_share(&self, pilot: usize) -> f32 {
        if self.players[pilot].loadout.has(Upgrade::Interest) {
            INTEREST_SHARE
        } else {
            DEBT_SHARE
        }
    }

    /// Notes what has been done to the enemies in a debt since it last looked.
    fn step_debt(&mut self, debt: &mut Device) {
        let mut debts: Vec<(u32, f32, f32)> = Vec::new();
        for enemy in self.enemies.iter().filter(|e: &&Enemy| !e.illusion && !e.barrier) {
            let touching: bool = (enemy.pos - debt.pos).length() < debt.reach + enemy.kind.stats().size / 2.0;
            let before: Option<(u32, f32, f32)> =
                debt.debts.iter().find(|d: &&(u32, f32, f32)| d.0 == enemy.id).copied();
            let Some((_, health, owed)) = before.or(touching.then_some((enemy.id, enemy.health, 0.0))) else {
                continue;
            };
            let done: f32 = if touching {
                (health - enemy.health).max(0.0)
            } else {
                0.0
            };
            debts.push((enemy.id, enemy.health, owed + done));
        }
        let gone = |d: &&(u32, f32, f32)| -> bool { !self.enemies.iter().any(|e: &Enemy| e.id == d.0) };
        let left: f32 = debt
            .debts
            .iter()
            .filter(gone)
            .map(|d: &(u32, f32, f32)| d.1.max(0.0) + d.2)
            .sum();
        debt.power += left * self.debt_share(debt.owner) / debts.len().max(1) as f32;
        debt.debts = debts;
        debt.lost += left;
        let running: f32 = debt.debts.iter().map(|d: &(u32, f32, f32)| d.2).sum();
        debt.owed = debt.lost + running;
    }

    /// Does what was done to each enemy in a debt to it over again, all at once,
    /// and once more soon after if its ship's shots reverberate.
    fn collect_debt(&mut self, debt: &mut Device) {
        let (pilot, color): (usize, Rgb) = (debt.owner, WeaponType::Echo.color());
        let share: f32 = self.debt_share(pilot);
        let mut dealt: f32 = 0.0;
        for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| !e.illusion) {
            if (enemy.pos - debt.pos).length() > debt.reach + enemy.kind.stats().size / 2.0 {
                continue;
            }
            let owed: f32 = debt
                .debts
                .iter()
                .find(|d: &&(u32, f32, f32)| d.0 == enemy.id)
                .map_or(0.0, |d: &(u32, f32, f32)| d.2);
            let before: f32 = enemy.health.max(0.0);
            if enemy.hurt(debt.power + owed * share, debt.pos) {
                enemy.flash = 0.15;
                enemy.slayer = pilot;
                dealt += before - enemy.health.max(0.0);
            }
        }
        self.credit(pilot, Some(WeaponType::Echo), dealt);
        if dealt > 0.0 {
            self.fx
                .spawn_popup(debt.pos - Vec2::Y * 30.0, format!("{:.0}", dealt), color);
        }
        self.fx.spawn_wave(debt.pos, debt.reach * 1.3, 0.5, color);
        self.fx.spawn_shatter(debt.pos, debt.reach, color);
        self.fx.add_shake(6.0);
        self.cue(Cue::DebtDue);
        if self.players[pilot].loadout.has(Upgrade::Reverb) && !debt.again {
            debt.again = true;
            debt.timer = DEBT_AGAIN.0;
            debt.life = DEBT_AGAIN.0;
            debt.power *= DEBT_AGAIN.1;
            for owed in &mut debt.debts {
                owed.2 *= DEBT_AGAIN.1;
            }
        }
    }

    /// Ends what an ability set up, with whatever its ship learnt to end it in.
    fn take_down(&mut self, device: &Device) {
        match device.kind {
            DeviceKind::Dome => self.cue(Cue::DomeDown),
            DeviceKind::Field => self.cue(Cue::FieldOff),
            _ => {}
        }
        let (pilot, color): (usize, Rgb) = (device.owner, self.ship_color(device.owner));
        let owner: &Player = &self.players[pilot];
        let ripe: f32 = (device.held / FIELD_TIME).min(1.0);
        let last: Option<(f32, f32)> = match device.kind {
            DeviceKind::Dome => owner
                .loadout
                .has(Upgrade::Aftershock)
                .then_some((device.reach, DOME_SHOCK)),
            DeviceKind::Turret => owner.loadout.has(Upgrade::Scuttle).then_some(SCUTTLE),
            DeviceKind::Field => owner
                .loadout
                .holds(Relic::Pendulum)
                .then_some((device.reach, FIELD_BLAST * (FIELD_LEAST + (1.0 - FIELD_LEAST) * ripe))),
            DeviceKind::Debt => return,
        };
        if device.kind == DeviceKind::Dome {
            self.fx.spawn_shatter(device.pos, device.reach, color);
        }
        if device.kind == DeviceKind::Field {
            for k in 0..40 {
                let angle: f32 = std::f32::consts::TAU * k as f32 / 40.0;
                self.fx.spawn_inflow(device.pos, device.reach, angle, color);
            }
        }
        if device.kind == DeviceKind::Field
            && device.held >= COPY_HELD
            && owner.loadout.has(Upgrade::Yesterday)
            && owner.alive()
        {
            let (pos, facing): (Vec2, f32) = (owner.pos, owner.facing);
            self.fx.spawn_popup(pos - Vec2::Y * 40.0, "YESTERDAY".into(), color);
            self.fx.spawn_ring(pos, 60.0, color);
            self.wings.retain(|w: &Decoy| w.owner != pilot);
            self.wings.push(Decoy {
                pos,
                facing,
                timer: COPY_TIME,
                owner: pilot,
            });
        }
        let owner: &Player = &self.players[pilot];
        if device.kind == DeviceKind::Field && owner.loadout.has(Upgrade::Stopwatch) && owner.alive() {
            self.players[pilot].charge_rest = 0.0;
            self.top_up(pilot, 0.5 * ripe);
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
                heavy: false,
            }),
            None => self.burst(device.pos, color, 12, 160.0, 0.4, 5.0),
        }
    }
}

/// `path` as far as the rim of the first dome in `domes` it comes to from outside,
/// and which of them it is, if it does. What sends it out from `origin`, inside
/// a dome, sends it out through it; from outside, not even poking into one.
pub fn stop_at_domes(mut path: Vec<Vec2>, domes: &[(Vec2, f32)], origin: Vec2) -> (Vec<Vec2>, Option<usize>) {
    let start: Vec2 = path[0];
    let poked: Option<usize> = domes.iter().position(|&(center, reach): &(Vec2, f32)| {
        (start - center).length() < reach && (origin - center).length() >= reach
    });
    if let Some(index) = poked {
        return (vec![start, start], Some(index));
    }
    for k in 1..path.len() {
        let (a, b): (Vec2, Vec2) = (path[k - 1], path[k]);
        let mut first: Option<(f32, usize)> = None;
        for (index, &(center, reach)) in domes.iter().enumerate() {
            if (origin - center).length() < reach {
                continue;
            }
            let (along, from): (Vec2, Vec2) = (b - a, a - center);
            let (qa, qb, qc): (f32, f32, f32) =
                (along.dot(along), 2.0 * along.dot(from), from.dot(from) - reach * reach);
            let sweep: f32 = qb * qb - 4.0 * qa * qc;
            if qa <= 0.0 || sweep < 0.0 {
                continue;
            }
            let t: f32 = (-qb - sweep.sqrt()) / (2.0 * qa);
            if (0.0..=1.0).contains(&t) && first.is_none_or(|f: (f32, usize)| t < f.0) {
                first = Some((t, index));
            }
        }
        if let Some((t, index)) = first {
            path.truncate(k);
            path.push(a + (b - a) * t);
            return (path, Some(index));
        }
    }
    (path, None)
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
            Upgrade::SpikeStrip,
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

    /// Holds a chrono's field up for that long.
    fn hold(world: &mut World, seconds: f32) {
        let held: PlayerInput = PlayerInput {
            ability: true,
            ..PlayerInput::default()
        };
        for _ in 0..(seconds / DT).round() as usize {
            world.step(DT, &held);
        }
    }

    #[test]
    fn a_field_lasts_as_long_as_it_is_held_up_and_the_energy_does() {
        let mut world: World = aboard(Ship::Chrono, &[], None);
        hold(&mut world, 0.5);
        assert_eq!(world.devices.len(), 1);
        wait(&mut world, DT * 2.5);
        assert!(world.devices.is_empty());

        let lasting = |upgrades: &[Upgrade]| -> f32 {
            let mut world: World = aboard(Ship::Chrono, upgrades, None);
            let mut held: f32 = 0.0;
            hold(&mut world, DT);
            while !world.devices.is_empty() {
                hold(&mut world, DT);
                held += DT;
            }
            held
        };
        let usual: f32 = lasting(&[]);
        assert!((2.7..3.3).contains(&usual), "{usual}");
        assert!(lasting(&[Upgrade::LongHour]) > usual * 1.2);
        assert!(aboard(Ship::Chrono, &[], None).players[0].loadout.device_scale().1 < 1.01);
    }

    #[test]
    fn a_field_goes_with_its_ship_and_marks_who_lags_behind_in_it() {
        let mut world: World = aboard(Ship::Chrono, &[Upgrade::BorrowedTime, Upgrade::Paradox], None);
        hold(&mut world, 0.1);
        assert!(world.device_haste(0) > 1.1);
        world.players[0].pos += Vec2::Y * 120.0;
        dummy(&mut world, Vec2::X * 100.0);
        hold(&mut world, DT * 2.0);
        assert_eq!(world.devices[0].pos, world.players[0].pos);
        assert!(world.enemies[0].lag > 0.0 && world.enemies[0].chill == 0.0);
    }

    #[test]
    fn a_chrono_takes_back_what_it_lost_and_ends_its_field_with_what_it_learnt() {
        let mut world: World = aboard(Ship::Chrono, &[Upgrade::Rewind], None);
        world.demo = false;
        world.players[0].invulnerable = 0.0;
        let full: f32 = world.players[0].health;
        assert!(world.hurt_player(0, 12.0));
        assert!(world.players[0].health < full);
        world.open_field(0);
        assert!((world.players[0].health - full).abs() < 0.01);

        let hit = |world: &mut World| -> f32 {
            world.players[0].invulnerable = 0.0;
            assert!(world.hurt_player(0, 12.0));
            world.players[0].health
        };
        let hurt: f32 = hit(&mut world);
        world.open_field(0);
        assert_eq!(world.players[0].health, hurt, "it has to rest first");
        world.players[0].rewind_rest = 0.0;
        for _ in 0..(2.3 / DT) as usize {
            world.players[0].invulnerable = 1.0;
            world.step(DT, &PlayerInput::default());
        }
        let late: f32 = world.players[0].health;
        world.open_field(0);
        assert_eq!(world.players[0].health, late, "it was too long ago");
        assert_eq!(world.players[0].rewind_rest, 0.0);

        let charged = |seconds: f32| -> f32 {
            let mut world: World = aboard(Ship::Chrono, &[Upgrade::Stopwatch], None);
            hold(&mut world, seconds);
            wait(&mut world, 0.1);
            world.players[0].charge
        };
        assert!(charged(2.4) > 0.35 && charged(0.2) < 0.1);

        let blown = |seconds: f32| -> f32 {
            let mut world: World = aboard(Ship::Chrono, &[], Some(Relic::Pendulum));
            hold(&mut world, DT);
            dummy(&mut world, Vec2::X * 150.0);
            hold(&mut world, seconds);
            wait(&mut world, 0.3);
            lost(&world)
        };
        assert!(blown(2.4) > blown(0.2) * 1.5 && blown(0.2) >= FIELD_BLAST * FIELD_LEAST);

        let mut world: World = aboard(Ship::Chrono, &[], Some(Relic::HourHand));
        hold(&mut world, 1.0);
        let left: f32 = world.players[0].energy;
        world.spare_devices(0);
        assert!(world.players[0].energy > left);

        let mut world: World = aboard(Ship::Chrono, &[], Some(Relic::DejaVu));
        world.players[0].charge = 1.0;
        world.release_charge(0);
        let debts = |w: &World| -> usize {
            let due = |d: &&Device| -> bool { d.kind == DeviceKind::Debt };
            w.devices.iter().filter(due).count() + w.bullets.iter().filter(|b: &&Bullet| b.charged).count()
        };
        wait(&mut world, 0.5);
        assert_eq!(debts(&world), 1);
        wait(&mut world, 0.4);
        assert_eq!(debts(&world), 2);
        wait(&mut world, 5.0);
        assert!(debts(&world) == 0 && world.players[0].deja.is_none());
    }

    #[test]
    fn a_debt_does_again_a_share_of_what_was_done_in_it_and_twice_if_it_reverberates() {
        let collected = |upgrades: &[Upgrade], harm: f32| -> f32 {
            let mut world: World = aboard(Ship::Chrono, upgrades, None);
            dummy(&mut world, Vec2::X * 200.0);
            let pos: Vec2 = world.enemies[0].pos;
            world.open_debt(0, pos, (1.0, 50.0));
            let wait_in: f32 = if upgrades.contains(&Upgrade::Interest) {
                DEBT_TIME + 0.2
            } else {
                1.0
            };
            wait(&mut world, wait_in);
            world.enemies[0].health -= harm;
            wait(&mut world, 2.5);
            lost(&world) - harm
        };
        assert!((collected(&[], 0.0) - 50.0).abs() < 1.0);
        let once: f32 = collected(&[], 300.0);
        assert!((once - 50.0 - 300.0 * DEBT_SHARE).abs() < 2.0, "{once}");
        assert!(collected(&[Upgrade::Reverb], 300.0) > once * 1.4);
        let more: f32 = collected(&[Upgrade::Interest], 300.0);
        assert!((more - 50.0 - 300.0 * INTEREST_SHARE).abs() < 2.0, "{more}");

        let mut world: World = aboard(Ship::Chrono, &[], None);
        dummy(&mut world, Vec2::X * 200.0);
        dummy(&mut world, Vec2::X * 230.0);
        let pos: Vec2 = world.enemies[0].pos;
        world.open_debt(0, pos, (1.0, 0.0));
        wait(&mut world, 0.5);
        world.enemies[1].health = 100.0;
        wait(&mut world, 0.5);
        world.enemies.remove(1);
        wait(&mut world, 1.5);
        let heired: f32 = (1e6 - 100.0 + 100.0) * DEBT_SHARE;
        assert!((lost(&world) - heired).abs() < heired * 0.01, "{}", lost(&world));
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

    #[test]
    fn a_dome_takes_every_shot_and_blow_for_who_is_under_it_and_wears_down_doing_so() {
        use crate::pace::tests::{DANGERS, Danger, exposed};

        for danger in DANGERS {
            let (hits, world): (Vec<(f32, f32)>, World) = exposed(danger, (Ship::Sentinel, true), 90);
            let passes: bool = matches!(danger, Danger::Touch | Danger::BossTouch | Danger::Hole);
            assert_eq!(hits.is_empty(), !passes, "{danger:?}: {hits:?}");
            let dome: Option<&Device> = world.devices.iter().find(|d: &&Device| d.kind == DeviceKind::Dome);
            if !passes {
                let worn: bool = dome.is_none_or(|d: &Device| d.timer < d.life - 90.0 * DT - 1e-3);
                assert!(worn, "{danger:?} left the dome as it was");
            }
        }
    }

    #[test]
    fn energy_only_comes_back_once_the_dome_is_down() {
        let mut world: World = aboard(Ship::Sentinel, &[], None);
        world.invoke(0);
        let spent: f32 = world.players[0].energy;
        assert!(world.devices.iter().any(|d: &Device| d.kind == DeviceKind::Dome));
        for _ in 0..120 {
            world.step(DT, &PlayerInput::default());
        }
        assert_eq!(world.players[0].energy, spent);
        world.devices.clear();
        for _ in 0..200 {
            world.step(DT, &PlayerInput::default());
        }
        assert!(world.players[0].energy > spent);
    }

    #[test]
    fn a_sentry_disc_cuts_enemies_at_the_edge_of_the_dome_and_spares_those_inside() {
        let mut world: World = aboard(Ship::Sentinel, &[Upgrade::SentryDisc], None);
        world.invoke(0);
        let (pos, reach): (Vec2, f32) = world.domes()[0];
        for away in [reach, 30.0] {
            add_enemy(&mut world, EnemyKind::Behemoth, pos + Vec2::Y * away);
            let foe: &mut Enemy = world.enemies.last_mut().unwrap();
            (foe.health, foe.max_health, foe.stun) = (1e6, 1e6, 99.0);
        }
        let around: usize = (std::f32::consts::TAU / SENTRY_SPIN / DT) as usize;
        for _ in 0..around * 2 {
            world.step_devices(DT);
        }
        let lost: Vec<f32> = world
            .enemies
            .iter()
            .rev()
            .take(2)
            .map(|e: &Enemy| 1e6 - e.health)
            .collect();
        assert_eq!(lost[0], 0.0);
        assert!((lost[1] - 2.0 * SENTRY_DAMAGE).abs() < 1.0, "{lost:?}");
    }

    #[test]
    fn a_field_held_long_enough_leaves_a_copy_that_stays_and_fires_at_the_same_spot() {
        let mut world: World = aboard(Ship::Chrono, &[Upgrade::Yesterday], None);
        let start: Vec2 = world.players[0].pos;
        let hold = |world: &mut World, frames: usize, ability: bool| {
            for _ in 0..frames {
                let input: PlayerInput = PlayerInput {
                    aim: Some(start + Vec2::X * 400.0),
                    ability,
                    ..PlayerInput::default()
                };
                world.step(DT, &input);
            }
        };
        hold(&mut world, 10, true);
        hold(&mut world, 2, false);
        assert!(world.wings.is_empty());
        world.players[0].energy = 1.0;
        hold(&mut world, 50, true);
        hold(&mut world, 2, false);
        assert_eq!(world.wings.len(), 1);

        world.players[0].pos = start + Vec2::Y * 200.0;
        hold(&mut world, 2, false);
        assert!((world.wings[0].pos - start).length() < 1.0 && world.wings[0].facing.abs() < 0.05);
        world.bullets.clear();
        world.shoot(0);
        assert_eq!(world.bullets.len(), 2);
        assert!((world.bullets[1].damage - world.bullets[0].damage * 0.5).abs() < 1e-3);
        hold(&mut world, 200, false);
        assert!(world.wings.is_empty());
    }

    #[test]
    fn a_boss_coming_down_on_a_dome_bounces_off_it_onto_the_map_reeling() {
        for spot in [
            center(),
            Vec2::new(150.0, 150.0),
            crate::common::ARENA_SIZE - Vec2::splat(150.0),
        ] {
            let mut world: World = aboard(Ship::Sentinel, &[], None);
            world.players[0].pos = spot;
            world.invoke(0);
            add_enemy(&mut world, EnemyKind::Reaper, spot + Vec2::X * 20.0);
            let id: u32 = world.enemies.last().unwrap().id;
            world.land_move(id, spot + Vec2::X * 20.0, crate::boss::Attack::Slam);
            let mut heights: Vec<f32> = Vec::new();
            for _ in 0..40 {
                world.step(DT, &PlayerInput::default());
                let boss: &Enemy = world.enemies.iter().find(|e: &&Enemy| e.id == id).unwrap();
                heights.push(boss.bounce_height());
            }
            let top: f32 = heights.iter().copied().fold(0.0, f32::max);
            assert!(
                top > 0.0 && heights.last() == Some(&0.0),
                "{spot:?}: it flies up and comes down"
            );
            let boss: &Enemy = world.enemies.iter().find(|e: &&Enemy| e.id == id).unwrap();
            let dome: &Device = world
                .devices
                .iter()
                .find(|d: &&Device| d.kind == DeviceKind::Dome)
                .unwrap();
            assert!(!dome.covers(boss.pos), "{spot:?}: {:?}", boss.pos);
            assert_eq!(world.arena.confine(boss.pos, boss.kind.stats().size / 2.0), boss.pos);
            assert!(boss.dizzy > 0.0 && world.players[0].health == world.players[0].loadout.max_health());
        }
    }

    #[test]
    fn an_enemy_ramming_a_dome_stops_on_its_rim_without_reeling_but_one_walking_goes_in() {
        for rushing in [true, false] {
            let mut world: World = aboard(Ship::Sentinel, &[], None);
            world.invoke(0);
            let ship: Vec2 = world.players[0].pos;
            add_enemy(&mut world, EnemyKind::Gorer, ship + Vec2::X * 240.0);
            let gorer: &mut Enemy = world.enemies.last_mut().unwrap();
            gorer.aim = -Vec2::X;
            if rushing {
                gorer.mode = crate::enemy::Mode::Rush(0.5);
            }
            let mut inside: bool = false;
            for _ in 0..60 {
                world.step(DT, &PlayerInput::default());
                let gorer: &Enemy = world.enemies.last().unwrap();
                inside |= world.devices[0].covers(gorer.pos);
                assert_eq!(gorer.dizzy, 0.0);
                if let crate::enemy::Mode::Rush(_) = gorer.mode {
                    continue;
                }
                if rushing {
                    break;
                }
            }
            assert_eq!(inside, !rushing);
        }
    }

    #[test]
    fn a_boss_ramming_a_dome_stops_on_its_rim_reeling_and_wears_it() {
        let mut world: World = aboard(Ship::Sentinel, &[], None);
        world.invoke(0);
        let ship: Vec2 = world.players[0].pos;
        add_enemy(&mut world, EnemyKind::Reaper, ship + Vec2::X * 400.0);
        let reaper: &mut Enemy = world.enemies.last_mut().unwrap();
        reaper.aim = -Vec2::X;
        reaper.mode = crate::enemy::Mode::Rush(1.0);
        let full: f32 = world.devices[0].timer;
        let mut stopped: bool = false;
        for _ in 0..40 {
            world.step(DT, &PlayerInput::default());
            let boss: &Enemy = world.enemies.last().unwrap();
            let dome: &Device = &world.devices[0];
            assert!((boss.pos - dome.pos).length() >= dome.reach + boss.kind.stats().size / 2.0 - 1.0);
            stopped |= boss.dizzy > 0.0;
        }
        assert!(stopped && world.devices[0].timer < full - 40.0 * DT - 0.5);
        assert_eq!(world.players[0].health, world.players[0].loadout.max_health());
    }
}
