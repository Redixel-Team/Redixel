//! The server's per-peer queues, kept apart from the sockets so that their limits can be tested alone.

use std::sync::Arc;

use redixel_core::ClientId;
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
        let cost: u32 = u32::try_from(Self::cost(payload_len).min(self.limit)).unwrap_or(u32::MAX);

        if let Ok(room) = self.room.clone().acquire_many_owned(cost).await {
            self.tx.send(Queued { item, _room: room }).ok();
        }
    }
}

/// A peer's inbound messages on their way to the game. Every peer has a channel
/// of its own, so one's backlog neither delays nor costs the others anything.
pub(crate) struct InboundPeer {
    client:    ClientId,
    rx:        UnboundedReceiver<Inbound<Vec<u8>>>,
    announced: bool,
}

impl InboundPeer {
    pub(crate) fn new(client: ClientId, rx: UnboundedReceiver<Inbound<Vec<u8>>>) -> Self {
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
    pub(crate) fn drain(&mut self, budget: usize, queue: &mut InboundQueue<Vec<u8>>) -> bool {
        if !self.announced {
            self.announced = true;
            queue.push(Inbound::Connected(self.client));
        }

        // Read before draining: a channel already closed gains no more messages,
        // so none can slip in between the last one taken and `Disconnected`.
        let gone: bool = self.rx.is_closed();

        for _ in 0..budget {
            let Ok(message) = self.rx.try_recv() else { break };
            queue.push(message);
        }

        if gone {
            queue.push(Inbound::Disconnected(self.client));
        }

        !gone
    }
}

#[cfg(test)]
mod tests {
    use redixel_core::{NetworkChannel, NetworkEvent};

    use super::*;

    type Event = Inbound<Vec<u8>>;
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

    fn message(client: ClientId, number: u32) -> Event {
        Inbound::Message {
            client,
            channel: NetworkChannel::ReliableOrdered,
            payload: number.to_le_bytes().to_vec(),
        }
    }

    fn peer(client: ClientId, messages: u32) -> (UnboundedSender<Event>, InboundPeer) {
        let (tx, rx): (UnboundedSender<Event>, UnboundedReceiver<Event>) = unbounded_channel();
        for number in 0..messages {
            tx.send(message(client, number)).ok();
        }
        (tx, InboundPeer::new(client, rx))
    }

    fn tick(peers: &mut Vec<InboundPeer>, budget: usize) -> Vec<String> {
        let mut queue: InboundQueue<Vec<u8>> = InboundQueue::new();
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
        let (_flooder, flooding): (UnboundedSender<Event>, InboundPeer) = peer(1, 5);
        let (quiet, quiet_peer): (UnboundedSender<Event>, InboundPeer) = peer(2, 1);
        let mut peers: Vec<InboundPeer> = vec![flooding, quiet_peer];

        assert_eq!(tick(&mut peers, 2), ["1 connected", "1: 0", "1: 1", "2 connected", "2: 0"]);

        quiet.send(message(2, 1)).ok();
        drop(quiet);
        assert_eq!(tick(&mut peers, 2), ["1: 2", "1: 3", "2: 1", "2 disconnected"]);
        assert_eq!(tick(&mut peers, 2), ["1: 4"]);
        assert!(tick(&mut peers, 2).is_empty());
    }

    #[test]
    fn a_flooder_that_leaves_is_gone_after_one_more_share() {
        let (flooder, flooding): (UnboundedSender<Event>, InboundPeer) = peer(1, 100);
        let mut peers: Vec<InboundPeer> = vec![flooding];
        drop(flooder);

        assert_eq!(tick(&mut peers, 2), ["1 connected", "1: 0", "1: 1", "1 disconnected"]);
        assert!(tick(&mut peers, 2).is_empty(), "a peer must disconnect exactly once");
        assert!(peers.is_empty());
    }
}
