use std::{
    collections::VecDeque,
    f32::consts::{FRAC_PI_2, TAU},
};

use redixel::prelude::{Color, Vec2};

use crate::{
    art::{Art, Sprite},
    common::{PIXEL, Rgb, from_angle, opaque},
    enemy::EnemyKind,
    font::Style,
    pace::Paces,
    ship::Ship,
    view::Canvas,
};

/// Tunable parameters for a one-shot particle burst.
pub struct ParticleProps {
    pub pos:   Vec2,
    pub color: Rgb,
    pub count: usize,
    pub speed: f32,
    pub seed:  f32,
    pub life:  f32,
    pub size:  f32,
}

/// A single short-lived spark drifting outward from its spawn point. A `fire`
/// one cools down through white, yellow, orange and red to smoke as it dies.
struct Particle {
    pos:      Vec2,
    vel:      Vec2,
    life:     f32,
    max_life: f32,
    color:    Color,
    size:     f32,
    fire:     bool,
    keeps:    bool,
}

/// A chunk of whatever blew up, flying off and slowing down, with a short trail.
struct Debris {
    pos:      Vec2,
    vel:      Vec2,
    life:     f32,
    max_life: f32,
    color:    Color,
    size:     f32,
    keeps:    bool,
}

/// A puff of smoke or dust, rising and spreading out as it thins, or, if it
/// `glows`, a ball of fire cooling down as it swells.
struct Smoke {
    pos:      Vec2,
    vel:      Vec2,
    radius:   f32,
    grow:     f32,
    life:     f32,
    max_life: f32,
    color:    Color,
    glows:    bool,
    keeps:    bool,
}

/// The light at the heart of an explosion, there and gone.
struct Flash {
    pos:      Vec2,
    radius:   f32,
    life:     f32,
    max_life: f32,
    color:    Color,
    keeps:    bool,
}

/// A fading ghost of the ship left behind by boosting.
struct Afterimage {
    pos:    Vec2,
    facing: f32,
    life:   f32,
}

/// A shockwave, growing to `radius` as it fades.
struct Ring {
    pos:    Vec2,
    radius: f32,
    life:   f32,
    color:  Color,
    keeps:  bool,
}

/// A flash of light between two points.
struct Beam {
    from:  Vec2,
    to:    Vec2,
    life:  f32,
    color: Color,
}

/// The front of a shockwave, made of crests, sweeping out to `radius` fast and
/// then slower as it fades, glowing white hot first and cooling to `color`.
struct Wave {
    pos:      Vec2,
    radius:   f32,
    life:     f32,
    max_life: f32,
    color:    Rgb,
    keeps:    bool,
}

/// Lightning come down from the sky onto `pos`, out of `top`, striking a few
/// times over before it is gone.
struct SkyBolt {
    pos:   Vec2,
    top:   Vec2,
    life:  f32,
    seed:  f32,
    color: Color,
}

/// A few letters floating up.
struct Popup {
    pos:   Vec2,
    text:  String,
    life:  f32,
    color: Color,
}

const AFTERIMAGE_LIFE: f32 = 0.35;
const RING_LIFE: f32 = 0.4;
const BEAM_LIFE: f32 = 0.2;
/// How far apart the kinks of a bolt of lightning are, and how far aside they go.
const BOLT_STEP: f32 = 30.0;
const BOLT_KINK: f32 = 13.0;
/// How long lightning from the sky lasts, and when within that each of its
/// strokes flashes.
const SKY_LIFE: f32 = 0.55;
const SKY_STROKES: [(f32, f32); 3] = [(0.0, 0.09), (0.16, 0.22), (0.3, 0.35)];
/// How high above where it strikes lightning from the sky comes from, how far
/// aside it starts, in how many kinks it comes down, and how far aside they go.
const SKY_HEIGHT: f32 = 860.0;
const SKY_DRIFT: f32 = 220.0;
const SKY_KINKS: usize = 20;
const SKY_KINK: f32 = 30.0;
/// How far apart the crests of a shockwave's front are, and how much of the
/// front an echo behind it keeps up with.
pub const CREST_STEP: f32 = 54.0;
/// How far a shockwave reaches below which it is a small one: drawn shorter,
/// over sooner and with less grit than it was asked for.
const SMALL_WAVE: f32 = 160.0;
const SMALL_SHRINK: (f32, f32) = (0.65, 0.75);
const ECHO: f32 = 0.93;
const POPUP_LIFE: f32 = 0.7;
const FLASH_LIFE: f32 = 0.06;

/// The most of each kind of effect there can be at once, the oldest giving way:
/// enough for a screen full of explosions, few enough for a phone to keep up.
const MOST_PARTICLES: usize = 1600;
const MOST_DEBRIS: usize = 160;
const MOST_SMOKE: usize = 140;
const MOST_WAVES: usize = 24;

/// The color of the hour marks of a dial.
const DIAL_GOLD: Rgb = (255, 206, 96);

/// The colors fire goes through as it dies, from the hottest.
const FIRE: [Rgb; 5] = [
    (255, 250, 220),
    (255, 220, 90),
    (255, 140, 40),
    (200, 60, 30),
    (90, 80, 80),
];

/// How big an explosion is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Size {
    Small,
    Medium,
    Large,
    Huge,
}

impl Size {
    fn scale(self) -> f32 {
        match self {
            Size::Small => 1.0,
            Size::Medium => 1.8,
            Size::Large => 3.0,
            Size::Huge => 5.0,
        }
    }

    /// How many of something there are in an explosion this big, from a small one
    /// on up.
    fn pick(self, counts: [usize; 4]) -> usize {
        counts[self as usize]
    }
}

/// What blows up: something burning, something burning in a color of its own,
/// rock, a meteor, its smoke browner, a rift, its smoke purple, or something
/// alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Burn {
    Fire,
    Flare,
    Dust,
    Meteor,
    Rift,
    Goo,
}

/// A piece of a dial blown apart, `length` long, tumbling away.
struct Shard {
    pos:      Vec2,
    vel:      Vec2,
    angle:    f32,
    spin:     f32,
    length:   f32,
    life:     f32,
    max_life: f32,
    color:    Color,
    keeps:    bool,
}

/// One of the bigger effects, as it crosses the network for another game to
/// show too. Sparks, after-images and trails stay where they are made.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Fx {
    Burst {
        pos:   [f32; 2],
        color: Rgb,
        count: u16,
        speed: f32,
        seed:  f32,
        life:  f32,
        size:  f32,
    },
    Ring {
        pos:    [f32; 2],
        radius: f32,
        color:  Rgb,
    },
    Beam {
        from:  [f32; 2],
        to:    [f32; 2],
        color: Rgb,
    },
    Strike {
        pos:   [f32; 2],
        color: Rgb,
    },
    Wave {
        pos:    [f32; 2],
        radius: f32,
        life:   f32,
        color:  Rgb,
    },
    Wisp {
        from:  [f32; 2],
        to:    [f32; 2],
        color: Rgb,
    },
    Popup {
        pos:   [f32; 2],
        text:  String,
        color: Rgb,
    },
    Number {
        id:     u32,
        pos:    [f32; 2],
        amount: f32,
        crit:   bool,
    },
    Parry {
        pos:   [f32; 2],
        reach: f32,
        angle: f32,
        cost:  f32,
        color: Rgb,
    },
    Swallow {
        kind: EnemyKind,
        from: [f32; 2],
        to:   [f32; 2],
    },
    Scar {
        from:  [f32; 2],
        to:    [f32; 2],
        width: f32,
    },
    Ripple {
        pos:   [f32; 2],
        along: [f32; 2],
        color: Rgb,
    },
    Warp {
        from:   [f32; 2],
        to:     [f32; 2],
        facing: f32,
    },
    Shake(f32),
    Glare(f32),
    Explosion {
        pos:   [f32; 2],
        size:  Size,
        burn:  Burn,
        color: Rgb,
        seed:  f32,
    },
    Shatter {
        pos:    [f32; 2],
        radius: f32,
        color:  Rgb,
    },
    Spray {
        pos:   [f32; 2],
        back:  [f32; 2],
        color: Rgb,
        seed:  f32,
    },
}

/// How close to a ship what is made keeps time with it.
const OURS: f32 = 48.0;

/// How long the rim of a dome glows where it was struck, how many such glows
/// there are at most, and how much of a dome's time a blow takes to light it up
/// all the way.
const PARRY_LIFE: f32 = 0.45;
const MOST_PARRIES: usize = 60;
const PARRY_FULL: f32 = 1.0;

/// How long a foe takes to go down a lamprey's mouth, and how many go down at
/// once at most.
const SWALLOW_LIFE: f32 = 0.16;
const MOST_SWALLOWS: usize = 30;

/// A foe going down a lamprey's mouth: what it is, where it was and where the
/// mouth is, and how much longer it takes.
struct Swallow {
    kind: EnemyKind,
    from: Vec2,
    to:   Vec2,
    life: f32,
}

/// Where a dome was struck: its middle, how far it reaches, which way the blow
/// came from, how hard it was, from 0 to 1, and how much longer it glows.
struct Parry {
    pos:      Vec2,
    reach:    f32,
    angle:    f32,
    strength: f32,
    life:     f32,
    color:    Color,
}

/// Draws the plates of a dome's rim lighting up where it was struck, brightest
/// at the blow and fading along the rim, the more of them the harder it was.
fn draw_parry(canvas: &mut Canvas, parry: &Parry) {
    let left: f32 = parry.life / PARRY_LIFE;
    let plates: i32 = 1 + (parry.strength * 5.0) as i32;
    for k in -plates..=plates {
        let near: f32 = 1.0 - k.abs() as f32 / (plates + 1) as f32;
        let angle: f32 = parry.angle + k as f32 * 0.11;
        let (a, b): (Vec2, Vec2) = (
            parry.pos + from_angle(angle - 0.045) * parry.reach,
            parry.pos + from_angle(angle + 0.045) * parry.reach,
        );
        let tone: Color = parry.color.lerp(Color::WHITE, near * left);
        canvas.line(a, b, 3.0 * PIXEL, tone.with_alpha(near * left));
    }
}

/// How long a lance's cut through rock glows for, how many there are at most, and
/// how far a wall ripples out where a shot slips through it.
const SCAR_LIFE: f32 = 3.0;
const MOST_SCARS: usize = 400;
const RIPPLE_RADIUS: f32 = 26.0;
/// How far through its heat, from white to dark, a cut starts out, and how long,
/// as a share of its life, its glow takes to come up.
const SCAR_FIRST: f32 = 0.2;
const SCAR_KINDLE: f32 = 0.15;

/// A glowing cut a lance left through rock.
struct Scar {
    keeps: bool,
    from:  Vec2,
    to:    Vec2,
    width: f32,
    life:  f32,
}

/// The color of something white hot cooling down, from 0, just made, to 1, cold.
fn heat(t: f32) -> Color {
    const STOPS: [(f32, Color); 5] = [
        (0.0, Color::rgb(1.0, 1.0, 1.0)),
        (0.12, Color::rgb(1.0, 0.95, 0.6)),
        (0.35, Color::rgb(1.0, 0.55, 0.15)),
        (0.7, Color::rgb(0.8, 0.15, 0.05)),
        (1.0, Color::rgb(0.3, 0.02, 0.0)),
    ];
    let t: f32 = t.clamp(0.0, 1.0);
    let k: usize = STOPS
        .iter()
        .rposition(|s: &(f32, Color)| s.0 <= t)
        .unwrap_or(0)
        .min(STOPS.len() - 2);
    let (a, b): ((f32, Color), (f32, Color)) = (STOPS[k], STOPS[k + 1]);
    a.1.lerp(b.1, (t - a.0) / (b.0 - a.0))
}

/// Draws a lance's cut through rock: soft light welling up around it, the cut
/// itself ragged like molten rock, narrowing to nothing once it has cooled, and
/// a few embers flickering at its lips while it is still hot.
fn draw_scar(canvas: &mut Canvas, art: &Art, scar: &Scar) {
    let age: f32 = 1.0 - scar.life / SCAR_LIFE;
    let closing: f32 = ((age - 0.45) / 0.55).clamp(0.0, 1.0);
    let open: f32 = 1.0 - closing * closing * (3.0 - 2.0 * closing);
    let tone: Color = heat(SCAR_FIRST + (1.0 - SCAR_FIRST) * age);
    let kindled: f32 = (age / SCAR_KINDLE).min(1.0);
    let seed: f32 = scar.from.x * 0.37 + scar.from.y * 0.71;
    let along: Vec2 = scar.to - scar.from;
    let side: Vec2 = Vec2::new(-along.y, along.x).normalise();
    let middle: Vec2 = scar.from.lerp(scar.to, 0.5);

    let swell: f32 = 0.8 + 0.4 * wobble(seed, 1.0);
    canvas.sized(
        &art.glow,
        middle,
        scar.width * 2.6 * swell,
        tone.with_alpha(0.16 * kindled * (1.0 - age)),
    );

    let ragged = |k: f32| -> Vec2 { side * ((wobble(seed, k) - 0.5) * scar.width * 0.35 * open) };
    let kink: Vec2 = middle + ragged(2.0);
    for (k, (a, b)) in [(scar.from, kink), (kink, scar.to)].into_iter().enumerate() {
        let wide: f32 = scar.width * open * (0.45 + 0.4 * wobble(seed, 3.0 + k as f32)) * (0.5 + 0.5 * kindled);
        let alpha: f32 = (0.35 + 0.5 * kindled) * (1.0 - age * 0.6);
        canvas.line(a, b, wide.max(PIXEL * open), tone.with_alpha(alpha));
    }
    if age < 0.15 {
        let core: Color = Color::WHITE.with_alpha(0.3 * (1.0 - age / 0.15));
        canvas.line(scar.from, kink, PIXEL, core);
        canvas.line(kink, scar.to, PIXEL, core);
    }
    if age < 0.6 {
        for k in 0..2 {
            let flicker: f32 = (scar.life * 9.0 + wobble(seed, 7.0 + k as f32) * TAU).sin().max(0.0);
            let lip: Vec2 = middle + side * (if k == 0 { 1.0 } else { -1.0 } * scar.width * 0.5 * open);
            canvas.square(lip, PIXEL, heat(age * 0.6).with_alpha(flicker * (1.0 - age / 0.6)));
        }
    }
}

/// What pops up over a critical hit while damage done does not show in numbers,
/// which show it instead, and the color of both.
pub const CRIT_WORD: &str = "CRIT!";
pub const CRIT_COLOR: Rgb = (255, 220, 90);

/// How long a number of damage done shows, how fast it rises, and how many
/// show at most.
const NUMBER_LIFE: f32 = 0.8;
const NUMBER_RISE: f32 = 75.0;
const MOST_NUMBERS: usize = 120;

/// How far apart the numbers rising over the same thing are, how many may wait
/// their turn before the line hurries up twice as fast, and how many before the
/// last one waiting takes on the rest.
const NUMBER_GAP: f32 = 18.0;
const NUMBER_HURRY: usize = 4;
const NUMBER_LINE: usize = 12;

/// The numbers of damage done to one thing waiting their turn to rise over it,
/// one after the other, with room between them to be read: which thing it is,
/// where the numbers set off from, and how long until the next one does.
struct Line {
    id:      u32,
    pos:     Vec2,
    waiting: VecDeque<(f32, bool)>,
    rest:    f32,
}

/// Damage done, shown over what took it.
struct Number {
    pos:    Vec2,
    amount: f32,
    crit:   bool,
    life:   f32,
}

/// A self-contained cosmetic system — particles, after-images, shockwaves,
/// beams, popups, and screen shake — with no knowledge of game logic. The game
/// drives it. While `recorded`, it also notes down every [`Fx`] it is asked for.
#[derive(Default)]
pub struct Effects {
    /// Where the ships are: what is made right by one keeps time with it in a
    /// field, as the ships themselves do, and the rest slows down there.
    pub ships:        Vec<Vec2>,
    particles:        Vec<Particle>,
    debris:           Vec<Debris>,
    shards:           Vec<Shard>,
    smoke:            Vec<Smoke>,
    flashes:          Vec<Flash>,
    afterimages:      Vec<Afterimage>,
    rings:            Vec<Ring>,
    beams:            Vec<Beam>,
    strikes:          Vec<SkyBolt>,
    scars:            Vec<Scar>,
    parries:          Vec<Parry>,
    swallows:         Vec<Swallow>,
    waves:            Vec<Wave>,
    popups:           Vec<Popup>,
    numbers:          Vec<Number>,
    lines:            Vec<Line>,
    /// Whether the damage done shows in numbers over what took it.
    pub show_numbers: bool,
    shake:            f32,
    glare:            f32,
    recorded:         Option<Vec<Fx>>,
}

impl Effects {
    /// Creates an empty cosmetic system.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts noting down every [`Fx`] asked for, for [`take_recorded`](Self::take_recorded).
    pub fn record(&mut self) {
        self.recorded.get_or_insert_with(Vec::new);
    }

    /// The [`Fx`] asked for since the last call, if recording.
    pub fn take_recorded(&mut self) -> Vec<Fx> {
        self.recorded.as_mut().map(std::mem::take).unwrap_or_default()
    }

    fn note(&mut self, fx: Fx) {
        if let Some(log) = &mut self.recorded {
            log.push(fx);
        }
    }

    /// Shows what another game recorded.
    pub fn replay(&mut self, fx: Vec<Fx>) {
        let at = |p: [f32; 2]| -> Vec2 { Vec2::new(p[0], p[1]) };
        for fx in fx {
            match fx {
                Fx::Burst {
                    pos,
                    color,
                    count,
                    speed,
                    seed,
                    life,
                    size,
                } => self.spawn_burst(ParticleProps {
                    pos: at(pos),
                    color,
                    count: count as usize,
                    speed,
                    seed,
                    life,
                    size,
                }),
                Fx::Ring { pos, radius, color } => self.spawn_ring(at(pos), radius, color),
                Fx::Beam { from, to, color } => self.spawn_beam(at(from), at(to), color),
                Fx::Strike { pos, color } => self.spawn_strike(at(pos), color),
                Fx::Wave {
                    pos,
                    radius,
                    life,
                    color,
                } => self.spawn_wave(at(pos), radius, life, color),
                Fx::Wisp { from, to, color } => self.spawn_wisp(at(from), at(to), color),
                Fx::Popup { pos, text, color } => self.spawn_popup(at(pos), text, color),
                Fx::Number { id, pos, amount, crit } => self.spawn_number(id, at(pos), amount, crit),
                Fx::Parry {
                    pos,
                    reach,
                    angle,
                    cost,
                    color,
                } => self.spawn_parry(at(pos), reach, angle, cost, color),
                Fx::Swallow { kind, from, to } => self.spawn_swallow(kind, at(from), at(to)),
                Fx::Scar { from, to, width } => self.spawn_scar(at(from), at(to), width),
                Fx::Ripple { pos, along, color } => self.spawn_ripple(at(pos), at(along), color),
                Fx::Warp { from, to, facing } => self.spawn_warp(at(from), at(to), facing),
                Fx::Shake(amount) => self.add_shake(amount),
                Fx::Glare(amount) => self.spawn_glare(amount),
                Fx::Explosion {
                    pos,
                    size,
                    burn,
                    color,
                    seed,
                } => self.spawn_explosion(at(pos), size, burn, color, seed),
                Fx::Shatter { pos, radius, color } => self.spawn_shatter(at(pos), radius, color),
                Fx::Spray { pos, back, color, seed } => self.spawn_spray(at(pos), at(back), color, seed),
            }
        }
    }

    /// Emits `props.count` particles in a deterministic pseudo-random spray.
    pub fn spawn_burst(&mut self, props: ParticleProps) {
        self.note(Fx::Burst {
            pos:   [props.pos.x, props.pos.y],
            color: props.color,
            count: props.count.min(u16::MAX as usize) as u16,
            speed: props.speed,
            seed:  props.seed,
            life:  props.life,
            size:  props.size,
        });
        for p in 0..props.count {
            let pseudo_angle: f32 = (props.seed * 123.45 + p as f32 * 13.0).sin() * TAU;
            let pseudo_speed: f32 = props.speed * (0.5 + (props.seed * 50.0 + p as f32 * 7.0).cos().abs() * 0.5);
            let vel: Vec2 = from_angle(pseudo_angle) * pseudo_speed;
            self.spawn_spark(props.pos, vel, props.color, props.life, props.size);
        }
    }

    /// Emits one particle.
    pub fn spawn_spark(&mut self, pos: Vec2, vel: Vec2, color: Rgb, life: f32, size: f32) {
        self.particles.push(Particle {
            keeps: self.keeps_time(pos),
            pos,
            vel,
            life,
            max_life: life,
            color: opaque(color),
            size,
            fire: false,
        });
    }

    /// Sets off an explosion at `pos`: a flash, fire or droplets, sparks, chunks
    /// flying off, smoke, and a mark on the ground, more of each the bigger it is.
    /// The same `seed` makes the same explosion.
    pub fn spawn_explosion(&mut self, pos: Vec2, size: Size, burn: Burn, color: Rgb, seed: f32) {
        self.note(Fx::Explosion {
            pos: [pos.x, pos.y],
            size,
            burn,
            color,
            seed,
        });
        let scale: f32 = size.scale();
        let mut k: f32 = 0.0;
        let mut roll = || -> f32 {
            k += 1.0;
            wobble(seed, k)
        };

        let (glare, chunk, haze): (Rgb, Rgb, Option<(Rgb, f32)>) = match burn {
            Burn::Fire => (FIRE[0], (70, 60, 55), Some(((60, 55, 55), 0.56))),
            Burn::Flare => (lighter(color), darker(color), Some(((60, 58, 66), 0.5))),
            Burn::Dust => ((255, 230, 190), (120, 90, 65), Some(((135, 132, 140), 0.48))),
            Burn::Meteor => ((255, 230, 190), (120, 90, 65), Some(((150, 120, 90), 0.48))),
            Burn::Rift => (lighter(color), darker(color), Some(((115, 75, 165), 0.48))),
            Burn::Goo => (lighter(color), darker(color), None),
        };
        self.flashes.push(Flash {
            keeps: self.keeps_time(pos),
            pos,
            radius: 7.0 * scale,
            life: FLASH_LIFE * if size == Size::Huge { 2.0 } else { 1.0 },
            max_life: FLASH_LIFE * if size == Size::Huge { 2.0 } else { 1.0 },
            color: opaque(glare),
        });

        let flame: Option<Rgb> = match burn {
            Burn::Fire => Some(FIRE[0]),
            Burn::Flare => Some(color),
            _ => None,
        };
        if let Some(flame) = flame {
            for _ in 0..size.pick([2, 3, 6, 12]) {
                let life: f32 = 0.25 + 0.2 * roll();
                let away: Vec2 = from_angle(roll() * TAU) * ((20.0 + 50.0 * roll()) * scale.sqrt());
                self.smoke.push(Smoke {
                    keeps: self.keeps_time(pos),
                    pos: pos + away * 0.25,
                    vel: away,
                    radius: (4.0 + 3.0 * roll()) * scale.powf(0.7),
                    grow: 1.6,
                    life,
                    max_life: life,
                    color: opaque(flame),
                    glows: true,
                });
            }
        }

        let (flames, reach): (usize, f32) = match burn {
            Burn::Goo => ((8.0 * scale) as usize, 110.0),
            _ => ((5.0 * scale) as usize, 60.0),
        };
        for _ in 0..flames {
            let vel: Vec2 = from_angle(roll() * TAU) * ((reach + 110.0 * roll()) * scale.sqrt());
            let life: f32 = 0.35 + 0.25 * roll();
            self.particles.push(Particle {
                keeps: self.keeps_time(pos),
                pos,
                vel,
                life,
                max_life: life,
                color: opaque(flame.unwrap_or(color)),
                size: 6.0 + 2.0 * scale * roll(),
                fire: flame.is_some(),
            });
        }
        for _ in 0..(3.0 * scale) as usize {
            let vel: Vec2 = from_angle(roll() * TAU) * (220.0 + 140.0 * roll());
            self.spawn_spark(pos, vel, color, 0.2 + 0.1 * roll(), 3.0);
        }
        for _ in 0..size.pick([1, 3, 6, 12]) {
            let life: f32 = 0.5 + 0.4 * roll();
            self.debris.push(Debris {
                keeps: self.keeps_time(pos),
                pos,
                vel: from_angle(roll() * TAU) * (160.0 + 140.0 * roll()) * scale.sqrt(),
                life,
                max_life: life,
                color: opaque(chunk),
                size: 4.0 + 2.0 * roll(),
            });
        }
        if let Some((shade, alpha)) = haze {
            for _ in 0..size.pick([2, 4, 8, 16]) {
                let life: f32 = 0.8 + 0.6 * roll();
                let away: Vec2 = from_angle(roll() * TAU) * (20.0 + 30.0 * roll()) * scale.sqrt();
                self.smoke.push(Smoke {
                    keeps: self.keeps_time(pos),
                    pos: pos + away * 0.2,
                    vel: away + Vec2::new(0.0, -18.0),
                    radius: (5.0 + 3.0 * roll()) * scale,
                    grow: 1.2,
                    life,
                    max_life: life,
                    color: opaque(shade).with_alpha(alpha),
                    glows: false,
                });
            }
        }
        if size >= Size::Large {
            self.push_wave(pos, 40.0 * scale, 0.6, color);
        }
    }

    /// Blows a dial `radius` across at `pos` apart: its rim and its hour marks fly
    /// off tumbling, its two hands whirl up, and light rushes out of every hour.
    pub fn spawn_shatter(&mut self, pos: Vec2, radius: f32, color: Rgb) {
        self.note(Fx::Shatter {
            pos: [pos.x, pos.y],
            radius,
            color,
        });
        let seed: f32 = pos.x * 0.37 + pos.y * 0.71;
        for k in 0..24 {
            let angle: f32 = TAU * k as f32 / 24.0;
            let (dir, own): (Vec2, f32) = (from_angle(angle), wobble(seed, k as f32));
            let mark: bool = k % 2 == 0;
            let life: f32 = 0.5 + 0.35 * own;
            self.shards.push(Shard {
                keeps: self.keeps_time(pos),
                pos: pos + dir * (radius * if mark { 0.93 } else { 1.0 }),
                vel: dir * (150.0 + 230.0 * own),
                angle: if mark { angle } else { angle + FRAC_PI_2 },
                spin: (own - 0.5) * 26.0,
                length: radius * if mark { 0.12 } else { 0.24 },
                life,
                max_life: life,
                color: if mark { opaque(DIAL_GOLD) } else { opaque(color) },
            });
            if mark {
                self.spawn_spark(pos + dir * (radius * 0.2), dir * (radius * 4.4), DIAL_GOLD, 0.24, 6.0);
            }
        }
        for (k, length) in [0.8, 0.5].into_iter().enumerate() {
            self.shards.push(Shard {
                keeps: self.keeps_time(pos),
                pos,
                vel: Vec2::new((wobble(seed, 50.0 + k as f32) - 0.5) * 160.0, -120.0),
                angle: wobble(seed, 60.0 + k as f32) * TAU,
                spin: if k == 0 { 19.0 } else { -14.0 },
                length: radius * length,
                life: 0.7,
                max_life: 0.7,
                color: Color::WHITE,
            });
        }
        self.flashes.push(Flash {
            keeps: self.keeps_time(pos),
            pos,
            radius: radius * 0.55,
            life: 0.09,
            max_life: 0.09,
            color: opaque(lighter(color)),
        });
        self.glare = self.glare.max(0.05);
    }

    /// Has a shot that hit something solid at `pos` throw sparks and grit back
    /// the way it came, along `back`.
    pub fn spawn_spray(&mut self, pos: Vec2, back: Vec2, color: Rgb, seed: f32) {
        self.note(Fx::Spray {
            pos: [pos.x, pos.y],
            back: [back.x, back.y],
            color,
            seed,
        });
        let heading: f32 = back.y.atan2(back.x);
        for i in 0..5 {
            let angle: f32 = heading + (wobble(seed, i as f32) - 0.5) * 1.8;
            let speed: f32 = 160.0 + 120.0 * wobble(seed, i as f32 + 9.0);
            let (tint, size): (Rgb, f32) = if i < 3 { (color, 3.0) } else { ((150, 140, 130), 4.0) };
            self.spawn_spark(pos, from_angle(angle) * speed, tint, 0.22, size);
        }
    }

    /// Emits one particle that falls into `pos` from `distance` away.
    pub fn spawn_inflow(&mut self, pos: Vec2, distance: f32, angle: f32, color: Rgb) {
        let dir: Vec2 = from_angle(angle);
        self.spawn_spark(pos + dir * distance, dir * (-distance * 3.2), color, 0.4, 5.0);
    }

    /// Sends a few sparks from `from` over to `to`.
    pub fn spawn_wisp(&mut self, from: Vec2, to: Vec2, color: Rgb) {
        self.note(Fx::Wisp {
            from: [from.x, from.y],
            to: [to.x, to.y],
            color,
        });
        let gap: Vec2 = to - from;
        let side: Vec2 = Vec2::new(-gap.y, gap.x);
        for i in 0..6 {
            let start: Vec2 = from + from_angle(i as f32 * 1.3) * 12.0;
            let sway: f32 = (i as f32 - 2.5) * 0.12;
            self.spawn_spark(start, (gap + side * sway) * (3.4 + i as f32 * 0.3), color, 0.45, 8.0);
        }
    }

    /// Leaves after-images of a ship along the way it warped, turned towards
    /// `facing`.
    pub fn spawn_warp(&mut self, from: Vec2, to: Vec2, facing: f32) {
        self.note(Fx::Warp {
            from: [from.x, from.y],
            to: [to.x, to.y],
            facing,
        });
        for i in 0..6 {
            self.spawn_afterimage(from.lerp(to, i as f32 / 6.0), facing);
        }
    }

    /// Adds a fading after-image of the ship at `pos`, turned towards `facing`.
    pub fn spawn_afterimage(&mut self, pos: Vec2, facing: f32) {
        self.afterimages.push(Afterimage {
            pos,
            facing,
            life: AFTERIMAGE_LIFE,
        });
    }

    /// Adds a shockwave that grows to `radius`.
    pub fn spawn_ring(&mut self, pos: Vec2, radius: f32, color: Rgb) {
        self.note(Fx::Ring {
            pos: [pos.x, pos.y],
            radius,
            color,
        });
        self.rings.push(Ring {
            keeps: self.keeps_time(pos),
            pos,
            radius,
            life: RING_LIFE,
            color: opaque(color),
        });
    }

    /// Adds a bolt of lightning between two points.
    pub fn spawn_beam(&mut self, from: Vec2, to: Vec2, color: Rgb) {
        self.note(Fx::Beam {
            from: [from.x, from.y],
            to: [to.x, to.y],
            color,
        });
        self.beams.push(Beam {
            from,
            to,
            life: BEAM_LIFE,
            color: opaque(color),
        });
        self.flashes.push(Flash {
            keeps:    self.keeps_time(to),
            pos:      to,
            radius:   10.0,
            life:     FLASH_LIFE,
            max_life: FLASH_LIFE,
            color:    opaque(lighter(color)),
        });
        let seed: f32 = to.x * 0.37 + to.y * 0.71;
        let back: f32 = (from - to).y.atan2((from - to).x);
        for i in 0..4 {
            let angle: f32 = back + (wobble(seed, i as f32) - 0.5) * 2.4;
            let speed: f32 = 140.0 + 160.0 * wobble(seed, i as f32 + 5.0);
            self.spawn_spark(to, from_angle(angle) * speed, lighter(color), 0.18, 3.0);
        }
    }

    /// Has a foe of that `kind` at `from` go down the mouth at `to`, shrinking into
    /// it.
    pub fn spawn_swallow(&mut self, kind: EnemyKind, from: Vec2, to: Vec2) {
        self.note(Fx::Swallow {
            kind,
            from: [from.x, from.y],
            to: [to.x, to.y],
        });
        self.swallows.push(Swallow {
            kind,
            from,
            to,
            life: SWALLOW_LIFE,
        });
    }

    /// Lights up the rim of the dome at `pos`, `reach` across, where a blow came at
    /// it from, along `angle`: the plates there flare, sparks run along the rim
    /// both ways, more the more of the dome's time it cost, and the dome's emblem
    /// pulses.
    pub fn spawn_parry(&mut self, pos: Vec2, reach: f32, angle: f32, cost: f32, color: Rgb) {
        self.note(Fx::Parry {
            pos: [pos.x, pos.y],
            reach,
            angle,
            cost,
            color,
        });
        let strength: f32 = (cost / PARRY_FULL).clamp(0.15, 1.0);
        self.parries.push(Parry {
            pos,
            reach,
            angle,
            strength,
            life: PARRY_LIFE,
            color: opaque(color),
        });
        let rim: Vec2 = pos + from_angle(angle) * reach;
        let sparks: usize = (2.0 + 10.0 * strength) as usize;
        for k in 0..sparks {
            let side: f32 = if k % 2 == 0 { 1.0 } else { -1.0 };
            let along: Vec2 = from_angle(angle + side * FRAC_PI_2);
            let speed: f32 = 120.0 + 260.0 * strength * wobble(angle, k as f32);
            self.spawn_spark(rim, along * speed, lighter(color), 0.3 + 0.2 * strength, 3.0);
        }
        if strength > 0.5 {
            self.spawn_ring(pos, reach * 1.08, color);
            self.add_shake(6.0 * strength);
        }
    }

    /// Leaves a glowing cut `width` across from `from` to `to`, where a lance went
    /// through rock: white hot at first, cooling through yellow, orange and red,
    /// then closing up from its sides.
    pub fn spawn_scar(&mut self, from: Vec2, to: Vec2, width: f32) {
        self.note(Fx::Scar {
            from: [from.x, from.y],
            to: [to.x, to.y],
            width,
        });
        self.scars.push(Scar {
            keeps: false,
            from,
            to,
            width,
            life: SCAR_LIFE,
        });
    }

    /// Has the face of a wall ripple like water at `pos`, where a shot slipped in
    /// or out of it going along `along`, with a few drops thrown off the face.
    pub fn spawn_ripple(&mut self, pos: Vec2, along: Vec2, color: Rgb) {
        self.note(Fx::Ripple {
            pos: [pos.x, pos.y],
            along: [along.x, along.y],
            color,
        });
        self.spawn_ring(pos, RIPPLE_RADIUS, color);
        self.spawn_ring(pos, RIPPLE_RADIUS * 0.55, lighter(color));
        let face: Vec2 = Vec2::new(-along.y, along.x);
        for (k, side) in [1.0, -1.0, 1.0, -1.0].into_iter().enumerate() {
            let speed: f32 = 90.0 + 50.0 * k as f32;
            self.spawn_spark(pos, (face * side - along * 0.4) * speed, lighter(color), 0.25, 3.0);
        }
    }

    /// Sends a shockwave out to `radius` over `life` seconds, flinging grit
    /// along with its front.
    pub fn spawn_wave(&mut self, pos: Vec2, radius: f32, life: f32, color: Rgb) {
        self.note(Fx::Wave {
            pos: [pos.x, pos.y],
            radius,
            life,
            color,
        });
        self.push_wave(pos, radius, life, color);
    }

    /// Sends a shockwave out without noting it down, a small one shrunk.
    fn push_wave(&mut self, pos: Vec2, radius: f32, life: f32, color: Rgb) {
        let small: bool = radius < SMALL_WAVE;
        let (radius, life): (f32, f32) = if small {
            (radius * SMALL_SHRINK.0, life * SMALL_SHRINK.1)
        } else {
            (radius, life)
        };
        self.waves.push(Wave {
            keeps: self.keeps_time(pos),
            pos,
            radius,
            life,
            max_life: life,
            color,
        });
        let grit: usize = if small {
            ((radius / 40.0) as usize).clamp(3, 8)
        } else {
            ((radius / 40.0) as usize).clamp(6, 28)
        };
        for i in 0..grit {
            let angle: f32 = (i as f32 + wobble(radius, i as f32)) / grit as f32 * TAU;
            let speed: f32 = radius * (2.4 + wobble(radius, i as f32 + 40.0)) / life.max(0.1) * 0.55;
            self.debris.push(Debris {
                keeps: self.keeps_time(pos),
                pos,
                vel: from_angle(angle) * speed,
                life: life * 0.9,
                max_life: life * 0.9,
                color: opaque(lighter(color)),
                size: 3.0 + 3.0 * wobble(radius, i as f32 + 80.0),
            });
        }
    }

    /// Brings lightning down from the sky onto `pos`: a thick bolt that strikes
    /// three times, lighting up the ground, shaking the screen and throwing
    /// sparks up.
    pub fn spawn_strike(&mut self, pos: Vec2, color: Rgb) {
        self.note(Fx::Strike {
            pos: [pos.x, pos.y],
            color,
        });
        let seed: f32 = pos.x * 0.37 + pos.y * 0.71;
        let top: Vec2 = pos + Vec2::new((wobble(seed, 1.0) - 0.5) * SKY_DRIFT, -SKY_HEIGHT);
        self.strikes.push(SkyBolt {
            pos,
            top,
            life: SKY_LIFE,
            seed,
            color: opaque(color),
        });
        self.glare = self.glare.max(0.07);
        self.shake = self.shake.max(11.0);
        self.flashes.push(Flash {
            keeps: self.keeps_time(pos),
            pos,
            radius: 20.0,
            life: 0.08,
            max_life: 0.08,
            color: Color::WHITE,
        });
        for i in 0..16 {
            let angle: f32 = -FRAC_PI_2 + (wobble(seed, i as f32 + 3.0) - 0.5) * 2.8;
            let speed: f32 = 180.0 + 300.0 * wobble(seed, i as f32 + 40.0);
            let life: f32 = 0.3 + 0.2 * wobble(seed, i as f32 + 70.0);
            self.spawn_spark(pos, from_angle(angle) * speed, lighter(color), life, 4.0);
        }
    }

    /// Floats `text` up from `pos`.
    pub fn spawn_popup(&mut self, pos: Vec2, text: String, color: Rgb) {
        self.note(Fx::Popup {
            pos: [pos.x, pos.y],
            text: text.clone(),
            color,
        });
        self.popups.push(Popup {
            pos,
            text,
            life: POPUP_LIFE,
            color: opaque(color),
        });
    }

    /// Shows the damage `amount` a hit did to the thing `id` at `pos`, in the color
    /// of a critical hit, and with a bang, if it was one. It waits its turn after
    /// those of the hits on the same thing before it, and rises the same way.
    pub fn spawn_number(&mut self, id: u32, pos: Vec2, amount: f32, crit: bool) {
        self.note(Fx::Number {
            id,
            pos: [pos.x, pos.y],
            amount,
            crit,
        });
        let index: usize = match self.lines.iter().position(|l: &Line| l.id == id) {
            Some(index) => index,
            None => {
                self.lines.push(Line {
                    id,
                    pos,
                    waiting: VecDeque::new(),
                    rest: 0.0,
                });
                self.lines.len() - 1
            }
        };
        let line: &mut Line = &mut self.lines[index];
        line.pos = pos;
        let full: bool = line.waiting.len() >= NUMBER_LINE;
        match line.waiting.back_mut().filter(|_| full) {
            Some(last) => *last = (last.0 + amount, last.1 || crit),
            None => line.waiting.push_back((amount, crit)),
        }
        self.let_numbers_rise(0.0);
    }

    /// Has each line of numbers waiting let the next one rise once there is room.
    fn let_numbers_rise(&mut self, dt: f32) {
        for line in &mut self.lines {
            line.rest -= dt;
            while line.rest <= 0.0 {
                let Some((amount, crit)) = line.waiting.pop_front() else {
                    break;
                };
                self.numbers.push(Number {
                    pos: line.pos - Vec2::Y * 12.0,
                    amount,
                    crit,
                    life: NUMBER_LIFE,
                });
                let hurry: f32 = if line.waiting.len() >= NUMBER_HURRY { 2.0 } else { 1.0 };
                line.rest = line.rest.max(0.0) + NUMBER_GAP / NUMBER_RISE / hurry;
            }
        }
        self.lines.retain(|l: &Line| !l.waiting.is_empty() || l.rest > 0.0);
    }

    /// Raises the current screen-shake magnitude to at least `amount`, without
    /// noting it down: for what shakes this screen alone.
    pub fn shake_here(&mut self, amount: f32) {
        self.shake = self.shake.max(amount);
    }

    /// Has the whole screen flash white, `amount` of the way.
    pub fn spawn_glare(&mut self, amount: f32) {
        self.note(Fx::Glare(amount));
        self.glare = self.glare.max(amount);
    }

    /// How white the whole screen is flashing, from 0 to 1.
    pub fn glare(&self) -> f32 {
        self.glare
    }

    /// Raises the current screen-shake magnitude to at least `amount`.
    pub fn add_shake(&mut self, amount: f32) {
        self.note(Fx::Shake(amount));
        self.shake = self.shake.max(amount);
    }

    /// Advances and expires every effect, and decays screen shake, by `dt`.
    /// Whether what is made at `pos` keeps time with a ship, being made right by one.
    fn keeps_time(&self, pos: Vec2) -> bool {
        self.ships.iter().any(|ship: &Vec2| (*ship - pos).length() < OURS)
    }

    pub fn update(&mut self, dt: f32, paces: &Paces) {
        self.shake = (self.shake - dt * 25.0).max(0.0);
        self.glare = (self.glare - dt * 2.5).max(0.0);
        let real: f32 = dt;
        let slowed = |keeps: bool, pos: Vec2| -> f32 { if keeps { real } else { real * paces.at(pos) } };

        for p in &mut self.particles {
            let dt: f32 = slowed(p.keeps, p.pos);
            p.pos += p.vel * dt;
            p.vel *= 1.0 - dt * 3.0;
            p.size *= 1.0 - dt * 2.0;
            p.life -= dt;
        }
        self.particles.retain(|p: &Particle| p.life > 0.0);
        cap(&mut self.particles, MOST_PARTICLES);

        for d in &mut self.debris {
            let dt: f32 = slowed(d.keeps, d.pos);
            d.pos += d.vel * dt;
            d.vel *= 1.0 - dt * 1.5;
            d.life -= dt;
        }
        self.debris.retain(|d: &Debris| d.life > 0.0);
        cap(&mut self.debris, MOST_DEBRIS);

        for shard in &mut self.shards {
            let dt: f32 = slowed(shard.keeps, shard.pos);
            shard.pos += shard.vel * dt;
            shard.vel *= 1.0 - dt * 3.0;
            shard.angle += shard.spin * dt;
            shard.life -= dt;
        }
        self.shards.retain(|s: &Shard| s.life > 0.0);
        cap(&mut self.shards, MOST_DEBRIS);

        for puff in &mut self.smoke {
            let dt: f32 = slowed(puff.keeps, puff.pos);
            puff.pos += puff.vel * dt;
            puff.vel *= 1.0 - dt * 1.2;
            puff.radius *= 1.0 + dt * puff.grow;
            puff.life -= dt;
        }
        self.smoke.retain(|s: &Smoke| s.life > 0.0);
        cap(&mut self.smoke, MOST_SMOKE);

        for flash in &mut self.flashes {
            let dt: f32 = slowed(flash.keeps, flash.pos);
            flash.life -= dt;
        }
        self.flashes.retain(|f: &Flash| f.life > 0.0);

        for image in &mut self.afterimages {
            image.life -= dt;
        }
        self.afterimages.retain(|a: &Afterimage| a.life > 0.0);

        for ring in &mut self.rings {
            let dt: f32 = slowed(ring.keeps, ring.pos);
            ring.life -= dt;
        }
        self.rings.retain(|r: &Ring| r.life > 0.0);

        for beam in &mut self.beams {
            beam.life -= dt;
        }
        self.beams.retain(|b: &Beam| b.life > 0.0);

        for wave in &mut self.waves {
            let dt: f32 = slowed(wave.keeps, wave.pos);
            wave.life -= dt;
        }
        self.waves.retain(|w: &Wave| w.life > 0.0);
        cap(&mut self.waves, MOST_WAVES);

        for strike in &mut self.strikes {
            strike.life -= dt;
        }
        self.strikes.retain(|s: &SkyBolt| s.life > 0.0);

        for parry in &mut self.parries {
            parry.life -= dt;
        }
        self.parries.retain(|p: &Parry| p.life > 0.0);
        cap(&mut self.parries, MOST_PARRIES);

        for swallow in &mut self.swallows {
            swallow.life -= dt;
        }
        self.swallows.retain(|s: &Swallow| s.life > 0.0);
        cap(&mut self.swallows, MOST_SWALLOWS);

        for scar in &mut self.scars {
            let dt: f32 = slowed(scar.keeps, scar.from.lerp(scar.to, 0.5));
            scar.life -= dt;
        }
        self.scars.retain(|s: &Scar| s.life > 0.0);
        cap(&mut self.scars, MOST_SCARS);

        for popup in &mut self.popups {
            popup.pos.y -= 45.0 * dt;
            popup.life -= dt;
        }
        self.popups.retain(|p: &Popup| p.life > 0.0);

        for number in &mut self.numbers {
            number.pos.y -= NUMBER_RISE * dt;
            number.life -= dt;
        }
        self.let_numbers_rise(dt);
        self.numbers.retain(|n: &Number| n.life > 0.0);
        cap(&mut self.numbers, MOST_NUMBERS);
    }

    /// The current frame's shake displacement in arena units, oscillating with `time`.
    pub fn shake_offset(&self, time: f32) -> Vec2 {
        if self.shake > 0.0 {
            Vec2::new((time * 60.0).sin() * self.shake, (time * 73.0).cos() * self.shake)
        } else {
            Vec2::ZERO
        }
    }

    /// Draws everything that is light, to be added to what is behind.
    pub fn draw_lights(&self, canvas: &mut Canvas, art: &Art, ship: Ship) {
        self.draw_strikes(canvas, art);
        for scar in &self.scars {
            draw_scar(canvas, art, scar);
        }
        for parry in &self.parries {
            draw_parry(canvas, parry);
        }
        for wave in &self.waves {
            draw_wave(canvas, art, wave);
        }
        for image in &self.afterimages {
            let alpha: f32 = image.life / AFTERIMAGE_LIFE;
            let tint: Color = Color::rgba(0.7, 0.8, 1.0, alpha * alpha * 0.5);
            canvas.image(art.ship(ship, image.facing), image.pos, 1.0, tint);
        }

        for flash in &self.flashes {
            let left: f32 = flash.life / flash.max_life;
            canvas.disc(
                flash.pos,
                flash.radius * (0.5 + 0.5 * left),
                flash.color.with_alpha(left * left),
            );
        }

        for ball in self.smoke.iter().filter(|s: &&Smoke| s.glows) {
            let left: f32 = ball.life / ball.max_life;
            canvas.disc(
                ball.pos,
                ball.radius,
                cooled(left * 0.8, ball.color).with_alpha(0.3 + 0.4 * left),
            );
        }

        for p in &self.particles {
            let alpha: f32 = (p.life / p.max_life).clamp(0.0, 1.0);
            let color: Color = if p.fire { cooled(alpha, p.color) } else { p.color };
            canvas.square(p.pos, p.size, color.with_alpha(alpha * 0.7));
        }

        for shard in &self.shards {
            let left: f32 = (shard.life / shard.max_life * 1.6).min(1.0);
            let half: Vec2 = from_angle(shard.angle) * (shard.length / 2.0);
            canvas.line(shard.pos - half, shard.pos + half, 2.0 * PIXEL, shard.color.with_alpha(left));
        }

        for ring in &self.rings {
            let left: f32 = ring.life / RING_LIFE;
            canvas.ring(ring.pos, ring.radius * (1.0 - left * left), ring.color.with_alpha(left * 0.8));
        }

        for beam in &self.beams {
            let left: f32 = beam.life / BEAM_LIFE;
            let flicker: f32 = left * (0.65 + 0.35 * (beam.life * 140.0).sin());
            let points: Vec<Vec2> = bolt(beam.from, beam.to, (beam.life * 30.0).floor());
            for pair in points.windows(2) {
                canvas.line(pair[0], pair[1], 9.0, beam.color.with_alpha(flicker * 0.35));
            }
            let core: Color = Color::WHITE.lerp(beam.color, 0.25).with_alpha(flicker);
            for pair in points.windows(2) {
                canvas.line(pair[0], pair[1], 3.0, core);
            }
            for (k, &fork) in points.iter().enumerate().skip(1).step_by(3).take(2) {
                let away: Vec2 = from_angle(wobble(beam.life.floor() + k as f32, 3.0) * TAU) * (BOLT_STEP * 0.8);
                let tip: Vec2 = fork + away;
                let bend: Vec2 = fork.lerp(tip, 0.5) + Vec2::new(-away.y, away.x) * 0.3;
                canvas.line(fork, bend, 3.0, beam.color.with_alpha(flicker * 0.8));
                canvas.line(bend, tip, 3.0, beam.color.with_alpha(flicker * 0.5));
            }
        }
    }

    /// Draws lightning from the sky: the ground it lights up, fading, and the
    /// bolt itself in each of its strokes, a new shape each time.
    fn draw_strikes(&self, canvas: &mut Canvas, art: &Art) {
        for strike in &self.strikes {
            let left: f32 = strike.life / SKY_LIFE;
            canvas.sized(&art.glow, strike.pos, 300.0, strike.color.with_alpha(0.55 * left * left));
            let age: f32 = SKY_LIFE - strike.life;
            let Some(stroke) = SKY_STROKES
                .iter()
                .position(|&(from, to): &(f32, f32)| age >= from && age < to)
            else {
                continue;
            };
            let strength: f32 = 1.0 - stroke as f32 * 0.25;
            let points: Vec<Vec2> = sky_bolt(strike.top, strike.pos, strike.seed * 3.1 + stroke as f32);
            for (width, alpha) in [(33.0, 0.16), (15.0, 0.4)] {
                for pair in points.windows(2) {
                    canvas.line(pair[0], pair[1], width, strike.color.with_alpha(alpha * strength));
                }
            }
            for pair in points.windows(2) {
                canvas.line(pair[0], pair[1], 6.0, Color::WHITE.with_alpha(strength));
            }
        }
    }

    /// Draws the foes going down lampreys' mouths, pulled in faster and faster,
    /// shrinking and flushing pink.
    pub fn draw_swallowed(&self, canvas: &mut Canvas, art: &Art) {
        for swallow in &self.swallows {
            let gone: f32 = 1.0 - swallow.life / SWALLOW_LIFE;
            let pos: Vec2 = swallow.from.lerp(swallow.to, gone * gone);
            let tint: Color = Color::WHITE.lerp(Color::rgb(1.0, 0.43, 0.63), gone);
            canvas.image(art.enemy(swallow.kind, false), pos, 1.0 - 0.85 * gone, tint);
        }
    }

    /// Draws what is solid of explosions, over the ships: chunks and smoke.
    pub fn draw_matter(&self, canvas: &mut Canvas) {
        for d in &self.debris {
            let alpha: f32 = (d.life / (d.max_life * 0.3)).min(1.0);
            canvas.line(d.pos - d.vel * 0.04, d.pos, d.size * 0.5, d.color.with_alpha(alpha * 0.6));
            canvas.square(d.pos, d.size, d.color.with_alpha(alpha));
        }
        for puff in self.smoke.iter().filter(|s: &&Smoke| !s.glows) {
            let left: f32 = puff.life / puff.max_life;
            draw_puff(
                canvas,
                (puff.pos, puff.radius),
                puff.color.with_alpha(puff.color.a * left),
                puff.max_life,
            );
        }
    }

    /// Draws the popups.
    pub fn draw_popups(&self, canvas: &mut Canvas) {
        for number in self.numbers.iter().filter(|_| self.show_numbers) {
            let left: f32 = number.life / NUMBER_LIFE;
            let alpha: f32 = (left * 3.0).min(1.0);
            let (words, color): (String, Color) = if number.crit {
                (format!("{:.0}!", number.amount.max(1.0)), opaque(CRIT_COLOR))
            } else {
                (format!("{:.0}", number.amount.max(1.0)), Color::rgb(1.0, 1.0, 0.92))
            };
            let style: Style = Style::Tiny;
            let Vec2 { x, y } = number.pos;
            canvas.text_centered(&words, x + PIXEL, y + PIXEL, style, Color::rgba(0.0, 0.0, 0.0, 0.6 * alpha));
            canvas.text_centered(&words, x, y, style, color.with_alpha(alpha));
        }
        for popup in self
            .popups
            .iter()
            .filter(|p: &&Popup| !(self.show_numbers && p.text == CRIT_WORD))
        {
            let alpha: f32 = (popup.life / POPUP_LIFE * 2.0).min(1.0);
            let Vec2 { x, y } = popup.pos;
            canvas.text_centered(&popup.text, x, y, Style::Tiny, popup.color.with_alpha(alpha));
        }
    }
}

/// A number from 0 to 1 that looks random but is always the same for the same
/// `seed` and `k`.
fn wobble(seed: f32, k: f32) -> f32 {
    ((seed * 12.9898 + k * 78.233).sin() * 43_758.547).fract().abs()
}

/// The kinks of a bolt of lightning from `from` to `to`, a new shape for every
/// `shape`, its ends where they are.
fn bolt(from: Vec2, to: Vec2, shape: f32) -> Vec<Vec2> {
    let gap: Vec2 = to - from;
    let steps: usize = ((gap.length() / BOLT_STEP) as usize).clamp(2, 24);
    let side: Vec2 = Vec2::new(-gap.y, gap.x).normalise();
    (0..=steps)
        .map(|i: usize| {
            let along: Vec2 = from.lerp(to, i as f32 / steps as f32);
            let ends: bool = i == 0 || i == steps;
            let kink: f32 = if ends {
                0.0
            } else {
                (wobble(shape, i as f32) - 0.5) * 2.0 * BOLT_KINK
            };
            along + side * kink
        })
        .collect()
}

/// Draws a puff of smoke `color`, `radius` across about `pos`, as a few lumps
/// of it, darker at the bottom and lit from above. `seed` sets the way the lumps
/// lie.
pub fn draw_puff(canvas: &mut Canvas, (pos, radius): (Vec2, f32), color: Color, seed: f32) {
    let deep: Color = color.lerp(Color::BLACK, 0.35).with_alpha(color.a);
    let lump: Vec2 = from_angle(seed * 91.7) * radius * 0.45;
    canvas.disc(pos + lump, radius * 0.75, deep);
    canvas.disc(pos - lump, radius * 0.8, deep);
    canvas.disc(pos, radius, color);
    let lit: Color = color.lerp(Color::WHITE, 0.25).with_alpha(color.a * 0.7);
    canvas.disc(pos + Vec2::new(-0.25, -0.3) * radius, radius * 0.55, lit);
}

/// Draws a shockwave's front all the way round, and a fainter echo just behind
/// it, its crests flickering as the front cools from white through its color to
/// a darker one.
fn draw_wave(canvas: &mut Canvas, art: &Art, wave: &Wave) {
    let spent: f32 = 1.0 - wave.life / wave.max_life;
    let reach: f32 = wave.radius * (1.0 - (1.0 - spent).powi(3));
    let left: f32 = (1.0 - spent).powf(0.7);
    let look: usize = (spent * 14.0) as usize;
    let heat: Color = cooling(wave.color, spent);
    for (radius, alpha) in [(reach, left), (reach * ECHO, left * 0.25)] {
        let crests: usize = ((TAU * radius / CREST_STEP).ceil() as usize).max(6);
        for i in 0..crests {
            let angle: f32 = i as f32 / crests as f32 * TAU;
            let flicker: f32 = 0.75 + 0.25 * wobble(i as f32, look as f32);
            let sprite: &Sprite = art.crest(look + i, angle);
            canvas.image(
                sprite,
                wave.pos + from_angle(angle) * radius,
                1.0,
                heat.with_alpha(alpha * flicker),
            );
        }
    }
}

/// What color a shockwave of `color` glows with `spent` of it gone: white hot,
/// then its own color lit up, then its own, then darker.
fn cooling(color: Rgb, spent: f32) -> Color {
    let stops: [Color; 4] = [
        Color::WHITE,
        opaque(lighter(color)),
        opaque(color),
        opaque(darker(color)),
    ];
    let along: f32 = spent.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let step: usize = (along as usize).min(stops.len() - 2);
    stops[step].lerp(stops[step + 1], along - step as f32)
}

/// The kinks of lightning from the sky, from `from` down to `to`, wider than
/// those of a bolt between two things, a new shape for every `shape`.
fn sky_bolt(from: Vec2, to: Vec2, shape: f32) -> Vec<Vec2> {
    let gap: Vec2 = to - from;
    let side: Vec2 = Vec2::new(-gap.y, gap.x).normalise();
    (0..=SKY_KINKS)
        .map(|i: usize| {
            let along: Vec2 = from.lerp(to, i as f32 / SKY_KINKS as f32);
            let ends: bool = i == 0 || i == SKY_KINKS;
            let kink: f32 = if ends {
                0.0
            } else {
                (wobble(shape, i as f32) - 0.5) * 2.0 * SKY_KINK
            };
            along + side * kink
        })
        .collect()
}

/// What color fire lit in `hue` is with `left` of its life to go, in steps: the
/// colors of [`FIRE`] if that is its own, or else from near white through the hue
/// itself down to embers of it.
fn cooled(left: f32, hue: Color) -> Color {
    let step: usize = (((1.0 - left) * FIRE.len() as f32) as usize).min(FIRE.len() - 1);
    if hue == opaque(FIRE[0]) {
        return opaque(FIRE[step]);
    }
    [
        hue.lerp(Color::WHITE, 0.8),
        hue.lerp(Color::WHITE, 0.35),
        hue,
        hue.lerp(Color::BLACK, 0.55),
        hue.lerp(Color::BLACK, 0.85),
    ][step]
}

fn lighter((r, g, b): Rgb) -> Rgb {
    let up = |c: u8| -> u8 { c.saturating_add((255 - c) / 2) };
    (up(r), up(g), up(b))
}

fn darker((r, g, b): Rgb) -> Rgb {
    (r / 2, g / 2, b / 2)
}

/// Lets go of the oldest of `effects` beyond the `most` there can be.
fn cap<T>(effects: &mut Vec<T>, most: usize) {
    if effects.len() > most {
        effects.drain(..effects.len() - most);
    }
}

#[cfg(test)]
impl Effects {
    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{Device, DeviceKind};

    #[test]
    fn numbers_of_quick_hits_rise_one_after_another_in_a_column_without_covering_each_other() {
        let mut fx: Effects = Effects::new();
        let mut shown: f32 = 0.0;
        for k in 0..8 {
            fx.spawn_number(7, Vec2::new(300.0, 300.0), 10.0 + k as f32, k == 3);
        }
        fx.spawn_number(8, Vec2::new(600.0, 300.0), 5.0, false);
        let mut seen: usize = 0;
        for _ in 0..240 {
            let heights: Vec<f32> = fx
                .numbers
                .iter()
                .filter(|n: &&Number| (n.pos.x - 300.0).abs() < 1e-3)
                .map(|n: &Number| n.pos.y)
                .collect();
            for (k, a) in heights.iter().enumerate() {
                assert!(
                    heights[k + 1..]
                        .iter()
                        .all(|b: &f32| (a - b).abs() >= NUMBER_GAP / 2.0 - 1e-3)
                );
            }
            assert!(fx.numbers.iter().all(|n: &Number| [300.0, 600.0].contains(&n.pos.x)));
            seen = seen.max(fx.numbers.len());
            shown += fx
                .numbers
                .iter()
                .filter(|n: &&Number| n.life == NUMBER_LIFE)
                .map(|n: &Number| n.amount)
                .sum::<f32>();
            fx.update(1.0 / 60.0, &Paces::default());
        }
        assert!(seen >= 3);
        assert!((shown - (8.0 * 10.0 + 28.0 + 5.0)).abs() < 1e-3);
    }

    #[test]
    fn what_a_ship_makes_keeps_time_with_it_in_a_field_and_the_rest_slows() {
        let mut fx: Effects = Effects::new();
        fx.ships = vec![Vec2::ZERO];
        fx.spawn_spark(Vec2::ZERO, Vec2::Y * 100.0, (255, 255, 255), 1.0, 4.0);
        fx.spawn_spark(Vec2::X * 120.0, Vec2::Y * 100.0, (255, 255, 255), 1.0, 4.0);
        fx.spawn_spark(Vec2::X * 900.0, Vec2::Y * 100.0, (255, 255, 255), 1.0, 4.0);
        let field: Device = Device::new(DeviceKind::Field, (Vec2::ZERO, 0.0), (300.0, 3.0), 0);
        fx.update(0.1, &Paces::of(&[field]));

        let moved: Vec<f32> = fx.particles.iter().map(|p: &Particle| p.pos.y).collect();
        assert_eq!(moved[0], moved[2]);
        assert!(moved[1] < moved[0] * 0.5);
    }

    #[test]
    fn explosions_never_pile_up_past_what_a_phone_can_draw() {
        let mut fx: Effects = Effects::new();
        for i in 0..400 {
            fx.spawn_explosion(Vec2::splat(i as f32), Size::Huge, Burn::Fire, (255, 0, 0), i as f32);
            fx.update(0.001, &Paces::default());
        }
        assert!(fx.particle_count() <= MOST_PARTICLES);
        assert!(fx.debris.len() <= MOST_DEBRIS && fx.smoke.len() <= MOST_SMOKE);
    }

    #[test]
    fn an_explosion_crosses_the_network_whole() {
        let mut host: Effects = Effects::new();
        host.record();
        host.spawn_explosion(Vec2::new(3.0, 4.0), Size::Huge, Burn::Fire, (10, 20, 30), 7.0);
        let recorded: Vec<Fx> = host.take_recorded();
        assert_eq!(recorded.len(), 1);

        let mut guest: Effects = Effects::new();
        guest.replay(recorded);
        assert_eq!(guest.particle_count(), host.particle_count());
        assert_eq!(guest.waves.len(), 1);
    }

    #[test]
    fn shockwaves_cross_the_network_and_never_pile_up() {
        let mut host: Effects = Effects::new();
        host.record();
        host.spawn_wave(Vec2::ZERO, 900.0, 1.0, (255, 255, 255));
        let mut guest: Effects = Effects::new();
        guest.replay(host.take_recorded());
        assert_eq!(guest.waves.len(), 1);

        for _ in 0..200 {
            guest.spawn_wave(Vec2::ZERO, 900.0, 1.0, (255, 255, 255));
            guest.update(0.001, &Paces::default());
        }
        assert!(guest.waves.len() <= MOST_WAVES && guest.debris.len() <= MOST_DEBRIS);
    }

    #[test]
    fn a_shockwave_cools_from_white_to_darker_than_its_color() {
        let start: Color = cooling((200, 100, 50), 0.0);
        let end: Color = cooling((200, 100, 50), 1.0);
        assert!(start.r > 0.99 && start.g > 0.99 && start.b > 0.99);
        assert!(end.r < 200.0 / 255.0 && end.g < 100.0 / 255.0);
    }

    #[test]
    fn lightning_from_the_sky_crosses_the_network_and_fades() {
        let mut host: Effects = Effects::new();
        host.record();
        host.spawn_strike(Vec2::new(5.0, 6.0), (190, 220, 255));
        let recorded: Vec<Fx> = host.take_recorded();
        assert_eq!(recorded.len(), 1);

        let mut guest: Effects = Effects::new();
        guest.replay(recorded);
        assert_eq!(guest.strikes.len(), 1);
        assert_eq!(guest.particle_count(), host.particle_count());
        guest.update(SKY_LIFE, &Paces::default());
        assert!(guest.strikes.is_empty());
    }
}
