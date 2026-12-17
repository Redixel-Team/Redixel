use redixel::prelude::{
    AudioChannel, Bloom, Camera2d, Color, Game, GameContext, KeyCode, Layer, MouseButton, Touch, Vec2,
};

pub mod online;

use crate::{
    art::Art,
    audio::{Audio, Sfx, Track},
    beyond,
    cards::{self, PICK_TIME, Table},
    common::{PIXEL, Rgb},
    deck::{Card, Tier},
    enemy::WaveEvent,
    hud::{self, Crosshair},
    link::Link,
    menu::{self, Menu, OptionsView, Pick, ui_cursor},
    net::Stage,
    render,
    sector::{Sector, Voyage},
    ship::Ship,
    touch::{self, Button, Look, TouchPad},
    tree::{self, TreeSpot},
    upgrade::Loadout,
    view::{
        Bounds, Canvas, FollowCamera, SLACK_HUD, SLACK_THUMBS, resolution_for, set_small_interface, set_wide_view,
        small_interface, surface_size, ui_camera, visible_size, wide_view,
    },
    weapon::WeaponType,
    world::{Cue, Player, PlayerInput, World},
};

/// The wave fought behind the title screen, late enough for a varied crowd.
const DEMO_WAVE: u32 = 9;

/// The longest step the simulation takes, so a stall cannot turn into a leap.
const MAX_STEP: f32 = 1.0 / 30.0;

/// How long menus ignore input, so that a click meant as a shot does nothing.
const MENU_LOCK: f32 = 0.25;
const CARD_LOCK: f32 = 0.4;
const TREE_LOCK: f32 = 0.4;
const BRIEFING_LOCK: f32 = 0.6;
const END_LOCK: f32 = 0.8;

/// How quickly what is on offer, a merchant's wares or relics, rises to the
/// cursor and settles back: the share of the way left that is covered each
/// second, as an exponent.
const LIFT_EASE: f32 = 12.0;

/// The glow of the whole map. The interface stays crisp.
const BLOOM: Bloom = Bloom {
    threshold: 0.5,
    intensity: 1.0,
    below:     Layer::UI,
};

/// How dark every other row of pixels gets, as on an old monitor.
const SCANLINES: f32 = 0.18;

/// How long the wheel has to rest before it swaps weapons again, in seconds.
const WHEEL_REST: f32 = 0.15;

/// How long the crosshair shows that something was hit, or destroyed, in seconds.
const HIT_MARK: f32 = 0.12;
const KILL_MARK: f32 = 0.3;

/// How far ahead of the ship a thumb on the right stick aims.
const AIM_AHEAD: f32 = 300.0;

/// How slow the music gets while time does, and how soon.
const SLOW_MUSIC: (f32, f32) = (0.55, 0.3);

/// How much a volume changes at a time.
const VOLUME_STEP: f32 = 0.1;

/// The player's input action set, bound to keyboard and mouse in `on_start`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Shoot,
    Charge,
    Ability,
    Swap,
    Confirm,
    Upgrades,
    First,
    Second,
    Third,
    Pause,
    Back,
}

/// The screen being shown. Those that open over another keep it to go back to.
///
/// - `Hangar`: choosing the ship to fly the `run` in.
/// - `Overture`: on the way there.
/// - `Briefing`: about the sector just reached.
/// - `Routes`: picking one leads to the next sector.
/// - `Cards`: picking one leads to the upgrades.
/// - `Multiplayer`: choosing between hosting a run and joining one.
/// - `Join`: typing the `address` of a host.
/// - `Lobby`: waiting for a crew, to fly the run of that `mode`.
/// - `Upgrades`: `age` is how long it has been open, and `between_waves` whether
///   leaving it starts the next wave.
/// - `Ended`: the run is over, or the final wave `won`. `age` is how long ago.
/// - `Relics`: what a boss left behind, to keep one of.
enum Phase {
    Title(Menu),
    Multiplayer(Menu),
    Join {
        address: String,
    },
    Lobby {
        menu: Menu,
        mode: crate::world::RunMode,
    },
    Hangar {
        menu: Menu,
        run:  Run,
    },
    Overture {
        age: f32,
    },
    Briefing {
        age: f32,
    },
    Playing,
    Routes {
        menu:   Menu,
        routes: Box<[Sector; 2]>,
        age:    f32,
    },
    Cards {
        menu:  Menu,
        table: Table,
    },
    Upgrades {
        age:           f32,
        between_waves: bool,
    },
    Paused {
        menu:   Menu,
        resume: Box<Phase>,
    },
    Options {
        menu: Menu,
        back: Box<Phase>,
    },
    Ended {
        menu:   Menu,
        won:    bool,
        record: bool,
        age:    f32,
    },
    /// Relics to choose one of, how far each is lifted towards the cursor, and
    /// how long they have been shown.
    Relics {
        menu:   Menu,
        relics: Vec<crate::relic::Relic>,
        lift:   Vec<f32>,
        age:    f32,
    },
    /// A merchant's stall: its wares, those already bought, how far each of
    /// them and the way out are lifted towards the cursor, and how long it has
    /// been open.
    Shop {
        menu:  Menu,
        wares: Vec<crate::stop::Ware>,
        sold:  Vec<bool>,
        lift:  Vec<f32>,
        age:   f32,
    },
}

/// What a run flown alone is: the campaign, or AETERNUM beyond it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    Campaign,
    Aeternum,
}

impl Phase {
    fn title() -> Self {
        Phase::Title(Menu::new(MENU_LOCK))
    }

    /// `relics` just offered, to choose one of.
    pub(crate) fn relics(relics: Vec<crate::relic::Relic>) -> Self {
        Phase::Relics {
            menu: Menu::new(CARD_LOCK),
            lift: vec![0.0; relics.len()],
            relics,
            age: 0.0,
        }
    }

    /// A merchant's stall just opened, selling `wares`.
    pub(crate) fn shop(wares: Vec<crate::stop::Ware>) -> Self {
        Phase::Shop {
            menu: Menu::new(0.0),
            sold: vec![false; wares.len()],
            lift: vec![0.0; wares.len() + 1],
            wares,
            age: 0.0,
        }
    }

    fn hangar(run: Run) -> Self {
        Phase::Hangar {
            menu: Menu::new(MENU_LOCK),
            run,
        }
    }

    fn paused(resume: Phase) -> Self {
        Phase::Paused {
            menu:   Menu::new(0.0),
            resume: Box::new(resume),
        }
    }

    fn options(back: Phase) -> Self {
        Phase::Options {
            menu: Menu::new(0.0),
            back: Box::new(back),
        }
    }

    /// The upgrades, on the way to the next wave.
    fn between_waves() -> Self {
        Phase::Upgrades {
            age:           0.0,
            between_waves: true,
        }
    }

    /// What this screen means for the crew of a run flown together, if anything.
    fn stage(&self) -> Option<Stage> {
        match self.root() {
            Phase::Playing
            | Phase::Upgrades {
                between_waves: false, ..
            } => Some(Stage::Playing),
            Phase::Upgrades { .. } => Some(Stage::Upgrades),
            Phase::Ended { won, .. } => Some(Stage::Ended { won: *won }),
            Phase::Lobby { .. } => Some(Stage::Lobby),
            _ => None,
        }
    }

    /// The screen at the bottom of it all.
    fn root(&self) -> &Phase {
        match self {
            Phase::Paused { resume: under, .. } | Phase::Options { back: under, .. } => under.root(),
            phase => phase,
        }
    }
}

/// The game around a [`World`]: screens, input, and sound.
pub struct Voidstrike {
    world:      World,
    phase:      Phase,
    camera:     FollowCamera,
    best:       u32,
    shake:      bool,
    scanlines:  bool,
    numbers:    bool,
    fps_limit:  Option<u32>,
    slowed:     bool,
    clocks:     render::Clocks,
    art:        Option<Art>,
    audio:      Option<Audio>,
    wheel_rest: f32,
    hit_mark:   f32,
    kill_mark:  f32,
    pad:        TouchPad,
    link:       Option<Link>,
    me:         usize,
    address:    String,
    notice:     Option<&'static str>,
    invite:     Option<online::Invite>,
    tick:       u64,
    heard:      Vec<Cue>,
}

impl Voidstrike {
    /// Opens on the title screen, with a demo battle behind it.
    pub fn new() -> Self {
        Self {
            world:      Self::demo(),
            phase:      Phase::title(),
            camera:     FollowCamera::new(),
            best:       0,
            shake:      true,
            scanlines:  true,
            numbers:    false,
            fps_limit:  None,
            slowed:     false,
            clocks:     render::Clocks::default(),
            art:        None,
            audio:      None,
            wheel_rest: 0.0,
            hit_mark:   0.0,
            kill_mark:  0.0,
            pad:        TouchPad::default(),
            link:       None,
            me:         0,
            address:    String::new(),
            notice:     None,
            invite:     None,
            tick:       0,
            heard:      Vec::new(),
        }
    }

    fn demo() -> World {
        let mut world: World = World::new(0, Ship::Vanguard, DEMO_WAVE);
        world.demo = true;
        world
    }

    /// Follows the thumbs on the screen. Playing by touch starts with the first one,
    /// and ends with a key to move by.
    fn follow_thumbs(&mut self, ctx: &mut dyn GameContext<Action>) {
        let surface: Vec2 = surface_size(ctx);
        let screen: Camera2d = ui_camera(surface);
        let touches: Vec<Touch> = ctx.input().touches().to_vec();
        let playing: bool = matches!(self.phase, Phase::Playing);
        let to_screen = |pos: Vec2| -> Vec2 { screen.screen_to_world(pos, surface) };
        self.pad.update(&touches, to_screen, Bounds::new(surface), playing);

        let keys: bool = [Action::Up, Action::Down, Action::Left, Action::Right]
            .into_iter()
            .any(|action: Action| ctx.input().held(action));
        if keys {
            self.pad.active = false;
            self.pad.clear();
        }
    }

    /// Draws in whole pixels, whatever size the window is by now, showing more of
    /// the map once it fills the screen, but not on a phone, where it always does.
    fn fit_window(&self, ctx: &mut dyn GameContext<Action>) {
        set_wide_view(ctx.fullscreen() && !self.pad.active);
        ctx.set_internal_resolution(None);
        let window: Vec2 = surface_size(ctx);
        ctx.set_internal_resolution(Some(resolution_for(window, small_interface() || wide_view())));
    }

    fn read_input(&self, ctx: &dyn GameContext<Action>) -> PlayerInput {
        if self.pad.active {
            let aim: Option<Vec2> = self.pad.aim();
            return PlayerInput {
                direction: self.pad.steer(),
                aim:       aim.map(|dir: Vec2| self.world.players[self.me].pos + dir * AIM_AHEAD),
                shoot:     aim.is_some(),
                charge:    self.pad.held(Button::Charge),
                ability:   self.pad.held(Button::Ability),
                swap:      self.pad.tapped(Button::Swap),
            };
        }

        let axis = |negative: Action, positive: Action| -> f32 {
            f32::from(ctx.input().held(positive)) - f32::from(ctx.input().held(negative))
        };
        let surface: Vec2 = surface_size(ctx);
        let view: Camera2d = self.camera.view(surface);

        PlayerInput {
            direction: Vec2::new(axis(Action::Left, Action::Right), axis(Action::Up, Action::Down)),
            aim:       ctx
                .input()
                .mouse_position()
                .map(|pos: Vec2| view.screen_to_world(pos, surface)),
            shoot:     ctx.input().held(Action::Shoot),
            charge:    ctx.input().held(Action::Charge),
            ability:   ctx.input().held(Action::Ability),
            swap:      ctx.input().just_pressed(Action::Swap) || self.wheel_turned(ctx),
        }
    }

    /// Whether the wheel just started turning. A single flick can go on for
    /// several frames.
    fn wheel_turned(&self, ctx: &dyn GameContext<Action>) -> bool {
        ctx.input().scroll_delta().y != 0.0 && self.wheel_rest <= 0.0
    }

    fn sound(&self, ctx: &mut dyn GameContext<Action>, effect: Sfx, volume: f32) {
        if let Some(audio) = &self.audio {
            audio.play(ctx, effect, volume, 1.0);
        }
    }

    fn play_cues(&mut self, ctx: &mut dyn GameContext<Action>) {
        let cues: Vec<Cue> = std::mem::take(&mut self.world.cues);
        if self.hosting() {
            self.heard.extend(cues.iter().copied());
        }
        let variety: f32 = (self.world.time * 17.0).fract();
        if cues.contains(&Cue::Hit) {
            self.hit_mark = HIT_MARK;
        }
        if cues.contains(&Cue::Kill) || cues.contains(&Cue::BossDeath) {
            self.kill_mark = KILL_MARK;
        }
        if let Some(audio) = &self.audio {
            for cue in cues {
                audio.play_cue(ctx, cue, variety);
            }
        }
    }

    /// Drags the music down while this pilot's ship holds time back, and lets it
    /// pick up again after.
    fn bend_music(&mut self, ctx: &mut dyn GameContext<Action>) {
        let player: &Player = &self.world.players[self.me];
        let slowed: bool =
            matches!(self.phase, Phase::Playing) && player.boosting && player.loadout.ship == Ship::Chrono;
        if std::mem::replace(&mut self.slowed, slowed) != slowed {
            let (speed, fade): (f32, f32) = if slowed { SLOW_MUSIC } else { (1.0, 0.5) };
            ctx.set_music_speed(speed, fade);
        }
    }

    /// The music that goes with the current screen.
    fn track(&self) -> Option<Track> {
        match self.phase.root() {
            Phase::Title(_)
            | Phase::Multiplayer(_)
            | Phase::Join { .. }
            | Phase::Lobby { .. }
            | Phase::Hangar { .. } => Some(Track::Title),
            Phase::Ended { .. } | Phase::Overture { .. } => None,
            Phase::Routes { .. } | Phase::Shop { .. } if self.world.voyage.is_some() => Some(Track::Map),
            _ => Some(Track::of(&self.world)),
        }
    }

    /// Runs the current screen for one frame and returns the one to show next.
    fn advance(&mut self, phase: Phase, ctx: &mut dyn GameContext<Action>, dt: f32) -> Phase {
        let back: bool = ctx.input().just_pressed(Action::Back);

        let online: bool = self.link.is_some();
        let over_battle: bool = !matches!(phase, Phase::Playing) && phase.stage() == Some(Stage::Playing);
        if online
            && over_battle
            && let Some(next) = self.keep_flying(ctx, dt)
        {
            return next;
        }

        match phase {
            Phase::Title(menu) => self.run_title(menu, ctx, dt, back),
            Phase::Multiplayer(menu) => self.run_multiplayer(menu, ctx, dt, back),
            Phase::Join { address } => self.run_join(address, ctx, back),
            Phase::Lobby { menu, mode } => self.run_lobby((menu, mode), ctx, dt, back),
            Phase::Hangar { menu, run } => self.run_hangar((menu, run), ctx, dt, back),
            Phase::Overture { age } => self.run_overture(age, ctx, dt, back),
            Phase::Briefing { age } => self.run_briefing(age + dt, ctx, back),
            Phase::Playing => self.run_battle(ctx, dt, back),
            Phase::Routes { menu, routes, age } => self.run_routes(menu, (routes, age), ctx, dt, back),
            Phase::Cards { menu, table } => self.run_cards(menu, table, ctx, dt, back),
            Phase::Upgrades { age, between_waves } => self.run_upgrades(age, between_waves, ctx, dt, back),
            Phase::Paused { menu, resume } => self.run_pause(menu, resume, ctx, dt, back),
            Phase::Options { menu, back: under } => self.run_options(menu, under, ctx, dt, back),
            Phase::Ended { menu, won, record, age } => self.run_end(menu, (won, record, age), ctx, dt, back),
            Phase::Relics {
                menu,
                relics,
                lift,
                age,
            } => self.run_relics(menu, (relics, lift, age), ctx, dt, back),
            Phase::Shop {
                menu,
                wares,
                sold,
                lift,
                age,
            } => self.run_shop(menu, (wares, sold, lift, age), ctx, dt, back),
        }
    }

    /// Runs a list of items, with the sounds of moving around and picking.
    fn run_list(
        &self,
        menu: &mut Menu,
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        count: usize,
        top: f32,
    ) -> Option<Pick> {
        let before: usize = menu.selected;
        let pick: Option<Pick> = menu.list(ctx, dt, count, top);
        if pick.is_some() {
            self.sound(ctx, Sfx::Select, 0.5);
        } else if menu.selected != before {
            self.sound(ctx, Sfx::Move, 0.4);
        }
        pick
    }

    fn run_demo(&mut self, dt: f32) {
        let autopilot: PlayerInput = self.world.autopilot(0);
        self.world.step(dt, &autopilot);
        self.world.cues.clear();
        if self.world.wave_cleared() {
            self.world.start_wave(DEMO_WAVE);
        }
    }

    fn run_title(&mut self, mut menu: Menu, ctx: &mut dyn GameContext<Action>, dt: f32, back: bool) -> Phase {
        self.run_demo(dt);
        let pick: Option<Pick> = self.run_list(&mut menu, ctx, dt, menu::TITLE_ITEMS.len(), menu::TITLE_TOP);

        if pick.is_some() {
            self.notice = None;
        }
        match pick.filter(|p: &Pick| p.pressed).map(|p: Pick| p.item) {
            Some(0) => Phase::hangar(Run::Campaign),
            Some(1) => Phase::hangar(Run::Aeternum),
            Some(2) => Phase::Multiplayer(Menu::new(0.0)),
            Some(3) => Phase::options(Phase::Title(menu)),
            picked => {
                if back || picked.is_some() {
                    ctx.exit();
                }
                Phase::Title(menu)
            }
        }
    }

    fn run_hangar(
        &mut self,
        (mut menu, run): (Menu, Run),
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.run_demo(dt);
        let before: usize = menu.selected;
        let pick: Option<Pick> = menu.ships(ctx, dt);
        if menu.selected != before {
            self.sound(ctx, Sfx::Move, 0.4);
        }

        if let Some(pick) = pick {
            self.sound(ctx, Sfx::Ready, 0.6);
            return self.start_run(ctx, Ship::ALL[pick.item], run);
        }
        if back {
            Phase::title()
        } else {
            Phase::Hangar { menu, run }
        }
    }

    fn run_overture(&mut self, age: f32, ctx: &mut dyn GameContext<Action>, dt: f32, back: bool) -> Phase {
        let before: usize = beyond::letters_fallen(age);
        let age: f32 = age + dt;
        let fallen: usize = beyond::letters_fallen(age);
        if fallen > before
            && let Some(audio) = &self.audio
        {
            let last: bool = fallen == beyond::letters_fallen(f32::MAX);
            let (effect, volume): (Sfx, f32) = if last { (Sfx::Reveal, 1.0) } else { (Sfx::Crash, 0.45) };
            audio.play(ctx, effect, volume, if last { 0.8 } else { 0.55 + 0.04 * fallen as f32 });
        }

        if age > beyond::OVERTURE_TIME || (Self::moving_on(ctx, back) && age > MENU_LOCK) {
            Phase::Briefing { age: 0.0 }
        } else {
            Phase::Overture { age }
        }
    }

    /// Says what there is to know about the sector just reached, until told to
    /// get on with it.
    fn run_briefing(&mut self, age: f32, ctx: &mut dyn GameContext<Action>, back: bool) -> Phase {
        if age > beyond::BRIEFING_TIME || (Self::moving_on(ctx, back) && age > BRIEFING_LOCK) {
            self.sound(ctx, Sfx::Select, 0.5);
            return Phase::Playing;
        }
        Phase::Briefing { age }
    }

    /// Whether the player has seen enough.
    fn moving_on(ctx: &dyn GameContext<Action>, back: bool) -> bool {
        back || ctx.input().just_pressed(Action::Shoot) || ctx.input().just_pressed(Action::Confirm)
    }

    fn run_routes(
        &mut self,
        mut menu: Menu,
        (routes, age): (Box<[Sector; 2]>, f32),
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.world.settle(dt);
        let before: usize = menu.selected;
        let locked: Option<usize> = self.my_vote();
        let pick: Option<Pick> = match locked {
            Some(way) => {
                menu.selected = way;
                None
            }
            None => menu.routes(ctx, dt),
        };
        if menu.selected != before {
            self.sound(ctx, Sfx::Move, 0.4);
        }

        let chosen: Option<usize> = if self.link.is_some() {
            let asked: Option<usize> = pick.as_ref().map(|p: &Pick| p.item);
            if asked.is_some() && !self.waiting() {
                self.sound(ctx, Sfx::Select, 0.6);
            }
            self.vote(ctx, asked)
        } else {
            pick.as_ref().map(|p: &Pick| p.item)
        };
        if let Some(way) = chosen {
            let route: Sector = routes[way].clone();
            self.sound(ctx, Sfx::Warp, 0.8);
            self.world.crossing = Some(self.world.voyage.is_none() && !route.stopover);
            if !route.stopover {
                self.world.embark(route.clone());
            }
            return self.stop_at(route.stop, ctx);
        }
        let stay: Phase = Phase::Routes {
            menu,
            routes,
            age: age + dt,
        };
        if back { Phase::paused(stay) } else { stay }
    }

    fn run_battle(&mut self, ctx: &mut dyn GameContext<Action>, dt: f32, back: bool) -> Phase {
        let input: PlayerInput = self.read_input(ctx);
        let clearing: bool = self.world.clear_time() > 0.0;
        if self.guesting() {
            self.steer(ctx, &input);
            self.world.drift(dt);
        } else {
            self.fly_crew(input, dt);
        }
        self.play_cues(ctx);
        if self.world.clear_time() > 0.0 && !clearing {
            self.sound(ctx, Sfx::Clear, 0.7);
        }

        if !self.guesting()
            && let Some(next) = self.after_step(ctx)
        {
            return next;
        }
        if ctx.input().just_pressed(Action::Upgrades) || self.pad.tapped(Button::Upgrades) {
            return Phase::Upgrades {
                age:           0.0,
                between_waves: false,
            };
        }

        if back || ctx.input().just_pressed(Action::Pause) || self.pad.tapped(Button::Pause) {
            Phase::paused(Phase::Playing)
        } else {
            Phase::Playing
        }
    }

    /// Where a step of the run led, on the game running it: the end of the run,
    /// or of the wave.
    fn after_step(&mut self, ctx: &mut dyn GameContext<Action>) -> Option<Phase> {
        if self.world.all_down() {
            self.sound(ctx, Sfx::GameOver, 0.8);
            return Some(self.end_run(false));
        }
        if self.world.victorious() {
            self.sound(ctx, Sfx::Victory, 0.9);
            return Some(self.end_run(true));
        }
        self.world.wave_cleared().then(|| self.reward(ctx))
    }

    /// Rewards the wave just cleared: with cards, every so often, and then with
    /// a point to spend.
    fn reward(&mut self, ctx: &mut dyn GameContext<Action>) -> Phase {
        self.world.finish_wave();
        self.share_loadouts(ctx);
        if !self.world.earns_cards() {
            return Phase::between_waves();
        }

        self.world.relic_due =
            self.world.risk_wave || (self.world.event == WaveEvent::Boss && self.world.roll_boss_relic());
        if self.world.relic_due {
            self.world.make_up_for_relics();
            self.share_loadouts(ctx);
        }
        self.deal_crew(ctx);
        self.sound(ctx, Sfx::Deal, 0.6);
        Phase::Cards {
            menu:  Menu::new(0.0),
            table: Table::new(self.world.deal(self.me)),
        }
    }

    fn run_cards(
        &mut self,
        mut menu: Menu,
        mut table: Table,
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.world.settle(dt);
        let revealed: Vec<bool> = table.revealed();
        let was_open: bool = table.is_open();
        table.step(dt);

        if let Some((index, since)) = table.picked {
            if since < PICK_TIME {
                return Phase::Cards { menu, table };
            }
            self.play_card(table.cards[index]);
            self.pick_card(ctx, index);
            if std::mem::take(&mut self.world.relic_due) {
                self.sound(ctx, Sfx::Reveal, 0.7);
                return Phase::relics(self.world.relics_for(self.me));
            }
            return Phase::between_waves();
        }
        if back {
            return Phase::paused(Phase::Cards { menu, table });
        }

        let click: bool = ctx.input().just_pressed(Action::Shoot) || ctx.input().just_pressed(Action::Confirm);
        if !was_open && click && table.age > CARD_LOCK {
            table.skip();
        }
        self.reveal(&table, &revealed, ctx);
        if !was_open {
            return Phase::Cards { menu, table };
        }

        let before: (usize, Option<usize>) = (menu.selected, table.pointed);
        let count: usize = table.cards.len();
        let pick: Option<Pick> = menu.cards(ctx, dt, count);
        let confirmed: bool = ctx.input().just_pressed(Action::Confirm);
        let turned: bool = menu.selected != before.0
            && ui_cursor(ctx).and_then(|pos: Vec2| cards::card_at(pos, count)) != Some(menu.selected);
        let keyed: bool = turned || (confirmed && before.1.is_none());
        table.point(ui_cursor(ctx), keyed.then_some(menu.selected));

        match pick {
            Some(pick) if !(confirmed && before.1.is_none()) => {
                table.picked = Some((pick.item, 0.0));
                self.sound(ctx, Sfx::Upgrade, 0.7);
            }
            _ if table.pointed.is_some() && table.pointed != before.1 => self.sound(ctx, Sfx::Move, 0.4),
            _ => {}
        }
        Phase::Cards { menu, table }
    }

    /// Makes the noise of cards turning over, other than the ones that already
    /// had.
    fn reveal(&mut self, table: &Table, before: &[bool], ctx: &mut dyn GameContext<Action>) {
        let after: Vec<bool> = table.revealed();
        let turned: f32 = after.iter().filter(|up: &&bool| **up).count() as f32;
        let tier: Option<Tier> = (0..after.len())
            .filter(|&i: &usize| after[i] && !before[i])
            .map(|i: usize| table.cards[i].tier())
            .max();

        let (sound, volume, pitch): (Sfx, f32, f32) = match tier {
            None => return,
            Some(Tier::Steel) => (Sfx::Flip, 0.55, 0.88 + 0.12 * turned),
            Some(Tier::Solar) => (Sfx::Flip, 0.8, 0.88 + 0.12 * turned),
            Some(Tier::Void) => (Sfx::Reveal, 0.9, 1.0),
        };
        if tier == Some(Tier::Void) {
            self.world.fx.add_shake(22.0);
        }
        if let Some(audio) = &self.audio {
            audio.play(ctx, sound, volume, pitch);
        }
    }

    fn run_relics(
        &mut self,
        mut menu: Menu,
        (relics, mut lift, age): (Vec<crate::relic::Relic>, Vec<f32>, f32),
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.world.settle(dt);
        let before: usize = menu.selected;
        let pick: Option<Pick> = menu.relics(ctx, dt, relics.len());
        if menu.selected != before {
            self.sound(ctx, Sfx::Move, 0.4);
        }
        if let Some(pick) = pick.filter(|p: &Pick| p.pressed) {
            if let Some(&relic) = relics.get(pick.item) {
                self.world.take_relic(self.me, relic);
                self.ask_relic(ctx, relic);
            }
            let (pos, color): (Vec2, Rgb) = (self.world.players[self.me].pos, self.world.ship_color(self.me));
            self.world.fx.spawn_ring(pos, 160.0, color);
            self.sound(ctx, Sfx::Upgrade, 0.8);
            return Phase::between_waves();
        }
        lift_towards(&mut lift, menu.selected, dt);
        let stay: Phase = Phase::Relics {
            menu,
            relics,
            lift,
            age: age + dt,
        };
        if back { Phase::paused(stay) } else { stay }
    }

    /// Runs a merchant's stall: buys what is chosen, if there are the points for
    /// it, until the way out is.
    fn run_shop(
        &mut self,
        mut menu: Menu,
        (wares, mut sold, mut lift, age): (Vec<crate::stop::Ware>, Vec<bool>, Vec<f32>, f32),
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.world.settle(dt);
        let before: usize = menu.selected;
        let pick: Option<Pick> = menu.shop(ctx, dt, wares.len());
        if menu.selected != before {
            self.sound(ctx, Sfx::Move, 0.4);
        }
        if let Some(pick) = pick.filter(|p: &Pick| p.pressed) {
            let Some(&ware) = wares.get(pick.item) else {
                self.sound(ctx, Sfx::Select, 0.5);
                return Phase::between_waves();
            };
            if !sold[pick.item] && self.world.buy(self.me, ware) {
                sold[pick.item] = true;
                self.ask_buy(ctx, pick.item);
                self.share_loadouts(ctx);
                let (pos, color): (Vec2, Rgb) = (self.world.players[self.me].pos, self.world.ship_color(self.me));
                self.world.fx.spawn_ring(pos, 120.0, color);
                self.sound(ctx, Sfx::Upgrade, 0.8);
            } else {
                self.sound(ctx, Sfx::Block, 0.5);
            }
        }
        lift_towards(&mut lift, menu.selected, dt);
        let stay: Phase = Phase::Shop {
            menu,
            wares,
            sold,
            lift,
            age: age + dt,
        };
        if back { Phase::paused(stay) } else { stay }
    }

    fn play_card(&mut self, card: Card) {
        self.world.play(self.me, card);
        let (pos, color): (Vec2, Rgb) = (self.world.players[self.me].pos, self.world.ship_color(self.me));
        self.world.fx.spawn_ring(pos, 120.0, color);
    }

    fn run_upgrades(
        &mut self,
        age: f32,
        between_waves: bool,
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        if between_waves || self.link.is_none() {
            self.world.settle(dt);
        }
        let age: f32 = age + dt;
        let stay: Phase = Phase::Upgrades { age, between_waves };
        if between_waves && self.waiting() {
            return if self.ready_up(ctx) { self.onward(ctx) } else { stay };
        }
        if age < TREE_LOCK {
            return stay;
        }
        if back && between_waves {
            return Phase::paused(stay);
        }

        let click: bool = ctx.input().just_pressed(Action::Shoot);
        let spot: Option<TreeSpot> = ui_cursor(ctx)
            .filter(|_: &Vec2| click)
            .and_then(|pos: Vec2| tree::tree_spot(self.world.players[self.me].loadout.ship, pos));
        if let Some(TreeSpot::Upgrade(upgrade)) = spot {
            let taken: bool = self.world.take_upgrade(self.me, upgrade);
            if taken {
                self.ask_upgrade(ctx, upgrade);
            }
            self.sound(ctx, if taken { Sfx::Upgrade } else { Sfx::Move }, 0.6);
            return stay;
        }

        let keys: bool = ctx.input().just_pressed(Action::Confirm) || ctx.input().just_pressed(Action::Upgrades);
        if !keys && !back && spot != Some(TreeSpot::Button) {
            return stay;
        }
        if !between_waves {
            return Phase::Playing;
        }
        if self.ready_up(ctx) { self.onward(ctx) } else { stay }
    }

    /// Stops on the way chosen, if it stops anywhere, and goes on from there.
    fn stop_at(&mut self, stop: Option<crate::stop::Stop>, ctx: &mut dyn GameContext<Action>) -> Phase {
        use crate::stop::Stop;
        match stop {
            Some(Stop::Workshop) => self.world.rework(),
            Some(Stop::Risk) => self.world.risky = true,
            Some(Stop::Merchant) => {
                self.world.relic_due = false;
                self.open_shops(ctx);
                self.sound(ctx, Sfx::Deal, 0.6);
                return Phase::shop(self.world.wares(self.me));
            }
            Some(Stop::Altar) => {
                self.world.sacrifice();
                self.world.make_up_for_relics();
                self.share_loadouts(ctx);
                self.tell_stop(ctx, Stop::Altar);
                self.sound(ctx, Sfx::Reveal, 0.7);
                return Phase::relics(self.world.relics_for(self.me));
            }
            None => {}
        }
        self.depart(ctx)
    }

    /// Starts the next wave on the way chosen: beyond known space with its
    /// overture, into a new sector with its briefing, or straight on.
    fn depart(&mut self, ctx: &mut dyn GameContext<Action>) -> Phase {
        let leaving: bool = self.world.crossing.unwrap_or(false);
        let beyond: bool = self.world.voyage.is_some();
        self.next_wave(ctx);
        match () {
            _ if leaving => Phase::Overture { age: 0.0 },
            _ if beyond => Phase::Briefing { age: 0.0 },
            _ => Phase::Playing,
        }
    }

    /// Goes on from the upgrades to the next wave, or to the ways out of the
    /// sector first, on the game running the run.
    fn onward(&mut self, ctx: &mut dyn GameContext<Action>) -> Phase {
        if self.world.crossing.is_some() {
            return self.depart(ctx);
        }
        if self.world.at_crossroads() {
            let routes: [Sector; 2] = self.world.routes();
            self.share_routes(ctx, &routes);
            return Phase::Routes {
                menu:   Menu::new(TREE_LOCK),
                routes: Box::new(routes),
                age:    0.0,
            };
        }
        self.next_wave(ctx);
        Phase::Playing
    }

    fn run_pause(
        &mut self,
        mut menu: Menu,
        resume: Box<Phase>,
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        let pick: Option<Pick> = self.run_list(&mut menu, ctx, dt, menu::PAUSE_ITEMS.len(), menu::PAUSE_TOP);
        if back || ctx.input().just_pressed(Action::Pause) {
            return *resume;
        }

        match pick.filter(|p: &Pick| p.pressed).map(|p: Pick| p.item) {
            Some(0) => *resume,
            Some(1) => Phase::options(Phase::Paused { menu, resume }),
            Some(_) => self.leave_run(ctx),
            None => Phase::Paused { menu, resume },
        }
    }

    fn run_options(
        &mut self,
        mut menu: Menu,
        under: Box<Phase>,
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        if matches!(under.root(), Phase::Title(_)) {
            self.run_demo(dt);
        }
        let pick: Option<Pick> = self.run_list(&mut menu, ctx, dt, menu::OPTIONS_COUNT, menu::OPTIONS_TOP);
        if back {
            return *under;
        }

        if let Some(pick) = pick {
            match pick.item {
                0 => Self::turn_volume(ctx, AudioChannel::Music, pick.step),
                1 => Self::turn_volume(ctx, AudioChannel::Sfx, pick.step),
                2 => self.shake = !self.shake,
                3 => self.scanlines = !self.scanlines,
                4 => self.numbers = !self.numbers,
                5 => {
                    set_small_interface(!small_interface());
                }
                6 => {
                    let on: bool = ctx.fullscreen();
                    ctx.set_fullscreen(!on);
                }
                7 => {
                    let on: bool = ctx.vsync();
                    ctx.set_vsync(!on);
                }
                8 if !ctx.vsync() => self.fps_limit = menu::turn_limit(self.fps_limit, pick.step),
                8 => {}
                _ if pick.pressed => return *under,
                _ => {}
            }
        }
        Phase::Options { menu, back: under }
    }

    fn turn_volume(ctx: &mut dyn GameContext<Action>, channel: AudioChannel, step: i32) {
        let volume: f32 = ctx.channel_volume(channel) + step as f32 * VOLUME_STEP;
        ctx.set_channel_volume(channel, (volume / VOLUME_STEP).round() * VOLUME_STEP);
    }

    fn run_end(
        &mut self,
        mut menu: Menu,
        (won, record, age): (bool, bool, f32),
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.world.settle(dt);
        let pick: Option<Pick> = self.run_list(&mut menu, ctx, dt, menu::END_ITEMS.len(), menu::END_TOP);

        let item: Option<usize> = pick.filter(|p: &Pick| p.pressed).map(|p: Pick| p.item);
        match item {
            Some(0) if self.guesting() => Phase::Ended {
                menu,
                won,
                record,
                age: age + dt,
            },
            Some(0) if won => self.reward(ctx),
            Some(0) if self.hosting() => self.reopen(ctx),
            Some(0) => Phase::hangar(match () {
                _ if self.world.voyage.is_some() => Run::Aeternum,
                _ => Run::Campaign,
            }),
            Some(_) => self.leave_run(ctx),
            None if back => self.leave_run(ctx),
            None => Phase::Ended {
                menu,
                won,
                record,
                age: age + dt,
            },
        }
    }

    fn leave_run(&mut self, ctx: &mut dyn GameContext<Action>) -> Phase {
        self.leave_link(ctx);
        self.world = Self::demo();
        Phase::title()
    }

    fn end_run(&mut self, won: bool) -> Phase {
        let record: bool = self.world.score > self.best;
        self.best = self.best.max(self.world.score);
        Phase::Ended {
            menu: Menu::new(END_LOCK),
            won,
            record,
            age: 0.0,
        }
    }

    /// Replaces the world with a fresh run, seeded by when the player started it.
    fn start_run(&mut self, ctx: &dyn GameContext<Action>, ship: Ship, run: Run) -> Phase {
        let seed: u64 = ctx.elapsed_time().to_bits();
        match run {
            Run::Aeternum => {
                self.world = World::beyond(seed, ship);
                Phase::Overture { age: 0.0 }
            }
            Run::Campaign => {
                self.world = World::new(seed, ship, 1);
                Phase::Playing
            }
        }
    }

    fn next_wave(&mut self, ctx: &mut dyn GameContext<Action>) {
        self.world.start_wave(self.world.wave + 1);
        self.share_wave(ctx);
        if self.world.event == WaveEvent::Boss {
            self.sound(ctx, Sfx::Warning, 0.4);
        }
    }

    fn draw_phase(&self, phase: &Phase, canvas: &mut Canvas, art: &Art, frame: &Frame) {
        let (world, bounds, time): (&World, Bounds, f32) = (&self.world, frame.bounds, frame.time);

        match phase {
            Phase::Title(menu) => menu::draw_title(canvas, art, bounds, menu, (self.notice, time)),
            Phase::Multiplayer(menu) => menu::draw_multiplayer(canvas, bounds, menu, time),
            Phase::Join { address } => menu::draw_join(canvas, bounds, address, time),
            Phase::Lobby { menu, mode } => {
                let view: online::LobbyView = self.lobby_view(*mode);
                menu::draw_lobby(canvas, art, bounds, menu, (&view, &self.berths()), time);
                if let Some(invite) = self.invite.as_ref().filter(|_: &&online::Invite| view.hosting) {
                    menu::draw_invite(canvas, invite);
                }
            }
            Phase::Hangar { menu, .. } => menu::draw_hangar(canvas, art, bounds, menu, time),
            Phase::Relics { relics, lift, age, .. } => {
                menu::draw_relics(canvas, art, bounds, (relics, lift), (*age, time));
            }
            Phase::Shop {
                wares, sold, lift, age, ..
            } => {
                let loadout: &Loadout = &world.players[self.me].loadout;
                menu::draw_shop(canvas, art, bounds, (wares, sold, lift), loadout, (*age, time));
            }
            Phase::Overture { age } => beyond::draw_overture(canvas, bounds, *age, time),
            Phase::Briefing { age } => {
                if let Some(voyage) = &world.voyage {
                    beyond::draw_briefing(canvas, art, bounds, voyage, (*age, time));
                }
            }
            Phase::Routes { menu, routes, age } => {
                let ways: (&[Sector; 2], Option<&Voyage>) = (routes, world.voyage.as_ref());
                let ballots: Vec<(Ship, Option<usize>)> = self.ballots();
                let choice: (usize, bool, &[(Ship, Option<usize>)]) = (menu.selected, self.waiting(), &ballots);
                beyond::draw_routes(canvas, art, bounds, ways, choice, (*age, time));
            }
            Phase::Playing => {
                hud::draw_jump(canvas, world);
                hud::draw_markers(canvas, world, bounds, self.camera.view(frame.surface), frame.surface);
                let paused: bool = matches!(self.phase, Phase::Paused { .. });
                hud::draw_hud(canvas, art, world, bounds, (!paused, !self.pad.active), self.me);
            }
            Phase::Cards { table, .. } => {
                let view: Camera2d = self.camera.view(frame.surface);
                let ship: Vec2 = ui_camera(frame.surface)
                    .screen_to_world(view.world_to_screen(world.players[self.me].pos, frame.surface), frame.surface);
                cards::draw_table(canvas, art, bounds, &world.players[self.me].loadout, table, ship, time);
            }
            Phase::Upgrades { age, between_waves } => {
                let loadout: &Loadout = &world.players[self.me].loadout;
                let waiting: bool = *between_waves && self.waiting();
                tree::draw_tree(canvas, art, bounds, (loadout, waiting), frame.cursor, (*age, time));
            }
            Phase::Paused { menu, resume } => {
                if matches!(**resume, Phase::Playing) {
                    self.draw_phase(resume, canvas, art, frame);
                }
                menu::draw_paused(canvas, bounds, menu, world.voyage.as_ref(), time);
                menu::draw_held_relics(canvas, art, &world.players[self.me].loadout.relics, time);
            }
            Phase::Options { menu, .. } => menu::draw_options(canvas, bounds, menu, &frame.options, time),
            Phase::Ended { menu, won, record, age } => {
                let result: menu::Result = menu::Result {
                    won:    *won,
                    best:   self.best,
                    record: *record,
                    age:    *age,
                };
                menu::draw_end(canvas, bounds, menu, world, &result, time);
                menu::draw_stats(canvas, world, *age);
            }
        }
    }
}

/// What drawing a screen takes besides the screen itself.
struct Frame {
    surface: Vec2,
    bounds:  Bounds,
    cursor:  Option<Vec2>,
    time:    f32,
    options: OptionsView,
}

impl Default for Voidstrike {
    fn default() -> Self {
        Self::new()
    }
}

impl Game for Voidstrike {
    type Action = Action;

    fn on_start(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        self.fps_limit = ctx.frame_rate_limit().map(|fps: f64| fps.round() as u32);
        for (action, key) in [
            (Action::Up, KeyCode::KeyW),
            (Action::Up, KeyCode::ArrowUp),
            (Action::Down, KeyCode::KeyS),
            (Action::Down, KeyCode::ArrowDown),
            (Action::Left, KeyCode::KeyA),
            (Action::Left, KeyCode::ArrowLeft),
            (Action::Right, KeyCode::KeyD),
            (Action::Right, KeyCode::ArrowRight),
            (Action::Ability, KeyCode::Space),
            (Action::Swap, KeyCode::KeyQ),
            (Action::Confirm, KeyCode::Enter),
            (Action::Upgrades, KeyCode::Tab),
            (Action::First, KeyCode::Digit1),
            (Action::Second, KeyCode::Digit2),
            (Action::Third, KeyCode::Digit3),
            (Action::Pause, KeyCode::KeyP),
            (Action::Back, KeyCode::Escape),
        ] {
            ctx.input_mut().bind(action, key.into());
        }
        ctx.input_mut().bind(Action::Shoot, MouseButton::Left.into());
        ctx.input_mut().bind(Action::Charge, MouseButton::Right.into());

        self.art = Some(Art::load(ctx));
        self.audio = Some(Audio::load(ctx));
        self.fit_window(ctx);
        ctx.set_bloom(Some(BLOOM));
        if let Some(phase) = self.join_invite(ctx) {
            self.phase = phase;
        }
    }

    fn on_fixed_update(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        self.pump(ctx);
    }

    fn on_update(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        self.fit_window(ctx);
        let screen: bool = ctx.vsync();
        ctx.set_frame_rate_limit(self.fps_limit.filter(|_: &u32| !screen).map(f64::from));

        let dt: f32 = (ctx.delta_time() as f32).min(MAX_STEP);
        let scrolling: bool = ctx.input().scroll_delta().y != 0.0;
        self.follow_thumbs(ctx);
        let phase: Phase = std::mem::replace(&mut self.phase, Phase::Playing);
        let phase: Phase = self.hear_host(phase, ctx);
        self.hear_crew(ctx);
        let before: Option<Stage> = phase.stage();
        self.hit_mark = (self.hit_mark - dt).max(0.0);
        self.kill_mark = (self.kill_mark - dt).max(0.0);
        self.world.players[self.me].charge_held &= ctx.input().held(Action::Charge) || matches!(phase, Phase::Playing);
        self.phase = self.advance(phase, ctx, dt);
        self.bend_music(ctx);
        self.announce(before, ctx);
        if let Some(player) = self.world.players.get_mut(self.me) {
            let jolt: f32 = std::mem::take(&mut player.jolt);
            self.world.fx.shake_here(jolt);
        }
        self.wheel_rest = if scrolling { WHEEL_REST } else { self.wheel_rest - dt };

        if let Some(art) = &mut self.art {
            let far: Option<u64> = self.world.voyage.as_ref().map(|v: &Voyage| v.sector.seed);
            art.explore(ctx, far);
        }

        let track: Option<Track> = self.track();
        let heat: f32 = crate::audio::intensity(&self.world, self.me);
        let hushed: bool = matches!(self.phase.root(), Phase::Cards { table, .. } if table.hushed());
        if let Some(audio) = &mut self.audio {
            audio.play_track(ctx, track, (heat, hushed), dt);
        }

        let battle: bool = matches!(self.phase, Phase::Playing);
        ctx.input_mut().set_mouse_emulation(!(self.pad.active && battle));
        let cursor: Option<Vec2> = ctx.input().mouse_position().filter(|_: &Vec2| !self.pad.active);
        let slack: f32 = if self.pad.active { SLACK_THUMBS } else { SLACK_HUD };
        self.camera
            .follow(dt, self.world.players[self.me].pos, cursor, surface_size(ctx), slack);
    }

    fn on_render(&mut self, ctx: &mut dyn GameContext<Self::Action>) {
        self.clocks.step(&self.world);
        self.world.fx.show_numbers = self.numbers;
        let Some(art) = &self.art else { return };

        let world: &World = &self.world;
        let surface: Vec2 = surface_size(ctx);
        let time: f32 = ctx.elapsed_time() as f32;
        let frame: Frame = Frame {
            surface,
            bounds: Bounds::new(surface),
            cursor: ui_cursor(ctx),
            time,
            options: OptionsView {
                music:     ctx.channel_volume(AudioChannel::Music),
                effects:   ctx.channel_volume(AudioChannel::Sfx),
                shake:     self.shake,
                scanlines: self.scanlines,
                numbers:   self.numbers,
                small:     small_interface(),
                full:      ctx.fullscreen(),
                vsync:     ctx.vsync(),
                limit:     self.fps_limit,
            },
        };
        let shake: Vec2 = if self.shake {
            world.fx.shake_offset(time)
        } else {
            Vec2::ZERO
        };
        let view: Camera2d = self.camera.shaken_view(surface, shake);

        ctx.clear_color(Color::BLACK);
        let aim: Option<Vec2> = self.read_input(ctx).aim;
        let on_target: bool = aim.is_some_and(|pos: Vec2| world.enemy_at(pos));
        let mut canvas: Canvas = Canvas::new(ctx, &art.font);
        render::draw_world(world, &mut canvas, (art, &self.clocks), view, visible_size(surface), self.me);

        hud::set_up_layers(&mut canvas, ui_camera(surface));
        hud::draw_hurt(&mut canvas, world, frame.bounds, self.me);
        self.draw_phase(&self.phase, &mut canvas, art, &frame);

        let battle: bool = matches!(self.phase, Phase::Playing);
        if self.pad.active && battle {
            let look: Look = Look {
                color:  world.ship_color(self.me),
                charge: world.players[self.me].charge,
                spare:  [Some(world.players[self.me].base), world.players[self.me].special]
                    .into_iter()
                    .flatten()
                    .find(|w: &WeaponType| *w != world.players[self.me].weapon()),
            };
            touch::draw(&mut canvas, art, &self.pad, frame.bounds, &look);
        }
        if let Some(cursor) = frame.cursor.filter(|_: &Vec2| battle && !self.pad.active) {
            let player: &Player = &world.players[self.me];
            let weapon: WeaponType = player.weapon();
            let rest: f32 = player.charge_rest / player.loadout.charge_rest();
            hud::draw_lock(&mut canvas, cursor, (player.charge, rest), weapon.color(), time);
            Crosshair {
                weapon,
                kick: (player.shoot_cooldown / weapon.stats().cooldown).clamp(0.0, 1.0),
                on_target,
                hit: self.hit_mark / HIT_MARK,
                kill: self.kill_mark / KILL_MARK,
            }
            .draw(&mut canvas, cursor);
        }
        let pointer: bool = cfg!(target_arch = "wasm32") && !battle && !self.pad.active;
        if let Some(cursor) = frame.cursor.filter(|_: &Vec2| pointer) {
            hud::draw_pointer(&mut canvas, cursor);
        }
        if self.scanlines {
            let row: f32 = PIXEL * frame.bounds.size().y / visible_size(surface).y;
            hud::draw_scanlines(&mut canvas, frame.bounds, row, SCANLINES);
        }
    }
}

/// Eases what is on offer towards the cursor: the `selected` one rises to a
/// full lift of one, and every other settles back to none.
fn lift_towards(lift: &mut [f32], selected: usize, dt: f32) {
    let ease: f32 = 1.0 - (-dt * LIFT_EASE).exp();
    for (i, height) in lift.iter_mut().enumerate() {
        let wanted: f32 = if selected == i { 1.0 } else { 0.0 };
        *height += (wanted - *height) * ease;
    }
}
