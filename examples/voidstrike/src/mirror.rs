//! A sentinel's mirror: its disc held up before it for a moment, turned the way
//! it aims, sending back whatever comes at it. Shots of every kind fly back the
//! way it aims, harder, and beams, jets and breath stop on it and go on from it
//! the same way, burning what they meet.

use redixel::prelude::Vec2;

use crate::{
    common::{PLAYER_SIZE, distance_to_segment, from_angle},
    enemy::Enemy,
    upgrade::Upgrade,
    weapon::{Bullet, WeaponType},
    world::{Cue, World},
};

/// How long a mirror is held up with no charge and more for a full one, how far
/// before its ship it stands, and how big it is with no charge and more for a
/// full one.
const MIRROR_TIME: (f32, f32) = (0.7, 0.6);
const MIRROR_AWAY: f32 = PLAYER_SIZE * 1.4;
const MIRROR_RADIUS: (f32, f32) = (30.0, 12.0);
/// How much longer a steady mirror is held up.
const MIRROR_STEADY: f32 = 1.6;
/// How much bigger a split disc's mirror is.
const MIRROR_SPLIT: f32 = 1.35;
/// How much harder and faster a shot sent back hits and flies than it came.
const MIRROR_RETURN: f32 = 3.0;
const MIRROR_FASTER: f32 = 1.4;
/// How far a beam sent back reaches, how wide it is, how much it does a second,
/// and how often it bites.
pub const MIRROR_RAY: f32 = 560.0;
pub const MIRROR_RAY_WIDTH: f32 = 20.0;
const MIRROR_RAY_DAMAGE: f32 = 140.0;
const MIRROR_BITE: f32 = 0.1;
/// How far apart the two halves of what a split disc's mirror sends back go, and
/// how much of it each does.
const MIRROR_FORK: f32 = 0.12;
const MIRROR_FORK_SHARE: f32 = 0.6;
/// How much a saw-edged mirror does to a foe touching it, a second.
const MIRROR_SAW: f32 = 90.0;

impl World {
    /// Has the ship `pilot` hold its disc up as a mirror, for longer and bigger
    /// the more `charge` it has.
    pub(crate) fn raise_mirror(&mut self, pilot: usize, charge: f32) {
        let player = &mut self.players[pilot];
        player.mirror = MIRROR_TIME.0 + MIRROR_TIME.1 * charge;
        player.mirror_size = MIRROR_RADIUS.0 + MIRROR_RADIUS.1 * charge;
        if player.loadout.has(Upgrade::SteadyMirror) {
            player.mirror *= MIRROR_STEADY;
        }
        if player.loadout.has(Upgrade::SplitDisc) {
            player.mirror_size *= MIRROR_SPLIT;
        }
    }

    /// Where the mirror of the ship `pilot` is and how big, if it holds one up.
    pub fn mirror(&self, pilot: usize) -> Option<(Vec2, f32)> {
        let player = &self.players[pilot];
        (player.mirror > 0.0 && player.alive())
            .then(|| (player.pos + from_angle(player.facing) * MIRROR_AWAY, player.mirror_size))
    }

    /// What stops beams, jets and breath: every dome, then every mirror held up.
    pub fn shields(&self) -> Vec<(Vec2, f32)> {
        let mut shields: Vec<(Vec2, f32)> = self.domes();
        shields.extend((0..self.players.len()).filter_map(|pilot: usize| self.mirror(pilot)));
        shields
    }

    /// Which ship holds up the shield `index` of [`World::shields`], if it is a
    /// mirror and not a dome.
    fn mirror_of(&self, index: usize) -> Option<usize> {
        let domes: usize = self.domes().len();
        (0..self.players.len())
            .filter(|&pilot: &usize| self.mirror(pilot).is_some())
            .nth(index.checked_sub(domes)?)
    }

    /// The beams mirrors send back: from where each one struck a mirror, the way
    /// its ship aims, as far as a wall; and whose mirror it is. A split disc's
    /// mirror sends each back in two.
    pub fn reflections(&self) -> Vec<(Vec2, Vec2, usize)> {
        let (paces, shields): (crate::pace::Paces, Vec<(Vec2, f32)>) = (self.paces(), self.shields());
        let mut rays: Vec<(Vec2, Vec2, usize)> = Vec::new();
        for (index, at) in self
            .enemies
            .iter()
            .flat_map(|e: &Enemy| e.leaning_on_domes(&paces, &shields))
        {
            let Some(pilot) = self.mirror_of(index) else { continue };
            let facing: f32 = self.players[pilot].facing;
            let forks: &[f32] = if self.players[pilot].loadout.has(Upgrade::SplitDisc) {
                &[-MIRROR_FORK, MIRROR_FORK]
            } else {
                &[0.0]
            };
            for fork in forks {
                let way: Vec2 = from_angle(facing + fork);
                rays.push((at, self.arena.raycast(at, way, MIRROR_RAY), pilot));
            }
        }
        rays
    }

    /// Runs every mirror held up: sends back each enemy shot that reaches one,
    /// burns what the beams sent back go through, grinds what touches a saw-edged
    /// one, and lowers each in time.
    pub(crate) fn step_mirrors(&mut self, dt: f32) {
        let before: f32 = self.mirror_clock;
        self.mirror_clock += dt;
        let bites: bool = (before / MIRROR_BITE).floor() != (self.mirror_clock / MIRROR_BITE).floor();
        for pilot in 0..self.players.len() {
            let Some((center, radius)) = self.mirror(pilot) else {
                self.players[pilot].mirror = 0.0;
                continue;
            };
            self.players[pilot].mirror -= dt;
            self.send_back(pilot, center, radius, dt);
            if bites && self.players[pilot].loadout.has(Upgrade::SawEdge) {
                self.grind_on_mirror(pilot, center, radius);
            }
        }
        if bites {
            for (from, to, pilot) in self.reflections() {
                self.burn_along(pilot, from, to);
            }
        }
    }

    /// Sends every enemy shot reaching the mirror of the ship `pilot`, at `center`
    /// and `radius` across, back the way the ship aims.
    fn send_back(&mut self, pilot: usize, center: Vec2, radius: f32, dt: f32) {
        let facing: f32 = self.players[pilot].facing;
        let split: bool = self.players[pilot].loadout.has(Upgrade::SplitDisc);
        let power: f32 = MIRROR_RETURN * self.damage_multiplier(pilot);
        let color = self.ship_color(pilot);
        let mut sent: Vec<Vec2> = Vec::new();
        let mut forks: Vec<Bullet> = Vec::new();
        for bullet in self
            .bullets
            .iter_mut()
            .filter(|b: &&mut Bullet| !b.friendly && !b.destroyed)
        {
            let came: Vec2 = bullet.pos - bullet.vel * dt;
            if distance_to_segment(center, came, bullet.pos) > radius + bullet.size / 2.0 {
                continue;
            }
            let speed: f32 = bullet.vel.length().max(300.0) * MIRROR_FASTER;
            let way: Vec2 = from_angle(facing);
            bullet.friendly = true;
            bullet.owner = pilot;
            bullet.seeks = false;
            bullet.pos = center + way * (radius + bullet.size / 2.0);
            bullet.vel = way * speed;
            bullet.damage *= power;
            bullet.tint = Some(color);
            bullet.struck.clear();
            if split {
                bullet.damage *= MIRROR_FORK_SHARE;
                bullet.vel = from_angle(facing - MIRROR_FORK) * speed;
                let mut twin: Bullet = bullet.clone();
                twin.vel = from_angle(facing + MIRROR_FORK) * speed;
                forks.push(twin);
            }
            sent.push(bullet.pos);
        }
        self.bullets.extend(forks);
        for spot in &sent {
            self.burst(*spot, color, 6, 200.0, 0.25, 4.0);
        }
        if !sent.is_empty() {
            self.cue(Cue::ParrySmall);
        }
    }

    /// Burns every foe the beam the ship `pilot` sent back from `from` to `to`
    /// goes through, for one bite.
    fn burn_along(&mut self, pilot: usize, from: Vec2, to: Vec2) {
        let damage: f32 = MIRROR_RAY_DAMAGE * MIRROR_BITE * self.damage_multiplier(pilot);
        let share: f32 = if self.players[pilot].loadout.has(Upgrade::SplitDisc) {
            MIRROR_FORK_SHARE
        } else {
            1.0
        };
        let hit: Vec<usize> = (0..self.enemies.len())
            .filter(|&k: &usize| {
                let foe: &Enemy = &self.enemies[k];
                !foe.illusion
                    && !foe.airborne()
                    && distance_to_segment(foe.pos, from, to) < foe.kind.stats().size / 2.0 + MIRROR_RAY_WIDTH / 2.0
            })
            .collect();
        for index in hit {
            self.damage_enemy((pilot, Some(WeaponType::Disc)), index, damage * share, from, Vec2::ZERO);
        }
    }

    /// Grinds every foe touching the saw-edged mirror of the ship `pilot`, at
    /// `center` and `radius` across, for one bite.
    fn grind_on_mirror(&mut self, pilot: usize, center: Vec2, radius: f32) {
        let damage: f32 = MIRROR_SAW * MIRROR_BITE * self.damage_multiplier(pilot);
        let touching: Vec<usize> = (0..self.enemies.len())
            .filter(|&k: &usize| {
                let foe: &Enemy = &self.enemies[k];
                !foe.illusion && (foe.pos - center).length() < radius + foe.kind.stats().size / 2.0
            })
            .collect();
        for index in touching {
            self.damage_enemy((pilot, Some(WeaponType::Disc)), index, damage, center, Vec2::ZERO);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        enemy::{EnemyKind, Guard},
        ship::Ship,
        world::tests::{DT, add_enemy, world_with},
    };

    /// A sentinel at `(600, 600)` aiming right, its mirror up, with these fusions.
    fn mirrored(fusions: &[Upgrade]) -> World {
        let mut world: World = world_with(Ship::Sentinel);
        world.enemies.clear();
        world.arena = crate::arena::Arena::open();
        world.players[0].pos = Vec2::new(600.0, 600.0);
        world.players[0].facing = 0.0;
        for fusion in fusions {
            world.players[0].loadout.grant(*fusion);
        }
        world.raise_mirror(0, 1.0);
        world
    }

    fn hold(world: &mut World, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            world.players[0].pos = Vec2::new(600.0, 600.0);
            world.players[0].facing = 0.0;
            world.step_combat(DT, false);
        }
    }

    #[test]
    fn a_mirror_sends_every_shot_back_the_way_its_ship_aims_harder_and_lowers_in_time() {
        let mut world: World = mirrored(&[]);
        for k in 0..5 {
            let from: Vec2 = Vec2::new(600.0, 600.0) + from_angle(-0.8 + 0.4 * k as f32) * 260.0;
            let mut shot: Bullet = Bullet::hostile(from, (Vec2::new(650.0, 600.0) - from).normalise() * 300.0, 10.0);
            (shot.seeks, shot.life, shot.max_life) = (k == 0, 10.0, 10.0);
            world.bullets.push(shot);
        }
        hold(&mut world, 1.0);
        assert!(!world.bullets.is_empty());
        for shot in &world.bullets {
            assert!(shot.friendly && shot.vel.x > 0.0 && shot.vel.y.abs() < 1e-3 && shot.damage > 10.0);
        }
        assert_eq!(world.players[0].health, world.players[0].loadout.max_health());
        hold(&mut world, 1.0);
        assert!(world.mirror(0).is_none());
    }

    #[test]
    fn a_mirror_stops_a_beam_and_sends_it_on_the_way_its_ship_aims_burning_what_it_meets() {
        let mut world: World = mirrored(&[]);
        add_enemy(&mut world, EnemyKind::Warden, Vec2::new(600.0, 900.0));
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(900.0, 620.0));
        let boss: &mut Enemy = &mut world.enemies[0];
        (boss.guard, boss.beam_rest, boss.stun) = (Some(Guard::Armor), 0.0, 99.0);
        boss.attacks.clear();
        let aim: f32 = std::f32::consts::FRAC_PI_2 * 3.0;
        boss.turn = aim - boss.beams()[0];
        world.enemies[1].stun = 99.0;
        let health: f32 = world.enemies[1].health;
        let rays: Vec<(Vec2, Vec2, usize)> = world.reflections();
        assert_eq!(rays.len(), 1);
        assert!(rays[0].1.x > rays[0].0.x + 300.0 && (rays[0].1.y - rays[0].0.y).abs() < 1.0);
        hold(&mut world, 0.3);
        assert!(world.enemies[1].health < health);
        assert_eq!(world.players[0].health, world.players[0].loadout.max_health());
    }

    #[test]
    fn a_split_mirror_sends_everything_back_in_two_and_a_saw_edged_one_grinds_what_touches_it() {
        let mut world: World = mirrored(&[Upgrade::SplitDisc]);
        world
            .bullets
            .push(Bullet::hostile(Vec2::new(850.0, 600.0), Vec2::X * -300.0, 10.0));
        hold(&mut world, 0.6);
        assert_eq!(world.bullets.iter().filter(|b: &&Bullet| b.friendly).count(), 2);

        let mut world: World = mirrored(&[Upgrade::SawEdge]);
        add_enemy(&mut world, EnemyKind::Behemoth, Vec2::new(600.0 + MIRROR_AWAY + 30.0, 600.0));
        world.enemies[0].stun = 99.0;
        let health: f32 = world.enemies[0].health;
        hold(&mut world, 0.3);
        assert!(world.enemies[0].health < health);
    }

    #[test]
    fn a_steady_mirror_stays_up_longer() {
        let lasts = |tricks: &[Upgrade]| -> f32 {
            let mut world: World = mirrored(tricks);
            let mut seconds: f32 = 0.0;
            while world.mirror(0).is_some() {
                world.step_combat(DT, false);
                seconds += DT;
            }
            seconds
        };
        let (plain, steady): (f32, f32) = (lasts(&[]), lasts(&[Upgrade::SteadyMirror]));
        assert!((steady / plain - MIRROR_STEADY).abs() < 0.05, "{plain} {steady}");
    }
}
