use std::f32::consts::TAU;

use redixel::prelude::{Camera2d, Color, Layer, Vec2};

use crate::{
    art::{Art, THEMES},
    common::{FINAL_WAVE, PIXEL, Rgb, VIEW_SIZE, WAVE_CLEAR_DELAY, from_angle, opaque},
    enemy::{Enemy, WaveEvent},
    font::Style,
    headline::{self, Headline},
    render::theme_of,
    view::{Bounds, Canvas, ui_camera},
    weapon::WeaponType,
    world::{PickupKind, Player, World},
};

pub const GOLD: Rgb = (255, 210, 80);
pub const GREEN: Rgb = (90, 255, 130);
pub const RED: Rgb = (255, 70, 70);
pub const DIM: Color = Color::rgb(0.3, 0.32, 0.4);

/// The middle of the screen.
pub const MID: f32 = VIEW_SIZE.x / 2.0;

/// What darkens the map behind a menu, under the headlines.
const OVERLAY_LAYER: Layer = Layer(980);

/// How dark the map gets behind the upgrade tree, and how long it takes to fade
/// there once a wave is cleared, in seconds.
pub const TREE_SHADE: f32 = 0.88;
const CLEAR_FADE: f32 = 0.6;

/// How far the arcs of a charged shot are from the cursor, to begin with and
/// once it is full.
const LOCK_OPEN: f32 = 63.0;
const LOCK_SHUT: f32 = 33.0;

/// How long the banner of a wave stays, in seconds.
const BANNER_TIME: f32 = 2.2;

pub fn draw_hud(canvas: &mut Canvas, art: &Art, world: &World, bounds: Bounds) {
    let player: &Player = &world.player;
    let ship_color: Color = opaque(world.ship_color());
    let (left, top): (f32, f32) = (bounds.min.x + 15.0, bounds.min.y + 15.0);

    let max_health: f32 = world.loadout.max_health();
    let health: f32 = player.health.max(0.0);
    let health_color: Color = if health < max_health * 0.3 {
        Color::from_rgba8(200, 50, 50, 255)
    } else {
        Color::from_rgba8(50, 150, 80, 255)
    };
    canvas.bar(Vec2::new(left, top), Vec2::new(180.0, 21.0), health / max_health, health_color);
    let figures: String = format!("{}/{}", health.ceil(), max_health);
    canvas.text(&figures, Vec2::new(left + 6.0, top + 3.0), Style::Tiny, Color::WHITE);

    canvas.bar(Vec2::new(left, top + 24.0), Vec2::new(180.0, 6.0), player.energy, ship_color);
    let charge_color: Color = if player.charge >= 1.0 {
        Color::WHITE
    } else {
        opaque(GOLD)
    };
    canvas.bar(Vec2::new(left, top + 33.0), Vec2::new(180.0, 6.0), player.charge, charge_color);
    draw_weapons(canvas, art, player, Vec2::new(left, top + 51.0));

    let wave: String = if world.wave <= FINAL_WAVE {
        format!("WAVE {}/{FINAL_WAVE}", world.wave)
    } else {
        format!("WAVE {}", world.wave)
    };
    canvas.text_centered(&wave, MID, top, Style::Small, Color::WHITE);
    if let Some(event) = world.event.name() {
        canvas.text_centered(event, MID, top + 27.0, Style::Tiny, opaque(GOLD));
    }

    let corner: Vec2 = Vec2::new(bounds.max.x - 15.0, top);
    canvas.text_right(&format!("{}", world.score), corner, Style::Small, Color::WHITE);
    if world.multiplier() > 1 {
        let combo: String = format!("COMBO X{}", world.multiplier());
        canvas.text_right(&combo, corner + Vec2::Y * 27.0, Style::Tiny, opaque(GOLD));
    }
    if world.loadout.points > 0 {
        let points: String = format!("TAB: UPGRADES +{}", world.loadout.points);
        canvas.text_right(&points, corner + Vec2::Y * 48.0, Style::Tiny, ship_color);
    }

    if let Some(boss) = world.enemies.iter().find(|e: &&Enemy| e.kind.is_boss()) {
        let size: Vec2 = Vec2::new(480.0, 12.0);
        let pos: Vec2 = Vec2::new(MID - size.x / 2.0, bounds.max.y - 30.0);
        let name: String = format!("{:?}", boss.kind);
        canvas.bar(pos, size, boss.health / boss.max_health, opaque(boss.kind.stats().color));
        canvas.text_centered(&name, MID, pos.y - 21.0, Style::Tiny, Color::WHITE);
    }

    draw_banner(canvas, world, bounds);
}

/// Draws the two weapons carried, the one in hand lit up.
fn draw_weapons(canvas: &mut Canvas, art: &Art, player: &Player, pos: Vec2) {
    let shade = |weapon: WeaponType| -> Color {
        let color: Color = opaque(weapon.color());
        if player.weapon() == weapon {
            color
        } else {
            color.lerp(Color::BLACK, 0.75)
        }
    };
    canvas.text(WeaponType::Pulse.name(), pos, Style::Tiny, shade(WeaponType::Pulse));

    let Some(special) = player.special else { return };
    let row: Vec2 = pos + Vec2::Y * 30.0;
    let icon: Vec2 = row + Vec2::new(27.0, 21.0);
    let label: Vec2 = row + Vec2::new(63.0, 3.0);
    let color: Color = shade(special);
    canvas.image(art.pickup(PickupKind::Weapon(special)), icon, 1.0, Color::WHITE);
    canvas.text(special.name(), label, Style::Tiny, color);
    canvas.bar(
        label + Vec2::Y * 21.0,
        Vec2::new(117.0, 6.0),
        player.ammo / special.stats().ammo,
        color,
    );
    canvas.text("Q", label + Vec2::new(126.0, 18.0), Style::Tiny, DIM);
}

/// Announces the wave as it starts, and celebrates its end.
fn draw_banner(canvas: &mut Canvas, world: &World, bounds: Bounds) {
    let age: f32 = world.wave_time;

    if world.clear_time() > 0.0 {
        let age: f32 = world.clear_time();
        let alpha: f32 = ((WAVE_CLEAR_DELAY - age) / CLEAR_FADE).clamp(0.0, 1.0);
        let points: u32 = world.reward();
        let reward: String = format!("+{points} UPGRADE POINT{}", if points == 1 { "" } else { "S" });

        draw_overlay(canvas, bounds, TREE_SHADE * (1.0 - alpha));
        Headline::new("CLEAR!", 192.0, Style::Large, GREEN)
            .faded(alpha)
            .draw(canvas, age, world.time);
        headline::draw_rule(canvas, 279.0, GREEN, alpha, (age - 0.25).max(0.0));
        if age > 0.5 {
            canvas.text_centered(&reward, MID, 297.0, Style::Small, opaque(GOLD).with_alpha(alpha));
        }
    } else if age < BANNER_TIME {
        let alpha: f32 = ((BANNER_TIME - age) * 2.0).min(1.0);
        let boss: bool = world.event == WaveEvent::Boss;
        let color: Rgb = if boss { RED } else { world.ship_color() };
        let sector: &str = THEMES[theme_of(world.wave)].name;

        if boss {
            let blink: f32 = if (age * 5.0).fract() < 0.7 { alpha } else { alpha * 0.4 };
            headline::draw_hazard(canvas, 126.0, age * 90.0, blink);
            headline::draw_hazard(canvas, 327.0, -age * 90.0, blink);
        }
        let title: String = if world.wave == FINAL_WAVE {
            "FINAL WAVE".into()
        } else {
            format!("WAVE {}", world.wave)
        };
        canvas.text_centered(sector, MID, 165.0, Style::Tiny, Color::rgba(0.7, 0.75, 0.85, alpha));
        Headline::new(&title, 192.0, Style::Large, color)
            .faded(alpha)
            .draw(canvas, age, world.time);
        headline::draw_rule(canvas, 279.0, color, alpha, (age - 0.25).max(0.0));
        if let Some(event) = world.event.name() {
            canvas.text_centered(event, MID, 294.0, Style::Small, opaque(GOLD).with_alpha(alpha));
        }
    }
}

/// Streaks stars past the ship as it jumps to the next map.
pub fn draw_jump(canvas: &mut Canvas, world: &World) {
    const LENGTH: f32 = 0.6;
    if world.wave_time >= LENGTH {
        return;
    }

    let left: f32 = 1.0 - world.wave_time / LENGTH;
    let center: Vec2 = VIEW_SIZE / 2.0;
    for i in 0..48 {
        let dir: Vec2 = from_angle(i as f32 * 2.399);
        let near: f32 = 60.0 + (i as f32 * 71.0) % 260.0 + (1.0 - left) * 500.0;
        let color: Color = Color::rgba(0.6, 0.8, 1.0, left);
        canvas.line(center + dir * near, center + dir * (near + 60.0 + 260.0 * left), PIXEL, color);
    }
}

/// Points at the enemies and pickups out of view from the edge of the screen.
pub fn draw_markers(canvas: &mut Canvas, world: &World, bounds: Bounds, view: Camera2d, surface: Vec2) {
    let mut targets: Vec<(Vec2, Rgb, f32)> = Vec::new();
    for enemy in &world.enemies {
        let size: f32 = if enemy.kind.is_boss() { 18.0 } else { 10.0 };
        targets.push((enemy.pos, enemy.kind.stats().color, size));
    }
    for pickup in &world.pickups {
        targets.push((pickup.pos, pickup.kind.color(), 10.0));
    }

    for (pos, color, size) in targets {
        let on_screen: Vec2 = ui_camera(surface).screen_to_world(view.world_to_screen(pos, surface), surface);
        if let Some((edge, angle)) = bounds.marker(on_screen) {
            canvas.polygon(edge, size, 3, angle, opaque(color).with_alpha(0.8));
        }
    }
}

/// Reddens the edges of the screen after a hit.
pub fn draw_hurt(canvas: &mut Canvas, world: &World, bounds: Bounds) {
    if world.hurt <= 0.0 {
        return;
    }

    let size: Vec2 = bounds.size();
    for band in 0..4 {
        let thickness: f32 = 60.0 - band as f32 * 15.0;
        let color: Color = Color::rgba(0.8, 0.0, 0.02, world.hurt * 0.15);
        let wide: Vec2 = Vec2::new(size.x, thickness);
        let tall: Vec2 = Vec2::new(thickness, size.y);
        canvas.rect(bounds.min, wide, color);
        canvas.rect(Vec2::new(bounds.min.x, bounds.max.y - thickness), wide, color);
        canvas.rect(bounds.min, tall, color);
        canvas.rect(Vec2::new(bounds.max.x - thickness, bounds.min.y), tall, color);
    }
}

/// Darkens the map.
pub fn draw_overlay(canvas: &mut Canvas, bounds: Bounds, alpha: f32) {
    canvas.layer(OVERLAY_LAYER);
    canvas.rect(bounds.min, bounds.size(), Color::rgba(0.0, 0.0, 0.0, alpha));
    canvas.layer(Layer::UI);
}

/// Prepares the layers of the interface, all seen through `view`.
pub fn set_up_layers(canvas: &mut Canvas, view: Camera2d) {
    for layer in [OVERLAY_LAYER, headline::LAYER, Layer::UI] {
        canvas.camera(layer, view);
    }
    canvas.layer(Layer::UI);
}

/// The crosshair, and what it is reacting to.
///
/// - `kick`: how recently a shot was fired, from 0 to 1.
/// - `on_target`: whether it is over an enemy.
/// - `hit`, `kill`: how recently something was hit, or destroyed, from 0 to 1.
pub struct Crosshair {
    pub weapon:    WeaponType,
    pub kick:      f32,
    pub on_target: bool,
    pub hit:       f32,
    pub kill:      f32,
}

impl Crosshair {
    /// Draws it around `cursor`.
    pub fn draw(&self, canvas: &mut Canvas, cursor: Vec2) {
        let color: Color = if self.on_target {
            opaque(RED)
        } else {
            opaque(self.weapon.color()).lerp(Color::WHITE, 0.3)
        };

        let mut dots: Vec<(Vec2, Color)> = vec![(Vec2::ZERO, Color::WHITE)];
        let (gap, arm): (i32, &[(i32, i32)]) = reticle(self.weapon);
        let open: i32 = gap + (self.kick * 2.0).round() as i32;
        for &(along, across) in arm {
            let mut spot: (i32, i32) = (open + along, across);
            for _ in 0..4 {
                dots.push((Vec2::new(spot.0 as f32, spot.1 as f32) * PIXEL, color));
                spot = (-spot.1, spot.0);
            }
        }

        for (strength, start, length, mark) in [(self.hit, 4, 2, Color::WHITE), (self.kill, 5, 4, opaque(GOLD))] {
            if strength <= 0.0 {
                continue;
            }
            let start: i32 = start + ((1.0 - strength) * 3.0) as i32;
            for i in start..start + length {
                for (x, y) in [(i, i), (i, -i), (-i, i), (-i, -i)] {
                    dots.push((Vec2::new(x as f32, y as f32) * PIXEL, mark.with_alpha(strength)));
                }
            }
        }

        for (dot, color) in &dots {
            canvas.square(cursor + *dot, 3.0 * PIXEL, Color::rgba(0.0, 0.0, 0.0, 0.45 * color.a));
        }
        for (dot, color) in dots {
            canvas.square(cursor + dot, PIXEL, color);
        }
    }
}

/// What a weapon's crosshair looks like: how many pixels from the middle its
/// arms start, and the dots of one, outward and to the side. The other three
/// are turned from it.
fn reticle(weapon: WeaponType) -> (i32, &'static [(i32, i32)]) {
    match weapon {
        WeaponType::Pulse => (3, &[(0, 0), (1, 0), (2, 0)]),
        WeaponType::Scatter => (6, &[(0, -2), (0, -1), (0, 0), (0, 1), (0, 2), (-1, -3), (-1, 3)]),
        WeaponType::Flare => (5, &[(0, -1), (0, 0), (0, 1), (2, 0)]),
        WeaponType::Missiles => (6, &[(0, 0), (-1, 1), (-1, -1), (-2, 2), (-2, -2)]),
        WeaponType::Railgun => (2, &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0)]),
        WeaponType::Plasma => (5, &[(0, -1), (0, 0), (0, 1), (-1, -3), (-1, 3)]),
        WeaponType::Ion => (3, &[(0, 0), (1, 1), (2, 0), (3, 1)]),
    }
}

/// Draws a charged shot locking on around `cursor`: four arcs that close in as
/// they spin, each lighting up with another quarter of the `charge`. Once full
/// they lock together, pulsing.
pub fn draw_lock(canvas: &mut Canvas, cursor: Vec2, charge: f32, color: Rgb, time: f32) {
    const ARCS: usize = 4;
    const DOTS: usize = 7;

    if charge <= 0.0 {
        return;
    }

    let full: bool = charge >= 1.0;
    let beat: f32 = if full { (time * 10.0).sin() * 0.5 + 0.5 } else { 0.0 };
    let radius: f32 = LOCK_OPEN + (LOCK_SHUT - LOCK_OPEN) * charge + beat * 2.0 * PIXEL;
    let spin: f32 = if full { time * 2.5 } else { charge * charge * TAU };
    let width: f32 = if full { 0.95 } else { 0.5 + 0.35 * charge };

    canvas.layer(headline::LAYER);
    for arc in 0..ARCS {
        let filled: f32 = (charge * ARCS as f32 - arc as f32).clamp(0.0, 1.0);
        let just_lit: bool = !full && filled >= 1.0 && charge * ARCS as f32 - (arc as f32) < 1.2;
        let middle: f32 = spin + TAU * (arc as f32 + 0.5) / ARCS as f32;
        let spots: [Vec2; DOTS] = std::array::from_fn(|i: usize| {
            let along: f32 = i as f32 / (DOTS - 1) as f32 - 0.5;
            cursor + from_angle(middle + along * width) * radius
        });

        for spot in spots {
            canvas.square(spot, 4.0 * PIXEL, Color::rgba(0.0, 0.0, 0.0, 0.5));
        }
        for (i, spot) in spots.into_iter().enumerate() {
            let lit: bool = (i as f32 + 0.5) / DOTS as f32 <= filled;
            let shade: Color = match lit {
                true if just_lit => Color::WHITE,
                true => opaque(color).lerp(Color::WHITE, beat * 0.7),
                false => opaque(color).with_alpha(0.2),
            };
            canvas.square(spot, 2.0 * PIXEL, shade);
        }
    }

    if full {
        for i in 0..ARCS {
            let dir: Vec2 = from_angle(-spin + TAU * i as f32 / ARCS as f32);
            canvas.square(cursor + dir * (radius + 5.0 * PIXEL), 2.0 * PIXEL, Color::WHITE);
        }
    }
    canvas.layer(Layer::UI);
}

/// Darkens every other row of pixels by `strength`, as on an old monitor.
pub fn draw_scanlines(canvas: &mut Canvas, bounds: Bounds, strength: f32) {
    let mut y: f32 = bounds.min.y;
    while y < bounds.max.y {
        let row: Vec2 = Vec2::new(bounds.size().x, PIXEL);
        canvas.rect(Vec2::new(bounds.min.x, y), row, Color::rgba(0.0, 0.0, 0.0, strength));
        y += 2.0 * PIXEL;
    }
}
