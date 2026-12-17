//! A run flown together: who is aboard, and what reaches the host and the crew
//! over the network. The game decides what to do with it.

use std::collections::VecDeque;

use redixel::prelude::{ClientId, NetworkChannel, NetworkEvent, NetworkManager, SERVER_ID};

use crate::{
    deck::Card,
    net::{Berth, CREW, InputState, ToCrew, ToHost, pack, unpack},
    ship::Ship,
    world::PlayerInput,
};

/// Someone aboard, as the host sees them. The host itself is the seat with no
/// `client`.
///
/// - `input`: what they last said they want their ship to do, and `seen` how many
///   of their swaps have been carried out.
/// - `hand`: the cards they were dealt and have yet to pick from.
/// - `gone`: they left while the run was on.
pub struct Seat {
    pub client: Option<ClientId>,
    pub ship:   Ship,
    pub ready:  bool,
    pub input:  InputState,
    pub seen:   u8,
    pub vote:   Option<usize>,
    pub hand:   Vec<Card>,
    pub wares:  Vec<Option<crate::stop::Ware>>,
    pub gone:   bool,
}

impl Seat {
    fn new(client: Option<ClientId>, ship: Ship) -> Self {
        Self {
            client,
            ship,
            ready: false,
            input: InputState::default(),
            seen: 0,
            vote: None,
            hand: Vec::new(),
            wares: Vec::new(),
            gone: false,
        }
    }

    /// Whether they still have a say in what happens.
    pub fn aboard(&self) -> bool {
        !self.gone
    }

    /// The ware at `index` of the stall they were shown, once: a ware already
    /// bought, or one they were never shown, is none.
    pub fn take_ware(&mut self, index: usize) -> Option<crate::stop::Ware> {
        self.wares.get_mut(index).and_then(Option::take)
    }
}

/// Whether nobody among `berths` but the one in `seat` has `ship`.
fn is_free(berths: &[Berth], seat: Option<usize>, ship: Ship) -> bool {
    berths
        .iter()
        .enumerate()
        .all(|(other, berth): (usize, &Berth)| Some(other) == seat || berth.ship != ship)
}

/// The ship `step` places on from `ship` for the one in `seat` of `berths`, or
/// the first after it that nobody else has: no two ships of a crew are the same.
pub fn turned(berths: &[Berth], seat: Option<usize>, ship: Ship, step: i32) -> Ship {
    let count: i32 = Ship::ALL.len() as i32;
    let index: i32 = Ship::ALL.iter().position(|s: &Ship| *s == ship).unwrap_or(0) as i32;
    let onward: i32 = if step < 0 { -1 } else { 1 };
    (0..count)
        .map(|k: i32| Ship::ALL[(index + step + k * onward).rem_euclid(count) as usize])
        .find(|ship: &Ship| is_free(berths, seat, *ship))
        .unwrap_or(ship)
}

/// The host's side: every seat, and what came in from them since it last looked.
/// `open` is whether others can still come aboard.
pub struct Host {
    pub seats: Vec<Seat>,
    pub inbox: Vec<(usize, ToHost)>,
    pub open:  bool,
}

impl Host {
    /// A lobby with only the host in it, flying `ship`.
    pub fn new(ship: Ship) -> Self {
        Self {
            seats: vec![Seat::new(None, ship)],
            inbox: Vec::new(),
            open:  true,
        }
    }

    /// Takes in what came over the network: who came aboard, who left, and what
    /// they asked for.
    pub fn pump(&mut self, net: &mut dyn NetworkManager) {
        let mut changed: bool = false;
        while let Some(event) = net.poll() {
            match event {
                NetworkEvent::Connected(client) if self.open && self.seats.len() < CREW => {
                    let ship: Ship = turned(&self.lobby(), None, Ship::default(), 0);
                    self.seats.push(Seat::new(Some(client), ship));
                    changed = true;
                }
                NetworkEvent::Disconnected(client) => {
                    if let Some(seat) = self.seat_of(client) {
                        if self.open {
                            self.seats.remove(seat);
                        } else {
                            self.seats[seat].gone = true;
                        }
                        changed = true;
                    }
                }
                NetworkEvent::Message(client, _, bytes) => {
                    if let (Some(seat), Some(message)) = (self.seat_of(client), unpack::<ToHost>(bytes)) {
                        match message {
                            ToHost::Input(input) => self.seats[seat].input = input,
                            ToHost::Hello { ship } | ToHost::Choose { ship } if self.open => {
                                if is_free(&self.lobby(), Some(seat), ship) {
                                    self.seats[seat].ship = ship;
                                }
                                changed = true;
                            }
                            ToHost::Ready(ready) if self.open => {
                                self.seats[seat].ready = ready;
                                changed = true;
                            }
                            message => self.inbox.push((seat, message)),
                        }
                    }
                }
                _ => {}
            }
        }
        if changed && self.open {
            self.send_lobby(net);
        }
    }

    fn seat_of(&self, client: ClientId) -> Option<usize> {
        self.seats.iter().position(|s: &Seat| s.client == Some(client))
    }

    /// Tells everyone who is aboard, and which of them they are.
    pub fn send_lobby(&self, net: &mut dyn NetworkManager) {
        let berths: Vec<Berth> = self.lobby();
        for seat in 1..self.seats.len() {
            let berths: Vec<Berth> = berths.clone();
            self.send(net, seat, &ToCrew::Lobby { berths, seat });
        }
    }

    /// Who is aboard, as the lobby shows it.
    pub fn lobby(&self) -> Vec<Berth> {
        self.seats
            .iter()
            .map(|s: &Seat| Berth {
                ship:  s.ship,
                ready: s.ready || s.client.is_none(),
            })
            .collect()
    }

    /// Sends `message` to the one in `seat`, unless that is the host itself.
    pub fn send(&self, net: &mut dyn NetworkManager, seat: usize, message: &ToCrew) {
        if let Some(client) = self.seats.get(seat).and_then(|s: &Seat| s.client) {
            net.send(client, NetworkChannel::ReliableOrdered, &pack(message));
        }
    }

    /// Sends `message` to every crew member, reliably.
    pub fn broadcast(&self, net: &mut dyn NetworkManager, message: &ToCrew) {
        net.broadcast(NetworkChannel::ReliableOrdered, &pack(message));
    }

    /// Sends `message` to every crew member, without caring if some is lost.
    pub fn spray(&self, net: &mut dyn NetworkManager, message: &ToCrew) {
        net.broadcast(NetworkChannel::UnreliableSequenced, &pack(message));
    }

    /// What every ship is to do this step: the host's own `local` input first,
    /// then what each crew member last asked for. A swap is carried out once.
    pub fn inputs(&mut self, local: PlayerInput) -> Vec<PlayerInput> {
        let mut inputs: Vec<PlayerInput> = vec![local];
        for seat in self.seats.iter_mut().skip(1) {
            let input: PlayerInput = if seat.gone {
                PlayerInput::default()
            } else {
                seat.input.input(seat.seen)
            };
            seat.seen = seat.input.swaps;
            inputs.push(input);
        }
        inputs
    }

    /// Whether everyone still aboard wants to go on.
    pub fn all_ready(&self) -> bool {
        self.seats.iter().filter(|s: &&Seat| s.aboard()).all(|s: &Seat| s.ready)
    }

    /// The way each seat voted for so far, if it has.
    pub fn votes(&self) -> Vec<Option<usize>> {
        self.seats.iter().map(|s: &Seat| s.vote).collect()
    }

    /// Forgets who was ready and how they voted, for the next time it is asked.
    pub fn reset_ready(&mut self) {
        for seat in &mut self.seats {
            seat.ready = false;
            seat.vote = None;
        }
    }

    /// The way the crew chose, once everyone still aboard voted: the one most
    /// voted for, or the host's own on a tie.
    pub fn verdict(&self) -> Option<usize> {
        let votes: Vec<usize> = self
            .seats
            .iter()
            .filter(|s: &&Seat| s.aboard())
            .map(|s: &Seat| s.vote)
            .collect::<Option<Vec<usize>>>()?;
        let count = |way: usize| -> usize { votes.iter().filter(|v: &&usize| **v == way).count() };
        let host: usize = self.seats[0].vote?;
        let best: usize = (0..2).max_by_key(|way: &usize| (count(*way), *way == host))?;
        Some(best)
    }
}

/// A crew member's side: their seat, and what came in from the host since they
/// last looked. `lost` is set once the host is gone, `ready` once they said they
/// want to go on, `voted` once they voted, and `greeted` once they told the host
/// the `ship` they want. `waited` is how long they have been waiting to. `vote`
/// is the way they voted for, and `votes` the way every seat did, as the host
/// last told.
pub struct Guest {
    pub seat:    usize,
    pub inbox:   VecDeque<ToCrew>,
    pub lost:    bool,
    pub ready:   bool,
    pub voted:   bool,
    pub lobby:   Vec<Berth>,
    pub joined:  bool,
    pub greeted: bool,
    pub ship:    Ship,
    pub waited:  f32,
    pub vote:    Option<usize>,
    pub votes:   Vec<Option<usize>>,
    swaps:       u8,
}

impl Guest {
    /// About to come aboard.
    pub fn new() -> Self {
        Self {
            seat:    0,
            inbox:   VecDeque::new(),
            lost:    false,
            ready:   false,
            voted:   false,
            lobby:   Vec::new(),
            joined:  false,
            greeted: false,
            ship:    Ship::default(),
            waited:  0.0,
            vote:    None,
            votes:   Vec::new(),
            swaps:   0,
        }
    }

    /// Takes in what came over the network.
    pub fn pump(&mut self, net: &mut dyn NetworkManager) {
        while let Some(event) = net.poll() {
            match event {
                NetworkEvent::Connected(_) => self.joined = true,
                NetworkEvent::Disconnected(_) => self.lost = true,
                NetworkEvent::Message(SERVER_ID, _, bytes) => match unpack::<ToCrew>(bytes) {
                    Some(ToCrew::Lobby { berths, seat }) => {
                        self.ship = berths.get(seat).map_or(self.ship, |b: &Berth| b.ship);
                        (self.lobby, self.seat) = (berths, seat);
                    }
                    Some(message) => self.inbox.push_back(message),
                    None => {}
                },
                NetworkEvent::Message(..) => {}
            }
        }
        self.lost |= self.joined && !net.is_connected();
    }

    /// Sends `message` to the host, reliably.
    pub fn send(&self, net: &mut dyn NetworkManager, message: &ToHost) {
        net.send(SERVER_ID, NetworkChannel::ReliableOrdered, &pack(message));
    }

    /// Tells the host what this member wants their ship to do this step.
    pub fn steer(&mut self, net: &mut dyn NetworkManager, input: &PlayerInput) {
        if input.swap {
            self.swaps = self.swaps.wrapping_add(1);
        }
        let state: InputState = InputState::new(input, self.swaps);
        net.send(SERVER_ID, NetworkChannel::UnreliableSequenced, &pack(&ToHost::Input(state)));
    }
}

impl Default for Guest {
    fn default() -> Self {
        Self::new()
    }
}

/// Which side of a run flown together this game is on.
pub enum Link {
    Host(Host),
    Guest(Guest),
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use redixel::prelude::Vec2;

    use super::*;

    #[test]
    fn a_seat_buys_each_ware_of_its_stall_once() {
        let mut seat: Seat = Seat::new(None, Ship::Vanguard);
        seat.wares = vec![Some(crate::stop::Ware::Repair)];
        assert_eq!(seat.take_ware(0), Some(crate::stop::Ware::Repair));
        assert_eq!(seat.take_ware(0), None);
        assert_eq!(seat.take_ware(5), None);
    }
    use crate::world::{World, tests::DT};

    type Queue = Rc<RefCell<VecDeque<(Option<ClientId>, Vec<u8>)>>>;

    struct End {
        from:    ClientId,
        inbox:   Queue,
        outbox:  Queue,
        current: Vec<u8>,
        server:  bool,
    }

    impl NetworkManager for End {
        fn poll(&mut self) -> Option<NetworkEvent<'_>> {
            let (sender, bytes): (Option<ClientId>, Vec<u8>) = self.inbox.borrow_mut().pop_front()?;
            match sender {
                None => Some(NetworkEvent::Connected(self.from)),
                Some(client) if bytes.is_empty() => Some(NetworkEvent::Disconnected(client)),
                Some(client) => {
                    self.current = bytes;
                    Some(NetworkEvent::Message(client, NetworkChannel::ReliableOrdered, &self.current))
                }
            }
        }
        fn send(&mut self, _client: ClientId, _channel: NetworkChannel, payload: &[u8]) {
            let me: ClientId = if self.server { SERVER_ID } else { 1 };
            self.outbox.borrow_mut().push_back((Some(me), payload.to_vec()));
        }
        fn broadcast(&mut self, channel: NetworkChannel, payload: &[u8]) {
            self.send(0, channel, payload);
        }
        fn is_server(&self) -> bool {
            self.server
        }
        fn local_client(&self) -> Option<ClientId> {
            (!self.server).then_some(1)
        }
        fn is_connected(&self) -> bool {
            true
        }
        fn update(&mut self) {}
        fn flush(&mut self) {}
    }

    fn pair() -> (End, End) {
        let (up, down): (Queue, Queue) = (Queue::default(), Queue::default());
        up.borrow_mut().push_back((None, Vec::new()));
        down.borrow_mut().push_back((None, Vec::new()));
        let host: End = End {
            from:    1,
            inbox:   up.clone(),
            outbox:  down.clone(),
            current: Vec::new(),
            server:  true,
        };
        let guest: End = End {
            from:    SERVER_ID,
            inbox:   down,
            outbox:  up,
            current: Vec::new(),
            server:  false,
        };
        (host, guest)
    }

    #[test]
    fn a_crew_member_comes_aboard_and_picks_a_ship() {
        let (mut host_net, mut guest_net): (End, End) = pair();
        let (mut host, mut guest): (Host, Guest) = (Host::new(Ship::Vanguard), Guest::new());

        host.pump(&mut host_net);
        guest.pump(&mut guest_net);
        guest.send(&mut guest_net, &ToHost::Hello { ship: Ship::Phantom });
        guest.send(&mut guest_net, &ToHost::Ready(true));
        host.pump(&mut host_net);
        guest.pump(&mut guest_net);

        assert!(guest.joined);
        assert_eq!(host.seats.len(), 2);
        assert_eq!(guest.lobby.len(), 2);
        assert_eq!(guest.lobby[1].ship, Ship::Phantom);
        assert!(host.lobby().iter().all(|b: &Berth| b.ready));
    }

    #[test]
    fn no_two_ships_of_a_crew_are_the_same() {
        let (mut host_net, mut guest_net): (End, End) = pair();
        let (mut host, mut guest): (Host, Guest) = (Host::new(Ship::Vanguard), Guest::new());
        host.pump(&mut host_net);
        guest.pump(&mut guest_net);
        assert!(guest.seat == 1 && guest.ship != Ship::Vanguard && guest.ship == host.seats[1].ship);

        guest.send(&mut guest_net, &ToHost::Choose { ship: Ship::Phantom });
        host.pump(&mut host_net);
        guest.send(&mut guest_net, &ToHost::Choose { ship: Ship::Vanguard });
        host.pump(&mut host_net);
        guest.pump(&mut guest_net);
        assert_eq!((host.seats[1].ship, guest.ship), (Ship::Phantom, Ship::Phantom));

        let berths: Vec<Berth> = host.lobby();
        let (mut ahead, mut back): (Ship, Ship) = (Ship::Vanguard, Ship::Vanguard);
        for _ in 0..Ship::ALL.len() * 2 {
            ahead = turned(&berths, Some(0), ahead, 1);
            back = turned(&berths, Some(0), back, -1);
            assert!(ahead != Ship::Phantom && back != Ship::Phantom);
        }
        assert_eq!(turned(&berths, Some(0), Ship::Vanguard, 0), Ship::Vanguard);
        assert_eq!(turned(&berths, Some(0), Ship::Bulwark, 1), Ship::Sentinel);
    }

    #[test]
    fn what_a_crew_member_does_reaches_the_host_and_a_swap_happens_once() {
        let (mut host_net, mut guest_net): (End, End) = pair();
        let (mut host, mut guest): (Host, Guest) = (Host::new(Ship::Vanguard), Guest::new());
        host.pump(&mut host_net);

        let swap: PlayerInput = PlayerInput {
            shoot: true,
            swap: true,
            ..PlayerInput::default()
        };
        guest.steer(&mut guest_net, &swap);
        host.pump(&mut host_net);

        let first: Vec<PlayerInput> = host.inputs(PlayerInput::default());
        let second: Vec<PlayerInput> = host.inputs(PlayerInput::default());
        assert!(first[1].shoot && first[1].swap);
        assert!(second[1].shoot && !second[1].swap);
    }

    #[test]
    fn a_crew_member_flies_their_ship_on_the_host_and_sees_it_move() {
        let (mut host_net, mut guest_net): (End, End) = pair();
        let (mut host, mut guest): (Host, Guest) = (Host::new(Ship::Vanguard), Guest::new());
        host.pump(&mut host_net);
        guest.pump(&mut guest_net);

        let ships: [Ship; 2] = [Ship::Vanguard, Ship::Phantom];
        let mut world: World = World::crew(4, &ships, 1);
        let mut copy: World = World::crew(0, &ships, 1);
        host.broadcast(&mut host_net, &ToCrew::Wave(world.wave_state()));
        let start: Vec2 = world.players[1].pos;

        let right: PlayerInput = PlayerInput {
            direction: Vec2::X,
            ..PlayerInput::default()
        };
        for _ in 0..30 {
            guest.steer(&mut guest_net, &right);
            host.pump(&mut host_net);
            let inputs: Vec<PlayerInput> = host.inputs(PlayerInput::default());
            world.step_crew(DT, &inputs);
        }
        host.spray(&mut host_net, &ToCrew::Snapshot(Box::new(world.snapshot())));
        guest.pump(&mut guest_net);
        while let Some(message) = guest.inbox.pop_front() {
            match message {
                ToCrew::Wave(state) => copy.lay_out(&state),
                ToCrew::Snapshot(snapshot) => copy.apply(&snapshot),
                _ => {}
            }
        }

        assert!(world.players[1].pos.x > start.x + 50.0);
        assert_eq!(world.players[0].pos, copy.players[0].pos);
        assert_eq!(world.players[1].pos, copy.players[1].pos);
        assert_eq!(copy.arena.rocks.len(), world.arena.rocks.len());
    }

    #[test]
    fn the_crew_goes_the_way_most_voted_for_or_the_host_s_on_a_tie() {
        let mut host: Host = Host::new(Ship::Vanguard);
        host.open = false;
        for _ in 0..2 {
            host.seats.push(Seat::new(Some(7), Ship::Bulwark));
        }
        host.seats[0].vote = Some(0);
        host.seats[1].vote = Some(1);
        assert_eq!(host.verdict(), None);
        host.seats[2].vote = Some(1);
        assert_eq!(host.verdict(), Some(1));

        host.seats[2].gone = true;
        assert_eq!(host.verdict(), Some(0));
    }

    #[test]
    fn someone_leaving_mid_run_no_longer_holds_the_crew_up() {
        let (mut host_net, _guest_net): (End, End) = pair();
        let mut host: Host = Host::new(Ship::Vanguard);
        host.pump(&mut host_net);
        host.open = false;
        host.seats[0].ready = true;
        assert!(!host.all_ready());

        host_net.inbox.borrow_mut().push_back((Some(1), Vec::new()));
        host.pump(&mut host_net);
        assert!(host.seats[1].gone);
        assert!(host.all_ready());
        assert!(!host.inputs(PlayerInput::default())[1].shoot);
    }
}
