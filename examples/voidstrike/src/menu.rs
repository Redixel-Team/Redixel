use redixel::prelude::{Color, GameContext, Vec2};

use crate::{
    art::Art,
    beyond, cards,
    common::{PIXEL, Rgb, opaque},
    enemy::EnemyKind,
    font::Style,
    game::Action,
    genesis,
    headline::{self, Headline},
    hud::{DIM, GOLD, GREEN, MENU_SHADE, MID, RED, draw_overlay},
    sector::{Mutation, Sector, Voyage, roman},
    ship::{Ship, ShipStats},
    view::{Bounds, Canvas, surface_size, ui_camera},
    world::World,
};

pub const BLUE: Rgb = (122, 202, 255);

const PANEL: Color = Color::rgba(0.008, 0.008, 0.02, 0.98);
const EDGE: Color = Color::rgb(0.05, 0.055, 0.08);

const ITEM_SIZE: Vec2 = Vec2::new(480.0, 36.0);
const ITEM_SPACING: f32 = 39.0;

const CARD_SIZE: Vec2 = Vec2::new(300.0, 387.0);
const CARD_SPACING: f32 = 336.0;
const CARD_TOP: f32 = 171.0;

/// Where the cursor is on the interface, if it is inside the window.
pub fn ui_cursor(ctx: &dyn GameContext<Action>) -> Option<Vec2> {
    let surface: Vec2 = surface_size(ctx);
    ctx.input()
        .mouse_position()
        .map(|pos: Vec2| ui_camera(surface).screen_to_world(pos, surface))
}

/// What was done to an item of a menu: `pressed` if it was picked, and `step`
/// to turn it down or up.
pub struct Pick {
    pub item:    usize,
    pub pressed: bool,
    pub step:    i32,
}

/// A menu, worked with the keyboard or the mouse. Takes no input until `lock`
/// runs out, so that a click meant as a shot does nothing.
pub struct Menu {
    pub selected: usize,
    lock:         f32,
    cursor:       Option<Vec2>,
}

impl Menu {
    pub fn new(lock: f32) -> Self {
        Self {
            selected: 0,
            lock,
            cursor: None,
        }
    }

    /// Runs a list of `count` items, the first of them at `top`.
    pub fn list(&mut self, ctx: &dyn GameContext<Action>, dt: f32, count: usize, top: f32) -> Option<Pick> {
        let hovered: Option<usize> = ui_cursor(ctx).and_then(|pos: Vec2| item_at(pos, count, top));
        let step: i32 =
            i32::from(ctx.input().just_pressed(Action::Right)) - i32::from(ctx.input().just_pressed(Action::Left));
        let turn: i32 =
            i32::from(ctx.input().just_pressed(Action::Down)) - i32::from(ctx.input().just_pressed(Action::Up));
        self.run(ctx, dt, count, hovered, turn, step)
    }

    /// Runs the row of ships to choose from.
    pub fn ships(&mut self, ctx: &dyn GameContext<Action>, dt: f32) -> Option<Pick> {
        let hovered: Option<usize> = ui_cursor(ctx).and_then(card_at);
        let turn: i32 =
            i32::from(ctx.input().just_pressed(Action::Right)) - i32::from(ctx.input().just_pressed(Action::Left));
        self.run(ctx, dt, Ship::ALL.len(), hovered, turn, 0)
    }

    /// Runs the two ways on from a sector.
    pub fn routes(&mut self, ctx: &dyn GameContext<Action>, dt: f32) -> Option<Pick> {
        let hovered: Option<usize> = ui_cursor(ctx).and_then(beyond::route_at);
        let turn: i32 =
            i32::from(ctx.input().just_pressed(Action::Right)) - i32::from(ctx.input().just_pressed(Action::Left));
        self.run(ctx, dt, 2, hovered, turn, 0)
    }

    /// Runs a row of `count` cards.
    pub fn cards(&mut self, ctx: &dyn GameContext<Action>, dt: f32, count: usize) -> Option<Pick> {
        let hovered: Option<usize> = ui_cursor(ctx).and_then(|pos: Vec2| cards::card_at(pos, count));
        let turn: i32 =
            i32::from(ctx.input().just_pressed(Action::Right)) - i32::from(ctx.input().just_pressed(Action::Left));
        let keyed: Option<usize> = [Action::First, Action::Second, Action::Third]
            .into_iter()
            .take(count)
            .position(|action: Action| ctx.input().just_pressed(action));
        let pick: Option<Pick> = self.run(ctx, dt, count, hovered, turn, 0);
        keyed
            .map(|item: usize| Pick {
                item,
                pressed: true,
                step: 1,
            })
            .or(pick)
    }

    fn run(
        &mut self,
        ctx: &dyn GameContext<Action>,
        dt: f32,
        count: usize,
        hovered: Option<usize>,
        turn: i32,
        step: i32,
    ) -> Option<Pick> {
        self.lock -= dt;
        if self.lock > 0.0 {
            return None;
        }

        let cursor: Option<Vec2> = ui_cursor(ctx);
        let moved: bool = cursor != self.cursor;
        self.cursor = cursor;
        if let Some(item) = hovered.filter(|_: &usize| moved) {
            self.selected = item;
        }
        self.selected = (self.selected as i32 + turn).rem_euclid(count as i32) as usize;

        let clicked: Option<usize> = hovered.filter(|_: &usize| ctx.input().just_pressed(Action::Shoot));
        if let Some(item) = clicked {
            self.selected = item;
            let left: bool = cursor.is_some_and(|pos: Vec2| pos.x < MID);
            return Some(Pick {
                item,
                pressed: true,
                step: if left { -1 } else { 1 },
            });
        }

        let pressed: bool = ctx.input().just_pressed(Action::Confirm);
        (pressed || step != 0).then_some(Pick {
            item: self.selected,
            pressed,
            step: if pressed { 1 } else { step },
        })
    }
}

fn item_at(cursor: Vec2, count: usize, top: f32) -> Option<usize> {
    let row: f32 = (cursor.y - top) / ITEM_SPACING;
    let inside: bool = (cursor.x - MID).abs() < ITEM_SIZE.x / 2.0 && row >= 0.0 && (row as usize) < count;
    inside.then_some(row as usize)
}

fn card_pos(index: usize) -> Vec2 {
    let column: f32 = index as f32 - (Ship::ALL.len() - 1) as f32 / 2.0;
    Vec2::new(MID + column * CARD_SPACING - CARD_SIZE.x / 2.0, CARD_TOP)
}

fn card_at(cursor: Vec2) -> Option<usize> {
    (0..Ship::ALL.len()).find(|&i: &usize| {
        let offset: Vec2 = cursor - card_pos(i);
        (0.0..CARD_SIZE.x).contains(&offset.x) && (0.0..CARD_SIZE.y).contains(&offset.y)
    })
}

/// Draws the items of a list, the selected one lit up.
fn draw_list(canvas: &mut Canvas, items: &[&str], top: f32, selected: usize) {
    for (i, item) in items.iter().enumerate() {
        let y: f32 = top + i as f32 * ITEM_SPACING + (ITEM_SIZE.y - Style::Small.height()) / 2.0;
        if i == selected {
            canvas.text_centered(&format!("> {item} <"), MID, y, Style::Small, Color::WHITE);
        } else {
            canvas.text_centered(item, MID, y, Style::Small, DIM);
        }
    }
}

pub const TITLE_ITEMS: [&str; 4] = ["START", "AETERNUM", "OPTIONS", "QUIT"];
pub const TITLE_TOP: f32 = 360.0;

pub fn draw_title(canvas: &mut Canvas, art: &Art, bounds: Bounds, menu: &Menu, time: f32) {
    draw_overlay(canvas, bounds, 0.65);
    Headline::new("VOIDSTRIKE", 150.0, Style::Huge, BLUE).draw(canvas, time - 0.3, time);

    let kinds: [EnemyKind; 9] = std::array::from_fn(|i: usize| EnemyKind::ALL[i]);
    for (i, kind) in kinds.into_iter().enumerate() {
        let pos: Vec2 = Vec2::new(MID + (i as f32 - 4.0) * 63.0, 300.0);
        let stepping: bool = ((time * 4.0) as usize + i).is_multiple_of(2);
        canvas.image(art.enemy(kind, stepping), pos, 1.0, Color::WHITE);
    }

    draw_list(canvas, &TITLE_ITEMS, TITLE_TOP, menu.selected);
    for (line, hint) in [
        "WASD: MOVE     SPACE: SHIP ABILITY     Q OR WHEEL: SWAP WEAPONS",
        "LEFT CLICK: SHOOT     RIGHT CLICK: HOLD AND RELEASE A CHARGED SHOT",
        "TAB: UPGRADES     ESC: PAUSE",
    ]
    .into_iter()
    .enumerate()
    {
        let color: Color = DIM.lerp(Color::WHITE, 0.3);
        canvas.text_centered(hint, MID, 576.0 + line as f32 * 21.0, Style::Fine, color);
    }
}

pub const PAUSE_ITEMS: [&str; 3] = ["RESUME", "OPTIONS", "QUIT TO TITLE"];
pub const PAUSE_TOP: f32 = 342.0;

pub fn draw_paused(canvas: &mut Canvas, bounds: Bounds, menu: &Menu, voyage: Option<&Voyage>, time: f32) {
    draw_overlay(canvas, bounds, 0.75);
    Headline::new("PAUSED", 240.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);
    draw_list(canvas, &PAUSE_ITEMS, PAUSE_TOP, menu.selected);

    let Some(voyage) = voyage else { return };
    let sector: &Sector = &voyage.sector;
    let name: String = format!("{}, {}", sector.title(), genesis::name(sector.seed));
    let rule: String = format!("{}: {}", sector.rule.name(), sector.rule.description());
    let held = |m: &Mutation| -> bool { voyage.level(*m) > 0 };
    let mutations: Vec<String> = Mutation::ALL
        .into_iter()
        .filter(held)
        .map(|m: Mutation| format!("{} {}: {}", m.name(), roman(voyage.level(m)), m.description()))
        .collect();

    canvas.text_centered(&name, MID, 510.0, Style::Fine, Color::WHITE);
    canvas.text_centered(&rule, MID, 534.0, Style::Fine, opaque(GOLD));
    for (line, mutation) in mutations.iter().enumerate() {
        let y: f32 = 558.0 + line as f32 * 18.0;
        canvas.text_centered(mutation, MID, y, Style::Fine, opaque(RED).lerp(Color::WHITE, 0.3));
    }
}

pub const OPTIONS_COUNT: usize = 5;
pub const OPTIONS_TOP: f32 = 288.0;

/// What the options menu shows: volumes from 0 to 1, and what is turned on.
pub struct OptionsView {
    pub music:     f32,
    pub effects:   f32,
    pub shake:     bool,
    pub scanlines: bool,
}

pub fn draw_options(canvas: &mut Canvas, bounds: Bounds, menu: &Menu, options: &OptionsView, time: f32) {
    let percent = |label: &str, volume: f32| -> String { format!("{label}: {:.0}%", volume * 100.0) };
    let switch = |label: &str, on: bool| -> String { format!("{label}: {}", if on { "ON" } else { "OFF" }) };
    let items: [String; OPTIONS_COUNT] = [
        percent("MUSIC", options.music),
        percent("EFFECTS", options.effects),
        switch("SCREEN SHAKE", options.shake),
        switch("SCANLINES", options.scanlines),
        "BACK".into(),
    ];

    draw_overlay(canvas, bounds, 0.88);
    Headline::new("OPTIONS", 186.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);
    let labels: [&str; OPTIONS_COUNT] = std::array::from_fn(|i: usize| items[i].as_str());
    draw_list(canvas, &labels, OPTIONS_TOP, menu.selected);
    canvas.text_centered("A AND D, OR CLICK, TO CHANGE", MID, 531.0, Style::Fine, DIM);
}

/// Draws the ships to choose from, side by side.
pub fn draw_hangar(canvas: &mut Canvas, art: &Art, bounds: Bounds, menu: &Menu, time: f32) {
    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("CHOOSE YOUR SHIP", 78.0, Style::Medium, BLUE).draw(canvas, f32::MAX, time);

    for (i, ship) in Ship::ALL.into_iter().enumerate() {
        let stats: ShipStats = ship.stats();
        let (pos, lit): (Vec2, bool) = (card_pos(i), menu.selected == i);
        let middle: f32 = pos.x + CARD_SIZE.x / 2.0;
        let color: Color = opaque(stats.color);
        let shade: Color = if lit { color } else { color.lerp(Color::BLACK, 0.6) };
        let facing: f32 = if lit { time * 2.0 } else { -std::f32::consts::FRAC_PI_2 };

        canvas.rect(pos, CARD_SIZE, PANEL);
        canvas.frame(pos, CARD_SIZE, if lit { Color::WHITE } else { EDGE });
        canvas.image(art.ship(ship, facing), Vec2::new(middle, pos.y + 87.0), 2.0, Color::WHITE);
        canvas.text_centered(ship.name(), middle, pos.y + 165.0, Style::Medium, shade);
        canvas.text_centered(ship.summary(), middle, pos.y + 213.0, Style::Fine, DIM.lerp(Color::WHITE, 0.3));

        for (row, (label, fraction)) in [("HULL", stats.health / 160.0), ("SPEED", stats.speed / 365.0)]
            .into_iter()
            .enumerate()
        {
            let y: f32 = pos.y + 252.0 + row as f32 * 24.0;
            canvas.text(label, Vec2::new(pos.x + 33.0, y), Style::Fine, DIM);
            canvas.bar(Vec2::new(pos.x + 102.0, y + PIXEL), Vec2::new(165.0, 6.0), fraction, shade);
        }
        canvas.rect(pos + Vec2::new(33.0, 306.0), Vec2::new(CARD_SIZE.x - 66.0, PIXEL), EDGE);
        for (row, (label, what)) in [("WEAPON", ship.weapon().name()), ("SPACE", ship.ability())]
            .into_iter()
            .enumerate()
        {
            let y: f32 = pos.y + 327.0 + row as f32 * 24.0;
            canvas.text(label, Vec2::new(pos.x + 33.0, y), Style::Fine, DIM);
            canvas.text_right(what, Vec2::new(pos.x + CARD_SIZE.x - 33.0, y), Style::Fine, Color::WHITE);
        }
    }

    canvas.text_centered("A AND D, THEN ENTER, OR CLICK", MID, 597.0, Style::Fine, DIM);
}

pub const END_ITEMS: [&str; 2] = ["PLAY AGAIN", "TITLE"];
pub const WIN_ITEMS: [&str; 2] = ["ENTER AETERNUM", "TITLE"];
pub const END_TOP: f32 = 468.0;

/// What a run came to.
pub struct Result {
    pub won:    bool,
    pub best:   u32,
    pub record: bool,
    pub age:    f32,
}

/// Draws how a run ended, well or badly.
pub fn draw_end(canvas: &mut Canvas, bounds: Bounds, menu: &Menu, world: &World, result: &Result, time: f32) {
    let (title, color, items): (&str, Rgb, &[&str]) = if result.won {
        ("VICTORY!", GREEN, &WIN_ITEMS)
    } else {
        ("GAME OVER", RED, &END_ITEMS)
    };
    let age: f32 = result.age;

    draw_overlay(canvas, bounds, 0.6);
    Headline::new(title, 186.0, Style::Large, color).draw(canvas, age, time);
    headline::draw_rule(canvas, 264.0, color, 1.0, (age - 0.4).max(0.0));
    if result.won {
        canvas.text_centered("THE GALAXY IS SAFE", MID, 282.0, Style::Fine, Color::WHITE);
    }
    canvas.text_centered(&format!("SCORE {}", world.score), MID, 315.0, Style::Medium, Color::WHITE);
    let mut summary: String = format!("{} - WAVE {}", world.loadout.ship.name(), world.wave);
    if let Some(voyage) = &world.voyage {
        summary = format!("{summary} - {}", voyage.sector.title());
    }
    canvas.text_centered(&summary, MID, 372.0, Style::Fine, DIM.lerp(Color::WHITE, 0.3));

    let record: String = if result.record {
        "NEW BEST!".into()
    } else {
        format!("BEST {}", result.best)
    };
    canvas.text_centered(&record, MID, 402.0, Style::Small, opaque(GOLD));
    draw_list(canvas, items, END_TOP, menu.selected);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::common::VIEW_SIZE;

    #[test]
    fn every_item_and_ship_can_be_pointed_at() {
        for i in 0..OPTIONS_COUNT {
            let middle: Vec2 = Vec2::new(MID, OPTIONS_TOP + i as f32 * ITEM_SPACING + ITEM_SIZE.y / 2.0);
            assert_eq!(item_at(middle, OPTIONS_COUNT, OPTIONS_TOP), Some(i));
        }
        assert_eq!(item_at(Vec2::new(MID, OPTIONS_TOP - 5.0), OPTIONS_COUNT, OPTIONS_TOP), None);
        assert_eq!(item_at(Vec2::new(0.0, OPTIONS_TOP + 5.0), OPTIONS_COUNT, OPTIONS_TOP), None);

        for i in 0..Ship::ALL.len() {
            let pos: Vec2 = card_pos(i);
            assert_eq!(card_at(pos + CARD_SIZE / 2.0), Some(i));
            assert!(pos.x >= 0.0 && pos.x + CARD_SIZE.x <= VIEW_SIZE.x);
        }
    }

    #[test]
    fn every_list_ends_on_screen() {
        for (top, count) in [
            (TITLE_TOP, TITLE_ITEMS.len()),
            (PAUSE_TOP, PAUSE_ITEMS.len()),
            (OPTIONS_TOP, OPTIONS_COUNT),
            (END_TOP, END_ITEMS.len()),
        ] {
            assert!(top + count as f32 * ITEM_SPACING < VIEW_SIZE.y);
        }
    }
}
