//! The server's per-peer queues, kept apart from the sockets so that their limits can be tested alone.

use std::sync::Arc;

use redixel_core::{ClientId, NetworkChannel};
use tokio::sync::{
    OwnedSemaphorePermit, Semaphore,
    mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};

use crate::inbound::{Inbound, InboundQueue};

/// Charged for every queued message on top of its payload, so that a flood of
/// empty ones still fills the queue.
const MESSAGE_OVERHEAD: usize = 128;

/// An item inside a [`ByteQueue`]. Its room is given back when it is dropped, so
/// whoever takes one off the queue keeps it whole until done with the payload.
pub(crate) struct Queued<T> {
    pub(crate) item: T,
    _room:           OwnedSemaphorePermit,
}

impl<T: AsRef<[u8]>> AsRef<[u8]> for Queued<T> {
    fn as_ref(&self) -> &[u8] {
        self.item.as_ref()
    }
}

/// The sending half of a queue bounded by the bytes it holds rather than by a
/// count, since messages range from nothing to megabytes.
pub(crate) struct ByteQueue<T> {
    tx:    UnboundedSender<Queued<T>>,
    room:  Arc<Semaphore>,
    limit: usize,
}

impl<T> ByteQueue<T> {
    pub(crate) fn new(limit: usize) -> (Self, UnboundedReceiver<Queued<T>>) {
        let (tx, rx): (UnboundedSender<Queued<T>>, UnboundedReceiver<Queued<T>>) = unbounded_channel();
        let room: Arc<Semaphore> = Arc::new(Semaphore::new(limit));
        (Self { tx, room, limit }, rx)
    }

    fn cost(payload_len: usize) -> usize {
        payload_len.saturating_add(MESSAGE_OVERHEAD)
    }

    /// Queues `item`, or gives it back if there is no room for it. An item sent
    /// after the receiver is gone is dropped.
    pub(crate) fn try_push(&self, item: T, payload_len: usize) -> Result<(), T> {
        let cost: u32 = u32::try_from(Self::cost(payload_len)).unwrap_or(u32::MAX);

        match self.room.clone().try_acquire_many_owned(cost) {
            Ok(room) => {
                self.tx.send(Queued { item, _room: room }).ok();
                Ok(())
            }
            Err(_) => Err(item),
        }
    }

    /// Queues `item`, waiting for room. One larger than the whole queue waits for
    /// it to empty and goes alone, instead of waiting forever.
    pub(crate) async fn push(&self, item: T, payload_len: usize) {
        let room: OwnedSemaphorePermit = self.reserve(payload_len).await;
        self.push_reserved(item, room);
    }

    /// Waits for the room [`push`](Self::push) would, for a payload yet to arrive.
    pub(crate) async fn reserve(&self, payload_len: usize) -> OwnedSemaphorePermit {
        let cost: u32 = u32::try_from(Self::cost(payload_len).min(self.limit)).unwrap_or(u32::MAX);
        self.room
            .clone()
            .acquire_many_owned(cost)
            .await
            .expect("the semaphore is never closed")
    }

    /// Queues `item` in the `room` [`reserve`](Self::reserve) set aside for it.
    pub(crate) fn push_reserved(&self, item: T, room: OwnedSemaphorePermit) {
        self.tx.send(Queued { item, _room: room }).ok();
    }
}

/// One message from a peer, on its way to the game.
pub(crate) struct Received {
    pub(crate) channel: NetworkChannel,
    pub(crate) payload: Vec<u8>,
}

impl AsRef<[u8]> for Received {
    fn as_ref(&self) -> &[u8] {
        &self.payload
    }
}

/// A peer's inbound messages on their way to the game. Every peer has a channel
/// of its own, so one's backlog neither delays nor costs the others anything. A
/// message keeps its room until the game is done with the tick it was handed in.
pub(crate) struct InboundPeer {
    client:    ClientId,
    rx:        UnboundedReceiver<Queued<Received>>,
    announced: bool,
}

impl InboundPeer {
    pub(crate) fn new(client: ClientId, rx: UnboundedReceiver<Queued<Received>>) -> Self {
        Self {
            client,
            rx,
            announced: false,
        }
    }

    /// Moves this tick's share of the peer's messages, at most `budget`, into
    /// `queue`, and leaves the rest for later ticks. `Connected` goes before the
    /// first one.
    ///
    /// Returns `false` once the peer is gone, which is when every sender of its
    /// channel is dropped. `Disconnected` then follows this last share, and what
    /// is left past it is discarded: a peer that flooded and left must not stay in
    /// the game until its backlog is worked through.
    pub(crate) fn drain(&mut self, budget: usize, queue: &mut InboundQueue<Queued<Received>>) -> bool {
        if !self.announced {
            self.announced = true;
            queue.push(Inbound::Connected(self.client));
        }

        // Read before draining: a channel already closed gains no more messages,
        // so none can slip in between the last one taken and `Disconnected`.
        let gone: bool = self.rx.is_closed();

        for _ in 0..budget {
            let Ok(message) = self.rx.try_recv() else { break };
            queue.push(Inbound::Message {
                client:  self.client,
                channel: message.item.channel,
                payload: message,
            });
        }

        if gone {
            queue.push(Inbound::Disconnected(self.client));
        }

        !gone
    }
}

#[cfg(test)]
mod tests {
    use redixel_core::NetworkEvent;

    use super::*;

    type Payloads = (ByteQueue<Vec<u8>>, UnboundedReceiver<Queued<Vec<u8>>>);

    const LIMIT: usize = 64 * 1024;

    fn fill(queue: &ByteQueue<Vec<u8>>, payload_len: usize) -> usize {
        (0..=LIMIT)
            .take_while(|_: &usize| queue.try_push(vec![0; payload_len], payload_len).is_ok())
            .count()
    }

    #[test]
    fn a_queue_nobody_reads_never_holds_more_than_its_limit() {
        for payload_len in [0, 1, 1000, LIMIT / 2, LIMIT - MESSAGE_OVERHEAD] {
            let (queue, _rx): Payloads = ByteQueue::new(LIMIT);
            assert_eq!(fill(&queue, payload_len), LIMIT / (payload_len + MESSAGE_OVERHEAD));
        }
    }

    #[test]
    fn a_message_larger_than_the_queue_is_given_back() {
        let (queue, _rx): Payloads = ByteQueue::new(LIMIT);
        assert!(queue.try_push(vec![7; LIMIT], LIMIT).is_err());
    }

    #[test]
    fn room_comes_back_only_once_a_message_is_done_with() {
        let (queue, mut rx): Payloads = ByteQueue::new(LIMIT);
        let payload_len: usize = LIMIT - MESSAGE_OVERHEAD;
        assert_eq!(fill(&queue, payload_len), 1);

        let being_written: Queued<Vec<u8>> = rx.try_recv().expect("one message is queued");
        assert_eq!(fill(&queue, payload_len), 0, "a message still being written is still in memory");

        drop(being_written);
        assert_eq!(fill(&queue, payload_len), 1);
    }

    /// Whether there was room for message `number`, which is four bytes long.
    fn receive(queue: &ByteQueue<Received>, number: u32) -> bool {
        let message: Received = Received {
            channel: NetworkChannel::ReliableOrdered,
            payload: number.to_le_bytes().to_vec(),
        };
        queue.try_push(message, 4).is_ok()
    }

    fn peer(client: ClientId, messages: u32) -> (ByteQueue<Received>, InboundPeer) {
        let (tx, rx): (ByteQueue<Received>, UnboundedReceiver<Queued<Received>>) = ByteQueue::new(LIMIT);
        for number in 0..messages {
            assert!(receive(&tx, number));
        }
        (tx, InboundPeer::new(client, rx))
    }

    fn tick(peers: &mut Vec<InboundPeer>, budget: usize) -> Vec<String> {
        let mut queue: InboundQueue<Queued<Received>> = InboundQueue::new();
        peers.retain_mut(|peer: &mut InboundPeer| peer.drain(budget, &mut queue));

        let mut events: Vec<String> = Vec::new();
        while let Some(event) = queue.poll() {
            events.push(match event {
                NetworkEvent::Connected(client) => format!("{client} connected"),
                NetworkEvent::Disconnected(client) => format!("{client} disconnected"),
                NetworkEvent::Message(client, _, payload) => format!("{client}: {}", payload[0]),
            });
        }
        events
    }

    #[test]
    fn a_flood_is_spread_over_ticks_and_delays_nobody_else() {
        let (_flooder, flooding): (ByteQueue<Received>, InboundPeer) = peer(1, 5);
        let (quiet, quiet_peer): (ByteQueue<Received>, InboundPeer) = peer(2, 1);
        let mut peers: Vec<InboundPeer> = vec![flooding, quiet_peer];

        assert_eq!(tick(&mut peers, 2), ["1 connected", "1: 0", "1: 1", "2 connected", "2: 0"]);

        assert!(receive(&quiet, 1));
        drop(quiet);
        assert_eq!(tick(&mut peers, 2), ["1: 2", "1: 3", "2: 1", "2 disconnected"]);
        assert_eq!(tick(&mut peers, 2), ["1: 4"]);
        assert!(tick(&mut peers, 2).is_empty());
    }

    #[test]
    fn a_flooder_that_leaves_is_gone_after_one_more_share() {
        let (flooder, flooding): (ByteQueue<Received>, InboundPeer) = peer(1, 100);
        let mut peers: Vec<InboundPeer> = vec![flooding];
        drop(flooder);

        assert_eq!(tick(&mut peers, 2), ["1 connected", "1: 0", "1: 1", "1 disconnected"]);
        assert!(tick(&mut peers, 2).is_empty(), "a peer must disconnect exactly once");
        assert!(peers.is_empty());
    }

    #[test]
    fn a_message_takes_up_room_until_the_tick_it_was_handed_in_is_over() {
        let (flooder, mut flooding): (ByteQueue<Received>, InboundPeer) = peer(1, 0);
        while receive(&flooder, 0) {}

        let mut queue: InboundQueue<Queued<Received>> = InboundQueue::new();
        flooding.drain(1, &mut queue);
        assert!(!receive(&flooder, 0), "the game may still be reading it");

        queue.reset();
        assert!(receive(&flooder, 0));
        assert!(!receive(&flooder, 0));
    }
}
