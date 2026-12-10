use std::f32::consts::TAU;

use redixel::prelude::{Color, Vec2};

use crate::{
    art::Art,
    common::{Rgb, from_angle, opaque},
    font::Style,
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

/// A single short-lived spark drifting outward from its spawn point.
struct Particle {
    pos:      Vec2,
    vel:      Vec2,
    life:     f32,
    max_life: f32,
    color:    Color,
    size:     f32,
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
}

/// A flash of light between two points.
struct Beam {
    from:  Vec2,
    to:    Vec2,
    life:  f32,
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
const BEAM_LIFE: f32 = 0.15;
const POPUP_LIFE: f32 = 0.7;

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
    Warp {
        from:   [f32; 2],
        to:     [f32; 2],
        facing: f32,
    },
    Shake(f32),
}

/// A self-contained cosmetic system — particles, after-images, shockwaves,
/// beams, popups, and screen shake — with no knowledge of game logic. The game
/// drives it. While `recorded`, it also notes down every [`Fx`] it is asked for.
#[derive(Default)]
pub struct Effects {
    particles:   Vec<Particle>,
    afterimages: Vec<Afterimage>,
    rings:       Vec<Ring>,
    beams:       Vec<Beam>,
    popups:      Vec<Popup>,
    shake:       f32,
    recorded:    Option<Vec<Fx>>,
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
                Fx::Wisp { from, to, color } => self.spawn_wisp(at(from), at(to), color),
                Fx::Popup { pos, text, color } => self.spawn_popup(at(pos), text, color),
                Fx::Warp { from, to, facing } => self.spawn_warp(at(from), at(to), facing),
                Fx::Shake(amount) => self.add_shake(amount),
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
            pos,
            vel,
            life,
            max_life: life,
            color: opaque(color),
            size,
        });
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

    /// Raises the current screen-shake magnitude to at least `amount`, without
    /// noting it down: for what shakes this screen alone.
    pub fn shake_here(&mut self, amount: f32) {
        self.shake = self.shake.max(amount);
    }

    /// Raises the current screen-shake magnitude to at least `amount`.
    pub fn add_shake(&mut self, amount: f32) {
        self.note(Fx::Shake(amount));
        self.shake = self.shake.max(amount);
    }

    /// Advances and expires every effect, and decays screen shake, by `dt`.
    pub fn update(&mut self, dt: f32) {
        self.shake = (self.shake - dt * 25.0).max(0.0);

        for p in &mut self.particles {
            p.pos += p.vel * dt;
            p.vel *= 1.0 - dt * 3.0;
            p.size *= 1.0 - dt * 2.0;
            p.life -= dt;
        }
        self.particles.retain(|p: &Particle| p.life > 0.0);

        for image in &mut self.afterimages {
            image.life -= dt;
        }
        self.afterimages.retain(|a: &Afterimage| a.life > 0.0);

        for ring in &mut self.rings {
            ring.life -= dt;
        }
        self.rings.retain(|r: &Ring| r.life > 0.0);

        for beam in &mut self.beams {
            beam.life -= dt;
        }
        self.beams.retain(|b: &Beam| b.life > 0.0);

        for popup in &mut self.popups {
            popup.pos.y -= 45.0 * dt;
            popup.life -= dt;
        }
        self.popups.retain(|p: &Popup| p.life > 0.0);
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
        for image in &self.afterimages {
            let alpha: f32 = image.life / AFTERIMAGE_LIFE;
            let tint: Color = Color::rgba(0.7, 0.8, 1.0, alpha * alpha * 0.5);
            canvas.image(art.ship(ship, image.facing), image.pos, 1.0, tint);
        }

        for p in &self.particles {
            let alpha: f32 = (p.life / p.max_life).clamp(0.0, 1.0);
            canvas.square(p.pos, p.size, p.color.with_alpha(alpha * 0.7));
        }

        for ring in &self.rings {
            let left: f32 = ring.life / RING_LIFE;
            canvas.ring(ring.pos, ring.radius * (1.0 - left * left), ring.color.with_alpha(left * 0.8));
        }

        for beam in &self.beams {
            let left: f32 = beam.life / BEAM_LIFE;
            let side: Vec2 = Vec2::new(beam.from.y - beam.to.y, beam.to.x - beam.from.x).normalise();
            let mut last: Vec2 = beam.from;
            for i in 1..=6 {
                let along: Vec2 = beam.from.lerp(beam.to, i as f32 / 6.0);
                let kink: f32 = if i == 6 {
                    0.0
                } else {
                    (i as f32 * 12.9 + beam.life * 90.0).sin() * 14.0
                };
                let next: Vec2 = along + side * kink;
                canvas.line(last, next, 6.0, beam.color.with_alpha(left));
                last = next;
            }
        }
    }

    /// Draws the popups.
    pub fn draw_popups(&self, canvas: &mut Canvas) {
        for popup in &self.popups {
            let alpha: f32 = (popup.life / POPUP_LIFE * 2.0).min(1.0);
            let Vec2 { x, y } = popup.pos;
            canvas.text_centered(&popup.text, x, y, Style::Tiny, popup.color.with_alpha(alpha));
        }
    }
}

#[cfg(test)]
impl Effects {
    pub fn particle_count(&self) -> usize {
        self.particles.len()
    }
}
