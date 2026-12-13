use std::f32::consts::TAU;

use redixel::prelude::{Blend, Color, Layer, Vec2};

use crate::{
    art::Art,
    cards::{draw_plaque, tier_color},
    common::{PIXEL, Rgb, VIEW_SIZE, from_angle, opaque},
    font::Style,
    genesis,
    headline::{self, Headline},
    hud::{DIM, GOLD, GREEN, MENU_SHADE, MID, RED, draw_overlay, draw_rules},
    sector::{Mutation, Sector, Voyage, roman},
    ship::Ship,
    view::{Bounds, Canvas},
};

const TITLE: &str = "AETERNUM";
const MOTTO: &str = "WHERE ETERNITY DIES";
const COLOR: Rgb = (186, 120, 255);

/// When the first letter of the title falls, how far apart the next ones do, when
/// the motto starts, how far apart its letters are, and how long it all takes, in
/// seconds.
const TITLE_START: f32 = 1.0;
const TITLE_STAGGER: f32 = 0.3;
const MOTTO_START: f32 = 4.1;
const MOTTO_STAGGER: f32 = 0.06;
pub const OVERTURE_TIME: f32 = 7.2;

/// How long a briefing stays, in seconds.
pub const BRIEFING_TIME: f32 = 9.0;

/// How dark the battle behind a briefing is.
const BRIEFING_SHADE: f32 = 0.7;

/// How long the screen goes white for once the title is complete, in seconds.
const FLASH_TIME: f32 = 0.5;

const PANEL: Color = Color::rgb(0.006, 0.006, 0.016);
const SIZE: Vec2 = Vec2::new(420.0, 435.0);
const SPACING: f32 = 474.0;
const TOP: f32 = 150.0;

/// How far down a stop's card its picture starts, so that the picture and the
/// words under it sit in the middle of the card.
const STOP_TOP: f32 = 61.0;

/// How big the ships over the ways they were voted for are, against their usual size.
const VOTE_SCALE: f32 = 2.0 / 3.0;

/// How many letters of the title have fallen so far.
pub fn letters_fallen(age: f32) -> usize {
    let fallen: f32 = ((age - TITLE_START) / TITLE_STAGGER).floor() + 1.0;
    (fallen.max(0.0) as usize).min(TITLE.len())
}

/// Draws the way out of known space: light swirling around a black hole big enough
/// for the title to be inside it.
pub fn draw_overture(canvas: &mut Canvas, bounds: Bounds, age: f32, time: f32) {
    const SPECKS: usize = 420;
    const HORIZON: f32 = 318.0;

    let center: Vec2 = VIEW_SIZE / 2.0;
    let gone: f32 = ((age - OVERTURE_TIME + 0.6) / 0.6).clamp(0.0, 1.0);
    let dawn: f32 = (age / 2.5).min(1.0) * (1.0 - gone);
    draw_overlay(canvas, bounds, 1.0 - (1.0 - BRIEFING_SHADE) * gone);

    canvas.layer(headline::LAYER);
    canvas.blend(Blend::Additive);
    for i in 0..SPECKS {
        let own = |factor: f32| -> f32 { (i as f32 * factor).fract() };
        let fallen: f32 = (time * (0.05 + 0.09 * own(0.367)) + own(0.618)).fract();
        let away: f32 = HORIZON + 520.0 * (1.0 - fallen).powi(3);
        let angle: f32 = own(0.7549) * TAU + time * 0.25 + 3.2 * fallen * fallen;
        let shade: Color = opaque(COLOR).lerp(Color::WHITE, (fallen - 0.7).max(0.0) * 2.5);
        let size: f32 = (1.0 + 2.0 * own(0.911)) * PIXEL;
        canvas.square(center + from_angle(angle) * away, size, shade.with_alpha(fallen * dawn));
    }
    canvas.ring(center, HORIZON, opaque(COLOR).with_alpha(dawn * 0.7));
    canvas.blend(Blend::Alpha);

    Headline::new(TITLE, 291.0, Style::Huge, COLOR)
        .paced(TITLE_STAGGER)
        .faded(1.0 - gone)
        .draw(canvas, age - TITLE_START, time);
    if age > MOTTO_START {
        headline::draw_rule(canvas, 399.0, COLOR, 1.0 - gone, age - MOTTO_START);
    }
    let said: usize = ((age - MOTTO_START).max(0.0) / MOTTO_STAGGER) as usize;
    let left: f32 = MID - Style::Small.width(MOTTO) / 2.0;
    let words: &str = &MOTTO[..said.min(MOTTO.len())];
    canvas.text(words, Vec2::new(left, 423.0), Style::Small, Color::WHITE.with_alpha(1.0 - gone));

    let since: f32 = age - (TITLE_START + TITLE_STAGGER * TITLE.len() as f32);
    if (0.0..FLASH_TIME).contains(&since) {
        let white: Color = Color::rgba(0.9, 0.8, 1.0, 0.8 * (1.0 - since / FLASH_TIME));
        canvas.rect(bounds.min, bounds.size(), white);
    }
}

/// Draws what there is to know about the sector just reached. It waits for the
/// player, if not for long.
pub fn draw_briefing(canvas: &mut Canvas, art: &Art, bounds: Bounds, voyage: &Voyage, (age, time): (f32, f32)) {
    const OPENING: f32 = 0.2;
    const ICON: f32 = 132.0;
    const STRIDE: f32 = 147.0;

    let sector: &Sector = &voyage.sector;
    let more: f32 = STRIDE * (sector.rules.len() as f32 - 1.0);
    let full: Vec2 = Vec2::new(630.0, 300.0 + more);
    let accent: Rgb = genesis::accent(sector.seed);
    let color: Color = opaque(accent);
    let open: f32 = (age / OPENING).min(1.0);
    let size: Vec2 = Vec2::new(full.x, (full.y * open / PIXEL).round() * PIXEL);
    let pos: Vec2 = VIEW_SIZE / 2.0 - size / 2.0;
    draw_overlay(canvas, bounds, BRIEFING_SHADE);
    canvas.rect(pos, size, PANEL);
    canvas.frame(pos, size, color);
    if open < 1.0 {
        return;
    }

    let place: String = format!("{}, {}", sector.title(), genesis::name(sector.seed));
    canvas.text_centered(&place, MID, pos.y + 21.0, Style::Fine, color.lerp(Color::WHITE, 0.4));
    canvas.rect(
        pos + Vec2::new(21.0, 42.0),
        Vec2::new(full.x - 42.0, PIXEL),
        color.lerp(Color::BLACK, 0.8),
    );

    let beat: f32 = 0.5 + 0.5 * (time * 5.0).sin();
    let left: f32 = pos.x + 30.0 + ICON + 27.0;
    for (row, rule) in sector.rules.iter().enumerate() {
        let frame: Vec2 = pos + Vec2::new(30.0, 63.0 + STRIDE * row as f32);
        canvas.rect(frame, Vec2::splat(ICON), color.lerp(Color::BLACK, 0.93));
        canvas.frame(frame, Vec2::splat(ICON), color.lerp(Color::BLACK, 0.7 - 0.5 * beat));
        canvas.icon(art.rule(*rule), frame + Vec2::splat(ICON / 2.0), 2.0, Color::WHITE);
        headline::draw_shiny(canvas, rule.name(), Vec2::new(left, frame.y + 9.0), Style::Small, GOLD);
        canvas.text(rule.description(), Vec2::new(left, frame.y + 48.0), Style::Fine, Color::WHITE);
        canvas.text(rule.advice(), Vec2::new(left, frame.y + 72.0), Style::Fine, opaque(GREEN));
    }
    if let Some(mutation) = sector.mutation {
        let red: Color = opaque(RED).lerp(Color::WHITE, 0.3);
        let title: String = mutation_title(mutation, voyage.level(mutation));
        canvas.text(&title, Vec2::new(left, pos.y + more + 165.0), Style::Fine, red);
        canvas.text(
            mutation.description(),
            Vec2::new(left, pos.y + more + 183.0),
            Style::Fine,
            DIM.lerp(Color::WHITE, 0.5),
        );
    }

    canvas.text_centered(
        "CLICK OR ENTER TO START",
        MID,
        pos.y + more + 243.0,
        Style::Fine,
        Color::WHITE.with_alpha(0.4 + 0.6 * beat),
    );
    let left: f32 = (1.0 - age / BRIEFING_TIME).clamp(0.0, 1.0);
    canvas.bar(
        pos + Vec2::new(21.0, more + 273.0),
        Vec2::new(full.x - 42.0, PIXEL),
        left,
        color,
    );
}

/// The top-left corner of a way on.
fn corner(index: usize) -> Vec2 {
    Vec2::new(MID + (index as f32 - 0.5) * SPACING - SIZE.x / 2.0, TOP)
}

/// Which of the two ways on is under `cursor`.
pub fn route_at(cursor: Vec2) -> Option<usize> {
    (0..2).find(|&i: &usize| {
        let offset: Vec2 = cursor - corner(i);
        (0.0..SIZE.x).contains(&offset.x) && (0.0..SIZE.y).contains(&offset.y)
    })
}

/// Draws the two ways on from a sector. `voyage` is how the run got there. Once
/// `waiting` for the rest of the crew to vote, the hint says so; the ship of
/// each one who voted, among `ballots`, sits over the way they voted for.
pub fn draw_routes(
    canvas: &mut Canvas,
    art: &Art,
    bounds: Bounds,
    (routes, voyage): (&[Sector; 2], Option<&Voyage>),
    (selected, waiting, ballots): (usize, bool, &[(Ship, Option<usize>)]),
    (age, time): (f32, f32),
) {
    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("CHOOSE YOUR PATH", 60.0, Style::Medium, COLOR).draw(canvas, age, time);
    for (i, sector) in routes.iter().enumerate() {
        draw_route(canvas, art, sector, voyage, (corner(i), selected == i), time);
    }
    for way in 0..2 {
        let voters: Vec<Ship> = ballots
            .iter()
            .filter(|(_, v): &&(Ship, Option<usize>)| *v == Some(way))
            .map(|(ship, _): &(Ship, Option<usize>)| *ship)
            .collect();
        for (k, ship) in voters.into_iter().enumerate() {
            let spot: Vec2 = corner(way) + Vec2::new(30.0 + k as f32 * 39.0, -21.0);
            canvas.image(art.ship(ship, -std::f32::consts::FRAC_PI_2), spot, VOTE_SCALE, Color::WHITE);
        }
    }
    if waiting {
        canvas.text_centered("WAITING FOR THE CREW...", MID, 660.0, Style::Fine, opaque(GOLD));
    } else {
        canvas.text_centered("A AND D, THEN ENTER, OR CLICK", MID, 660.0, Style::Fine, DIM);
    }
}

fn draw_route(
    canvas: &mut Canvas,
    art: &Art,
    sector: &Sector,
    voyage: Option<&Voyage>,
    (pos, lit): (Vec2, bool),
    time: f32,
) {
    if sector.stopover {
        draw_stopover(canvas, art, sector, (pos, lit), time);
        return;
    }
    let accent: Rgb = genesis::accent(sector.seed);
    let (color, prize): (Color, Color) = (opaque(accent), opaque(tier_color(sector.prize, time)));
    let middle: f32 = pos.x + SIZE.x / 2.0;
    let gate: Vec2 = Vec2::new(middle, pos.y + 111.0);

    canvas.rect(pos, SIZE, PANEL);
    for band in 0..14 {
        let fade: f32 = (1.0 - band as f32 / 14.0).powi(2) * if lit { 0.2 } else { 0.08 };
        let down: Vec2 = Vec2::Y * (band as f32 * 15.0);
        canvas.rect(pos + down, Vec2::new(SIZE.x, 15.0), color.with_alpha(fade));
    }
    canvas.frame(
        pos,
        SIZE,
        if lit {
            Color::WHITE
        } else {
            color.lerp(Color::BLACK, 0.7)
        },
    );

    canvas.blend(Blend::Additive);
    canvas.halo_in(
        &art.glow,
        gate,
        (260.0, gate.y - pos.y - 3.0 * PIXEL),
        color.with_alpha(if lit { 0.7 } else { 0.3 }),
        (time, middle),
    );
    let pace: f32 = if lit { 2.0 } else { 0.6 };
    let shade: Color = if lit { color } else { color.lerp(Color::BLACK, 0.6) };
    canvas.sized(art.portal(time * pace), gate, 150.0, shade);
    canvas.blend(Blend::Alpha);
    canvas.layer(Layer::UI);

    let name: String = genesis::name(sector.seed);
    let dim: Color = DIM.lerp(Color::WHITE, if lit { 0.6 } else { 0.25 });
    canvas.text_centered(&sector.title(), middle, pos.y + 210.0, Style::Fine, dim);
    let left: f32 = middle - Style::Small.width(&name) / 2.0;
    headline::draw_shiny(canvas, &name, Vec2::new(left, pos.y + 228.0), Style::Small, accent);
    canvas.rect(
        Vec2::new(middle - 45.0, pos.y + 258.0),
        Vec2::new(90.0, PIXEL),
        color.lerp(Color::BLACK, 0.6),
    );

    draw_rules(canvas, art, &sector.rules, Vec2::new(middle, pos.y + 276.0), color);
    for (line, rule) in sector.rules.iter().enumerate() {
        let y: f32 = pos.y + 303.0 + line as f32 * 18.0;
        canvas.text_centered(rule.description(), middle, y, Style::Fine, dim);
    }
    let under: f32 = pos.y + 321.0 + 15.0 * sector.rules.len() as f32;
    if let Some(mutation) = sector.mutation {
        let level: u32 = voyage.map_or(0, |v: &Voyage| v.level(mutation)) + 1;
        let title: String = mutation_title(mutation, level);
        canvas.text_centered(&title, middle, under, Style::Fine, opaque(RED).lerp(Color::WHITE, 0.3));
        canvas.text_centered(mutation.description(), middle, under + 18.0, Style::Fine, dim);
    }

    let words: String = format!("ITS BOSS DROPS A {} CARD", sector.prize.name());
    canvas.text_centered(&words, middle, pos.y + 396.0, Style::Fine, prize);
    if let Some(stop) = sector.stop {
        let color: Color = opaque(stop.color());
        let below: f32 = pos.y + SIZE.y;
        let name: String = format!("STOPS AT THE {}", stop.name());
        let widest: f32 = Style::Fine.width(&name).max(Style::Fine.width(stop.description()));
        let icon: Vec2 = Vec2::new(middle - widest / 2.0 - 30.0, below + 27.0);
        canvas.image(art.stop(stop, time, lit), icon, 0.5, Color::WHITE);
        canvas.text_centered(&name, middle, below + 12.0, Style::Fine, color);
        canvas.text_centered(
            stop.description(),
            middle,
            below + 30.0,
            Style::Fine,
            color.lerp(Color::WHITE, 0.4),
        );
    }
    draw_plaque(canvas, sector.prize, Vec2::new(middle, pos.y), prize);
}

/// Draws a stop between two sectors of the campaign: what it is and what it
/// does.
fn draw_stopover(canvas: &mut Canvas, art: &Art, sector: &Sector, (pos, lit): (Vec2, bool), time: f32) {
    let Some(stop) = sector.stop else { return };
    let color: Color = opaque(stop.color());
    let middle: f32 = pos.x + SIZE.x / 2.0;
    let gate: Vec2 = Vec2::new(middle, pos.y + STOP_TOP + 96.0);

    canvas.rect(pos, SIZE, PANEL);
    canvas.frame(
        pos,
        SIZE,
        if lit {
            Color::WHITE
        } else {
            color.lerp(Color::BLACK, 0.7)
        },
    );
    canvas.blend(Blend::Additive);
    canvas.halo_in(
        &art.glow,
        gate,
        (290.0, gate.y - pos.y - 3.0 * PIXEL),
        color.with_alpha(if lit { 0.6 } else { 0.25 }),
        (time, middle),
    );
    canvas.blend(Blend::Alpha);
    canvas.layer(Layer::UI);
    let bob: f32 = if lit { (time * 2.5).sin() * 4.0 } else { 0.0 };
    let tint: Color = if lit { Color::WHITE } else { Color::rgb(0.55, 0.55, 0.6) };
    canvas.image(art.stop(stop, time, lit), gate + Vec2::Y * bob, 2.0, tint);

    let dim: Color = DIM.lerp(Color::WHITE, if lit { 0.6 } else { 0.25 });
    canvas.text_centered(
        &format!("ON TO SECTOR {}", roman(sector.number)),
        middle,
        pos.y + STOP_TOP + 206.0,
        Style::Fine,
        dim,
    );
    let left: f32 = middle - Style::Medium.width(stop.name()) / 2.0;
    headline::draw_shiny(
        canvas,
        stop.name(),
        Vec2::new(left, pos.y + STOP_TOP + 236.0),
        Style::Medium,
        stop.color(),
    );
    canvas.text_centered(stop.description(), middle, pos.y + STOP_TOP + 302.0, Style::Fine, Color::WHITE);
}

/// What a mutation is called, so many times over.
fn mutation_title(mutation: Mutation, level: u32) -> String {
    if level > 1 {
        format!("MUTATION: {} {}", mutation.name(), roman(level))
    } else {
        format!("MUTATION: {}", mutation.name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{common::Rng, sector::Rule};

    #[test]
    fn the_title_falls_letter_by_letter_before_the_motto() {
        assert_eq!(letters_fallen(0.0), 0);
        assert_eq!(letters_fallen(TITLE_START + 0.01), 1);
        assert_eq!(letters_fallen(MOTTO_START), TITLE.len());
        let spoken: f32 = MOTTO_START + MOTTO_STAGGER * MOTTO.len() as f32;
        assert!(spoken < OVERTURE_TIME - 1.0);
    }

    #[test]
    fn both_ways_can_be_pointed_at_and_everything_about_them_fits() {
        for i in 0..2 {
            assert_eq!(route_at(corner(i) + SIZE / 2.0), Some(i));
            assert!(corner(i).x >= 0.0 && corner(i).x + SIZE.x <= VIEW_SIZE.x);
        }
        assert_eq!(route_at(VIEW_SIZE / 2.0), None);

        let fits = |text: &str, style: Style| assert!(style.width(text) < SIZE.x - 18.0, "{text}");
        for rule in Rule::ALL {
            fits(rule.name(), Style::Fine);
            fits(rule.description(), Style::Fine);
            fits(rule.advice(), Style::Fine);
        }
        let mut voyage: Voyage = Voyage::new(Sector::first(&mut Rng::new(1)));
        for mutation in Mutation::ALL {
            voyage.mutations.extend([mutation; 7]);
            fits(mutation.description(), Style::Fine);
            fits(&mutation_title(mutation, voyage.level(mutation) + 1), Style::Fine);
        }
        assert_eq!(mutation_title(Mutation::Frenzy, 8), "MUTATION: FRENZY VIII");
        for seed in 0..400 {
            fits(&genesis::name(seed), Style::Small);
        }
    }
}
