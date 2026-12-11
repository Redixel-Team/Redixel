use redixel::prelude::{Color, GameContext, Vec2};

use crate::{
    art::Art,
    beyond, cards,
    common::{BOSS_EVERY, PIXEL, Rgb, opaque},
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
    view::{Bounds, Canvas, surface_size, ui_camera},
    weapon::WeaponType,
    world::{Stats, World},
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

    /// Runs the relics to choose from.
    pub fn relics(&mut self, ctx: &dyn GameContext<Action>, dt: f32, count: usize) -> Option<Pick> {
        let hovered: Option<usize> = ui_cursor(ctx).and_then(|pos: Vec2| relic_at(pos, count));
        let turn: i32 =
            i32::from(ctx.input().just_pressed(Action::Right)) - i32::from(ctx.input().just_pressed(Action::Left));
        self.run(ctx, dt, count, hovered, turn, 0)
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

pub const TITLE_ITEMS: [&str; 7] = [
    "START",
    "AETERNUM",
    "BOSS RUSH",
    "TRAINING",
    "MULTIPLAYER",
    "OPTIONS",
    "QUIT",
];
pub const TITLE_TOP: f32 = 324.0;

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
        canvas.text_centered(hint, MID, 606.0 + line as f32 * 21.0, Style::Fine, color);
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
pub const LOBBY_TOP: f32 = 408.0;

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
    Headline::new("CREW", 90.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);

    let (line, color): (String, Color) = match (&view.address, view.hosting, view.joined) {
        (Some(address), true, _) => (format!("TELL YOUR CREW TO JOIN {address}"), opaque(GOLD)),
        (None, true, _) => ("WAITING FOR A CREW".into(), opaque(GOLD)),
        (_, false, false) => ("REACHING THE HOST...".into(), DIM),
        (Some(address), false, true) => (format!("ABOARD {address}"), opaque(GREEN)),
        (None, false, true) => ("ABOARD".into(), opaque(GREEN)),
    };
    canvas.text_centered(&line, MID, 162.0, Style::Fine, color);

    for (i, berth) in berths.iter().enumerate() {
        let y: f32 = 210.0 + i as f32 * 42.0;
        let ship: Color = opaque(berth.ship.stats().color);
        canvas.image(
            art.ship(berth.ship, -std::f32::consts::FRAC_PI_2),
            Vec2::new(MID - 210.0, y + 9.0),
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

pub const BENCH_TOP: f32 = 96.0;

/// Draws what there is to call in and try out on a training ground, over it.
pub fn draw_bench(canvas: &mut Canvas, bounds: Bounds, menu: &Menu, labels: &[String], time: f32) {
    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("TRAINING", 36.0, Style::Large, BLUE).draw(canvas, f32::MAX, time);
    let items: Vec<&str> = labels.iter().map(String::as_str).collect();
    draw_list(canvas, &items, BENCH_TOP, menu.selected);
    let hint: &str = "A AND D, OR THE SIDES, TO CHOOSE   ENTER, OR THE MIDDLE, TO USE";
    canvas.text_centered(hint, MID, 690.0, Style::Fine, DIM.lerp(Color::WHITE, 0.3));
}

/// Where what each ship did over a run starts, and how wide it is for each.
const STATS_TOP: f32 = 570.0;
const STATS_WIDTH: f32 = 300.0;
/// How many weapons are shown for each ship, the ones that dealt the most.
const STATS_WEAPONS: usize = 3;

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
    const BAR: Vec2 = Vec2::new(96.0, 6.0);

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
    let rows = weapons
        .into_iter()
        .take(STATS_WEAPONS)
        .map(|(w, dealt): (WeaponType, f32)| (w.name(), opaque(w.color()), dealt))
        .chain((stats.other > 0.0).then_some(("OTHER", Color::WHITE, stats.other)));
    for (name, tint, dealt) in rows {
        y += 18.0;
        canvas.text(name, Vec2::new(left, y), Style::Fine, light);
        let bar: Vec2 = Vec2::new(left + WIDTH - BAR.x - 48.0, y + 4.0);
        canvas.bar(bar, BAR, dealt / most, tint.with_alpha(light.a));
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

/// How big each relic to choose from is drawn, how far apart, and where.
const RELIC_SIZE: Vec2 = Vec2::new(360.0, 270.0);
const RELIC_SPACING: f32 = 420.0;
const RELIC_TOP: f32 = 210.0;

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
pub fn draw_relics(canvas: &mut Canvas, bounds: Bounds, menu: &Menu, relics: &[Relic], (age, time): (f32, f32)) {
    draw_overlay(canvas, bounds, MENU_SHADE);
    Headline::new("A RELIC LEFT BEHIND", 108.0, Style::Large, GOLD).draw(canvas, age, time);
    for (i, relic) in relics.iter().enumerate() {
        let corner: Vec2 = relic_corner(i, relics.len());
        let chosen: bool = menu.selected == i;
        let tint: Rgb = relic.ship().map_or(GOLD, |ship: Ship| ship.stats().color);
        let edge: Color = if chosen {
            opaque(tint)
        } else {
            opaque(tint).lerp(Color::BLACK, 0.6)
        };
        canvas.rect(corner, RELIC_SIZE, PANEL);
        canvas.frame(corner, RELIC_SIZE, edge);
        let middle: f32 = corner.x + RELIC_SIZE.x / 2.0;
        let glow: f32 = if chosen { 0.8 + 0.2 * (time * 4.0).sin() } else { 0.45 };
        canvas.disc(Vec2::new(middle, corner.y + 78.0), 33.0, opaque(tint).with_alpha(0.25 * glow));
        canvas.disc(
            Vec2::new(middle, corner.y + 78.0),
            18.0,
            opaque(tint).lerp(Color::WHITE, 0.4).with_alpha(glow),
        );
        canvas.text_centered(relic.name(), middle, corner.y + 135.0, Style::Medium, opaque(tint));
        let owner: &str = relic.ship().map_or("ANY SHIP", Ship::name);
        canvas.text_centered(owner, middle, corner.y + 177.0, Style::Fine, DIM.lerp(Color::WHITE, 0.4));
        canvas.text_centered(relic.description(), middle, corner.y + 213.0, Style::Fine, Color::WHITE);
    }
    canvas.text_centered("A AND D, OR CLICK, TO CHOOSE ONE", MID, 531.0, Style::Fine, DIM);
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
    let reached: String = if world.rush {
        format!("BOSS RUSH - {} BOSSES DOWN", (world.wave / BOSS_EVERY).saturating_sub(1))
    } else {
        format!("WAVE {}", world.wave)
    };
    let mut summary: String = format!("{} - {reached}", world.players[0].loadout.ship.name());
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
            (BENCH_TOP, crate::game::training::ITEMS),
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
