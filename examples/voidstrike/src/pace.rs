//! Where time runs slow: inside the fields ships hold up. Whatever can hurt a ship
//! takes longer to in there, and hurts as much once it does.

use redixel::prelude::Vec2;

use crate::{
    common::{HURT_INVULNERABILITY, Rgb, distance_to_segment, from_angle},
    device::{Device, DeviceKind},
    enemy::Enemy,
    world::{Blast, Player, World},
};

/// How fast time runs in a field for enemies, their shots and what is about to
/// strike, and for bosses and what is too big to fit in one; and in a field that
/// all but stops it.
const SLOW: f32 = 0.35;
const SLOW_BIG: f32 = 0.5;
const STOPPED: f32 = 0.12;
const STOPPED_BIG: f32 = 0.3;

/// How long what blows up in a field takes to open up.
pub const OPENING: f32 = 0.5;

/// How fast the light of a beam goes, as far as how far behind it falls in a
/// field: out of every field it is all along it at once. The longest it is held
/// back, how fast what was held back catches up once nothing holds it back
/// any more, in seconds a second, and how long the pieces a bent beam is made of.
const LIGHT: f32 = 500.0;
const MOST_LATE: f32 = 3.0;
pub const CATCH_UP: f32 = 1.0;
const ROUNDING: f32 = 15.0;
const BEND_PIECE: f32 = 12.0;

/// The fields held up.
#[derive(Debug, Clone, Default)]
pub struct Paces(Vec<Field>);

/// Where a field held up is, how far it reaches, whether it all but stops time,
/// and how long it has been up.
pub type Field = (Vec2, f32, bool, f32);

impl Paces {
    pub fn of(devices: &[Device]) -> Self {
        Self(
            devices
                .iter()
                .filter(|d: &&Device| d.kind == DeviceKind::Field)
                .map(|d: &Device| (d.pos, d.reach, d.stops, d.held))
                .collect(),
        )
    }

    /// How much longer than usual a beam's light takes at `pos`, for each pixel it
    /// goes.
    fn holding_back(&self, pos: Vec2) -> f32 {
        self.0
            .iter()
            .filter(|(center, reach, _, _): &&Field| (pos - *center).length() < *reach)
            .map(|&(_, _, stops, _): &Field| 1.0 / if stops { STOPPED_BIG } else { SLOW_BIG } - 1.0)
            .fold(0.0, f32::max)
    }

    /// The slowest of `speeds`, usual and all but stopped, of the fields within
    /// `margin` of `pos`, or the usual speed of time if there is none.
    fn slowest(&self, pos: Vec2, margin: f32, speeds: (f32, f32)) -> f32 {
        self.0
            .iter()
            .filter(|(center, reach, _, _): &&Field| (pos - *center).length() < reach + margin)
            .map(|&(_, _, stops, _): &Field| if stops { speeds.1 } else { speeds.0 })
            .fold(1.0, f32::min)
    }

    /// How fast time runs at `pos`, for anything small.
    pub fn at(&self, pos: Vec2) -> f32 {
        self.slowest(pos, 0.0, (SLOW, STOPPED))
    }

    /// How fast it does there for something big, or that never ends.
    pub fn at_big(&self, pos: Vec2) -> f32 {
        self.slowest(pos, 0.0, (SLOW_BIG, STOPPED_BIG))
    }

    /// How fast it does for an enemy, a boss being in as soon as any of it is.
    pub fn around(&self, enemy: &Enemy) -> f32 {
        if enemy.kind.is_boss() {
            self.slowest(enemy.pos, enemy.kind.stats().size / 2.0, (SLOW_BIG, STOPPED_BIG))
        } else {
            self.at(enemy.pos)
        }
    }

    /// How fast it does for something stretching from `from` to `to`.
    pub fn along(&self, from: Vec2, to: Vec2) -> f32 {
        self.0
            .iter()
            .filter(|(center, reach, _, _): &&Field| distance_to_segment(*center, from, to) < *reach)
            .map(|&(_, _, stops, _): &Field| if stops { STOPPED_BIG } else { SLOW_BIG })
            .fold(1.0, f32::min)
    }

    /// How fast it does for a ring `reach` across from `from`, where it goes
    /// through a field.
    pub fn ring(&self, from: Vec2, reach: f32) -> f32 {
        self.0
            .iter()
            .filter(|(center, size, _, _): &&Field| ((*center - from).length() - reach).abs() < *size)
            .map(|&(_, _, stops, _): &Field| if stops { STOPPED_BIG } else { SLOW_BIG })
            .fold(1.0, f32::min)
    }

    /// How long the light of a beam from `from`, `length` long, is held back at
    /// each piece of the way, whose light that left `late` seconds ago was
    /// pointing at `angle(late)` and which was last held back as long as `kept`
    /// says: nothing out of every field, more and more the further it goes
    /// through one, its light taking longer there, and never longer than a field
    /// has been up, so a beam bends only as far as it has turned since.
    pub fn lateness(&self, from: Vec2, length: f32, angle: impl Fn(f32) -> f32, kept: &[f32]) -> Vec<f32> {
        let pieces: usize = (length / BEND_PIECE).ceil() as usize;
        let mut late: Vec<f32> = vec![0.0; pieces + 1];
        let most: f32 = self
            .0
            .iter()
            .map(|&(_, _, _, held): &Field| held)
            .fold(0.0, f32::max)
            .min(MOST_LATE);
        if self.0.is_empty() {
            return late;
        }
        for k in 0..pieces {
            let away: f32 = k as f32 * BEND_PIECE;
            let shown: f32 = late[k].max(kept.get(k).copied().unwrap_or(0.0));
            let here: Vec2 = from + from_angle(angle(shown)) * away;
            let step: f32 = BEND_PIECE.min(length - away);
            late[k + 1] = (late[k] + step * self.holding_back(here) / LIGHT).min(most);
        }
        late
    }

    /// The way a beam goes from `from`, between `start` and `end` away, whose light
    /// that left `late` seconds ago was pointing at `angle(late)`, held back as
    /// long as `kept` says at each piece of the way: straight where it is not
    /// held back at all, and bent behind the way it turns where it is.
    pub fn path(from: Vec2, (start, end): (f32, f32), angle: impl Fn(f32) -> f32, kept: &[f32]) -> Vec<Vec2> {
        let reach = |late: f32, away: f32| -> Vec2 { from + from_angle(angle(late)) * away };
        let late = |away: f32| -> f32 { kept.get((away / BEND_PIECE).round() as usize).copied().unwrap_or(0.0) };
        let mut path: Vec<Vec2> = vec![reach(late(start), start)];
        if kept.iter().all(|k: &f32| *k <= 0.0) {
            path.push(reach(0.0, end));
            return path;
        }
        let mut away: f32 = (start / BEND_PIECE).floor() * BEND_PIECE;
        while away < end {
            away = (away + BEND_PIECE).min(end);
            path.push(reach(late(away), away));
        }
        path
    }
}

/// Moves what a beam's light was held back towards how long it is held back now.
/// Where that is longer, it grows by no more than `dt`, as light can only fall
/// behind as fast as time goes by, so a field sliding onto a beam bends it bit by
/// bit. Where it is shorter, it eases off, all of it the same share at once, the
/// most held back by `CATCH_UP` a second, so the whole beam straightens out
/// together, each piece drawn a little towards those beside it so its bends
/// round off as it does.
pub fn catch_up(kept: &mut Vec<f32>, now: &[f32], dt: f32) {
    let was: Vec<f32> = std::mem::take(kept);
    let at = |k: usize| -> f32 { was.get(k.min(was.len().saturating_sub(1))).copied().unwrap_or(0.0) };
    let most: f32 = was.iter().copied().fold(0.0, f32::max);
    let kept_share: f32 = if most > 0.0 {
        (1.0 - CATCH_UP * dt / most).max(0.0)
    } else {
        0.0
    };
    let pull: f32 = (ROUNDING * dt).min(0.5);
    *kept = now
        .iter()
        .enumerate()
        .map(|(k, late): (usize, &f32)| {
            let around: f32 = if k == 0 { 0.0 } else { (at(k - 1) + at(k + 1)) / 2.0 };
            let eased: f32 = (at(k) + (around - at(k)) * pull) * kept_share;
            if *late > eased {
                late.min(at(k).max(eased) + dt)
            } else {
                eased
            }
        })
        .collect();
}

/// What is about to open up in a field: an explosion, or a boss landing at a spot.
/// `Shown` is either, as far as a crew member's own copy of the run can tell: where
/// it is, how far it reaches and its color.
pub enum Late {
    Blast(Blast),
    Slam(Vec2),
    Shown(Vec2, f32, Rgb),
}

impl Late {
    /// Where it is about to, and how far it will reach.
    pub fn place(&self) -> (Vec2, f32) {
        match self {
            Late::Blast(blast) => (blast.pos, blast.radius),
            Late::Slam(pos) => (*pos, crate::world::SLAM_RADIUS),
            Late::Shown(pos, radius, _) => (*pos, *radius),
        }
    }

    pub fn color(&self) -> Rgb {
        match self {
            Late::Blast(blast) => blast.color,
            Late::Slam(_) => crate::world::DUST,
            Late::Shown(_, _, color) => *color,
        }
    }
}

impl World {
    /// Where time runs slow right now.
    pub fn paces(&self) -> Paces {
        Paces::of(&self.devices)
    }

    /// Has every beam and jet bend as far as the fields it goes through hold its
    /// light back, and straighten out again no faster than it can catch up.
    pub(crate) fn step_bends(&mut self, dt: f32) {
        let paces: Paces = self.paces();
        for enemy in &mut self.enemies {
            enemy.step_bends(&paces, dt);
        }
    }

    /// Hurts a ship with something that goes on hurting it for as long as it is
    /// in reach. Where time runs slow, at `pace`, its turns come around as much
    /// later; only its own do, so that whatever else lands meanwhile still hurts.
    pub(crate) fn scorch(&mut self, pilot: usize, damage: f32, pace: f32) {
        if pace >= 1.0 {
            self.hurt_player(pilot, damage);
            return;
        }
        if self.players[pilot].scorched <= 0.0 && self.hurt_player(pilot, damage) {
            let player: &mut Player = &mut self.players[pilot];
            player.scorched = HURT_INVULNERABILITY / pace;
        }
    }

    /// Opens up what has been about to for long enough.
    pub(crate) fn step_late(&mut self, dt: f32) {
        for late in &mut self.late {
            late.0 -= dt;
        }
        let due: Vec<(f32, Late)> = self.late.extract_if(.., |l: &mut (f32, Late)| l.0 <= 0.0).collect();
        for (_, late) in due {
            match late {
                Late::Blast(blast) => self.explode(&blast),
                Late::Slam(pos) => self.slam(pos),
                Late::Shown(..) => {}
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        arena::{Arena, center},
        boss::{Attack, CLOUD_LIFE, CLOUD_RADIUS, Cast, Cloud, SHELL_FLIGHT, Shell},
        common::ASTEROID_WARNING,
        effects::Burn,
        enemy::{EnemyKind, Guard},
        ship::Ship,
        weapon::Bullet,
        world::{
            Asteroid, Hazard, PlayerInput, Strike,
            tests::{DT, add_enemy},
        },
    };

    /// Everything there is that hurts a ship.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub(crate) enum Danger {
        Touch,
        BossTouch,
        Beam,
        Shot,
        Seeker,
        Meteor,
        Mine,
        Struck(Strike),
        Blown,
        Slammed,
        Canister,
        Gas,
        Jet,
        Fire,
        Hole,
    }

    pub(crate) const DANGERS: [Danger; 17] = [
        Danger::Touch,
        Danger::BossTouch,
        Danger::Beam,
        Danger::Shot,
        Danger::Seeker,
        Danger::Meteor,
        Danger::Mine,
        Danger::Struck(Strike::Bolt),
        Danger::Struck(Strike::Rift),
        Danger::Struck(Strike::Exhaust),
        Danger::Blown,
        Danger::Slammed,
        Danger::Canister,
        Danger::Gas,
        Danger::Jet,
        Danger::Fire,
        Danger::Hole,
    ];

    /// What of [`DANGERS`] each boss's move hurts with. A new move has to be
    /// given one here, and with it a place in a field.
    fn danger_of(attack: Attack) -> Option<Danger> {
        match attack {
            Attack::Miasma => Some(Danger::Canister),
            Attack::Pull | Attack::Dive | Attack::Coil => Some(Danger::Blown),
            Attack::Cataclysm => Some(Danger::Fire),
            Attack::Spiral | Attack::Breath => Some(Danger::Jet),
            Attack::Barrage => Some(Danger::Shot),
            Attack::Seekers => Some(Danger::Seeker),
            Attack::Slam => Some(Danger::Slammed),
            Attack::Rifts => Some(Danger::Struck(Strike::Rift)),
            Attack::Minefield => Some(Danger::Mine),
            Attack::Clones | Attack::Walls => None,
        }
    }

    /// A boss that stays put, `away` from the middle of the map.
    fn plant(world: &mut World, kind: EnemyKind, away: Vec2) {
        add_enemy(world, kind, center() + away);
        let boss: &mut Enemy = world.enemies.last_mut().unwrap();
        (boss.pos, boss.guard) = (center() + away, None);
        boss.attacks.clear();
    }

    /// When a ship in the middle of the map is hurt by `danger`, and how badly,
    /// twice if that goes on, in a field held up or without one.
    fn hurt_by(danger: Danger, field: bool) -> Vec<(f32, f32)> {
        let hits: Vec<(f32, f32)> = exposed(danger, (Ship::Chrono, field), 600).0;
        assert!(!hits.is_empty(), "{danger:?} never hurt");
        hits
    }

    /// When a `ship` in the middle of the map, using its ability or not, is hurt
    /// by `danger` within `steps`, and how badly, twice if that goes on; and the
    /// run after.
    pub(crate) fn exposed(danger: Danger, (ship, field): (Ship, bool), steps: usize) -> (Vec<(f32, f32)>, World) {
        let mut world: World = World::sandbox(6, ship);
        world.arena = Arena::open();
        world.demo = false;
        plant(&mut world, EnemyKind::Behemoth, Vec2::new(-1200.0, -650.0));
        world.enemies[0].stun = 1e6;
        let input: PlayerInput = PlayerInput {
            ability: field,
            ..PlayerInput::default()
        };
        let still = |world: &mut World| {
            let player: &mut Player = &mut world.players[0];
            (player.pos, player.energy) = (center(), 1.0);
            player.health = player.loadout.max_health();
            world.enemies[0].pos = center() + Vec2::new(-1200.0, -650.0);
        };
        for _ in 0..20 {
            still(&mut world);
            world.step(DT, &input);
        }

        let shot: Bullet = Bullet::hostile(center() + Vec2::X * 200.0, -Vec2::X * 300.0, 10.0);
        let hazard = |strike: Strike| -> Hazard {
            Hazard {
                pos: center(),
                timer: 1.0,
                lead: 1.0,
                radius: 90.0,
                damage: (10.0, 0.0),
                strike,
            }
        };
        match danger {
            Danger::Touch => plant(&mut world, EnemyKind::Skitter, Vec2::ZERO),
            Danger::BossTouch => plant(&mut world, EnemyKind::Overlord, Vec2::ZERO),
            Danger::Beam => {
                plant(&mut world, EnemyKind::Warden, Vec2::X * 200.0);
                let boss: &mut Enemy = world.enemies.last_mut().unwrap();
                (boss.guard, boss.phase, boss.beam_rest, boss.strafe) = (Some(Guard::Armor), 3, 0.0, 0.0);
            }
            Danger::Shot => world.bullets.push(shot),
            Danger::Seeker => world.bullets.push(Bullet { seeks: true, ..shot }),
            Danger::Meteor => world.asteroids.push(Asteroid {
                pos:   center(),
                timer: ASTEROID_WARNING,
            }),
            Danger::Mine => world.mines.push(center()),
            Danger::Struck(strike) => world.hazards.push(hazard(strike)),
            Danger::Blown => world.blasts.push(Blast {
                pos:           center() + Vec2::X * 40.0,
                radius:        120.0,
                enemy_damage:  0.0,
                player_damage: 10.0,
                color:         (255, 255, 255),
                owner:         None,
                burn:          Burn::Goo,
                weapon:        None,
                heavy:         false,
            }),
            Danger::Slammed => world.land_move(0, center(), Attack::Slam),
            Danger::Canister => world.shells.push(Shell {
                from:   center() + Vec2::X * 150.0,
                to:     center(),
                left:   SHELL_FLIGHT,
                flight: SHELL_FLIGHT,
            }),
            Danger::Gas => world.clouds.push(Cloud {
                pos:    center(),
                radius: CLOUD_RADIUS,
                life:   CLOUD_LIFE,
                anchor: u32::MAX,
            }),
            Danger::Jet => {
                plant(&mut world, EnemyKind::Overlord, Vec2::X * 150.0);
                let mut cast: Cast = Cast::new(Attack::Spiral, std::f32::consts::PI);
                (cast.active, cast.left) = (true, 3.0);
                world.enemies.last_mut().unwrap().cast = Some(cast);
            }
            Danger::Fire => world.sweeps.push((center() + Vec2::X * 500.0, 100.0)),
            Danger::Hole => world.hole = Some(center()),
        }

        let lost: f32 = world.players[0].loadout.max_health() - world.players[0].health;
        let mut hits: Vec<(f32, f32)> = (lost > 0.01).then_some((0.0, lost)).into_iter().collect();
        for step in 0..steps {
            still(&mut world);
            let full: f32 = world.players[0].health;
            for enemy in world.enemies.iter_mut().skip(1) {
                let toward: Vec2 = center() - enemy.pos;
                match danger {
                    Danger::Beam | Danger::Jet if !enemy.kind.is_boss() => {}
                    Danger::Beam => enemy.turn = toward.y.atan2(toward.x) - enemy.beams()[0],
                    Danger::Jet => {
                        let mut cast: Cast = Cast::new(Attack::Spiral, toward.y.atan2(toward.x));
                        (cast.active, cast.left) = (true, Attack::Spiral.timing().1 - 0.5);
                        cast.facing -= crate::boss::JET_SPIN * cast.elapsed();
                        enemy.cast = Some(cast);
                    }
                    _ => enemy.pos = center(),
                }
            }
            world.step(DT, &input);
            let lost: f32 = full - world.players[0].health;
            if lost > 0.01 {
                hits.push((step as f32 * DT, lost));
            }
            if hits.len() == 2 {
                break;
            }
        }
        (hits, world)
    }

    #[test]
    fn whatever_hurts_a_ship_takes_longer_to_in_a_field_and_hurts_as_much() {
        for danger in DANGERS {
            let usual: Vec<(f32, f32)> = hurt_by(danger, false);
            let slowed: Vec<(f32, f32)> = hurt_by(danger, true);
            let when = |hits: &[(f32, f32)]| -> f32 {
                match danger {
                    Danger::Touch | Danger::BossTouch | Danger::Beam | Danger::Gas | Danger::Jet | Danger::Hole => {
                        hits[1].0 - hits[0].0
                    }
                    _ => hits[0].0,
                }
            };
            let (before, after): (f32, f32) = (when(&usual), when(&slowed));
            assert!(
                after > before * 1.3 && after > before + 0.2,
                "{danger:?}: {before} then {after}"
            );
            assert!((usual[0].1 - slowed[0].1).abs() < 0.01, "{danger:?}: {usual:?} then {slowed:?}");
        }
        for attack in Attack::ALL {
            assert!(danger_of(attack).is_none_or(|d: Danger| DANGERS.contains(&d)), "{attack:?}");
        }
    }

    #[test]
    fn another_thing_still_hurts_between_two_turns_of_one_that_goes_on() {
        let mut world: World = World::sandbox(6, Ship::Chrono);
        world.demo = false;
        world.players[0].invulnerable = 0.0;
        let full: f32 = world.players[0].health;
        world.scorch(0, 5.0, 0.5);
        let once: f32 = world.players[0].health;
        assert!(once < full);
        world.players[0].invulnerable = 0.0;
        world.scorch(0, 5.0, 0.5);
        assert_eq!(world.players[0].health, once);
        assert!(world.hurt_player(0, 5.0));
    }

    #[test]
    fn time_runs_as_usual_out_of_every_field_and_slower_the_smaller_in_one() {
        let field: Paces = Paces(vec![(Vec2::ZERO, 200.0, false, 10.0), (Vec2::X * 1000.0, 200.0, true, 10.0)]);
        assert_eq!((field.at(Vec2::Y * 300.0), field.at_big(Vec2::Y * 300.0)), (1.0, 1.0));
        assert!(field.at(Vec2::ZERO) < field.at_big(Vec2::ZERO));
        assert!(field.at(Vec2::X * 1000.0) < field.at(Vec2::ZERO));
        assert!(field.along(Vec2::new(-500.0, 100.0), Vec2::new(500.0, 100.0)) < 1.0);
        assert_eq!(field.along(Vec2::new(-500.0, 300.0), Vec2::new(500.0, 300.0)), 1.0);
        assert!(field.ring(Vec2::Y * 500.0, 400.0) < 1.0 && field.ring(Vec2::Y * 500.0, 100.0) == 1.0);
    }

    #[test]
    fn a_beam_goes_straight_out_of_a_field_and_bends_behind_its_turn_through_one() {
        let turning = |aim: f32| move |late: f32| -> f32 { aim - 0.5 * late };
        let bent = |field: &Paces, aim: f32| -> Vec<Vec2> {
            let late: Vec<f32> = field.lateness(Vec2::ZERO, 1000.0, turning(aim), &[]);
            Paces::path(Vec2::ZERO, (0.0, 1000.0), turning(aim), &late)
        };
        let field: Paces = Paces(vec![(Vec2::X * 400.0, 150.0, false, 10.0)]);
        assert_eq!(bent(&field, std::f32::consts::FRAC_PI_2).len(), 2);

        let path: Vec<Vec2> = bent(&field, 0.0);
        let angle = |p: &Vec2| -> f32 { p.y.atan2(p.x) };
        assert!(
            path.iter()
                .filter(|p: &&Vec2| p.x < 250.0)
                .all(|p: &Vec2| p.y.abs() < 1e-3)
        );
        let beyond: Vec<f32> = path.iter().filter(|p: &&Vec2| p.length() > 560.0).map(angle).collect();
        assert!(beyond[0] < -0.05);
        assert!(beyond.iter().all(|a: &f32| (a - beyond[0]).abs() < 1e-4));
        assert!(((*path.last().unwrap()).length() - 1000.0).abs() < 1e-2);

        let opening = |held: f32| -> f32 {
            let end: Vec2 = *bent(&Paces(vec![(Vec2::X * 400.0, 150.0, false, held)]), 0.0)
                .last()
                .unwrap();
            end.y.atan2(end.x)
        };
        assert!(opening(0.0).abs() < 1e-4);
        assert!((opening(0.3) + 0.5 * 0.3).abs() < 1e-3);
        assert!((opening(10.0) - beyond[0]).abs() < 1e-4);
    }

    #[test]
    fn a_bent_beam_straightens_out_no_faster_than_it_catches_up() {
        let field: Paces = Paces(vec![(Vec2::X * 400.0, 150.0, false, 10.0)]);
        let aim = |late: f32| -> f32 { -0.5 * late };
        let mut kept: Vec<f32> = Vec::new();
        for _ in 0..120 {
            let now: Vec<f32> = field.lateness(Vec2::ZERO, 1000.0, aim, &kept);
            catch_up(&mut kept, &now, 1.0 / 60.0);
        }
        let held: f32 = kept[kept.len() - 1];
        assert!(held > 0.1);

        let gone: Paces = Paces::default();
        for _ in 0..6 {
            let now: Vec<f32> = gone.lateness(Vec2::ZERO, 1000.0, aim, &kept);
            catch_up(&mut kept, &now, 1.0 / 60.0);
        }
        assert!((kept[kept.len() - 1] - (held - 0.1 * CATCH_UP)).abs() < 1e-4);
        for _ in 0..600 {
            catch_up(&mut kept, &[0.0; 84], 1.0 / 60.0);
        }
        assert_eq!(Paces::path(Vec2::ZERO, (0.0, 1000.0), aim, &kept).len(), 2);
    }

    #[test]
    fn a_field_sliding_onto_a_beam_bends_it_no_faster_than_time_goes_by() {
        let aim = |late: f32| -> f32 { -0.5 * late };
        let mut kept: Vec<f32> = Vec::new();
        let away: Paces = Paces(vec![(Vec2::new(400.0, 600.0), 150.0, false, 10.0)]);
        let now: Vec<f32> = away.lateness(Vec2::ZERO, 1000.0, aim, &kept);
        catch_up(&mut kept, &now, 1.0 / 60.0);
        assert!(kept.iter().all(|k: &f32| *k == 0.0));

        let onto: Paces = Paces(vec![(Vec2::X * 400.0, 150.0, false, 10.0)]);
        for step in 1..=6 {
            let now: Vec<f32> = onto.lateness(Vec2::ZERO, 1000.0, aim, &kept);
            catch_up(&mut kept, &now, 1.0 / 60.0);
            let most: f32 = kept.iter().copied().fold(0.0, f32::max);
            assert!(most <= step as f32 / 60.0 + 1e-4, "{most} after {step}");
        }
    }

    #[test]
    fn a_bent_beam_straightens_out_all_along_it_at_once() {
        let field: Paces = Paces(vec![(Vec2::X * 400.0, 150.0, false, 10.0)]);
        let aim = |late: f32| -> f32 { -0.5 * late };
        let mut kept: Vec<f32> = Vec::new();
        for _ in 0..120 {
            let now: Vec<f32> = field.lateness(Vec2::ZERO, 1000.0, aim, &kept);
            catch_up(&mut kept, &now, 1.0 / 60.0);
        }
        let bent: Vec<usize> = (0..kept.len()).filter(|k: &usize| kept[*k] > 0.0).collect();

        for _ in 0..30 {
            let before: Vec<f32> = kept.clone();
            catch_up(&mut kept, &vec![0.0; before.len()], 1.0 / 60.0);
            let end: usize = kept.len() - 1;
            assert!(kept[end] > 0.0 && kept[end] < before[end]);
            assert!(bent.iter().all(|k: &usize| kept[*k] > 0.0));
        }
    }
}
