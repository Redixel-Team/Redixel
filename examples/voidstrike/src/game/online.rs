//! Flying a run together: hosting, joining, the lobby, and keeping the crew's
//! screens in step with the host's run.

use std::net::{IpAddr, SocketAddr};

use redixel::prelude::{GameContext, KeyCode, NetConfig, NoOpNetwork, launch_parameter, try_build};

use super::{Phase, Voidstrike};
use crate::{
    audio::Sfx,
    cards::Table,
    game::{Action, MENU_LOCK, TREE_LOCK},
    link::{Guest, Host, Link, Seat},
    menu::{self, Menu, Pick},
    net::{CREW, PORT, PROTOCOL, SNAPSHOT_EVERY, Stage, ToCrew, ToHost},
    sector::Sector,
    ship::Ship,
    upgrade::{Loadout, LoadoutState},
    world::{Player, PlayerInput, RunMode, Stats, World},
};

/// The keys of the address pad, in the order they are drawn: the last one
/// erases.
pub const PAD_KEYS: [&str; 13] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", ".", "0", ":", "<"];

/// The longest address that can be typed.
const ADDRESS_LENGTH: usize = 21;

/// How long to wait for a host to answer before giving up on it, in seconds.
const REACH_TIME: f32 = 12.0;

/// Where the game runs in a browser. An invite opens it there, with the host to
/// join.
const INVITE_PAGE: &str = "https://redixel-web.vercel.app/?play=voidstrike";

/// A link for others to join a hosted run from a browser, and the QR code of it:
/// `width` modules a side, `dark` for each of them, row by row.
pub struct Invite {
    pub link:  String,
    pub width: usize,
    pub dark:  Vec<bool>,
}

impl Invite {
    /// The invite to join the host at `address`, whose certificate is `hash`.
    fn new(address: &str, hash: &[u8; 32]) -> Option<Self> {
        let link: String = format!("{INVITE_PAGE}&join={address}&cert={}", to_hex(hash));
        log::info!("Invite for browsers: {link}");
        let code: qrcode::QrCode = qrcode::QrCode::with_error_correction_level(&link, qrcode::EcLevel::L).ok()?;
        let dark: Vec<bool> = code
            .to_colors()
            .into_iter()
            .map(|c: qrcode::Color| c == qrcode::Color::Dark)
            .collect();
        Some(Self {
            link,
            width: code.width(),
            dark,
        })
    }
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b: &u8| format!("{b:02x}")).collect()
}

fn from_hex(text: &str) -> Option<[u8; 32]> {
    let mut bytes: [u8; 32] = [0; 32];
    if text.len() != 64 {
        return None;
    }
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Some(bytes)
}

/// What the lobby shows besides who is aboard.
pub struct LobbyView {
    pub hosting: bool,
    pub address: Option<String>,
    pub mode:    RunMode,
    pub ship:    Ship,
    pub ready:   bool,
    pub joined:  bool,
}

impl Voidstrike {
    fn host_link(&mut self) -> Option<&mut Host> {
        match &mut self.link {
            Some(Link::Host(host)) => Some(host),
            _ => None,
        }
    }

    fn guest_link(&mut self) -> Option<&mut Guest> {
        match &mut self.link {
            Some(Link::Guest(guest)) => Some(guest),
            _ => None,
        }
    }

    /// Whether this game runs a run others fly too.
    pub(super) fn hosting(&self) -> bool {
        matches!(self.link, Some(Link::Host(_)))
    }

    /// Whether this game flies a run someone else runs.
    pub(super) fn guesting(&self) -> bool {
        matches!(self.link, Some(Link::Guest(_)))
    }

    /// Whether this player is waiting for the rest of the crew to go on.
    pub(super) fn waiting(&self) -> bool {
        match &self.link {
            Some(Link::Host(host)) => host.seats[0].ready || host.seats[0].vote.is_some(),
            Some(Link::Guest(guest)) => guest.ready || guest.voted,
            None => false,
        }
    }

    fn tell(&self, ctx: &mut dyn GameContext<Action>, message: &ToCrew) {
        if let Some(Link::Host(host)) = &self.link {
            host.broadcast(ctx.network(), message);
        }
    }

    fn ask(&self, ctx: &mut dyn GameContext<Action>, message: &ToHost) {
        if let Some(Link::Guest(guest)) = &self.link {
            guest.send(ctx.network(), message);
        }
    }

    /// The tickrate to start the network at.
    fn tickrate(ctx: &dyn GameContext<Action>) -> f64 {
        let step: f64 = ctx.fixed_delta();
        if step > 0.0 { 1.0 / step } else { 60.0 }
    }

    /// Chooses between hosting a run for others and joining one.
    pub(super) fn run_multiplayer(
        &mut self,
        mut menu: Menu,
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.run_demo(dt);
        let pick: Option<Pick> =
            self.run_list(&mut menu, ctx, dt, menu::MULTIPLAYER_ITEMS.len(), menu::MULTIPLAYER_TOP);
        if pick.is_some() {
            self.notice = None;
        }
        match pick.filter(|p: &Pick| p.pressed).map(|p: Pick| p.item) {
            Some(0) => self.host(ctx),
            Some(1) => Phase::Join {
                address: self.address.clone(),
            },
            Some(_) => Phase::title(),
            None if back => Phase::title(),
            None => Phase::Multiplayer(menu),
        }
    }

    /// Opens a lobby for others to join.
    pub(super) fn host(&mut self, ctx: &mut dyn GameContext<Action>) -> Phase {
        let config: NetConfig = NetConfig {
            max_clients: CREW - 1,
            protocol_id: PROTOCOL,
            ..NetConfig::server(SocketAddr::from(([0, 0, 0, 0], PORT)))
        };
        match try_build(&config, Self::tickrate(ctx)) {
            Ok(network) => {
                ctx.set_network(network);
                self.link = Some(Link::Host(Host::new(Ship::default())));
                self.address = local_address().map_or_else(String::new, |ip: IpAddr| format!("{ip}:{PORT}"));
                let hash: Option<[u8; 32]> = ctx.network().certificate_hash();
                self.invite = hash
                    .filter(|_: &[u8; 32]| !self.address.is_empty())
                    .and_then(|h: [u8; 32]| Invite::new(&self.address, &h));
                self.me = 0;
                Phase::Lobby {
                    menu: Menu::new(MENU_LOCK),
                    mode: RunMode::Campaign,
                }
            }
            Err(e) => {
                log::warn!("Cannot host: {e}");
                self.notice = Some("COULD NOT HOST HERE");
                Phase::title()
            }
        }
    }

    /// Types the address of a host, then joins it.
    pub(super) fn run_join(&mut self, mut address: String, ctx: &mut dyn GameContext<Action>, back: bool) -> Phase {
        self.run_demo(ctx.delta_time() as f32);
        if back {
            return Phase::Multiplayer(Menu::new(0.0));
        }

        let keys: [(KeyCode, char); 25] = [
            (KeyCode::Digit0, '0'),
            (KeyCode::Digit1, '1'),
            (KeyCode::Digit2, '2'),
            (KeyCode::Digit3, '3'),
            (KeyCode::Digit4, '4'),
            (KeyCode::Digit5, '5'),
            (KeyCode::Digit6, '6'),
            (KeyCode::Digit7, '7'),
            (KeyCode::Digit8, '8'),
            (KeyCode::Digit9, '9'),
            (KeyCode::Numpad0, '0'),
            (KeyCode::Numpad1, '1'),
            (KeyCode::Numpad2, '2'),
            (KeyCode::Numpad3, '3'),
            (KeyCode::Numpad4, '4'),
            (KeyCode::Numpad5, '5'),
            (KeyCode::Numpad6, '6'),
            (KeyCode::Numpad7, '7'),
            (KeyCode::Numpad8, '8'),
            (KeyCode::Numpad9, '9'),
            (KeyCode::Period, '.'),
            (KeyCode::NumpadDecimal, '.'),
            (KeyCode::Semicolon, ':'),
            (KeyCode::Slash, ':'),
            (KeyCode::NumpadComma, '.'),
        ];
        let tapped: Option<usize> = menu::ui_cursor(ctx)
            .filter(|_: &redixel::prelude::Vec2| ctx.input().just_pressed(Action::Shoot))
            .and_then(menu::pad_key_at);
        let mut typed: Vec<char> = keys
            .iter()
            .filter(|(key, _): &&(KeyCode, char)| ctx.input().key_just_pressed(*key))
            .map(|(_, c): &(KeyCode, char)| *c)
            .collect();
        let mut erase: bool = ctx.input().key_just_pressed(KeyCode::Backspace);
        let mut go: bool = ctx.input().just_pressed(Action::Confirm);
        match tapped {
            Some(12) => erase = true,
            Some(13) => go = true,
            Some(key) => typed.extend(PAD_KEYS[key].chars()),
            None => {}
        }

        if erase {
            address.pop();
        }
        for c in typed {
            if address.len() < ADDRESS_LENGTH {
                address.push(c);
            }
        }
        if !go {
            return Phase::Join { address };
        }

        self.connect(ctx, address, None)
    }

    /// Opens the run an invite link led to, if the game was opened by one.
    pub(super) fn join_invite(&mut self, ctx: &mut dyn GameContext<Action>) -> Option<Phase> {
        let address: String = launch_parameter("join")?;
        let hash: Option<[u8; 32]> = launch_parameter("cert").as_deref().and_then(from_hex);
        Some(self.connect(ctx, address, hash))
    }

    /// Joins the host at `address`, trusting the certificate `hash` if given, as
    /// a browser needs to.
    fn connect(&mut self, ctx: &mut dyn GameContext<Action>, address: String, hash: Option<[u8; 32]>) -> Phase {
        let with_port: String = if address.contains(':') {
            address.clone()
        } else {
            format!("{address}:{PORT}")
        };
        let Ok(host) = with_port.parse::<SocketAddr>() else {
            self.sound(ctx, Sfx::Move, 0.6);
            return Phase::Join { address };
        };
        let config: NetConfig = NetConfig {
            protocol_id: PROTOCOL,
            server_cert_hash: hash,
            ..NetConfig::client(host)
        };
        match try_build(&config, Self::tickrate(ctx)) {
            Ok(network) => {
                ctx.set_network(network);
                self.link = Some(Link::Guest(Guest::new()));
                self.address = address;
                self.sound(ctx, Sfx::Select, 0.6);
                Phase::Lobby {
                    menu: Menu::new(MENU_LOCK),
                    mode: RunMode::Campaign,
                }
            }
            Err(e) => {
                log::warn!("Cannot join {host}: {e}");
                self.notice = Some("COULD NOT JOIN");
                Phase::title()
            }
        }
    }

    /// Leaves the run flown together, if there is one, and drops the network.
    pub(super) fn leave_link(&mut self, ctx: &mut dyn GameContext<Action>) {
        if self.link.take().is_some() {
            ctx.set_network(Box::new(NoOpNetwork));
        }
        self.invite = None;
        self.me = 0;
    }

    /// Who is aboard and what this player has picked, for the lobby to show.
    pub(super) fn lobby_view(&self, mode: RunMode) -> LobbyView {
        match &self.link {
            Some(Link::Host(host)) => LobbyView {
                hosting: true,
                address: Some(self.address.clone()).filter(|a: &String| !a.is_empty()),
                mode,
                ship: host.seats[0].ship,
                ready: true,
                joined: true,
            },
            Some(Link::Guest(guest)) => LobbyView {
                hosting: false,
                address: Some(self.address.clone()),
                mode,
                ship: guest.ship,
                ready: guest.ready,
                joined: guest.joined,
            },
            None => LobbyView {
                hosting: false,
                address: None,
                mode,
                ship: Ship::default(),
                ready: false,
                joined: false,
            },
        }
    }

    /// Who is aboard, as the lobby lists them.
    pub(super) fn berths(&self) -> Vec<crate::net::Berth> {
        match &self.link {
            Some(Link::Host(host)) => host.lobby(),
            Some(Link::Guest(guest)) => guest.lobby.clone(),
            None => Vec::new(),
        }
    }

    /// Waits for the crew to come aboard and be ready, picking a ship meanwhile.
    pub(super) fn run_lobby(
        &mut self,
        (mut menu, mode): (Menu, RunMode),
        ctx: &mut dyn GameContext<Action>,
        dt: f32,
        back: bool,
    ) -> Phase {
        self.run_demo(dt);
        let hosting: bool = self.hosting();
        let count: usize = if hosting { menu::HOST_ITEMS } else { menu::CREW_ITEMS };
        let pick: Option<Pick> = self.run_list(&mut menu, ctx, dt, count, menu::LOBBY_TOP);
        let stay = |menu: Menu, mode: RunMode| -> Phase { Phase::Lobby { menu, mode } };

        if let Some(guest) = self.guest_link()
            && guest.joined
            && !guest.greeted
        {
            guest.greeted = true;
            let ship: Ship = guest.ship;
            self.ask(ctx, &ToHost::Hello { ship });
        }
        if back {
            self.leave_link(ctx);
            return Phase::title();
        }
        let Some(pick) = pick else { return stay(menu, mode) };

        let turn = |ship: Ship, step: i32| -> Ship {
            let index: i32 = Ship::ALL.iter().position(|s: &Ship| *s == ship).unwrap_or(0) as i32;
            Ship::ALL[(index + step).rem_euclid(Ship::ALL.len() as i32) as usize]
        };
        match (hosting, pick.item) {
            (_, 0) => {
                let ship: Ship = turn(self.lobby_view(mode).ship, pick.step);
                match &mut self.link {
                    Some(Link::Host(host)) => {
                        host.seats[0].ship = ship;
                        host.send_lobby(ctx.network());
                    }
                    Some(Link::Guest(guest)) => {
                        guest.ship = ship;
                        guest.send(ctx.network(), &ToHost::Choose { ship });
                    }
                    None => {}
                }
                stay(menu, mode)
            }
            (true, 1) => stay(menu, mode.next()),
            (true, 2) if pick.pressed => {
                let all_ready: bool = self.berths().iter().all(|b: &crate::net::Berth| b.ready);
                if all_ready {
                    self.sound(ctx, Sfx::Ready, 0.6);
                    return self.launch(ctx, mode);
                }
                self.sound(ctx, Sfx::Move, 0.6);
                stay(menu, mode)
            }
            (false, 1) => {
                let ready: bool = match self.guest_link() {
                    Some(guest) => {
                        guest.ready = !guest.ready;
                        guest.ready
                    }
                    None => false,
                };
                self.ask(ctx, &ToHost::Ready(ready));
                stay(menu, mode)
            }
            (_, _) if pick.pressed => {
                self.leave_link(ctx);
                Phase::title()
            }
            _ => stay(menu, mode),
        }
    }

    /// Starts the run for everyone aboard.
    fn launch(&mut self, ctx: &mut dyn GameContext<Action>, mode: RunMode) -> Phase {
        let seed: u64 = ctx.elapsed_time().to_bits();
        let ships: Vec<Ship> = match self.host_link() {
            Some(host) => {
                host.open = false;
                host.reset_ready();
                host.seats.iter().map(|s: &Seat| s.ship).collect()
            }
            None => return Phase::title(),
        };
        self.world = World::of(mode, seed, &ships);
        self.world.fx.record();
        self.me = 0;
        if let Some(Link::Host(host)) = &self.link {
            for seat in 1..host.seats.len() {
                let start: ToCrew = ToCrew::Start {
                    seat,
                    ships: ships.clone(),
                    mode,
                };
                host.send(ctx.network(), seat, &start);
            }
        }
        self.share_wave(ctx);
        self.share_loadouts(ctx);
        if mode == RunMode::Aeternum {
            Phase::Overture { age: 0.0 }
        } else {
            Phase::Playing
        }
    }

    /// Tells the crew about the wave just started.
    pub(super) fn share_wave(&self, ctx: &mut dyn GameContext<Action>) {
        self.tell(ctx, &ToCrew::Wave(self.world.wave_state()));
    }

    /// Tells the crew how every ship's upgrades now stand.
    pub(super) fn share_loadouts(&self, ctx: &mut dyn GameContext<Action>) {
        let loadouts: Vec<LoadoutState> = self
            .world
            .players
            .iter()
            .map(|p: &crate::world::Player| LoadoutState::from(&p.loadout))
            .collect();
        self.tell(ctx, &ToCrew::Loadouts(loadouts));
    }

    /// Deals every crew member their own cards to pick from.
    pub(super) fn deal_crew(&mut self, ctx: &mut dyn GameContext<Action>) {
        let seats: usize = self.host_link().map_or(0, |h: &mut Host| h.seats.len());
        for seat in 1..seats {
            let cards: Vec<crate::deck::Card> = self.world.deal(seat);
            if let Some(Link::Host(host)) = &mut self.link {
                host.seats[seat].hand = cards.clone();
                let relics: bool = self.world.relic_due;
                host.send(ctx.network(), seat, &ToCrew::Deal { cards, relics });
            }
        }
    }

    /// Opens, on the host, a merchant's stall for every member of the crew,
    /// keeping what each is shown so that it can buy nothing else.
    pub(super) fn open_shops(&mut self, ctx: &mut dyn GameContext<Action>) {
        let seats: usize = self.host_link().map_or(0, |h: &mut Host| h.seats.len());
        for seat in 1..seats {
            let wares: Vec<crate::stop::Ware> = self.world.wares(seat);
            if let Some(Link::Host(host)) = &mut self.link {
                host.seats[seat].wares = wares.iter().copied().map(Some).collect();
                host.send(ctx.network(), seat, &ToCrew::Shop(wares));
            }
        }
    }

    /// Takes in, on the host, what the crew asked for: cards, upgrades, whether
    /// they are ready, and their votes. Gone members' ships stay wrecked.
    pub(super) fn hear_crew(&mut self, ctx: &mut dyn GameContext<Action>) {
        let Some(Link::Host(host)) = &mut self.link else { return };
        let inbox: Vec<(usize, ToHost)> = std::mem::take(&mut host.inbox);
        let mut changed: bool = false;
        let mut voted: bool = false;
        for (seat, message) in inbox {
            match message {
                ToHost::Pick(index) => {
                    let card: Option<crate::deck::Card> = host.seats[seat].hand.get(index).copied();
                    host.seats[seat].hand.clear();
                    if let Some(card) = card {
                        self.world.play(seat, card);
                        changed = true;
                    }
                }
                ToHost::Take(upgrade) => {
                    changed |= self.world.take_upgrade(seat, upgrade);
                }
                ToHost::Relic(relic) => {
                    changed |= self.world.take_relic(seat, relic);
                }
                ToHost::Buy(index) => {
                    let ware: Option<crate::stop::Ware> = host.seats[seat].take_ware(index);
                    if let Some(ware) = ware {
                        changed |= self.world.buy(seat, ware);
                    }
                }
                ToHost::Ready(ready) => host.seats[seat].ready = ready,
                ToHost::Vote(way) => {
                    host.seats[seat].vote = Some(way.min(1));
                    voted = true;
                }
                _ => {}
            }
        }
        for (seat, player) in host.seats.iter().zip(&mut self.world.players) {
            if seat.gone {
                player.absent = true;
            }
        }
        if voted {
            let votes: Vec<Option<usize>> = host.votes();
            host.broadcast(ctx.network(), &ToCrew::Votes(votes));
        }
        if changed {
            self.share_loadouts(ctx);
        }
    }

    /// Takes in, on a crew member's side, what the host sent, and the screen it
    /// says to move on to, if any.
    pub(super) fn hear_host(&mut self, phase: Phase, ctx: &mut dyn GameContext<Action>) -> Phase {
        let Some(Link::Guest(guest)) = &mut self.link else {
            return phase;
        };
        if guest.lost || (!guest.joined && guest.waited > REACH_TIME) {
            let joined: bool = guest.joined;
            self.leave_link(ctx);
            self.world = Self::demo();
            self.notice = Some(if joined {
                "THE HOST IS GONE"
            } else {
                "COULD NOT REACH THE HOST"
            });
            return Phase::title();
        }
        guest.waited += ctx.delta_time() as f32;

        let messages: Vec<ToCrew> = guest.inbox.drain(..).collect();
        let mut phase: Phase = phase;
        for message in messages {
            phase = self.take_in(message, phase, ctx);
        }
        phase
    }

    fn take_in(&mut self, message: ToCrew, phase: Phase, ctx: &mut dyn GameContext<Action>) -> Phase {
        match message {
            ToCrew::Start { seat, ships, mode } => {
                self.me = seat;
                self.world = World::of(mode, 0, &ships);
                if mode == RunMode::Aeternum {
                    Phase::Overture { age: 0.0 }
                } else {
                    Phase::Playing
                }
            }
            ToCrew::Wave(state) => {
                let sector =
                    |w: &World| -> Option<u64> { w.voyage.as_ref().map(|v: &crate::sector::Voyage| v.sector.seed) };
                let before: Option<u64> = sector(&self.world);
                self.world.lay_out(&state);
                let moved: bool = before.is_some() && sector(&self.world) != before;
                if moved && !matches!(phase, Phase::Overture { .. }) {
                    Phase::Briefing { age: 0.0 }
                } else {
                    phase
                }
            }
            ToCrew::Snapshot(snapshot) => {
                self.world.apply(&snapshot);
                phase
            }
            ToCrew::Events { cues, fx } => {
                self.world.cues.extend(cues);
                self.world.fx.replay(fx);
                phase
            }
            ToCrew::Loadouts(loadouts) => {
                for (player, loadout) in self.world.players.iter_mut().zip(&loadouts) {
                    player.loadout = Loadout::from(loadout);
                }
                phase
            }
            ToCrew::Stop(crate::stop::Stop::Altar) => {
                let relics: Vec<crate::relic::Relic> = self.world.relics_for(self.me);
                Phase::Relics {
                    menu: Menu::new(super::CARD_LOCK),
                    relics,
                    age: 0.0,
                }
            }
            ToCrew::Stop(_) => phase,
            ToCrew::Shop(wares) => Phase::shop(wares),
            ToCrew::Deal { cards, relics } => {
                self.world.relic_due = relics;
                self.sound(ctx, Sfx::Deal, 0.6);
                Phase::Cards {
                    menu:  Menu::new(0.0),
                    table: Table::new(cards),
                }
            }
            ToCrew::Routes(routes) => {
                if let Some(guest) = self.guest_link() {
                    guest.voted = false;
                    guest.vote = None;
                    guest.votes.clear();
                }
                Phase::Routes {
                    menu: Menu::new(TREE_LOCK),
                    routes,
                    age: 0.0,
                }
            }
            ToCrew::Votes(votes) => {
                if let Some(guest) = self.guest_link() {
                    guest.votes = votes;
                }
                phase
            }
            ToCrew::Stats { stats, best_combo } => {
                for (player, stats) in self.world.players.iter_mut().zip(stats) {
                    player.stats = stats;
                }
                self.world.best_combo = best_combo;
                phase
            }
            ToCrew::Stage(stage) => self.move_on(stage, phase),
            ToCrew::Lobby(_) => phase,
        }
    }

    fn move_on(&mut self, stage: Stage, phase: Phase) -> Phase {
        if let Some(guest) = self.guest_link() {
            guest.ready = false;
            guest.voted = false;
        }
        match stage {
            Stage::Playing if matches!(phase.root(), Phase::Playing) => phase,
            Stage::Playing => Phase::Playing,
            Stage::Upgrades if matches!(phase, Phase::Cards { .. } | Phase::Upgrades { .. }) => phase,
            Stage::Upgrades => Phase::between_waves(),
            Stage::Ended { won } => Phase::Ended {
                menu: Menu::new(super::END_LOCK),
                won,
                record: false,
                age: 0.0,
            },
            Stage::Lobby => Phase::Lobby {
                menu: Menu::new(MENU_LOCK),
                mode: RunMode::Campaign,
            },
        }
    }

    /// Tells the crew, on the host, about the screen everyone moves on to.
    pub(super) fn announce(&self, before: Option<Stage>, ctx: &mut dyn GameContext<Action>) {
        let now: Option<Stage> = self.phase.stage();
        if self.hosting()
            && now != before
            && let Some(stage) = now
        {
            if matches!(stage, Stage::Ended { .. }) {
                let stats: Vec<Stats> = self.world.players.iter().map(|p: &Player| p.stats.clone()).collect();
                let best_combo: u32 = self.world.best_combo;
                self.tell(ctx, &ToCrew::Stats { stats, best_combo });
            }
            self.tell(ctx, &ToCrew::Stage(stage));
        }
    }

    /// Runs the waves on the host, every ship doing what its pilot asks.
    pub(super) fn fly_crew(&mut self, local: PlayerInput, dt: f32) {
        let inputs: Vec<PlayerInput> = match self.host_link() {
            Some(host) => host.inputs(local),
            None => vec![local],
        };
        self.world.step_crew(dt, &inputs);
    }

    /// Keeps the run going while this player looks at a menu over it, their ship
    /// left idle. Returns where the run went, if it went on without them.
    pub(super) fn keep_flying(&mut self, ctx: &mut dyn GameContext<Action>, dt: f32) -> Option<Phase> {
        if self.guesting() {
            self.steer(ctx, &PlayerInput::default());
            self.world.drift(dt);
            self.play_cues(ctx);
            return None;
        }
        self.fly_crew(PlayerInput::default(), dt);
        self.play_cues(ctx);
        self.after_step(ctx)
    }

    /// Tells the host what this crew member wants their ship to do.
    pub(super) fn steer(&mut self, ctx: &mut dyn GameContext<Action>, input: &PlayerInput) {
        if let Some(Link::Guest(guest)) = &mut self.link {
            guest.steer(ctx.network(), input);
        }
    }

    /// Plays the card picked, here and on the host.
    pub(super) fn pick_card(&mut self, ctx: &mut dyn GameContext<Action>, index: usize) {
        self.ask(ctx, &ToHost::Pick(index));
    }

    /// Tells the crew where the way on stopped, on the host.
    pub(super) fn tell_stop(&self, ctx: &mut dyn GameContext<Action>, stop: crate::stop::Stop) {
        if self.hosting() {
            self.tell(ctx, &ToCrew::Stop(stop));
        }
    }

    /// Keeps a relic, here and on the host.
    pub(super) fn ask_buy(&mut self, ctx: &mut dyn GameContext<Action>, index: usize) {
        self.ask(ctx, &ToHost::Buy(index));
    }

    pub(super) fn ask_relic(&mut self, ctx: &mut dyn GameContext<Action>, relic: crate::relic::Relic) {
        self.ask(ctx, &ToHost::Relic(relic));
    }

    /// Spends a point, here and on the host.
    pub(super) fn ask_upgrade(&mut self, ctx: &mut dyn GameContext<Action>, upgrade: crate::upgrade::Upgrade) {
        self.ask(ctx, &ToHost::Take(upgrade));
    }

    /// Says this player wants to go on to the next wave. Reports whether the
    /// whole crew does, on the host; a crew member always waits for the host.
    pub(super) fn ready_up(&mut self, ctx: &mut dyn GameContext<Action>) -> bool {
        match &mut self.link {
            Some(Link::Host(host)) => {
                host.seats[0].ready = true;
                if host.all_ready() {
                    host.reset_ready();
                    return true;
                }
                false
            }
            Some(Link::Guest(guest)) => {
                if !guest.ready {
                    guest.ready = true;
                    guest.send(ctx.network(), &ToHost::Ready(true));
                }
                false
            }
            None => true,
        }
    }

    /// Votes for a way out of the sector. Reports the way the crew chose, once
    /// it has, on the host.
    pub(super) fn vote(&mut self, ctx: &mut dyn GameContext<Action>, way: Option<usize>) -> Option<usize> {
        match &mut self.link {
            Some(Link::Host(host)) => {
                if way.is_some() && host.seats[0].vote.is_none() {
                    host.seats[0].vote = way;
                    let votes: Vec<Option<usize>> = host.votes();
                    host.broadcast(ctx.network(), &ToCrew::Votes(votes));
                }
                let chosen: Option<usize> = host.verdict();
                if chosen.is_some() {
                    host.reset_ready();
                }
                chosen
            }
            Some(Link::Guest(guest)) => {
                if let Some(way) = way.filter(|_: &usize| !guest.voted) {
                    guest.voted = true;
                    guest.vote = Some(way);
                    guest.send(ctx.network(), &ToHost::Vote(way));
                }
                None
            }
            None => way,
        }
    }

    /// The way this player voted for, if they did.
    pub(super) fn my_vote(&self) -> Option<usize> {
        match &self.link {
            Some(Link::Host(host)) => host.seats[0].vote,
            Some(Link::Guest(guest)) => guest.vote,
            None => None,
        }
    }

    /// The ship of each player still aboard and the way they voted for, if they did.
    pub(super) fn ballots(&self) -> Vec<(Ship, Option<usize>)> {
        let votes: Vec<Option<usize>> = match &self.link {
            Some(Link::Host(host)) => host.votes(),
            Some(Link::Guest(guest)) => guest.votes.clone(),
            None => Vec::new(),
        };
        self.world
            .players
            .iter()
            .zip(votes)
            .filter(|(p, _): &(&crate::world::Player, Option<usize>)| !p.absent)
            .map(|(p, v): (&crate::world::Player, Option<usize>)| (p.loadout.ship, v))
            .collect()
    }

    /// Shows the crew the ways out of the sector, on the host.
    pub(super) fn share_routes(&self, ctx: &mut dyn GameContext<Action>, routes: &[Sector; 2]) {
        self.tell(ctx, &ToCrew::Routes(Box::new(routes.clone())));
    }

    /// Sends what there is to see and hear, on the host, every fixed step.
    pub(super) fn pump(&mut self, ctx: &mut dyn GameContext<Action>) {
        match &mut self.link {
            Some(Link::Host(host)) => {
                host.pump(ctx.network());
                self.tick += 1;
                if matches!(self.phase.root(), Phase::Playing) && self.tick.is_multiple_of(SNAPSHOT_EVERY) {
                    host.spray(ctx.network(), &ToCrew::Snapshot(Box::new(self.world.snapshot())));
                    for player in self.world.players.iter_mut().skip(1) {
                        player.jolt = 0.0;
                    }
                }
                let fx: Vec<crate::effects::Fx> = self.world.fx.take_recorded();
                if !fx.is_empty() || !self.heard.is_empty() {
                    let cues: Vec<crate::world::Cue> = std::mem::take(&mut self.heard);
                    host.broadcast(ctx.network(), &ToCrew::Events { cues, fx });
                }
            }
            Some(Link::Guest(guest)) => guest.pump(ctx.network()),
            None => {}
        }
    }

    /// Opens the lobby again after a run, on the host, for another.
    pub(super) fn reopen(&mut self, ctx: &mut dyn GameContext<Action>) -> Phase {
        if let Some(Link::Host(host)) = &mut self.link {
            host.open = true;
            host.seats.retain(|s: &Seat| !s.gone);
            host.reset_ready();
            host.send_lobby(ctx.network());
        }
        self.world = Self::demo();
        Phase::Lobby {
            menu: Menu::new(MENU_LOCK),
            mode: RunMode::Campaign,
        }
    }
}

/// This machine's address on its network, for the crew to join. Found by
/// pointing a socket outwards, which sends nothing.
fn local_address() -> Option<IpAddr> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let socket: std::net::UdpSocket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect("8.8.8.8:80").ok()?;
        socket.local_addr().ok().map(|a: SocketAddr| a.ip())
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invite_carries_the_host_and_its_certificate() {
        let hash: [u8; 32] = std::array::from_fn(|i: usize| i as u8 * 7);
        let invite: Invite = Invite::new("192.168.0.12:5000", &hash).unwrap();
        assert!(invite.link.starts_with(INVITE_PAGE));
        assert!(invite.link.contains("&join=192.168.0.12:5000&cert="));
        assert_eq!(invite.dark.len(), invite.width * invite.width);

        let cert: &str = invite.link.rsplit("cert=").next().unwrap();
        assert_eq!(from_hex(cert), Some(hash));
        assert_eq!(from_hex("abc"), None);
        assert_eq!(from_hex(&"zz".repeat(32)), None);
    }
}
