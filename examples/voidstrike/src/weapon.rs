use redixel::prelude::Vec2;

use crate::{
    common::{BURN_TIME, CHILL_TIME, ENEMY_BULLET_SIZE, PIXEL, Rgb, VENOM_DOSE, VENOM_LIMIT, VENOM_TIME},
    enemy::Enemy,
    upgrade::Upgrade,
};

/// The color of every enemy bullet, so friend and foe never look alike.
pub const HOSTILE_COLOR: Rgb = (255, 70, 70);

/// The color of flames that freeze.
pub const CRYO_COLOR: Rgb = (140, 220, 255);

/// How hard a missile turns towards its target.
const HOMING_TURN: f32 = 6.0;

/// How many more foes a shield disc goes on to after the first it hits.
pub const DISC_HOPS: u32 = 4;

/// How much of its damage a flame still does as it goes out.
const FLAME_FADE: f32 = 0.35;

/// - `Pulse`, `Hammer`, `Needle`: each ship's own, which never run out. Dependable;
///   heavy and short, sending enemies flying; quick and light, in pairs.
/// - `Disc`, `Rivet`, `Tongue`, `Echo`: ships' own too. A shield thrown from foe
///   to foe and back to be caught; rivets that stay where they hit until called
///   back; lightning that jumps once; a tongue that whips everything in a short line; a
///   shot that fires again by itself a moment later.
/// - `Scatter`: devastating up close.
/// - `Flare`: sets enemies on fire and burns bullets out of the air.
/// - `Missiles`: seeks its target.
/// - `Railgun`: pierces a whole line of enemies.
/// - `Plasma`: slow bolts that explode.
/// - `Ion`: lightning that never misses and jumps between enemies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WeaponType {
    Pulse,
    Hammer,
    Needle,
    Scatter,
    Flare,
    Missiles,
    Railgun,
    Plasma,
    Ion,
    Disc,
    Rivet,
    Tongue,
    Echo,
}

/// How a weapon fires, before any upgrade is applied.
///
/// `spread` is the angle between neighbouring pellets and `jitter` the largest
/// random deviation of each one, both in radians. `recoil` is the speed the
/// shot kicks the player back by. A bullet with a `blast` radius explodes.
/// `ammo` is how many shots a pickup holds, and `shove` how hard a hit throws
/// enemies back compared to most.
pub struct WeaponStats {
    pub damage:       f32,
    pub pellets:      usize,
    pub cooldown:     f32,
    pub spread:       f32,
    pub jitter:       f32,
    pub speed:        f32,
    pub life:         f32,
    pub size:         f32,
    pub recoil:       f32,
    pub pierce:       u32,
    pub blast:        f32,
    pub blast_damage: f32,
    pub ammo:         f32,
    pub shove:        f32,
}

const PULSE: WeaponStats = WeaponStats {
    damage:       20.0,
    pellets:      1,
    cooldown:     0.25,
    spread:       0.08,
    jitter:       0.0,
    speed:        700.0,
    life:         1.2,
    size:         9.0,
    recoil:       60.0,
    pierce:       0,
    blast:        0.0,
    blast_damage: 0.0,
    ammo:         f32::INFINITY,
    shove:        1.0,
};

impl WeaponType {
    /// Every weapon.
    pub const ALL: [WeaponType; 13] = [
        WeaponType::Pulse,
        WeaponType::Hammer,
        WeaponType::Needle,
        WeaponType::Scatter,
        WeaponType::Flare,
        WeaponType::Missiles,
        WeaponType::Railgun,
        WeaponType::Plasma,
        WeaponType::Ion,
        WeaponType::Disc,
        WeaponType::Rivet,
        WeaponType::Tongue,
        WeaponType::Echo,
    ];

    /// The weapons that appear as pickups, unlike the ships' own.
    pub const PICKUPS: [WeaponType; 6] = [
        WeaponType::Scatter,
        WeaponType::Flare,
        WeaponType::Missiles,
        WeaponType::Railgun,
        WeaponType::Plasma,
        WeaponType::Ion,
    ];

    /// The balance table.
    pub fn stats(self) -> WeaponStats {
        match self {
            WeaponType::Pulse => PULSE,
            WeaponType::Hammer => WeaponStats {
                damage: 36.0,
                cooldown: 0.45,
                speed: 600.0,
                life: 0.72,
                size: 18.0,
                recoil: 150.0,
                pierce: 1,
                shove: 2.5,
                ..PULSE
            },
            WeaponType::Needle => WeaponStats {
                damage: 4.8,
                pellets: 2,
                cooldown: 0.12,
                spread: 0.07,
                jitter: 0.02,
                speed: 950.0,
                life: 0.5,
                size: 6.0,
                recoil: 15.0,
                shove: 0.3,
                ..PULSE
            },
            WeaponType::Scatter => WeaponStats {
                damage: 14.0,
                pellets: 5,
                cooldown: 0.7,
                spread: 0.13,
                jitter: 0.03,
                life: 0.5,
                recoil: 350.0,
                ammo: 18.0,
                ..PULSE
            },
            WeaponType::Flare => WeaponStats {
                damage: 4.5,
                pellets: 2,
                cooldown: 0.07,
                spread: 0.1,
                jitter: 0.16,
                speed: 560.0,
                life: 0.58,
                size: 18.0,
                recoil: 10.0,
                ammo: 170.0,
                ..PULSE
            },
            WeaponType::Missiles => WeaponStats {
                damage: 35.0,
                cooldown: 0.55,
                spread: 0.3,
                speed: 430.0,
                life: 3.0,
                recoil: 120.0,
                ammo: 22.0,
                ..PULSE
            },
            WeaponType::Railgun => WeaponStats {
                damage: 50.0,
                cooldown: 0.8,
                speed: 1400.0,
                life: 0.7,
                recoil: 220.0,
                ammo: 15.0,
                pierce: 4,
                ..PULSE
            },
            WeaponType::Plasma => WeaponStats {
                damage: 18.0,
                cooldown: 0.45,
                spread: 0.2,
                speed: 400.0,
                life: 1.6,
                size: 15.0,
                recoil: 130.0,
                ammo: 26.0,
                blast: 75.0,
                blast_damage: 24.0,
                ..PULSE
            },
            WeaponType::Ion => WeaponStats {
                damage: 15.0,
                cooldown: 0.25,
                recoil: 20.0,
                ammo: 48.0,
                ..PULSE
            },
            WeaponType::Disc => WeaponStats {
                damage: 36.0,
                cooldown: 0.2,
                speed: 760.0,
                life: 1.0,
                size: 18.0,
                recoil: 4.0,
                pierce: 99,
                shove: 0.5,
                ..PULSE
            },
            WeaponType::Rivet => WeaponStats {
                damage: 13.0,
                cooldown: 0.17,
                speed: 900.0,
                life: 0.6,
                size: 8.0,
                recoil: 8.0,
                ..PULSE
            },
            WeaponType::Tongue => WeaponStats {
                damage: 32.0,
                cooldown: 0.26,
                recoil: 0.0,
                shove: 0.0,
                ..PULSE
            },
            WeaponType::Echo => WeaponStats {
                damage: 13.6,
                cooldown: 0.3,
                speed: 640.0,
                size: 12.0,
                recoil: 50.0,
                ..PULSE
            },
        }
    }

    /// The two ways it can be fused, which rule each other out.
    pub fn fusions(self) -> [Upgrade; 2] {
        match self {
            WeaponType::Pulse => [Upgrade::Tracker, Upgrade::Rebound],
            WeaponType::Hammer => [Upgrade::Quake, Upgrade::Concussion],
            WeaponType::Needle => [Upgrade::Venom, Upgrade::Skewer],
            WeaponType::Scatter => [Upgrade::MassDriver, Upgrade::Molten],
            WeaponType::Flare => [Upgrade::Cryo, Upgrade::ChainReaction],
            WeaponType::Missiles => [Upgrade::Cluster, Upgrade::Warhead],
            WeaponType::Railgun => [Upgrade::Conductor, Upgrade::Recycler],
            WeaponType::Plasma => [Upgrade::Fission, Upgrade::Gravity],
            WeaponType::Ion => [Upgrade::Stasis, Upgrade::Relay],
            WeaponType::Disc => [Upgrade::SplitDisc, Upgrade::SawEdge],
            WeaponType::Rivet => [Upgrade::HotRivets, Upgrade::LiveWire],
            WeaponType::Tongue => [Upgrade::Barbed, Upgrade::Hooked],
            WeaponType::Echo => [Upgrade::Reverb, Upgrade::Phased],
        }
    }

    /// The display color of the weapon's bullets and its pickup.
    pub fn color(self) -> Rgb {
        match self {
            WeaponType::Pulse => (255, 255, 120),
            WeaponType::Hammer => (255, 175, 120),
            WeaponType::Needle => (190, 150, 255),
            WeaponType::Scatter => (255, 190, 0),
            WeaponType::Flare => (255, 120, 20),
            WeaponType::Missiles => (122, 255, 255),
            WeaponType::Railgun => (120, 255, 140),
            WeaponType::Plasma => (235, 110, 255),
            WeaponType::Ion => (130, 170, 255),
            WeaponType::Disc => (120, 255, 214),
            WeaponType::Rivet => (255, 236, 120),
            WeaponType::Tongue => (255, 120, 170),
            WeaponType::Echo => (225, 235, 250),
        }
    }

    /// The name shown on the HUD.
    pub fn name(self) -> &'static str {
        match self {
            WeaponType::Pulse => "PULSE LASER",
            WeaponType::Hammer => "HAMMER CANNON",
            WeaponType::Needle => "NEEDLERS",
            WeaponType::Scatter => "SCATTER CANNON",
            WeaponType::Flare => "SOLAR FLARE",
            WeaponType::Missiles => "MISSILES",
            WeaponType::Railgun => "RAILGUN",
            WeaponType::Plasma => "PLASMA CANNON",
            WeaponType::Ion => "ION ARC",
            WeaponType::Disc => "SHIELD DISC",
            WeaponType::Rivet => "RIVETER",
            WeaponType::Tongue => "TONGUE LASH",
            WeaponType::Echo => "ECHO GUN",
        }
    }

    /// The name of the weapon's charged shot.
    pub fn charged_name(self) -> &'static str {
        match self {
            WeaponType::Pulse => "COMET",
            WeaponType::Hammer => "SHOCKWAVE",
            WeaponType::Needle => "PHASE BLADES",
            WeaponType::Scatter => "STARBURST",
            WeaponType::Flare => "SUPERNOVA",
            WeaponType::Missiles => "BARRAGE",
            WeaponType::Railgun => "STAR LANCE",
            WeaponType::Plasma => "SINGULARITY",
            WeaponType::Ion => "ION STORM",
            WeaponType::Disc => "MIRROR",
            WeaponType::Rivet => "RECALL",
            WeaponType::Tongue => "HOOK",
            WeaponType::Echo => "TIME DEBT",
        }
    }
}

/// What a bullet bursts into: so many of `weapon`'s, each doing this damage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    pub weapon: WeaponType,
    pub count:  u32,
    pub damage: f32,
}

/// One in-flight projectile.
///
/// - `pierce`, `bounces`: how many more enemies and walls it survives.
/// - `struck`: the enemies it already hit, which it will not hit again.
/// - `homing`: how hard it turns towards enemies.
/// - `pull`: how hard it drags enemies along.
/// - `ignites`, `chills`: sets what it hits on fire, or slows it.
/// - `stuns`, `venom`: stops what it hits for a moment, or poisons it.
/// - `returns`: turns back to the ship halfway, and `back`: is on its way back,
///   chasing the ship wherever it went until it is caught.
/// - `arcs`: sends lightning from what it hits to what is nearby.
/// - `split`: what it bursts into.
/// - `tint`: its color, if not its weapon's.
/// - `ghost`: flies through walls.
/// - `well`: pulls enemies in rather than hitting them.
/// - `charged`: swallows enemy bullets unharmed.
/// - `forks`: how many more of it there are once it splits in flight, if it does.
/// - `owner`: which ship fired it, of those in [`World::players`](crate::world::World::players).
/// - `seeks`: chases the nearest ship, for an enemy's.
/// - `shard`: a piece of a combo, which sets off none itself.
/// - `toughness`: how many more shots it takes to bring down, for an enemy's that
///   can take more than one.
/// - `hops`: how many more foes a shield disc goes on to, or whether a comet
///   is yet to let go of smaller ones, and `grind` how much
///   longer a saw-edged one bites into the one it is on.
/// - `orbit`: how much longer a phase blade circles its ship before it flies off.
#[derive(Debug, Clone)]
pub struct Bullet {
    pub pos:          Vec2,
    pub vel:          Vec2,
    pub size:         f32,
    pub friendly:     bool,
    pub weapon:       WeaponType,
    pub damage:       f32,
    pub life:         f32,
    pub max_life:     f32,
    pub pierce:       u32,
    pub bounces:      u32,
    pub blast:        f32,
    pub blast_damage: f32,
    pub homing:       f32,
    pub pull:         f32,
    pub ignites:      bool,
    pub chills:       bool,
    pub stuns:        bool,
    pub venom:        bool,
    pub returns:      bool,
    pub back:         bool,
    pub arcs:         bool,
    pub split:        Option<Split>,
    pub tint:         Option<Rgb>,
    pub ghost:        bool,
    pub well:         bool,
    pub charged:      bool,
    pub forks:        u32,
    pub struck:       Vec<u32>,
    pub destroyed:    bool,
    pub owner:        usize,
    pub seeks:        bool,
    pub shard:        bool,
    pub toughness:    u32,
    pub hops:         u32,
    pub grind:        f32,
    pub orbit:        f32,
}

impl Bullet {
    /// A plain shot of `weapon` going along `dir`.
    pub fn new(weapon: WeaponType, pos: Vec2, dir: Vec2) -> Self {
        let stats: WeaponStats = weapon.stats();
        Self {
            pos,
            vel: dir * stats.speed,
            size: stats.size,
            friendly: true,
            weapon,
            damage: stats.damage,
            life: stats.life,
            max_life: stats.life,
            pierce: stats.pierce,
            bounces: 0,
            blast: stats.blast,
            blast_damage: stats.blast_damage,
            homing: if weapon == WeaponType::Missiles {
                HOMING_TURN
            } else {
                0.0
            },
            pull: 0.0,
            ignites: weapon == WeaponType::Flare,
            chills: false,
            stuns: false,
            venom: false,
            returns: weapon == WeaponType::Disc,
            back: false,
            arcs: false,
            split: None,
            tint: None,
            ghost: false,
            well: false,
            charged: false,
            forks: 0,
            struck: Vec::new(),
            destroyed: false,
            owner: 0,
            seeks: false,
            shard: false,
            toughness: 0,
            hops: if weapon == WeaponType::Disc { DISC_HOPS } else { 0 },
            orbit: 0.0,
            grind: 0.0,
        }
    }

    /// An enemy's shot.
    pub fn hostile(pos: Vec2, vel: Vec2, damage: f32) -> Self {
        Self {
            vel,
            size: ENEMY_BULLET_SIZE,
            friendly: false,
            damage,
            life: 5.0,
            max_life: 5.0,
            ..Self::new(WeaponType::Pulse, pos, Vec2::ZERO)
        }
    }

    pub fn color(&self) -> Rgb {
        match self.tint {
            Some(tint) => tint,
            None if self.friendly => self.weapon.color(),
            None => HOSTILE_COLOR,
        }
    }

    /// How big the sparks it sheds are. Bolts of light barely shed any.
    pub fn spark_size(&self) -> f32 {
        match self.weapon {
            WeaponType::Missiles | WeaponType::Plasma => self.size * 0.7,
            _ => PIXEL,
        }
    }

    /// Does all but hurt an enemy it hits.
    pub fn afflict(&self, enemy: &mut Enemy) {
        if self.ignites {
            enemy.burn = BURN_TIME;
        }
        if self.chills {
            enemy.chill = CHILL_TIME;
        }
        if self.stuns {
            enemy.freeze();
        }
        if self.venom {
            enemy.venom = (enemy.venom + VENOM_DOSE).min(VENOM_LIMIT);
            enemy.venom_time = VENOM_TIME;
        }
    }

    /// What it does to whatever it hits now. Flames weaken with distance.
    pub fn current_damage(&self) -> f32 {
        if self.weapon != WeaponType::Flare || self.charged {
            return self.damage;
        }

        let left: f32 = (self.life / self.max_life).clamp(0.0, 1.0);
        self.damage * (FLAME_FADE + (1.0 - FLAME_FADE) * left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flames_reach_past_a_spitter_but_weaken_on_the_way() {
        let stats: WeaponStats = WeaponType::Flare.stats();
        assert!(stats.speed * stats.life > 300.0);

        let mut flame: Bullet = Bullet::new(WeaponType::Flare, Vec2::ZERO, Vec2::X);
        let fresh: f32 = flame.current_damage();
        flame.life = 0.0;
        assert!(flame.current_damage() < fresh * 0.5);
    }
}
