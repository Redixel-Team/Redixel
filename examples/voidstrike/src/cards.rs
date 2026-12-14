use std::f32::consts::{PI, TAU};

use redixel::prelude::{Blend, Color, Layer, Vec2};

use crate::{
    art::{Art, Sprite},
    common::{PIXEL, Rgb, from_angle, opaque},
    deck::{Card, TUNING_CAP, Tier},
    font::Style,
    headline::{self, Headline},
    hud::{DIM, GOLD, GREEN, MENU_SHADE, MID, draw_overlay},
    stop::{REPAIR_SHARE, Ware},
    upgrade::{Info, Loadout, Upgrade, growth},
    view::{Bounds, Canvas, snapped},
    weapon::WeaponType,
};

const INK: Color = Color::rgb(0.006, 0.007, 0.018);

const SIZE: Vec2 = Vec2::new(270.0, 378.0);
const SPACING: f32 = 318.0;
const TOP: f32 = 171.0;

/// How far a card rises while pointed at, how much it grows on every side, and
/// how far the others move out of its way.
const LIFT: f32 = 27.0;
const SWELL: f32 = 6.0;
const ASIDE: f32 = 9.0;

/// How big the square a card's icon is in is, and how many times its size the
/// icon is drawn at, plus one while pointed at.
const BADGE: f32 = 126.0;
const ICON_SCALE: f32 = 3.0;

/// How long the line under a card's name is.
const RULE: f32 = 72.0;

/// Where on a card its description and the figures below it go, and how far apart
/// its lines are.
const WORDS: f32 = 264.0;
const GAIN: f32 = 309.0;
const LINE: f32 = 18.0;

/// How dark the others get meanwhile.
const DIMMED: f32 = 0.5;

/// How hard a card springs up, and how quickly it stops bouncing.
const SPRING: f32 = 320.0;
const DAMPING: f32 = 22.0;
const SPRING_STEP: f32 = 1.0 / 240.0;

/// How close to its place, and how slow, a card has to be to stop there.
const AT_REST: f32 = 0.002;

/// How long light takes to run over a card just pointed at, in seconds.
const GLEAM_TIME: f32 = 0.45;

/// How slanted that light is.
const GLEAM_SLANT: f32 = 0.5;

/// How long a card takes to slide in, and how far behind the last one it is, in
/// seconds.
const RISE_TIME: f32 = 0.45;
const RISE_STAGGER: f32 = 0.1;

/// When the first card turns over, about how far behind it the next one is, and
/// how long that takes, in seconds. Before void cards there is a longer wait.
const FLIP_START: f32 = 1.0;
const FLIP_STAGGER: f32 = 0.28;
const FLIP_TIME: f32 = 0.32;
const HUSH_TIME: f32 = 0.7;

/// How far light spreads from a card, and how wide each lick of it is.
const AURA_REACH: f32 = 45.0;
const LICK: f32 = 2.0 * PIXEL;

/// How much light there is within each share of its reach. It all adds up.
const GLOW: [(f32, f32); 5] = [(1.0, 0.04), (0.8, 0.05), (0.6, 0.06), (0.4, 0.08), (0.22, 0.12)];

/// How long the sparks of a card turning over fly for, in seconds.
const SPARK_TIME: f32 = 0.6;

/// How long the screen flashes as void cards start turning over, in seconds.
const FLASH_TIME: f32 = 0.4;

/// How long a picked card takes to reach the ship, in seconds.
pub const PICK_TIME: f32 = 0.8;

/// How big the pieces of a card left behind are.
const SHARD: f32 = 18.0;

/// How far up a card has sprung, from 0 to about 1, how fast it is going, and
/// for how long it has been pointed at.
#[derive(Clone, Copy, Default)]
struct Hover {
    height: f32,
    speed:  f32,
    since:  f32,
}

/// A hand of cards on the screen. `age` is how long it has been there, `picked`
/// which card was picked and how long ago, all in seconds, and `pointed` the
/// card pointed at.
pub struct Table {
    pub cards:   Vec<Card>,
    pub age:     f32,
    pub picked:  Option<(usize, f32)>,
    pub pointed: Option<usize>,
    cursor:      Option<Vec2>,
    hovers:      Vec<Hover>,
}

impl Table {
    pub fn new(cards: Vec<Card>) -> Self {
        Self {
            age: 0.0,
            picked: None,
            pointed: None,
            cursor: None,
            hovers: vec![Hover::default(); cards.len()],
            cards,
        }
    }

    /// Points at the card under `cursor`, or at `chosen` with the keyboard.
    /// Moving the cursor off the cards points at none.
    pub fn point(&mut self, cursor: Option<Vec2>, chosen: Option<usize>) {
        let under: Option<usize> = cursor.and_then(|pos: Vec2| card_at(pos, self.cards.len()));
        let moved: bool = cursor != std::mem::replace(&mut self.cursor, cursor);
        self.pointed = match chosen {
            Some(card) => Some(card),
            None if moved || self.pointed.is_none() => under,
            None => self.pointed,
        };
    }

    /// Lets the cards move for `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        self.age += dt;
        if let Some((_, since)) = &mut self.picked {
            *since += dt;
            return;
        }

        let pointed: Option<usize> = self.pointed.filter(|_: &usize| self.is_open());
        let steps: usize = (dt / SPRING_STEP).ceil() as usize;
        for (index, hover) in self.hovers.iter_mut().enumerate() {
            let up: bool = pointed == Some(index);
            let goal: f32 = f32::from(up);
            hover.since = if up { hover.since + dt } else { 0.0 };
            for _ in 0..steps {
                let short: f32 = dt / steps as f32;
                hover.speed += ((goal - hover.height) * SPRING - hover.speed * DAMPING) * short;
                hover.height += hover.speed * short;
            }
            if (goal - hover.height).abs() < AT_REST && hover.speed.abs() < AT_REST {
                hover.height = goal;
                hover.speed = 0.0;
            }
        }
    }

    /// A running clock of a card's own, so that no two ever move in step: each
    /// has its own pace, and the same card not always the same.
    fn clock(&self, index: usize, time: f32) -> f32 {
        let pace: f32 = 0.8 + 0.2 * self.turn(index) as f32;
        let own: f32 = hash(self.cards[index].id() + self.deal() * 3);
        time * (pace + 0.09 * own) + own * 60.0
    }

    /// Which way light goes around a card: 1, or -1 for counterclockwise.
    fn spin(&self, index: usize) -> f32 {
        if hash(self.cards[index].id() * 7 + index) < 0.5 {
            -1.0
        } else {
            1.0
        }
    }

    /// How far across a card light has run since it was pointed at, from 0 to 1,
    /// if it still does.
    fn gleam(&self, index: usize) -> Option<f32> {
        let crossed: f32 = self.hovers[index].since / GLEAM_TIME;
        (crossed > 0.0 && crossed < 1.0).then_some(crossed)
    }

    /// Where a card is by now, off its place.
    fn shove(&self, index: usize) -> Vec2 {
        let aside: f32 = self
            .hovers
            .iter()
            .enumerate()
            .map(|(other, hover): (usize, &Hover)| (index as f32 - other as f32).clamp(-1.0, 1.0) * hover.height)
            .sum();
        Vec2::new(aside * ASIDE, -self.hovers[index].height * LIFT)
    }

    /// How much attention the other cards are getting, from 0 to 1.
    fn upstaged(&self, index: usize) -> f32 {
        self.hovers
            .iter()
            .enumerate()
            .filter(|(other, _): &(usize, &Hover)| *other != index)
            .map(|(_, hover): (usize, &Hover)| hover.height)
            .fold(0.0, f32::max)
            .min(1.0)
    }

    /// What sets this hand apart from any other.
    fn deal(&self) -> usize {
        self.cards.iter().map(|card: &Card| card.id()).sum()
    }

    fn is_void(&self, index: usize) -> bool {
        self.cards[index].tier() == Tier::Void
    }

    /// When in the order they are turned over a card's turn is. Void cards are
    /// left for last.
    fn turn(&self, index: usize) -> usize {
        let count: usize = self.cards.len();
        let key = |i: usize| -> (bool, usize) {
            let turn: usize = (i + self.deal()) % count;
            let turn: usize = if self.deal().is_multiple_of(2) {
                turn
            } else {
                count - 1 - turn
            };
            (self.is_void(i), turn)
        };
        (0..count).filter(|&i: &usize| key(i) < key(index)).count()
    }

    /// When a card turns over: never quite as long after the last one, and a
    /// void card only after everyone held their breath.
    fn flip_start(&self, index: usize) -> f32 {
        let waits = |turn: usize| -> f32 { FLIP_STAGGER * (0.65 + 0.8 * hash(self.deal() * 5 + turn)) };
        let hush: f32 = if self.is_void(index) { HUSH_TIME } else { 0.0 };
        FLIP_START + (0..self.turn(index)).map(waits).sum::<f32>() + hush
    }

    /// How far a card has turned over, from 0 to 1.
    fn flip(&self, index: usize) -> f32 {
        ((self.age - self.flip_start(index)) / FLIP_TIME).clamp(0.0, 1.0)
    }

    /// Which cards show their faces.
    pub fn revealed(&self) -> Vec<bool> {
        (0..self.cards.len()).map(|i: usize| self.flip(i) >= 0.5).collect()
    }

    /// When the last card is done turning over.
    fn open_at(&self) -> f32 {
        let last: f32 = (0..self.cards.len())
            .map(|i: usize| self.flip_start(i))
            .fold(0.0, f32::max);
        last + FLIP_TIME
    }

    /// Whether a card can be picked yet.
    pub fn is_open(&self) -> bool {
        self.age >= self.open_at()
    }

    /// Turns all cards over at once.
    pub fn skip(&mut self) {
        self.age = self.age.max(self.open_at());
    }

    /// Whether it is holding its breath before turning a void card over.
    pub fn hushed(&self) -> bool {
        (0..self.cards.len()).any(|i: usize| self.is_void(i) && self.age < self.flip_start(i))
    }
}

/// The top-left corner of a card.
fn corner(index: usize, count: usize) -> Vec2 {
    let column: f32 = index as f32 - (count - 1) as f32 / 2.0;
    Vec2::new(MID + column * SPACING - SIZE.x / 2.0, TOP)
}

/// Which of `count` cards is under `cursor`.
pub fn card_at(cursor: Vec2, count: usize) -> Option<usize> {
    (0..count).find(|&i: &usize| {
        let offset: Vec2 = cursor - corner(i, count);
        (0.0..SIZE.x).contains(&offset.x) && (0.0..SIZE.y).contains(&offset.y)
    })
}

/// A color that drifts between violet, magenta, blue and cyan.
fn prism(time: f32) -> Rgb {
    let wave = |shift: f32, low: f32, high: f32| -> u8 {
        (low + (high - low) * (0.5 + 0.5 * (time * TAU + shift).sin())) as u8
    };
    (wave(0.0, 90.0, 255.0), wave(2.4, 60.0, 190.0), wave(4.0, 220.0, 255.0))
}

/// The color of a tier, which for void ones drifts with `time`.
pub fn tier_color(tier: Tier, time: f32) -> Rgb {
    match tier {
        Tier::Steel => (150, 185, 225),
        Tier::Solar => (255, 200, 80),
        Tier::Void => prism(time * 0.35),
    }
}

/// A number in `[0, 1)`, always the same for a given `seed`.
fn hash(seed: usize) -> f32 {
    ((seed as f32 * 12.9898).sin() * 43758.547).fract().abs()
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// How big a card is drawn.
pub const CARD_SIZE: Vec2 = SIZE;

/// Draws what a merchant sells face up from `pos`, raised as far as `raised`
/// from 0 to 1: a card as it is dealt, or a repair as a card of its own.
pub fn draw_ware(canvas: &mut Canvas, art: &Art, loadout: &Loadout, ware: Ware, pos: Vec2, (raised, time): (f32, f32)) {
    let face: Face = match ware {
        Ware::Card(card) => Face::new(card, art, loadout),
        Ware::Repair => Face {
            description: format!("MENDS {}% OF THE HULL", (REPAIR_SHARE * 100.0).round() as u32),
            ..Face::new(Card::Repair, art, loadout)
        },
    };
    let color: Color = opaque(tier_color(face.tier, time));
    draw_face(canvas, &face, (snapped(pos), SIZE), color, (true, raised), time);
}

/// What a card says and shows. Some show two things.
struct Face<'a> {
    tier:        Tier,
    icons:       Vec<&'a Sprite>,
    name:        &'static str,
    label:       &'static str,
    color:       Rgb,
    description: String,
    gain:        Option<String>,
    ranks:       (u32, u32),
}

impl<'a> Face<'a> {
    fn new(card: Card, art: &'a Art, loadout: &Loadout) -> Self {
        let tier: Tier = card.tier();
        let about = |weapon: WeaponType, icons: Vec<&'a Sprite>, name: &'static str, description: String| -> Self {
            Self {
                tier,
                icons,
                name,
                label: weapon.name(),
                color: weapon.color(),
                description,
                gain: None,
                ranks: (0, 1),
            }
        };

        match card {
            Card::Repair => Self {
                label: "HULL",
                color: GREEN,
                ..about(WeaponType::Pulse, vec![&art.repair], "REPAIR", "REPAIRS HALF THE HULL".into())
            },
            Card::Tune(weapon, tuning) => {
                let (name, description, what, each): (&str, &str, &str, u32) = tuning.about(weapon);
                let rank: u32 = loadout.tuned(weapon, tuning);
                Self {
                    gain: Some(growth(what, rank, each, "%")),
                    ranks: (rank, TUNING_CAP),
                    ..about(weapon, vec![art.tuning(weapon, tuning)], name, description.into())
                }
            }
            Card::Fusion(upgrade) => {
                let info: Info = upgrade.info();
                let weapon: WeaponType = upgrade.weapon().unwrap_or(WeaponType::Pulse);
                about(weapon, vec![art.icon(upgrade)], info.name, info.description.into())
            }
            Card::Ascension(ascent) => {
                let (name, description, _): (&str, &str, &str) = ascent.about();
                Self {
                    label: "ASCENSION",
                    color: GOLD,
                    gain: Some(loadout.ascent_gain(ascent)),
                    ..about(WeaponType::Pulse, vec![art.ascent(ascent)], name, description.into())
                }
            }
            Card::Ability(trick) => {
                let info: Info = trick.info();
                Self {
                    label: info.group.name(),
                    color: info.group.color(),
                    ..about(WeaponType::Pulse, vec![art.icon(trick)], info.name, info.description.into())
                }
            }
            Card::Mastery(weapon) => {
                let [first, second]: [Upgrade; 2] = weapon.fusions();
                let description: String = format!("{} AND {}, BOTH AT ONCE", first.info().name, second.info().name);
                about(weapon, vec![art.icon(first), art.icon(second)], "MASTERY", description)
            }
        }
    }

    /// Draws its icons side by side around `center`, `scale` times their size
    /// and `narrow` times as wide.
    fn draw_icons(&self, canvas: &mut Canvas, center: Vec2, (scale, narrow): (f32, f32), tint: Color) {
        let count: f32 = self.icons.len() as f32;
        let scale: f32 = if count > 1.0 { scale.min(4.0) * 0.5 } else { scale };
        for (i, icon) in self.icons.iter().enumerate() {
            let size: Vec2 = Vec2::new(icon.size.x * scale * narrow, icon.size.y * scale);
            let aside: f32 = (i as f32 - (count - 1.0) / 2.0) * (icon.size.x * scale + 2.0 * PIXEL) * narrow;
            canvas.image_at(icon, snapped((center + Vec2::X * aside - size / 2.0) * 2.0) / 2.0, size, tint);
        }
    }
}

/// Draws the cards. `ship` is where on the screen a picked one goes, and `time`
/// any running clock.
pub fn draw_table(
    canvas: &mut Canvas,
    art: &Art,
    bounds: Bounds,
    loadout: &Loadout,
    table: &Table,
    ship: Vec2,
    time: f32,
) {
    let count: usize = table.cards.len();
    let gone: f32 = table
        .picked
        .map_or(0.0, |(_, t): (usize, f32)| (t / PICK_TIME).min(1.0));
    draw_overlay(canvas, bounds, MENU_SHADE * (1.0 - gone * gone));

    for (index, card) in table.cards.iter().enumerate() {
        let color: Rgb = tier_color(card.tier(), time);
        let face: Face = Face::new(*card, art, loadout);
        let spot: Vec2 = corner(index, count) + table.shove(index);
        match table.picked {
            Some((picked, t)) if picked == index => draw_picked(canvas, &face, spot, (ship, t), color),
            Some((_, t)) => draw_crumbling(canvas, index, spot, t, color),
            None => draw_card(canvas, table, &face, index, time),
        }
    }
    draw_reveal(canvas, bounds, table, time);

    if table.is_open() && table.picked.is_none() {
        let color: Rgb = loadout.ship.stats().color;
        Headline::new("CHOOSE ONE", 69.0, Style::Medium, color).draw(canvas, table.age - table.open_at(), time);
        canvas.text_centered("CLICK ONE, OR PRESS 1, 2 OR 3", MID, 609.0, Style::Fine, DIM);
    }
}

/// Draws one card, wherever it is on its way in and however far turned over.
fn draw_card(canvas: &mut Canvas, table: &Table, face: &Face, index: usize, time: f32) {
    let tier: Tier = face.tier;
    let own: f32 = table.clock(index, time);
    let color: Color = opaque(tier_color(tier, own));
    let risen: f32 = ease_out(((table.age - RISE_STAGGER * table.turn(index) as f32) / RISE_TIME).clamp(0.0, 1.0));
    let flip: f32 = table.flip(index);
    let breath: f32 = ((table.age - RISE_TIME) / (table.flip_start(index) - RISE_TIME)).clamp(0.0, 1.0);
    let hover: Hover = table.hovers[index];
    let raised: f32 = hover.height.clamp(0.0, 1.0);

    let held: f32 = if tier == Tier::Void && flip < 0.5 {
        breath * breath
    } else {
        0.0
    };
    let tremble: Vec2 = Vec2::new((own * 71.0).sin(), (own * 83.0).cos()) * (held * 6.0);
    let settled: f32 = ((table.age - table.open_at()) * 2.0).clamp(0.0, 1.0);
    let sway: Vec2 = Vec2::new((own * 0.9).sin() * 0.6, (own * 1.7).sin() + (own * 0.63).cos() * 0.8);
    let drift: Vec2 = sway * (PIXEL * settled);
    let narrow: f32 = (flip * PI).cos().abs();
    let swell: Vec2 = Vec2::splat((hover.height * SWELL / PIXEL).round().max(0.0) * PIXEL);
    let size: Vec2 = Vec2::new((SIZE.x * narrow).max(2.0 * PIXEL), SIZE.y) + swell * 2.0;
    let rest: Vec2 = corner(index, table.cards.len());
    let middle: Vec2 = rest + SIZE / 2.0 + Vec2::Y * ((1.0 - risen) * 640.0);
    let pos: Vec2 = snapped(middle + table.shove(index) + drift + tremble - size / 2.0);

    let dim: f32 = table.upstaged(index);
    let shine: f32 = if flip < 0.5 {
        breath
    } else {
        0.65 * (1.0 - dim * 0.7) + raised * 0.7
    };
    canvas.layer(headline::LAYER);
    canvas.blend(Blend::Additive);
    draw_aura(canvas, tier, (pos, size), (shine, table.spin(index)), own);
    if tier == Tier::Solar && raised > 0.0 {
        draw_loops(canvas, (pos, size), (raised, table.cards[index].id()), own);
    }
    if raised > 0.0 {
        draw_updraft(canvas, rest, color, (raised, index), own);
    }
    canvas.blend(Blend::Alpha);
    canvas.layer(Layer::UI);

    if flip < 0.5 {
        draw_back(canvas, pos, size, color, breath);
        return;
    }
    draw_face(canvas, face, (pos, size), color, (flip >= 1.0, raised), own);
    if flip < 1.0 {
        return;
    }

    draw_finish(canvas, tier, (pos, size), index, own);
    if let Some(crossed) = table.gleam(index) {
        let x: f32 = crossed * (size.x + size.y * GLEAM_SLANT);
        draw_gleam(canvas, (pos, size), x, Color::rgba(1.0, 1.0, 1.0, 0.16));
    }
    let key: Color = DIM.lerp(Color::WHITE, raised);
    canvas.text_centered(
        &format!("{}", index + 1),
        pos.x + size.x / 2.0,
        pos.y + size.y - 27.0,
        Style::Fine,
        key,
    );
    for edge in 1..=2 {
        let out: Vec2 = Vec2::splat(edge as f32 * PIXEL);
        canvas.frame(pos - out, size + out * 2.0, Color::WHITE.with_alpha(raised / edge as f32));
    }
    canvas.rect(pos, size, Color::BLACK.with_alpha(dim * DIMMED));
    draw_plaque(
        canvas,
        tier,
        Vec2::new(pos.x + size.x / 2.0, pos.y),
        color.lerp(Color::BLACK, dim * DIMMED),
    );
}

/// One side of a card's aura.
///
/// - `start`, `along`: the corner it begins at, and which way it goes from there.
/// - `out`: which way its light spreads.
/// - `length`: how long it is.
/// - `around`: how far around the card it begins, and whether it goes on that
///   way, at 1, or back, at -1.
struct Side {
    start:  Vec2,
    along:  Vec2,
    out:    Vec2,
    length: f32,
    around: (f32, f32),
}

/// Draws the living light around a card: a slow glint going around steel, waves
/// climbing to the top as if the sun rose, and a many-colored swirl, either way
/// around, out of the void.
fn draw_aura(canvas: &mut Canvas, tier: Tier, (pos, size): (Vec2, Vec2), (strength, spin): (f32, f32), time: f32) {
    let whole: f32 = 2.0 * (size.x + size.y);
    let sides: [Side; 4] = [
        Side {
            start:  pos,
            along:  Vec2::X,
            out:    Vec2::ZERO - Vec2::Y,
            length: size.x,
            around: (0.0, 1.0),
        },
        Side {
            start:  pos + Vec2::X * size.x,
            along:  Vec2::Y,
            out:    Vec2::X,
            length: size.y,
            around: (size.x, 1.0),
        },
        Side {
            start:  pos + Vec2::Y * size.y,
            along:  Vec2::X,
            out:    Vec2::Y,
            length: size.x,
            around: (2.0 * size.x + size.y, -1.0),
        },
        Side {
            start:  pos,
            along:  Vec2::Y,
            out:    Vec2::ZERO - Vec2::X,
            length: size.y,
            around: (whole, -1.0),
        },
    ];

    let hue = |round: f32| -> Color {
        match tier {
            Tier::Void => opaque(prism(time * 0.35 + round * spin)),
            Tier::Solar => {
                opaque(tier_color(tier, time)).lerp(Color::rgb(1.0, 0.3, 0.02), 0.7 - 0.6 * daylight(round, time))
            }
            Tier::Steel => opaque(tier_color(tier, time)),
        }
    };
    let reach = |side: &Side, at: f32| -> f32 {
        lick(tier, spin * (side.around.0 + side.around.1 * at) / whole, time) * strength * AURA_REACH
    };
    let faint: f32 = strength.min(1.0);

    for side in &sides {
        let mut at: f32 = 0.0;
        while at < side.length {
            let color: Color = hue((side.around.0 + side.around.1 * at) / whole);
            let wide: f32 = LICK.min(side.length - at);
            for (share, alpha) in GLOW {
                let height: f32 = (reach(side, at) * share / PIXEL).round() * PIXEL;
                if height > 0.0 {
                    let spot: Vec2 = side.start + side.along * at + side.out.min(Vec2::ZERO) * height;
                    canvas.rect(
                        spot,
                        side.along * wide + side.out.abs() * height,
                        color.with_alpha(alpha * faint),
                    );
                }
            }
            at += LICK;
        }
    }

    for (flat, upright) in [(0, 1), (0, 3), (2, 1), (2, 3)] {
        let (flat, upright): (&Side, &Side) = (&sides[flat], &sides[upright]);
        let corner: Vec2 = Vec2::new(upright.start.x, flat.start.y);
        let (along, down): (f32, f32) = (corner.x - flat.start.x, corner.y - upright.start.y);
        let heights: (f32, f32) = (reach(flat, along), reach(upright, down));
        let color: Color = hue((flat.around.0 + flat.around.1 * along) / whole);
        let out: Vec2 = upright.out + flat.out;

        let cells: i32 = (heights.0.max(heights.1) / PIXEL).ceil() as i32;
        for cell in 0..cells * cells {
            let gap: Vec2 = Vec2::new((cell % cells) as f32 + 0.5, (cell / cells) as f32 + 0.5) * PIXEL;
            let alpha: f32 = corner_glow(gap, heights) * faint;
            if alpha > 0.0 {
                let center: Vec2 = corner + Vec2::new(gap.x * out.x, gap.y * out.y);
                canvas.rect(center - Vec2::splat(PIXEL / 2.0), Vec2::splat(PIXEL), color.with_alpha(alpha));
            }
        }
    }
}

/// How bright it is `gap` away from a corner of a card, where the light over the
/// side above it reaches as far as the first of `heights` and the one beside it
/// as far as the second.
fn corner_glow(gap: Vec2, (above, beside): (f32, f32)) -> f32 {
    let turned: f32 = gap.x.atan2(gap.y) / (PI / 2.0);
    let height: f32 = above + (beside - above) * turned;
    GLOW.into_iter()
        .filter(|(share, _): &(f32, f32)| gap.length() < height * share)
        .map(|(_, alpha): (f32, f32)| alpha)
        .sum()
}

/// How brightly the sun rises at a spot `round` a card, in turns from its
/// top-left corner, from 0 to 1. Its light climbs both sides from the middle of
/// the bottom, fading as it gets to the top.
fn daylight(round: f32, time: f32) -> f32 {
    const NADIR: f32 = (1.5 * SIZE.x + SIZE.y) / (2.0 * (SIZE.x + SIZE.y));
    const WAVES: f32 = 2.0;

    let climbed: f32 = 1.0 - 2.0 * ((round.abs() - NADIR).rem_euclid(1.0) - 0.5).abs();
    let crest: f32 = (0.5 + 0.5 * ((climbed * WAVES - time * 0.55) * TAU / 2.0).sin()).powi(4);
    crest * (0.55 + 0.45 * climbed)
}

/// Draws the loops of plasma that leap off the edges of a solar card while it is
/// pointed at.
fn draw_loops(canvas: &mut Canvas, (pos, size): (Vec2, Vec2), (raised, own): (f32, usize), time: f32) {
    const LOOPS: usize = 7;
    const DOTS: usize = 18;

    for arc in 0..LOOPS {
        let beat: f32 = time * (0.5 + 0.35 * hash(arc * 7 + own)) + hash(arc * 13 + own);
        let (life, born): (f32, usize) = (beat.fract(), beat as usize * 17 + arc * 5 + own);
        let wide: f32 = 54.0 + 60.0 * hash(born * 3);
        let (along, out, edge, length): (Vec2, Vec2, Vec2, f32) = match born % 4 {
            0 => (Vec2::X, Vec2::ZERO - Vec2::Y, pos, size.x),
            1 => (Vec2::Y, Vec2::X, pos + Vec2::X * size.x, size.y),
            2 => (Vec2::X, Vec2::Y, pos + Vec2::Y * size.y, size.x),
            _ => (Vec2::Y, Vec2::ZERO - Vec2::X, pos, size.y),
        };
        let foot: Vec2 = edge + along * ((length - wide) * hash(born * 11));
        let height: f32 = wide * 0.62 * ease_out(life.min(0.6) / 0.6);
        let bright: f32 = (life * PI).sin() * raised;

        for dot in 0..DOTS {
            let way: f32 = dot as f32 / (DOTS - 1) as f32;
            let spot: Vec2 = foot + along * (wide * way) + out * ((way * PI).sin() * height);
            let hot: f32 = 1.0 - ((way - (time * 1.4 + arc as f32 * 0.3).fract()).abs() * 4.0).min(1.0);
            let color: Color = Color::rgb(1.0, 0.42, 0.06).lerp(Color::rgb(1.0, 0.95, 0.7), hot);
            canvas.square(spot, (1.0 + 1.5 * hot) * PIXEL, color.with_alpha(bright * (0.45 + 0.55 * hot)));
        }
    }
}

/// How high light licks at a spot `round` the card, in turns, mostly from 0 to 1.
fn lick(tier: Tier, round: f32, time: f32) -> f32 {
    let wave = |turns: f32, pace: f32| -> f32 { ((round * turns - time * pace) * TAU).sin() };

    match tier {
        Tier::Steel => {
            let breath: f32 = 0.42 + 0.14 * (time * 2.0).sin();
            let glint = |shift: f32| -> f32 {
                let off: f32 = (round - time * 0.2 + shift + 0.5).rem_euclid(1.0) - 0.5;
                let near: f32 = (1.0 - off.abs() / 0.13).max(0.0);
                near * near * (3.0 - 2.0 * near)
            };
            breath + 0.06 * wave(8.0, 0.25) + glint(0.0).max(glint(0.5)) * 0.75
        }
        Tier::Solar => 0.36 + 0.07 * (time * 1.7).sin() + 0.07 * wave(6.0, 0.3) + 0.6 * daylight(round, time),
        Tier::Void => {
            let pulse: f32 = 1.0 + 0.18 * (time * 2.6).sin();
            let swirl: f32 = 0.5 + 0.3 * wave(5.0, 0.55) + 0.2 * wave(13.0, -0.8) + 0.14 * wave(29.0, 1.1);
            pulse * (0.28 + 0.75 * swirl.max(0.0))
        }
    }
}

/// Draws the plaque on a card's upper edge that says what tier it is.
pub fn draw_plaque(canvas: &mut Canvas, tier: Tier, middle: Vec2, color: Color) {
    const PLAQUE: Vec2 = Vec2::new(78.0, 22.5);

    let corner: Vec2 = snapped(middle - PLAQUE / 2.0);
    canvas.rect(corner - Vec2::splat(PIXEL), PLAQUE + Vec2::splat(2.0 * PIXEL), INK);
    let plate: Color = if tier == Tier::Void {
        color.lerp(Color::BLACK, 0.55)
    } else {
        color
    };
    canvas.rect(corner, PLAQUE, plate);
    canvas.frame(corner, PLAQUE, color);
    canvas.rect(
        corner + Vec2::Y * (PLAQUE.y - 2.0 * PIXEL),
        Vec2::new(PLAQUE.x, 2.0 * PIXEL),
        color.lerp(Color::BLACK, 0.45),
    );
    let ink: Color = if tier == Tier::Void { Color::WHITE } else { INK };
    canvas.text_centered(tier.name(), corner.x + PLAQUE.x / 2.0, corner.y + 4.5, Style::Fine, ink);
}

/// Draws what keeps a card up in the air: light under it, and sparks it draws
/// up with it.
fn draw_updraft(canvas: &mut Canvas, rest: Vec2, color: Color, (raised, index): (f32, usize), time: f32) {
    const STRIPS: usize = 7;
    const SPARKS: usize = 16;

    let foot: Vec2 = rest + Vec2::new(SIZE.x / 2.0, SIZE.y + 9.0);
    for strip in 0..STRIPS {
        let wide: f32 = SIZE.x * (0.85 - 0.11 * strip as f32) * (0.4 + 0.6 * raised);
        let pos: Vec2 = foot + Vec2::new(-wide / 2.0, strip as f32 * PIXEL);
        canvas.rect(pos, Vec2::new(wide, PIXEL), color.with_alpha(0.5 * raised));
    }
    for i in 0..SPARKS {
        let life: f32 = (time * (0.5 + 0.5 * hash(i * 3 + index)) + hash(i + index * 41)).fract();
        let side: f32 = if i % 2 == 0 { -1.0 } else { 1.0 };
        let sway: f32 = (time * 3.0 + i as f32).sin() * 6.0;
        let x: f32 = side * (SIZE.x / 2.0 + 15.0 + 33.0 * hash(i * 7)) + sway;
        let spot: Vec2 = foot + Vec2::new(x, -life * SIZE.y * 1.05);
        canvas.square(spot, 3.0 * PIXEL * (1.0 - life), color.with_alpha((1.0 - life) * raised));
    }
}

/// Draws a slanted band of light `crossed` units into a card.
fn draw_gleam(canvas: &mut Canvas, (pos, size): (Vec2, Vec2), crossed: f32, color: Color) {
    const ROW: f32 = 4.0 * PIXEL;

    let mut y: f32 = 0.0;
    while y < size.y {
        let x: f32 = crossed - y * GLEAM_SLANT;
        let (from, to): (f32, f32) = (x.clamp(0.0, size.x), (x + 36.0).clamp(0.0, size.x));
        if to > from {
            canvas.rect(pos + Vec2::new(from, y), Vec2::new(to - from, ROW.min(size.y - y)), color);
        }
        y += ROW;
    }
}

/// Draws the back of a card, its rim lighting up with `glow`.
fn draw_back(canvas: &mut Canvas, pos: Vec2, size: Vec2, color: Color, glow: f32) {
    let rim: Color = color.lerp(Color::BLACK, 0.85 - 0.85 * glow);
    let inset: Vec2 = Vec2::splat(12.0);
    canvas.rect(pos, size, INK);
    canvas.frame(pos, size, rim);
    if size.x < 60.0 {
        return;
    }

    canvas.frame(pos + inset, size - inset * 2.0, rim.lerp(Color::BLACK, 0.6));
    let center: Vec2 = pos + size / 2.0;
    let narrow: f32 = size.x / SIZE.x;
    for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let pip: Vec2 = center + Vec2::new(x * (size.x / 2.0 - 30.0 * narrow), y * (size.y / 2.0 - 30.0));
        canvas.square(pip, 4.0 * PIXEL, rim.lerp(Color::BLACK, 0.3));
    }
    for i in 0..16 {
        let dir: Vec2 = from_angle(glow * 3.0 + TAU * i as f32 / 16.0);
        let dot: Vec2 = center + Vec2::new(dir.x * 108.0 * narrow, dir.y * 108.0);
        canvas.square(dot, 2.0 * PIXEL, rim.lerp(Color::BLACK, 0.5 - 0.5 * glow));
    }
    for (reach, shade) in [(87.0, 0.75), (60.0, 0.45), (30.0, 0.1)] {
        let half: f32 = reach * narrow;
        let tone: Color = rim.lerp(Color::BLACK, shade);
        for row in 0..(reach / PIXEL) as i32 {
            let wide: f32 = half * (1.0 - row as f32 * PIXEL / reach);
            for y in [center.y + row as f32 * PIXEL, center.y - (row + 1) as f32 * PIXEL] {
                canvas.rect(Vec2::new(center.x - wide, y), Vec2::new(wide * 2.0, PIXEL), tone);
            }
        }
    }
}

/// The lines of a description: as few as fit, and about as long as each other.
fn lines(text: &str) -> Vec<String> {
    let mut width: f32 = SIZE.x - 36.0;
    let fewest: usize = Style::Fine.wrap(text, width).len();
    while Style::Fine.wrap(text, width - LINE).len() == fewest && width > LINE {
        width -= LINE;
    }
    Style::Fine.wrap(text, width)
}

/// Draws the front of a card. Its words only show once it is fully turned, and
/// the more it is `raised` the more its icon stands out.
fn draw_face(
    canvas: &mut Canvas,
    face: &Face,
    (pos, size): (Vec2, Vec2),
    color: Color,
    (readable, raised): (bool, f32),
    time: f32,
) {
    const BANDS: usize = 12;

    let narrow: f32 = (size.x / SIZE.x).min(1.0);
    let middle: f32 = pos.x + size.x / 2.0;
    let accent: Color = opaque(face.color);
    let bright: f32 = 0.16 + 0.14 * raised;

    canvas.rect(pos, size, INK);
    for band in 0..BANDS {
        let down: Vec2 = Vec2::Y * (band as f32 * 15.0);
        let fade: f32 = bright * (1.0 - band as f32 / BANDS as f32).powi(2);
        canvas.rect(pos + down, Vec2::new(size.x, 15.0), color.with_alpha(fade));
    }
    canvas.frame(pos, size, color);
    canvas.frame(
        pos + Vec2::splat(2.0 * PIXEL),
        size - Vec2::splat(4.0 * PIXEL),
        color.lerp(Color::BLACK, 0.6),
    );

    let scale: f32 = ICON_SCALE + raised;
    let badge: Vec2 = Vec2::new(BADGE * narrow, BADGE) + Vec2::splat(2.0 * PIXEL * raised.round());
    let bob: Vec2 = Vec2::Y * ((time * 5.0).sin() * PIXEL * raised);
    let heart: Vec2 = Vec2::new(middle, pos.y + 99.0);
    canvas.rect(heart - badge / 2.0, badge, accent.lerp(Color::BLACK, 0.93 - 0.08 * raised));
    canvas.frame(heart - badge / 2.0, badge, accent.lerp(Color::BLACK, 0.5 - 0.5 * raised));
    face.draw_icons(canvas, heart + bob, (scale, narrow), accent.lerp(Color::WHITE, raised * 0.35));
    if !readable {
        return;
    }

    canvas.text_centered(face.label, middle, pos.y + 183.0, Style::Fine, accent);
    canvas.text_centered(face.name, middle, pos.y + 207.0, Style::Small, Color::WHITE);
    canvas.rect(
        Vec2::new(middle - RULE / 2.0, pos.y + 246.0),
        Vec2::new(RULE, PIXEL),
        accent.lerp(Color::BLACK, 0.6 - 0.4 * raised),
    );

    for (line, words) in lines(&face.description).iter().enumerate() {
        canvas.text_centered(
            words,
            middle,
            pos.y + WORDS + line as f32 * LINE,
            Style::Fine,
            Color::rgb(0.5, 0.53, 0.62).lerp(Color::WHITE, raised * 0.5),
        );
    }
    if let Some(gain) = &face.gain {
        canvas.text_centered(gain, middle, pos.y + GAIN, Style::Fine, opaque(GOLD));
    }

    let (rank, cap): (u32, u32) = face.ranks;
    let stride: f32 = 6.0 * PIXEL;
    let start: f32 = middle - (cap as f32 * stride - 2.0 * PIXEL) / 2.0;
    for i in (0..cap).filter(|_: &u32| cap > 1) {
        let pip: Color = match i {
            _ if i < rank => accent,
            _ if i == rank => Color::WHITE,
            _ => DIM.lerp(Color::BLACK, 0.7),
        };
        canvas.rect(
            Vec2::new(start + i as f32 * stride, pos.y + GAIN + 21.0),
            Vec2::new(4.0 * PIXEL, 2.0 * PIXEL),
            pip,
        );
    }
}

/// Draws what makes a tier's cards stand out.
fn draw_finish(canvas: &mut Canvas, tier: Tier, (pos, size): (Vec2, Vec2), index: usize, time: f32) {
    match tier {
        Tier::Steel => {
            for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                let rivet: Vec2 = pos + Vec2::splat(18.0) + Vec2::new(x * (size.x - 36.0), y * (size.y - 36.0));
                canvas.square(rivet, 2.0 * PIXEL, opaque(tier_color(tier, time)).lerp(Color::BLACK, 0.4));
            }
        }
        Tier::Solar => {
            let sweep: f32 = (time * 420.0 - index as f32 * 160.0).rem_euclid(1500.0);
            draw_gleam(canvas, (pos, size), sweep, Color::rgba(1.0, 0.85, 0.4, 0.1));
            for i in 0..10 {
                let twinkle: f32 = (time * 2.5 + hash(i + index * 31) * TAU).sin();
                let spot: Vec2 = Vec2::new(hash(i * 7 + index) * size.x, hash(i * 13 + index + 5) * size.y);
                if twinkle > 0.5 {
                    canvas.square(pos + spot, PIXEL, Color::rgba(1.0, 0.9, 0.6, twinkle));
                }
            }
        }
        Tier::Void => {
            const DASH: f32 = 18.0;
            for (along, across, length, width) in
                [(Vec2::X, Vec2::Y, size.x, size.y), (Vec2::Y, Vec2::X, size.y, size.x)]
            {
                for side in [0.0, width - 2.0 * PIXEL] {
                    let mut at: f32 = 0.0;
                    while at < length {
                        let color: Color = opaque(prism(time * 0.6 + (at + side) / 700.0));
                        let dash: Vec2 = along * DASH.min(length - at) + across * (2.0 * PIXEL);
                        canvas.rect(pos + along * at + across * side, dash, color);
                        at += DASH;
                    }
                }
            }
            for i in 0..14 {
                let life: f32 = (time * 0.5 + hash(i + index * 17)).fract();
                let x: f32 = hash(i * 5 + index * 3) * size.x;
                let spot: Vec2 = Vec2::new(x, size.y * (1.0 - life) - 15.0);
                canvas.square(pos + spot, PIXEL, opaque(prism(time + life)).with_alpha(1.0 - life));
            }
        }
    }
}

/// Draws the sparks of cards turning over, and the blast of void ones.
fn draw_reveal(canvas: &mut Canvas, bounds: Bounds, table: &Table, time: f32) {
    let count: usize = table.cards.len();
    let since = |index: usize| -> f32 { table.age - table.flip_start(index) - FLIP_TIME / 2.0 };

    canvas.layer(headline::LAYER);
    for index in (0..count).filter(|&i: &usize| since(i) >= 0.0 && table.picked.is_none()) {
        let tier: Tier = table.cards[index].tier();
        let sparks: usize = match tier {
            Tier::Steel => 10,
            Tier::Solar => 30,
            Tier::Void => 64,
        };
        let center: Vec2 = corner(index, count) + SIZE / 2.0;
        let own: usize = table.cards[index].id() * 13 + index;
        for i in 0..sparks {
            let life: f32 = SPARK_TIME * (0.45 + 0.9 * hash(i * 11 + own));
            let spent: f32 = (since(index) - 0.1 * hash(i * 19 + own)) / life;
            if !(0.0..1.0).contains(&spent) {
                continue;
            }
            let left: f32 = 1.0 - spent;
            let dir: Vec2 = from_angle(hash(i + own * 97) * TAU);
            let edge: Vec2 = Vec2::new(dir.x * SIZE.x, dir.y * SIZE.y) * 0.45;
            let flown: f32 = ease_out(spent) * (90.0 + 300.0 * hash(i * 3 + own));
            let fall: Vec2 = Vec2::Y * (spent * spent * 60.0);
            let color: Color = opaque(tier_color(tier, time + i as f32 * 0.03)).lerp(Color::WHITE, left * 0.5);
            let size: f32 = (2.0 + 2.0 * hash(i * 23 + own)) * PIXEL * left;
            canvas.square(center + edge + dir * flown + fall, size, color.with_alpha(left));
        }
    }
    canvas.layer(Layer::UI);

    for index in (0..count).filter(|&i: &usize| table.is_void(i)) {
        if (0.0..FLASH_TIME).contains(&since(index)) {
            let flash: Color = Color::rgba(0.9, 0.8, 1.0, 0.55 * (1.0 - since(index) / FLASH_TIME));
            canvas.rect(bounds.min, bounds.size(), flash);
        }
    }
}

/// Draws the picked card shrinking into the ship.
fn draw_picked(canvas: &mut Canvas, face: &Face, spot: Vec2, (ship, since): (Vec2, f32), color: Rgb) {
    let start: Vec2 = spot + SIZE / 2.0;
    let pop: f32 = (since / 0.15).min(1.0);
    let flown: f32 = ((since - 0.25) / (PICK_TIME - 0.25)).clamp(0.0, 1.0);
    let scale: f32 = (1.0 + 0.06 * (pop * PI).sin()) * (1.0 - flown * flown);
    let center: Vec2 = start.lerp(ship, flown * flown);
    let size: Vec2 = SIZE * scale;
    let color: Color = opaque(color).lerp(Color::WHITE, 1.0 - pop);

    if flown <= 0.0 {
        draw_face(canvas, face, (snapped(center - SIZE / 2.0), SIZE), color, (true, 1.0), 0.0);
        return;
    }
    canvas.rect(center - size / 2.0, size, INK);
    canvas.frame(center - size / 2.0, size, color);
    face.draw_icons(canvas, center, ((ICON_SCALE + 1.0) * scale, 1.0), opaque(face.color));
    for i in 0..12 {
        let trail: f32 = (flown - i as f32 * 0.02).max(0.0);
        let along: Vec2 = start.lerp(ship, trail * trail);
        let spread: Vec2 = from_angle(hash(i) * TAU) * (30.0 * scale);
        canvas.square(along + spread, 2.0 * PIXEL, color.with_alpha(0.8));
    }
}

/// Draws a card left behind falling apart.
fn draw_crumbling(canvas: &mut Canvas, index: usize, pos: Vec2, since: f32, color: Rgb) {
    let (columns, rows): (usize, usize) = ((SIZE.x / SHARD) as usize, (SIZE.y / SHARD) as usize);
    let late: f32 = 0.06 * index as f32;

    for cell in 0..columns * rows {
        let (column, row): (usize, usize) = (cell % columns, cell / columns);
        let delay: f32 = late + hash(cell + index * 7) * 0.15 + (rows - row) as f32 * 0.008;
        let t: f32 = ((since - delay) / 0.4).clamp(0.0, 1.0);
        let rim: bool = column == 0 || row == 0 || column == columns - 1 || row == rows - 1;
        let drift: Vec2 = Vec2::new(hash(cell * 3) - 0.5, hash(cell * 5) * 1.2 - 0.2) * (t * t * 240.0);
        let shade: f32 = if rim { 0.55 } else { 0.94 };
        let tone: Color = opaque(color).lerp(Color::BLACK, shade);
        let spot: Vec2 = pos + Vec2::new(column as f32 + 0.5, row as f32 + 0.5) * SHARD + drift;
        canvas.square(spot, SHARD * (1.0 - t), tone.with_alpha(1.0 - t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{art::ICON_PIXELS, common::VIEW_SIZE, deck::Tuning, upgrade::TUNED_RATE};

    const STEEL: Card = Card::Tune(WeaponType::Pulse, Tuning::Damage);
    const SOLAR: Card = Card::Fusion(Upgrade::Cluster);
    const VOID: Card = Card::Mastery(WeaponType::Ion);

    fn table(tier: Tier) -> Table {
        Table::new(match tier {
            Tier::Steel => vec![STEEL, Card::Tune(WeaponType::Ion, Tuning::Supply), Card::Repair],
            Tier::Solar => vec![STEEL, SOLAR, Card::Repair],
            Tier::Void => vec![VOID, STEEL, SOLAR],
        })
    }

    #[test]
    fn every_card_can_be_pointed_at_and_is_on_screen() {
        for count in 1..=3 {
            for i in 0..count {
                let pos: Vec2 = corner(i, count);
                assert_eq!(card_at(pos + SIZE / 2.0, count), Some(i));
                assert!(pos.x >= 0.0 && pos.x + SIZE.x <= VIEW_SIZE.x);
                assert!(pos.y - 1.2 * LIFT - SWELL >= 0.0 && pos.y + SIZE.y <= VIEW_SIZE.y);
            }
            assert_eq!(card_at(Vec2::ZERO, count), None);
        }
    }

    #[test]
    fn cards_turn_over_in_the_same_time_at_any_frame_rate() {
        for tier in [Tier::Steel, Tier::Solar, Tier::Void] {
            let opening = |rate: u32| -> f32 {
                let mut table: Table = table(tier);
                let mut steps: u32 = 0;
                while !table.is_open() {
                    table.age += 1.0 / rate as f32;
                    steps += 1;
                }
                steps as f32 / rate as f32
            };
            assert!((opening(60) - opening(6000)).abs() < 0.03, "{tier:?}");
            assert!((1.5..3.4).contains(&opening(60)), "{tier:?} takes {}", opening(60));
        }
    }

    #[test]
    fn cards_turn_over_one_by_one_in_no_steady_rhythm() {
        for tier in Tier::ALL {
            let table: Table = table(tier);
            let mut starts: Vec<f32> = (0..3).map(|i: usize| table.flip_start(i)).collect();
            starts.sort_by(f32::total_cmp);
            assert!(starts[1] - starts[0] > 0.1 && starts[2] - starts[1] > 0.1);
            assert!(((starts[1] - starts[0]) - (starts[2] - starts[1])).abs() > 0.005, "{starts:?}");
        }
    }

    #[test]
    fn void_cards_turn_over_last_after_a_hush() {
        for cards in [
            vec![VOID, STEEL, SOLAR],
            vec![STEEL, VOID, SOLAR],
            vec![SOLAR, STEEL, VOID],
        ] {
            let mut table: Table = Table::new(cards);
            let void: usize = (0..3).find(|&i: &usize| table.is_void(i)).unwrap_or_default();
            let others: f32 = (0..3)
                .filter(|&i: &usize| i != void)
                .map(|i: usize| table.flip_start(i))
                .fold(0.0, f32::max);
            assert!(table.flip_start(void) - others > HUSH_TIME);
            assert!(table.hushed());
            table.skip();
            assert!(!table.hushed());
        }
        assert!(!table(Tier::Solar).hushed());
    }

    #[test]
    fn skipping_turns_every_card_over() {
        let mut table: Table = table(Tier::Void);
        table.skip();
        assert!(table.is_open() && !table.hushed());
        assert_eq!(table.revealed(), vec![true; 3]);
    }

    fn over(index: usize) -> Option<Vec2> {
        Some(corner(index, 3) + SIZE / 2.0)
    }

    #[test]
    fn a_card_pointed_at_springs_up_past_its_place_and_settles_at_any_frame_rate() {
        let rise = |rate: u32| -> (f32, f32, f32) {
            let mut table: Table = table(Tier::Steel);
            table.skip();
            table.point(over(1), None);
            let mut halfway: f32 = 0.0;
            let mut highest: f32 = 0.0;
            for step in 0..rate {
                table.step(1.0 / rate as f32);
                highest = highest.max(table.hovers[1].height);
                if table.hovers[1].height < 0.5 {
                    halfway = step as f32 / rate as f32;
                }
            }
            assert!(table.hovers[0].height.abs() < 0.01 && table.hovers[2].height.abs() < 0.01);
            (halfway, highest, table.hovers[1].height)
        };
        let (slow, fast): ((f32, f32, f32), (f32, f32, f32)) = (rise(60), rise(6000));
        assert!((slow.0 - fast.0).abs() < 0.03, "{slow:?} {fast:?}");
        assert!((0.04..0.2).contains(&fast.0) && fast.1 > 1.02 && fast.1 < 1.2);
        assert!((slow.2 - 1.0).abs() < 0.01 && (fast.2 - 1.0).abs() < 0.01);
    }

    #[test]
    fn light_runs_over_a_card_once_each_time_it_is_pointed_at() {
        for rate in [60, 6000] {
            let mut table: Table = table(Tier::Steel);
            table.skip();
            let runs = |table: &mut Table| -> usize {
                let mut starts: usize = 0;
                let mut running: bool = false;
                for _ in 0..rate * 3 {
                    table.step(1.0 / rate as f32);
                    let now: bool = table.gleam(1).is_some();
                    starts += usize::from(now && !running);
                    running = now;
                }
                assert!(!running);
                starts
            };
            for _ in 0..3 {
                table.point(over(1), None);
                assert_eq!(runs(&mut table), 1, "at {rate} FPS");
                table.point(Some(Vec2::ZERO), None);
                assert_eq!(runs(&mut table), 0, "at {rate} FPS");
                assert_eq!((table.hovers[1].height, table.hovers[1].speed), (0.0, 0.0));
            }
        }
    }

    #[test]
    fn light_keeps_moving_all_around_a_card_and_stays_close() {
        for tier in [Tier::Steel, Tier::Solar, Tier::Void] {
            for spot in 0..70 {
                let round: f32 = spot as f32 / 70.0;
                let (low, high): (f32, f32) = (0..200)
                    .map(|i: i32| lick(tier, round, i as f32 * 0.05))
                    .fold((f32::MAX, f32::MIN), |(l, h): (f32, f32), v: f32| (l.min(v), h.max(v)));
                assert!(high - low > 0.2, "{tier:?} barely moves at {round}");
                assert!(low >= 0.0 && high < 1.9, "{tier:?} goes from {low} to {high}");
            }
        }
    }

    #[test]
    fn the_sun_rises_evenly_on_both_sides_and_without_a_seam() {
        let top: f32 = SIZE.x / 2.0 / (2.0 * (SIZE.x + SIZE.y));
        for moment in 0..40 {
            let time: f32 = moment as f32 * 0.23;
            for step in 0..50 {
                let off: f32 = step as f32 * 0.01;
                let left: f32 = daylight((top - off).rem_euclid(1.0), time);
                let right: f32 = daylight((top + off).rem_euclid(1.0), time);
                assert!((left - right).abs() < 0.001, "{left} {right} at {off}");
            }
            assert!((daylight(0.0, time) - daylight(0.9999, time)).abs() < 0.01);
        }
    }

    #[test]
    fn light_bends_around_corners_instead_of_squaring_them() {
        let heights: (f32, f32) = (60.0, 30.0);
        for turn in 0..=10 {
            let angle: f32 = PI / 2.0 * turn as f32 / 10.0;
            let away = |distance: f32| -> f32 { corner_glow(Vec2::new(angle.sin(), angle.cos()) * distance, heights) };
            let edge: f32 = 60.0 - 30.0 * turn as f32 / 10.0;
            assert!(away(edge * 0.95) > 0.0 && away(edge * 1.05) == 0.0, "at {angle}");
            assert!(away(1.0) > away(edge * 0.5) && away(edge * 0.5) > away(edge * 0.95));
        }
    }

    #[test]
    fn no_two_cards_move_in_step_and_each_clock_runs_forward() {
        for weapon in WeaponType::ALL {
            let table: Table = Table::new(vec![Card::Mastery(weapon), STEEL, Card::Repair]);
            let paces: Vec<f32> = (0..3)
                .map(|i: usize| table.clock(i, 11.0) - table.clock(i, 10.0))
                .collect();
            for i in 0..3 {
                assert!((0.75..1.4).contains(&paces[i]), "{paces:?}");
                let next: f32 = paces[(i + 1) % 3];
                assert!((paces[i] - next).abs() > 0.1, "{weapon:?}: {paces:?}");
            }
        }
    }

    #[test]
    fn the_others_step_aside_and_come_back() {
        let mut table: Table = table(Tier::Steel);
        table.skip();
        table.point(over(1), None);
        (0..120).for_each(|_: i32| table.step(1.0 / 60.0));
        assert!(table.shove(0).x < 0.0 && table.shove(2).x > 0.0 && table.shove(1).y < 0.0);
        assert!(table.upstaged(0) > 0.9 && table.upstaged(1) < 0.1);

        table.point(Some(Vec2::ZERO), None);
        (0..120).for_each(|_: i32| table.step(1.0 / 60.0));
        assert_eq!(table.pointed, None);
        assert!((0..3).all(|i: usize| table.shove(i).length() < 0.5));
    }

    #[test]
    fn keys_keep_pointing_until_the_cursor_moves() {
        let mut table: Table = table(Tier::Steel);
        table.point(Some(Vec2::ZERO), None);
        table.point(Some(Vec2::ZERO), Some(2));
        table.point(Some(Vec2::ZERO), None);
        assert_eq!(table.pointed, Some(2));
        table.point(over(0), None);
        assert_eq!(table.pointed, Some(0));
    }

    #[test]
    fn nothing_rises_before_the_cards_are_turned() {
        let mut table: Table = table(Tier::Void);
        table.point(over(1), None);
        table.step(0.5);
        assert_eq!(table.hovers[1].height, 0.0);
    }

    #[test]
    fn icons_stay_inside_their_square_however_high_the_card_is_raised() {
        let icon: f32 = ICON_PIXELS as f32 * PIXEL;
        let bob: f32 = 2.0 * PIXEL;
        assert!(icon * (ICON_SCALE + 1.0) + bob < BADGE);
        assert!(2.0 * icon * ICON_SCALE * 0.5 + 2.0 * PIXEL < BADGE);
    }

    #[test]
    fn everything_a_card_says_fits_on_it() {
        for weapon in WeaponType::ALL {
            let [first, second]: [Upgrade; 2] = weapon.fusions();
            let mastery: String = format!("{} AND {}, BOTH AT ONCE", first.info().name, second.info().name);
            for text in [first.info().description, second.info().description, &mastery] {
                let lines: Vec<String> = lines(text);
                assert!(
                    WORDS + lines.len() as f32 * LINE < SIZE.y - 30.0,
                    "{text} takes {} lines",
                    lines.len()
                );
                assert!(lines.iter().all(|l: &String| Style::Fine.width(l) <= SIZE.x - 36.0), "{text}");
            }
            for name in [first.info().name, second.info().name, "DEEP MAGAZINE", "HIGH CALIBER"] {
                assert!(Style::Small.width(name) < SIZE.x - 18.0, "{name}");
            }
            assert!(Style::Fine.width(weapon.name()) < SIZE.x);
        }
        for text in ["HITS HARDER, CHARGED OR NOT", "PICKUPS HOLD MORE AMMO"] {
            assert!(WORDS + lines(text).len() as f32 * LINE < GAIN, "{text}");
            assert!(
                lines(text).iter().all(|l: &String| l.contains(' ')),
                "{text} leaves a word alone"
            );
        }
        for tuned in 0..TUNING_CAP {
            assert!(Style::Fine.width(&growth("FIRE RATE", tuned, TUNED_RATE, "%")) < SIZE.x - 18.0);
        }
        for tier in Tier::ALL {
            assert!(Style::Fine.width(tier.name()) < 72.0);
        }
    }
}
