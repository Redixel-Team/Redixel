use redixel::prelude::{Color, Vec2};

/// The size of every map.
pub const ARENA_SIZE: Vec2 = Vec2::new(2592.0, 1440.0);

/// How many arena units a pixel of the game covers.
pub const PIXEL: f32 = 3.0;

/// The resolution the game is drawn at, that of an arcade monitor.
pub const RESOLUTION: (u32, u32) = (426, 240);

/// How much of the map fits on screen, and the size menus are laid out for.
pub const VIEW_SIZE: Vec2 = Vec2::new(RESOLUTION.0 as f32 * PIXEL, RESOLUTION.1 as f32 * PIXEL);

pub const PLAYER_SIZE: f32 = 24.0;
pub const HURT_INVULNERABILITY: f32 = 0.6;

/// How much faster boosting is, and the push it starts with.
pub const BOOST_SPEED: f32 = 1.8;
pub const BOOST_KICK: f32 = 450.0;

/// Fractions of the energy bar: spent to start boosting, spent and recovered
/// each second, and needed before boosting again.
pub const BOOST_START: f32 = 0.15;
pub const BOOST_DRAIN: f32 = 0.7;
pub const BOOST_REGEN: f32 = 0.4;
pub const BOOST_MINIMUM: f32 = 0.3;

/// Seconds before energy starts coming back.
pub const BOOST_DELAY: f32 = 0.6;

/// Starting a boost with at least this much energy dodges everything briefly.
pub const DODGE_MINIMUM: f32 = 0.5;
pub const DODGE_TIME: f32 = 0.2;

/// How much faster a bulwark goes behind its shield, how far around it the
/// shield reaches, and the damage it does each second to what it rams.
pub const GUARD_SPEED: f32 = 1.35;
pub const GUARD_RADIUS: f32 = 54.0;
pub const RAM_DAMAGE: f32 = 260.0;

/// How far a phantom warps, for how long nothing can touch it afterwards,
/// and how long its ambush lasts.
pub const WARP_DISTANCE: f32 = 240.0;
pub const WARP_TIME: f32 = 0.3;
pub const PHASE_SHIFT_TIME: f32 = 0.5;
pub const AMBUSH_TIME: f32 = 1.0;

/// How long the clone a phantom leaves takes to explode, and how hard it does.
pub const DECOY_FUSE: f32 = 0.6;
pub const DECOY_DAMAGE: f32 = 50.0;

/// Seconds to charge a shot in full, the least of it that fires, and how much
/// stronger than that a full one is.
pub const CHARGE_TIME: f32 = 1.4;
pub const CHARGE_MINIMUM: f32 = 0.15;
pub const CHARGE_FULL_BONUS: f32 = 1.4;

/// How long apart weapons turn up on the map, one at most lying there at a time,
/// and how far into a wave the first does.
pub const WEAPON_PICKUP_INTERVAL: f32 = 40.0;
pub const FIRST_WEAPON_PICKUP: f32 = 25.0;
pub const WEAPON_PICKUP_LIFE: f32 = 25.0;
pub const HEAL_PICKUP_LIFE: f32 = 12.0;
pub const PICKUP_SIZE: f32 = 42.0;
pub const HEAL_AMOUNT: f32 = 20.0;
pub const HEAL_DROP_CHANCE: f32 = 0.08;

/// Seconds before another shot can be charged, after a full one.
pub const CHARGE_REST: f32 = 2.0;

pub const COMBO_WINDOW: f32 = 2.5;
pub const COMBO_KILLS_PER_STEP: u32 = 4;
pub const COMBO_MAX: u32 = 5;

pub const MAX_ALIVE: usize = 16;

/// How many more of a swarm may be around at once, and how many more of
/// anything by the final wave.
pub const SWARM_EXTRA: usize = 10;
pub const LATE_EXTRA: usize = 8;

pub const SPAWN_INTERVAL: f32 = 0.45;
pub const SPAWN_WARNING: f32 = 0.8;
pub const SPAWN_MIN_DISTANCE: f32 = 300.0;
pub const SPAWN_MAX_DISTANCE: f32 = 900.0;
pub const WAVE_CLEAR_DELAY: f32 = 2.8;
pub const BOSS_EVERY: u32 = 5;

/// The wave that wins the game.
pub const FINAL_WAVE: u32 = 25;

/// How much tougher enemies get each wave, and how much harder they hit: up to
/// the first boss, from there on, and by what factor past the final wave.
pub const HEALTH_GROWTH: (f32, f32, f32) = (0.1, 0.17, 1.1);
pub const DAMAGE_GROWTH: (f32, f32, f32) = (0.05, 0.08, 1.06);

/// How much quicker to move and shoot enemies get each wave past the first
/// boss, and the quickest they get.
pub const PACE_GROWTH: f32 = 0.025;
pub const PACE_LIMIT: f32 = 1.5;

/// The most of the hull a single hit takes, and how much of it comes back once
/// a boss is down.
pub const WORST_HIT: f32 = 0.35;
pub const BOSS_REPAIR: f32 = 0.4;

pub const ASTEROID_INTERVAL: f32 = 0.7;
pub const ASTEROID_WARNING: f32 = 1.1;
pub const ASTEROID_DAMAGE: f32 = 18.0;

pub const ENEMY_FIRE_RANGE: f32 = 700.0;
pub const ENEMY_BULLET_SIZE: f32 = 10.0;
/// The beams a warden sweeps the map with.
pub const BEAM_DAMAGE: f32 = 8.0;
pub const BEAM_LENGTH: f32 = 1500.0;
pub const BEAM_WIDTH: f32 = 12.0;

pub const BLAST_RADIUS: f32 = 110.0;
pub const BURSTER_PLAYER_DAMAGE: f32 = 30.0;
pub const BURSTER_ENEMY_DAMAGE: f32 = 60.0;
pub const NOVA_DAMAGE: f32 = 30.0;
pub const BURN_TIME: f32 = 1.5;
pub const BURN_DAMAGE: f32 = 10.0;
pub const CHILL_TIME: f32 = 1.5;
pub const STUN_TIME: f32 = 0.45;
pub const STUN_REST: f32 = 1.5;

/// What each needle adds to the damage venom does every second, the most it
/// adds up to, and how long it lasts.
pub const VENOM_DOSE: f32 = 3.0;
pub const VENOM_LIMIT: f32 = 24.0;
pub const VENOM_TIME: f32 = 2.5;

pub const MENDER_RANGE: f32 = 220.0;
pub const MENDER_HEAL: f32 = 20.0;

/// An sRGB color, as the tables list them.
pub type Rgb = (u8, u8, u8);

/// `rgb` at full opacity.
pub fn opaque((r, g, b): Rgb) -> Color {
    Color::from_rgba8(r, g, b, 255)
}

/// A splitmix64 generator: tiny, seedable, and good for any seed including zero.
pub struct Rng(u64);

impl Rng {
    /// Starts a sequence determined entirely by `seed`.
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z: u64 = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Where the sequence is, for [`new`](Self::new) to carry on from.
    pub fn state(&self) -> u64 {
        self.0
    }

    /// What to start another sequence from.
    pub fn seed(&mut self) -> u64 {
        self.next()
    }

    /// A float in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// A float in `[-1, 1)`.
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }

    /// An index in `0..len`. Panics if `len` is zero.
    pub fn index(&mut self, len: usize) -> usize {
        (self.next() % len as u64) as usize
    }
}

pub fn distance_to_segment(pos: Vec2, from: Vec2, to: Vec2) -> f32 {
    let line: Vec2 = to - from;
    let along: f32 = ((pos - from).dot(line) / line.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (pos - (from + line * along)).length()
}

/// Overlap test between two axis-aligned squares given their centers and sizes.
pub fn squares_overlap(center_a: Vec2, size_a: f32, center_b: Vec2, size_b: f32) -> bool {
    let gap: Vec2 = (center_a - center_b).abs();
    let reach: f32 = (size_a + size_b) / 2.0;
    gap.x < reach && gap.y < reach
}

/// The unit vector pointing along `angle` radians in screen space.
pub fn from_angle(angle: f32) -> Vec2 {
    Vec2::new(angle.cos(), angle.sin())
}

/// Which way `to` is from `from`, in radians.
pub fn angle_to(from: Vec2, to: Vec2) -> f32 {
    let gap: Vec2 = to - from;
    gap.y.atan2(gap.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squares_overlap_detects_and_rejects() {
        assert!(squares_overlap(Vec2::ZERO, 10.0, Vec2::splat(9.0), 10.0));
        assert!(!squares_overlap(Vec2::ZERO, 10.0, Vec2::new(11.0, 0.0), 10.0));
    }

    #[test]
    fn rng_stays_in_range_and_repeats_for_a_seed() {
        let mut a: Rng = Rng::new(0);
        let mut b: Rng = Rng::new(0);
        for _ in 0..1000 {
            let value: f32 = a.unit();
            assert!((0.0..1.0).contains(&value));
            assert_eq!(value, b.unit());
            assert!(a.index(3) < 3);
            b.index(3);
        }
    }
}
