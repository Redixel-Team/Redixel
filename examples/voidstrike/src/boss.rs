//! What bosses do besides firing: the moves they take turns making, each with a
//! warning before it lands and a way out of it.

use std::f32::consts::TAU;

use redixel::prelude::Vec2;

use crate::{
    arena::Arena,
    common::{ARENA_SIZE, Rng, from_angle},
    enemy::{EnemyKind, Guard},
    sector::Rule,
};

/// A move a boss makes now and then.
///
/// - `Miasma`: swells, then lobs canisters of poison where the ships are and
///   where they are headed, each bursting into a cloud that hurts whoever stays
///   in it.
/// - `Pull`: draws everything in, hard, then strikes all around.
/// - `Cataclysm`: charges a blast that hits the whole map but for a few safe
///   spots shown while it charges.
/// - `Spiral`: fires a stream of shots that turns as it goes.
/// - `Barrage`: fires a wall of shots with a gap in it.
/// - `Seekers`: lets go of slow orbs that chase the ships and can be shot down.
/// - `Slam`: marks where a ship is, leaps there and lands hard.
/// - `Rifts`: marks spots around a ship that erupt one after another.
/// - `Minefield`: scatters mines around a ship.
/// - `Clones`: calls up copies of itself that burst at a touch, to hide among.
/// - `Walls`: raises pillars across the way to the ships, for a while.
/// - `Dive`: a leviathan sinks into the void and comes up under a ship.
/// - `Breath`: a leviathan breathes a jet of void that sweeps from side to side.
/// - `Coil`: a leviathan circles a ship, closing in, and lashes its tail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Attack {
    Miasma,
    Pull,
    Cataclysm,
    Spiral,
    Barrage,
    Seekers,
    Slam,
    Rifts,
    Minefield,
    Clones,
    Walls,
    Dive,
    Breath,
    Coil,
}

/// How long a boss rests between two moves, in seconds, and before its first.
pub const ATTACK_REST: f32 = 6.0;
pub const FIRST_ATTACK: f32 = 3.5;

/// How far into a slam a boss crouches before it leaps, stops following the
/// ship it is after, and starts to fall, as shares of the warning; and how high
/// it goes.
pub const SLAM_CROUCH: f32 = 0.18;
pub const SLAM_LOCK: f32 = 0.66;
pub const SLAM_FALL: f32 = 0.86;
pub const LEAP_HEIGHT: f32 = 520.0;

/// How far a boss's jets of plasma reach, how long they take to flare up and to
/// gutter out, and how fast they turn, in radians a second.
pub const JET_LENGTH: f32 = 470.0;
const JET_FLARE: f32 = 0.25;
pub const JET_SPIN: f32 = 0.95;

/// How big a safe spot is, and how far into its charge a ship has to be able
/// to reach one, as a share of the charge.
pub const ZONE_RADIUS: f32 = 100.0;
const ZONE_LEEWAY: f32 = 0.6;
/// The slowest a ship flies, which every safe spot has to be in reach of.
const SLOWEST: f32 = 280.0;

impl Attack {
    pub const ALL: [Attack; 14] = [
        Attack::Miasma,
        Attack::Pull,
        Attack::Cataclysm,
        Attack::Spiral,
        Attack::Barrage,
        Attack::Seekers,
        Attack::Slam,
        Attack::Rifts,
        Attack::Minefield,
        Attack::Clones,
        Attack::Walls,
        Attack::Dive,
        Attack::Breath,
        Attack::Coil,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Attack::Miasma => "MIASMA",
            Attack::Pull => "GRAVITY PULL",
            Attack::Cataclysm => "CATACLYSM",
            Attack::Spiral => "SPIRAL",
            Attack::Barrage => "BARRAGE",
            Attack::Seekers => "SEEKERS",
            Attack::Slam => "SLAM",
            Attack::Rifts => "RIFTS",
            Attack::Minefield => "MINEFIELD",
            Attack::Clones => "CLONES",
            Attack::Walls => "WALLS",
            Attack::Dive => "DIVE",
            Attack::Breath => "VOID BREATH",
            Attack::Coil => "COIL",
        }
    }

    /// How long it gives warning for, and how long it then lasts, in seconds.
    pub fn timing(self) -> (f32, f32) {
        match self {
            Attack::Miasma => (1.0, 0.0),
            Attack::Pull => (1.0, 1.2),
            Attack::Cataclysm => (3.5, 0.0),
            Attack::Spiral => (0.9, 3.0),
            Attack::Barrage => (0.8, 0.0),
            Attack::Seekers => (0.7, 0.0),
            Attack::Slam => (1.7, 0.0),
            Attack::Rifts => (1.2, 0.0),
            Attack::Minefield => (0.8, 0.0),
            Attack::Clones => (1.0, 0.0),
            Attack::Walls => (0.9, 0.0),
            Attack::Dive => (0.7, 2.4),
            Attack::Breath => (0.8, 2.4),
            Attack::Coil => (0.8, 3.0),
        }
    }

    /// What to do about it, while it is coming, for those it is not obvious for.
    pub fn warning(self) -> Option<&'static str> {
        match self {
            Attack::Miasma => Some("STAY OUT OF THE GAS"),
            Attack::Pull => Some("PULL AWAY!"),
            Attack::Cataclysm => Some("GET TO A SAFE SPOT!"),
            Attack::Slam => Some("MOVE!"),
            Attack::Clones => Some("FIND THE REAL ONE"),
            Attack::Dive => Some("IT IS COMING UP UNDER YOU"),
            Attack::Coil => Some("GET OUT OF THE COIL!"),
            _ => None,
        }
    }

    /// Whether a boss guarded by `guard` can make this move and still be fair:
    /// a pull would drag ships into a ram they cannot see coming, and copies
    /// behind armor would leave no telling the real one by where it can be hurt.
    pub fn suits(self, guard: Option<Guard>) -> bool {
        let unfair: bool = matches!(
            (self, guard),
            (Attack::Pull, Some(Guard::Ram)) | (Attack::Clones, Some(Guard::Armor))
        );
        !unfair
    }

    /// Which boss alone makes it, for a move only one body can.
    pub fn own(self) -> Option<EnemyKind> {
        matches!(self, Attack::Dive | Attack::Breath | Attack::Coil).then_some(EnemyKind::Leviathan)
    }

    /// Whether it goes with `rule`: safe spots have to be seen to be reached.
    pub fn bears(self, rule: Rule) -> bool {
        !(self == Attack::Cataclysm && rule == Rule::Darkness)
    }

    /// Whether a boss can have both moves: a pull into its own cloud leaves no way
    /// out.
    pub fn mixes_with(self, other: Attack) -> bool {
        let pair: [Attack; 2] = [self, other];
        self != other && !(pair.contains(&Attack::Pull) && pair.contains(&Attack::Miasma))
    }
}

/// A move a boss is making: what it is, how long is `left` of the stage it is in,
/// whether that is the warning or the move itself, and which way the boss was
/// `facing` as it began.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cast {
    pub attack: Attack,
    pub left:   f32,
    pub active: bool,
    pub facing: f32,
}

impl Cast {
    pub fn new(attack: Attack, facing: f32) -> Self {
        Self {
            attack,
            left: attack.timing().0,
            active: false,
            facing,
        }
    }

    /// How long the move itself has gone on, once the warning is over.
    pub fn elapsed(&self) -> f32 {
        if self.active {
            self.attack.timing().1 - self.left
        } else {
            0.0
        }
    }

    /// How far out of a boss its jets of plasma reach: none while it gives
    /// warning, flaring up, then guttering out at the end.
    pub fn jet_length(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        JET_LENGTH * (self.elapsed() / JET_FLARE).min(1.0) * (self.left / JET_FLARE).min(1.0)
    }

    /// Whether the boss making it is up in the air, out of reach, leaping.
    pub fn airborne(&self) -> bool {
        self.attack == Attack::Slam && !self.active && self.charge() >= SLAM_CROUCH
    }

    /// Whether the boss making it is down in the void, out of reach, diving.
    pub fn submerged(&self) -> bool {
        self.attack == Attack::Dive && self.active
    }

    /// How far through the move itself it is, from 0 to 1, once the warning is
    /// over.
    pub fn progress(&self) -> f32 {
        let lasting: f32 = self.attack.timing().1;
        if lasting > 0.0 { self.elapsed() / lasting } else { 0.0 }
    }

    /// How high a leaping boss is: going up fast, hanging, then dropping like a
    /// stone.
    pub fn height(&self) -> f32 {
        if !self.airborne() {
            return 0.0;
        }
        let charge: f32 = self.charge();
        if charge < SLAM_FALL {
            let up: f32 = ((charge - SLAM_CROUCH) / 0.2).min(1.0);
            LEAP_HEIGHT * (1.0 - (1.0 - up) * (1.0 - up))
        } else {
            let down: f32 = (charge - SLAM_FALL) / (1.0 - SLAM_FALL);
            LEAP_HEIGHT * (1.0 - down * down)
        }
    }

    /// How far along the warning is, from 0 to 1, or 1 once it is over.
    /// How long it has been going, warning and all, in seconds.
    pub fn since_start(&self) -> f32 {
        let (lead, lasting): (f32, f32) = self.attack.timing();
        if self.active {
            lead + lasting - self.left
        } else {
            lead - self.left
        }
    }

    pub fn charge(&self) -> f32 {
        let lead: f32 = self.attack.timing().0;
        if self.active || lead <= 0.0 {
            1.0
        } else {
            1.0 - self.left / lead
        }
    }
}

/// The moves each boss of the campaign makes, one more for each phase.
fn campaign(kind: EnemyKind) -> &'static [Attack] {
    match kind {
        EnemyKind::Overlord => &[Attack::Spiral, Attack::Rifts],
        EnemyKind::Hive => &[Attack::Seekers, Attack::Miasma],
        EnemyKind::Reaper => &[Attack::Barrage, Attack::Rifts, Attack::Slam],
        EnemyKind::Warden => &[Attack::Spiral, Attack::Pull, Attack::Cataclysm],
        EnemyKind::Nemesis => &[Attack::Seekers, Attack::Slam, Attack::Cataclysm],
        EnemyKind::Twin => &[Attack::Barrage],
        EnemyKind::Leviathan => &[Attack::Breath, Attack::Dive, Attack::Coil],
        _ => &[],
    }
}

/// The moves a boss of that `kind`, guarded by `guard`, makes under `rules`:
/// its own in the campaign, and out in the `wild` as many made up as it has
/// phases, none unfair with the others or with where it is fought.
pub fn draft(kind: EnemyKind, guard: Option<Guard>, (wild, rules): (bool, &[Rule]), rng: &mut Rng) -> Vec<Attack> {
    if !wild {
        return campaign(kind).to_vec();
    }
    let mut chosen: Vec<Attack> = Vec::new();
    while chosen.len() < kind.phases() as usize {
        let fits = |a: &Attack| -> bool {
            a.own().is_none_or(|own: EnemyKind| own == kind)
                && a.suits(guard)
                && rules.iter().all(|r: &Rule| a.bears(*r))
                && chosen.iter().all(|c: &Attack| a.mixes_with(*c))
        };
        let pool: Vec<Attack> = Attack::ALL.into_iter().filter(fits).collect();
        if pool.is_empty() {
            break;
        }
        chosen.push(pool[rng.index(pool.len())]);
    }
    chosen
}

/// A cloud a boss breathed out, hurting whoever is in it, around the boss `anchor`
/// for as long as it is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cloud {
    pub pos:    Vec2,
    pub radius: f32,
    pub life:   f32,
    pub anchor: u32,
}

/// How big a cloud is, how long it lasts, and what it does to a ship each time.
pub const CLOUD_RADIUS: f32 = 150.0;
pub const CLOUD_LIFE: f32 = 6.0;
pub const CLOUD_HIT: f32 = 7.0;

/// A canister of poison a boss lobbed from `from` at `to`, `left` of its
/// `flight` still to go before it bursts into a cloud.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shell {
    pub from:   Vec2,
    pub to:     Vec2,
    pub left:   f32,
    pub flight: f32,
}

impl Shell {
    /// How far along it is, from 0 to 1.
    pub fn progress(&self) -> f32 {
        1.0 - (self.left / self.flight).clamp(0.0, 1.0)
    }
}

/// How long a canister of poison flies, and how high it goes.
pub const SHELL_FLIGHT: f32 = 1.1;
pub const SHELL_ARC: f32 = 260.0;

/// Where the safe spots from a cataclysm charging for `charge` seconds are: one
/// in reach of each ship, and two at least, clear of rocks and inside the map.
pub fn safe_spots(ships: &[Vec2], charge: f32, arena: &Arena, rng: &mut Rng) -> Vec<Vec2> {
    let reach: f32 = SLOWEST * charge * ZONE_LEEWAY;
    let margin: f32 = ZONE_RADIUS + 40.0;
    let inside = |pos: Vec2| -> Vec2 {
        Vec2::new(
            pos.x.clamp(margin, ARENA_SIZE.x - margin),
            pos.y.clamp(margin, ARENA_SIZE.y - margin),
        )
    };
    let mut spots: Vec<Vec2> = Vec::new();
    let near = |ship: Vec2, rng: &mut Rng| -> Vec2 {
        for _ in 0..24 {
            let away: f32 = ZONE_RADIUS + (reach - ZONE_RADIUS) * rng.unit();
            let spot: Vec2 = inside(ship + from_angle(rng.unit() * TAU) * away);
            let reachable: bool = (spot - ship).length() <= reach;
            if reachable && !arena.solid_at(spot) {
                return spot;
            }
        }
        inside(ship)
    };
    for &ship in ships {
        spots.push(near(ship, rng));
    }
    while spots.len() < 2 {
        let around: Vec2 = ships.first().copied().unwrap_or(ARENA_SIZE / 2.0);
        spots.push(near(around, rng));
    }
    spots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_slowest_ship_reaches_a_safe_spot_from_anywhere() {
        let mut rng: Rng = Rng::new(5);
        let arena: Arena = Arena::random(&mut rng);
        let charge: f32 = Attack::Cataclysm.timing().0;
        for _ in 0..300 {
            let ships: Vec<Vec2> = (0..1 + rng.index(4))
                .map(|_| Vec2::new(rng.unit() * ARENA_SIZE.x, rng.unit() * ARENA_SIZE.y))
                .collect();
            let spots: Vec<Vec2> = safe_spots(&ships, charge, &arena, &mut rng);
            assert!(spots.len() >= 2 && spots.len() >= ships.len());
            for ship in &ships {
                let nearest: f32 = spots
                    .iter()
                    .map(|s: &Vec2| (*s - *ship).length())
                    .fold(f32::MAX, f32::min);
                assert!(nearest - ZONE_RADIUS <= SLOWEST * charge, "{nearest} from {ship:?}");
            }
        }
    }

    #[test]
    fn made_up_bosses_never_make_unfair_moves() {
        let mut rng: Rng = Rng::new(9);
        for _ in 0..500 {
            let kind: EnemyKind = EnemyKind::ALL[EnemyKind::Overlord as usize + rng.index(5)];
            let guard: Option<Guard> = Some(Guard::ALL[rng.index(Guard::ALL.len())]);
            let rules: [Rule; 1] = [Rule::ALL[rng.index(Rule::ALL.len())]];
            let moves: Vec<Attack> = draft(kind, guard, (true, &rules), &mut rng);
            assert_eq!(moves.len(), kind.phases() as usize);
            for (i, a) in moves.iter().enumerate() {
                assert!(a.suits(guard) && a.bears(rules[0]), "{a:?} {guard:?} {rules:?}");
                assert!(moves[i + 1..].iter().all(|b: &Attack| a.mixes_with(*b)), "{moves:?}");
            }
        }
    }

    #[test]
    fn every_campaign_boss_has_a_fair_move_for_each_phase() {
        for kind in EnemyKind::ALL.into_iter().filter(|k: &EnemyKind| k.is_boss()) {
            let moves: &[Attack] = campaign(kind);
            assert_eq!(moves.len(), kind.phases() as usize, "{kind:?}");
            assert!(moves.iter().all(|a: &Attack| a.suits(kind.guard())), "{kind:?}");
        }
    }
}
