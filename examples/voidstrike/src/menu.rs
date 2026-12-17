use redixel::prelude::{Blend, Color, GameContext, Vec2};

use crate::{
    art::Art,
    beyond, cards,
    common::{PIXEL, Rgb, VIEW_SIZE, opaque},
    enemy::EnemyKind,
    font::Style,
    game::{
        Action,
        online::{Invite, LobbyView, PAD_KEYS},
    },
    genesis,
    headline::{self, Headline},
    hud::{DIM, GOLD, GREEN, MENU_SHADE, MID, RED, draw_overlay, short_number},
    net::Berth,
    relic::Relic,
    sector::{Mutation, Rule, Sector, Voyage, roman},
    ship::{Ship, ShipStats},
    stop::Ware,
    upgrade::Loadout,
    view::{Bounds, Canvas, snapped, surface_size, ui_camera},
    weapon::WeaponType,
    world::{SPARE_RELIC, Stats, World},
};

pub const BLUE: Rgb = (122, 202, 255);

const PANEL: Color = Color::rgba(0.008, 0.008, 0.02, 0.98);
const EDGE: Color = Color::rgb(0.05, 0.055, 0.08);

const ITEM_SIZE: Vec2 = Vec2::new(480.0, 36.0);
const ITEM_SPACING: f32 = 39.0;

const CARD_SIZE: Vec2 = Vec2::new(300.0, 387.0);
const CARD_TOP: f32 = 171.0;

/// How big the ships to each side of the one at the front of the carousel are
/// shown, how far aside the first is, how far apart the others are, how many
/// there are on each side, and how quickly it turns.
const SIDE_SIZE: Vec2 = Vec2::new(174.0, 240.0);
const SIDE_NEAR: f32 = 255.0;
const SIDE_SPACING: f32 = 189.0;
const CAROUSEL_REACH: i32 = 2;
const CAROUSEL_PACE: f32 = 11.0;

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
/// runs out, so that a click meant as a shot does nothing. `turned` is how many
/// places a carousel has yet to turn to bring what is selected to the front.
pub struct Menu {
    pub selected: usize,
    lock:         f32,
    cursor:       Option<Vec2>,
    turned:       f32,
}

impl Menu {
    pub fn new(lock: f32) -> Self {
        Self {
            selected: 0,
            lock,
            cursor: None,
            turned: 0.0,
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

    /// Runs the carousel of ships to choose from: clicking one to the side brings
    /// it to the front, and clicking the one there picks it.
    pub fn ships(&mut self, ctx: &dyn GameContext<Action>, dt: f32) -> Option<Pick> {
        self.turned *= (-dt * CAROUSEL_PACE).exp();
        self.lock -= dt;
        if self.lock > 0.0 {
            return None;
        }

        let clicked: Option<i32> = ui_cursor(ctx)
            .filter(|_: &Vec2| ctx.input().just_pressed(Action::Shoot))
            .and_then(slot_at);
        let turn: i32 = i32::from(ctx.input().just_pressed(Action::Right))
            - i32::from(ctx.input().just_pressed(Action::Left))
            + clicked.unwrap_or_default();
        if turn != 0 {
            self.selected = (self.selected as i32 + turn).rem_euclid(Ship::ALL.len() as i32) as usize;
            self.turned += turn as f32;
            return None;
        }
        (clicked.is_some() || ctx.input().just_pressed(Action::Confirm)).then_some(Pick {
            item:    self.selected,
            pressed: true,
            step:    1,
        })
    }

    /// Runs the relics to choose from, or if there are none, what there is
    /// instead, picked from anywhere.
    pub fn relics(&mut self, ctx: &dyn GameContext<Action>, dt: f32, count: usize) -> Option<Pick> {
        let hovered: Option<usize> = match count {
            0 => Some(0),
            _ => ui_cursor(ctx).and_then(|pos: Vec2| relic_at(pos, count)),
        };
        let turn: i32 =
            i32::from(ctx.input().just_pressed(Action::Right)) - i32::from(ctx.input().just_pressed(Action::Left));
        self.run(ctx, dt, count.max(1), hovered, turn, 0)
    }

    /// Runs a merchant's stall of `count` wares, the way out after them.
    pub fn shop(&mut self, ctx: &dyn GameContext<Action>, dt: f32, count: usize) -> Option<Pick> {
        let hovered: Option<usize> = ui_cursor(ctx).and_then(|pos: Vec2| ware_at(pos, count));
        let turn: i32 =
            i32::from(ctx.input().just_pressed(Action::Right)) - i32::from(ctx.input().just_pressed(Action::Left));
        self.run(ctx, dt, count + 1, hovered, turn, 0)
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

/// How many places to the right of the front the ship at `index` is around the
/// carousel, the short way round, with `front` there.
fn slot(index: usize, front: usize) -> i32 {
    let count: i32 = Ship::ALL.len() as i32;
    (index as i32 - front as i32 + count / 2).rem_euclid(count) - count / 2
}

/// Where the card of a ship `at` so many places from the front is, and how big.
fn berth(at: f32) -> (Vec2, Vec2) {
    let away: f32 = at.abs();
    let size: Vec2 = CARD_SIZE.lerp(SIDE_SIZE, away.min(1.0));
    let aside: f32 = away.min(1.0) * SIDE_NEAR + (away - 1.0).max(0.0) * SIDE_SPACING;
    let middle: Vec2 = Vec2::new(MID + at.signum() * aside, CARD_TOP + CARD_SIZE.y / 2.0);
    (snapped(middle - size / 2.0), snapped(size))
}

/// How many places from the front the ship under the cursor is, if one is.
fn slot_at(cursor: Vec2) -> Option<i32> {
    let reach: i32 = CAROUSEL_REACH.min((Ship::ALL.len() as i32 - 1) / 2);
    (0..=reach).flat_map(|away: i32| [away, -away]).find(|at: &i32| {
        let (pos, size): (Vec2, Vec2) = berth(*at as f32);
        let offset: Vec2 = cursor - pos;
        (0.0..size.x).contains(&offset.x) && (0.0..size.y).contains(&offset.y)
    })
}

/// Draws the items of a list, the selected one lit up.
fn draw_list(canvas: &mut Canvas, items: &[&str], top: f32, selected: usize) {
    draw_list_but(canvas, items, top, selected, None);
}

/// Draws the items of a list, the selected one lit up unless it is `blocked`,
/// which is drawn faded whether selected or not.
fn draw_list_but(canvas: &mut Canvas, items: &[&str], top: f32, selected: usize, blocked: Option<usize>) {
    for (i, item) in items.iter().enumerate() {
        let y: f32 = top + i as f32 * ITEM_SPACING + (ITEM_SIZE.y - Style::Small.height()) / 2.0;
        let held: Color = opaque(RED).lerp(DIM, 0.45);
        match (i == selected, blocked == Some(i)) {
            (true, false) => canvas.text_centered(&format!("> {item} <"), MID, y, Style::Small, Color::WHITE),
            (true, true) => canvas.text_centered(&format!("> {item} <"), MID, y, Style::Small, held),
            (false, true) => canvas.text_centered(item, MID, y, Style::Small, held.with_alpha(0.6)),
            (false, false) => canvas.text_centered(item, MID, y, Style::Small, DIM),
        }
    }
}

pub const TITLE_ITEMS: [&str; 5] = ["START", "AETERNUM", "MULTIPLAYER", "OPTIONS", "QUIT"];
pub const TITLE_TOP: f32 = 360.0;

/// Draws the title screen, with `notice` under the name if something went wrong.
pub fn draw_title(canvas: &mut Canvas, art: &Art, bounds: Bounds, menu: &Menu, (notice, time): (Option<&str>, f32)) {
    draw_overlay(canvas, bounds, 0.65);
    Headline::new("VOIDSTRIKE", 150.0, Style::Huge, BLUE).draw(canvas, time - 0.3, time);
    if let Some(notice) = notice {
        canvas.text_centered(notice, MID, 240.0, Style::Small, opaque(RED));
    }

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

pub const MULTIPLAYER_ITEMS: [&str; 3] = ["HOST", "JOIN", "BACK"];
pub const MULTIPLAYER_TOP: f32 = 342.0;

/// Draws the choice between hosting a run for others and joining one.
pub fn draw_multiplayer(canvas: &mut Canvas, bounds: Bounds, menu: &Menu, time: f32) {
    draw_overlay(canvas, bounds, 0.75);
    Headline::new("MULTIPLAYER", 240.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);
    draw_list(canvas, &MULTIPLAYER_ITEMS, MULTIPLAYER_TOP, menu.selected);
    let hint: &str = "UP TO FOUR SHIPS ON THE SAME NETWORK";
    canvas.text_centered(hint, MID, 492.0, Style::Fine, DIM);
}

/// How many items the lobby has for the host and for the rest of the crew, and
/// where the first of them is.
pub const HOST_ITEMS: usize = 4;
pub const CREW_ITEMS: usize = 3;
pub const LOBBY_TOP: f32 = 417.0;

/// Where the middle of the first ship aboard is, and how far apart they are.
const ABOARD_TOP: f32 = 175.5;
const ABOARD_SPACING: f32 = 66.0;

/// Draws who is aboard a run about to be flown together, and what there is to
/// pick before it starts.
pub fn draw_lobby(
    canvas: &mut Canvas,
    art: &Art,
    bounds: Bounds,
    menu: &Menu,
    (view, berths): (&LobbyView, &[Berth]),
    time: f32,
) {
    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("CREW", 48.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);

    let (line, color): (String, Color) = match (&view.address, view.hosting, view.joined) {
        (Some(address), true, _) => (format!("TELL YOUR CREW TO JOIN {address}"), opaque(GOLD)),
        (None, true, _) => ("WAITING FOR A CREW".into(), opaque(GOLD)),
        (_, false, false) => ("REACHING THE HOST...".into(), DIM),
        (Some(address), false, true) => (format!("ABOARD {address}"), opaque(GREEN)),
        (None, false, true) => ("ABOARD".into(), opaque(GREEN)),
    };
    canvas.text_centered(&line, MID, 117.0, Style::Fine, color);

    for (i, berth) in berths.iter().enumerate() {
        let middle: f32 = ABOARD_TOP + i as f32 * ABOARD_SPACING;
        let y: f32 = middle - 10.5;
        let ship: Color = opaque(berth.ship.stats().color);
        canvas.image(
            art.ship(berth.ship, -std::f32::consts::FRAC_PI_2),
            Vec2::new(MID - 210.0, middle),
            1.0,
            Color::WHITE,
        );
        canvas.text(berth.ship.name(), Vec2::new(MID - 168.0, y), Style::Small, ship);
        let (state, shade): (&str, Color) = if berth.ready {
            ("READY", opaque(GREEN))
        } else {
            ("NOT YET", DIM)
        };
        canvas.text_right(state, Vec2::new(MID + 240.0, y), Style::Small, shade);
    }

    let ship: String = format!("SHIP: {}", view.ship.name());
    let waiting: usize = berths.iter().filter(|b: &&Berth| !b.ready).count();
    let items: Vec<String> = if view.hosting {
        let mode: &str = view.mode.name();
        let launch: String = match waiting {
            0 => "LAUNCH".into(),
            _ => format!("LAUNCH - {waiting} NOT READY"),
        };
        vec![ship, format!("MODE: {mode}"), launch, "LEAVE".into()]
    } else {
        let ready: &str = if view.ready { "YES" } else { "NO" };
        vec![ship, format!("READY: {ready}"), "LEAVE".into()]
    };
    let labels: Vec<&str> = items.iter().map(String::as_str).collect();
    let blocked: Option<usize> = (view.hosting && waiting > 0).then_some(2);
    draw_list_but(canvas, &labels, LOBBY_TOP, menu.selected, blocked);
    let hint: &str = if view.hosting {
        "A AND D TO CHANGE   LAUNCH ONCE EVERYONE IS READY"
    } else {
        "A AND D TO CHANGE   THE HOST LAUNCHES ONCE EVERYONE IS READY"
    };
    canvas.text_centered(hint, MID, 588.0, Style::Fine, DIM);
}

/// How big a module of the invite's QR code is, how wide the light margin
/// around it, and where its top-left corner goes.
const QR_MODULE: f32 = PIXEL;
const QR_MARGIN: f32 = 4.0 * PIXEL;
const QR_CORNER: Vec2 = Vec2::new(MID + 330.0, 222.0);

/// Draws the QR code of the invite for browsers, on a light square.
pub fn draw_invite(canvas: &mut Canvas, invite: &Invite) {
    let side: f32 = invite.width as f32 * QR_MODULE;
    let pad: Vec2 = Vec2::splat(QR_MARGIN);
    canvas.rect(QR_CORNER - pad, Vec2::splat(side) + pad * 2.0, Color::WHITE);
    for (row, line) in invite.dark.chunks(invite.width).enumerate() {
        let mut column: usize = 0;
        while column < line.len() {
            let run: usize = line[column..]
                .iter()
                .take_while(|d: &&bool| **d == line[column])
                .count();
            if line[column] {
                let pos: Vec2 = QR_CORNER + Vec2::new(column as f32, row as f32) * QR_MODULE;
                canvas.rect(pos, Vec2::new(run as f32, 1.0) * QR_MODULE, Color::BLACK);
            }
            column += run;
        }
    }
    let middle: f32 = QR_CORNER.x + side / 2.0;
    let below: f32 = QR_CORNER.y + side + QR_MARGIN + 12.0;
    canvas.text_centered("SCAN TO JOIN", middle, below, Style::Fine, Color::WHITE);
    canvas.text_centered("FROM A BROWSER", middle, below + 18.0, Style::Fine, DIM);
}

const PAD_KEY: Vec2 = Vec2::new(78.0, 48.0);
const PAD_GAP: f32 = 9.0;
const PAD_TOP: f32 = 258.0;
const CONNECT_SIZE: Vec2 = Vec2::new(2.0 * PAD_KEY.x + PAD_GAP, PAD_KEY.y);

fn pad_key_pos(index: usize) -> Vec2 {
    let (column, row): (f32, f32) = ((index % 3) as f32, (index / 3) as f32);
    let width: f32 = 3.0 * PAD_KEY.x + 2.0 * PAD_GAP;
    Vec2::new(
        MID - width / 2.0 + column * (PAD_KEY.x + PAD_GAP),
        PAD_TOP + row * (PAD_KEY.y + PAD_GAP),
    )
}

fn connect_pos() -> Vec2 {
    pad_key_pos(PAD_KEYS.len())
}

/// Which key of the address pad is at `cursor`: those of [`PAD_KEYS`] by their
/// place, and the one after them to join.
pub fn pad_key_at(cursor: Vec2) -> Option<usize> {
    let inside = |pos: Vec2, size: Vec2| -> bool {
        let offset: Vec2 = cursor - pos;
        (0.0..size.x).contains(&offset.x) && (0.0..size.y).contains(&offset.y)
    };
    (0..PAD_KEYS.len())
        .find(|&i: &usize| inside(pad_key_pos(i), PAD_KEY))
        .or_else(|| inside(connect_pos(), CONNECT_SIZE).then_some(PAD_KEYS.len()))
}

/// Draws the address of the host being typed, and a pad to type it with.
pub fn draw_join(canvas: &mut Canvas, bounds: Bounds, address: &str, time: f32) {
    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("JOIN", 90.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);
    canvas.text_centered("THE ADDRESS THE HOST SHOWS", MID, 162.0, Style::Fine, DIM);

    let caret: &str = if (time * 2.0).fract() < 0.5 { "_" } else { " " };
    canvas.text_centered(&format!("{address}{caret}"), MID, 198.0, Style::Medium, Color::WHITE);

    for (i, key) in PAD_KEYS.iter().enumerate() {
        let pos: Vec2 = pad_key_pos(i);
        canvas.rect(pos, PAD_KEY, PANEL);
        canvas.frame(pos, PAD_KEY, EDGE.lerp(Color::WHITE, 0.2));
        let y: f32 = pos.y + (PAD_KEY.y - Style::Small.height()) / 2.0;
        canvas.text_centered(key, pos.x + PAD_KEY.x / 2.0, y, Style::Small, Color::WHITE);
    }
    let pos: Vec2 = connect_pos();
    canvas.rect(pos, CONNECT_SIZE, PANEL);
    canvas.frame(pos, CONNECT_SIZE, opaque(BLUE));
    let y: f32 = pos.y + (CONNECT_SIZE.y - Style::Small.height()) / 2.0;
    canvas.text_centered("JOIN", pos.x + CONNECT_SIZE.x / 2.0, y, Style::Small, opaque(BLUE));
    canvas.text_centered("TYPE IT, THEN ENTER   ESC: BACK", MID, 612.0, Style::Fine, DIM);
    if cfg!(target_arch = "wasm32") {
        let hint: &str = "IN A BROWSER, OPEN THE INVITE THE HOST SHOWS INSTEAD";
        canvas.text_centered(hint, MID, 630.0, Style::Fine, opaque(GOLD));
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
    let rules = sector
        .rules
        .iter()
        .map(|rule: &Rule| (format!("{}: {}", rule.name(), rule.description()), opaque(GOLD)));
    let held = |m: &Mutation| -> bool { voyage.level(*m) > 0 };
    let mutations = Mutation::ALL.into_iter().filter(held).map(|m: Mutation| {
        let words: String = format!("{} {}: {}", m.name(), roman(voyage.level(m)), m.description());
        (words, opaque(RED).lerp(Color::WHITE, 0.3))
    });

    canvas.text_centered(&name, MID, 510.0, Style::Fine, Color::WHITE);
    for (line, (words, color)) in rules.chain(mutations).enumerate() {
        canvas.text_centered(&words, MID, 534.0 + line as f32 * 18.0, Style::Fine, color);
    }
}

pub const OPTIONS_COUNT: usize = 10;
pub const OPTIONS_TOP: f32 = 270.0;

/// The frame rates the options menu limits the game to, besides no limit at all.
const LIMITS: [u32; 7] = [60, 75, 100, 120, 144, 165, 240];

/// The next limit up from `limit`, or down if `step` is below zero, none being
/// the highest, and round to the other end from there. One of its own, from the
/// settings, goes to the closest that way.
pub fn turn_limit(limit: Option<u32>, step: i32) -> Option<u32> {
    let now: u32 = limit.unwrap_or(u32::MAX);
    if step < 0 {
        LIMITS.into_iter().rev().find(|l: &u32| *l < now)
    } else if limit.is_none() {
        Some(LIMITS[0])
    } else {
        LIMITS.into_iter().find(|l: &u32| *l > now)
    }
}

/// What the options menu shows: volumes from 0 to 1, what is turned on, and how
/// many frames a second there are at most while the screen does not say.
pub struct OptionsView {
    pub music:     f32,
    pub effects:   f32,
    pub shake:     bool,
    pub scanlines: bool,
    pub numbers:   bool,
    pub small:     bool,
    pub full:      bool,
    pub vsync:     bool,
    pub limit:     Option<u32>,
}

pub fn draw_options(canvas: &mut Canvas, bounds: Bounds, menu: &Menu, options: &OptionsView, time: f32) {
    let percent = |label: &str, volume: f32| -> String { format!("{label}: {:.0}%", volume * 100.0) };
    let switch = |label: &str, on: bool| -> String { format!("{label}: {}", if on { "ON" } else { "OFF" }) };
    let items: [String; OPTIONS_COUNT] = [
        percent("MUSIC", options.music),
        percent("EFFECTS", options.effects),
        switch("SCREEN SHAKE", options.shake),
        switch("SCANLINES", options.scanlines),
        switch("DAMAGE NUMBERS", options.numbers),
        format!("HUD SIZE: {}", if options.small { "SMALL" } else { "NORMAL" }),
        switch("FULLSCREEN", options.full),
        switch("VSYNC", options.vsync),
        match options.limit {
            _ if options.vsync => "FPS LIMIT: SCREEN".into(),
            Some(limit) => format!("FPS LIMIT: {limit}"),
            None => "FPS LIMIT: NONE".into(),
        },
        "BACK".into(),
    ];

    draw_overlay(canvas, bounds, 0.88);
    Headline::new("OPTIONS", 186.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);
    let labels: [&str; OPTIONS_COUNT] = std::array::from_fn(|i: usize| items[i].as_str());
    draw_list(canvas, &labels, OPTIONS_TOP, menu.selected);
    canvas.text_centered("A AND D, OR CLICK, TO CHANGE", MID, 672.0, Style::Fine, DIM);
}

/// Draws the ships to choose from around a carousel, the chosen one at the front
/// with all there is to know about it.
pub fn draw_hangar(canvas: &mut Canvas, art: &Art, bounds: Bounds, menu: &Menu, time: f32) {
    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("CHOOSE YOUR SHIP", 78.0, Style::Medium, BLUE).draw(canvas, f32::MAX, time);

    let mut berths: Vec<(Ship, f32)> = Ship::ALL
        .into_iter()
        .enumerate()
        .map(|(i, ship): (usize, Ship)| (ship, slot(i, menu.selected) as f32 + menu.turned))
        .filter(|(_, at): &(Ship, f32)| at.abs() < CAROUSEL_REACH as f32 + 0.5)
        .collect();
    berths.sort_by(|a: &(Ship, f32), b: &(Ship, f32)| b.1.abs().total_cmp(&a.1.abs()));
    for (ship, at) in berths {
        let (pos, size): (Vec2, Vec2) = berth(at);
        let front: bool = at.abs() < 0.2;
        let middle: f32 = pos.x + size.x / 2.0;
        let color: Color = opaque(ship.stats().color);
        let shade: Color = if front { color } else { color.lerp(Color::BLACK, 0.6) };
        let facing: f32 = if front {
            time * 2.0
        } else {
            -std::f32::consts::FRAC_PI_2
        };

        canvas.rect(pos, size, PANEL);
        canvas.frame(pos, size, if front { Color::WHITE } else { EDGE });
        let (scale, tint): (f32, Color) = if front {
            (2.0, Color::WHITE)
        } else {
            (1.0, Color::rgb(0.5, 0.5, 0.55))
        };
        canvas.image(art.ship(ship, facing), Vec2::new(middle, pos.y + size.y * 0.225), scale, tint);
        if front {
            draw_berth(canvas, ship, pos, shade);
        } else {
            canvas.text_centered(ship.name(), middle, pos.y + size.y * 0.5, Style::Small, shade);
            canvas.text_centered(ship.summary(), middle, pos.y + size.y * 0.5 + 33.0, Style::Fine, DIM);
        }
    }

    canvas.text_centered("A AND D, THEN ENTER, OR CLICK", MID, 597.0, Style::Fine, DIM);
}

/// Draws all there is to know about `ship` on its card at `pos`.
fn draw_berth(canvas: &mut Canvas, ship: Ship, pos: Vec2, shade: Color) {
    let stats: ShipStats = ship.stats();
    let middle: f32 = pos.x + CARD_SIZE.x / 2.0;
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

pub const END_ITEMS: [&str; 2] = ["PLAY AGAIN", "TITLE"];
pub const WIN_ITEMS: [&str; 2] = ["ENTER AETERNUM", "TITLE"];
pub const END_TOP: f32 = 468.0;

/// Where what each ship did over a run starts, and how wide it is for each.
const STATS_TOP: f32 = 570.0;
const STATS_WIDTH: f32 = 300.0;
/// How many weapons are shown for each ship, the ones that dealt the most.
const STATS_WEAPONS: usize = 3;
/// How far a damage bar keeps from the longest name beside it, and how much room
/// is left after it for the number.
const STATS_GAP: f32 = 12.0;
const STATS_NUMBER: f32 = 54.0;

/// Draws what each ship did over the run, side by side, once the end has had
/// time to sink in.
pub fn draw_stats(canvas: &mut Canvas, world: &World, age: f32) {
    let shown: f32 = ((age - 1.0) * 3.0).clamp(0.0, 1.0);
    if shown <= 0.0 {
        return;
    }
    let light: Color = DIM.lerp(Color::WHITE, 0.6).with_alpha(shown);
    let minutes: u32 = (world.time / 60.0) as u32;
    let seconds: u32 = world.time as u32 % 60;
    let summary: String = format!("TIME {minutes}:{seconds:02}   BEST COMBO X{}", world.best_combo);
    canvas.text_centered(&summary, MID, STATS_TOP, Style::Fine, light);

    let pilots: Vec<usize> = (0..world.players.len())
        .filter(|&i: &usize| !world.players[i].absent)
        .collect();
    let start: f32 = MID - STATS_WIDTH * pilots.len() as f32 / 2.0;
    for (column, &pilot) in pilots.iter().enumerate() {
        let left: f32 = start + column as f32 * STATS_WIDTH + 18.0;
        let color: Color = opaque(world.ship_color(pilot)).with_alpha(shown);
        draw_pilot_stats(canvas, world, pilot, (left, color, light));
    }
}

/// Draws what the ship `pilot` did, in a column starting at `left`.
fn draw_pilot_stats(canvas: &mut Canvas, world: &World, pilot: usize, (left, color, light): (f32, Color, Color)) {
    const WIDTH: f32 = STATS_WIDTH - 36.0;
    const BAR_HEIGHT: f32 = 6.0;

    let stats: &Stats = &world.players[pilot].stats;
    let ship: Ship = world.players[pilot].loadout.ship;
    let mut y: f32 = STATS_TOP + 24.0;
    let lead: String = format!("{}  {} KILLS", ship.name(), stats.kills);
    canvas.text(&lead, Vec2::new(left, y), Style::Fine, color);
    let dealt: String = format!("{} DMG", short_number(stats.dealt()));
    canvas.text_right(&dealt, Vec2::new(left + WIDTH, y), Style::Fine, color);

    let mut weapons: Vec<(WeaponType, f32)> = WeaponType::ALL
        .into_iter()
        .map(|w: WeaponType| (w, stats.damage[w as usize]))
        .filter(|&(_, dealt): &(WeaponType, f32)| dealt > 0.0)
        .collect();
    weapons.sort_by(|a: &(WeaponType, f32), b: &(WeaponType, f32)| b.1.total_cmp(&a.1));
    let most: f32 = stats.dealt().max(1.0);
    let rows: Vec<(&str, Color, f32)> = weapons
        .into_iter()
        .take(STATS_WEAPONS)
        .map(|(w, dealt): (WeaponType, f32)| (w.name(), opaque(w.color()), dealt))
        .chain((stats.other > 0.0).then_some(("OTHER", Color::WHITE, stats.other)))
        .collect();
    let widest: f32 = rows
        .iter()
        .map(|&(name, _, _): &(&str, Color, f32)| Style::Fine.width(name))
        .fold(0.0, f32::max);
    let start: f32 = ((left + widest + STATS_GAP) / PIXEL).ceil() * PIXEL;
    let span: f32 = (((left + WIDTH - STATS_NUMBER) - start) / PIXEL).floor() * PIXEL;
    for (name, tint, dealt) in rows {
        y += 18.0;
        canvas.text(name, Vec2::new(left, y), Style::Fine, light);
        let bar: Vec2 = Vec2::new(start, y + 4.0);
        canvas.bar(bar, Vec2::new(span, BAR_HEIGHT), dealt / most, tint.with_alpha(light.a));
        canvas.text_right(&short_number(dealt), Vec2::new(left + WIDTH, y), Style::Fine, light);
    }
    if !stats.rescued.is_empty() {
        y += 18.0;
        let names: Vec<&str> = stats
            .rescued
            .iter()
            .map(|&i: &u8| world.players[i as usize].loadout.ship.name())
            .collect();
        canvas.text(&format!("REVIVED {}", names.join(", ")), Vec2::new(left, y), Style::Fine, light);
    }
}

/// How far apart a merchant's wares stand and where their tops are, how much a
/// chosen one rises, and where the way out is and how big.
const WARE_SPACING: f32 = 300.0;
const WARE_TOP: f32 = 186.0;
const WARE_RISE: f32 = 15.0;
const LEAVE_CENTER: Vec2 = Vec2::new(MID, 651.0);
const LEAVE_SIZE: Vec2 = Vec2::new(210.0, 42.0);

fn ware_corner(index: usize, count: usize) -> Vec2 {
    let column: f32 = index as f32 - (count as f32 - 1.0) / 2.0;
    Vec2::new(MID + column * WARE_SPACING - cards::CARD_SIZE.x / 2.0, WARE_TOP)
}

/// Which of `count` wares the cursor is on, if any, or `count` for the way out.
pub fn ware_at(cursor: Vec2, count: usize) -> Option<usize> {
    let inside =
        |offset: Vec2, size: Vec2| -> bool { (0.0..size.x).contains(&offset.x) && (0.0..size.y).contains(&offset.y) };
    (0..count)
        .find(|&i: &usize| inside(cursor - ware_corner(i, count), cards::CARD_SIZE))
        .or_else(|| inside(cursor - (LEAVE_CENTER - LEAVE_SIZE / 2.0), LEAVE_SIZE).then_some(count))
}

/// Draws a merchant's stall: the points there are to spend, each ware face up
/// with a coin and its price under it, those already bought stamped sold, those
/// too dear dimmed, and the way out.
pub fn draw_shop(
    canvas: &mut Canvas,
    art: &Art,
    bounds: Bounds,
    (wares, sold, lift): (&[Ware], &[bool], &[f32]),
    loadout: &Loadout,
    (age, time): (f32, f32),
) {
    draw_overlay(canvas, bounds, 0.9);
    Headline::new("THE MERCHANT", 51.0, Style::Large, GOLD).draw(canvas, age, time);
    let points: String = match loadout.points {
        1 => "1 POINT TO SPEND".into(),
        n => format!("{n} POINTS TO SPEND"),
    };
    canvas.text_centered(&points, MID, 129.0, Style::Small, opaque(GOLD));

    let shown: f32 = (age * 3.0).min(1.0);
    for (i, ware) in wares.iter().enumerate() {
        let height: f32 = lift.get(i).copied().unwrap_or(0.0);
        let bob: f32 = (time * 1.8 + i as f32 * 1.3).sin() * 3.0;
        let rise: f32 = WARE_RISE * height * height * (3.0 - 2.0 * height);
        let corner: Vec2 = ware_corner(i, wares.len()) + Vec2::Y * (bob - rise + (1.0 - shown) * 60.0);
        let middle: f32 = corner.x + cards::CARD_SIZE.x / 2.0;
        let price: u32 = ware.price();
        let dear: bool = price > loadout.points;

        if sold[i] {
            canvas.rect(corner, cards::CARD_SIZE, PANEL);
            canvas.frame(corner, cards::CARD_SIZE, DIM);
            canvas.text_centered("SOLD", middle, corner.y + cards::CARD_SIZE.y / 2.0 - 12.0, Style::Medium, DIM);
            continue;
        }
        cards::draw_ware(canvas, art, loadout, *ware, corner, (height, time));
        if dear {
            canvas.rect(corner, cards::CARD_SIZE, Color::rgba(0.0, 0.0, 0.02, 0.55));
        }
        if height > 0.02 {
            canvas.frame(
                corner - Vec2::splat(PIXEL),
                cards::CARD_SIZE + Vec2::splat(2.0 * PIXEL),
                Color::WHITE.with_alpha(height),
            );
        }

        let tag: Vec2 = Vec2::new(middle, ware_corner(i, wares.len()).y + cards::CARD_SIZE.y + 36.0);
        let ink: Color = if dear { opaque(RED) } else { Color::WHITE };
        let coin: Vec2 = tag - Vec2::X * 21.0;
        canvas.disc(coin, 12.0, opaque(GOLD).lerp(Color::BLACK, 0.45));
        canvas.disc(coin, 9.0, opaque(GOLD));
        canvas.disc(coin - Vec2::splat(3.0), 3.0, opaque(GOLD).lerp(Color::WHITE, 0.7));
        canvas.text(&price.to_string(), tag + Vec2::new(-3.0, -12.0), Style::Medium, ink);
    }

    let leaving: f32 = lift.get(wares.len()).copied().unwrap_or(0.0);
    let corner: Vec2 = LEAVE_CENTER - LEAVE_SIZE / 2.0;
    canvas.rect(corner, LEAVE_SIZE, PANEL);
    canvas.frame(corner, LEAVE_SIZE, DIM.lerp(Color::WHITE, leaving));
    let words: Color = DIM.lerp(Color::WHITE, 0.4 + 0.6 * leaving);
    canvas.text_centered("LEAVE", MID, LEAVE_CENTER.y - 9.0, Style::Small, words);
    canvas.text_centered("A AND D, THEN ENTER, OR CLICK", MID, 699.0, Style::Fine, DIM);
}

/// How big each relic to choose from is drawn, how far apart, and where.
const RELIC_SIZE: Vec2 = Vec2::new(360.0, 270.0);
const RELIC_SPACING: f32 = 420.0;
const RELIC_TOP: f32 = 210.0;
/// How tall the beam of light over each relic's pedestal is, so that it stops
/// short of the words above.
const SHAFT_HEIGHT: f32 = 64.0 * PIXEL;

fn relic_corner(index: usize, count: usize) -> Vec2 {
    let column: f32 = index as f32 - (count as f32 - 1.0) / 2.0;
    Vec2::new(MID + column * RELIC_SPACING - RELIC_SIZE.x / 2.0, RELIC_TOP)
}

/// Which of `count` relics the cursor is on, if any.
pub fn relic_at(cursor: Vec2, count: usize) -> Option<usize> {
    (0..count).find(|&i: &usize| {
        let offset: Vec2 = cursor - relic_corner(i, count);
        (0.0..RELIC_SIZE.x).contains(&offset.x) && (0.0..RELIC_SIZE.y).contains(&offset.y)
    })
}

/// Draws the relics a boss left to choose one of, each with what it does and
/// which ship it is for.
pub fn draw_relics(
    canvas: &mut Canvas,
    art: &Art,
    bounds: Bounds,
    (relics, lift): (&[Relic], &[f32]),
    (age, time): (f32, f32),
) {
    draw_overlay(canvas, bounds, 0.9);
    if relics.is_empty() {
        Headline::new("NO RELICS LEFT", 210.0, Style::Large, GOLD).draw(canvas, age, time);
        let spare: String = format!("YOU HAVE THEM ALL: +{SPARE_RELIC} UPGRADE POINTS INSTEAD");
        canvas.text_centered(&spare, MID, 330.0, Style::Small, Color::WHITE);
        canvas.text_centered("ENTER, OR CLICK, TO GO ON", MID, 560.0, Style::Fine, DIM);
        return;
    }
    Headline::new("A RELIC LEFT BEHIND", 108.0, Style::Large, GOLD).draw(canvas, age, time);
    let shown: f32 = (age * 2.5).min(1.0);
    for (i, relic) in relics.iter().enumerate() {
        let corner: Vec2 = relic_corner(i, relics.len());
        let height: f32 = lift.get(i).copied().unwrap_or(0.0);
        let chosen: bool = height > 0.5;
        let tint: Rgb = relic.ship().map_or(GOLD, |ship: Ship| ship.stats().color);
        let middle: f32 = corner.x + RELIC_SIZE.x / 2.0;
        let stand: Vec2 = Vec2::new(middle, corner.y + 190.0);
        let raised: f32 = 22.0 * height * height * (3.0 - 2.0 * height);
        let bob: f32 = (time * 2.0 + i as f32 * 1.7).sin() * 6.0;
        let float: Vec2 = Vec2::new(middle, corner.y + 92.0 - raised + bob - (1.0 - shown) * 40.0);

        canvas.blend(Blend::Additive);
        let light: f32 = 0.07 + (0.15 + 0.06 * (time * 3.0).sin()) * height;
        let shaft: Color = opaque(tint).lerp(Color::WHITE, 0.5).with_alpha(light * shown);
        let beam: Vec2 = Vec2::new(art.shaft.size.x, SHAFT_HEIGHT);
        canvas.image_at(&art.shaft, stand - Vec2::new(beam.x / 2.0, beam.y), beam, shaft);
        let glow: f32 = 0.4 + 0.6 * height;
        canvas.halo(
            &art.glow,
            float,
            170.0,
            opaque(tint).with_alpha(0.35 * glow * shown),
            (time, i as f32),
        );
        if height > 0.02 {
            draw_orbit(canvas, art, (float, tint), time, (false, height));
            for k in 0..8 {
                let rise: f32 = (time * 0.35 + k as f32 * 0.37).fract();
                let mote: Vec2 = Vec2::new(middle + ((k as f32 * 2.3).sin() * 40.0), stand.y - rise * 170.0);
                canvas.square(mote, PIXEL, Color::rgba(1.0, 0.95, 0.75, (1.0 - rise) * 0.8 * height));
            }
        }
        canvas.blend(Blend::Alpha);
        canvas.image(&art.pedestal, stand, 1.0, Color::WHITE.with_alpha(shown));
        canvas.image(art.relic(*relic, time, chosen), float, 2.0, Color::WHITE.with_alpha(shown));
        if height > 0.02 {
            canvas.blend(Blend::Additive);
            draw_orbit(canvas, art, (float, tint), time, (true, height));
            canvas.blend(Blend::Alpha);
        }

        let name: Color = opaque(tint).lerp(Color::BLACK, 0.4 * (1.0 - height));
        canvas.text_centered(relic.name(), middle, corner.y + 232.0, Style::Medium, name);
        let owner: &str = relic.ship().map_or("ANY SHIP", Ship::name);
        canvas.text_centered(owner, middle, corner.y + 280.0, Style::Fine, DIM.lerp(Color::WHITE, 0.4));
        let words: Color = DIM.lerp(Color::WHITE, 0.5 + 0.5 * height);
        canvas.text_centered(relic.description(), middle, corner.y + 304.0, Style::Fine, words);
    }
    canvas.text_centered("A AND D, OR CLICK, TO CHOOSE ONE", MID, 560.0, Style::Fine, DIM);
}

/// Draws the half of the sparks circling a chosen relic that is in `front` of
/// it, or the half behind it, as `strong` as the relic is lifted.
fn draw_orbit(canvas: &mut Canvas, art: &Art, (center, tint): (Vec2, Rgb), time: f32, (front, strong): (bool, f32)) {
    for k in 0..10 {
        let spin: f32 = time * 1.6 + k as f32 * std::f32::consts::TAU / 10.0;
        if (spin.sin() >= 0.0) != front {
            continue;
        }
        let orbit: Vec2 = center + Vec2::new(spin.cos() * 70.0, spin.sin() * 22.0);
        canvas.sized(&art.glow, orbit, 20.0, opaque(tint).lerp(Color::WHITE, 0.4).with_alpha(strong));
    }
}

/// Where the relics a ship holds are listed on the pause screen, down both sides
/// of the menu: how far in from each side, from how far down, or from how high up
/// when there are many, how far down at most, and how far apart.
const HELD_SIDE: f32 = 50.0;
const HELD_TOP: f32 = 290.0;
const HELD_HIGHEST: f32 = 146.0;
const HELD_BOTTOM: f32 = 706.0;
const HELD_SPACING: f32 = 80.0;
const HELD_WIDTH: f32 = 330.0;

/// Where the list of `count` relics starts and how far apart its rows are, so
/// that all of them fit.
fn held_rows(count: usize) -> (f32, f32) {
    let rows: f32 = count.div_ceil(2).max(1) as f32;
    let spacing: f32 = HELD_SPACING.min((HELD_BOTTOM - HELD_HIGHEST) / rows);
    (HELD_TOP.min(HELD_BOTTOM - rows * spacing), spacing)
}

/// Draws the relics a ship holds, each with what it does, down both sides of the
/// pause menu.
pub fn draw_held_relics(canvas: &mut Canvas, art: &Art, relics: &[Relic], time: f32) {
    let (start, spacing): (f32, f32) = held_rows(relics.len());
    for (i, relic) in relics.iter().enumerate() {
        let left: f32 = if i % 2 == 0 {
            HELD_SIDE
        } else {
            VIEW_SIZE.x - HELD_SIDE - HELD_WIDTH
        };
        let top: f32 = start + (i / 2) as f32 * spacing;
        let tint: Rgb = relic.ship().map_or(GOLD, |ship: Ship| ship.stats().color);
        let icon: Vec2 = Vec2::new(left + 36.0, top + 30.0);
        canvas.blend(Blend::Additive);
        let room: f32 = spacing / 2.0;
        canvas.halo_in(
            &art.glow,
            icon,
            (80.0, room),
            opaque(tint).with_alpha(0.3),
            (time, i as f32 * 1.7),
        );
        canvas.blend(Blend::Alpha);
        canvas.image(art.relic(*relic, time + i as f32 * 0.4, true), icon, 1.0, Color::WHITE);
        canvas.text(relic.name(), Vec2::new(left + 84.0, top + 8.0), Style::Fine, opaque(tint));
        let words: Vec<String> = Style::Fine.wrap(relic.description(), HELD_WIDTH - 88.0);
        for (line, words) in words.iter().enumerate() {
            let pos: Vec2 = Vec2::new(left + 84.0, top + 26.0 + line as f32 * 14.0);
            canvas.text(words, pos, Style::Fine, DIM.lerp(Color::WHITE, 0.5));
        }
    }
}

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
    let mut summary: String = format!("{} - WAVE {}", world.players[0].loadout.ship.name(), world.wave);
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

    #[test]
    fn the_ships_of_a_full_crew_fit_in_the_lobby_without_touching() {
        const SHIP: f32 = 21.0 * PIXEL;
        let last: f32 = ABOARD_TOP + (crate::net::CREW - 1) as f32 * ABOARD_SPACING;
        assert!(ABOARD_SPACING > SHIP && last + SHIP / 2.0 <= LOBBY_TOP);
    }

    #[test]
    fn every_relic_held_fits_on_the_pause_screen() {
        for count in 0..=Relic::ALL.len() {
            let (start, spacing): (f32, f32) = held_rows(count);
            assert!(start >= HELD_HIGHEST - 0.1, "{count}");
            assert!(start + count.div_ceil(2) as f32 * spacing <= HELD_BOTTOM + 0.1, "{count}");
        }
        assert_eq!(held_rows(4), (HELD_TOP, HELD_SPACING));
    }

    #[test]
    fn every_item_and_ship_can_be_pointed_at() {
        for i in 0..OPTIONS_COUNT {
            let middle: Vec2 = Vec2::new(MID, OPTIONS_TOP + i as f32 * ITEM_SPACING + ITEM_SIZE.y / 2.0);
            assert_eq!(item_at(middle, OPTIONS_COUNT, OPTIONS_TOP), Some(i));
        }
        assert_eq!(item_at(Vec2::new(MID, OPTIONS_TOP - 5.0), OPTIONS_COUNT, OPTIONS_TOP), None);
        assert_eq!(item_at(Vec2::new(0.0, OPTIONS_TOP + 5.0), OPTIONS_COUNT, OPTIONS_TOP), None);

        for at in -CAROUSEL_REACH..=CAROUSEL_REACH {
            let (pos, size): (Vec2, Vec2) = berth(at as f32);
            assert!(pos.x >= 0.0 && pos.x + size.x <= VIEW_SIZE.x);
            if at.abs() <= (Ship::ALL.len() as i32 - 1) / 2 {
                assert_eq!(slot_at(pos + size / 2.0), Some(at));
            }
        }
        for front in 0..Ship::ALL.len() {
            let mut slots: Vec<i32> = (0..Ship::ALL.len()).map(|i: usize| slot(i, front)).collect();
            assert_eq!(slots[front], 0);
            slots.sort_unstable();
            slots.dedup();
            assert_eq!(slots.len(), Ship::ALL.len());
        }
    }

    #[test]
    fn every_weapon_name_leaves_room_for_a_damage_bar() {
        let widest: f32 = WeaponType::ALL
            .into_iter()
            .map(|w: WeaponType| Style::Fine.width(w.name()))
            .fold(0.0, f32::max);
        assert!(STATS_WIDTH - 36.0 - widest - STATS_GAP - STATS_NUMBER >= 60.0);
    }

    #[test]
    fn the_frame_limit_goes_round_both_ways_through_no_limit() {
        let round = |step: i32| -> Vec<Option<u32>> {
            std::iter::successors(Some(Some(60)), |limit: &Option<u32>| Some(turn_limit(*limit, step)))
                .take(LIMITS.len() + 2)
                .collect()
        };
        let up: Vec<Option<u32>> = LIMITS.into_iter().map(Some).chain([None, Some(60)]).collect();
        assert_eq!(round(1), up);
        assert_eq!(round(-1), up.into_iter().rev().collect::<Vec<Option<u32>>>());
        assert_eq!(turn_limit(Some(90), 1), Some(100));
        assert_eq!(turn_limit(Some(90), -1), Some(75));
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

    #[test]
    fn the_address_pad_types_a_port_and_erases_beside_joining() {
        assert_eq!(PAD_KEYS[11], ":");
        assert_eq!(PAD_KEYS[12], "<");
        let half: Vec2 = PAD_KEY / 2.0;
        for key in 0..PAD_KEYS.len() {
            assert_eq!(pad_key_at(pad_key_pos(key) + half), Some(key));
        }
        assert_eq!(pad_key_at(connect_pos() + CONNECT_SIZE / 2.0), Some(PAD_KEYS.len()));
        assert_eq!(pad_key_at(connect_pos() - Vec2::splat(200.0)), None);
    }
}
