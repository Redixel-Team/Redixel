//! Rivets an engineer's riveter and turret drive into what they hit: they stay
//! a while, in enemies, in walls or on the ground, burn or wire together if the
//! ship learnt to, prick whatever steps on them, and fly back to it, tearing
//! through what is in the way, once it calls them in.

use redixel::prelude::Vec2;

use crate::{
    common::{distance_to_segment, from_angle},
    effects::Burn,
    enemy::Enemy,
    pace::Late,
    upgrade::Upgrade,
    weapon::{Bullet, WeaponType},
    world::{Blast, Cue, World},
};

/// How long a rivet stays, how many of a ship's stay at once, and how far into
/// what it hits it sits at most.
pub const RIVET_LIFE: f32 = 6.0;
pub const MOST_RIVETS: usize = 24;
/// How long deep rivets stay instead, and how many a ship may have of them.
const DEEP_LIFE: f32 = 10.0;
const MOST_DEEP: usize = 36;
const RIVET_DEPTH: f32 = 0.35;
/// How hard a rivet on the ground pricks an enemy stepping on it, how often, and
/// how close it has to come.
const PRICK_DAMAGE: f32 = 6.0;
const PRICK_REST: f32 = 0.5;
const PRICK_REACH: f32 = 10.0;
/// How long a hot rivet keeps what it is in burning, refreshed for as long as it
/// is.
const HOT_BURN: f32 = 0.3;
/// How far apart two rivets of a ship that wires them can be and still be wired,
/// how close the ship has to be for a wire to be live, how often a wire bites,
/// how hard, and how close an enemy has to come to it.
pub const WIRE_REACH: f32 = 160.0;
const WIRE_POWER: f32 = 300.0;
const WIRE_BITE: f32 = 0.25;
const WIRE_DAMAGE: f32 = 9.0;
const WIRE_REACH_ACROSS: f32 = 6.0;
/// How far and how hard each of them blows up as it is called in, if rigged to.
const DEMOLITION: (f32, f32) = (48.0, 13.0);
/// How long after one the next goes off, from the farthest in to the ship.
const DEMOLITION_STEP: f32 = 0.03;
/// How fast called-in rivets fly back, and how hard they hit on the way.
const RECALL_SPEED: f32 = 900.0;

/// A rivet driven into something: where it is, whose it is, how much longer it
/// stays, the enemy it is in and where on it, if any, and how long until it can
/// prick again.
#[derive(Debug, Clone)]
pub struct Rivet {
    pub pos:   Vec2,
    pub owner: usize,
    pub life:  f32,
    pub host:  Option<(u32, Vec2)>,
    pub prick: f32,
}

impl World {
    /// Drives a rivet of the ship `owner` in at `pos`, into the enemy `host` if
    /// any, which is where it is and as big as it is, its oldest giving way if it
    /// has too many.
    pub(crate) fn drive_rivet(&mut self, owner: usize, pos: Vec2, host: Option<(u32, Vec2, f32)>) {
        let host: Option<(u32, Vec2)> = host.map(|(id, at, size): (u32, Vec2, f32)| {
            let gap: Vec2 = pos - at;
            (id, gap.normalise() * gap.length().min(size * RIVET_DEPTH))
        });
        let (life, most): (f32, usize) = if self.players[owner].loadout.has(Upgrade::DeepRivets) {
            (DEEP_LIFE, MOST_DEEP)
        } else {
            (RIVET_LIFE, MOST_RIVETS)
        };
        self.cue(Cue::RivetStick);
        self.rivets.push(Rivet {
            pos,
            owner,
            life,
            host,
            prick: 0.0,
        });
        let theirs: usize = self.rivets.iter().filter(|r: &&Rivet| r.owner == owner).count();
        if theirs > most
            && let Some(oldest) = self.rivets.iter().position(|r: &Rivet| r.owner == owner)
        {
            self.rivets.remove(oldest);
        }
    }

    /// Moves the rivets in enemies along with them, drops those whose enemy fell,
    /// and has them burn, prick and bite as their ships learnt.
    pub(crate) fn step_rivets(&mut self, dt: f32) {
        let mut burning: Vec<u32> = Vec::new();
        let mut pricks: Vec<(usize, usize)> = Vec::new();
        for rivet in &mut self.rivets {
            rivet.life -= dt;
            rivet.prick = (rivet.prick - dt).max(0.0);
            let hot: bool = self.players[rivet.owner].loadout.has(Upgrade::HotRivets);
            match rivet.host {
                Some((id, offset)) => match self.enemies.iter().find(|e: &&Enemy| e.id == id) {
                    Some(enemy) => {
                        rivet.pos = enemy.pos + offset;
                        if hot {
                            burning.push(id);
                        }
                    }
                    None => rivet.life = 0.0,
                },
                None if rivet.prick <= 0.0 => {
                    let stepped: Option<usize> = self.enemies.iter().position(|e: &Enemy| {
                        !e.illusion
                            && !e.barrier
                            && (e.pos - rivet.pos).length() < e.kind.stats().size / 2.0 + PRICK_REACH
                    });
                    if let Some(target) = stepped {
                        rivet.prick = PRICK_REST;
                        pricks.push((rivet.owner, target));
                    }
                }
                None => {}
            }
        }
        self.rivets.retain(|r: &Rivet| r.life > 0.0);
        for enemy in self.enemies.iter_mut().filter(|e: &&mut Enemy| burning.contains(&e.id)) {
            enemy.burn = enemy.burn.max(HOT_BURN);
        }
        for (owner, target) in pricks {
            let damage: f32 = PRICK_DAMAGE * self.damage_multiplier(owner);
            let from: Vec2 = self.enemies[target].pos;
            self.damage_enemy((owner, Some(WeaponType::Rivet)), target, damage, from, Vec2::ZERO);
        }
        self.bite_wires(dt);
    }

    /// The live wires between the rivets of each ship that wires them, those its
    /// ship is close enough to: from where to where, and whose.
    pub fn wires(&self) -> Vec<(Vec2, Vec2, usize)> {
        let mut wires: Vec<(Vec2, Vec2, usize)> = Vec::new();
        for (i, a) in self.rivets.iter().enumerate() {
            let owner: &crate::world::Player = &self.players[a.owner];
            if !owner.loadout.has(Upgrade::LiveWire) || !owner.alive() {
                continue;
            }
            for b in self.rivets[i + 1..].iter().filter(|b: &&Rivet| b.owner == a.owner) {
                let near: bool = distance_to_segment(owner.pos, a.pos, b.pos) < WIRE_POWER;
                if near && (a.pos - b.pos).length() < WIRE_REACH {
                    wires.push((a.pos, b.pos, a.owner));
                }
            }
        }
        wires
    }

    /// Has the wires bite whatever enemy is across one, every so often.
    fn bite_wires(&mut self, dt: f32) {
        let before: f32 = self.wire_clock;
        self.wire_clock += dt;
        if (before / WIRE_BITE).floor() == (self.wire_clock / WIRE_BITE).floor() {
            return;
        }
        let mut bitten: Vec<(usize, usize)> = Vec::new();
        for (from, to, owner) in self.wires() {
            for (index, enemy) in self.enemies.iter().enumerate() {
                let across: f32 = enemy.kind.stats().size / 2.0 + WIRE_REACH_ACROSS;
                let near: bool = distance_to_segment(enemy.pos, from, to) < across;
                if near && !enemy.illusion && !enemy.barrier && !bitten.iter().any(|b: &(usize, usize)| b.1 == index) {
                    bitten.push((owner, index));
                }
            }
        }
        for (owner, target) in bitten {
            let damage: f32 = WIRE_DAMAGE * self.damage_multiplier(owner);
            let from: Vec2 = self.enemies[target].pos;
            self.damage_enemy((owner, Some(WeaponType::Rivet)), target, damage, from, Vec2::ZERO);
        }
    }

    /// Calls every rivet of the ship `pilot` within `reach` back to it: each flies
    /// home doing `damage` to whatever it goes through on the way.
    pub(crate) fn recall_rivets(&mut self, pilot: usize, reach: f32, damage: f32) {
        let ship: Vec2 = self.players[pilot].pos;
        let mut called: Vec<Rivet> = self
            .rivets
            .extract_if(.., |r: &mut Rivet| r.owner == pilot && (r.pos - ship).length() < reach)
            .collect();
        let rigged: bool = self.players[pilot].loadout.has(Upgrade::Demolition);
        called.sort_by(|a: &Rivet, b: &Rivet| (b.pos - ship).length_sq().total_cmp(&(a.pos - ship).length_sq()));
        for (k, rivet) in called.into_iter().enumerate() {
            if rigged {
                self.burst(rivet.pos, (255, 240, 170), 4, 180.0, 0.25, 4.0);
                let (radius, harm): (f32, f32) = DEMOLITION;
                let blast: Blast = Blast {
                    pos: rivet.pos,
                    radius,
                    enemy_damage: harm * self.damage_multiplier(pilot),
                    player_damage: 0.0,
                    color: WeaponType::Rivet.color(),
                    owner: Some(pilot),
                    burn: Burn::Fire,
                    weapon: Some(WeaponType::Rivet),
                    heavy: false,
                };
                let after: f32 = k as f32 * DEMOLITION_STEP;
                self.late.push((after, Late::Blast(blast)));
            }
            let home: Vec2 = (ship - rivet.pos).normalise();
            let shot: Bullet = self.forge(pilot, rivet.pos, from_angle(home.y.atan2(home.x)));
            self.bullets.push(Bullet {
                vel: home * RECALL_SPEED,
                damage,
                pierce: 99,
                back: true,
                returns: false,
                charged: true,
                life: 3.0,
                max_life: 3.0,
                ..shot
            });
        }
        let color: crate::common::Rgb = WeaponType::Rivet.color();
        self.fx.spawn_wave(ship, reach, 0.35, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        enemy::EnemyKind,
        world::tests::{DT, add_enemy, empty_world},
    };

    /// An engineer's world with a tough, still foe at `pos`, holding `fusions`.
    fn riveting(pos: Vec2, fusions: &[Upgrade]) -> World {
        let mut world: World = empty_world();
        world.enemies.clear();
        world.players[0].loadout.ship = crate::ship::Ship::Engineer;
        world.players[0].base = WeaponType::Rivet;
        for fusion in fusions {
            world.players[0].loadout.grant(*fusion);
        }
        add_enemy(&mut world, EnemyKind::Behemoth, pos);
        let foe: &mut Enemy = &mut world.enemies[0];
        (foe.health, foe.max_health, foe.stun) = (50_000.0, 50_000.0, 99.0);
        world
    }

    fn host(world: &World) -> (u32, Vec2, f32) {
        let foe: &Enemy = &world.enemies[0];
        (foe.id, foe.pos, foe.kind.stats().size)
    }

    #[test]
    fn a_rivet_goes_along_with_what_it_is_in_falls_with_it_and_gives_way_in_time() {
        let mut world: World = riveting(Vec2::new(900.0, 600.0), &[]);
        world.drive_rivet(0, Vec2::new(895.0, 600.0), Some(host(&world)));
        world.enemies[0].pos += Vec2::new(40.0, 10.0);
        world.step_rivets(DT);
        assert!((world.rivets[0].pos - Vec2::new(935.0, 610.0)).length() < 1e-3);

        world.enemies.clear();
        world.step_rivets(DT);
        assert!(world.rivets.is_empty());

        world.drive_rivet(0, Vec2::new(100.0, 100.0), None);
        for _ in 0..=(RIVET_LIFE / DT) as usize {
            world.step_rivets(DT);
        }
        assert!(world.rivets.is_empty());

        for k in 0..MOST_RIVETS + 5 {
            world.drive_rivet(0, Vec2::new(100.0 + k as f32, 100.0), None);
        }
        assert_eq!(world.rivets.len(), MOST_RIVETS);
        assert_eq!(world.rivets[0].pos.x, 105.0);

        world.rivets.clear();
        world.players[0].loadout.grant(Upgrade::DeepRivets);
        for k in 0..MOST_DEEP + 5 {
            world.drive_rivet(0, Vec2::new(100.0 + k as f32, 100.0), None);
        }
        assert_eq!(world.rivets.len(), MOST_DEEP);
        for _ in 0..=(RIVET_LIFE / DT) as usize {
            world.step_rivets(DT);
        }
        assert_eq!(world.rivets.len(), MOST_DEEP);
    }

    #[test]
    fn a_recall_calls_back_the_rivets_in_reach_through_whatever_is_in_the_way() {
        let mut world: World = riveting(Vec2::new(800.0, 600.0), &[]);
        world.players[0].pos = Vec2::new(600.0, 600.0);
        world.drive_rivet(0, Vec2::new(1000.0, 600.0), None);
        world.drive_rivet(0, Vec2::new(1600.0, 600.0), None);
        world.recall_rivets(0, 500.0, 20.0);
        assert_eq!(world.rivets.len(), 1);
        assert!(
            world
                .bullets
                .iter()
                .all(|b: &Bullet| b.back && b.weapon == WeaponType::Rivet)
        );
        for _ in 0..90 {
            world.step_combat(DT, false);
        }
        assert!(world.enemies[0].health < 50_000.0);
        assert!(world.bullets.iter().all(|b: &Bullet| b.destroyed) || world.bullets.is_empty());
    }

    #[test]
    fn demolition_blows_up_each_rivet_called_in_where_it_was() {
        let boom = |tricks: &[Upgrade]| -> f32 {
            let mut world: World = riveting(Vec2::new(900.0, 600.0), tricks);
            world.players[0].pos = Vec2::new(600.0, 600.0);
            for k in 0..4 {
                world.drive_rivet(0, Vec2::new(895.0, 590.0 + k as f32 * 5.0), Some(host(&world)));
            }
            world.recall_rivets(0, 500.0, 0.0);
            world.bullets.clear();
            for _ in 0..20 {
                world.step(DT, &crate::world::PlayerInput::default());
            }
            50_000.0
                - world
                    .enemies
                    .iter()
                    .find(|e: &&Enemy| e.max_health == 50_000.0)
                    .unwrap()
                    .health
        };
        let (plain, rigged): (f32, f32) = (boom(&[]), boom(&[Upgrade::Demolition]));
        assert!(rigged - plain >= 4.0 * DEMOLITION.1 * 0.9, "{plain} {rigged}");
    }

    #[test]
    fn rivets_burn_what_they_are_in_wire_up_and_prick_what_steps_on_them() {
        let mut world: World = riveting(Vec2::new(900.0, 600.0), &[Upgrade::HotRivets]);
        world.drive_rivet(0, Vec2::new(890.0, 600.0), Some(host(&world)));
        world.step_rivets(DT);
        assert!(world.enemies[0].burn > 0.0);

        let mut world: World = riveting(Vec2::new(900.0, 600.0), &[Upgrade::LiveWire]);
        world.drive_rivet(0, Vec2::new(900.0, 540.0), None);
        world.drive_rivet(0, Vec2::new(900.0, 660.0), None);
        world.players[0].pos = Vec2::new(900.0 + WIRE_POWER + 10.0, 600.0);
        assert!(world.wires().is_empty());
        world.players[0].pos = Vec2::new(700.0, 600.0);
        assert_eq!(world.wires().len(), 1);
        world.rivets.iter_mut().for_each(|r: &mut Rivet| r.prick = 99.0);
        for _ in 0..30 {
            world.step_rivets(DT);
        }
        assert!(world.enemies[0].health < 50_000.0);

        let mut world: World = riveting(Vec2::new(900.0, 600.0), &[]);
        world.drive_rivet(0, Vec2::new(900.0, 615.0), None);
        world.step_rivets(DT);
        assert!(world.enemies[0].health < 50_000.0);
    }
}
