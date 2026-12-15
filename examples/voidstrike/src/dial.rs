//! What bent time looks like: the field a chrono holds up, the debts its charged
//! shot opens, what is slow to open up in a field, and beams.

use std::f32::consts::{FRAC_PI_2, TAU};

use redixel::prelude::{Color, Vec2};

use crate::{
    common::{PIXEL, from_angle, opaque},
    device::{Device, DeviceKind},
    font::Style,
    pace::{Late, OPENING},
    view::{Canvas, snapped},
    world::World,
};

const SILVER: Color = Color::rgb(0.66, 0.74, 0.95);
const GOLD: Color = Color::rgb(1.0, 0.62, 0.16);
const VIOLET: Color = Color::rgb(0.42, 0.3, 1.0);

/// How long a field takes to swing open, how many times a second its rim ticks on,
/// and how far apart the dust hanging still in it is.
const SWING: f32 = 0.3;
const TICKS: f32 = 2.0;
const DUST: f32 = 54.0;

/// A number from 0 to 1 that looks random but is the same for the same `k`.
fn scatter(k: f32) -> f32 {
    (((k * 12.9898).sin() * 43_758.547).fract()).abs()
}

/// Swings out past 1 and back as `t` goes from 0 to 1.
fn overshoot(t: f32) -> f32 {
    let t: f32 = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.7 * t.powi(3) + 1.7 * t.powi(2)
}

/// How far on a clockwork hand is that moves once every beat and settles at once.
fn ticking(time: f32) -> f32 {
    time.floor() + overshoot((time.fract() * 5.0).min(1.0))
}

/// Draws whatever bends time, under the ships.
pub fn draw_bent(world: &World, canvas: &mut Canvas) {
    for device in &world.devices {
        match device.kind {
            DeviceKind::Field => draw_field(world, canvas, device),
            DeviceKind::Debt => draw_debt(world, canvas, device),
            DeviceKind::Dome | DeviceKind::Turret => {}
        }
    }
    for (left, late) in &world.late {
        draw_late(canvas, late, *left, world.time);
    }
}

/// Draws a chrono's field: its rim, its hands, and the dust hanging in it.
fn draw_field(world: &World, canvas: &mut Canvas, field: &Device) {
    let open: f32 = overshoot(field.held / SWING);
    let reach: f32 = field.reach * open;
    let left: f32 = (field.timer / field.life).clamp(0.0, 1.0);
    let ending: bool = left < 0.2 && (world.time * 14.0).fract() < 0.5;
    let strength: f32 = if ending { 0.4 } else { 1.0 };
    let at = |angle: f32, away: f32| -> Vec2 { field.pos + from_angle(angle) * (reach * away) };

    draw_dust(canvas, field.pos, reach, (world.time, strength));
    canvas.disc(field.pos, reach, VIOLET.with_alpha(0.012 * strength));
    canvas.ring(field.pos, reach, SILVER.with_alpha(0.9 * strength));
    canvas.ring(field.pos, reach * 0.9, SILVER.with_alpha(0.3 * strength));
    let turn: f32 = ticking(world.time * TICKS) * TAU / 60.0;
    for k in 0..60 {
        let angle: f32 = turn + TAU * k as f32 / 60.0;
        let big: bool = k % 5 == 0;
        let (inner, wide, tone): (f32, f32, Color) = if big {
            (0.91, 2.0 * PIXEL, GOLD)
        } else {
            (0.96, PIXEL, SILVER)
        };
        canvas.line(
            at(angle, inner),
            at(angle, 0.99),
            wide,
            tone.with_alpha(if big { 0.9 } else { 0.5 } * strength),
        );
    }
    for (k, numeral) in ["XII", "III", "VI", "IX"].into_iter().enumerate() {
        let spot: Vec2 = snapped(at(-FRAC_PI_2 + TAU * k as f32 / 4.0, 0.79));
        let tall: f32 = Style::Small.height() / 2.0;
        canvas.text_centered(numeral, spot.x, spot.y - tall, Style::Small, GOLD.with_alpha(0.75 * strength));
    }
    draw_hands(canvas, field.pos, reach * 0.72, (1.0 - left, 0.55 * strength));
}

/// Draws the hands of a clock `reach` across, `spent` of the way round, leaving the
/// ship in the middle clear.
fn draw_hands(canvas: &mut Canvas, middle: Vec2, reach: f32, (spent, strength): (f32, f32)) {
    for (turns, long, wide, tone) in [(1.0, 1.0, PIXEL, SILVER), (1.0 / 12.0, 0.62, 2.0 * PIXEL, GOLD)] {
        let dir: Vec2 = from_angle(-FRAC_PI_2 + TAU * spent * turns);
        let side: Vec2 = Vec2::new(-dir.y, dir.x) * (2.5 * PIXEL);
        let (root, tip): (Vec2, Vec2) = (middle + dir * 36.0, middle + dir * (reach * long).max(40.0));
        let neck: Vec2 = tip - dir * 18.0;
        canvas.line(root, neck, wide, tone.with_alpha(strength));
        for out in [side, -side] {
            canvas.line(neck + out, tip, PIXEL, tone.with_alpha(strength));
        }
    }
}

/// Draws dust hanging still in space wherever a field goes, each grain shivering
/// and glinting now and then as if about to fall.
fn draw_dust(canvas: &mut Canvas, middle: Vec2, reach: f32, (time, strength): (f32, f32)) {
    let cells: i32 = (reach / DUST).ceil() as i32;
    let home: Vec2 = Vec2::new((middle.x / DUST).floor(), (middle.y / DUST).floor());
    for row in -cells..=cells {
        for col in -cells..=cells {
            let cell: Vec2 = home + Vec2::new(col as f32, row as f32);
            let own: f32 = cell.x * 7.31 + cell.y * 91.7;
            let offset: Vec2 = Vec2::new(scatter(own), scatter(own + 3.7));
            let pos: Vec2 = (cell + offset) * DUST;
            let away: f32 = (pos - middle).length() / reach;
            if away > 0.95 {
                continue;
            }
            let glint: f32 = (time * 0.6 + scatter(own + 9.1)).fract();
            let lit: f32 = if glint < 0.12 { 1.0 } else { 0.35 };
            let shiver: Vec2 = Vec2::X * ((time * 31.0 + own).sin() * PIXEL * 0.5);
            let edge: f32 = ((1.0 - away) * 4.0).min(1.0);
            let tone: Color = if scatter(own + 5.5) < 0.25 { GOLD } else { SILVER };
            canvas.square(pos + shiver, PIXEL, tone.with_alpha(lit * edge * strength));
        }
    }
}

/// Draws a debt of time running out: what it adds up to, and how long it has yet.
fn draw_debt(world: &World, canvas: &mut Canvas, debt: &Device) {
    let spent: f32 = (1.0 - debt.timer / debt.life).clamp(0.0, 1.0);
    let open: f32 = if debt.again {
        1.0
    } else {
        overshoot(spent * debt.life / SWING)
    };
    let reach: f32 = debt.reach * open;
    let rush: f32 = spent.powi(3);
    let hot: Color = SILVER.lerp(GOLD, spent);
    let at = |angle: f32, away: f32| -> Vec2 { debt.pos + from_angle(angle) * (reach * away) };
    let shiver: f32 = (world.time * 70.0).sin() * rush * PIXEL;

    canvas.disc(debt.pos, reach, VIOLET.with_alpha(0.012 + 0.03 * rush));
    let steps: usize = (spent * 48.0) as usize;
    for k in 0..steps {
        let (a, b): (f32, f32) = (k as f32 / 48.0, (k + 1) as f32 / 48.0);
        let near: f32 = (k as f32 / steps as f32).powi(2);
        let (from, to): (Vec2, Vec2) = (at(-FRAC_PI_2 + TAU * a, 0.86), at(-FRAC_PI_2 + TAU * b, 0.86));
        canvas.wedge([debt.pos, from, to], GOLD.with_alpha(0.012 + 0.09 * near * near));
    }
    canvas.ring(debt.pos, reach, hot);
    canvas.ring(debt.pos, reach * 0.87, hot.with_alpha(0.45));
    for k in 0..12 {
        let angle: f32 = -FRAC_PI_2 + TAU * k as f32 / 12.0;
        let due: bool = k as f32 / 12.0 <= spent;
        let tone: Color = if due { GOLD } else { SILVER.with_alpha(0.5) };
        canvas.line(at(angle, 0.88), at(angle, 0.98), 2.0 * PIXEL, tone);
    }
    let hand: Vec2 = from_angle(-FRAC_PI_2 + TAU * spent);
    canvas.line(
        debt.pos - hand * 12.0,
        debt.pos + hand * (reach * 0.84),
        2.0 * PIXEL,
        Color::WHITE,
    );
    canvas.square(debt.pos, 4.0 * PIXEL, GOLD);

    if debt.owed >= 1.0 {
        let grown: Style = if debt.owed > 400.0 { Style::Small } else { Style::Fine };
        let lift: f32 = reach * 0.5 + grown.height();
        let words: String = format!("{:.0}", debt.owed);
        canvas.text_centered(
            &words,
            debt.pos.x + shiver,
            debt.pos.y - lift,
            grown,
            hot.lerp(Color::WHITE, 0.4),
        );
    }
}

/// Draws what blew up in a field opening up: how far it will reach, and its fire
/// swelling a little at a time inside.
fn draw_late(canvas: &mut Canvas, late: &Late, left: f32, time: f32) {
    let ((pos, radius), color): ((Vec2, f32), Color) = (late.place(), opaque(late.color()));
    let grown: f32 = (1.0 - left / OPENING).clamp(0.0, 1.0);
    let swell: f32 = radius * (0.12 + 0.5 * grown * grown);
    let throb: f32 = 1.0 + 0.06 * (time * 40.0).sin();
    canvas.ring(pos, radius, color.with_alpha(0.35 + 0.5 * grown));
    canvas.disc(pos, swell * throb, color.with_alpha(0.35));
    canvas.disc(pos, swell * 0.6 * throb, color.lerp(Color::WHITE, 0.6).with_alpha(0.7));
    for k in 0..14 {
        let angle: f32 = TAU * (k as f32 + scatter(k as f32 + pos.x)) / 14.0;
        let out: f32 = swell * (1.0 + 0.5 * scatter(k as f32 + pos.y));
        let dir: Vec2 = from_angle(angle);
        canvas.line(pos + dir * (out * 0.8), pos + dir * out, 2.0 * PIXEL, color.with_alpha(0.8));
    }
}

/// Draws a beam of light along `path`, `wide` across at its brightest.
pub fn draw_beam(canvas: &mut Canvas, path: &[Vec2], (wide, color): (f32, Color)) {
    for (share, tone) in [(2.0, color.with_alpha(0.35)), (1.0, color), (0.4, Color::WHITE)] {
        for piece in path.windows(2) {
            canvas.line(piece[0], piece[1], wide * share, tone);
        }
    }
}
