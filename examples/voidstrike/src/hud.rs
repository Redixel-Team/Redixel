use std::f32::consts::{FRAC_PI_2, TAU};

use redixel::prelude::{Camera2d, Color, Layer, Vec2};

use crate::{
    art::{Art, THEMES, theme_of},
    common::{BOSS_EVERY, FINAL_WAVE, PIXEL, Rgb, VIEW_SIZE, WAVE_CLEAR_DELAY, from_angle, opaque},
    enemy::{Enemy, WaveEvent},
    font::Style,
    genesis,
    headline::{self, Headline},
    quirk::Perk,
    sector::Rule,
    upgrade::Upgrade,
    view::{Bounds, Canvas, snapped, ui_camera},
    weapon::WeaponType,
    world::{Player, World},
};

pub const GOLD: Rgb = (255, 210, 80);
pub const GREEN: Rgb = (90, 255, 130);
pub const RED: Rgb = (255, 70, 70);
pub const DIM: Color = Color::rgb(0.3, 0.32, 0.4);

/// The middle of the screen.
pub const MID: f32 = VIEW_SIZE.x / 2.0;

/// What darkens the map behind a menu, under the headlines.
const OVERLAY_LAYER: Layer = Layer(980);

/// How dark the map gets behind the cards and the upgrade tree, and how long it takes to fade there
/// once a wave is cleared, in seconds.
pub const MENU_SHADE: f32 = 0.88;
const CLEAR_FADE: f32 = 0.6;

/// How far the arcs of a charged shot are from the cursor, to begin with and
/// once it is full.
const LOCK_OPEN: f32 = 63.0;
const LOCK_SHUT: f32 = 33.0;

/// How long the banner of a wave stays, in seconds.
const BANNER_TIME: f32 = 2.2;

/// How wide the plates in the corners are, how far from the edges of the screen,
/// and how far apart.
const PLATE_WIDTH: f32 = 225.0;
const PLATE_MARGIN: f32 = 15.0;
const PLATE_GAP: f32 = 6.0;

/// The dark of a plate.
const PLATE: Color = Color::rgba(0.004, 0.005, 0.014, 0.6);

/// Draws the interface over the battle, and the banner of the wave unless something
/// else is in the middle of the screen. `keys` is whether to show which keys to press,
/// for a game not played by touch.
pub fn draw_hud(
    canvas: &mut Canvas,
    art: &Art,
    world: &World,
    bounds: Bounds,
    (banner, keys): (bool, bool),
    me: usize,
) {
    draw_shade(canvas, bounds);

    let corner: Vec2 = bounds.min + Vec2::splat(PLATE_MARGIN);
    draw_ship(canvas, art, world, corner, keys, me);
    draw_wave(canvas, art, world, corner.y, me);
    draw_score(
        canvas,
        world,
        Vec2::new(bounds.max.x - PLATE_MARGIN - PLATE_WIDTH, corner.y),
        keys,
        me,
    );

    if let Some(boss) = world.enemies.iter().find(|e: &&Enemy| e.kind.is_boss()) {
        draw_boss(canvas, boss, bounds, world.time);
    }

    if banner {
        draw_banner(canvas, world, bounds, me);
    }
}

/// Draws a plate for something to go on, with its corners cut and one side lit.
fn draw_plate(canvas: &mut Canvas, pos: Vec2, size: Vec2, color: Color) {
    let cut: Vec2 = Vec2::splat(PIXEL);
    let rim: Color = color.lerp(Color::BLACK, 0.8);

    canvas.rect(pos + cut, size - cut * 2.0, PLATE);
    for y in [0.0, size.y - PIXEL] {
        canvas.rect(pos + Vec2::new(PIXEL, y), Vec2::new(size.x - 2.0 * PIXEL, PIXEL), rim);
    }
    for (x, shade) in [(0.0, color), (size.x - PIXEL, rim)] {
        canvas.rect(pos + Vec2::new(x, PIXEL), Vec2::new(PIXEL, size.y - 2.0 * PIXEL), shade);
    }
}

/// Draws a gauge of which `fraction` is filled, lit from above.
fn draw_gauge(canvas: &mut Canvas, pos: Vec2, size: Vec2, fraction: f32, color: Color) {
    const EDGE: f32 = PIXEL / 2.0;

    canvas.bar(pos, size, fraction, color);
    let filled: f32 = (size.x * fraction.clamp(0.0, 1.0) / PIXEL).round() * PIXEL;
    let edge: Vec2 = Vec2::new(filled, EDGE);
    canvas.rect(pos, edge, color.lerp(Color::WHITE, 0.45));
    canvas.rect(pos + Vec2::Y * (size.y - EDGE), edge, color.lerp(Color::BLACK, 0.45));
}

/// Draws a key to press, from its top-left corner.
fn draw_key(canvas: &mut Canvas, key: &str, pos: Vec2, color: Color) {
    const EDGE: f32 = PIXEL / 2.0;

    let pos: Vec2 = snapped(pos);
    let size: Vec2 = Vec2::new(Style::Fine.width(key) + 12.0, 16.5);
    let cut: Vec2 = Vec2::X * EDGE;
    canvas.rect(pos + Vec2::Y * EDGE, size + Vec2::Y * EDGE, color.lerp(Color::BLACK, 0.85));
    canvas.rect(
        pos + cut + Vec2::Y * size.y,
        Vec2::new(size.x - 2.0 * EDGE, 3.0 * EDGE),
        color.lerp(Color::BLACK, 0.85),
    );
    canvas.rect(
        pos + Vec2::Y * EDGE,
        size - Vec2::Y * 2.0 * EDGE,
        color.lerp(Color::BLACK, 0.45),
    );
    canvas.rect(pos + cut, size - cut * 2.0, color.lerp(Color::BLACK, 0.45));
    canvas.rect(pos + cut, Vec2::new(size.x - 2.0 * EDGE, EDGE), color);
    canvas.text(key, pos + Vec2::new(6.0, 3.0), Style::Fine, Color::BLACK);
}

/// Where on the plate of the ship what there is to read goes, and how wide it and
/// the plate are.
const READOUT: (f32, f32) = (75.0, 150.0);
const SHIP_WIDTH: f32 = READOUT.0 + READOUT.1 + 12.0;

/// How far down and right of the middle of a weapon's icon the badge of its perk is.
pub const BADGE_CORNER: Vec2 = Vec2::new(18.0, 18.0);

/// Draws the badge of a weapon that is not like others, centered on `pos`.
pub fn draw_badge(canvas: &mut Canvas, art: &Art, perk: Perk, pos: Vec2) {
    canvas.image(art.perk(perk), pos, 1.0, opaque(perk.color()));
}

/// How tall the part of that plate about the ship itself is.
const SHIP_HEIGHT: f32 = 72.0;

/// How much taller that plate gets for what is odd about the weapon in hand.
const QUIRK_LINE: f32 = 18.0;

/// Draws the ship, how it is doing, and what it is armed with.
fn draw_ship(canvas: &mut Canvas, art: &Art, world: &World, pos: Vec2, keys: bool, me: usize) {
    let oddly: f32 = if world.players[me].quirk().is_some() {
        QUIRK_LINE
    } else {
        0.0
    };
    let size: Vec2 = Vec2::new(SHIP_WIDTH, SHIP_HEIGHT + 78.0 + oddly);
    draw_plate(canvas, pos, size, opaque(world.ship_color(me)));
    draw_status(canvas, art, world, pos, me);
    canvas.rect(
        pos + Vec2::new(12.0, SHIP_HEIGHT),
        Vec2::new(SHIP_WIDTH - 24.0, PIXEL / 2.0),
        opaque(world.ship_color(me)).lerp(Color::BLACK, 0.85),
    );
    draw_weapons(canvas, art, world, pos + Vec2::Y * SHIP_HEIGHT, keys, me);
}

/// Draws the ship's hull, in blocks, over its energy and charge.
fn draw_status(canvas: &mut Canvas, art: &Art, world: &World, pos: Vec2, me: usize) {
    const BLOCKS: usize = 10;
    const BLOCK: Vec2 = Vec2::new(12.0, 9.0);
    const STRIDE: f32 = 15.0;

    let player: &Player = &world.players[me];
    let ship_color: Color = opaque(world.ship_color(me));
    let (left, right): (f32, f32) = (pos.x + READOUT.0, pos.x + READOUT.0 + READOUT.1);
    let most: f32 = world.players[me].loadout.max_health();
    let health: f32 = player.health.max(0.0);
    let hull: Rgb = match health / most {
        share if share < 0.3 => RED,
        share if share < 0.6 => GOLD,
        _ => GREEN,
    };

    let dock: Vec2 = Vec2::new(57.0, 57.0);
    canvas.rect(pos + Vec2::splat(9.0), dock, ship_color.lerp(Color::BLACK, 0.95));
    canvas.image(
        art.ship(world.players[me].loadout.ship, -FRAC_PI_2),
        pos + Vec2::splat(37.5),
        1.0,
        Color::WHITE.lerp(opaque(RED), world.players[me].hurt.clamp(0.0, 1.0)),
    );

    let total: String = format!("/{most}");
    let figure: String = health.ceil().to_string();
    let end: f32 = right - Style::Fine.width(&total) - PIXEL;
    canvas.text("HULL", Vec2::new(left, pos.y + 19.5), Style::Fine, DIM.lerp(Color::WHITE, 0.3));
    canvas.text_right(&total, Vec2::new(right, pos.y + 19.5), Style::Fine, DIM.lerp(Color::WHITE, 0.3));
    let start: Vec2 = Vec2::new(end - Style::Small.width(&figure), pos.y + 9.0);
    headline::draw_shiny(canvas, &figure, start, Style::Small, hull);

    let beat: f32 = if hull == RED {
        0.3 + 0.3 * (world.time * 8.0).sin()
    } else {
        0.0
    };
    let lit: Color = opaque(hull)
        .lerp(Color::BLACK, 0.2)
        .lerp(Color::WHITE, beat.max(world.players[me].hurt.clamp(0.0, 1.0)));
    for block in 0..BLOCKS {
        let share: f32 = health / most * BLOCKS as f32 - block as f32;
        let corner: Vec2 = Vec2::new(left + block as f32 * STRIDE, pos.y + 36.0);
        canvas.rect(corner, BLOCK, opaque(hull).lerp(Color::BLACK, 0.92));
        draw_gauge(canvas, corner, BLOCK, share, lit);
    }

    let ready: bool = player.charge >= 1.0 && (world.time * 5.0).fract() < 0.5;
    let charge: Color = if ready { Color::WHITE } else { opaque(GOLD) };
    for (x, upgrade, fraction, color) in [
        (left, Upgrade::FuelCell, player.energy, ship_color),
        (left + 76.5, Upgrade::Capacitor, player.charge, charge),
    ] {
        canvas.icon(art.icon(upgrade), Vec2::new(x + 7.5, pos.y + 57.0), 0.5, color);
        draw_gauge(canvas, Vec2::new(x + 19.5, pos.y + 54.0), Vec2::new(54.0, 6.0), fraction, color);
    }
}

/// Draws the weapon in hand, and the one to swap it for.
fn draw_weapons(canvas: &mut Canvas, art: &Art, world: &World, pos: Vec2, keys: bool, me: usize) {
    let player: &Player = &world.players[me];
    let held: WeaponType = player.weapon();
    let color: Color = opaque(held.color());
    let left: f32 = pos.x + READOUT.0;

    let spare: Option<WeaponType> = [Some(player.base), player.special]
        .into_iter()
        .flatten()
        .find(|weapon: &WeaponType| *weapon != held);
    let top: f32 = pos.y + if spare.is_some() { 12.0 } else { 27.0 };

    canvas.icon(art.weapon(held), pos + Vec2::new(37.5, 39.0), 1.0, Color::WHITE);
    canvas.text(held.name(), Vec2::new(left, top), Style::Fine, color);
    let ammo: f32 = if player.special == Some(held) {
        player.ammo / world.room(me)
    } else {
        1.0
    };
    draw_gauge(canvas, Vec2::new(left, top + 16.5), Vec2::new(READOUT.1, 6.0), ammo, color);
    let mut under: f32 = pos.y + 48.0;
    if let Some(quirk) = player.quirk() {
        let [good, bad]: [String; 2] = quirk.labels();
        draw_badge(canvas, art, quirk.perk, pos + Vec2::new(37.5, 39.0) + BADGE_CORNER);
        canvas.text(&good, Vec2::new(left, under - 3.0), Style::Fine, opaque(GREEN));
        canvas.text_right(&bad, Vec2::new(left + READOUT.1, under - 3.0), Style::Fine, opaque(RED));
        under += QUIRK_LINE;
    }
    if let Some(spare) = spare {
        let dim: Color = opaque(spare.color()).lerp(Color::BLACK, 0.5);
        if keys {
            draw_key(canvas, "Q", Vec2::new(left, under), Color::WHITE);
        }
        canvas.text(spare.name(), Vec2::new(left + 27.0, under + 3.0), Style::Fine, dim);
    }
}

/// Draws which wave it is, and how far along the sector that is: the last part of
/// it is the boss's.
fn draw_wave(canvas: &mut Canvas, art: &Art, world: &World, top: f32, me: usize) {
    const SIZE: Vec2 = Vec2::new(PLATE_WIDTH, 57.0);
    const PART: Vec2 = Vec2::new(33.0, 6.0);
    const STRIDE: f32 = 39.0;

    let boss: bool = world.event == WaveEvent::Boss;
    let color: Rgb = if boss { RED } else { world.ship_color(me) };
    draw_plate(canvas, Vec2::new(MID - SIZE.x / 2.0, top), SIZE, opaque(color));

    let title: String = format!("WAVE {}", world.wave);
    let total: String = if world.voyage.is_none() {
        format!("/{FINAL_WAVE}")
    } else {
        String::new()
    };
    let width: f32 = Style::Small.width(&title) + Style::Fine.advance() + Style::Fine.width(&total);
    let left: f32 = MID - width / 2.0;
    headline::draw_shiny(canvas, &title, Vec2::new(left, top + 9.0), Style::Small, color);
    let after: Vec2 = Vec2::new(left + Style::Small.width(&title) + Style::Fine.advance(), top + 19.5);
    canvas.text(&total, after, Style::Fine, DIM.lerp(Color::WHITE, 0.3));

    let done: u32 = world.wave.saturating_sub(1) % BOSS_EVERY;
    let start: f32 = MID - (BOSS_EVERY as f32 * STRIDE - (STRIDE - PART.x)) / 2.0;
    for part in 0..BOSS_EVERY {
        let last: bool = part == BOSS_EVERY - 1;
        let lit: Color = opaque(if last { RED } else { world.ship_color(me) });
        let shade: Color = match part {
            _ if part < done => lit,
            _ if part == done => lit.lerp(Color::WHITE, 0.5 + 0.5 * (world.time * 4.0).sin()),
            _ => lit.lerp(Color::BLACK, 0.85),
        };
        draw_gauge(canvas, Vec2::new(start + part as f32 * STRIDE, top + 39.0), PART, 1.0, shade);
    }
    let gold: Color = opaque(if boss { RED } else { GOLD }).lerp(Color::WHITE, 0.3);
    let below: f32 = top + SIZE.y + 18.0;
    draw_rules(canvas, art, world.rules(), Vec2::new(MID, below), gold);
    let line: f32 = if world.rules().is_empty() { 0.0 } else { 24.0 };
    if let Some(event) = world.event.name() {
        let quarry: bool = world.enemies.iter().any(|e: &Enemy| e.quarry);
        let words: String = match (world.event, &world.beacon) {
            (WaveEvent::Hunt, _) if quarry => format!("{event} - {:.0}", world.hunt_timer.max(0.0).ceil()),
            (WaveEvent::Escort, Some(b)) => format!("{event} - BEACON {:.0}%", 100.0 * b.health.max(0.0) / b.max),
            _ => event.to_string(),
        };
        canvas.text_centered(&words, MID, below + line, Style::Fine, gold);
    }
}

/// A number in a few letters: thousands and millions shortened.
pub fn short_number(value: f32) -> String {
    match value {
        v if v >= 1e6 => format!("{:.1}M", v / 1e6),
        v if v >= 1e4 => format!("{:.0}K", v / 1e3),
        v if v >= 1e3 => format!("{:.1}K", v / 1e3),
        v => format!("{v:.0}"),
    }
}

/// Draws the rules of a sector, the icon of the first before their names and that of
/// the second after, with the middle of the top of the names at `pos`.
pub fn draw_rules(canvas: &mut Canvas, art: &Art, rules: &[Rule], pos: Vec2, color: Color) {
    let names: String = rule_names(rules);
    let aside: f32 = Style::Fine.width(&names) / 2.0 + 24.0;
    canvas.text_centered(&names, pos.x, pos.y, Style::Fine, color);
    for (side, rule) in [-1.0, 1.0].into_iter().zip(rules) {
        let spot: Vec2 = pos + Vec2::new(side * aside, 4.5);
        canvas.icon(art.rule(*rule), spot, 0.5, Color::WHITE);
    }
}

fn rule_names(rules: &[Rule]) -> String {
    let names: Vec<&str> = rules.iter().map(|rule: &Rule| rule.name()).collect();
    names.join(" + ")
}

/// Draws the score and, under it, the combo and the points to spend, if any.
fn draw_score(canvas: &mut Canvas, world: &World, pos: Vec2, keys: bool, me: usize) {
    const DIGITS: usize = 6;
    const INSET: f32 = 12.0;

    let right: f32 = pos.x + PLATE_WIDTH - INSET;
    let ship_color: Color = opaque(world.ship_color(me));
    let score: String = world.score.to_string();
    let zeros: String = "0".repeat(DIGITS.saturating_sub(score.len()));
    let left: f32 = right - Style::Small.width(&score);

    draw_plate(canvas, pos, Vec2::new(PLATE_WIDTH, 39.0), ship_color);
    canvas.text("SCORE", pos + Vec2::new(INSET, 15.0), Style::Fine, DIM.lerp(Color::WHITE, 0.3));
    let blank: Vec2 = Vec2::new(left - Style::Small.dot(), pos.y + 9.0);
    canvas.text_right(&zeros, blank, Style::Small, Color::rgb(0.03, 0.032, 0.05));
    headline::draw_shiny(canvas, &score, Vec2::new(left, pos.y + 9.0), Style::Small, world.ship_color(me));

    let mut pos: Vec2 = pos + Vec2::Y * (39.0 + PLATE_GAP);
    if world.multiplier() > 1 {
        let times: String = format!("X{}", world.multiplier());
        draw_plate(canvas, pos, Vec2::new(PLATE_WIDTH, 45.0), opaque(GOLD));
        canvas.text("COMBO", pos + Vec2::new(INSET, 13.5), Style::Fine, opaque(GOLD));
        let left: f32 = right - Style::Small.width(&times);
        headline::draw_shiny(canvas, &times, Vec2::new(left, pos.y + 7.5), Style::Small, GOLD);
        let gauge: Vec2 = Vec2::new(PLATE_WIDTH - 2.0 * INSET, 4.5);
        draw_gauge(canvas, pos + Vec2::new(INSET, 33.0), gauge, world.combo_left(), opaque(GOLD));
        pos += Vec2::Y * (45.0 + PLATE_GAP);
    }
    if world.players[me].loadout.points > 0 {
        let glow: Color = ship_color.lerp(Color::WHITE, 0.4 + 0.4 * (world.time * 4.0).sin());
        draw_plate(canvas, pos, Vec2::new(PLATE_WIDTH, 33.0), glow);
        if keys {
            draw_key(canvas, "TAB", pos + Vec2::new(INSET, 6.0), glow);
        }
        let points: String = format!("UPGRADES +{}", world.players[me].loadout.points);
        canvas.text_right(&points, Vec2::new(right, pos.y + 12.0), Style::Fine, glow);
    }
}

/// Darkens the top of the screen, and the bottom a little less, so that what is
/// written there stands out from the map.
fn draw_shade(canvas: &mut Canvas, bounds: Bounds) {
    const BANDS: usize = 16;
    const BAND: Vec2 = Vec2::new(0.0, 6.0);

    let wide: Vec2 = Vec2::X * bounds.size().x + BAND;
    for band in 0..BANDS {
        let from: f32 = 1.0 - band as f32 / BANDS as f32;
        let down: f32 = band as f32 * BAND.y;
        let top: Vec2 = bounds.min + Vec2::Y * down;
        let bottom: Vec2 = Vec2::new(bounds.min.x, bounds.max.y - down - BAND.y);
        canvas.rect(top, wide, Color::rgba(0.0, 0.0, 0.0, 0.75 * from));
        canvas.rect(bottom, wide, Color::rgba(0.0, 0.0, 0.0, 0.5 * from));
    }
}

/// Draws a boss's health, notched where its phases end, and what it takes to
/// hurt it.
fn draw_boss(canvas: &mut Canvas, boss: &Enemy, bounds: Bounds, time: f32) {
    let size: Vec2 = Vec2::new(480.0, 12.0);
    let pos: Vec2 = Vec2::new(MID - size.x / 2.0, bounds.max.y - 36.0);
    let phases: u32 = boss.kind.phases();
    let own: Rgb = boss.kind.stats().color;
    let color: Color = match boss.hint() {
        _ if boss.shifting > 0.0 => Color::WHITE,
        Some(_) if boss.dizzy <= 0.0 => opaque(own).lerp(Color::BLACK, 0.6),
        _ => opaque(own),
    };

    let inset: Vec2 = Vec2::splat(9.0);
    draw_plate(canvas, pos - inset, size + inset * 2.0, opaque(own));
    draw_gauge(canvas, pos, size, boss.health / boss.max_health, color);
    for phase in 1..phases {
        let notch: f32 = pos.x + size.x * phase as f32 / phases as f32;
        canvas.rect(
            Vec2::new(notch - PIXEL, pos.y - PIXEL),
            Vec2::new(2.0 * PIXEL, size.y + 2.0 * PIXEL),
            Color::BLACK,
        );
    }

    let name: String = boss.name();
    let left: f32 = MID - Style::Small.width(&name) / 2.0;
    headline::draw_shiny(canvas, &name, Vec2::new(left, pos.y - 39.0), Style::Small, own);
    if let Some(warning) = boss.warning() {
        let blink: f32 = 0.7 + 0.3 * (time * 10.0).sin();
        let lift: f32 = if boss.hint().is_some() { 99.0 } else { 69.0 };
        let size: Vec2 = Vec2::new(Style::Fine.width(warning) + 30.0, 24.0);
        let corner: Vec2 = snapped(Vec2::new(MID - size.x / 2.0, pos.y - lift));
        draw_plate(canvas, corner, size, opaque(RED));
        let words: Color = opaque(RED).lerp(Color::WHITE, 0.4).with_alpha(blink);
        canvas.text_centered(warning, MID, corner.y + 6.0, Style::Fine, words);
    }
    if let Some(hint) = boss.hint() {
        let blink: f32 = 0.8 + 0.2 * (time * 6.0).sin();
        let size: Vec2 = Vec2::new(Style::Fine.width(hint) + 30.0, 24.0);
        let corner: Vec2 = snapped(Vec2::new(MID - size.x / 2.0, pos.y - 69.0));
        draw_plate(canvas, corner, size, opaque(GOLD));
        canvas.text_centered(
            hint,
            MID,
            corner.y + 6.0,
            Style::Fine,
            opaque(GOLD).lerp(Color::WHITE, 0.3).with_alpha(blink),
        );
    }
}

/// Where the lines under a wave's name start, and how far apart they are.
const BANNER_LINES: f32 = 282.0;
const BANNER_SPACING: f32 = 30.0;
/// The lowest the hazard stripes under a boss wave's name ever sit.
const HAZARD_BELOW: f32 = 315.0;

/// Where the hazard stripes under a boss wave's name sit, clear of the `lines`
/// written under it.
fn hazard_below(lines: usize) -> f32 {
    let last: f32 = BANNER_LINES + (lines.max(1) - 1) as f32 * BANNER_SPACING;
    (last + Style::Small.height() + 4.0 * PIXEL).max(HAZARD_BELOW)
}

/// Announces the wave as it starts, and celebrates its end.
fn draw_banner(canvas: &mut Canvas, world: &World, bounds: Bounds, me: usize) {
    let age: f32 = world.wave_time;
    if world.clear_time() > 0.0 {
        let age: f32 = world.clear_time();
        let alpha: f32 = ((WAVE_CLEAR_DELAY - age) / CLEAR_FADE).clamp(0.0, 1.0);

        draw_overlay(canvas, bounds, MENU_SHADE * (1.0 - alpha));
        Headline::new("CLEAR!", 192.0, Style::Large, GREEN)
            .faded(alpha)
            .draw(canvas, age, world.time);
        headline::draw_rule(canvas, 267.0, GREEN, alpha, (age - 0.25).max(0.0));
        if age > 0.5 {
            let reward: &str = if world.earns_cards() {
                "PICK A CARD"
            } else {
                "+1 UPGRADE POINT"
            };
            canvas.text_centered(reward, MID, 285.0, Style::Small, opaque(GOLD).with_alpha(alpha));
        }
    } else if age < BANNER_TIME {
        let alpha: f32 = ((BANNER_TIME - age) * 2.0).min(1.0);
        let boss: bool = world.event == WaveEvent::Boss || world.risk_wave;
        let color: Rgb = if boss { RED } else { world.ship_color(me) };
        let sector: String = match &world.voyage {
            Some(voyage) => format!("{}, {}", voyage.sector.title(), genesis::name(voyage.sector.seed)),
            None => THEMES[theme_of(world.wave)].name.into(),
        };

        let rules: Option<String> = (!world.rules().is_empty()).then(|| rule_names(world.rules()));
        let risk: Option<(&str, Rgb)> = world.risk_wave.then_some(("RISKY ROUTE: A BOSS JOINS IN", RED));
        let lines: Vec<(&str, Rgb)> = rules
            .as_deref()
            .into_iter()
            .chain(world.event.name())
            .map(|w: &str| (w, GOLD))
            .chain(risk)
            .collect();
        if boss {
            let blink: f32 = if (age * 5.0).fract() < 0.7 { alpha } else { alpha * 0.4 };
            headline::draw_hazard(canvas, 126.0, age * 90.0, blink);
            headline::draw_hazard(canvas, hazard_below(lines.len()), -age * 90.0, blink);
        }
        let title: String = if world.wave == FINAL_WAVE && world.voyage.is_none() {
            "FINAL WAVE".into()
        } else {
            format!("WAVE {}", world.wave)
        };
        canvas.text_centered(&sector, MID, 165.0, Style::Fine, Color::rgba(0.7, 0.75, 0.85, alpha));
        Headline::new(&title, 192.0, Style::Large, color)
            .faded(alpha)
            .draw(canvas, age, world.time);
        headline::draw_rule(canvas, 267.0, color, alpha, (age - 0.25).max(0.0));
        for (line, (words, tint)) in lines.into_iter().enumerate() {
            let y: f32 = BANNER_LINES + line as f32 * BANNER_SPACING;
            canvas.text_centered(words, MID, y, Style::Small, opaque(tint).with_alpha(alpha));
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
    for quarry in world.enemies.iter().filter(|e: &&Enemy| e.quarry) {
        targets.push((quarry.pos, GOLD, 16.0));
    }
    if let Some(beacon) = &world.beacon {
        targets.push((beacon.pos, (120, 220, 255), 16.0));
    }

    for (pos, color, size) in targets {
        let on_screen: Vec2 = ui_camera(surface).screen_to_world(view.world_to_screen(pos, surface), surface);
        if let Some((edge, angle)) = bounds.marker(on_screen) {
            canvas.arrow(edge, size, angle, opaque(color).with_alpha(0.8));
        }
    }
}

/// Reddens the edges of the screen after a hit.
pub fn draw_hurt(canvas: &mut Canvas, world: &World, bounds: Bounds, me: usize) {
    if world.players[me].hurt <= 0.0 {
        return;
    }

    let size: Vec2 = bounds.size();
    for band in 0..4 {
        let thickness: f32 = 60.0 - band as f32 * 15.0;
        let color: Color = Color::rgba(0.8, 0.0, 0.02, world.players[me].hurt * 0.15);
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
        WeaponType::Hammer => (6, &[(0, -1), (0, 0), (0, 1), (-1, -2), (-1, 2)]),
        WeaponType::Needle => (4, &[(0, -1), (1, -1), (0, 1), (1, 1)]),
        WeaponType::Scatter => (6, &[(0, -2), (0, -1), (0, 0), (0, 1), (0, 2), (-1, -3), (-1, 3)]),
        WeaponType::Flare => (5, &[(0, -1), (0, 0), (0, 1), (2, 0)]),
        WeaponType::Missiles => (6, &[(0, 0), (-1, 1), (-1, -1), (-2, 2), (-2, -2)]),
        WeaponType::Railgun => (2, &[(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0)]),
        WeaponType::Plasma => (5, &[(0, -1), (0, 0), (0, 1), (-1, -3), (-1, 3)]),
        WeaponType::Ion => (3, &[(0, 0), (1, 1), (2, 0), (3, 1)]),
        WeaponType::Disc => (4, &[(0, -1), (1, -2), (2, -1), (2, 1), (1, 2), (0, 1)]),
        WeaponType::Rivet => (4, &[(0, -1), (0, 0), (0, 1), (1, 0), (2, 0)]),
        WeaponType::Tongue => (4, &[(0, 0), (1, 0), (2, 0), (3, -1), (3, 1)]),
        WeaponType::Echo => (4, &[(0, 0), (2, -1), (2, 0), (2, 1)]),
    }
}

/// Draws a charged shot locking on around `cursor`: four arcs that close in as
/// they spin, each lighting up with another quarter of the `charge`. Once full
/// they lock together, pulsing. While it cools down, with `rest` going from 1 to
/// 0, they stand still and gray instead, and fill back up.
pub fn draw_lock(canvas: &mut Canvas, cursor: Vec2, (charge, rest): (f32, f32), color: Rgb, time: f32) {
    const ARCS: usize = 4;
    const DOTS: usize = 7;
    const COLD: Rgb = (120, 125, 140);

    let cooling: bool = rest > 0.0;
    let (charge, color): (f32, Rgb) = if cooling { (1.0 - rest, COLD) } else { (charge, color) };
    if charge <= 0.0 && !cooling {
        return;
    }

    let full: bool = charge >= 1.0 && !cooling;
    let beat: f32 = if full { (time * 10.0).sin() * 0.5 + 0.5 } else { 0.0 };
    let closed: f32 = if cooling { 0.0 } else { charge };
    let radius: f32 = LOCK_OPEN + (LOCK_SHUT - LOCK_OPEN) * closed + beat * 2.0 * PIXEL;
    let spin: f32 = if full { time * 2.5 } else { closed * closed * TAU };
    let width: f32 = if full { 0.95 } else { 0.5 + 0.35 * closed };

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

/// The arrow pointing at where the mouse is on menus, row by row from its tip:
/// `#` its outline, `o` its fill.
const POINTER: [&str; 13] = [
    "#", "##", "#o#", "#oo#", "#ooo#", "#oooo#", "#ooooo#", "#oooooo#", "#ooo####", "#o#o#", "##.#o#", "#...#o#",
    ".....##",
];

/// How big a pixel of the pointer is.
const POINTER_PIXEL: f32 = 2.0;

/// Draws an arrow with its tip at `pos`, for where there is no cursor of the
/// system's own to show the mouse.
pub fn draw_pointer(canvas: &mut Canvas, pos: Vec2) {
    for (row, line) in POINTER.iter().enumerate() {
        for (column, mark) in line.chars().enumerate() {
            let color: Color = match mark {
                '#' => Color::BLACK,
                'o' => Color::WHITE,
                _ => continue,
            };
            let at: Vec2 = pos + Vec2::new(column as f32, row as f32) * POINTER_PIXEL;
            canvas.rect(at, Vec2::splat(POINTER_PIXEL), color);
        }
    }
}

/// Darkens every other row, each `thick`, by `strength`, as on an old monitor.
pub fn draw_scanlines(canvas: &mut Canvas, bounds: Bounds, thick: f32, strength: f32) {
    let mut y: f32 = bounds.min.y;
    while y < bounds.max.y {
        let row: Vec2 = Vec2::new(bounds.size().x, thick);
        canvas.rect(Vec2::new(bounds.min.x, y), row, Color::rgba(0.0, 0.0, 0.0, strength));
        y += 2.0 * thick;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hazard_stripes_never_cover_the_lines_under_a_boss_wave() {
        for lines in 0..=4 {
            let below: f32 = hazard_below(lines);
            let bottom: f32 = BANNER_LINES + lines.saturating_sub(1) as f32 * BANNER_SPACING + Style::Small.height();
            assert!(below > bottom, "{lines} lines");
            assert!(below >= HAZARD_BELOW);
        }
    }
}
