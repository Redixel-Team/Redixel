use std::f32::consts::{PI, TAU};

use redixel::prelude::Vec2;

use crate::{
    arena::{Arena, FlowField, Slide},
    common::{
        ARENA_SIZE, BOSS_EVERY, ENEMY_FIRE_RANGE, MAX_ALIVE, MAX_ALIVE_SWARM, Rgb, Rng, STUN_REST, STUN_TIME,
        from_angle,
    },
};

/// How close a burster gets before lighting its fuse, and how long the fuse burns.
const FUSE_RANGE: f32 = 80.0;
const FUSE_TIME: f32 = 0.6;

/// How long a gazer's aim stays put before it fires, leaving time to dodge.
const GAZER_LOCK: f32 = 0.3;

/// How much tougher and more valuable an elite is.
const ELITE_HEALTH: f32 = 2.2;
pub const ELITE_SCORE: u32 = 3;

/// - `Skitter`: runs straight at the player.
/// - `Spitter`: keeps its distance, strafes, and shoots.
/// - `Burster`: runs in and blows up, hurting other enemies too.
/// - `Behemoth`: slow and tough, firing in fans.
/// - `Amoeba`: breaks into three `Spore`s.
/// - `Gorer`: winds up, then rams.
/// - `Gazer`: takes aim from afar, then fires a single fast shot.
/// - `Mender`: stays back and heals the others.
/// - `Overlord`, `Hive`, `Reaper`, `Warden`, `Nemesis`: bosses, which hover over
///   walls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyKind {
    Skitter,
    Spitter,
    Burster,
    Behemoth,
    Amoeba,
    Spore,
    Gorer,
    Gazer,
    Mender,
    Overlord,
    Hive,
    Reaper,
    Warden,
    Nemesis,
}

/// What an enemy is worth and how it fights, before wave scaling.
///
/// `fire_interval` of zero means it never shoots; `cost` is what it takes out
/// of a wave's budget.
pub struct EnemyStats {
    pub health:        f32,
    pub speed:         f32,
    pub size:          f32,
    pub contact:       f32,
    pub shot_damage:   f32,
    pub fire_interval: f32,
    pub score:         u32,
    pub cost:          u32,
    pub color:         Rgb,
}

const SKITTER: EnemyStats = EnemyStats {
    health:        40.0,
    speed:         290.0,
    size:          24.0,
    contact:       10.0,
    shot_damage:   0.0,
    fire_interval: 0.0,
    score:         10,
    cost:          1,
    color:         (255, 110, 110),
};

impl EnemyKind {
    pub const ALL: [EnemyKind; 14] = [
        EnemyKind::Skitter,
        EnemyKind::Spitter,
        EnemyKind::Burster,
        EnemyKind::Behemoth,
        EnemyKind::Amoeba,
        EnemyKind::Spore,
        EnemyKind::Gorer,
        EnemyKind::Gazer,
        EnemyKind::Mender,
        EnemyKind::Overlord,
        EnemyKind::Hive,
        EnemyKind::Reaper,
        EnemyKind::Warden,
        EnemyKind::Nemesis,
    ];

    /// The balance table.
    pub fn stats(self) -> EnemyStats {
        match self {
            EnemyKind::Skitter => SKITTER,
            EnemyKind::Spitter => EnemyStats {
                health: 50.0,
                speed: 180.0,
                contact: 8.0,
                shot_damage: 10.0,
                fire_interval: 1.4,
                score: 20,
                cost: 2,
                color: (206, 112, 255),
                ..SKITTER
            },
            EnemyKind::Burster => EnemyStats {
                health: 30.0,
                contact: 0.0,
                score: 20,
                cost: 2,
                color: (255, 165, 70),
                ..SKITTER
            },
            EnemyKind::Behemoth => EnemyStats {
                health:        200.0,
                speed:         95.0,
                size:          36.0,
                contact:       20.0,
                shot_damage:   12.0,
                fire_interval: 2.2,
                score:         50,
                cost:          4,
                color:         (110, 205, 125),
            },
            EnemyKind::Amoeba => EnemyStats {
                health: 90.0,
                speed: 150.0,
                size: 30.0,
                contact: 12.0,
                score: 30,
                cost: 3,
                color: (90, 220, 200),
                ..SKITTER
            },
            EnemyKind::Spore => EnemyStats {
                health: 14.0,
                speed: 310.0,
                size: 18.0,
                contact: 6.0,
                score: 5,
                cost: 0,
                color: (120, 240, 220),
                ..SKITTER
            },
            EnemyKind::Gorer => EnemyStats {
                health: 70.0,
                speed: 170.0,
                size: 30.0,
                contact: 18.0,
                score: 30,
                cost: 3,
                color: (255, 90, 60),
                ..SKITTER
            },
            EnemyKind::Gazer => EnemyStats {
                health: 45.0,
                speed: 150.0,
                contact: 6.0,
                shot_damage: 24.0,
                score: 35,
                cost: 3,
                color: (235, 225, 110),
                ..SKITTER
            },
            EnemyKind::Mender => EnemyStats {
                health: 60.0,
                speed: 190.0,
                contact: 5.0,
                score: 40,
                cost: 3,
                color: (190, 245, 210),
                ..SKITTER
            },
            EnemyKind::Overlord => EnemyStats {
                health:        1200.0,
                speed:         130.0,
                size:          76.0,
                contact:       25.0,
                shot_damage:   12.0,
                fire_interval: 1.3,
                score:         500,
                cost:          0,
                color:         (255, 80, 140),
            },
            EnemyKind::Hive => EnemyStats {
                health:        1400.0,
                speed:         90.0,
                size:          84.0,
                contact:       25.0,
                shot_damage:   9.0,
                fire_interval: 0.16,
                score:         700,
                cost:          0,
                color:         (190, 220, 60),
            },
            EnemyKind::Reaper => EnemyStats {
                health:        1300.0,
                speed:         150.0,
                size:          72.0,
                contact:       28.0,
                shot_damage:   12.0,
                fire_interval: 1.1,
                score:         900,
                cost:          0,
                color:         (150, 130, 255),
            },
            EnemyKind::Warden => EnemyStats {
                health:        1700.0,
                speed:         70.0,
                size:          78.0,
                contact:       25.0,
                shot_damage:   10.0,
                fire_interval: 0.42,
                score:         1200,
                cost:          0,
                color:         (255, 200, 70),
            },
            EnemyKind::Nemesis => EnemyStats {
                health:        2600.0,
                speed:         140.0,
                size:          84.0,
                contact:       30.0,
                shot_damage:   12.0,
                fire_interval: 0.9,
                score:         3000,
                cost:          0,
                color:         (255, 60, 90),
            },
        }
    }

    pub fn is_boss(self) -> bool {
        self as usize >= EnemyKind::Overlord as usize
    }

    /// The boss that ends `wave`, if one does.
    fn boss_of(wave: u32) -> Option<EnemyKind> {
        let bosses: &[EnemyKind] = &Self::ALL[EnemyKind::Overlord as usize..];
        (wave > 0 && wave.is_multiple_of(BOSS_EVERY)).then(|| bosses[(wave / BOSS_EVERY - 1) as usize % bosses.len()])
    }

    /// The special move it makes: how close it has to be, how long it winds up,
    /// and how long it rests afterwards.
    fn special(self) -> Option<(f32, f32, f32)> {
        match self {
            EnemyKind::Gorer => Some((430.0, 0.6, 1.6)),
            EnemyKind::Gazer => Some((ENEMY_FIRE_RANGE, 1.1, 1.8)),
            EnemyKind::Reaper => Some((600.0, 0.7, 2.6)),
            EnemyKind::Nemesis => Some((700.0, 0.6, 2.2)),
            _ => None,
        }
    }
}

/// What an enemy is in the middle of, and for how much longer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Roam,
    Windup(f32),
    Rush(f32),
}

/// What an enemy did this step beyond moving: the velocities of the bullets it
/// fired, what it called in, and whether it healed the others.
#[derive(Default)]
pub struct Intent {
    pub shots:   Vec<Vec2>,
    pub summons: Vec<EnemyKind>,
    pub heals:   bool,
}

pub struct Enemy {
    pub id:         u32,
    pub kind:       EnemyKind,
    pub pos:        Vec2,
    pub vel:        Vec2,
    pub health:     f32,
    pub max_health: f32,
    pub flash:      f32,
    pub burn:       f32,
    pub chill:      f32,
    pub stun:       f32,
    pub fuse:       Option<f32>,
    pub elite:      bool,
    pub mode:       Mode,
    pub aim:        Vec2,
    strafe:         f32,
    fire_timer:     f32,
    special_timer:  f32,
    summon_timer:   f32,
    stun_rest:      f32,
    volley:         u32,
    summoned:       bool,
}

impl Enemy {
    /// Spawns an enemy with its health scaled for `wave`.
    pub fn new(id: u32, kind: EnemyKind, pos: Vec2, wave: u32, rng: &mut Rng) -> Self {
        let stats: EnemyStats = kind.stats();
        let health: f32 = stats.health * (1.0 + 0.1 * wave.saturating_sub(1) as f32);

        Self {
            id,
            kind,
            pos,
            vel: Vec2::ZERO,
            health,
            max_health: health,
            flash: 0.0,
            burn: 0.0,
            chill: 0.0,
            stun: 0.0,
            fuse: None,
            elite: false,
            mode: Mode::Roam,
            aim: Vec2::X,
            strafe: if rng.unit() < 0.5 { 1.0 } else { -1.0 },
            fire_timer: stats.fire_interval * (0.5 + rng.unit() * 0.5),
            special_timer: 1.0 + rng.unit(),
            summon_timer: 1.5 + rng.unit(),
            stun_rest: 0.0,
            volley: 0,
            summoned: false,
        }
    }

    /// Makes it an elite.
    pub fn promote(&mut self) {
        self.elite = true;
        self.max_health *= ELITE_HEALTH;
        self.health = self.max_health;
    }

    /// Stops it for a moment, unless it is a boss or was just stopped.
    pub fn freeze(&mut self) {
        if !self.kind.is_boss() && self.stun_rest <= 0.0 {
            self.stun = STUN_TIME;
            self.stun_rest = STUN_REST;
        }
    }

    /// How far into the fight the final boss is, from 1 to 3.
    fn phase(&self) -> u32 {
        3 - ((self.health / self.max_health * 3.0) as u32).min(2)
    }

    /// Whether a burster's fuse has burned out.
    pub fn detonated(&self) -> bool {
        self.fuse.is_some_and(|fuse: f32| fuse <= 0.0)
    }

    /// Moves by `delta`: sliding along walls, or over them for a boss.
    pub fn shift(&mut self, arena: &Arena, delta: Vec2) {
        let size: f32 = self.kind.stats().size;

        if self.kind.is_boss() {
            let margin: Vec2 = Vec2::splat(size / 2.0);
            self.pos = (self.pos + delta).max(margin).min(ARENA_SIZE - margin);
            return;
        }

        let slide: Slide = arena.slide(self.pos, size, delta);
        self.pos = slide.pos;
    }

    /// Runs the AI for one step against a player at `target`.
    pub fn step(&mut self, dt: f32, target: Vec2, arena: &Arena, flow: &FlowField) -> Intent {
        let stats: EnemyStats = self.kind.stats();
        let to_target: Vec2 = target - self.pos;
        let toward: Vec2 = to_target.normalise();
        let distance: f32 = to_target.length();
        let clear: bool = self.kind.is_boss() || arena.clear_path(self.pos, target, stats.size);
        let mut intent: Intent = Intent::default();

        self.flash = (self.flash - dt).max(0.0);
        self.burn = (self.burn - dt).max(0.0);
        self.chill = (self.chill - dt).max(0.0);
        self.stun_rest = (self.stun_rest - dt).max(0.0);
        if self.stun > 0.0 {
            self.stun -= dt;
            self.vel = Vec2::ZERO;
            return intent;
        }

        self.step_fuse(dt, clear && distance < FUSE_RANGE);
        self.step_special(dt, toward, clear, distance, &mut intent);

        let heading: Vec2 = match self.kind {
            EnemyKind::Spitter if clear => self.orbit(toward, distance, 240.0),
            EnemyKind::Gazer if clear => self.orbit(toward, distance, 520.0),
            EnemyKind::Mender if clear => self.orbit(toward, distance, 420.0),
            kind if kind.is_boss() => self.orbit(toward, distance, 280.0),
            _ if clear || !flow.is_stale(self.pos) => toward,
            _ => flow.direction(self.pos),
        };

        self.vel = match self.mode {
            Mode::Rush(_) => self.aim * 820.0,
            Mode::Windup(_) => self.vel.lerp(Vec2::ZERO, (dt * 8.0).min(1.0)),
            Mode::Roam => {
                let lit: f32 = if self.fuse.is_some() { 0.4 } else { 1.0 };
                let chilled: f32 = match self.chill > 0.0 {
                    true if self.kind.is_boss() => 0.75,
                    true => 0.45,
                    false => 1.0,
                };
                let speed: f32 = stats.speed * lit * chilled;
                self.vel.lerp(heading * speed, (dt * 8.0).min(1.0))
            }
        };
        self.shift(arena, self.vel * dt);

        if self.mode == Mode::Roam {
            self.fire(dt, target, arena, &stats, &mut intent);
        }
        self.summon(dt, &mut intent);
        intent
    }

    fn step_fuse(&mut self, dt: f32, in_reach: bool) {
        if self.kind != EnemyKind::Burster {
            return;
        }

        if self.fuse.is_none() && in_reach {
            self.fuse = Some(FUSE_TIME);
        }
        if let Some(fuse) = &mut self.fuse {
            *fuse -= dt;
        }
    }

    /// Runs the ramming and sniping moves: wind up, act, rest.
    fn step_special(&mut self, dt: f32, toward: Vec2, clear: bool, distance: f32, intent: &mut Intent) {
        let Some((range, windup, rest)) = self.kind.special() else {
            return;
        };
        if self.kind == EnemyKind::Nemesis && self.phase() == 1 {
            return;
        }

        self.mode = match self.mode {
            Mode::Roam => {
                self.special_timer -= dt;
                if self.special_timer <= 0.0 && clear && distance < range {
                    self.aim = toward;
                    Mode::Windup(windup)
                } else {
                    Mode::Roam
                }
            }
            Mode::Windup(left) if left > dt => {
                if self.kind == EnemyKind::Gazer && left > GAZER_LOCK {
                    self.aim = toward;
                }
                Mode::Windup(left - dt)
            }
            Mode::Windup(_) => {
                self.special_timer = rest;
                if self.kind == EnemyKind::Gazer {
                    intent.shots.push(self.aim * 1100.0);
                    Mode::Roam
                } else {
                    Mode::Rush(0.5)
                }
            }
            Mode::Rush(left) if left > dt => Mode::Rush(left - dt),
            Mode::Rush(_) => {
                if self.kind.is_boss() {
                    intent.shots.extend(Self::radial(16, 0.0, 260.0));
                }
                Mode::Roam
            }
        };
    }

    /// Steers to stay about `range` away while circling.
    fn orbit(&self, toward: Vec2, distance: f32, range: f32) -> Vec2 {
        if distance > range + 40.0 {
            toward
        } else if distance < range - 40.0 {
            -toward
        } else {
            Vec2::new(-toward.y, toward.x) * self.strafe
        }
    }

    fn enraged(&self) -> bool {
        self.kind.is_boss() && self.health < self.max_health * 0.5
    }

    /// `count` shots all around, the first along `angle`.
    fn radial(count: u32, angle: f32, speed: f32) -> impl Iterator<Item = Vec2> {
        (0..count).map(move |i: u32| from_angle(angle + TAU * i as f32 / count as f32) * speed)
    }

    /// `count` shots centered on `aim`.
    fn fan(count: u32, aim: f32, spread: f32, speed: f32) -> impl Iterator<Item = Vec2> {
        (0..count).map(move |i: u32| from_angle(aim + (i as f32 - (count - 1) as f32 / 2.0) * spread) * speed)
    }

    /// Shoots once reloaded, provided the player is in range and in sight.
    fn fire(&mut self, dt: f32, target: Vec2, arena: &Arena, stats: &EnemyStats, intent: &mut Intent) {
        self.fire_timer -= dt;

        let in_range: bool = (target - self.pos).length() < ENEMY_FIRE_RANGE;
        let ready: bool = in_range && stats.fire_interval > 0.0 && self.fire_timer <= 0.0;
        let sees_target: bool = self.kind.is_boss() || arena.clear_path(self.pos, target, 10.0);
        if !ready || !sees_target {
            return;
        }

        self.fire_timer = match self.kind {
            EnemyKind::Nemesis if self.phase() == 3 => 0.16,
            _ if self.enraged() => stats.fire_interval * 0.7,
            _ => stats.fire_interval,
        };
        self.volley += 1;
        if self.kind == EnemyKind::Spitter && self.volley.is_multiple_of(3) {
            self.strafe = -self.strafe;
        }

        let aim: f32 = (target.y - self.pos.y).atan2(target.x - self.pos.x);
        match self.kind {
            EnemyKind::Spitter => intent.shots.extend(Self::fan(1, aim, 0.0, 360.0)),
            EnemyKind::Behemoth => intent.shots.extend(Self::fan(3, aim, 0.22, 320.0)),
            EnemyKind::Overlord if self.volley.is_multiple_of(2) => {
                intent.shots.extend(Self::fan(5, aim, 0.16, 400.0));
            }
            EnemyKind::Overlord => intent.shots.extend(Self::radial(18, aim, 240.0)),
            EnemyKind::Hive => intent
                .shots
                .extend(Self::radial(2, self.volley as f32 * 0.3 % PI, 230.0)),
            EnemyKind::Reaper => intent.shots.extend(Self::fan(3, aim, 0.12, 440.0)),
            EnemyKind::Warden if self.volley.is_multiple_of(6) => {
                intent.shots.extend(Self::fan(3, aim, 0.15, 420.0));
            }
            EnemyKind::Warden => intent.shots.extend(Self::radial(4, self.volley as f32 * 0.2, 250.0)),
            EnemyKind::Nemesis if self.phase() == 3 => {
                intent.shots.extend(Self::radial(3, self.volley as f32 * 0.23, 250.0));
            }
            EnemyKind::Nemesis if self.volley.is_multiple_of(2) => {
                intent.shots.extend(Self::fan(7, aim, 0.14, 380.0));
            }
            EnemyKind::Nemesis => intent.shots.extend(Self::radial(20, aim, 220.0)),
            _ => {}
        }
    }

    /// Calls in reinforcements, or for a mender heals the ones already there.
    fn summon(&mut self, dt: f32, intent: &mut Intent) {
        match self.kind {
            EnemyKind::Overlord if self.enraged() && !self.summoned => {
                self.summoned = true;
                intent.summons = vec![EnemyKind::Skitter; 4];
            }
            EnemyKind::Hive | EnemyKind::Warden | EnemyKind::Nemesis | EnemyKind::Mender => {
                self.summon_timer -= dt;
                if self.summon_timer > 0.0 {
                    return;
                }

                let hurried: f32 = if self.enraged() { 0.7 } else { 1.0 };
                let (rest, called): (f32, Vec<EnemyKind>) = match self.kind {
                    EnemyKind::Hive => (5.0, vec![EnemyKind::Spore; 3]),
                    EnemyKind::Warden => (9.0, vec![EnemyKind::Spitter, EnemyKind::Mender]),
                    EnemyKind::Nemesis if self.phase() == 3 => (7.0, vec![EnemyKind::Spore; 4]),
                    EnemyKind::Nemesis => (9.0, vec![EnemyKind::Skitter; 2]),
                    _ => (2.0, Vec::new()),
                };
                self.summon_timer = rest * hurried;
                intent.heals = self.kind == EnemyKind::Mender;
                intent.summons = called;
            }
            _ => {}
        }
    }
}

/// What sets a wave apart from the others.
///
/// - `Swarm`: a flood of small enemies.
/// - `Elite`: few enemies, but tough ones.
/// - `Asteroids`: rocks rain on everyone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveEvent {
    None,
    Swarm,
    Elite,
    Asteroids,
    Boss,
}

impl WaveEvent {
    pub fn name(self) -> Option<&'static str> {
        match self {
            WaveEvent::None => None,
            WaveEvent::Swarm => Some("SWARM"),
            WaveEvent::Elite => Some("ELITE BROOD"),
            WaveEvent::Asteroids => Some("ASTEROID STORM"),
            WaveEvent::Boss => Some("WARNING! BOSS"),
        }
    }

    /// How many enemies may be around at once.
    pub fn max_alive(self) -> usize {
        if self == WaveEvent::Swarm {
            MAX_ALIVE_SWARM
        } else {
            MAX_ALIVE
        }
    }

    fn roll(wave: u32, rng: &mut Rng) -> Self {
        if EnemyKind::boss_of(wave).is_some() {
            return WaveEvent::Boss;
        }
        if wave < 3 || rng.unit() < 0.45 {
            return WaveEvent::None;
        }

        [WaveEvent::Swarm, WaveEvent::Elite, WaveEvent::Asteroids][rng.index(3)]
    }

    fn budget(self, wave: u32) -> u32 {
        let usual: u32 = 4 + 2 * wave;
        match self {
            WaveEvent::None => usual,
            WaveEvent::Swarm => usual * 8 / 5,
            WaveEvent::Elite | WaveEvent::Boss => usual / 2,
            WaveEvent::Asteroids => usual * 4 / 5,
        }
    }
}

/// The common enemies, in the order they first appear, and the wave they do.
const UNLOCKS: [(u32, EnemyKind); 8] = [
    (1, EnemyKind::Skitter),
    (2, EnemyKind::Spitter),
    (3, EnemyKind::Burster),
    (4, EnemyKind::Gorer),
    (6, EnemyKind::Amoeba),
    (7, EnemyKind::Behemoth),
    (8, EnemyKind::Gazer),
    (9, EnemyKind::Mender),
];

/// Decides what `wave` is like and who is in it, in spawn order. Each wave
/// fields skitters and up to three other kinds, so no two feel the same, and
/// always whichever kind it introduces.
pub fn plan_wave(wave: u32, rng: &mut Rng) -> (WaveEvent, Vec<EnemyKind>) {
    let event: WaveEvent = WaveEvent::roll(wave, rng);
    let mut roster: Vec<EnemyKind> = EnemyKind::boss_of(wave).into_iter().collect();

    let mut pool: Vec<EnemyKind> = vec![EnemyKind::Skitter];
    if event == WaveEvent::Swarm {
        pool.push(EnemyKind::Burster);
    } else {
        let mut others: Vec<EnemyKind> = UNLOCKS[1..]
            .iter()
            .filter(|(first, _): &&(u32, EnemyKind)| *first <= wave)
            .map(|(_, kind): &(u32, EnemyKind)| *kind)
            .collect();
        while others.len() > 3 {
            let newest: usize = usize::from(UNLOCKS.iter().any(|(first, _): &(u32, EnemyKind)| *first == wave));
            others.remove(rng.index(others.len() - newest));
        }
        pool.extend(others);
    }

    let mut budget: u32 = event.budget(wave);
    while budget > 0 {
        let kind: EnemyKind = pool[rng.index(pool.len())];
        let cost: u32 = kind.stats().cost;
        if cost <= budget {
            budget -= cost;
            roster.push(kind);
        }
    }

    (event, roster)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_spend_their_whole_budget_and_bring_a_boss_every_fifth() {
        let mut rng: Rng = Rng::new(3);
        for wave in 1..=40 {
            let (event, roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(wave, &mut rng);
            let spent: u32 = roster.iter().map(|k: &EnemyKind| k.stats().cost).sum();
            let bosses: usize = roster.iter().filter(|k: &&EnemyKind| k.is_boss()).count();

            assert_eq!(bosses, usize::from(wave % BOSS_EVERY == 0), "wave {wave}");
            assert_eq!(spent, event.budget(wave), "wave {wave}");
        }
    }

    #[test]
    fn every_boss_of_the_game_is_a_different_one() {
        let bosses: Vec<Option<EnemyKind>> = (1..=5).map(|i: u32| EnemyKind::boss_of(i * BOSS_EVERY)).collect();
        assert_eq!(bosses.last(), Some(&Some(EnemyKind::Nemesis)));
        for (i, boss) in bosses.iter().enumerate() {
            assert!(boss.is_some_and(EnemyKind::is_boss));
            assert!(!bosses[..i].contains(boss));
        }
    }

    #[test]
    fn a_stunned_enemy_neither_moves_nor_fires_and_cannot_be_stunlocked() {
        let arena: Arena = Arena::open();
        let target: Vec2 = Vec2::new(300.0, 300.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let mut enemy: Enemy = Enemy::new(0, EnemyKind::Spitter, Vec2::new(800.0, 300.0), 1, &mut Rng::new(1));

        let mut still: u32 = 0;
        for _ in 0..600 {
            enemy.freeze();
            let before: Vec2 = enemy.pos;
            enemy.fire_timer = 0.0;
            let shots: usize = enemy.step(1.0 / 60.0, target, &arena, &flow).shots.len();
            if enemy.pos == before {
                still += 1;
                assert_eq!(shots, 0);
            }
        }
        assert!((100..300).contains(&still), "still for {still} steps");
    }

    #[test]
    fn the_final_boss_fights_in_three_phases() {
        let mut boss: Enemy = Enemy::new(0, EnemyKind::Nemesis, Vec2::ZERO, 25, &mut Rng::new(1));
        for (left, phase) in [(1.0, 1), (0.7, 1), (0.5, 2), (0.2, 3), (0.01, 3)] {
            boss.health = boss.max_health * left;
            assert_eq!(boss.phase(), phase, "at {left}");
        }
    }

    #[test]
    fn the_first_wave_is_only_skitters() {
        let (event, roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(1, &mut Rng::new(1));
        assert_eq!(event, WaveEvent::None);
        assert!(roster.iter().all(|k: &EnemyKind| *k == EnemyKind::Skitter));
    }

    #[test]
    fn every_kind_and_event_turns_up_in_a_long_run() {
        let mut rng: Rng = Rng::new(5);
        let mut kinds: Vec<EnemyKind> = vec![EnemyKind::Spore];
        let mut events: Vec<WaveEvent> = Vec::new();
        for wave in 1..=60 {
            let (event, roster): (WaveEvent, Vec<EnemyKind>) = plan_wave(wave, &mut rng);
            events.push(event);
            kinds.extend(roster);
        }

        assert!(EnemyKind::ALL.iter().all(|k: &EnemyKind| kinds.contains(k)));
        for event in [
            WaveEvent::Swarm,
            WaveEvent::Elite,
            WaveEvent::Asteroids,
            WaveEvent::Boss,
        ] {
            assert!(events.contains(&event), "{event:?}");
        }
    }

    #[test]
    fn a_spitter_holds_fire_behind_a_wall() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let target: Vec2 = Vec2::new(340.0, 190.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let mut rng: Rng = Rng::new(1);

        let mut hidden: Enemy = Enemy::new(0, EnemyKind::Spitter, Vec2::new(100.0, 190.0), 1, &mut rng);
        hidden.fire_timer = 0.0;
        assert!(hidden.step(0.016, target, &arena, &flow).shots.is_empty());

        let mut exposed: Enemy = Enemy::new(1, EnemyKind::Spitter, Vec2::new(340.0, 330.0), 1, &mut rng);
        exposed.fire_timer = 0.0;
        assert_eq!(exposed.step(0.016, target, &arena, &flow).shots.len(), 1);
    }

    #[test]
    fn nobody_fires_from_out_of_range() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let target: Vec2 = Vec2::new(60.0, 60.0);
        let flow: FlowField = FlowField::new(&arena, target);
        let pos: Vec2 = target + Vec2::X * (ENEMY_FIRE_RANGE + 50.0);

        for kind in EnemyKind::ALL {
            let mut enemy: Enemy = Enemy::new(0, kind, pos, 1, &mut Rng::new(1));
            enemy.fire_timer = 0.0;
            enemy.special_timer = 0.0;
            enemy.summon_timer = 9.0;
            assert!(enemy.step(0.016, target, &arena, &flow).shots.is_empty(), "{kind:?}");
        }
    }

    #[test]
    fn a_gazer_takes_aim_then_fires_once_and_a_gorer_rams() {
        let arena: Arena = Arena::with_walls(&[(4, 3), (5, 3), (4, 4), (5, 4)]);
        let target: Vec2 = Vec2::new(60.0, 60.0);
        let flow: FlowField = FlowField::new(&arena, target);

        for (kind, shots, rammed) in [(EnemyKind::Gazer, 1, false), (EnemyKind::Gorer, 0, true)] {
            let mut enemy: Enemy = Enemy::new(0, kind, target + Vec2::X * 300.0, 1, &mut Rng::new(1));
            enemy.special_timer = 0.0;

            let mut fired: usize = 0;
            let mut rushed: bool = false;
            for step in 0..120 {
                fired += enemy.step(1.0 / 60.0, target, &arena, &flow).shots.len();
                rushed |= matches!(enemy.mode, Mode::Rush(_));
                assert!(step > 20 || (fired == 0 && !rushed), "{kind:?} gave no warning");
            }
            assert_eq!((fired, rushed), (shots, rammed), "{kind:?}");
        }
    }
}
