use std::f32::consts::{PI, TAU};

use redixel::prelude::{Blend, Camera2d, Color, Layer, Vec2};

use crate::{
    arena::{self, CELL},
    art::{Art, Loop, Place, Sprite},
    boss::{Attack, CLOUD_LIFE, Cast, Cloud, LEAP_HEIGHT, SHELL_ARC, SLAM_CROUCH, SLAM_LOCK, Shell},
    common::{
        ARENA_SIZE, ASTEROID_WARNING, BEAM_LENGTH, BEAM_WIDTH, BLAST_RADIUS, ENEMY_BULLET_SIZE, GUARD_RADIUS, PIXEL,
        PLAYER_SIZE, Rgb, SPAWN_WARNING, VIEW_SIZE, from_angle, opaque,
    },
    effects::Anim,
    enemy::{ARMOR_GAP, BEAM_WARNING, Enemy, EnemyKind, EnemyStats, MIRROR_SPAN, Mode},
    font::Style,
    genesis::Weather,
    hud::{BADGE_CORNER, GOLD, GREEN, RED, draw_badge},
    relic::Relic,
    sector::Rule,
    ship::Ship,
    upgrade::Upgrade,
    view::{Canvas, snapped},
    weapon::{Bullet, HOSTILE_COLOR, WeaponType},
    world::{
        Asteroid, BASTION_REACH, BEACON_SIZE, Beacon, EMBER_LIFE, HOLE_CORE, Hazard, Pickup, Player, REVIVE_RADIUS,
        Strike, TWIN_REVIVAL, World,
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
pub fn draw_world(world: &World, canvas: &mut Canvas, art: &Art, view: Camera2d, visible: Vec2, me: usize) {
    let place: &Place = art.place(world.wave);
    draw_backdrop(canvas, art, place, view, visible);

    canvas.camera(Layer::WORLD, view);
    canvas.layer(Layer::WORLD);
    draw_rocks(world, canvas, place, view, visible);
    draw_beyond(canvas, world.players[me].pos, view, visible);
    draw_fence(world, canvas, place, me);
    draw_cataclysm(world, canvas, art, view, visible);
    for asteroid in &world.asteroids {
        let near: f32 = 1.0 - (asteroid.timer / ASTEROID_WARNING).clamp(0.0, 1.0);
        let shadow: Vec2 = Vec2::new(30.0, 15.0) + Vec2::new(90.0, 45.0) * near;
        let tint: Color = Color::rgba(1.0, 1.0, 1.0, 0.3 + 0.6 * near);
        canvas.image_at(&art.shadow, snapped(asteroid.pos - shadow / 2.0), shadow, tint);
    }
    for pickup in &world.pickups {
        draw_pickup(world, canvas, art, pickup);
    }
    if let Some(beacon) = &world.beacon {
        draw_beacon(canvas, art, beacon, world.time);
    }

    if let Some(hole) = world.hole {
        draw_hole(canvas, art, hole, world.time);
    }
    for mine in &world.mines {
        let lit: bool = (world.time * 1.5 + mine.x * 0.013).fract() < 0.4;
        if lit {
            canvas.blend(Blend::Additive);
            draw_glow(canvas, art, *mine, 0.9, Color::rgba(1.0, 0.25, 0.15, 0.45));
            canvas.blend(Blend::Alpha);
        }
        canvas.image(art.mine(lit), *mine, 1.0, Color::WHITE);
    }

    let dark: bool = world.ruled_by(Rule::Darkness);
    if !dark {
        draw_lights(world, canvas, art, me);
    }

    for enemy in &world.enemies {
        draw_enemy(world, canvas, art, enemy);
    }
    for enemy in &world.enemies {
        draw_ailments(canvas, art, enemy);
    }
    for quarry in world.enemies.iter().filter(|e: &&Enemy| e.quarry) {
        let mark: f32 = quarry.kind.stats().size / 32.0 * 1.6;
        canvas.blend(Blend::Additive);
        draw_glow(canvas, art, quarry.pos, 1.2, opaque(GOLD).with_alpha(0.3));
        canvas.image(art.looped(Loop::Reticle, world.time, 8.0, 0), quarry.pos, mark, opaque(GOLD));
        canvas.blend(Blend::Alpha);
    }
    for husk in &world.husks {
        draw_enemy(world, canvas, art, husk);
    }
    for cloud in &world.clouds {
        draw_cloud(canvas, art, cloud, world.time);
    }
    for shell in &world.shells {
        draw_shell(canvas, art, shell, world.time);
    }
    for pilot in (0..world.players.len()).filter(|&i: &usize| world.players[i].alive()) {
        for pos in world.drones(pilot) {
            canvas.image(&art.drone, pos, 1.0, Color::WHITE);
        }
    }
    for pilot in 0..world.players.len() {
        draw_player(world, canvas, art, pilot);
    }
    for asteroid in &world.asteroids {
        canvas.image(art.asteroid(world.time), asteroid.in_flight(), 1.0, Color::WHITE);
    }
    world.fx.draw_matter(canvas, art);
    if dark {
        draw_darkness(canvas, art, world.players[me].pos, view, visible);
        draw_lights(world, canvas, art, me);
        draw_eyes(world, canvas);
    }

    for bullet in world.bullets.iter().filter(|b: &&Bullet| is_missile(b)) {
        let sprite: &Sprite = if bullet.size < WeaponType::Missiles.stats().size {
            art.mini_missile(heading(bullet))
        } else {
            art.missile(heading(bullet))
        };
        canvas.image(sprite, bullet.pos, 1.0, Color::WHITE);
    }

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
        draw_bullet(canvas, art, bullet, world.time);
    }
    draw_sweeps(world, canvas, art, view, visible);
    for boss in world.enemies.iter().filter(|e: &&Enemy| e.kind.is_boss()) {
        draw_jets(canvas, art, boss, world.time);
    }
    draw_weather(canvas, place.weather, view, visible, world.time);
    if world.fx.glare() > 0.0 {
        let reach: Vec2 = visible + Vec2::splat(4.0 * CELL);
        canvas.rect(view.position - reach / 2.0, reach, Color::WHITE.with_alpha(world.fx.glare()));
    }
    canvas.blend(Blend::Alpha);
    world.fx.draw_popups(canvas);
}

/// Draws a cataclysm coming: the map darkening and going red as cracks spread
/// out from the boss across it, and the safe domes counting down; then, once it
/// is let go, the domes holding as the fire goes by.
fn draw_cataclysm(world: &World, canvas: &mut Canvas, art: &Art, view: Camera2d, visible: Vec2) {
    let charging: Option<(Vec2, f32, f32)> = world.enemies.iter().find_map(|e: &Enemy| {
        e.cast
            .filter(|c: &Cast| c.attack == Attack::Cataclysm)
            .map(|c: Cast| (e.pos, c.charge(), c.left))
    });
    if let Some((boss, charge, _)) = charging {
        let reach: Vec2 = visible + Vec2::splat(4.0 * CELL);
        let blink: f32 = 0.8 + 0.2 * (world.time * (5.0 + 12.0 * charge)).sin();
        canvas.rect(view.position - reach / 2.0, reach, Color::rgba(0.0, 0.0, 0.02, 0.45 * charge));
        canvas.rect(
            view.position - reach / 2.0,
            reach,
            Color::rgba(0.5, 0.04, 0.02, 0.22 * charge * blink),
        );
        canvas.blend(Blend::Additive);
        for (pos, opened, variant) in fissures(boss, charge) {
            let glow: Color = Color::WHITE.with_alpha(0.55 + 0.45 * blink);
            canvas.image(art.fissure(false, variant, opened), pos, 1.0, glow);
        }
        canvas.blend(Blend::Alpha);
    }
    if world.zones.is_empty() {
        return;
    }
    let left: f32 = charging.map_or(0.0, |(_, _, left): (Vec2, f32, f32)| left);
    let urgency: f32 = charging.map_or(1.0, |(_, charge, _): (Vec2, f32, f32)| charge);
    canvas.blend(Blend::Additive);
    for (i, zone) in world.zones.iter().enumerate() {
        let held: f32 = world
            .sweeps
            .iter()
            .map(|&(from, front): &(Vec2, f32)| 1.0 - ((*zone - from).length() - front).abs() / 120.0)
            .fold(0.0, f32::max)
            .max(0.0);
        let pulse: f32 = 0.5 + 0.5 * (world.time * (4.0 + 14.0 * urgency)).sin();
        let shield: Color = opaque(GREEN)
            .lerp(Color::WHITE, held)
            .with_alpha(0.55 + 0.35 * pulse + held);
        canvas.image(art.looped(Loop::Dome, world.time, 6.0, i), *zone, 3.0, shield);
    }
    canvas.blend(Blend::Alpha);
    if left > 0.0 {
        let count: String = format!("{}", left.ceil() as u32);
        for zone in &world.zones {
            canvas.text_centered(&count, zone.x, zone.y - 15.0, Style::Large, opaque(GREEN).with_alpha(0.9));
        }
    }
}

/// The cracks spreading out from a boss charging a cataclysm, `charge` of the
/// way there: where each is, how far open, and which of the shapes it has.
fn fissures(boss: Vec2, charge: f32) -> impl Iterator<Item = (Vec2, f32, usize)> {
    const FISSURES: usize = 90;
    (0..FISSURES).filter_map(move |i: usize| {
        let along: f32 = i as f32 / FISSURES as f32;
        let opened: f32 = ((charge - along * 0.8) * 3.0).min(1.0);
        let angle: f32 = (i as f32 * 2.399).rem_euclid(TAU);
        let away: f32 = 90.0 + along.sqrt() * 1500.0;
        (opened > 0.0).then(|| (boss + from_angle(angle) * away, opened, i))
    })
}

/// Draws the jets of plasma a boss spins: its nozzles glowing hotter and the
/// way each will go flickering while it gives warning, then each jet roaring
/// out, spattering where it ends.
fn draw_jets(canvas: &mut Canvas, art: &Art, boss: &Enemy, time: f32) {
    const STRETCH: f32 = 52.0;
    let Some(cast) = boss
        .cast
        .filter(|c: &Cast| matches!(c.attack, Attack::Spiral | Attack::Breath))
    else {
        return;
    };
    let hot: Color = opaque(boss.kind.stats().color).lerp(Color::WHITE, 0.35);
    let length: f32 = cast.jet_length();
    for (k, (nozzle, angle)) in boss.jets().into_iter().enumerate() {
        let dir: Vec2 = from_angle(angle);
        if !cast.active {
            let charge: f32 = cast.charge();
            draw_glow(canvas, art, nozzle, 0.4 + 0.8 * charge, hot.with_alpha(0.4 + 0.5 * charge));
            let blink: f32 = 0.2 + 0.25 * (time * 18.0 + k as f32).sin().abs();
            for step in 1..7 {
                let pos: Vec2 = nozzle + dir * (step as f32 * 70.0 * charge.max(0.3));
                canvas.image(art.anim(Anim::Streak, 0.0, angle), pos, 1.0, hot.with_alpha(blink));
            }
            continue;
        }
        draw_glow(canvas, art, nozzle, 1.6, hot.with_alpha(0.9));
        let outer: Color = opaque(boss.kind.stats().color).with_alpha(0.5);
        let stretches: usize = (length / STRETCH) as usize;
        for step in 0..stretches {
            let along: f32 = step as f32 / stretches.max(1) as f32;
            let pos: Vec2 = nozzle + dir * (STRETCH * (step as f32 + 0.5));
            let frame: usize = (time * 20.0) as usize + step * 3 + k;
            canvas.image(art.jet(frame + 1, angle), pos, 1.6 + 1.4 * along, outer);
            canvas.image(art.jet(frame, angle), pos, 1.0 + 0.6 * along, hot);
        }
        for spark in 0..10 {
            let life: f32 = (time * 2.2 + spark as f32 * 0.37 + k as f32 * 0.19).fract();
            let start: f32 = length * (spark as f32 * 0.618).fract();
            let side: f32 = if spark % 2 == 0 { 1.0 } else { -1.0 };
            let drift: Vec2 = (dir + Vec2::new(-dir.y, dir.x) * side * 0.8) * (life * 120.0);
            let streak: f32 = (dir.y + side * dir.x * 0.8).atan2(dir.x - side * dir.y * 0.8);
            let pos: Vec2 = nozzle + dir * start + drift;
            canvas.image(art.anim(Anim::Streak, 0.0, streak), pos, 1.0, hot.with_alpha(1.0 - life));
        }
        if length > 0.0 {
            let tip: Vec2 = nozzle + dir * length;
            canvas.image(art.looped(Loop::Splash, time, 16.0, k), tip, 2.0, hot);
        }
    }
}

/// Draws the walls of fire a cataclysm sends out, seen from above: jets of fire
/// streaming outwards all along their front, cooling behind it, the cracks it
/// goes over bursting into flame, and a shockwave just ahead.
fn draw_sweeps(world: &World, canvas: &mut Canvas, art: &Art, view: Camera2d, visible: Vec2) {
    const FLAME_STEP: f32 = 40.0;
    let seen = |pos: Vec2| -> bool {
        let gap: Vec2 = pos - view.position;
        gap.x.abs() < visible.x / 2.0 + 120.0 && gap.y.abs() < visible.y / 2.0 + 160.0
    };
    for &(from, front) in &world.sweeps {
        for (k, (pos, _, _)) in fissures(from, 1.0).enumerate() {
            let behind: f32 = (front - (pos - from).length()) / 400.0;
            if (0.0..1.0).contains(&behind) && seen(pos) {
                let burst: &Sprite = art.anim(Anim::Impact, behind, 0.0);
                canvas.image(burst, pos, 3.0 - behind, heat(1.0 - behind).with_alpha(1.0 - behind));
                canvas.image(
                    art.fissure(false, k, 1.0),
                    pos,
                    1.0,
                    heat(1.0 - behind).with_alpha(1.0 - behind),
                );
            }
        }
        let flames: usize = ((TAU * front / FLAME_STEP) as usize).max(8);
        for i in 0..flames {
            let angle: f32 = i as f32 / flames as f32 * TAU;
            let frame: usize = (world.time * 18.0) as usize + i * 3;
            for (back, scale, hot) in [(110.0, 2.4, 0.25), (55.0, 2.0, 0.5), (0.0, 1.6, 0.95)] {
                let pos: Vec2 = from + from_angle(angle) * (front - back);
                if seen(pos) {
                    canvas.image(
                        art.jet(frame + back as usize, angle),
                        pos,
                        scale,
                        heat(hot).with_alpha(0.55 + 0.45 * hot),
                    );
                }
            }
            let ahead: Vec2 = from + from_angle(angle) * (front + 40.0);
            if seen(ahead) && i % 2 == 0 {
                let crest: &Sprite = art.crest((world.time * 14.0) as usize + i, angle);
                canvas.image(crest, ahead, 1.0, Color::rgba(1.0, 0.55, 0.25, 0.9));
            }
        }
    }
}

/// Draws the beacon of an escort: a glowing core, pulsing rings, and how much is
/// left of it.
fn draw_beacon(canvas: &mut Canvas, art: &Art, beacon: &Beacon, time: f32) {
    const CORE: Color = Color::rgb(0.47, 0.86, 1.0);
    let left: f32 = (beacon.health / beacon.max).clamp(0.0, 1.0);
    let pulse: f32 = 0.5 + 0.5 * (time * 3.0).sin();
    canvas.blend(Blend::Additive);
    let beam: Vec2 = Vec2::new(art.shaft.size.x * 1.2, 420.0);
    canvas.image_at(
        &art.shaft,
        beacon.pos - Vec2::new(beam.x / 2.0, beam.y),
        beam,
        CORE.with_alpha(0.35 + 0.15 * pulse),
    );
    draw_glow(canvas, art, beacon.pos, 1.6 + 0.3 * pulse, CORE.with_alpha(0.4));
    let shield: f32 = BEACON_SIZE * 2.4 / art.looped(Loop::Dome, 0.0, 1.0, 0).size.x;
    canvas.image(
        art.looped(Loop::Dome, time, 6.0, 0),
        beacon.pos,
        shield,
        CORE.with_alpha(0.3 + 0.4 * left),
    );
    canvas.blend(Blend::Alpha);
    canvas.image(&art.pedestal, beacon.pos + Vec2::Y * (BEACON_SIZE * 0.35), 1.0, Color::WHITE);
    canvas.blend(Blend::Additive);
    canvas.image(
        art.anim(Anim::Nova, 0.0, 0.0),
        beacon.pos,
        0.35 + 0.08 * pulse,
        CORE.lerp(Color::WHITE, 0.5),
    );
    canvas.blend(Blend::Alpha);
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
    let angle: f32 = (enemy.pos - neck).y.atan2((enemy.pos - neck).x);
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

/// Draws a wraith chasing the ships: its tail of fire streaming behind it, a
/// trail of ghosts of itself, and its eye glaring where it is headed.
fn draw_wraith(canvas: &mut Canvas, art: &Art, bullet: &Bullet, time: f32) {
    let heading: f32 = bullet.vel.y.atan2(bullet.vel.x);
    let frame: usize = (time * 10.0) as usize + (bullet.pos.x as usize % 2);
    for ghost in 1..4 {
        let behind: Vec2 = bullet.pos - bullet.vel * (0.045 * ghost as f32);
        let fade: f32 = 0.35 / ghost as f32;
        canvas.image(art.seeker(frame + ghost, heading), behind, 1.0, Color::WHITE.with_alpha(fade));
    }
    draw_glow(canvas, art, bullet.pos, 0.7, Color::rgba(0.7, 0.4, 1.0, 0.35));
    canvas.image(art.seeker(frame, heading), bullet.pos, 1.0, Color::WHITE);
    canvas.image(&art.eye, bullet.pos + from_angle(heading) * (5.0 * PIXEL), 1.0, Color::WHITE);
}

/// Draws a rift tearing open: the ground cracking wider and void light pouring
/// out of it, pulsing faster the closer it is to erupting.
fn draw_rift(canvas: &mut Canvas, art: &Art, hazard: &Hazard, (index, time): (usize, f32)) {
    const VOID_LIGHT: Color = Color::rgb(0.67, 0.35, 1.0);
    let open: f32 = 1.0 - (hazard.timer / hazard.lead).clamp(0.0, 1.0);
    let pulse: f32 = 0.5 + 0.5 * (time * (6.0 + 20.0 * open)).sin();
    let big: f32 = hazard.radius / 95.0;
    canvas.blend(Blend::Additive);
    draw_glow(
        canvas,
        art,
        hazard.pos,
        big * (0.8 + 1.2 * open),
        VOID_LIGHT.with_alpha(0.25 + 0.45 * open * pulse),
    );
    canvas.image(
        art.fissure(true, index, open),
        hazard.pos,
        2.0 * big,
        Color::WHITE.with_alpha(0.6 + 0.4 * pulse),
    );
    canvas.blend(Blend::Alpha);
}

/// Draws a boss leaping: squashed down as it crouches, then high up, bigger the
/// closer it is to the eye, over its shadow on the ground.
fn draw_leap(canvas: &mut Canvas, art: &Art, enemy: &Enemy, (sprite, tint): (&Sprite, Color), cast: Cast) {
    let size: f32 = enemy.kind.stats().size;
    let up: f32 = cast.height() / LEAP_HEIGHT;
    let ground: Vec2 = enemy.pos + Vec2::Y * (size * 0.3);
    let shadow: Vec2 = Vec2::new(size * 1.2, size * 0.55) * (1.0 - 0.45 * up);
    canvas.image_at(
        &art.shadow,
        snapped(ground - shadow / 2.0),
        shadow,
        Color::rgba(1.0, 1.0, 1.0, 0.8 - 0.4 * up),
    );

    let squat: f32 = if cast.airborne() {
        0.0
    } else {
        (cast.charge() / SLAM_CROUCH).min(1.0)
    };
    let grown: Vec2 = sprite.size * (1.0 + 0.9 * up);
    let drawn: Vec2 = Vec2::new(grown.x * (1.0 + 0.2 * squat), grown.y * (1.0 - 0.25 * squat));
    let feet: Vec2 = enemy.pos + Vec2::Y * (sprite.size.y / 2.0 - cast.height());
    canvas.image_at(sprite, snapped(feet - Vec2::new(drawn.x / 2.0, drawn.y)), drawn, tint);
}

/// Draws twins bound to each other, and where one that went down is coming back.
fn draw_twins(world: &World, canvas: &mut Canvas, art: &Art) {
    let color: Color = opaque(EnemyKind::Twin.stats().color);
    let twins: Vec<Vec2> = world
        .enemies
        .iter()
        .filter(|e: &&Enemy| e.kind == EnemyKind::Twin)
        .map(|e: &Enemy| e.pos)
        .collect();
    for pair in twins.windows(2) {
        draw_tether(canvas, art, (pair[0], pair[1]), color, world.time);
    }
    for (k, revival) in world.revivals.iter().enumerate() {
        let back: f32 = 1.0 - (revival.timer / TWIN_REVIVAL).clamp(0.0, 1.0);
        let pulse: f32 = 0.5 + 0.5 * (world.time * (4.0 + 12.0 * back)).sin();
        draw_glow(
            canvas,
            art,
            revival.pos,
            1.0 + 1.5 * back,
            color.with_alpha(0.25 + 0.35 * pulse * back),
        );
        let column: Vec2 = revival.pos - Vec2::Y * 110.0;
        canvas.image(
            art.anim(Anim::Void, 0.25, 0.0),
            column,
            1.0 + back,
            color.with_alpha(0.25 + 0.5 * back),
        );
        canvas.image(
            art.looped(Loop::Dome, world.time, 6.0, k),
            revival.pos,
            1.4 - 0.9 * back,
            color.with_alpha(0.6),
        );
        if let Some(twin) = twins.first() {
            draw_tether(
                canvas,
                art,
                (*twin, revival.pos),
                color.with_alpha(0.4 + 0.4 * back),
                world.time,
            );
        }
    }
}

/// Draws the mirror a boss turns towards the ships, glinting.
fn draw_mirror(canvas: &mut Canvas, art: &Art, boss: &Enemy, time: f32) {
    const PANES: usize = 9;
    let radius: f32 = boss.kind.stats().size * 0.85;
    for i in 0..=PANES {
        let off: f32 = MIRROR_SPAN * (2.0 * i as f32 / PANES as f32 - 1.0);
        let angle: f32 = boss.turn + off;
        let glint: f32 = 0.5 + 0.5 * (time * 4.0 - i as f32 * 0.6).sin();
        let pane: Color = Color::rgb(0.6, 0.8, 1.0).lerp(Color::WHITE, glint);
        canvas.image(
            art.crest(i, angle),
            boss.pos + from_angle(angle) * radius,
            1.0,
            pane.with_alpha(0.55 + 0.4 * glint),
        );
    }
}

/// Draws a cloud of poison: billows swelling out of nothing as it bursts,
/// rolling over each other while it lasts, and coming apart at the end.
fn draw_cloud(canvas: &mut Canvas, art: &Art, cloud: &Cloud, time: f32) {
    const BILLOWS: usize = 9;
    const GAS: Color = Color::rgb(0.45, 0.8, 0.2);
    let age: f32 = CLOUD_LIFE - cloud.life;
    let burst: f32 = (age / 0.35).min(1.0);
    let fading: f32 = (1.0 - cloud.life / 1.6).max(0.0);
    canvas.blend(Blend::Additive);
    for i in 0..BILLOWS {
        let own: f32 = i as f32 * 0.618;
        let angle: f32 = own * TAU + time * (0.25 + 0.2 * own.fract());
        let away: f32 = cloud.radius * (0.15 + 0.5 * (own * 1.7).fract()) * (0.5 + 0.5 * burst);
        let pos: Vec2 = cloud.pos + from_angle(angle) * away;
        let rolling: f32 = 0.1 + 0.25 * (time * 0.6 + own).fract();
        let spent: f32 = if fading > 0.0 { 0.45 + 0.55 * fading } else { rolling };
        let shade: Color = GAS.lerp(Color::rgb(0.75, 1.0, 0.35), (own * 2.3).fract() * 0.5);
        canvas.image(art.anim(Anim::Puff, spent, 0.0), pos, 1.5 + burst, shade.with_alpha(0.22));
    }
    canvas.blend(Blend::Alpha);
}

/// Draws a canister of poison tumbling through the air on its way down, its
/// shadow on the ground growing as it falls, and the spot it will burst on.
fn draw_shell(canvas: &mut Canvas, art: &Art, shell: &Shell, time: f32) {
    let along: f32 = shell.progress();
    let ground: Vec2 = shell.from.lerp(shell.to, along);
    let height: f32 = 4.0 * SHELL_ARC * along * (1.0 - along);
    let mark: Color = Color::rgba(0.55, 0.9, 0.3, 0.4 + 0.5 * along);
    canvas.image(art.looped(Loop::Reticle, time, 6.0, 0), shell.to, 1.5, mark);
    let shadow: Vec2 = Vec2::new(36.0, 18.0) * (0.6 + 0.6 * along);
    canvas.image_at(
        &art.shadow,
        snapped(ground - shadow / 2.0),
        shadow,
        Color::rgba(1.0, 1.0, 1.0, 0.7),
    );
    let spin: usize = (time * 14.0) as usize + (shell.to.x as usize % 4);
    canvas.image(
        art.looped(Loop::Canister, spin as f32, 1.0, 0),
        ground - Vec2::Y * height,
        2.0,
        Color::WHITE,
    );
}

/// Draws a boss drawing everything in: a black hole opening behind it, a disk
/// of matter whirling into it, and light from all around spiralling down, slowly
/// while it gives warning, fast as it pulls.
fn draw_pull(canvas: &mut Canvas, art: &Art, boss: &Enemy, time: f32) {
    const STREAKS: usize = 40;
    let Some(cast) = boss.cast.filter(|c: &Cast| c.attack == Attack::Pull) else {
        return;
    };
    let grown: f32 = if cast.active { 1.0 } else { cast.charge() };
    let spin: f32 = if cast.active { 24.0 } else { 10.0 };
    canvas.image(
        art.looped(Loop::Accretion, time, spin, 0),
        boss.pos,
        1.0 + 1.4 * grown,
        Color::WHITE,
    );
    canvas.blend(Blend::Alpha);
    canvas.image(art.hole(time), boss.pos, 0.6 + 1.2 * grown, Color::WHITE.with_alpha(grown));
    canvas.blend(Blend::Additive);

    let glow: Color = opaque(boss.kind.stats().color).lerp(Color::WHITE, 0.5);
    let speed: f32 = if cast.active { 1.6 } else { 0.5 };
    for i in 0..STREAKS {
        let own: f32 = i as f32 * 0.618;
        let fallen: f32 = (time * speed + own).fract();
        let away: f32 = 120.0 + 760.0 * (1.0 - fallen) * (0.6 + 0.4 * grown);
        let angle: f32 = own * TAU * 3.0 + fallen * 2.6;
        let heading: f32 = angle + PI * 0.72;
        let pos: Vec2 = boss.pos + from_angle(angle) * away;
        canvas.image(art.anim(Anim::Streak, 0.0, heading), pos, 1.0, glow.with_alpha(fallen * grown));
    }
}

/// Draws the lights under the ships: warnings, explosions and auras.
fn draw_lights(world: &World, canvas: &mut Canvas, art: &Art, me: usize) {
    let ship: Ship = world.players[me].loadout.ship;

    canvas.blend(Blend::Additive);
    draw_warnings(world, canvas, art);
    world.fx.draw_lights(canvas, art, ship);
    for decoy in &world.decoys {
        let tint: Color = opaque(world.ship_color(me)).with_alpha(0.7);
        canvas.image(art.ship(ship, decoy.facing), decoy.pos, 1.0, tint);
    }
    draw_auras(world, canvas, art);
    for boss in world.enemies.iter().filter(|e: &&Enemy| e.cast.is_some()) {
        draw_pull(canvas, art, boss, world.time);
    }
    draw_twins(world, canvas, art);
    draw_embers(world, canvas, art);
    for (a, b) in world.tethers() {
        draw_tether(
            canvas,
            art,
            (world.players[a].pos, world.players[b].pos),
            opaque(world.ship_color(a)),
            world.time,
        );
    }
    for enemy in world.enemies.iter().filter(|e: &&Enemy| e.kind.is_boss()) {
        draw_wards(world, canvas, enemy);
        draw_armor(canvas, art, enemy, world.time);
    }
    canvas.blend(Blend::Alpha);
}

/// Draws the fire a boost or a combo leaves behind as seen from above: where it
/// was left in a line, a ribbon of plasma lying along that line, white hot where
/// it is fresh and cooling through orange to red as it thins out; and sparks
/// flicking off it.
fn draw_embers(world: &World, canvas: &mut Canvas, art: &Art) {
    const LINKED: f32 = 90.0;
    for (k, &(pos, life, owner)) in world.embers.iter().enumerate() {
        let left: f32 = (life / EMBER_LIFE).clamp(0.0, 1.0);
        let next: Option<Vec2> = world
            .embers
            .get(k + 1)
            .filter(|&&(at, _, by): &&(Vec2, f32, usize)| by == owner && (at - pos).length() < LINKED)
            .map(|&(at, _, _): &(Vec2, f32, usize)| at);
        let tone: Color = heat(left);
        if k % 3 == 0 {
            draw_glow(canvas, art, pos, 0.4 + 0.6 * left, tone.with_alpha(0.3 * left));
        }
        let frame: usize = (world.time * 18.0) as usize + k;
        match next {
            Some(at) => {
                let gap: Vec2 = at - pos;
                let angle: f32 = gap.y.atan2(gap.x);
                canvas.image(
                    art.jet(frame, angle),
                    pos.lerp(at, 0.5),
                    0.6 + 0.9 * left,
                    tone.with_alpha(0.45 * left.sqrt()),
                );
            }
            None => canvas.image(art.anim(Anim::Impact, 1.0 - left, 0.0), pos, 1.0 + left, tone.with_alpha(left)),
        }
        let flick: f32 = (world.time * 3.0 + k as f32 * 0.37).fract();
        if k % 4 == 0 && left > 0.3 {
            let away: f32 = (k as f32 * 2.399).rem_euclid(TAU);
            let spark: Vec2 = pos + from_angle(away) * (flick * 34.0);
            canvas.image(
                art.anim(Anim::Streak, 0.0, away),
                spark,
                1.0,
                heat(left * 0.8).with_alpha(1.0 - flick),
            );
        }
    }
}

/// The color of fire `hot` hot, from burnt out at 0 to white hot at 1, in steps.
fn heat(hot: f32) -> Color {
    match hot {
        h if h > 0.8 => Color::rgb(1.0, 0.95, 0.8),
        h if h > 0.55 => Color::rgb(1.0, 0.78, 0.3),
        h if h > 0.3 => Color::rgb(1.0, 0.45, 0.12),
        _ => Color::rgb(0.75, 0.16, 0.06),
    }
}

/// Draws a tether between two allies: a beam of energy rolling along between
/// them, a glow where it leaves each of them, and sparks flying off it.
fn draw_tether(canvas: &mut Canvas, art: &Art, (from, to): (Vec2, Vec2), color: Color, time: f32) {
    const STRETCH: f32 = 50.0;
    let gap: Vec2 = to - from;
    let angle: f32 = gap.y.atan2(gap.x);
    let stretches: usize = (gap.length() / STRETCH).ceil() as usize;
    for step in 0..stretches {
        let pos: Vec2 = from + gap * ((step as f32 + 0.5) / stretches as f32);
        let frame: usize = (time * 16.0) as usize + step;
        canvas.image(art.jet(frame, angle), pos, 1.2, color.with_alpha(0.55));
        canvas.image(art.jet(frame + 2, angle), pos, 0.6, Color::WHITE.with_alpha(0.8));
    }
    for (end, k) in [(from, 0), (to, 1)] {
        draw_glow(canvas, art, end, 0.8, color.with_alpha(0.6));
        canvas.image(art.looped(Loop::Splash, time, 14.0, k), end, 1.0, color.lerp(Color::WHITE, 0.4));
    }
    for spark in 0..6 {
        let life: f32 = (time * 2.5 + spark as f32 * 0.41).fract();
        let side: f32 = if spark % 2 == 0 { 1.0 } else { -1.0 };
        let normal: Vec2 = Vec2::new(-gap.y, gap.x).normalise() * side;
        let pos: Vec2 = from + gap * (spark as f32 * 0.618).fract() + normal * (life * 40.0);
        let heading: f32 = normal.y.atan2(normal.x);
        canvas.image(
            art.anim(Anim::Streak, 0.0, heading),
            pos,
            1.0,
            Color::WHITE.with_alpha(1.0 - life),
        );
    }
}

/// Draws a black hole, and what it draws in from all around.
fn draw_hole(canvas: &mut Canvas, art: &Art, hole: Vec2, time: f32) {
    const SPECKS: usize = 60;
    const REACH: f32 = 380.0;

    canvas.blend(Blend::Additive);
    draw_glow(canvas, art, hole, 2.8, Color::rgba(0.4, 0.1, 0.9, 0.4));
    for i in 0..SPECKS {
        let own: f32 = i as f32 * 0.618;
        let fallen: f32 = (time * 0.3 + own).fract();
        let away: f32 = HOLE_CORE + REACH * (1.0 - fallen).powi(2);
        let spot: Vec2 = from_angle(own * TAU * 5.0 + fallen * 4.5) * away;
        canvas.square(hole + spot, 2.0 * PIXEL, Color::rgba(0.6, 0.3, 1.0, fallen));
    }
    canvas.blend(Blend::Alpha);
    canvas.image(art.hole(time), hole, 1.0, Color::WHITE);
}

/// Hides everything but what is around the `ship`.
fn draw_darkness(canvas: &mut Canvas, art: &Art, ship: Vec2, view: Camera2d, visible: Vec2) {
    let size: Vec2 = art.darkness.size;
    let corner: Vec2 = snapped(ship - size / 2.0);
    let far: Vec2 = visible + size + Vec2::splat(2.0 * ship.length() + view.position.length());
    let black: Color = Color::rgba(0.0, 0.0, 0.0, DARKEST);

    canvas.image_at(&art.darkness, corner, size, Color::WHITE);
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

/// Draws the energy fence around the map, only where the ship comes near it:
/// a stretch of running dashes, brightest in front of the ship and fading away
/// to each side, and thicker once the ship is up against it.
fn draw_fence(world: &World, canvas: &mut Canvas, place: &Place, me: usize) {
    let ship: Vec2 = world.players[me].pos;
    let start: f32 = ((world.time * FENCE_SPEED) % FENCE_DASH / PIXEL).floor() * PIXEL - FENCE_DASH;

    for (along, across, length, inset) in [
        (Vec2::X, Vec2::Y, ARENA_SIZE.x, ARENA_SIZE.y),
        (Vec2::Y, Vec2::X, ARENA_SIZE.y, ARENA_SIZE.x),
    ] {
        for side in [0.0, inset - PIXEL] {
            let gap: f32 = (ship.dot(across) - side).abs();
            let near: f32 = 1.0 - gap / FENCE_REVEAL;
            if near <= 0.0 {
                continue;
            }

            let against: bool = gap < PLAYER_SIZE;
            let width: f32 = if against { 2.0 * PIXEL } else { PIXEL };
            let tint: Color = if against {
                place.edge.lerp(Color::WHITE, 0.3)
            } else {
                place.edge
            };
            let corner: Vec2 = across * if side == 0.0 { 0.0 } else { inset - width };
            let middle: f32 = ship.dot(along);
            let first: f32 = ((middle - FENCE_SPAN).max(0.0) / FENCE_STEP).floor() * FENCE_STEP;
            let mut from: f32 = first;
            while from < (middle + FENCE_SPAN).min(length) {
                let to: f32 = (from + FENCE_STEP).min(length);
                let taper: f32 = 1.0 - ((from + to) / 2.0 - middle).abs() / FENCE_SPAN;
                let lit: bool = (from - start).rem_euclid(FENCE_DASH) < FENCE_DASH / 2.0;
                let glow: f32 = ((near * taper).max(0.0) * 4.0).ceil() / 4.0 * if lit { 1.0 } else { 0.35 };
                canvas.rect(
                    corner + along * from,
                    along * (to - from) + across * width,
                    tint.with_alpha(glow),
                );
                from = to;
            }
        }
    }
}

/// Shades what `view` shows of space beyond the map, so that it reads as out of
/// reach: the closer the `ship` is to the nearest border, the darker.
fn draw_beyond(canvas: &mut Canvas, ship: Vec2, view: Camera2d, visible: Vec2) {
    let gap: Vec2 = ship.min(ARENA_SIZE - ship);
    let near: f32 = (1.0 - gap.x.min(gap.y) / BEYOND_REVEAL).clamp(0.0, 1.0);
    if near <= 0.0 {
        return;
    }

    let reach: Vec2 = view.position.abs() + visible + ARENA_SIZE;
    let shade: Color = Color::rgba(0.0, 0.0, 0.0, BEYOND_SHADE * near);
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
fn draw_warnings(world: &World, canvas: &mut Canvas, art: &Art) {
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
        let mark: f32 = reach * 2.0 / 96.0;
        let warn: Color = Color::rgba(1.0, 0.45 + 0.3 * (1.0 - left), 0.15, 0.5 + 0.5 * (1.0 - left));
        canvas.image(art.looped(Loop::Reticle, asteroid.timer, 6.0, 0), asteroid.pos, mark, warn);
        draw_asteroid_trail(canvas, art, asteroid, world.time);
    }

    for (i, hazard) in world.hazards.iter().enumerate() {
        let left: f32 = (hazard.timer / hazard.lead).clamp(0.0, 1.0);
        if hazard.strike == Strike::Rift {
            draw_rift(canvas, art, hazard, (i, world.time));
            continue;
        }
        let color: Color = if hazard.strike == Strike::Bolt {
            Color::rgb(0.5, 0.7, 1.0)
        } else {
            Color::rgb(1.0, 0.45, 0.12)
        };
        draw_glow(
            canvas,
            art,
            hazard.pos,
            hazard.radius / 50.0,
            color.with_alpha(0.35 * (1.0 - left)),
        );
        let mark: f32 = hazard.radius * 2.0 / 96.0;
        canvas.image(
            art.looped(Loop::Reticle, hazard.timer, 8.0, i),
            hazard.pos,
            mark,
            color.with_alpha(0.5 + 0.5 * (1.0 - left)),
        );
    }

    for enemy in world.enemies.iter().filter(|e: &&Enemy| e.kind.is_boss()) {
        let Some(cast) = enemy.cast.filter(|c: &Cast| c.attack == Attack::Slam) else {
            continue;
        };
        let locked: bool = cast.charge() >= SLAM_LOCK;
        let blink: f32 = if locked {
            0.85
        } else {
            0.35 + 0.35 * (world.time * 16.0).sin().abs()
        };
        let color: Color = if locked { opaque(RED) } else { Color::WHITE };
        let spin: f32 = if locked { 0.0 } else { world.time };
        canvas.image(
            art.looped(Loop::Reticle, spin, 10.0, 0),
            enemy.mark,
            2.0,
            color.with_alpha(blink),
        );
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

/// Draws the glow around elites and bosses.
fn draw_auras(world: &World, canvas: &mut Canvas, art: &Art) {
    for enemy in world.enemies.iter().filter(|e: &&Enemy| e.elite || e.kind.is_boss()) {
        let color: Color = opaque(enemy.kind.stats().color);
        let beat: f32 = heartbeat(world.time * if enemy.kind.is_boss() { 1.1 } else { 1.6 } + enemy.id as f32 * 0.37);
        if !enemy.kind.is_boss() {
            draw_glow(canvas, art, enemy.pos, 1.0 + 0.15 * beat, color.with_alpha(0.18 + 0.14 * beat));
            continue;
        }
        let fury: f32 = (enemy.phase.max(1) as f32 / enemy.kind.phases().max(1) as f32).min(1.0);
        let size: f32 = enemy.kind.stats().size;
        draw_glow(
            canvas,
            art,
            enemy.pos,
            2.0 + 0.4 * beat + 0.6 * fury,
            color.with_alpha(0.16 + 0.12 * beat + 0.1 * fury),
        );
        let rays: usize = 8 + (fury * 10.0) as usize;
        for i in 0..rays {
            let own: f32 = i as f32 * 0.618;
            let out: f32 = (world.time * (0.6 + 0.6 * fury) + own).fract();
            let angle: f32 = own * TAU * 3.0 + world.time * 0.25;
            let pos: Vec2 = enemy.pos + from_angle(angle) * (size * (0.45 + 0.5 * out));
            let fade: f32 = (1.0 - out) * out * 4.0;
            let ray: &Sprite = art.jet((world.time * 14.0) as usize + i, angle);
            canvas.image(
                ray,
                pos,
                0.6 + 0.6 * fury,
                color
                    .lerp(Color::WHITE, 0.3)
                    .with_alpha(0.4 * fade * (0.5 + 0.5 * fury)),
            );
        }
    }
}

/// A heartbeat: two quick pulses and a rest, once for each whole of `time`, from
/// 0 to 1.
fn heartbeat(time: f32) -> f32 {
    let t: f32 = time.fract();
    let pulse = |at: f32| -> f32 { (1.0 - ((t - at) / 0.08).powi(2)).max(0.0) };
    pulse(0.1).max(pulse(0.3) * 0.7)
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
fn draw_armor(canvas: &mut Canvas, art: &Art, boss: &Enemy, time: f32) {
    const PLATES: usize = 56;

    if boss.mirrored() {
        draw_mirror(canvas, art, boss, time);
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

    for beam in boss.beams() {
        let dir: Vec2 = from_angle(boss.turn + beam);
        let (from, to): (Vec2, Vec2) = (boss.pos + dir * radius, boss.pos + dir * BEAM_LENGTH);
        if boss.beam_rest <= 0.0 {
            let throb: f32 = 1.0 + 0.2 * (time * 30.0).sin();
            canvas.line(from, to, BEAM_WIDTH * 2.0 * throb, opaque(HOSTILE_COLOR).with_alpha(0.35));
            canvas.line(from, to, BEAM_WIDTH * throb, opaque(HOSTILE_COLOR));
            canvas.line(from, to, BEAM_WIDTH * 0.4, Color::WHITE);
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
    draw_glow(canvas, art, pickup.pos + bob, 1.0, color.with_alpha(0.25 + 0.1 * phase.sin()));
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

fn draw_enemy(world: &World, canvas: &mut Canvas, art: &Art, enemy: &Enemy) {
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
        _ if enemy.illusion => {
            let glitch: f32 = (world.time * 23.0 + enemy.id as f32).floor();
            let jump: bool = (glitch * 0.618).fract() < 0.25;
            Vec2::X
                * if jump {
                    ((glitch * 1.7).fract() - 0.5) * 6.0 * PIXEL
                } else {
                    0.0
                }
        }
        (Mode::Windup(left), _) | (_, Some(left)) => Vec2::X * ((left * 60.0).sin() * PIXEL),
        _ => Vec2::ZERO,
    };

    let shift_blink: bool = enemy.shifting > 0.0 && (enemy.shifting * 10.0).fract() < 0.5;
    let sprite: &Sprite = if enemy.flash > 0.0 || fuse_blink || shift_blink {
        art.enemy_hit(enemy.kind)
    } else {
        let stepping: bool = ((world.time / STEP_TIME) as u32 + enemy.id).is_multiple_of(2);
        art.enemy(enemy.kind, stepping)
    };
    let tint: Color = if enemy.stun > 0.0 || enemy.chill > 0.0 {
        Color::rgb(0.4, 0.75, 1.0)
    } else if enemy.burn > 0.0 {
        Color::rgb(1.0, 0.6, 0.35)
    } else if enemy.venom > 0.0 {
        Color::rgb(0.6, 1.0, 0.4)
    } else {
        Color::WHITE
    };
    if enemy.kind == EnemyKind::Leviathan {
        draw_body(canvas, art, enemy, world.time);
        draw_serpent(canvas, art, enemy, world.time);
        return;
    }
    let fading: bool = enemy.flickering() && (world.time * 14.0).fract() < 0.5;
    let tint: Color = if enemy.phased() {
        tint.with_alpha(0.25 + 0.1 * (world.time * 3.0).sin())
    } else if fading {
        tint.with_alpha(0.55)
    } else if enemy.illusion {
        tint.with_alpha(0.7 + 0.3 * ((world.time * 31.0 + enemy.id as f32).sin() > 0.6) as u8 as f32)
    } else {
        tint
    };
    match enemy.cast.filter(|_: &Cast| leaping) {
        Some(cast) => draw_leap(canvas, art, enemy, (sprite, tint), cast),
        None => canvas.image(sprite, enemy.pos + shiver, 1.0, tint),
    }

    if enemy.health < enemy.max_health && !enemy.kind.is_boss() {
        let pos: Vec2 = snapped(enemy.pos - Vec2::new(stats.size / 2.0, stats.size / 2.0 + 15.0));
        let size: Vec2 = Vec2::new(stats.size, 2.0 * PIXEL);
        canvas.bar(pos, size, enemy.health / enemy.max_health, opaque(stats.color));
    }
}

/// Draws what an enemy suffers from over its head, flickering as it wears off.
fn draw_ailments(canvas: &mut Canvas, art: &Art, enemy: &Enemy) {
    const APART: f32 = 7.0 * PIXEL;
    const WEARING_OFF: f32 = 0.3;

    let count: f32 = enemy.ailments().count() as f32;
    let top: Vec2 = enemy.pos - Vec2::Y * (enemy.kind.stats().size / 2.0 + 30.0);
    for (i, (ailment, left)) in enemy.ailments().enumerate() {
        if left > WEARING_OFF || (left * 20.0).fract() < 0.6 {
            let aside: f32 = (i as f32 - (count - 1.0) / 2.0) * APART;
            canvas.image(art.ailment(ailment), top + Vec2::X * aside, 1.0, Color::WHITE);
        }
    }
}

/// How many pieces of scrap orbit a shielded ship, and how far out.
const SCRAP_PIECES: usize = 5;
const SCRAP_ORBIT: f32 = 44.0;

/// Draws what a ship's relics make of it as it flies: a comet's head while a
/// vanguard boosts trailing fire, red ghosts while kills drive it on, and a ghost
/// of itself while it can warp again for free.
fn draw_boons(world: &World, canvas: &mut Canvas, art: &Art, pilot: usize) {
    let player: &Player = &world.players[pilot];
    let (ship, color): (Ship, Color) = (player.loadout.ship, opaque(world.ship_color(pilot)));
    let dir: Vec2 = from_angle(player.facing);
    canvas.blend(Blend::Additive);
    if player.boosting && player.loadout.holds(Relic::CometTrail) {
        let flicker: f32 = 0.85 + 0.15 * (world.time * 30.0).sin();
        draw_glow(canvas, art, player.pos, 1.4, Color::rgba(0.7, 0.85, 1.0, 0.6 * flicker));
        for k in 1..7 {
            let pos: Vec2 = player.pos - dir * (k as f32 * 16.0);
            let fire: Color = Color::rgb(1.0, 0.85, 0.5).lerp(Color::rgb(1.0, 0.35, 0.1), k as f32 / 7.0);
            canvas.image(
                art.anim(Anim::Streak, 0.0, player.facing),
                pos,
                1.0,
                fire.with_alpha(1.0 - k as f32 / 8.0),
            );
        }
    }
    if player.rush > 0.0 {
        let blood: Color = Color::rgb(1.0, 0.2, 0.25);
        draw_glow(canvas, art, player.pos, 1.0, blood.with_alpha(0.4));
        for k in 1..4 {
            let pos: Vec2 = player.pos - player.vel * (0.035 * k as f32);
            canvas.image(art.ship(ship, player.facing), pos, 1.0, blood.with_alpha(0.45 / k as f32));
        }
    }
    if player.echo > 0.0 {
        let pulse: f32 = 0.5 + 0.5 * (world.time * 12.0).sin();
        canvas.image(
            art.ship(ship, player.facing),
            player.pos - dir * 14.0,
            1.0,
            color.with_alpha(0.25 + 0.3 * pulse),
        );
    }
    canvas.blend(Blend::Alpha);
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
    let alpha: f32 = if blinking { 0.35 } else { 1.0 };
    let ship: Ship = world.players[pilot].loadout.ship;
    let color: Color = opaque(world.ship_color(pilot));
    canvas.image(art.ship(ship, player.facing), player.pos, 1.0, Color::WHITE.with_alpha(alpha));

    if ship == Ship::Bulwark && player.boosting {
        let pulse: f32 = 0.75 + 0.2 * (world.time * 18.0).sin();
        canvas.image(&art.shield, player.pos, 1.0, color.with_alpha(pulse));
        if player.loadout.holds(Relic::Bastion) {
            let wide: f32 = GUARD_RADIUS * BASTION_REACH * 2.0 / art.looped(Loop::Dome, 0.0, 1.0, 0).size.x;
            canvas.blend(Blend::Additive);
            let dome: &Sprite = art.looped(Loop::Dome, world.time, 6.0, pilot);
            canvas.image(dome, player.pos, wide, color.lerp(Color::WHITE, 0.2).with_alpha(0.5 * pulse));
            canvas.blend(Blend::Alpha);
        }
    }
    if player.aegis {
        for k in 0..SCRAP_PIECES {
            let spin: f32 = world.time * 2.4 + k as f32 * TAU / SCRAP_PIECES as f32;
            let orbit: Vec2 = player.pos + from_angle(spin) * SCRAP_ORBIT;
            canvas.image(art.scrap(world.time, k), orbit, 1.0, Color::WHITE);
        }
    }
    draw_boons(world, canvas, art, pilot);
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
    const INFLOW: usize = 24;
    const RING: usize = 8;
    let player: &Player = &world.players[pilot];
    if player.charge <= 0.0 || !world.players[pilot].alive() {
        return;
    }
    let charge: f32 = player.charge.min(1.0);
    let full: bool = player.charge >= 1.0;
    let color: Color = opaque(player.weapon().color());
    let hot: Color = color.lerp(Color::WHITE, 0.4);
    let time: f32 = world.time;
    let shake: Vec2 = if full {
        Vec2::new((time * 71.0).sin(), (time * 83.0).cos()) * (1.5 * PIXEL)
    } else {
        Vec2::ZERO
    };
    let nose: Vec2 = world.muzzle(pilot) + shake;
    let beat: f32 = if full { 0.5 + 0.5 * (time * 14.0).sin() } else { 0.0 };

    draw_glow(
        canvas,
        art,
        player.pos,
        0.6 + charge * 0.8 + beat * 0.3,
        color.with_alpha(0.08 + 0.16 * charge + 0.12 * beat),
    );
    let drawn: usize = 6 + (charge * (INFLOW - 6) as f32) as usize;
    let speed: f32 = 0.8 + 3.2 * charge;
    for i in 0..drawn {
        let own: f32 = i as f32 * 0.618;
        let fallen: f32 = (time * speed + own).fract();
        let angle: f32 = own * TAU * 7.0;
        let away: f32 = (20.0 + 110.0 * (1.0 - fallen)) * (0.7 + 0.3 * charge);
        let pos: Vec2 = nose + from_angle(angle) * away;
        canvas.image(
            art.anim(Anim::Streak, 0.0, angle + PI),
            pos,
            1.0,
            hot.with_alpha(fallen * (0.4 + 0.6 * charge)),
        );
    }
    let spin: f32 = time * (3.0 + 14.0 * charge);
    let reach: f32 = 46.0 - 26.0 * charge;
    for i in 0..RING {
        let angle: f32 = spin + TAU * i as f32 / RING as f32;
        let pos: Vec2 = nose + from_angle(angle) * reach;
        canvas.image(
            art.anim(Anim::Streak, 0.0, angle + PI / 2.0),
            pos,
            1.0,
            color.with_alpha(0.3 + 0.7 * charge),
        );
    }
    draw_glow(canvas, art, nose, 0.3 + charge * 0.5 + beat * 0.2, color.with_alpha(0.7));
    let star: f32 = 0.15 + 0.3 * charge + 0.08 * beat;
    canvas.image(
        art.anim(Anim::Nova, 0.0, 0.0),
        nose,
        star,
        Color::WHITE.with_alpha(0.6 + 0.4 * charge),
    );
    if full {
        canvas.image(art.looped(Loop::Splash, time, 18.0, pilot), nose, 1.5, hot);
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

fn is_missile(bullet: &Bullet) -> bool {
    bullet.friendly && bullet.weapon == WeaponType::Missiles
}

/// Draws the light a bullet gives off, which for most is all there is to it.
fn draw_bullet(canvas: &mut Canvas, art: &Art, bullet: &Bullet, time: f32) {
    let color: Color = opaque(bullet.color());
    let speed: f32 = bullet.vel.length();
    let dir: Vec2 = bullet.vel.normalise();
    let pulse: f32 = (time * 14.0 + bullet.pos.x * 0.05).sin();

    if bullet.seeks {
        draw_wraith(canvas, art, bullet, time);
        return;
    }
    if !bullet.friendly {
        if speed > TRACER_SPEED {
            canvas.bolt(bullet.pos, dir, 66.0, 2.0 * PIXEL, color);
        } else {
            let scale: f32 = bullet.size / ENEMY_BULLET_SIZE;
            for ghost in 1..3 {
                let behind: Vec2 = bullet.pos - bullet.vel * (0.03 * ghost as f32);
                draw_orb(
                    canvas,
                    art,
                    behind,
                    scale * (0.8 - 0.15 * ghost as f32),
                    color.with_alpha(0.4 / ghost as f32),
                );
            }
            draw_orb(canvas, art, bullet.pos, scale * (0.9 + 0.15 * pulse), color);
        }
        return;
    }

    match bullet.weapon {
        _ if bullet.well => {
            draw_glow(canvas, art, bullet.pos, 2.0, color.with_alpha(0.3));
            canvas.image(
                art.looped(Loop::Accretion, time, 16.0, 0),
                bullet.pos,
                0.7,
                Color::WHITE.with_alpha(0.9),
            );
            canvas.blend(Blend::Alpha);
            canvas.image(art.hole(time), bullet.pos, 0.45, Color::WHITE);
            canvas.blend(Blend::Additive);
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
        _ if bullet.charged => draw_comet(canvas, art, bullet, time),
        WeaponType::Hammer => {
            let side: Vec2 = Vec2::new(-dir.y, dir.x) * (bullet.size * 0.6);
            draw_glow(canvas, art, bullet.pos, 0.6, color.with_alpha(0.4));
            canvas.bolt(bullet.pos, dir, bullet.size * 2.6, bullet.size * 0.9, color);
            canvas.line(bullet.pos - side, bullet.pos + side, 3.0 * PIXEL, Color::WHITE);
        }
        WeaponType::Needle => canvas.bolt(bullet.pos, dir, 30.0, PIXEL * 1.5, color),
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
fn draw_glow(canvas: &mut Canvas, art: &Art, pos: Vec2, scale: f32, color: Color) {
    canvas.sized(&art.glow, pos, GLOW_SIZE * scale, color);
}

/// Draws a ball of energy.
fn draw_orb(canvas: &mut Canvas, art: &Art, pos: Vec2, scale: f32, color: Color) {
    canvas.sized(&art.orb, pos, ORB_SIZE * scale, color);
    canvas.sized(&art.orb, pos, ORB_SIZE * scale * 0.5, Color::rgba(1.0, 1.0, 1.0, 0.9));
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
