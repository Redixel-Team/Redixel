use std::f32::consts::{PI, TAU};

use redixel::prelude::{Blend, Camera2d, Color, Layer, Vec2};

use crate::{
    arena::{self, CELL, Edge},
    art::{Art, Place, Sprite},
    boss::{
        Attack, CLOUD_LIFE, CLOUD_RADIUS, Cast, Cloud, JET_LENGTH, LEAP_HEIGHT, SHELL_ARC, SLAM_LOCK, Shell,
        ZONE_RADIUS,
    },
    combat::DANCE_REACH,
    common::{
        ARENA_SIZE, ASTEROID_WARNING, BEAM_LENGTH, BEAM_WIDTH, BLAST_RADIUS, ENEMY_BULLET_SIZE, GUARD_RADIUS, PIXEL,
        PLAYER_SIZE, Rgb, SPAWN_WARNING, VIEW_SIZE, from_angle, opaque,
    },
    device::{COPY_TIME, Device, DeviceKind, SENTRY_SIZE},
    dial,
    effects::CREST_STEP,
    enemy::{ARMOR_GAP, BEAM_WARNING, Enemy, EnemyKind, EnemyStats, MIRROR_SPAN, Mode},
    font::Style,
    genesis::Weather,
    hud::{BADGE_CORNER, GOLD, GREEN, RED, draw_badge},
    mirror::MIRROR_RAY_WIDTH,
    pace::Paces,
    relic::Relic,
    sector::Rule,
    ship::Ship,
    tongue::{HOOK_REEL, Lash, Reach},
    upgrade::Upgrade,
    view::{Canvas, snapped},
    weapon::{Bullet, HOSTILE_COLOR, WeaponType},
    world::{
        Asteroid, BASTION_REACH, BEACON_SIZE, Beacon, Decoy, HOLE_CORE, Pickup, Player, REVIVE_RADIUS, SLAM_RADIUS,
        Strike, TWIN_REVIVAL, UNSEEN_BOSS, World,
    },
};

/// The backdrop, from the farthest layer to the nearest, and how fast each
/// scrolls compared to the map.
const NEBULA: (Layer, f32) = (Layer(-5), 0.08);
const SCENERY: (Layer, f32) = (Layer(-4), 0.14);
const FAR_STARS: (Layer, f32) = (Layer(-3), 0.25);
const NEAR_STARS: (Layer, f32) = (Layer(-2), 0.4);
const DEBRIS: (Layer, f32) = (Layer(-1), 0.65);

/// How long the dashes of the fence around the map are, gap included, and how
/// fast they run along it.
const FENCE_DASH: f32 = 48.0;
const FENCE_SPEED: f32 = 36.0;

/// How close the ship comes before the fence shows, how far to each side of it
/// the fence lights up, and how long each step of its fading is.
const FENCE_REVEAL: f32 = 4.0 * CELL;
const FENCE_SPAN: f32 = 4.0 * CELL;
const FENCE_STEP: f32 = 4.0 * PIXEL;

/// How dark space beyond the map gets, and how close the ship comes before it
/// starts to darken.
const BEYOND_SHADE: f32 = 0.35;
const BEYOND_REVEAL: f32 = 2.0 * FENCE_REVEAL;

/// How dark it gets out of the ship's sight.
/// How dark a boss's smog makes everything round a ship inside it, how wide
/// the clearing about the ship stays, and how far in the smog is at its thickest.
const SMOG_MURK: Color = Color::rgba(0.013, 0.038, 0.013, 0.25);
const SMOG_CLEARING: f32 = 0.8;
const SMOG_EDGE: f32 = 0.35;
/// How much of a boss's smog shows over the ships in it.
const SMOG_OVER: f32 = 0.4;
/// The layers of a cataclysm's wall of fire, how far behind its front each is,
/// and how quickly the shield over a safe spot settles once the wall is past.
const SWEEP_LAYERS: [(f32, Rgb); 3] = [(0.0, (255, 235, 150)), (28.0, (255, 140, 40)), (56.0, (200, 50, 20))];
const SHIELD_FADE: f32 = 520.0;
/// Where a boss's pull swallows dust and how far out it draws it from, how much
/// of it, how far round it spirals on the way in and how far round the whole of
/// it turns each fall, how long a grain is from far out to the edge, in how many
/// bends it is drawn, and how many falls a second it makes at first and once
/// pulling, picking up over `PULL_RAMP` seconds.
const PULL_SPAN: (f32, f32) = (110.0, 820.0);
const PULL_MOTES: usize = 90;
const PULL_SPIRAL: f32 = 1.4;
const PULL_TURN: f32 = 0.6;
const PULL_STRETCH: (f32, f32) = (8.0, 240.0);
const PULL_BENDS: usize = 8;
const PULL_PACE: (f32, f32) = (0.35, 0.7);
const PULL_RAMP: f32 = 0.4;
const DARKEST: f32 = 246.0 / 255.0;

/// How big a glow, a ball of energy, a lick of fire and a portal usually are.
const GLOW_SIZE: f32 = 33.0 * PIXEL;
const ORB_SIZE: f32 = 9.0 * PIXEL;
const FIRE_SIZE: f32 = 13.0 * PIXEL;
const PORTAL_SIZE: f32 = 25.0 * PIXEL;

/// How long the flash of a shot lasts, in seconds.
const FLASH_TIME: f32 = 0.05;

/// Enemy shots faster than this are drawn as streaks rather than balls.
const TRACER_SPEED: f32 = 800.0;

/// The ship's own pulse laser fires two bolts side by side. Smaller shots, such as
/// its drones', are single.
const TWIN_SIZE: f32 = 9.0;

/// A scatter cannon's pellets are no bigger than this, and its slugs are.
const SLUG_SIZE: f32 = 12.0;

/// How often crawling enemies take a step, in seconds.
const STEP_TIME: f32 = 0.2;

/// Draws the map and everything on it, as seen through a `view` that shows
/// `visible` of it. Lights share one run of additive draws under the ships and
/// another over them.
pub fn draw_world(
    world: &World,
    canvas: &mut Canvas,
    (art, clocks): (&Art, &Clocks),
    view: Camera2d,
    visible: Vec2,
    me: usize,
) {
    let place: &Place = art.place(world.wave);
    draw_backdrop(canvas, art, place, view, visible);

    canvas.camera(Layer::WORLD, view);
    canvas.layer(Layer::WORLD);
    draw_rocks(world, canvas, place, view, visible);
    draw_beyond(world, canvas, world.players[me].pos, view, visible);
    draw_fence(world, canvas, place, view, visible, me);
    draw_cataclysm(world, canvas, view, visible);
    for asteroid in &world.asteroids {
        let near: f32 = 1.0 - (asteroid.timer / ASTEROID_WARNING).clamp(0.0, 1.0);
        canvas.disc(asteroid.pos, 6.0 + 22.0 * near, Color::rgba(0.0, 0.0, 0.0, 0.15 + 0.3 * near));
    }
    for pickup in &world.pickups {
        draw_pickup(world, canvas, art, pickup);
    }
    if let Some(beacon) = &world.beacon {
        draw_beacon(canvas, art, beacon, world.time);
    }

    if let Some(hole) = world.hole {
        draw_hole(canvas, art, hole, (world.time, clocks));
    }
    for mine in &world.mines {
        let lit: bool = (clocks.at(*mine, world.time) * 1.5 + mine.x * 0.013).fract() < 0.4;
        canvas.image(art.mine(lit), *mine, 1.0, Color::WHITE);
    }

    let dark: bool = world.ruled_by(Rule::Darkness);
    if !dark {
        draw_lights(world, canvas, (art, clocks), me);
    }

    for enemy in &world.enemies {
        draw_enemy(world, canvas, art, (enemy, clocks));
    }
    let hungry: bool = world.players[me].loadout.ship == Ship::Lamprey;
    for enemy in &world.enemies {
        draw_ailments(canvas, art, (enemy, hungry && World::edible(enemy)));
    }
    for quarry in world.enemies.iter().filter(|e: &&Enemy| e.quarry) {
        draw_bounty(canvas, art, quarry, world.time);
    }
    draw_rivets(world, canvas, art);
    for husk in &world.husks {
        draw_enemy(world, canvas, art, (husk, clocks));
    }
    for cloud in &world.clouds {
        draw_cloud(
            canvas,
            cloud,
            (clocks.of(Clocks::cloud(cloud)).unwrap_or(world.time), &clocks.domes),
            1.0,
        );
    }
    for shell in &world.shells {
        draw_shell(canvas, shell);
    }
    for pilot in (0..world.players.len()).filter(|&i: &usize| world.players[i].alive()) {
        for pos in world.drones(pilot) {
            canvas.image(&art.drone, pos, 1.0, Color::WHITE);
        }
    }
    draw_maws(world, canvas, art);
    draw_tongues(world, canvas, art);
    for pilot in 0..world.players.len() {
        draw_player(world, canvas, art, pilot);
    }
    draw_mirrors(world, canvas, art);
    for dome in &world.devices {
        draw_sentry(world, canvas, art, dome);
    }
    for turret in world.devices.iter().filter(|d: &&Device| d.kind == DeviceKind::Turret) {
        let ending: bool = turret.timer < 1.0 && (world.time * 12.0).fract() < 0.5;
        let tint: Color = if ending {
            Color::rgb(1.0, 0.5, 0.4)
        } else {
            Color::WHITE
        };
        canvas.image(art.turret(turret.facing), turret.pos, 1.0, tint);
        let left: Vec2 = snapped(turret.pos + Vec2::new(-18.0, 24.0));
        canvas.bar(
            left,
            Vec2::new(36.0, PIXEL),
            turret.timer / turret.life,
            opaque(world.ship_color(turret.owner)),
        );
    }
    for asteroid in &world.asteroids {
        canvas.image(
            art.asteroid(clocks.at(asteroid.pos, world.time)),
            asteroid.in_flight(),
            1.0,
            Color::WHITE,
        );
    }
    world.fx.draw_matter(canvas);
    for cloud in &world.clouds {
        draw_cloud(
            canvas,
            cloud,
            (clocks.of(Clocks::cloud(cloud)).unwrap_or(world.time), &clocks.domes),
            SMOG_OVER,
        );
    }
    let murk: f32 = smothered(world, world.players[me].pos);
    if murk > 0.0 {
        let ship: Vec2 = world.players[me].pos;
        canvas.rect(view.position - visible, visible * 2.0, SMOG_MURK.with_alpha(SMOG_MURK.a * murk));
        draw_veil(canvas, art, ship, (view, visible), (SMOG_CLEARING, murk));
    }
    if dark {
        draw_darkness(canvas, art, world.players[me].pos, view, visible);
        draw_lights(world, canvas, (art, clocks), me);
        draw_eyes(world, canvas);
    }

    for glass in world.bullets.iter().filter(|b: &&Bullet| is_debt(b)) {
        canvas.image(art.hourglass(world.time), glass.pos, 1.0, Color::WHITE);
    }
    for bullet in world.bullets.iter().filter(|b: &&Bullet| is_missile(b)) {
        let sprite: &Sprite = if bullet.size < WeaponType::Missiles.stats().size {
            art.mini_missile(heading(bullet))
        } else {
            art.missile(heading(bullet))
        };
        canvas.image(sprite, bullet.pos, 1.0, Color::WHITE);
    }

    let paces: Paces = world.paces();
    canvas.blend(Blend::Additive);
    for pilot in 0..world.players.len() {
        draw_muzzle(world, canvas, art, pilot);
        draw_charge(world, canvas, art, pilot);
    }
    let core: f32 = world.players[me].loadout.rank(Upgrade::PowerCore) as f32;
    for bullet in &world.bullets {
        if bullet.friendly && core > 0.0 && !bullet.well {
            let glow: Color = opaque(bullet.color()).with_alpha(0.08 * core);
            draw_glow(canvas, art, bullet.pos, 0.3 + 0.08 * core, glow);
        }
        if !bullet.friendly && paces.at(bullet.pos) < 1.0 {
            draw_lag(canvas, art, bullet);
        }
        let lance: bool = bullet.charged && bullet.weapon == WeaponType::Railgun;
        if bullet.ghost && !lance && world.arena.solid_at(bullet.pos) {
            let flicker: f32 = 0.25 + 0.15 * (world.time * 24.0 + bullet.pos.x * 0.1).sin();
            let color: Color = opaque(bullet.color());
            canvas.ring(bullet.pos, bullet.size * 0.7, color.with_alpha(flicker + 0.2));
            draw_orb(canvas, art, bullet.pos, bullet.size / 12.0, color.with_alpha(flicker));
        } else {
            draw_bullet(canvas, art, bullet, world.time);
        }
    }
    draw_sweeps(world, canvas, art, (view, visible));
    for boss in world.enemies.iter().filter(|e: &&Enemy| e.kind.is_boss()) {
        draw_jets(canvas, art, boss, (&paces, &world.shields(), clocks.enemy(boss, world.time)));
    }
    draw_weather(canvas, place.weather, view, visible, world.time);
    if world.fx.glare() > 0.0 {
        let reach: Vec2 = visible + Vec2::splat(4.0 * CELL);
        canvas.rect(view.position - reach / 2.0, reach, Color::WHITE.with_alpha(world.fx.glare()));
    }
    canvas.blend(Blend::Alpha);
    world.fx.draw_popups(canvas);
}

/// Draws a cataclysm coming: the map going red but for the safe spots, the more
/// the closer it is; and the safe spots still, while its fire sweeps the map.
fn draw_cataclysm(world: &World, canvas: &mut Canvas, view: Camera2d, visible: Vec2) {
    let charge: Option<f32> = world
        .enemies
        .iter()
        .filter_map(|e: &Enemy| e.cast)
        .find(|c: &Cast| c.attack == Attack::Cataclysm)
        .map(|c: Cast| c.charge());
    if let Some(charge) = charge {
        let reach: Vec2 = visible + Vec2::splat(4.0 * CELL);
        let blink: f32 = 0.85 + 0.15 * (world.time * (6.0 + 10.0 * charge)).sin();
        canvas.rect(
            view.position - reach / 2.0,
            reach,
            Color::rgba(0.6, 0.05, 0.02, 0.35 * charge * blink),
        );
    }
    let charge: f32 = charge.unwrap_or(1.0);
    for zone in &world.zones {
        let hold: f32 = shielding(world, *zone);
        canvas.disc(*zone, ZONE_RADIUS, Color::rgba(0.15, 0.9, 0.45, 0.22 + 0.3 * hold));
        canvas.ring(*zone, ZONE_RADIUS, opaque(GREEN).with_alpha(0.9));
        canvas.ring(*zone, ZONE_RADIUS * (1.0 - charge), opaque(GREEN).with_alpha(0.5));
        if hold > 0.01 {
            let edge: f32 = ZONE_RADIUS + 6.0 * hold;
            canvas.band(
                *zone,
                (edge - 4.0 * PIXEL * hold, edge),
                opaque(GREEN).lerp(Color::WHITE, 0.4).with_alpha(hold),
            );
            let ripple: f32 = ZONE_RADIUS * (1.0 + 0.35 * (1.0 - hold));
            canvas.ring(*zone, ripple, opaque(GREEN).with_alpha(0.6 * hold));
        }
    }
}

/// Draws the jets of plasma a boss spins, as its beams are: the way each will
/// go blinking while it gives warning, then each a bright beam with a glow at
/// its nozzle and where it ends.
fn draw_jets(canvas: &mut Canvas, art: &Art, boss: &Enemy, (paces, domes, time): (&Paces, &[(Vec2, f32)], f32)) {
    let Some(cast) = boss
        .cast
        .filter(|c: &Cast| matches!(c.attack, Attack::Spiral | Attack::Breath))
    else {
        return;
    };
    let color: Color = opaque(boss.kind.stats().color);
    for ((nozzle, angle), path) in boss.jets().into_iter().zip(boss.jet_paths(paces, domes)) {
        if !cast.active {
            let blink: f32 = if (time * 14.0).fract() < 0.5 { 0.25 } else { 0.6 };
            canvas.line(nozzle, nozzle + from_angle(angle) * JET_LENGTH, PIXEL, color.with_alpha(blink));
            continue;
        }
        let throb: f32 = 1.0 + 0.15 * (time * 30.0).sin();
        dial::draw_beam(canvas, &path, (BEAM_WIDTH * throb, color));
        draw_glow(canvas, art, nozzle, 0.8, color.with_alpha(0.7));
        draw_glow(canvas, art, path[path.len() - 1], 0.6, color.with_alpha(0.6));
    }
}

/// Draws the walls of fire a cataclysm sends out as rings sweeping across the
/// map, a few close behind one another.
fn draw_sweeps(world: &World, canvas: &mut Canvas, art: &Art, (view, visible): (Camera2d, Vec2)) {
    let seen: f32 = visible.length() / 2.0 + CREST_STEP;
    for &(from, front) in &world.sweeps {
        for (layer, (back, color)) in SWEEP_LAYERS.into_iter().enumerate() {
            let radius: f32 = (front - back).max(1.0);
            let crests: usize = ((TAU * radius / CREST_STEP).ceil() as usize).max(6);
            let look: usize = (front / 60.0) as usize + layer * 5;
            for k in 0..crests {
                let angle: f32 = k as f32 / crests as f32 * TAU;
                let pos: Vec2 = from + from_angle(angle) * radius;
                let sheltered: bool = world.zones.iter().any(|z: &Vec2| (*z - pos).length() < ZONE_RADIUS);
                if sheltered || (pos - view.position).length() > seen {
                    continue;
                }
                canvas.image(art.crest(look + k, angle), pos, 1.0, opaque(color));
            }
        }
    }
}

/// How hard the shield over a safe spot at `zone` is holding off a wall of fire
/// sweeping past it, from 0 to 1.
fn shielding(world: &World, zone: Vec2) -> f32 {
    world
        .sweeps
        .iter()
        .map(|&(from, front): &(Vec2, f32)| {
            let gap: f32 = front - (zone - from).length();
            if gap < -ZONE_RADIUS {
                0.0
            } else {
                (-(gap + ZONE_RADIUS).max(0.0) / SHIELD_FADE).exp()
            }
        })
        .fold(0.0, f32::max)
}

/// Draws the beacon of an escort: a glowing core, pulsing rings, and how much is
/// left of it.
fn draw_beacon(canvas: &mut Canvas, art: &Art, beacon: &Beacon, time: f32) {
    const CORE: Color = Color::rgb(0.47, 0.86, 1.0);
    let left: f32 = (beacon.health / beacon.max).clamp(0.0, 1.0);
    let pulse: f32 = (time * 1.5).fract();
    canvas.blend(Blend::Additive);
    canvas.halo(&art.glow, beacon.pos, GLOW_SIZE * 1.7, CORE.with_alpha(0.38), (time, 0.0));
    canvas.ring(
        beacon.pos,
        BEACON_SIZE * (0.8 + 1.6 * pulse),
        CORE.with_alpha(0.6 * (1.0 - pulse)),
    );
    canvas.blend(Blend::Alpha);
    canvas.disc(beacon.pos, BEACON_SIZE * 0.55, Color::rgb(0.1, 0.16, 0.26));
    canvas.disc(
        beacon.pos,
        BEACON_SIZE * 0.35,
        CORE.lerp(Color::WHITE, 0.3 + 0.3 * (time * 4.0).sin()),
    );
    canvas.ring(beacon.pos, BEACON_SIZE * 0.55, CORE);
    let bar: Vec2 = Vec2::new(BEACON_SIZE * 1.4, 2.0 * PIXEL);
    let corner: Vec2 = snapped(beacon.pos - Vec2::new(bar.x / 2.0, BEACON_SIZE * 0.9));
    let color: Color = if left > 0.35 { CORE } else { opaque(RED) };
    canvas.bar(corner, bar, left, color);
}

/// Draws a leviathan's body, from the sting of its tail up to its neck, each
/// stretch thinner than the one before and lights pulsing down it in a wave. Its
/// body is gone into the void where it dove, while it is down there.
fn draw_body(canvas: &mut Canvas, art: &Art, enemy: &Enemy, time: f32) {
    let diving: bool = enemy.airborne();
    let count: usize = enemy.trail.len();
    for (k, piece) in enemy.trail.iter().enumerate().rev() {
        if diving && (*piece - enemy.burrow).length() < 40.0 {
            continue;
        }
        let ahead: Vec2 = if k == 0 { enemy.pos } else { enemy.trail[k - 1] };
        let angle: f32 = (ahead - *piece).y.atan2((ahead - *piece).x);
        let thinness: usize = if k + 1 == count { 3 } else { 3 * k / count.max(1) };
        let sprite: &Sprite = art.serpent_body(thinness, angle);
        canvas.image(sprite, *piece, 1.0, Color::WHITE);
        let pulse: f32 = 0.5 + 0.5 * (time * 5.0 - k as f32 * 0.7).sin();
        canvas.blend(Blend::Additive);
        draw_glow(canvas, art, *piece, 0.5, Color::rgba(0.45, 1.0, 0.95, 0.45 * pulse));
        if enemy.flash > 0.0 && k + 1 == count {
            canvas.image(sprite, *piece, 1.0, Color::WHITE);
        }
        canvas.blend(Blend::Alpha);
    }
}

/// Draws a leviathan's head, turned the way it goes, its jaws gaping as it
/// readies a move and roaring as it breathes; and while it dives, the hole it
/// went down into closing and the one it will come up out of opening.
fn draw_serpent(canvas: &mut Canvas, art: &Art, enemy: &Enemy, time: f32) {
    let color: Color = opaque(enemy.kind.stats().color);
    if let Some(cast) = enemy.cast.filter(|c: &Cast| c.attack == Attack::Dive) {
        let (going, coming): (f32, f32) = if cast.active {
            (1.0 - cast.progress() * 2.5, (cast.progress() - 0.4) / 0.6)
        } else {
            (cast.charge(), 0.0)
        };
        for (spot, open) in [(enemy.burrow, going), (enemy.mark, coming)] {
            if open > 0.0 {
                let open: f32 = open.min(1.0);
                canvas.blend(Blend::Additive);
                draw_glow(canvas, art, spot, 2.5 * open, color.with_alpha(0.5 * open));
                canvas.blend(Blend::Alpha);
                canvas.sized(art.portal(time * 1.5), spot, PORTAL_SIZE * 2.4 * open, color);
            }
        }
        if cast.active {
            return;
        }
    }
    let neck: Vec2 = enemy.trail.first().copied().unwrap_or(enemy.pos - Vec2::Y);
    let angle: f32 = match enemy.jets().first() {
        Some(&(_, breath)) => breath,
        None => (enemy.pos - neck).y.atan2((enemy.pos - neck).x),
    };
    let gaping: usize = match enemy.cast {
        Some(cast) if cast.attack == Attack::Breath && cast.active => 2,
        Some(_) => 1,
        None if (time * 0.4 + enemy.id as f32 * 0.3).fract() < 0.08 => 1,
        None => 0,
    };
    let head: &Sprite = art.serpent_head(gaping, angle);
    canvas.image(head, enemy.pos, 1.0, Color::WHITE);
    if enemy.flash > 0.0 {
        canvas.blend(Blend::Additive);
        canvas.image(head, enemy.pos, 1.0, Color::WHITE);
        canvas.blend(Blend::Alpha);
    }
}

/// Draws a boss leaping, or thrown back off a dome, `height` up: drawn bigger the
/// higher it is, over a shadow on the ground that shrinks as it rises.
fn draw_leap(canvas: &mut Canvas, enemy: &Enemy, (sprite, tint): (&Sprite, Color), height: f32) {
    let size: f32 = enemy.kind.stats().size;
    let up: f32 = height / LEAP_HEIGHT;
    let ground: Vec2 = enemy.pos + Vec2::Y * (size * 0.3);
    canvas.disc(
        ground,
        size * 0.55 * (1.0 - 0.45 * up),
        Color::rgba(0.0, 0.0, 0.0, 0.5 - 0.25 * up),
    );
    let grown: f32 = if up > 0.35 { 2.0 } else { 1.0 };
    let feet: Vec2 = enemy.pos + Vec2::Y * (sprite.size.y / 2.0 - height);
    canvas.image(sprite, feet - Vec2::Y * (sprite.size.y * grown / 2.0), grown, tint);
}

/// Draws twins bound to each other, and where one that went down is coming back.
fn draw_twins(world: &World, canvas: &mut Canvas) {
    let color: Color = opaque(EnemyKind::Twin.stats().color);
    let twins: Vec<Vec2> = world
        .enemies
        .iter()
        .filter(|e: &&Enemy| e.kind == EnemyKind::Twin)
        .map(|e: &Enemy| e.pos)
        .collect();
    for pair in twins.windows(2) {
        let pulse: f32 = 0.35 + 0.25 * (world.time * 6.0).sin();
        canvas.line(pair[0], pair[1], 2.0 * PIXEL, color.with_alpha(pulse));
    }
    for revival in &world.revivals {
        let left: f32 = (revival.timer / TWIN_REVIVAL).clamp(0.0, 1.0);
        canvas.ring(revival.pos, 90.0, color.with_alpha(0.4));
        canvas.ring(revival.pos, 90.0 * left, color.with_alpha(0.9));
        if let Some(twin) = twins.first() {
            canvas.line(*twin, revival.pos, PIXEL, color.with_alpha(0.25));
        }
    }
}

/// Draws the mirror a boss turns towards the ships, glinting.
fn draw_mirror(canvas: &mut Canvas, boss: &Enemy, time: f32) {
    const PANES: usize = 18;
    let radius: f32 = boss.kind.stats().size * 0.85;
    for i in 0..=PANES {
        let off: f32 = MIRROR_SPAN * (2.0 * i as f32 / PANES as f32 - 1.0);
        let dir: Vec2 = from_angle(boss.turn + off);
        let glint: f32 = 0.5 + 0.5 * (time * 4.0 - i as f32 * 0.6).sin();
        let pane: Color = Color::rgb(0.75, 0.9, 1.0).lerp(Color::WHITE, glint);
        canvas.square(boss.pos + dir * radius, 4.0 * PIXEL, pane.with_alpha(0.85));
    }
}

/// How deep in a boss's smog `ship` is, from 0 outside it to 1 well inside it,
/// thinning with the smog.
fn smothered(world: &World, ship: Vec2) -> f32 {
    world
        .clouds
        .iter()
        .map(|cloud: &Cloud| {
            let deep: f32 = (1.0 - (cloud.pos - ship).length() / cloud.radius).clamp(0.0, SMOG_EDGE) / SMOG_EDGE;
            deep * (cloud.life / 0.8).min(1.0)
        })
        .fold(0.0, f32::max)
}

/// Draws a boss's smog: lumpy puffs, lit from above, swelling out from where
/// its canister burst, drifting around inside it, thinning out at the end.
/// `thick` is how much of it shows: all of it, edge and all, under the ships,
/// and a thinner layer of it over them.
fn draw_cloud(canvas: &mut Canvas, cloud: &Cloud, (time, domes): (f32, &[(Vec2, f32, f32)]), thick: f32) {
    const PUFFS: usize = 16;
    const SWELL: f32 = 0.7;
    let fade: f32 = (cloud.life / 0.8).min(1.0);
    let swell: f32 = 1.0 - (1.0 - ((CLOUD_LIFE - cloud.life) / SWELL).clamp(0.0, 1.0)).powi(3);
    let radius: f32 = cloud.radius * swell;
    for i in 0..PUFFS {
        let own: f32 = i as f32 * 0.618;
        let angle: f32 = own * TAU + time * (0.3 + 0.2 * own.fract());
        let away: f32 = radius * (0.2 + 0.7 * (own * 1.7).fract());
        let size: f32 = radius * (0.25 + 0.15 * (own * 2.3).fract());
        let pos: Vec2 = shoved(cloud.pos + from_angle(angle) * away, size, domes);
        crate::effects::draw_puff(
            canvas,
            (pos, size * 0.85),
            Color::rgba(0.2, 0.38, 0.18, 0.3 * fade * thick),
            own,
        );
    }
    if thick >= 1.0 {
        canvas.ring(cloud.pos, radius, Color::rgba(0.55, 0.7, 0.4, 0.5 * fade));
    }
}

/// Draws a canister of poison on its way down: a ring where it will burst,
/// closing in as it falls, its shadow on the ground, and the canister itself up
/// in the air.
fn draw_shell(canvas: &mut Canvas, shell: &Shell) {
    const GAS: Color = Color::rgb(0.47, 0.67, 0.31);
    let along: f32 = shell.progress();
    let ground: Vec2 = shell.from.lerp(shell.to, along);
    let height: f32 = 4.0 * SHELL_ARC * along * (1.0 - along);
    canvas.ring(shell.to, CLOUD_RADIUS, GAS.with_alpha(0.45));
    canvas.ring(shell.to, CLOUD_RADIUS * (1.0 - along), GAS.with_alpha(0.9));
    canvas.disc(ground, 10.0 + 8.0 * along, Color::rgba(0.0, 0.0, 0.0, 0.4));
    let up: Vec2 = ground - Vec2::Y * height;
    canvas.square(up, 5.0 * PIXEL, Color::rgb(0.15, 0.2, 0.1));
    canvas.square(up, 3.0 * PIXEL, GAS);
}

/// Draws a boss drawing everything in like a black hole: a well of dark round
/// it, a thin ring of light at its edge, and dust spiralling in from all round.
/// Each grain starts short and thick, stretches out long and thin as it falls
/// faster, reddens as it nears the edge, and slides over it to be swallowed a
/// little at a time. It falls slowly as the boss gives warning and picks up
/// smoothly as it pulls.
fn draw_pull(canvas: &mut Canvas, art: &Art, boss: &Enemy, clocks: &Clocks) {
    let Some(cast) = boss.cast.filter(|c: &Cast| c.attack == Attack::Pull) else {
        return;
    };
    let grown: f32 = cast.charge();
    let fallen: f32 = pull_progress(cast.since_start(), cast.attack.timing().0);
    let (horizon, reach): (f32, f32) = PULL_SPAN;
    let (short, long): (f32, f32) = PULL_STRETCH;
    let along = |radius: f32, turn: f32| -> Vec2 { pull_spot(boss.pos, radius, turn) };

    canvas.blend(Blend::Alpha);
    canvas.sized(&art.glow, boss.pos, reach * grown, Color::rgba(0.0, 0.0, 0.0, 0.5 * grown));
    canvas.blend(Blend::Additive);
    let dust: Color = opaque(boss.kind.stats().color).lerp(Color::WHITE, 0.45);
    let hot: Color = dust.lerp(Color::WHITE, 0.7);
    let red: Color = opaque((200, 40, 30));
    let strength: f32 = 0.35 + 0.65 * grown;
    canvas.band(boss.pos, (horizon - PIXEL, horizon + PIXEL), hot.with_alpha(0.6 * grown));
    let own: &[f32] = clocks.motes_of(boss).unwrap_or(&[]);
    for i in 0..PULL_MOTES {
        let (head, turn, phase): (f32, f32, f32) = mote(i, own.get(i).copied().unwrap_or(fallen));
        let close: f32 = (1.0 - (head - horizon) / (reach - horizon)).clamp(0.0, 1.0);
        let tail: f32 = (head + short + (long - short) * close * close).min(reach);
        let end: f32 = head.max(horizon);
        if tail <= end {
            continue;
        }
        let left: f32 = (tail - end) / (tail - head);
        let fade: f32 = (phase / 0.12).min(1.0) * left;
        let thick: f32 = PIXEL * (2.0 - close).max(1.0);
        let mut from: Vec2 = along(tail, turn);
        for k in 1..=PULL_BENDS {
            let radius: f32 = tail + (end - tail) * k as f32 / PULL_BENDS as f32;
            let near: f32 = 1.0 - (radius - horizon) / (reach - horizon);
            let shade: Color = if near < 0.7 {
                dust.lerp(hot, near / 0.7)
            } else {
                hot.lerp(red, (near - 0.7) / 0.3)
            };
            let to: Vec2 = along(radius, turn);
            let lit: f32 = 0.4 + 0.6 * k as f32 / PULL_BENDS as f32;
            canvas.line(from, to, thick, shade.with_alpha(strength * fade * lit));
            from = to;
        }
    }
}

/// What a thing is to the clocks: an enemy, a cloud of gas hanging on one, or
/// whatever stays put where it is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Key {
    Enemy(u32),
    Cloud(u32),
    Spot(i32, i32),
}

impl Key {
    fn spot(pos: Vec2) -> Self {
        Self::Spot(pos.x.round() as i32, pos.y.round() as i32)
    }
}

/// How far what is drawn has come along, each thing only as fast as time runs
/// where it is: the time each enemy and each thing that stays put goes by, how
/// far each grain of dust falling into a boss's pull has fallen, and each speck
/// a black hole draws in.
#[derive(Default)]
pub struct Clocks {
    last:   f32,
    own:    Vec<(Key, f32)>,
    motes:  Vec<(u32, f32, Vec<f32>)>,
    specks: Vec<f32>,
    domes:  Vec<(Vec2, f32, f32)>,
}

impl Clocks {
    /// Moves every clock on by as far as the run has gone since last time.
    pub fn step(&mut self, world: &World) {
        let paces: Paces = world.paces();
        let dt: f32 = (world.time - self.last).clamp(0.0, 1.0);
        self.last = world.time;

        let mut keys: Vec<(Key, f32)> = world
            .enemies
            .iter()
            .chain(&world.husks)
            .map(|e: &Enemy| (Key::Enemy(e.id), paces.around(e)))
            .collect();
        keys.extend(
            world
                .clouds
                .iter()
                .map(|c: &Cloud| (Self::cloud(c), paces.at_big(c.pos))),
        );
        let spots = world
            .asteroids
            .iter()
            .map(|a: &Asteroid| a.pos)
            .chain(world.mines.iter().copied())
            .chain(world.hole);
        keys.extend(spots.map(|pos: Vec2| (Key::spot(pos), paces.at(pos))));
        self.own = keys
            .into_iter()
            .map(|(key, pace): (Key, f32)| {
                let was: f32 = self.of(key).unwrap_or(world.time - dt);
                (key, was + dt * pace)
            })
            .collect();

        self.step_motes(world, &paces);
        self.step_specks(world, &paces, dt);
        self.step_domes(world, dt);
    }

    fn cloud(cloud: &Cloud) -> Key {
        if cloud.anchor == u32::MAX {
            Key::spot(cloud.pos)
        } else {
            Key::Cloud(cloud.anchor)
        }
    }

    fn of(&self, key: Key) -> Option<f32> {
        self.own
            .iter()
            .find(|k: &&(Key, f32)| k.0 == key)
            .map(|k: &(Key, f32)| k.1)
    }

    /// The time gone by for `enemy`, or for the run if it has no clock yet.
    fn enemy(&self, enemy: &Enemy, time: f32) -> f32 {
        self.of(Key::Enemy(enemy.id)).unwrap_or(time)
    }

    /// The time gone by at `pos`, for what stays put there.
    fn at(&self, pos: Vec2, time: f32) -> f32 {
        self.of(Key::spot(pos)).unwrap_or(time)
    }

    /// Moves every grain falling into a pull on by as far as its pull has gone.
    fn step_motes(&mut self, world: &World, paces: &Paces) {
        let mut next: Vec<(u32, f32, Vec<f32>)> = Vec::new();
        for boss in &world.enemies {
            let Some(cast) = boss.cast.filter(|c: &Cast| c.attack == Attack::Pull) else {
                continue;
            };
            let fallen: f32 = pull_progress(cast.since_start(), cast.attack.timing().0);
            let (last, mut own): (f32, Vec<f32>) =
                match self.motes.iter().position(|m: &(u32, f32, Vec<f32>)| m.0 == boss.id) {
                    Some(k) if self.motes[k].1 <= fallen => {
                        let (_, last, own): (u32, f32, Vec<f32>) = self.motes.swap_remove(k);
                        (last, own)
                    }
                    _ => (fallen, vec![fallen; PULL_MOTES]),
                };
            for (i, own) in own.iter_mut().enumerate() {
                let (head, turn, _): (f32, f32, f32) = mote(i, *own);
                *own += (fallen - last) * paces.at(pull_spot(boss.pos, head.max(PULL_SPAN.0), turn));
            }
            next.push((boss.id, fallen, own));
        }
        self.motes = next;
    }

    /// Has the domes standing rise to push gas away, and those gone let it back
    /// little by little: where each is, how far it reaches and how far up it is.
    fn step_domes(&mut self, world: &World, dt: f32) {
        let mut next: Vec<(Vec2, f32, f32)> = Vec::new();
        for (pos, reach) in world.domes() {
            let was: f32 = self
                .domes
                .iter()
                .find(|d: &&(Vec2, f32, f32)| (d.0 - pos).length() < DOME_MATCH)
                .map_or(0.0, |d: &(Vec2, f32, f32)| d.2);
            next.push((pos, reach, (was + dt / DOME_RISE).min(1.0)));
        }
        for &(pos, reach, up) in &self.domes {
            if !next
                .iter()
                .any(|d: &(Vec2, f32, f32)| (d.0 - pos).length() < DOME_MATCH)
                && up > dt / DOME_FALL
            {
                next.push((pos, reach, up - dt / DOME_FALL));
            }
        }
        self.domes = next;
    }

    /// Moves every speck a black hole draws in on by `dt`.
    fn step_specks(&mut self, world: &World, paces: &Paces, dt: f32) {
        let Some(hole) = world.hole else {
            self.specks.clear();
            return;
        };
        if self.specks.len() != HOLE_SPECKS {
            self.specks = vec![world.time * HOLE_FALL; HOLE_SPECKS];
        }
        for (i, own) in self.specks.iter_mut().enumerate() {
            *own += dt * HOLE_FALL * paces.at(hole + speck(i, *own).0);
        }
    }

    /// How far each grain falling into `boss` has come, if it is pulling.
    fn motes_of(&self, boss: &Enemy) -> Option<&[f32]> {
        self.motes
            .iter()
            .find(|m: &&(u32, f32, Vec<f32>)| m.0 == boss.id)
            .map(|m: &(u32, f32, Vec<f32>)| m.2.as_slice())
    }
}

/// How many specks a black hole draws in, how far from it they start, and how
/// many times a second each one falls in.
const HOLE_SPECKS: usize = 60;
const HOLE_REACH: f32 = 380.0;
const HOLE_FALL: f32 = 0.3;

/// Where speck `i` falling into a black hole is, from the hole, `fallen` falls
/// in, and how far through its fall.
fn speck(i: usize, fallen: f32) -> (Vec2, f32) {
    let own: f32 = i as f32 * 0.618;
    let fallen: f32 = (fallen + own).fract();
    let away: f32 = HOLE_CORE + HOLE_REACH * (1.0 - fallen).powi(2);
    (from_angle(own * TAU * 5.0 + fallen * 4.5) * away, fallen)
}

/// How far a dome may have moved since the last frame to be the same one, how
/// long it takes to push gas away once up, and to let it back once down.
const DOME_MATCH: f32 = 8.0;
const DOME_RISE: f32 = 0.25;
const DOME_FALL: f32 = 1.0;

/// Where a puff of gas `size` across at `pos` is pushed to by the domes that are
/// up, out to their rims, and swirling along them, as far as each is up.
fn shoved(pos: Vec2, size: f32, domes: &[(Vec2, f32, f32)]) -> Vec2 {
    domes
        .iter()
        .fold(pos, |pos: Vec2, &(center, reach, up): &(Vec2, f32, f32)| {
            let gap: Vec2 = pos - center;
            let edge: f32 = reach + size * 0.4;
            let far: f32 = gap.length();
            if far >= edge {
                return pos;
            }
            let out: Vec2 = if far > 1e-3 { gap / far } else { Vec2::X };
            let swirl: Vec2 = Vec2::new(-out.y, out.x) * ((edge - far) * 0.3);
            pos + (out * (edge - far) + swirl) * up
        })
}

/// Where grain `i` of a pull's dust is once it has come `fallen` falls: how far
/// from the boss its head is, which way, and how far through its fall.
fn mote(i: usize, fallen: f32) -> (f32, f32, f32) {
    let scatter = |k: f32| -> f32 { ((i as f32 * 12.9898 + k * 78.233).sin() * 43_758.547).fract().abs() };
    let (horizon, reach): (f32, f32) = PULL_SPAN;
    let sink: f32 = horizon - PULL_STRETCH.1;
    let turn: f32 = (i as f32 + scatter(1.0)) / PULL_MOTES as f32 * TAU + fallen * PULL_TURN;
    let phase: f32 = (scatter(2.0) + fallen).fract();
    (sink + (reach - sink) * (1.0 - phase * phase), turn, phase)
}

/// The spot on a pull's spiral `radius` from its middle, turned by `turn`.
fn pull_spot(middle: Vec2, radius: f32, turn: f32) -> Vec2 {
    middle + from_angle(turn + PULL_SPIRAL * (PULL_SPAN.1 / radius).ln()) * radius
}

/// How far dust falling into a boss's pull has come, in falls, `elapsed` into
/// it: slowly through the warning `lead`, then picking up smoothly.
fn pull_progress(elapsed: f32, lead: f32) -> f32 {
    let (slow, fast): (f32, f32) = PULL_PACE;
    let past: f32 = (elapsed - lead).max(0.0) / PULL_RAMP;
    let ramped: f32 = if past < 1.0 {
        PULL_RAMP * (past.powi(3) - past.powi(4) / 2.0)
    } else {
        (elapsed - lead) - PULL_RAMP / 2.0
    };
    slow * elapsed + (fast - slow) * ramped
}

/// Draws a dome: springing up past its size and settling as it rises, a shell
/// of light with facets running round it and a honeycomb inside, a wave of light
/// running out across its cells, flickering as it ends.
fn draw_dome(world: &World, canvas: &mut Canvas, dome: &Device) {
    const FACETS: usize = 12;
    const CELL: f32 = 18.0;

    let time: f32 = world.time;
    let ending: bool = dome.timer < 0.8 && (time * 16.0).fract() < 0.5;
    let strength: f32 = if ending { 0.35 } else { 1.0 };
    let color: Color = opaque(world.ship_color(dome.owner));
    let risen: f32 = (dome.held / DOME_SPRING).min(1.0);
    let reach: f32 = dome.reach * (1.0 + 2.2 * (risen - 1.0).powi(3) + 1.2 * (risen - 1.0).powi(2));
    let at = |angle: f32, away: f32| -> Vec2 { dome.pos + from_angle(angle) * (reach * away) };
    canvas.disc(dome.pos, reach, color.with_alpha(0.03 * strength));

    let (cols, rows): (i32, i32) = ((reach / (CELL * 1.5)) as i32 + 1, (reach / (CELL * 1.732)) as i32 + 1);
    for i in -cols..=cols {
        for j in -rows..=rows {
            let shift: f32 = if i % 2 != 0 { 0.5 } else { 0.0 };
            let middle: Vec2 = dome.pos + Vec2::new(i as f32 * CELL * 1.5, (j as f32 + shift) * CELL * 1.732);
            let away: f32 = (middle - dome.pos).length();
            if away > reach - CELL {
                continue;
            }
            let wave: f32 = (away * 0.045 - time * 3.0).sin().max(0.0).powi(3);
            let tone: Color = color.with_alpha((0.06 + 0.3 * wave) * strength * risen);
            for k in 0..6 {
                let (a, b): (f32, f32) = (TAU * k as f32 / 6.0, TAU * (k + 1) as f32 / 6.0);
                let corner = |angle: f32| -> Vec2 { middle + from_angle(angle) * (CELL * 0.9) };
                canvas.line(corner(a), corner(b), PIXEL, tone);
            }
        }
    }

    canvas.ring(dome.pos, reach, color.with_alpha(0.8 * strength));
    canvas.ring(dome.pos, reach * 0.93, color.with_alpha(0.25 * strength));
    for i in 0..FACETS {
        let angle: f32 = TAU * i as f32 / FACETS as f32 + time * 0.25;
        let wave: f32 = 0.5 + 0.5 * (angle * 3.0 + time * 4.0).sin();
        canvas.line(at(angle, 0.93), at(angle, 1.0), PIXEL, color.with_alpha(0.7 * strength));
        canvas.square(at(angle + 0.13, 0.965), 2.0 * PIXEL, color.with_alpha(wave * strength));
    }
}

/// How long a dome takes to spring up.
const DOME_SPRING: f32 = 0.3;

/// Draws a copy of a ship: a vanguard's wingman, or what a chrono left of itself,
/// a ghost of light in the middle of a dial running out, torn by lines of static.
fn draw_copy(world: &World, canvas: &mut Canvas, art: &Art, copy: &Decoy) {
    const TICKS: usize = 24;
    let ship: Ship = world.players[copy.owner].loadout.ship;
    let color: Color = opaque(world.ship_color(copy.owner));
    let sprite: &Sprite = art.ship(ship, copy.facing);
    if ship != Ship::Chrono {
        canvas.image(sprite, copy.pos, 1.0, color.with_alpha(0.8));
        return;
    }
    let left: f32 = (copy.timer / COPY_TIME).clamp(0.0, 1.0);
    let time: f32 = world.time;
    let jump: f32 = if (time * 7.0).fract() < 0.15 { 2.0 * PIXEL } else { 0.0 };
    draw_glow(canvas, art, copy.pos, 1.0, color.with_alpha(0.3));
    for (off, tint) in [
        (-jump - PIXEL, Color::rgb(0.4, 0.7, 1.0)),
        (jump + PIXEL, Color::rgb(1.0, 0.75, 0.4)),
    ] {
        canvas.image(sprite, copy.pos + Vec2::X * off, 1.0, tint.with_alpha(0.35));
    }
    canvas.image(sprite, copy.pos, 1.0, color.with_alpha(0.65));
    for k in 0..TICKS {
        let share: f32 = k as f32 / TICKS as f32;
        let out: Vec2 = from_angle(share * TAU - PI / 2.0);
        let big: bool = k % 6 == 0;
        let (inner, shade): (f32, f32) = (if big { 33.0 } else { 37.0 }, if share < left { 0.9 } else { 0.12 });
        canvas.line(copy.pos + out * inner, copy.pos + out * 42.0, PIXEL, color.with_alpha(shade));
    }
    let hand: Vec2 = from_angle(left * TAU - PI / 2.0);
    canvas.line(
        copy.pos + hand * 22.0,
        copy.pos + hand * 40.0,
        2.0 * PIXEL,
        Color::WHITE.with_alpha(0.9),
    );
}

/// Draws where enemies still take a phantom to be: its shape breaking up into
/// shreds of smoke, and a question over every enemy fooled by it.
fn draw_unseen(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    const SHREDS: usize = 14;
    const FOOLED: f32 = 620.0;
    let player: &Player = &world.players[pilot];
    let (ghost, left): (Vec2, f32) = player.unseen;
    if left <= 0.0 {
        return;
    }
    let color: Color = opaque(world.ship_color(pilot));
    let fade: f32 = (left / 0.5).min(1.0);
    let flicker: f32 = 0.45 + 0.2 * (world.time * 30.0).sin();
    draw_glow(canvas, art, ghost, 0.8, color.with_alpha(0.2 * fade));
    for k in 0..SHREDS {
        let own: f32 = k as f32 * 2.399;
        let rise: f32 = (world.time * 0.9 + k as f32 * 0.173).fract();
        let at: Vec2 = ghost + from_angle(own + rise * 1.5) * (20.0 + 30.0 * rise);
        canvas.square(at, PIXEL * (2.0 - rise), color.with_alpha(0.45 * (1.0 - rise) * fade));
    }
    let sprite: &Sprite = art.ship(player.loadout.ship, player.facing);
    for (k, strength) in [(1.0, 0.35), (-1.0, 0.35), (0.0, flicker + 0.3)] {
        let torn: f32 = k * PIXEL * (1.0 + (world.time * 9.0).sin());
        canvas.image(
            sprite,
            ghost + Vec2::X * torn,
            1.0,
            Color::WHITE.lerp(color, 0.3).with_alpha(strength * fade),
        );
    }
    for enemy in &world.enemies {
        let taken_in: bool = !enemy.kind.is_rooted() && !enemy.illusion && (enemy.pos - ghost).length() < FOOLED;
        if taken_in && (!enemy.kind.is_boss() || left > UNSEEN_BOSS) {
            let above: f32 = enemy.pos.y - enemy.kind.stats().size / 2.0 - 36.0;
            let bob: f32 = (world.time * 8.0 + enemy.pos.x).sin() * PIXEL;
            canvas.text_centered("?", enemy.pos.x, above + bob, Style::Small, color.with_alpha(fade));
        }
    }
}

/// Draws the grudge a bulwark's shield holds: embers gathering round the ship one
/// by one, redder and beating faster the bigger it is, flaring once it is whole.
fn draw_grudge(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    const EMBERS: usize = 12;
    let player: &Player = &world.players[pilot];
    let grudge: f32 = player.grudge;
    if grudge <= 0.0 {
        return;
    }
    let beat: f32 = 0.6 + 0.4 * (world.time * (6.0 + 10.0 * grudge)).sin();
    let glow: Color = opaque(world.ship_color(pilot)).lerp(Color::rgb(1.0, 0.25, 0.15), grudge);
    draw_glow(canvas, art, player.pos, 0.7 + grudge, glow.with_alpha(0.55 * grudge * beat));
    let lit: usize = (grudge * EMBERS as f32).ceil() as usize;
    for k in 0..lit {
        let turn: f32 = TAU * k as f32 / EMBERS as f32 + world.time * (0.8 + 2.0 * grudge);
        let at: Vec2 = player.pos + from_angle(turn) * 39.0;
        let tail: Vec2 = player.pos + from_angle(turn - 0.22) * 39.0;
        canvas.line(tail, at, PIXEL, glow.with_alpha(0.5));
        canvas.square(at, 2.0 * PIXEL, glow.lerp(Color::WHITE, 0.4 * beat));
    }
    if grudge >= 1.0 {
        for k in 0..6 {
            let out: Vec2 = from_angle(TAU * k as f32 / 6.0 - world.time * 1.5);
            let reach: f32 = 48.0 + 9.0 * beat;
            canvas.line(player.pos + out * 45.0, player.pos + out * reach, 2.0 * PIXEL, glow);
        }
    }
}

/// Draws a ship riding its comet: a bow of fire ahead of it, and streaks of speed
/// tearing past on both sides.
fn draw_rider(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    const STREAKS: usize = 10;
    let player: &Player = &world.players[pilot];
    if !player.riding {
        return;
    }
    let color: Color = opaque(WeaponType::Pulse.color());
    let way: Vec2 = player.vel.normalise();
    let side: Vec2 = Vec2::new(-way.y, way.x);
    draw_glow(canvas, art, player.pos, 1.6, color.with_alpha(0.5));
    for (near, width, shade) in [(34.0, 3.0, 0.95), (42.0, 2.0, 0.6), (50.0, 1.0, 0.35)] {
        let tip: Vec2 = player.pos + way * near;
        for wing in [-1.0, 1.0] {
            let back: Vec2 = player.pos - way * 12.0 + side * (wing * near * 0.95);
            let tone: Color = Color::WHITE.lerp(color, 1.0 - shade);
            canvas.line(tip, back, width * PIXEL, tone.with_alpha(shade));
        }
    }
    for k in 0..STREAKS {
        let gone: f32 = (world.time * 4.0 + k as f32 * 0.37).fract();
        let aside: f32 = ((k as f32 * 0.618).fract() - 0.5) * 110.0;
        let from: Vec2 = player.pos + side * aside + way * (60.0 - 200.0 * gone);
        canvas.line(from, from - way * 42.0, PIXEL, color.with_alpha(0.7 * (1.0 - gone)));
    }
}

/// Draws the disc running round the edge of a dome, and the cut of light it drags
/// along the rim behind it.
fn draw_sentry(world: &World, canvas: &mut Canvas, art: &Art, dome: &Device) {
    const CUT: usize = 14;
    let Some(at) = world.sentry(dome) else { return };
    let color: Color = opaque(world.ship_color(dome.owner));
    let out: Vec2 = (at - dome.pos).normalise();
    let angle: f32 = out.y.atan2(out.x);
    canvas.blend(Blend::Additive);
    for k in 0..CUT {
        let (a, b): (f32, f32) = (k as f32 * 0.075, (k + 1) as f32 * 0.075);
        let gone: f32 = k as f32 / CUT as f32;
        let (from, to): (Vec2, Vec2) = (
            dome.pos + from_angle(angle - a) * dome.reach,
            dome.pos + from_angle(angle - b) * dome.reach,
        );
        let tone: Color = Color::WHITE.lerp(color, (gone * 2.0).min(1.0));
        canvas.line(from, to, PIXEL * (5.0 - 4.0 * gone), tone.with_alpha(0.8 * (1.0 - gone)));
    }
    canvas.blend(Blend::Alpha);
    let disc: Bullet = Bullet {
        size: SENTRY_SIZE,
        ..Bullet::new(WeaponType::Disc, at, Vec2::X)
    };
    draw_disc(canvas, art, &disc, (color, world.time * 1.6));
}

/// Draws the lights under the ships: warnings, explosions and auras.
fn draw_lights(world: &World, canvas: &mut Canvas, (art, clocks): (&Art, &Clocks), me: usize) {
    let ship: Ship = world.players[me].loadout.ship;

    canvas.blend(Blend::Additive);
    draw_warnings(world, canvas, (art, clocks));
    world.fx.draw_lights(canvas, art, ship);
    for decoy in &world.decoys {
        let tint: Color = opaque(world.ship_color(me)).with_alpha(0.7);
        canvas.image(art.ship(ship, decoy.facing), decoy.pos, 1.0, tint);
    }
    for dome in world.devices.iter().filter(|d: &&Device| d.kind == DeviceKind::Dome) {
        draw_dome(world, canvas, dome);
    }
    dial::draw_bent(world, canvas);
    for wing in &world.wings {
        draw_copy(world, canvas, art, wing);
    }
    for pilot in (0..world.players.len()).filter(|&p: &usize| world.players[p].alive()) {
        draw_unseen(world, canvas, art, pilot);
        draw_grudge(world, canvas, art, pilot);
        draw_rider(world, canvas, art, pilot);
    }
    draw_auras(world, canvas, art);
    for boss in world.enemies.iter().filter(|e: &&Enemy| e.cast.is_some()) {
        draw_pull(canvas, art, boss, clocks);
    }
    draw_twins(world, canvas);
    for &(pos, life, _) in &world.embers {
        let left: f32 = life / 1.4;
        let flicker: f32 = 0.8 + 0.2 * (world.time * 30.0 + pos.x).sin();
        canvas.disc(pos, 26.0 * left + 6.0, Color::rgba(1.0, 0.45, 0.1, 0.45 * left * flicker));
        canvas.disc(pos, 12.0 * left + 3.0, Color::rgba(1.0, 0.85, 0.4, 0.6 * left));
    }
    for (a, b) in world.tethers() {
        let (from, to): (Vec2, Vec2) = (world.players[a].pos, world.players[b].pos);
        let pulse: f32 = 0.55 + 0.35 * (world.time * 9.0).sin();
        canvas.line(from, to, 2.0 * PIXEL, opaque(world.ship_color(a)).with_alpha(pulse));
        canvas.line(from, to, PIXEL, Color::WHITE.with_alpha(pulse));
    }
    for enemy in world.enemies.iter().filter(|e: &&Enemy| e.kind.is_boss()) {
        draw_wards(world, canvas, enemy);
        draw_armor(
            canvas,
            enemy,
            (&world.paces(), &world.shields(), clocks.enemy(enemy, world.time)),
        );
    }
    canvas.blend(Blend::Alpha);
}

/// Draws a black hole, and what it draws in from all around.
fn draw_hole(canvas: &mut Canvas, art: &Art, hole: Vec2, (time, clocks): (f32, &Clocks)) {
    let time: f32 = clocks.at(hole, time);
    canvas.blend(Blend::Additive);
    canvas.halo(&art.glow, hole, GLOW_SIZE * 2.8, Color::rgba(0.4, 0.1, 0.9, 0.45), (time, 0.0));
    for i in 0..HOLE_SPECKS {
        let own: f32 = clocks.specks.get(i).copied().unwrap_or(time * HOLE_FALL);
        let (spot, fallen): (Vec2, f32) = speck(i, own);
        canvas.square(hole + spot, 2.0 * PIXEL, Color::rgba(0.6, 0.3, 1.0, fallen));
    }
    canvas.blend(Blend::Alpha);
    canvas.image(art.hole(time), hole, 1.0, Color::WHITE);
}

/// Hides everything but what is around the `ship`.
fn draw_darkness(canvas: &mut Canvas, art: &Art, ship: Vec2, view: Camera2d, visible: Vec2) {
    draw_veil(canvas, art, ship, (view, visible), (1.0, 1.0));
}

/// Draws the dark all round `ship` but for a clearing about it, `scale` times
/// the darkness picture's size, `thick` of the way to as dark as it gets.
fn draw_veil(
    canvas: &mut Canvas,
    art: &Art,
    ship: Vec2,
    (view, visible): (Camera2d, Vec2),
    (scale, thick): (f32, f32),
) {
    let size: Vec2 = snapped(art.darkness.size * scale);
    let corner: Vec2 = snapped(ship - size / 2.0);
    let far: Vec2 = visible + size + Vec2::splat(2.0 * ship.length() + view.position.length());
    let black: Color = Color::rgba(0.0, 0.0, 0.0, DARKEST * thick);

    canvas.image_at(&art.darkness, corner, size, Color::WHITE.with_alpha(thick));
    for side in [-far.y, size.y] {
        canvas.rect(corner + Vec2::new(-far.x, side), Vec2::new(size.x + 2.0 * far.x, far.y), black);
    }
    for side in [-far.x, size.x] {
        canvas.rect(corner + Vec2::X * side, Vec2::new(far.x, size.y), black);
    }
}

/// Draws the eyes of enemies, glowing in the dark.
fn draw_eyes(world: &World, canvas: &mut Canvas) {
    canvas.blend(Blend::Additive);
    for enemy in world.enemies.iter().filter(|e: &&Enemy| !e.kind.is_rooted()) {
        let size: f32 = enemy.kind.stats().size;
        let eye: f32 = if enemy.kind.is_boss() { 4.0 } else { 2.0 } * PIXEL;
        for side in [-1.0, 1.0] {
            let spot: Vec2 = enemy.pos + Vec2::new(side * size * 0.2, -size * 0.1);
            canvas.square(spot, eye, opaque(enemy.kind.stats().color));
        }
    }
    canvas.blend(Blend::Alpha);
}

/// Draws what drifts through a sector: near things faster than far ones.
fn draw_weather(canvas: &mut Canvas, (weather, accent): (Weather, Rgb), view: Camera2d, visible: Vec2, time: f32) {
    let (count, drift, size, color): (usize, Vec2, Vec2, Rgb) = match weather {
        Weather::Clear => return,
        Weather::Snow => (110, Vec2::new(-40.0, 90.0), Vec2::ONE, (230, 240, 255)),
        Weather::Embers => (80, Vec2::new(30.0, -110.0), Vec2::ONE, (255, 140, 50)),
        Weather::Dust => (110, Vec2::new(-260.0, 24.0), Vec2::new(2.0, 1.0), accent),
        Weather::Spores => (50, Vec2::new(20.0, -24.0), Vec2::splat(2.0), accent),
        Weather::Rain => (90, Vec2::new(-90.0, 900.0), Vec2::new(1.0, 7.0), (140, 180, 230)),
    };

    let area: Vec2 = visible + Vec2::splat(60.0);
    for i in 0..count {
        let own = |factor: f32| -> f32 { (i as f32 * factor).fract() };
        let near: f32 = 0.6 + 0.8 * own(0.367);
        let sway: Vec2 = from_angle(time * (0.6 + own(0.71)) + own(0.23) * TAU) * 14.0;
        let free: Vec2 = Vec2::new(own(0.618) * area.x, own(0.7549) * area.y) + drift * (time * near) + sway;
        let seen: Vec2 = free - view.position * near;
        let spot: Vec2 = Vec2::new(seen.x.rem_euclid(area.x), seen.y.rem_euclid(area.y)) - area / 2.0;
        let faint: f32 = 0.15 + 0.4 * own(0.911);
        canvas.rect(snapped(view.position + spot), size * PIXEL, opaque(color).with_alpha(faint));
    }
}

/// Draws space: a nebula, whatever hangs in front of it, and the stars.
fn draw_backdrop(canvas: &mut Canvas, art: &Art, place: &Place, view: Camera2d, visible: Vec2) {
    let far_view = |canvas: &mut Canvas, (layer, pace): (Layer, f32)| -> Camera2d {
        let camera: Camera2d = Camera2d {
            position: snapped(VIEW_SIZE / 2.0 + (view.position - arena::center()) * pace),
            ..view
        };
        canvas.camera(layer, camera);
        canvas.layer(layer);
        camera
    };

    let camera: Camera2d = far_view(canvas, NEBULA);
    draw_tiled(canvas, &place.nebula, camera, visible, Color::WHITE);

    far_view(canvas, SCENERY);
    let (scenery, pos): &(Sprite, Vec2) = &place.scenery;
    canvas.image(scenery, *pos, 1.0, Color::WHITE);

    let camera: Camera2d = far_view(canvas, FAR_STARS);
    draw_tiled(canvas, &art.stars_far, camera, visible, Color::WHITE);
    let camera: Camera2d = far_view(canvas, NEAR_STARS);
    draw_tiled(canvas, &art.stars_near, camera, visible, Color::WHITE);
    let camera: Camera2d = far_view(canvas, DEBRIS);
    draw_tiled(
        canvas,
        &art.debris,
        camera,
        visible,
        place.edge.lerp(Color::WHITE, 0.15).with_alpha(0.5),
    );
}

/// Covers everything `camera` sees with copies of `sprite`.
fn draw_tiled(canvas: &mut Canvas, sprite: &Sprite, camera: Camera2d, visible: Vec2, tint: Color) {
    let half: Vec2 = visible / 2.0 + Vec2::splat(CELL);
    let (min, max): (Vec2, Vec2) = (camera.position - half, camera.position + half);

    let mut y: f32 = (min.y / sprite.size.y).floor() * sprite.size.y;
    while y < max.y {
        let mut x: f32 = (min.x / sprite.size.x).floor() * sprite.size.x;
        while x < max.x {
            canvas.image_at(sprite, Vec2::new(x, y), sprite.size, tint);
            x += sprite.size.x;
        }
        y += sprite.size.y;
    }
}

/// Draws the rocks in view, each look of them in a single run.
fn draw_rocks(world: &World, canvas: &mut Canvas, place: &Place, view: Camera2d, visible: Vec2) {
    let half: Vec2 = visible / 2.0 + Vec2::splat(2.0 * CELL);

    for large in [true, false] {
        let looks: &[Sprite] = place.rocks(large);
        for (look, sprite) in looks.iter().enumerate() {
            for rock in &world.arena.rocks {
                let gap: Vec2 = (rock.center - view.position).abs();
                let in_view: bool = gap.x < half.x && gap.y < half.y;
                if in_view && rock.large == large && rock.variant % looks.len() == look {
                    let drift: Vec2 = if place.loose { scatter(rock.variant) } else { Vec2::ZERO };
                    canvas.image(sprite, rock.center + drift, 1.0, Color::WHITE);
                }
            }
        }
    }
}

/// A couple of pixels in some direction, always the same for a given `seed`.
fn scatter(seed: usize) -> Vec2 {
    let offset = |factor: usize| -> f32 { ((seed * factor) % 5) as f32 - 2.0 };
    Vec2::new(offset(37), offset(53)) * PIXEL
}

/// Draws the energy fence where the map ends, only where the ship comes near it: a
/// stretch of running dashes, brightest in front of the ship and fading away to
/// each side, and thicker once the ship is up against it.
fn draw_fence(world: &World, canvas: &mut Canvas, place: &Place, view: Camera2d, visible: Vec2, me: usize) {
    let ship: Vec2 = world.players[me].pos;
    let start: f32 = ((world.time * FENCE_SPEED) % FENCE_DASH / PIXEL).floor() * PIXEL - FENCE_DASH;

    for edge in &world.arena.rim {
        let end: Vec2 = edge.from + edge.along * edge.length;
        let shown: Vec2 = (view.position - (edge.from + end) / 2.0).abs() - (end - edge.from) / 2.0;
        if shown.x > visible.x || shown.y > visible.y {
            continue;
        }

        let gap: f32 = (ship - edge.from).dot(edge.inward).abs();
        let against: bool = gap < PLAYER_SIZE;
        let width: f32 = if against { 2.0 * PIXEL } else { PIXEL };
        let tint: Color = if against {
            place.edge.lerp(Color::WHITE, 0.3)
        } else {
            place.edge
        };
        let strip = |from: f32, to: f32, width: f32| -> (Vec2, Vec2) {
            let corner: Vec2 = edge.from + edge.along * from + edge.inward.min(Vec2::ZERO) * width;
            (corner, edge.along * (to - from) + edge.inward.abs() * width)
        };
        let near: f32 = 1.0 - gap / FENCE_REVEAL;
        if near <= 0.0 {
            continue;
        }
        let middle: f32 = (ship - edge.from).dot(edge.along);
        let offset: f32 = edge.from.dot(edge.along);
        let mut from: f32 = ((middle - FENCE_SPAN).max(0.0) / FENCE_STEP).floor() * FENCE_STEP;
        while from < (middle + FENCE_SPAN).min(edge.length) {
            let to: f32 = (from + FENCE_STEP).min(edge.length);
            let taper: f32 = 1.0 - ((from + to) / 2.0 - middle).abs() / FENCE_SPAN;
            let lit: bool = (offset + from - start).rem_euclid(FENCE_DASH) < FENCE_DASH / 2.0;
            let glow: f32 = ((near * taper).max(0.0) * 4.0).ceil() / 4.0 * if lit { 1.0 } else { 0.35 };
            let (corner, size): (Vec2, Vec2) = strip(from, to, width);
            canvas.rect(corner, size, tint.with_alpha(glow));
            from = to;
        }
    }
}

/// Shades what `view` shows of space beyond the map, so that it reads as out of
/// reach: the closer the `ship` is to where it ends, the darker.
fn draw_beyond(world: &World, canvas: &mut Canvas, ship: Vec2, view: Camera2d, visible: Vec2) {
    let gap: f32 = world
        .arena
        .rim
        .iter()
        .map(|edge: &Edge| edge.gap(ship))
        .fold(f32::MAX, f32::min);
    let near: f32 = (1.0 - gap / BEYOND_REVEAL).clamp(0.0, 1.0);
    if near <= 0.0 {
        return;
    }

    let shade: Color = Color::rgba(0.0, 0.0, 0.0, BEYOND_SHADE * near);
    for (corner, size) in &world.arena.beyond {
        let shown: Vec2 = (view.position - (*corner + *size / 2.0)).abs() - *size / 2.0;
        if shown.x < visible.x && shown.y < visible.y {
            canvas.rect(*corner, *size, shade);
        }
    }
    let reach: Vec2 = view.position.abs() + visible + ARENA_SIZE;
    canvas.rect(-reach, Vec2::new(reach.x, 2.0 * reach.y + ARENA_SIZE.y), shade);
    canvas.rect(
        Vec2::new(ARENA_SIZE.x, -reach.y),
        Vec2::new(reach.x, 2.0 * reach.y + ARENA_SIZE.y),
        shade,
    );
    canvas.rect(Vec2::new(0.0, -reach.y), Vec2::new(ARENA_SIZE.x, reach.y), shade);
    canvas.rect(Vec2::new(0.0, ARENA_SIZE.y), Vec2::new(ARENA_SIZE.x, reach.y), shade);
}

/// Draws what is about to happen: enemies coming through portals, asteroids
/// falling, and gazers and rammers taking aim.
fn draw_warnings(world: &World, canvas: &mut Canvas, (art, clocks): (&Art, &Clocks)) {
    for portal in &world.portals {
        let progress: f32 = 1.0 - portal.timer / SPAWN_WARNING;
        let color: Color = opaque(portal.kind.stats().color);
        let scale: f32 = if portal.kind.is_boss() { 2.0 } else { 1.0 } * (0.3 + 0.7 * progress);
        draw_glow(canvas, art, portal.pos, scale * 1.4, color.with_alpha(0.5 * progress));
        canvas.sized(art.portal(progress), portal.pos, PORTAL_SIZE * scale, color);
    }

    for asteroid in &world.asteroids {
        let left: f32 = (asteroid.timer / ASTEROID_WARNING).clamp(0.0, 1.0);
        let reach: f32 = BLAST_RADIUS * 0.8;
        canvas.ring(asteroid.pos, reach, Color::rgba(1.0, 0.3, 0.1, 0.6));
        canvas.ring(asteroid.pos, reach * left, Color::rgba(1.0, 0.6, 0.2, 0.9));
        draw_asteroid_trail(canvas, art, asteroid, clocks.at(asteroid.pos, world.time));
    }

    for hazard in &world.hazards {
        let left: f32 = (hazard.timer / hazard.lead).clamp(0.0, 1.0);
        let color: Color = match hazard.strike {
            Strike::Bolt => Color::rgb(0.5, 0.7, 1.0),
            Strike::Rift => Color::rgb(0.67, 0.35, 1.0),
            Strike::Exhaust => Color::rgb(1.0, 0.45, 0.12),
        };
        draw_glow(
            canvas,
            art,
            hazard.pos,
            hazard.radius / 50.0,
            color.with_alpha(0.35 * (1.0 - left)),
        );
        canvas.ring(hazard.pos, hazard.radius, color.with_alpha(0.55));
        canvas.ring(hazard.pos, hazard.radius * left, color.with_alpha(0.9));
    }

    for enemy in world.enemies.iter().filter(|e: &&Enemy| e.kind.is_boss()) {
        let Some(cast) = enemy.cast.filter(|c: &Cast| c.attack == Attack::Slam) else {
            continue;
        };
        let locked: bool = cast.charge() >= SLAM_LOCK;
        let blink: f32 = if locked {
            0.85
        } else {
            0.35 + 0.35 * (clocks.enemy(enemy, world.time) * 16.0).sin().abs()
        };
        let color: Color = if locked { opaque(RED) } else { Color::WHITE };
        let left: f32 = 1.0 - (cast.charge() / SLAM_LOCK).min(1.0);
        canvas.ring(enemy.mark, SLAM_RADIUS, color.with_alpha(blink));
        canvas.ring(enemy.mark, SLAM_RADIUS * (0.2 + 0.8 * left), color.with_alpha(0.9));
    }

    for enemy in &world.enemies {
        if let Mode::Windup(left) = enemy.mode {
            let reach: f32 = if enemy.kind == EnemyKind::Gazer { 900.0 } else { 320.0 };
            let end: Vec2 = if enemy.kind.is_boss() {
                enemy.pos + enemy.aim * reach
            } else {
                world.arena.raycast(enemy.pos, enemy.aim, reach)
            };
            let blink: f32 = if (left * 14.0).fract() < 0.5 { 0.25 } else { 0.6 };
            canvas.line(enemy.pos, end, PIXEL, opaque(HOSTILE_COLOR).with_alpha(blink));
        }
    }
}

/// Draws the fire trailing an asteroid: white-hot at the rock, then yellow, orange
/// and a dying red, licking from side to side as it thins out.
fn draw_asteroid_trail(canvas: &mut Canvas, art: &Art, asteroid: &Asteroid, time: f32) {
    const FLAMES: [Color; 4] = [
        Color::rgb(1.0, 0.85, 0.5),
        Color::rgb(1.0, 0.5, 0.08),
        Color::rgb(0.85, 0.16, 0.02),
        Color::rgb(0.3, 0.03, 0.02),
    ];
    const LENGTH: usize = 26;

    let rock: Vec2 = asteroid.in_flight();
    let side: Vec2 = Vec2::new(-Asteroid::TRAIL.y, Asteroid::TRAIL.x);
    draw_glow(canvas, art, rock, 1.1, FLAMES[1].with_alpha(0.5));

    for i in 0..LENGTH {
        let spent: f32 = i as f32 / LENGTH as f32;
        let color: Color = FLAMES[(spent * FLAMES.len() as f32) as usize];
        let lick: f32 = (time * 22.0 - i as f32 * 0.9).sin() * spent * 10.0;
        let flicker: f32 = 0.8 + 0.2 * (time * 40.0 + i as f32 * 2.3).sin();
        let center: Vec2 = rock + Asteroid::TRAIL * (6.0 + i as f32 * 6.0) + side * lick;
        canvas.square(
            center,
            42.0 * (1.0 - spent) * flicker,
            color.with_alpha(0.55 * (1.0 - spent * 0.6)),
        );

        if i % 4 == 2 {
            let stray: f32 = (i as f32 * 7.7).sin() * 18.0 * (1.2 - spent);
            canvas.square(center + side * stray, 2.0 * PIXEL * (1.0 - spent * 0.5), color);
        }
    }
}

/// Draws the glow around elites and bosses, breathing in and out and flickering,
/// but not around one up in the air or down in the void.
fn draw_auras(world: &World, canvas: &mut Canvas, art: &Art) {
    let shown = |e: &&Enemy| (e.elite || e.kind.is_boss()) && !e.airborne();
    for enemy in world.enemies.iter().filter(shown) {
        let scale: f32 = if enemy.kind.is_boss() { 2.0 } else { 1.0 };
        let color: Color = opaque(enemy.kind.stats().color).with_alpha(0.3);
        canvas.halo(&art.glow, enemy.pos, GLOW_SIZE * scale, color, (world.time, enemy.id as f32));
    }
}

/// Draws what ties a boss to the pylons or eggs that protect it, and the bubble
/// or the stars around it.
fn draw_wards(world: &World, canvas: &mut Canvas, boss: &Enemy) {
    let size: f32 = boss.kind.stats().size;
    let shielded: bool = boss.needs_pylons() && boss.wards > 0;

    for ward in world.enemies.iter().filter(|e: &&Enemy| e.kind.is_rooted()) {
        let color: Color = opaque(ward.kind.stats().color);
        let flow: f32 = (world.time * 1.5).fract();
        canvas.line(ward.pos, boss.pos, PIXEL, color.with_alpha(0.25));
        for i in 0..6 {
            let along: f32 = (i as f32 + flow) / 6.0;
            canvas.square(ward.pos.lerp(boss.pos, along), 2.0 * PIXEL, color.with_alpha(0.8));
        }
    }
    if shielded || boss.shifting > 0.0 {
        let color: Color = if shielded {
            opaque(EnemyKind::Pylon.stats().color)
        } else {
            Color::WHITE
        };
        let pulse: f32 = 0.5 + 0.2 * (world.time * 9.0).sin();
        for ring in 0..2 {
            let radius: f32 = size * (0.72 + 0.08 * ring as f32);
            canvas.ring(boss.pos, radius, color.with_alpha(pulse / (1.0 + ring as f32)));
        }
    }
    if boss.dizzy > 0.0 {
        for i in 0..5 {
            let dir: Vec2 = from_angle(world.time * 4.0 + TAU * i as f32 / 5.0);
            let spot: Vec2 = boss.pos + Vec2::new(dir.x * size * 0.6, dir.y * 12.0 - size * 0.65);
            canvas.square(spot, 3.0 * PIXEL, Color::rgb(1.0, 0.85, 0.2));
        }
    }
}

/// Draws a boss's armor, with its gap, and the beams it sweeps the map with.
fn draw_armor(canvas: &mut Canvas, boss: &Enemy, (paces, domes, time): (&Paces, &[(Vec2, f32)], f32)) {
    const PLATES: usize = 56;

    if boss.mirrored() {
        draw_mirror(canvas, boss, time);
    }
    if !boss.armored() {
        return;
    }

    let color: Color = opaque(boss.kind.stats().color);
    let radius: f32 = boss.kind.stats().size * 0.82;
    for i in 0..PLATES {
        let off: f32 = TAU * i as f32 / PLATES as f32 - PI;
        if off.abs() < ARMOR_GAP {
            continue;
        }
        let dir: Vec2 = from_angle(boss.turn + off);
        let glint: f32 = 0.6 + 0.4 * (time * 5.0 + i as f32 * 0.5).sin();
        canvas.square(boss.pos + dir * radius, 4.0 * PIXEL, color.with_alpha(0.75));
        canvas.square(
            boss.pos + dir * (radius + 6.0),
            2.0 * PIXEL,
            Color::WHITE.with_alpha(0.5 * glint),
        );
    }
    for side in [-ARMOR_GAP, ARMOR_GAP] {
        let dir: Vec2 = from_angle(boss.turn + side);
        canvas.square(boss.pos + dir * radius, 6.0 * PIXEL, Color::WHITE);
    }

    for (beam, path) in boss.beams().iter().zip(boss.beam_paths(paces, domes, radius)) {
        let dir: Vec2 = from_angle(boss.turn + beam);
        let (from, to): (Vec2, Vec2) = (boss.pos + dir * radius, boss.pos + dir * BEAM_LENGTH);
        if boss.beam_rest <= 0.0 {
            let throb: f32 = 1.0 + 0.2 * (time * 30.0).sin();
            dial::draw_beam(canvas, &path, (BEAM_WIDTH * throb, opaque(HOSTILE_COLOR)));
        } else if boss.beam_rest < BEAM_WARNING && (time * 12.0).fract() < 0.5 {
            canvas.line(from, to, PIXEL, opaque(HOSTILE_COLOR).with_alpha(0.7));
        }
    }
}

fn draw_pickup(world: &World, canvas: &mut Canvas, art: &Art, pickup: &Pickup) {
    let expiring: bool = pickup.life < 3.0 && (pickup.life * 8.0).fract() < 0.4;
    if expiring {
        return;
    }

    let phase: f32 = world.time * 4.0 + pickup.pos.x;
    let bob: Vec2 = Vec2::Y * (phase.sin() * 2.0 * PIXEL);
    let color: Color = opaque(pickup.color());

    canvas.blend(Blend::Additive);
    canvas.halo(
        &art.glow,
        pickup.pos + bob,
        GLOW_SIZE,
        color.with_alpha(0.32),
        (world.time, pickup.pos.x),
    );
    for i in 0..2 {
        let spot: Vec2 = from_angle(phase * 0.6 + PI * i as f32) * 39.0;
        canvas.square(pickup.pos + bob + spot, PIXEL, color);
    }
    canvas.blend(Blend::Alpha);
    canvas.image(art.pickup(pickup.kind), pickup.pos + bob, 1.0, Color::WHITE);
    if let Some(quirk) = pickup.quirk {
        draw_badge(canvas, art, quirk.perk, pickup.pos + bob + BADGE_CORNER);
        for (line, (label, color)) in quirk.labels().iter().zip([GREEN, RED]).enumerate() {
            let y: f32 = pickup.pos.y + 42.0 + line as f32 * 15.0;
            canvas.text_centered(label, pickup.pos.x, y, Style::Fine, opaque(color));
        }
    }
}

fn draw_enemy(world: &World, canvas: &mut Canvas, art: &Art, (enemy, clocks): (&Enemy, &Clocks)) {
    let time: f32 = clocks.enemy(enemy, world.time);
    let stats: EnemyStats = enemy.kind.stats();
    let fuse_blink: bool = enemy
        .fuse
        .is_some_and(|fuse: f32| fuse < 1.5 && (fuse * 12.0).fract() < 0.5);
    let leaping: bool = enemy.cast.is_some_and(|c: Cast| c.attack == Attack::Slam);
    let warning: Option<f32> = enemy
        .cast
        .filter(|c: &Cast| !c.active && !leaping)
        .map(|c: Cast| c.left);
    let shiver: Vec2 = match (enemy.mode, warning) {
        (Mode::Windup(left), _) | (_, Some(left)) => Vec2::X * ((left * 60.0).sin() * PIXEL),
        _ => Vec2::ZERO,
    };

    let shift_blink: bool = enemy.shifting > 0.0 && (enemy.shifting * 10.0).fract() < 0.5;
    let sprite: &Sprite = if enemy.flash > 0.0 || fuse_blink || shift_blink {
        art.enemy_hit(enemy.kind)
    } else {
        let stepping: bool = ((time / STEP_TIME) as u32 + enemy.id).is_multiple_of(2);
        art.enemy(enemy.kind, stepping)
    };
    let tint: Color = if enemy.lag > 0.0 {
        Color::rgb(0.72, 0.68, 1.0)
    } else if enemy.stun > 0.0 || enemy.chill > 0.0 {
        Color::rgb(0.4, 0.75, 1.0)
    } else if enemy.burn > 0.0 {
        Color::rgb(1.0, 0.6, 0.35)
    } else if enemy.venom > 0.0 {
        Color::rgb(0.6, 1.0, 0.4)
    } else {
        Color::WHITE
    };
    if enemy.kind == EnemyKind::Leviathan {
        draw_body(canvas, art, enemy, time);
        draw_serpent(canvas, art, enemy, time);
        return;
    }
    let fading: bool = enemy.flickering() && (time * 14.0).fract() < 0.5;
    let tint: Color = if enemy.phased() {
        tint.with_alpha(0.25 + 0.1 * (time * 3.0).sin())
    } else if fading {
        tint.with_alpha(0.55)
    } else {
        tint
    };
    if enemy.lag > 0.0 {
        for k in [3.0, 2.0, 1.0] {
            let apart: Vec2 = enemy.vel * (0.07 * k) + Vec2::X * ((time * 9.0 + k).sin() * PIXEL);
            let ghost: Color = Color::rgb(0.45, 0.35, 1.0).with_alpha(0.34 - 0.08 * k);
            canvas.image(sprite, enemy.pos - apart, 1.0, ghost);
        }
    }
    match enemy.cast.filter(|_: &Cast| leaping) {
        Some(cast) => draw_leap(canvas, enemy, (sprite, tint), cast.height()),
        None if enemy.bounce > 0.0 => draw_leap(canvas, enemy, (sprite, tint), enemy.bounce_height()),
        None => canvas.image(sprite, enemy.pos + shiver, 1.0, tint),
    }

    if enemy.health < enemy.max_health && !enemy.kind.is_boss() {
        let pos: Vec2 = snapped(enemy.pos - Vec2::new(stats.size / 2.0, stats.size / 2.0 + 15.0));
        let size: Vec2 = Vec2::new(stats.size, 2.0 * PIXEL);
        canvas.bar(pos, size, enemy.health / enemy.max_health, opaque(stats.color));
    }
}

/// Draws what an enemy suffers from over its head, flickering as it wears off.
fn draw_ailments(canvas: &mut Canvas, art: &Art, (enemy, edible): (&Enemy, bool)) {
    const APART: f32 = 7.0 * PIXEL;
    const WEARING_OFF: f32 = 0.3;

    let count: f32 = enemy.ailments().count() as f32 + if edible { 1.0 } else { 0.0 };
    let top: Vec2 = enemy.pos - Vec2::Y * (enemy.kind.stats().size / 2.0 + 30.0);
    let aside = |i: usize| -> Vec2 { top + Vec2::X * ((i as f32 - (count - 1.0) / 2.0) * APART) };
    for (i, (ailment, left)) in enemy.ailments().enumerate() {
        if left > WEARING_OFF || (left * 20.0).fract() < 0.6 {
            canvas.image(art.ailment(ailment), aside(i), 1.0, Color::WHITE);
        }
    }
    if edible {
        draw_bite_mark(canvas, aside(count as usize - 1));
    }
}

/// The marks of the bite icon, row by row, `#` the teeth and `o` the gum, seven
/// across like the icons of the other ailments.
const BITE_MARK: [&str; 7] = [
    ".#.#.#.", "#######", "ooooooo", ".......", "ooooooo", "#######", ".#.#.#.",
];

/// Draws the bite icon over a foe a lamprey can swallow whole.
fn draw_bite_mark(canvas: &mut Canvas, at: Vec2) {
    let corner: Vec2 = snapped(at) - Vec2::splat(3.0 * PIXEL);
    canvas.square(snapped(at), 8.0 * PIXEL, Color::rgba(0.1, 0.0, 0.05, 0.75));
    for (row, line) in BITE_MARK.iter().enumerate() {
        for (col, mark) in line.chars().enumerate() {
            let tone: Color = match mark {
                '#' => Color::WHITE,
                'o' => Color::rgb(1.0, 0.43, 0.63),
                _ => continue,
            };
            canvas.square(corner + Vec2::new(col as f32, row as f32) * PIXEL, PIXEL, tone);
        }
    }
}

/// Draws the tongues of lampreys out: a chain from the mouth that stretches and
/// thins, thickest near its tip, swaying as it whips, quivering while stuck in a
/// foe, and going limp as it comes back with nothing; a hook's tip is barbed.
fn draw_tongues(world: &World, canvas: &mut Canvas, art: &Art) {
    const LINKS: usize = 12;
    let flesh: Color = Color::rgb(1.0, 0.43, 0.63);
    let dark: Color = flesh.lerp(Color::BLACK, 0.45);
    for lash in world.lashes.iter().filter(|l: &&Lash| l.tip > 2.0) {
        let mouth: Vec2 = world.mouth(lash.owner);
        let dir: Vec2 = from_angle(lash.angle);
        let side: Vec2 = Vec2::new(-dir.y, dir.x);
        let (sway, beat): (f32, f32) = match lash.phase {
            Reach::Out => (3.0, 30.0),
            Reach::Stuck(_) => (2.5, 95.0),
            Reach::Reel(_) => (1.5, 50.0),
            Reach::Back(spent) => (
                9.0 * (1.0 - spent / 0.18).max(0.0) * if lash.held.is_none() { 1.0 } else { 0.3 },
                22.0,
            ),
        };
        let at = |s: f32| -> Vec2 {
            mouth
                + dir * (lash.tip * s)
                + side * (sway * (std::f32::consts::PI * s).sin() * (lash.age * beat + s * 6.0).sin())
        };
        let mut last: Vec2 = mouth;
        for k in 1..=LINKS {
            let s: f32 = k as f32 / LINKS as f32;
            let next: Vec2 = at(s);
            let wide: f32 = (1.5 + 2.5 * s) * PIXEL;
            canvas.line(last, next, wide + PIXEL, dark);
            canvas.line(last, next, wide, flesh);
            last = next;
        }
        canvas.disc(last, 3.5 * PIXEL, dark);
        canvas.disc(last, 2.5 * PIXEL, flesh);
        if lash.hook.is_some() {
            for out in [side, -side] {
                canvas.line(last, last - dir * 9.0 + out * 7.0, 2.0 * PIXEL, Color::WHITE);
            }
            draw_glow(canvas, art, last, 0.4, flesh.with_alpha(0.5));
        }
    }
    for pilot in 0..world.players.len() {
        let Some(leech) = world.players[pilot].leech else {
            continue;
        };
        let Some(boss) = world.enemies.iter().find(|e: &&Enemy| e.id == leech.boss) else {
            continue;
        };
        let mouth: Vec2 = world.mouth(pilot);
        let gap: Vec2 = boss.pos - mouth;
        let bite: Vec2 = mouth + gap.normalise() * (gap.length() - boss.kind.stats().size * 0.3).max(0.0);
        let throb: f32 = 1.0 + 0.3 * (world.time * 14.0).sin();
        canvas.line(mouth, bite, 5.0 * PIXEL * throb, dark);
        canvas.line(mouth, bite, 3.5 * PIXEL * throb, flesh);
        canvas.disc(bite, 4.0 * PIXEL, dark);
        for k in 0..3 {
            let along: f32 = (world.time * 2.5 + k as f32 / 3.0).fract();
            let drop: Vec2 = bite.lerp(mouth, along);
            canvas.square(drop, 2.0 * PIXEL, Color::rgb(0.75, 0.05, 0.2));
        }
    }
}

/// Draws the maws of lampreys: while one is held open, rings closing in on it
/// and arms of a pink whirl sucking everything into its mouth; the mouth itself,
/// a round lamprey's mouth ringed with teeth turning, gaping as the maw opens or
/// a hooked foe is reeled in and snapping shut on what it swallows; those foes
/// going down it, and the lump of them going down the ship.
fn draw_maws(world: &World, canvas: &mut Canvas, art: &Art) {
    const MOTES: usize = 40;
    const ARMS: usize = 3;
    const ARM_DOTS: usize = 14;
    let flesh: Color = Color::rgb(1.0, 0.43, 0.63);
    world.fx.draw_swallowed(canvas, art);
    for pilot in (0..world.players.len()).filter(|&p: &usize| world.players[p].alive()) {
        let player: &Player = &world.players[pilot];
        let mouth: Vec2 = world.mouth(pilot);
        let facing: Vec2 = from_angle(player.facing);
        if player.gulp > 0.0 {
            let lump: Vec2 = mouth - facing * ((1.0 - player.gulp) * 22.0);
            canvas.disc(lump, 3.0 * PIXEL * player.gulp + PIXEL, flesh.lerp(Color::BLACK, 0.3));
        }
        let opening: f32 = player.maw;
        if opening > 0.0 {
            let reach: f32 = world.maw_reach(pilot);
            canvas.blend(Blend::Additive);
            for k in 0..3 {
                let fall: f32 = (world.time * 1.1 + k as f32 / 3.0).fract();
                let radius: f32 = 10.0 + reach * (1.0 - fall).powf(1.3);
                canvas.ring(player.pos, radius, flesh.with_alpha(0.3 * fall * opening));
            }
            for arm in 0..ARMS {
                for j in 0..ARM_DOTS {
                    let inward: f32 = j as f32 / ARM_DOTS as f32;
                    let far: f32 = 8.0 + reach * (1.0 - inward).powf(1.2);
                    let turn: f32 = world.time * 3.2 + arm as f32 * TAU / ARMS as f32 + inward * 4.5;
                    let tone: Color = flesh.lerp(Color::WHITE, inward * 0.5);
                    canvas.square(
                        player.pos + from_angle(turn) * far,
                        PIXEL * (1.0 + 2.0 * inward),
                        tone.with_alpha((0.25 + 0.6 * inward) * opening),
                    );
                }
            }
            for i in 0..MOTES {
                let fall: f32 = (world.time * 1.4 + i as f32 * 0.137).fract();
                let far: f32 = 14.0 + reach * (1.0 - fall).powf(1.5);
                let turn: f32 = i as f32 * 2.399 + fall * 3.0 + world.time * 1.5;
                let from: Vec2 = player.pos + from_angle(turn) * far;
                let to: Vec2 = player.pos + from_angle(turn + 0.25) * (far * 0.82);
                canvas.line(from, to, PIXEL * (1.0 + fall), flesh.with_alpha(0.7 * fall * opening));
            }
            canvas.blend(Blend::Alpha);
        }
        let (gape, clash): (f32, f32) = jaw(world, pilot);
        if gape > 0.02 || clash > 0.0 {
            draw_mouth(canvas, mouth, player.facing, (gape, clash, world.time));
        }
    }
}

/// How wide the mouth of the lamprey `pilot` gapes, from 0 to 1, as its maw is
/// open or a foe is reeled in on its hook, snapping shut as it swallows; and how
/// brightly its teeth flash as they clash.
fn jaw(world: &World, pilot: usize) -> (f32, f32) {
    let player: &Player = &world.players[pilot];
    let reeling: f32 = world
        .lashes
        .iter()
        .filter(|l: &&Lash| l.owner == pilot && l.held.is_some())
        .map(|l: &Lash| match l.phase {
            Reach::Stuck(_) => 0.35,
            Reach::Reel(spent) => 0.35 + 0.65 * (spent / HOOK_REEL).min(1.0),
            _ => 0.0,
        })
        .fold(0.0, f32::max);
    let latched: f32 = if player.leech.is_some() { 0.7 } else { 0.0 };
    let open: f32 = player.maw.max(reeling).max(latched);
    if player.gulp <= 0.6 {
        return (open, 0.0);
    }
    let bitten: f32 = (1.0 - player.gulp) / 0.4;
    let gape: f32 = open.max(1.0 - bitten) * (1.0 - 0.9 * (PI * bitten).sin());
    let clash: f32 = if (0.35..0.75).contains(&bitten) {
        1.0 - (bitten - 0.35) / 0.4
    } else {
        0.0
    };
    (gape, clash)
}

/// Draws a lamprey's mouth at `mouth`, turned along `facing`, gaping that much:
/// a fleshy lip round a dark throat, ringed by two rows of teeth turning against
/// each other, flashing white as they clash.
fn draw_mouth(canvas: &mut Canvas, mouth: Vec2, facing: f32, (gape, clash, time): (f32, f32, f32)) {
    let flesh: Color = Color::rgb(1.0, 0.43, 0.63);
    let gap: f32 = 12.0 * gape;
    canvas.disc(mouth, gap + 2.0 * PIXEL, flesh.lerp(Color::BLACK, 0.35));
    canvas.disc(mouth, gap + PIXEL, flesh);
    canvas.disc(mouth, gap, Color::rgba(0.15, 0.0, 0.05, 0.97));
    for (ring, count, spin) in [(0.9, 12, 0.6), (0.55, 8, -1.1)] {
        for k in 0..count {
            let angle: f32 = facing + TAU * k as f32 / count as f32 + time * spin;
            let out: Vec2 = from_angle(angle);
            canvas.square(mouth + out * (gap * ring), PIXEL * 1.5, Color::WHITE);
            canvas.square(mouth + out * (gap * ring - PIXEL * 1.5), PIXEL, Color::rgb(1.0, 0.85, 0.9));
        }
    }
    if clash > 0.0 {
        canvas.blend(Blend::Additive);
        canvas.ring(mouth, 6.0 + 10.0 * (1.0 - clash), Color::WHITE.with_alpha(clash));
        canvas.disc(mouth, 4.0 * PIXEL * clash, Color::WHITE.with_alpha(0.8 * clash));
        canvas.blend(Blend::Alpha);
    }
}

fn draw_player(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    let player: &Player = &world.players[pilot];
    if player.absent {
        return;
    }
    if !player.alive() {
        if world.players.len() > 1 {
            draw_wreck(world, canvas, art, pilot);
        }
        return;
    }

    let blinking: bool = player.invulnerable > 0.0 && !world.demo && (world.time * 20.0).sin() > 0.0;
    let cloaked: bool = player.unseen.1 > 0.0;
    let alpha: f32 = match blinking {
        _ if cloaked => 0.45 + 0.1 * (world.time * 12.0).sin(),
        true => 0.35,
        false => 1.0,
    };
    let ship: Ship = world.players[pilot].loadout.ship;
    let color: Color = opaque(world.ship_color(pilot));
    canvas.image(art.ship(ship, player.facing), player.pos, 1.0, Color::WHITE.with_alpha(alpha));

    if ship == Ship::Bulwark && player.boosting {
        let pulse: f32 = 0.75 + 0.2 * (world.time * 18.0).sin();
        canvas.image(&art.shield, player.pos, 1.0, color.with_alpha(pulse));
        if player.loadout.holds(Relic::Bastion) {
            canvas.ring(player.pos, GUARD_RADIUS * BASTION_REACH, color.with_alpha(0.6 * pulse));
        }
    }
    if player.aegis {
        canvas.ring(player.pos, 39.0, color.with_alpha(0.7));
    }
    if let Some(rock) = world.satellite(pilot) {
        canvas.image(art.asteroid(world.time), rock, 1.0, Color::WHITE);
    }
    if player.energy < 1.0 {
        let pos: Vec2 = snapped(player.pos + Vec2::new(-PLAYER_SIZE, PLAYER_SIZE + 12.0));
        canvas.bar(pos, Vec2::new(2.0 * PLAYER_SIZE, PIXEL), player.energy, color);
    }
}

/// Draws a ship waiting for an ally to bring it back, and how far along that is.
fn draw_wreck(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    let player: &Player = &world.players[pilot];
    let color: Color = opaque(world.ship_color(pilot));
    let flicker: f32 = if (world.time * 3.0).fract() < 0.5 { 0.45 } else { 0.3 };
    canvas.image(
        art.ship(player.loadout.ship, player.facing),
        player.pos,
        1.0,
        Color::BLACK.lerp(color, flicker),
    );
    canvas.ring(player.pos, REVIVE_RADIUS, color.with_alpha(0.25));
    let revival: f32 = world.revival(pilot);
    if revival > 0.0 {
        canvas.ring(player.pos, REVIVE_RADIUS * revival, color.with_alpha(0.8));
    }
}

/// Draws the glow of a charged shot in store: steady while it builds up,
/// pulsing with sparks around it once full.
fn draw_charge(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    let player: &Player = &world.players[pilot];
    if player.charge <= 0.0 || !world.players[pilot].alive() {
        return;
    }

    let full: bool = player.charge >= 1.0;
    let pulse: f32 = if full {
        0.5 + 0.5 * (world.time * 9.0).sin()
    } else {
        0.0
    };
    let color: Color = opaque(player.weapon().color());
    let nose: Vec2 = world.muzzle(pilot);

    let halo: f32 = 0.08 + 0.1 * player.charge + 0.14 * pulse;
    draw_glow(
        canvas,
        art,
        player.pos,
        0.6 + player.charge * 0.6 + pulse * 0.2,
        color.with_alpha(halo),
    );
    draw_glow(
        canvas,
        art,
        nose,
        0.2 + player.charge * 0.3 + pulse * 0.1,
        color.with_alpha(0.6),
    );
    canvas.square(nose, 3.0 + player.charge * 6.0 + pulse * 6.0, Color::rgba(1.0, 1.0, 1.0, 0.8));

    if full {
        for i in 0..3 {
            let angle: f32 = world.time * 6.0 + TAU * i as f32 / 3.0;
            canvas.square(player.pos + from_angle(angle) * 36.0, 2.0 * PIXEL, color);
        }
    }
}

/// Draws the flash of a shot just fired.
fn draw_muzzle(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    let player: &Player = &world.players[pilot];
    let cooldown: f32 = world.cooldown(pilot);
    if player.shoot_cooldown < cooldown - FLASH_TIME || !world.players[pilot].alive() {
        return;
    }

    let color: Color = opaque(player.weapon().color());
    let muzzle: Vec2 = world.muzzle(pilot);
    let dir: Vec2 = from_angle(player.facing);
    let side: Vec2 = Vec2::new(-dir.y, dir.x);
    draw_glow(canvas, art, muzzle, 0.5, color);
    canvas.line(muzzle - side * 12.0, muzzle + side * 12.0, PIXEL, color);
    canvas.line(muzzle, muzzle + dir * 21.0, 2.0 * PIXEL, color);
}

fn heading(bullet: &Bullet) -> f32 {
    bullet.vel.y.atan2(bullet.vel.x)
}

/// Whether it is the hourglass a debt of time is thrown in.
fn is_debt(bullet: &Bullet) -> bool {
    bullet.friendly && bullet.charged && bullet.weapon == WeaponType::Echo
}

fn is_missile(bullet: &Bullet) -> bool {
    bullet.friendly && bullet.weapon == WeaponType::Missiles
}

/// Draws where an enemy shot held back by a field was a moment ago, a dim smear
/// behind it that never looks like another shot.
fn draw_lag(canvas: &mut Canvas, art: &Art, bullet: &Bullet) {
    let smear: Color = opaque(bullet.color()).lerp(Color::rgb(0.4, 0.2, 1.0), 0.75);
    let back: Vec2 = bullet.vel.normalise();
    for k in 1..4 {
        let pos: Vec2 = bullet.pos - back * (k as f32 * 8.0);
        let scale: f32 = bullet.size / ENEMY_BULLET_SIZE * (0.42 - 0.07 * k as f32);
        draw_glow(canvas, art, pos, scale, smear.with_alpha(0.5 - 0.12 * k as f32));
    }
}

/// Draws the light a bullet gives off, which for most is all there is to it.
fn draw_bullet(canvas: &mut Canvas, art: &Art, bullet: &Bullet, time: f32) {
    let color: Color = opaque(bullet.color());
    let speed: f32 = bullet.vel.length();
    let dir: Vec2 = bullet.vel.normalise();
    let time: f32 = if bullet.friendly {
        time
    } else {
        bullet.max_life - bullet.life
    };
    let pulse: f32 = (time * 14.0 + bullet.pos.x * 0.05).sin();

    if !bullet.friendly {
        if speed > TRACER_SPEED {
            canvas.bolt(bullet.pos, dir, 66.0, 2.0 * PIXEL, color);
        } else {
            let scale: f32 = bullet.size / ENEMY_BULLET_SIZE;
            draw_orb(canvas, art, bullet.pos, scale * (0.9 + 0.15 * pulse), color);
        }
        return;
    }

    match bullet.weapon {
        _ if bullet.well => {
            draw_glow(canvas, art, bullet.pos, 2.0, color.with_alpha(0.3));
            canvas.sized(art.portal(time * 2.0), bullet.pos, PORTAL_SIZE, color);
        }
        WeaponType::Flare if bullet.charged => draw_fireball(canvas, art, bullet, time),
        WeaponType::Flare => {
            let spent: f32 = 1.0 - bullet.life / bullet.max_life;
            canvas.sized(
                art.fire(spent, bullet.chills),
                bullet.pos,
                FIRE_SIZE * bullet.size / 18.0 * (1.0 + 0.1 * pulse),
                Color::WHITE,
            );
        }
        WeaponType::Missiles => {
            let flame: f32 = 15.0 + 6.0 * pulse;
            let nozzle: Vec2 = bullet.pos - dir * 15.0;
            canvas.bolt(nozzle - dir * flame, -dir, flame, 2.0 * PIXEL, Color::rgb(1.0, 0.4, 0.08));
            draw_glow(canvas, art, nozzle, 0.4, color.with_alpha(0.5));
        }
        WeaponType::Railgun => {
            let length: f32 = if bullet.charged { 210.0 } else { 105.0 };
            let thickness: f32 = if bullet.charged { bullet.size } else { 3.0 * PIXEL };
            canvas.bolt(bullet.pos, dir, length, thickness, color);
            draw_glow(canvas, art, bullet.pos, 0.2 + thickness / 60.0, color.with_alpha(0.4));
        }
        WeaponType::Hammer if bullet.charged => draw_shockwave(canvas, art, bullet),
        WeaponType::Needle if bullet.charged => draw_blade(canvas, art, bullet, time),
        _ if is_debt(bullet) => {
            draw_glow(canvas, art, bullet.pos, 0.9, color.with_alpha(0.4));
            for k in 1..6 {
                let back: Vec2 = bullet.pos - dir * (k as f32 * 13.0);
                let swing: f32 = (time * 18.0 - k as f32).sin() * 5.0;
                let grain: Vec2 = back + Vec2::new(-dir.y, dir.x) * swing;
                canvas.square(grain, PIXEL * 1.6, opaque(GOLD).with_alpha(1.0 - k as f32 / 6.0));
            }
        }
        WeaponType::Disc if bullet.charged => {
            let side: Vec2 = Vec2::new(-dir.y, dir.x) * (bullet.size * 0.62);
            let thick: Vec2 = dir * (bullet.size * 0.22);
            draw_glow(canvas, art, bullet.pos, 0.9, color.with_alpha(0.4));
            canvas.line(
                bullet.pos - side,
                bullet.pos + side,
                bullet.size * 0.44,
                color.lerp(Color::BLACK, 0.4),
            );
            canvas.line(bullet.pos - side + thick, bullet.pos + side + thick, 2.0 * PIXEL, Color::WHITE);
            canvas.line(bullet.pos - side - thick, bullet.pos + side - thick, PIXEL, color);
            canvas.square(bullet.pos + thick * 0.2, 2.0 * PIXEL, Color::WHITE);
        }
        WeaponType::Tongue if bullet.charged => {
            let side: Vec2 = Vec2::new(-dir.y, dir.x);
            let long: f32 = bullet.size * 3.4;
            draw_glow(canvas, art, bullet.pos, 1.1, color.with_alpha(0.45));
            canvas.bolt(bullet.pos + dir * 12.0, dir, long, bullet.size * 0.3, color);
            for out in [side, -side] {
                let tip: Vec2 = bullet.pos + dir * 18.0;
                canvas.line(
                    tip,
                    tip - dir * (bullet.size * 0.9) + out * (bullet.size * 0.7),
                    3.0 * PIXEL,
                    Color::WHITE,
                );
            }
        }
        _ if bullet.charged => draw_comet(canvas, art, bullet, time),
        WeaponType::Hammer => {
            let side: Vec2 = Vec2::new(-dir.y, dir.x) * (bullet.size * 0.6);
            draw_glow(canvas, art, bullet.pos, 0.6, color.with_alpha(0.4));
            canvas.bolt(bullet.pos, dir, bullet.size * 2.6, bullet.size * 0.9, color);
            canvas.line(bullet.pos - side, bullet.pos + side, 3.0 * PIXEL, Color::WHITE);
        }
        WeaponType::Needle => canvas.bolt(bullet.pos, dir, 30.0, PIXEL * 1.5, color),
        WeaponType::Disc => draw_disc(canvas, art, bullet, (color, time)),
        WeaponType::Rivet => {
            let side: Vec2 = Vec2::new(-dir.y, dir.x) * (1.5 * PIXEL);
            canvas.line(bullet.pos - dir * 9.0, bullet.pos, 2.0 * PIXEL, color.lerp(Color::BLACK, 0.3));
            canvas.line(bullet.pos - side, bullet.pos + side, 2.0 * PIXEL, Color::WHITE);
            if bullet.back {
                draw_glow(canvas, art, bullet.pos, 0.4, color.with_alpha(0.5));
            }
        }
        WeaponType::Tongue => {
            let side: Vec2 = Vec2::new(-dir.y, dir.x);
            draw_glow(canvas, art, bullet.pos, 0.5, color.with_alpha(0.4));
            canvas.bolt(bullet.pos, dir, 48.0, 2.0 * PIXEL, color);
            for (back, reach) in [(0.0, 9.0), (33.0, 7.0)] {
                for out in [side, -side] {
                    let root: Vec2 = bullet.pos - dir * back;
                    canvas.line(root, root - dir * 9.0 + out * reach, PIXEL, color);
                }
            }
        }
        WeaponType::Echo => {
            draw_glow(canvas, art, bullet.pos, 0.3, color.with_alpha(0.3));
            for (back, bow, alpha) in [(0.0, 12.0, 1.0), (12.0, 8.0, 0.4)] {
                for k in -3..=3 {
                    let turn: f32 = k as f32 * 0.36;
                    let spot: Vec2 = bullet.pos - dir * (back + bow) + from_angle(heading(bullet) + turn) * bow;
                    let tone: Color = if back > 0.0 {
                        color
                    } else {
                        color.lerp(Color::WHITE, 0.6)
                    };
                    canvas.square(spot, PIXEL, tone.with_alpha(alpha * (1.0 - turn.abs() * 0.5)));
                }
            }
        }
        WeaponType::Plasma => {
            draw_glow(canvas, art, bullet.pos, 0.6, color.with_alpha(0.4));
            draw_orb(canvas, art, bullet.pos, 1.1 + 0.15 * pulse, color);
            for i in 0..2 {
                let spot: Vec2 = from_angle(time * 14.0 + PI * i as f32) * 15.0;
                canvas.square(bullet.pos + spot, PIXEL, Color::WHITE);
            }
        }
        WeaponType::Scatter if bullet.size > SLUG_SIZE => {
            draw_glow(canvas, art, bullet.pos, 0.6, color.with_alpha(0.4));
            canvas.image(art.slug(heading(bullet)), bullet.pos, 1.0, Color::WHITE);
            canvas.line(bullet.pos, bullet.pos - dir * 54.0, 2.0 * PIXEL, color.with_alpha(0.5));
        }
        WeaponType::Pulse if bullet.size >= TWIN_SIZE => {
            let side: Vec2 = Vec2::new(-dir.y, dir.x) * 7.5;
            canvas.bolt(bullet.pos + side, dir, 42.0, 2.0 * PIXEL, color);
            canvas.bolt(bullet.pos - side, dir, 42.0, 2.0 * PIXEL, color);
        }
        _ => canvas.bolt(bullet.pos, dir, 27.0, 2.0 * PIXEL, color),
    }
}

/// Draws a glow, `scale` times as big as usual.
/// Draws the mark of the quarry of a hunt, so that it reads as a prize: a gold
/// diamond bobbing over its head, outlined dark and catching the light, over a
/// golden glow that swells and ripples.
fn draw_bounty(canvas: &mut Canvas, art: &Art, quarry: &Enemy, time: f32) {
    let gold: Color = opaque(GOLD);
    canvas.blend(Blend::Additive);
    canvas.halo(&art.glow, quarry.pos, GLOW_SIZE * 1.1, gold.with_alpha(0.3), (time, 0.0));
    canvas.blend(Blend::Alpha);
    let top: Vec2 = quarry.pos - Vec2::Y * (quarry.kind.stats().size * 0.75 + 6.0 * PIXEL + PIXEL * (time * 3.0).sin());
    canvas.diamond(top, 4.0 * PIXEL, Color::rgb(0.16, 0.1, 0.02));
    canvas.diamond(top, 3.0 * PIXEL, gold);
    canvas.square(top - Vec2::new(PIXEL, PIXEL), PIXEL, gold.lerp(Color::WHITE, 0.7));
}

/// Draws the mirrors sentinels hold up: a disc of glass turned the way its ship
/// aims, a glint running across its face and its rim bright on the side it sends
/// things back from, flickering as it is lowered;
/// and the beams they send back, burning out the way they go.
fn draw_mirrors(world: &World, canvas: &mut Canvas, art: &Art) {
    canvas.blend(Blend::Additive);
    for (from, to, pilot) in world.reflections() {
        let color: Color = opaque(world.ship_color(pilot));
        let flicker: f32 = 0.85 + 0.15 * (world.time * 40.0 + from.x).sin();
        canvas.line(from, to, MIRROR_RAY_WIDTH * flicker, color.with_alpha(0.45));
        canvas.line(from, to, MIRROR_RAY_WIDTH * 0.35, Color::WHITE.with_alpha(0.9));
        draw_glow(canvas, art, from, 0.5, color.with_alpha(0.8));
        draw_glow(canvas, art, to, 0.35, color.with_alpha(0.6));
    }
    canvas.blend(Blend::Alpha);
    for pilot in 0..world.players.len() {
        let Some((center, radius)) = world.mirror(pilot) else {
            continue;
        };
        let player: &Player = &world.players[pilot];
        let color: Color = opaque(world.ship_color(pilot));
        let fading: bool = player.mirror < 0.25 && (world.time * 20.0).fract() < 0.5;
        let strength: f32 = if fading { 0.4 } else { 1.0 };
        let facing: f32 = player.facing;
        canvas.disc(center, radius, color.lerp(Color::BLACK, 0.55).with_alpha(0.55 * strength));
        canvas.blend(Blend::Additive);
        draw_glow(canvas, art, center, radius / 40.0, color.with_alpha(0.35 * strength));
        canvas.ring(center, radius, color.with_alpha(0.9 * strength));
        canvas.ring(center, radius * 0.72, color.with_alpha(0.35 * strength));
        for k in 0..9 {
            let angle: f32 = facing - 0.9 + 1.8 * k as f32 / 8.0;
            canvas.square(
                center + from_angle(angle) * radius,
                2.0 * PIXEL,
                Color::WHITE.with_alpha(strength),
            );
        }
        let sweep: f32 = (world.time * 1.6).fract() * 2.0 - 1.0;
        let across: Vec2 = from_angle(facing + 0.8);
        let along: Vec2 = from_angle(facing + 0.8 + PI / 2.0);
        let middle: Vec2 = center + along * (sweep * radius * 0.7);
        let half: f32 = radius * (1.0 - sweep * sweep).max(0.0).sqrt() * 0.7;
        canvas.line(
            middle - across * half,
            middle + across * half,
            2.0 * PIXEL,
            Color::WHITE.with_alpha(0.6 * strength),
        );
        canvas.blend(Blend::Alpha);
    }
}

fn draw_glow(canvas: &mut Canvas, art: &Art, pos: Vec2, scale: f32, color: Color) {
    canvas.sized(&art.glow, pos, GLOW_SIZE * scale, color);
}

/// Draws a ball of energy.
fn draw_orb(canvas: &mut Canvas, art: &Art, pos: Vec2, scale: f32, color: Color) {
    canvas.sized(&art.orb, pos, ORB_SIZE * scale, color);
    canvas.sized(&art.orb, pos, ORB_SIZE * scale * 0.5, Color::rgba(1.0, 1.0, 1.0, 0.9));
}

/// Draws the rivets driven into enemies, walls and the ground, studs glinting now
/// and then, glowing if hot, blinking as they are about to give way, and the
/// wires sparking between those of ships that wire them.
fn draw_rivets(world: &World, canvas: &mut Canvas, art: &Art) {
    let time: f32 = world.time;
    canvas.blend(Blend::Additive);
    for (from, to, owner) in world.wires() {
        let color: Color = opaque(world.ship_color(owner)).lerp(Color::WHITE, 0.4);
        let (along, side): (Vec2, Vec2) = (to - from, (to - from).normalise());
        let side: Vec2 = Vec2::new(-side.y, side.x);
        let mut last: Vec2 = from;
        for k in 1..=6 {
            let jitter: f32 = (time * 40.0 + k as f32 * 2.3 + from.x).sin() * 4.0 * if k == 6 { 0.0 } else { 1.0 };
            let next: Vec2 = from + along * (k as f32 / 6.0) + side * jitter;
            canvas.line(last, next, PIXEL, color.with_alpha(0.75));
            last = next;
        }
    }
    canvas.blend(Blend::Alpha);
    let steel: Color = opaque(WeaponType::Rivet.color()).lerp(Color::rgb(0.7, 0.75, 0.8), 0.6);
    for rivet in &world.rivets {
        if rivet.life < 1.0 && (rivet.life * 10.0).fract() < 0.5 {
            continue;
        }
        let hot: bool = world.players[rivet.owner].loadout.has(Upgrade::HotRivets);
        if hot {
            draw_glow(canvas, art, rivet.pos, 0.35, Color::rgba(1.0, 0.45, 0.1, 0.6));
        }
        let head: Color = if hot { Color::rgb(1.0, 0.6, 0.25) } else { steel };
        canvas.square(rivet.pos, 3.0 * PIXEL, head.lerp(Color::BLACK, 0.45));
        canvas.square(rivet.pos, 2.0 * PIXEL, head);
        let glint: bool = (time * 0.7 + rivet.pos.x * 0.013).fract() < 0.08;
        if glint {
            canvas.square(rivet.pos - Vec2::splat(PIXEL * 0.5), PIXEL, Color::WHITE);
        }
    }
}

/// Draws a shield disc spinning on its way, faster and throwing sparks while
/// it grinds a foe.
fn draw_disc(canvas: &mut Canvas, art: &Art, disc: &Bullet, (color, time): (Color, f32)) {
    let radius: f32 = disc.size / 2.0;
    let grinding: bool = disc.grind > 0.0;
    let spin: f32 = time * if grinding { 34.0 } else { 15.0 };
    draw_glow(canvas, art, disc.pos, 0.45, color.with_alpha(0.35));
    canvas.disc(disc.pos, radius, color.lerp(Color::BLACK, 0.5));
    canvas.ring(disc.pos, radius, color);
    canvas.ring(disc.pos, radius * 0.5, color.with_alpha(0.7));
    for k in 0..3 {
        let out: Vec2 = from_angle(spin + TAU * k as f32 / 3.0);
        canvas.line(
            disc.pos + out * (radius * 0.5),
            disc.pos + out * radius,
            2.0 * PIXEL,
            Color::WHITE,
        );
    }
    canvas.square(disc.pos, 2.0 * PIXEL, Color::WHITE);
    if grinding {
        for k in 0..4 {
            let fly: f32 = ((time * 7.0 + k as f32 * 0.29).fract()) * 18.0;
            let way: Vec2 = from_angle(spin * 0.5 + k as f32 * 1.9);
            canvas.square(
                disc.pos + way * (radius + fly),
                PIXEL,
                Color::rgb(1.0, 0.9, 0.6).with_alpha(1.0 - fly / 18.0),
            );
        }
    }
}

/// Draws the pulse laser's charged shot: a spearhead of energy pushing shockwaves
/// ahead of it, with two strands twisting around its wake.
fn draw_comet(canvas: &mut Canvas, art: &Art, bullet: &Bullet, time: f32) {
    const STRANDS: usize = 14;

    let size: f32 = bullet.size;
    let color: Color = opaque(bullet.color());
    let dir: Vec2 = bullet.vel.normalise();
    let side: Vec2 = Vec2::new(-dir.y, dir.x);
    let tip: Vec2 = bullet.pos + dir * (size * 0.5);

    draw_glow(canvas, art, bullet.pos, size / 38.0, color.with_alpha(0.3));
    for i in 0..STRANDS {
        let spent: f32 = i as f32 / STRANDS as f32;
        let twist: f32 = (time * 26.0 - i as f32 * 0.8).sin() * size * (0.25 + 0.45 * spent);
        let along: Vec2 = bullet.pos - dir * (spent * size * 3.4);
        let dot: f32 = size * 0.3 * (1.0 - spent);
        canvas.square(along + side * twist, dot, Color::WHITE.with_alpha(1.0 - spent));
        canvas.square(along - side * twist, dot, color.with_alpha(1.0 - spent));
    }

    canvas.bolt(tip, dir, size * 2.4, size * 0.6, color.with_alpha(0.8));
    for wave in 0..3 {
        let drift: f32 = (time * 5.0 + wave as f32 / 3.0).fract();
        let apex: Vec2 = tip + dir * (size * (0.7 - drift * 1.6));
        let reach: f32 = size * (0.4 + drift * 0.6);
        let fading: Color = color.with_alpha(1.0 - drift);
        canvas.line(apex, apex - dir * reach + side * reach, 2.0 * PIXEL, fading);
        canvas.line(apex, apex - dir * reach - side * reach, 2.0 * PIXEL, fading);
    }
}

/// Draws a stretch of the hammer's charged shot: a wall of air, three deep.
fn draw_shockwave(canvas: &mut Canvas, art: &Art, bullet: &Bullet) {
    let dir: Vec2 = bullet.vel.normalise();
    let side: Vec2 = Vec2::new(-dir.y, dir.x) * (bullet.size * (1.4 + (1.0 - bullet.life / bullet.max_life) * 1.4));
    let color: Color = opaque(bullet.color());
    let left: f32 = (bullet.life / bullet.max_life).clamp(0.0, 1.0);

    draw_glow(canvas, art, bullet.pos, 1.1, color.with_alpha(0.25 * left));
    for (wall, (thickness, alpha)) in [(15.0, 1.0), (9.0, 0.6), (6.0, 0.3)].into_iter().enumerate() {
        let center: Vec2 = bullet.pos - dir * (wall as f32 * 18.0);
        let tone: Color = if wall == 0 { Color::WHITE } else { color };
        canvas.line(center - side, center + side, thickness, tone.with_alpha(alpha * left.sqrt()));
    }
}

/// Draws one of the needlers' charged shots: a spinning four-pointed blade.
fn draw_blade(canvas: &mut Canvas, art: &Art, bullet: &Bullet, time: f32) {
    let color: Color = opaque(bullet.color());
    if bullet.orbit > 0.0 {
        const WAKE: usize = 12;
        let out: Vec2 = Vec2::new(bullet.vel.y, -bullet.vel.x).normalise();
        let (middle, angle): (Vec2, f32) = (bullet.pos - out * DANCE_REACH, out.y.atan2(out.x));
        for k in 0..WAKE {
            let gone: f32 = k as f32 / WAKE as f32;
            let at = |step: usize| -> Vec2 { middle + from_angle(angle - step as f32 * 0.11) * DANCE_REACH };
            let tone: Color = Color::WHITE.lerp(color, (gone * 2.5).min(1.0));
            canvas.line(
                at(k),
                at(k + 1),
                PIXEL * (5.0 - 4.0 * gone),
                tone.with_alpha(0.75 * (1.0 - gone)),
            );
        }
    }
    draw_glow(canvas, art, bullet.pos, 0.9, color.with_alpha(0.4));
    for point in 0..4 {
        let spin: f32 = time * 24.0 + PI / 2.0 * point as f32;
        let tip: Vec2 = bullet.pos + from_angle(spin) * (bullet.size * 1.3);
        canvas.bolt(tip, from_angle(spin), bullet.size * 1.3, bullet.size * 0.4, color);
        let trail: Vec2 = bullet.pos + from_angle(spin - 0.5) * (bullet.size * 1.2);
        canvas.square(trail, 2.0 * PIXEL, color.with_alpha(0.6));
    }
}

/// Draws the solar flare's charged shot: a head of white fire dragging the
/// rest of its flames behind.
fn draw_fireball(canvas: &mut Canvas, art: &Art, bullet: &Bullet, time: f32) {
    const FLAMES: usize = 9;

    let dir: Vec2 = bullet.vel.normalise();
    let side: Vec2 = Vec2::new(-dir.y, dir.x);
    let scale: f32 = bullet.size / 18.0;
    draw_glow(canvas, art, bullet.pos, scale * 0.8, opaque(bullet.color()).with_alpha(0.3));

    for i in (0..FLAMES).rev() {
        let spent: f32 = i as f32 / FLAMES as f32;
        let sway: f32 = (time * 20.0 - i as f32 * 1.2).sin() * 9.0 * spent;
        let pos: Vec2 = bullet.pos - dir * (spent * bullet.size * 3.0) + side * sway;
        canvas.sized(
            art.fire(spent, bullet.chills),
            pos,
            FIRE_SIZE * scale * (1.0 - spent * 0.55),
            Color::WHITE.with_alpha(0.75),
        );
    }

    for i in 0..4 {
        let angle: f32 = time * 11.0 + PI / 2.0 * i as f32;
        let ember: Vec2 = from_angle(angle) * (bullet.size * 0.8);
        canvas.square(bullet.pos + ember, 2.0 * PIXEL, Color::rgb(1.0, 0.7, 0.2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        device::{Device, DeviceKind},
        enemy::EnemyKind,
        world::tests::{add_enemy, empty_world},
    };

    #[test]
    fn dust_falling_into_a_pull_slows_where_time_does_from_the_moment_it_does() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Overlord, Vec2::new(900.0, 600.0));
        world.enemies.retain(|e: &Enemy| e.kind == EnemyKind::Overlord);
        let boss: &mut Enemy = &mut world.enemies[0];
        let mut cast: Cast = Cast::new(Attack::Pull, 0.0);
        cast.left = 0.2;
        boss.cast = Some(cast);
        let mut motes: Clocks = Clocks::default();
        motes.step(&world);
        let start: Vec<f32> = motes.motes[0].2.clone();

        let field: Device = Device::new(DeviceKind::Field, (Vec2::new(900.0, 300.0), 0.0), (250.0, 3.0), 0);
        world.devices.push(field);
        world.enemies[0].cast.as_mut().unwrap().left = 0.0;
        motes.step(&world);
        let gone: f32 = motes.motes[0].1 - start[0];
        let moved: Vec<f32> = motes.motes[0]
            .2
            .iter()
            .zip(&start)
            .map(|(now, then): (&f32, &f32)| now - then)
            .collect();
        assert!(gone > 0.0);
        assert!(moved.iter().any(|m: &f32| (m - gone).abs() < 1e-5));
        assert!(moved.iter().any(|m: &f32| *m < gone * 0.5));
    }

    #[test]
    fn what_is_drawn_in_a_field_goes_by_slower_and_the_rest_keeps_time() {
        let mut world: World = empty_world();
        add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(300.0, 300.0));
        add_enemy(&mut world, EnemyKind::Skitter, Vec2::new(1500.0, 900.0));
        let (inside, outside): (Enemy, Enemy) = (world.enemies[0].clone(), world.enemies[1].clone());
        let field: Device = Device::new(DeviceKind::Field, (inside.pos, 0.0), (200.0, 3.0), 0);
        world.devices.push(field);
        let mut clocks: Clocks = Clocks::default();
        clocks.step(&world);
        let start: f32 = world.time;
        world.time += 0.5;
        clocks.step(&world);
        assert!((clocks.enemy(&outside, 0.0) - world.time).abs() < 1e-4);
        assert!(clocks.enemy(&inside, 0.0) - start < 0.5 * 0.5);
    }
}
