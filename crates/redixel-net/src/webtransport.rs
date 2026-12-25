use std::{
    collections::HashMap,
    fmt::Write,
    io,
    net::SocketAddr,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use bytes::Bytes;
use redixel_core::{
    ClientId, ConnectError, NetworkChannel, NetworkEvent, NetworkManager, NoOpNetwork, SERVER_ID, net::certificate_code,
};
use tokio::{
    runtime::{Builder, Runtime},
    sync::{
        Semaphore,
        mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    },
};
use wtransport::{
    ClientConfig, Connection, Endpoint, Identity, RecvStream, SendStream, ServerConfig, VarInt,
    config::{
        ClientConfigBuilder, QuicTransportConfig,
        states::{WantsRootStore, WantsTransportConfigClient},
    },
    datagram::Datagram,
    endpoint::{IncomingSession, SessionRequest, endpoint_side},
    error::{ConnectingError, StreamWriteError},
    stream::OpeningBiStream,
    tls::{
        Certificate, CertificateChain, Sha256Digest,
        error::{InvalidSan, PemLoadError},
        self_signed::time::{self, OffsetDateTime},
    },
};

use crate::{
    config::{CertSource, HANDSHAKE_TIMEOUT, NetConfig, NetMode, PeerLimits},
    frame::parse_welcome,
    inbound::{Inbound, InboundQueue},
    peer_queue::{ByteQueue, InboundPeer, Queued},
    seq,
};

/// How often the client refreshes its RTT reading from the connection.
const RTT_INTERVAL: Duration = Duration::from_millis(500);

/// Hard cap on a single reliable frame. The receiver allocates exactly the
/// length a peer announces, so this bounds that allocation: without it a corrupt
/// or hostile peer could request a 4 GiB reservation with four bytes.
const MAX_FRAME_LEN: usize = 4 * 1024 * 1024;

/// Bytes of the handshake hello frame: `[u64 protocol_id]`.
const HELLO_LEN: usize = 8;

/// Bytes of the handshake welcome frame: `[u64 client_id][f64 tickrate]`.
const WELCOME_LEN: usize = 16;

/// QUIC application error code sent when a peer fails the protocol handshake.
const PROTOCOL_MISMATCH_CODE: u32 = 1;

/// QUIC application error code sent to a peer disconnected for not keeping up
/// with the reliable messages sent to it.
const TOO_SLOW_CODE: u32 = 2;

/// Least memory a peer's send queue may be configured to, below which QUIC's
/// share of it would hold only a handful of packets.
const MIN_SEND_QUEUE_BYTES: usize = 64 * 1024;

/// QUIC application error code sent to a server whose certificate does not match
/// the code the client was given.
const CERTIFICATE_MISMATCH_CODE: u32 = 3;

/// Worker threads backing a server's transport runtime.
///
/// QUIC work is I/O-bound and the game simulation runs on the calling thread, so
/// tokio's default (one worker per core) only buys context switches — and works
/// against the headless runtime's goal of a small footprint on a modest VPS.
const SERVER_WORKER_THREADS: usize = 2;

/// Worker threads backing a client's transport runtime. A client drives exactly
/// one connection; extra workers would only contend with the render thread.
const CLIENT_WORKER_THREADS: usize = 1;

/// One inbound bridge event carried from an async task to the sync manager: the
/// backend stores payloads as owned `Vec<u8>`, so [`Inbound`] is specialized once
/// here and reused for every channel end.
type InboundEvent = Inbound<Vec<u8>>;

/// An outbound bridge command produced by the sync manager for the dispatcher.
///
/// `payload` is a [`Bytes`] so a broadcast hands every peer a refcount bump
/// rather than a fresh copy of the message.
struct Outgoing {
    target:  Target,
    channel: NetworkChannel,
    payload: Bytes,
}

/// Who an [`Outgoing`] command is addressed to.
enum Target {
    One(ClientId),
    All,
}

/// Writes one length-prefixed (`[u32 len][payload]`, little-endian) frame to
/// a reliable stream — the wire format backing [`NetworkChannel::ReliableOrdered`].
async fn write_frame(send: &mut SendStream, payload: &[u8]) -> Result<(), StreamWriteError> {
    let len: [u8; 4] = (payload.len() as u32).to_le_bytes();
    send.write_all(&len).await?;
    send.write_all(payload).await?;
    Ok(())
}

/// Reads one length-prefixed frame, or `None` once the stream ends, errors, or
/// announces a frame larger than [`MAX_FRAME_LEN`].
async fn read_frame(recv: &mut RecvStream) -> Option<Vec<u8>> {
    let mut len_buf: [u8; 4] = [0; 4];
    recv.read_exact(&mut len_buf).await.ok()?;

    let len: usize = u32::from_le_bytes(len_buf) as usize;
    if len > MAX_FRAME_LEN {
        log::warn!("Peer announced a {len}-byte frame over the {MAX_FRAME_LEN}-byte limit; dropping the stream.");
        return None;
    }

    let mut buf: Vec<u8> = vec![0; len];
    recv.read_exact(&mut buf).await.ok()?;
    Some(buf)
}

/// Spawns the reliable writer and the reliable/datagram readers for one
/// connection, tagging inbound messages with `msg_client`.
fn spawn_connection_tasks<P: AsRef<[u8]> + Send + Sync + 'static>(
    conn: Arc<Connection>,
    send: SendStream,
    recv: RecvStream,
    reliable_rx: UnboundedReceiver<P>,
    msg_client: ClientId,
    inbound_tx: UnboundedSender<InboundEvent>,
) {
    tokio::spawn(reliable_writer(send, reliable_rx));
    tokio::spawn(reliable_reader(recv, msg_client, inbound_tx.clone()));
    tokio::spawn(datagram_reader(conn, msg_client, inbound_tx));
}

/// Whether a reliable message fits in one frame, reporting it if not.
fn fits_frame(payload: &[u8]) -> bool {
    let fits: bool = payload.len() <= MAX_FRAME_LEN;
    if !fits {
        log::error!(
            "Dropping a {}-byte reliable message over the {MAX_FRAME_LEN}-byte frame limit.",
            payload.len()
        );
    }
    fits
}

/// Drains the reliable-send channel onto the connection's stream.
async fn reliable_writer<P: AsRef<[u8]>>(mut send: SendStream, mut rx: UnboundedReceiver<P>) {
    while let Some(payload) = rx.recv().await {
        if !fits_frame(payload.as_ref()) {
            continue;
        }

        if write_frame(&mut send, payload.as_ref()).await.is_err() {
            break;
        }
    }

    send.finish().await.ok();
}

/// Forwards inbound reliable frames as [`Inbound::Message`]s.
async fn reliable_reader(mut recv: RecvStream, client: ClientId, tx: UnboundedSender<InboundEvent>) {
    while let Some(payload) = read_frame(&mut recv).await {
        let sent: bool = tx
            .send(Inbound::Message {
                client,
                channel: NetworkChannel::ReliableOrdered,
                payload,
            })
            .is_ok();

        if !sent {
            break;
        }
    }
}

/// Reassembles inbound datagram fragments (newest-wins) into whole messages and
/// forwards them as [`Inbound::Message`]s.
async fn datagram_reader(conn: Arc<Connection>, client: ClientId, tx: UnboundedSender<InboundEvent>) {
    let mut reassembler: seq::Reassembler = seq::Reassembler::new();

    loop {
        let dgram: Datagram = match conn.receive_datagram().await {
            Ok(dgram) => dgram,
            Err(_) => break,
        };

        let data: Bytes = dgram.payload();
        let Some((seq_num, index, count, fragment)): Option<(u32, u16, u16, &[u8])> = seq::split(&data) else {
            continue;
        };

        let Some(payload): Option<Vec<u8>> = reassembler.push(seq_num, index, count, fragment) else {
            continue;
        };

        let sent: bool = tx
            .send(Inbound::Message {
                client,
                channel: NetworkChannel::UnreliableSequenced,
                payload,
            })
            .is_ok();

        if !sent {
            break;
        }
    }
}

/// Sends `payload` on `conn` as one or more sequenced datagrams, fragmenting it
/// across datagrams when it exceeds the connection's datagram limit and
/// consuming one sequence number from `send_seq` for the whole message.
///
/// Unreliable by contract: a message that cannot be sent is **dropped**, never
/// promoted onto the reliable stream. Promoting it would break the channel's
/// newest-wins ordering (the reliable path carries no sequence and is delivered
/// on a different channel) and would head-of-line block genuine reliable traffic
/// behind a snapshot that is already obsolete by the time it arrives.
///
/// `scratch` is reused across calls, so framing costs no allocation after warmup.
fn send_unreliable(conn: &Connection, scratch: &mut Vec<u8>, send_seq: &mut u32, payload: &[u8]) {
    let Some(max_datagram): Option<usize> = conn.max_datagram_size() else {
        log::debug!("Peer accepts no datagrams; dropping an unreliable message.");
        return;
    };

    let plan: seq::Plan<'_> = match seq::Plan::new(max_datagram, payload) {
        Ok(plan) => plan,
        Err(e) => {
            log::warn!("{e}");
            return;
        }
    };

    let current: u32 = *send_seq;
    *send_seq = send_seq.wrapping_add(1);

    for (index, fragment) in plan.fragments() {
        seq::frame(scratch, current, index, plan.count(), fragment);
        if conn.send_datagram(scratch.as_slice()).is_err() {
            break;
        }
    }
}

/// Makes the identity of a server with no certificate of its own: ECDSA P-256 and
/// valid for 14 days in all, the most a client pinning its hash accepts. One of
/// them is already past, so that a client whose clock is behind accepts it too.
fn self_signed_identity() -> Result<Identity, InvalidSan> {
    Identity::self_signed_builder()
        .subject_alt_names(["localhost"])
        .not_before(OffsetDateTime::now_utc() - time::Duration::days(1))
        .validity_days(14)
        .build()
}

/// Resolves a [`CertSource`] into a wtransport [`Identity`].
async fn make_identity(cert: &CertSource) -> io::Result<Identity> {
    match cert {
        CertSource::SelfSigned => self_signed_identity().map_err(|e: InvalidSan| io::Error::other(e.to_string())),
        CertSource::Pem { cert, key } => Identity::load_pemfiles(cert, key)
            .await
            .map_err(|e: PemLoadError| io::Error::other(e.to_string())),
    }
}

/// Server-internal control: connection lifecycle events for the dispatcher's peer map.
///
/// A peer's `Ready` is always sent before its `Closed` (the watcher that could
/// send `Closed` is spawned only after the `Ready`), and only `Ready` hands the
/// peer's [`InboundPeer`] to the game's side, which announces both `Connected` and
/// `Disconnected` from it. So the game sees one before the other, each exactly
/// once, and neither for a peer that failed handshake.
enum Ctrl {
    Ready {
        client: ClientId,
        handle: ConnHandle,
        peer:   InboundPeer,
    },
    Closed {
        client: ClientId,
    },
}

/// A live peer as seen by the server's dispatcher. `send_seq` is per-peer so one
/// client's targeted traffic never advances another's sequence.
///
/// `reliable` is `None` once the peer fell behind and is being disconnected.
///
/// `_inbound_tx` keeps the peer's inbound channel open for as long as the peer
/// holds its slot, so the game hears `Disconnected` only once the slot is free.
struct ConnHandle {
    conn:        Arc<Connection>,
    reliable:    Option<ByteQueue<Bytes>>,
    send_seq:    u32,
    _inbound_tx: UnboundedSender<InboundEvent>,
}

/// Queues a reliable message for one peer, disconnecting it if it does not fit.
/// Never waits, so a peer that stopped reading cannot hold up the others.
fn send_reliable(client: ClientId, handle: &mut ConnHandle, payload: Bytes) {
    let Some(queue): Option<&ByteQueue<Bytes>> = handle.reliable.as_ref() else {
        return;
    };

    let len: usize = payload.len();
    if queue.try_push(payload, len).is_err() {
        log::warn!("Disconnecting client {client}: no room in its send queue for a {len}-byte reliable message.");
        handle.reliable = None;
        handle.conn.close(VarInt::from_u32(TOO_SLOW_CODE), b"too slow");
    }
}

/// Routes one outbound command to the addressed peer(s), reusing `scratch` to
/// frame datagrams.
fn route_outbound(conns: &mut HashMap<ClientId, ConnHandle>, out: Outgoing, scratch: &mut Vec<u8>) {
    match out.channel {
        NetworkChannel::ReliableOrdered => match out.target {
            Target::One(client) => {
                if let Some(handle) = conns.get_mut(&client) {
                    send_reliable(client, handle, out.payload);
                }
            }
            Target::All => {
                for (client, handle) in conns.iter_mut() {
                    send_reliable(*client, handle, out.payload.clone());
                }
            }
        },
        NetworkChannel::UnreliableSequenced => match out.target {
            Target::One(client) => {
                if let Some(handle) = conns.get_mut(&client) {
                    send_unreliable(&handle.conn, scratch, &mut handle.send_seq, &out.payload);
                }
            }
            Target::All => {
                for handle in conns.values_mut() {
                    send_unreliable(&handle.conn, scratch, &mut handle.send_seq, &out.payload);
                }
            }
        },
    }
}

/// Server event loop: accepts connections up to `max_clients` and dispatches
/// outbound commands.
#[allow(clippy::too_many_arguments)]
async fn run_server(
    endpoint: Endpoint<endpoint_side::Server>,
    tickrate: f64,
    protocol_id: u64,
    max_clients: usize,
    reliable_bytes: usize,
    handshake_timeout: Duration,
    peers_tx: UnboundedSender<InboundPeer>,
    mut outbound_rx: UnboundedReceiver<Queued<Outgoing>>,
) {
    let mut conns: HashMap<ClientId, ConnHandle> = HashMap::new();
    let (ctrl_tx, mut ctrl_rx): (UnboundedSender<Ctrl>, UnboundedReceiver<Ctrl>) = unbounded_channel();
    let mut next_id: ClientId = 1;
    let mut active: usize = 0;
    let mut scratch: Vec<u8> = Vec::new();

    loop {
        tokio::select! {
            incoming = endpoint.accept() => {
                if active >= max_clients {
                    tokio::spawn(reject_session(incoming));
                    continue;
                }

                let id: ClientId = next_id;
                next_id = next_id.wrapping_add(1);
                if next_id == SERVER_ID {
                    next_id = 1;
                }

                active += 1;
                tokio::spawn(handshake_server(
                    incoming,
                    id,
                    tickrate,
                    protocol_id,
                    reliable_bytes,
                    handshake_timeout,
                    ctrl_tx.clone(),
                ));
            }
            Some(ctrl) = ctrl_rx.recv() => match ctrl {
                Ctrl::Ready { client, handle, peer } => {
                    conns.insert(client, handle);
                    peers_tx.send(peer).ok();
                }
                Ctrl::Closed { client } => {
                    active = active.saturating_sub(1);
                    conns.remove(&client);
                }
            },
            Some(out) = outbound_rx.recv() => route_outbound(&mut conns, out.item, &mut scratch),
            else => break,
        }
    }
}

/// Turns away one session because the server is already at `max_clients`.
async fn reject_session(incoming: IncomingSession) {
    match incoming.await {
        Ok(request) => {
            log::warn!("Rejecting {}: server is full.", request.remote_address());
            request.too_many_requests().await;
        }
        Err(e) => log::warn!("webtransport incoming session: {e}"),
    }
}

/// Accepts one session, validates the client's protocol id, and answers with the
/// welcome frame carrying the assigned id and the server's authoritative
/// tickrate. Returns the live connection and its reliable stream, or `None` if
/// the peer failed the handshake.
///
/// Dropping this future (on timeout) drops the last `Arc<Connection>`, closing
/// the connection.
async fn establish(
    incoming: IncomingSession,
    id: ClientId,
    tickrate: f64,
    protocol_id: u64,
) -> Option<(Arc<Connection>, SendStream, RecvStream)> {
    let session_request: SessionRequest = match incoming.await {
        Ok(request) => request,
        Err(e) => {
            log::warn!("webtransport incoming session: {e}");
            return None;
        }
    };

    let connection: Connection = match session_request.accept().await {
        Ok(connection) => connection,
        Err(e) => {
            log::warn!("webtransport accept: {e}");
            return None;
        }
    };

    let conn: Arc<Connection> = Arc::new(connection);
    let (mut send, mut recv): (SendStream, RecvStream) = match conn.accept_bi().await {
        Ok(streams) => streams,
        Err(e) => {
            log::warn!("webtransport accept_bi: {e}");
            return None;
        }
    };

    let hello: Option<Vec<u8>> = read_frame(&mut recv).await;
    let peer_protocol: Option<u64> = hello
        .as_ref()
        .and_then(|frame: &Vec<u8>| frame.get(0..HELLO_LEN))
        .and_then(|bytes: &[u8]| bytes.try_into().ok())
        .map(u64::from_le_bytes);

    match peer_protocol {
        Some(peer) if peer == protocol_id => {}
        Some(peer) => {
            log::warn!("Rejecting client {id}: protocol id {peer:#018x} != {protocol_id:#018x}.");
            conn.close(VarInt::from_u32(PROTOCOL_MISMATCH_CODE), b"protocol mismatch");
            return None;
        }
        None => {
            log::warn!("Rejecting client {id}: malformed or missing hello frame.");
            conn.close(VarInt::from_u32(PROTOCOL_MISMATCH_CODE), b"malformed hello");
            return None;
        }
    }

    let mut welcome: Vec<u8> = Vec::with_capacity(WELCOME_LEN);
    welcome.extend_from_slice(&id.to_le_bytes());
    welcome.extend_from_slice(&tickrate.to_le_bytes());
    if write_frame(&mut send, &welcome).await.is_err() {
        return None;
    }

    Some((conn, send, recv))
}

/// Drives one incoming session through [`establish`] under [`HANDSHAKE_TIMEOUT`],
/// then registers the peer and spawns its tasks.
///
/// Exactly one [`Ctrl::Closed`] is emitted for `id` on every path — here on a
/// failed or timed-out handshake, or later by the connection watcher — so the
/// dispatcher's `max_clients` accounting stays balanced.
async fn handshake_server(
    incoming: IncomingSession,
    id: ClientId,
    tickrate: f64,
    protocol_id: u64,
    reliable_bytes: usize,
    handshake_timeout: Duration,
    ctrl_tx: UnboundedSender<Ctrl>,
) {
    let established: Option<(Arc<Connection>, SendStream, RecvStream)> =
        match tokio::time::timeout(handshake_timeout, establish(incoming, id, tickrate, protocol_id)).await {
            Ok(established) => established,
            Err(_) => {
                log::warn!("Rejecting client {id}: handshake did not complete within {handshake_timeout:?}.");
                None
            }
        };

    let Some((conn, send, recv)): Option<(Arc<Connection>, SendStream, RecvStream)> = established else {
        ctrl_tx.send(Ctrl::Closed { client: id }).ok();
        return;
    };

    let (reliable, reliable_rx): (ByteQueue<Bytes>, UnboundedReceiver<Queued<Bytes>>) = ByteQueue::new(reliable_bytes);
    let (inbound_tx, inbound_rx): (UnboundedSender<InboundEvent>, UnboundedReceiver<InboundEvent>) =
        unbounded_channel();
    ctrl_tx
        .send(Ctrl::Ready {
            client: id,
            handle: ConnHandle {
                conn:        conn.clone(),
                reliable:    Some(reliable),
                send_seq:    0,
                _inbound_tx: inbound_tx.clone(),
            },
            peer:   InboundPeer::new(id, inbound_rx),
        })
        .ok();

    spawn_connection_tasks(conn.clone(), send, recv, reliable_rx, id, inbound_tx);

    tokio::spawn(async move {
        conn.closed().await;
        ctrl_tx.send(Ctrl::Closed { client: id }).ok();
    });
}

/// Authoritative server over WebTransport (any native target), QUIC/HTTP-3
/// via [`wtransport`]. Owns a background tokio runtime bridging its async API
/// to the engine's synchronous [`redixel_core::NetworkManager`].
pub struct WebTransportServer {
    runtime:           Runtime,
    local_addr:        SocketAddr,
    cert_hash:         Option<[u8; 32]>,
    new_peers_rx:      UnboundedReceiver<InboundPeer>,
    peers:             Vec<InboundPeer>,
    messages_per_tick: usize,
    outbound:          ByteQueue<Outgoing>,
    queue:             InboundQueue<Vec<u8>>,
}

impl WebTransportServer {
    /// Binds a WebTransport endpoint on `bind` using `cert` and starts serving on
    /// a background tokio runtime.
    ///
    /// `tickrate` is embedded in the welcome frame sent to every connecting
    /// client. `protocol_id` must match the one the client sends in its hello
    /// frame, or the connection is closed before it is ever announced to the
    /// game. At most `max_clients` peers are admitted; further sessions are
    /// turned away with an HTTP 429.
    ///
    /// Peers get the default [`PeerLimits`]; [`try_build`] takes others from
    /// [`NetConfig::peer_limits`].
    pub fn new(
        bind: SocketAddr,
        cert: &CertSource,
        tickrate: f64,
        protocol_id: u64,
        max_clients: usize,
    ) -> io::Result<Self> {
        let limits: PeerLimits = PeerLimits::default();
        Self::with_limits(bind, cert, tickrate, protocol_id, max_clients, limits, HANDSHAKE_TIMEOUT)
    }

    /// [`new`](Self::new) with explicit limits, and an explicit handshake timeout,
    /// so tests can drive the slot-reclaim path in milliseconds instead of the
    /// production 10 s.
    fn with_limits(
        bind: SocketAddr,
        cert: &CertSource,
        tickrate: f64,
        protocol_id: u64,
        max_clients: usize,
        limits: PeerLimits,
        handshake_timeout: Duration,
    ) -> io::Result<Self> {
        let runtime: Runtime = Builder::new_multi_thread()
            .worker_threads(SERVER_WORKER_THREADS)
            .enable_all()
            .build()?;
        let (peers_tx, new_peers_rx): (UnboundedSender<InboundPeer>, UnboundedReceiver<InboundPeer>) =
            unbounded_channel();

        let send_queue_bytes: usize = limits
            .send_queue_bytes
            .clamp(MIN_SEND_QUEUE_BYTES, Semaphore::MAX_PERMITS);
        // One eighth for QUIC's stream buffer and one for its datagram buffer,
        // which drops its oldest datagrams by itself when full.
        let quic_buffer: usize = send_queue_bytes / 8;
        let (outbound, outbound_rx): (ByteQueue<Outgoing>, UnboundedReceiver<Queued<Outgoing>>) =
            ByteQueue::new(send_queue_bytes);

        let cert: CertSource = cert.clone();
        let (endpoint, cert_hash): (Endpoint<endpoint_side::Server>, Option<[u8; 32]>) =
            runtime.block_on(async move {
                let identity: Identity = make_identity(&cert).await?;
                let cert_hash: Option<[u8; 32]> = match &cert {
                    CertSource::SelfSigned => identity
                        .certificate_chain()
                        .as_slice()
                        .first()
                        .map(|c: &Certificate| *c.hash().as_ref()),
                    CertSource::Pem { .. } => None,
                };

                let mut transport: QuicTransportConfig = QuicTransportConfig::default();
                transport
                    .send_window(quic_buffer as u64)
                    .datagram_send_buffer_size(quic_buffer);

                let mut config: ServerConfig = ServerConfig::builder()
                    .with_bind_address(bind)
                    .with_identity(identity)
                    .build();
                config.quic_config_mut().transport_config(Arc::new(transport));

                io::Result::Ok((Endpoint::server(config)?, cert_hash))
            })?;

        let local_addr: SocketAddr = endpoint.local_addr()?;
        runtime.spawn(run_server(
            endpoint,
            tickrate,
            protocol_id,
            max_clients.max(1),
            send_queue_bytes - 2 * quic_buffer,
            handshake_timeout,
            peers_tx,
            outbound_rx,
        ));

        Ok(Self {
            runtime,
            local_addr,
            cert_hash,
            new_peers_rx,
            peers: Vec::new(),
            messages_per_tick: limits.messages_per_tick.max(1),
            outbound,
            queue: InboundQueue::new(),
        })
    }

    /// The actual bound address (useful when binding to port 0).
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// SHA-256 digest of the server's self-signed certificate, for clients to pin
    /// via [`NetConfig::with_server_cert_hash`](crate::NetConfig::with_server_cert_hash).
    /// `None` for [`CertSource::Pem`] (a CA-trusted cert needs no pinning).
    pub fn cert_hash(&self) -> Option<[u8; 32]> {
        self.cert_hash
    }

    /// Hands a message to the dispatcher. It never waits for a peer, so this
    /// queue only fills when the transport's threads lag behind the game: an
    /// unreliable message is then dropped, and a reliable one, which cannot be
    /// blamed on any peer, waits for room.
    fn dispatch(&self, target: Target, channel: NetworkChannel, payload: &[u8]) {
        let reliable: bool = channel == NetworkChannel::ReliableOrdered;
        if reliable && !fits_frame(payload) {
            return;
        }

        let out: Outgoing = Outgoing {
            target,
            channel,
            payload: Bytes::copy_from_slice(payload),
        };

        if let Err(out) = self.outbound.try_push(out, payload.len())
            && reliable
        {
            self.runtime.block_on(self.outbound.push(out, payload.len()));
        }
    }
}

impl NetworkManager for WebTransportServer {
    fn poll(&mut self) -> Option<NetworkEvent<'_>> {
        self.queue.poll()
    }

    fn send(&mut self, client: ClientId, channel: NetworkChannel, payload: &[u8]) {
        self.dispatch(Target::One(client), channel, payload);
    }

    fn broadcast(&mut self, channel: NetworkChannel, payload: &[u8]) {
        self.dispatch(Target::All, channel, payload);
    }

    fn is_server(&self) -> bool {
        true
    }

    fn certificate_hash(&self) -> Option<[u8; 32]> {
        self.cert_hash
    }

    fn local_client(&self) -> Option<ClientId> {
        None
    }

    fn is_connected(&self) -> bool {
        true
    }

    fn update(&mut self) {
        self.queue.reset();
        while let Ok(peer) = self.new_peers_rx.try_recv() {
            self.peers.push(peer);
        }

        self.peers
            .retain_mut(|peer: &mut InboundPeer| peer.drain(self.messages_per_tick, &mut self.queue));
    }

    fn flush(&mut self) {}
}

/// The readings a client's transport task publishes back to the synchronous
/// manager: the latest round-trip time and the tickrate the server announced in
/// its welcome frame. Both are `f64`/`Duration` values stored as raw bits, so a
/// plain atomic load serves them to the game thread without a lock.
#[derive(Clone)]
struct ClientShared {
    rtt:             Arc<AtomicU64>,
    server_tickrate: Arc<AtomicU64>,
    connect_error:   Arc<OnceLock<ConnectError>>,
}

/// The server a client is after: its address and, if it was given one, the code
/// its certificate must have.
struct Destination {
    url:  String,
    code: Option<String>,
}

/// Whether the certificate `conn`'s server presented has the code `expected`.
///
/// Enough even when TLS accepted any certificate: the handshake still proves the
/// server holds the key of the one it presented.
fn matches_code(conn: &Connection, expected: &str) -> bool {
    conn.peer_identity().is_some_and(|chain: CertificateChain| {
        chain
            .as_slice()
            .first()
            .is_some_and(|leaf: &Certificate| certificate_code(leaf.hash().as_ref()) == expected)
    })
}

/// Opens the session to `server`, announces `protocol_id`, and reads back the
/// welcome frame — the client's whole handshake, and the counterpart to the
/// server's [`establish`]. Returns the live connection, its reliable stream, the
/// assigned id and the server's tickrate, or why any step failed.
///
/// A server whose certificate does not match its code is hung up on before anything
/// of the game's is sent to it.
///
/// Every step is awaited here rather than in [`run_client`] so that *all* of
/// them sit inside one [`HANDSHAKE_TIMEOUT`]: a server that completes the QUIC
/// handshake but never accepts the stream, or accepts it and then goes silent,
/// must not be able to hang the client on any single step.
async fn client_handshake(
    endpoint: Endpoint<endpoint_side::Client>,
    server: &Destination,
    protocol_id: u64,
) -> Result<(Arc<Connection>, SendStream, RecvStream, ClientId, f64), ConnectError> {
    let Destination { url, code }: &Destination = server;

    let connection: Connection = match endpoint.connect(url).await {
        Ok(connection) => connection,
        Err(e) => {
            log::error!("webtransport connect to {url}: {e}");
            return Err(connecting_error(&e));
        }
    };

    if let Some(code) = code
        && !matches_code(&connection, code)
    {
        log::error!("webtransport: the server at {url} does not have the code {code}; disconnecting.");
        connection.close(VarInt::from_u32(CERTIFICATE_MISMATCH_CODE), b"certificate mismatch");
        return Err(ConnectError::ServerNotVerified);
    }

    let conn: Arc<Connection> = Arc::new(connection);
    let opening: OpeningBiStream = match conn.open_bi().await {
        Ok(opening) => opening,
        Err(e) => {
            log::error!("webtransport open_bi: {e}");
            return Err(ConnectError::Failed);
        }
    };

    let (mut send, mut recv): (SendStream, RecvStream) = match opening.await {
        Ok(streams) => streams,
        Err(e) => {
            log::error!("webtransport open_bi finish: {e}");
            return Err(ConnectError::Failed);
        }
    };

    if write_frame(&mut send, &protocol_id.to_le_bytes()).await.is_err() {
        log::error!("webtransport: failed to send hello");
        return Err(ConnectError::Failed);
    }

    let welcome: Vec<u8> = match read_frame(&mut recv).await {
        Some(frame) => frame,
        None => {
            log::error!("webtransport: server closed before the welcome frame (protocol id mismatch?)");
            return Err(ConnectError::Failed);
        }
    };

    let (id, tickrate): (ClientId, f64) = match parse_welcome(&welcome) {
        Some(parsed) => parsed,
        None => {
            log::error!("webtransport: malformed welcome");
            return Err(ConnectError::Failed);
        }
    };

    Ok((conn, send, recv, id, tickrate))
}

/// Tells a certificate TLS refused from every other way of failing to connect.
fn connecting_error(e: &ConnectingError) -> ConnectError {
    // wtransport keeps the TLS alert private, so rustls's wording is all there is to go by.
    if e.to_string().contains("invalid peer certificate") {
        ConnectError::ServerNotVerified
    } else {
        ConnectError::Failed
    }
}

/// Client event loop: connects, announces its protocol id, learns its assigned
/// id and the server's tickrate, then dispatches outbound traffic.
async fn run_client(
    endpoint: Endpoint<endpoint_side::Client>,
    server: Destination,
    protocol_id: u64,
    handshake_timeout: Duration,
    inbound_tx: UnboundedSender<InboundEvent>,
    mut outbound_rx: UnboundedReceiver<Outgoing>,
    shared: ClientShared,
) {
    let ClientShared {
        rtt,
        server_tickrate,
        connect_error,
    }: ClientShared = shared;

    let handshake: Result<(Arc<Connection>, SendStream, RecvStream, ClientId, f64), ConnectError> =
        tokio::time::timeout(handshake_timeout, client_handshake(endpoint, &server, protocol_id))
            .await
            .unwrap_or_else(|_| {
                log::error!(
                    "webtransport: handshake with {} did not complete within {handshake_timeout:?}.",
                    server.url
                );
                Err(ConnectError::Failed)
            });

    let (conn, send, recv, id, tickrate): (Arc<Connection>, SendStream, RecvStream, ClientId, f64) = match handshake {
        Ok(established) => established,
        Err(e) => {
            connect_error.set(e).ok();
            return;
        }
    };

    server_tickrate.store(tickrate.to_bits(), Ordering::Relaxed);
    inbound_tx.send(Inbound::Connected(id)).ok();

    let (reliable_tx, reliable_rx): (UnboundedSender<Bytes>, UnboundedReceiver<Bytes>) = unbounded_channel();
    spawn_connection_tasks(conn.clone(), send, recv, reliable_rx, SERVER_ID, inbound_tx.clone());

    let watch_conn: Arc<Connection> = conn.clone();
    tokio::spawn(async move {
        watch_conn.closed().await;
        inbound_tx.send(Inbound::Disconnected(id)).ok();
    });

    let rtt_conn: Arc<Connection> = conn.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = tokio::time::sleep(RTT_INTERVAL) => {
                    rtt.store(rtt_conn.rtt().as_micros() as u64, Ordering::Relaxed);
                }
                _ = rtt_conn.closed() => break,
            }
        }
    });

    let mut scratch: Vec<u8> = Vec::new();
    let mut send_seq: u32 = 0;

    while let Some(out) = outbound_rx.recv().await {
        match out.channel {
            NetworkChannel::ReliableOrdered => {
                reliable_tx.send(out.payload).ok();
            }
            NetworkChannel::UnreliableSequenced => send_unreliable(&conn, &mut scratch, &mut send_seq, &out.payload),
        }
    }
}

/// Client connection to a [`WebTransportServer`], same async/sync bridge.
///
/// A dropped connection is terminal: [`is_connected`](NetworkManager::is_connected)
/// latches to `false` and the transport does **not** attempt to reconnect.
/// Reconnection is the game's call — construct a fresh client.
pub struct WebTransportClient {
    _runtime:        Runtime,
    inbound_rx:      UnboundedReceiver<InboundEvent>,
    outbound_tx:     UnboundedSender<Outgoing>,
    queue:           InboundQueue<Vec<u8>>,
    id:              Option<ClientId>,
    connected:       bool,
    rtt:             Arc<AtomicU64>,
    server_tickrate: Arc<AtomicU64>,
    connect_error:   Arc<OnceLock<ConnectError>>,
}

impl WebTransportClient {
    /// Connects to `connect`, announcing `config.protocol_id` in its hello frame —
    /// a server configured with a different id closes the connection immediately.
    ///
    /// With `config.server_name` set, uses `https://{name}:{port}`; otherwise
    /// `https://{connect}`. The server is verified as [`NetConfig`] describes;
    /// with nothing to verify it by, or a malformed code, this is an
    /// [`InvalidInput`](io::ErrorKind::InvalidInput) error and nothing is sent.
    pub fn new(connect: SocketAddr, config: &NetConfig) -> io::Result<Self> {
        Self::with_handshake_timeout(connect, config, HANDSHAKE_TIMEOUT)
    }

    /// [`new`](Self::new) with an explicit handshake timeout, so tests can drive
    /// the give-up-on-a-silent-server path in milliseconds instead of the
    /// production 10 s.
    fn with_handshake_timeout(
        connect: SocketAddr,
        config: &NetConfig,
        handshake_timeout: Duration,
    ) -> io::Result<Self> {
        let code: Option<String> = config.parsed_server_code()?;
        let client_config: ClientConfig = client_config(config, code.is_some())?;
        let url: String = match &config.server_name {
            Some(name) => format!("https://{name}:{}", connect.port()),
            None => format!("https://{connect}"),
        };

        let runtime: Runtime = Builder::new_multi_thread()
            .worker_threads(CLIENT_WORKER_THREADS)
            .enable_all()
            .build()?;
        let (inbound_tx, inbound_rx): (UnboundedSender<InboundEvent>, UnboundedReceiver<InboundEvent>) =
            unbounded_channel();
        let (outbound_tx, outbound_rx): (UnboundedSender<Outgoing>, UnboundedReceiver<Outgoing>) = unbounded_channel();
        let rtt: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
        let server_tickrate: Arc<AtomicU64> = Arc::new(AtomicU64::new(0));
        let connect_error: Arc<OnceLock<ConnectError>> = Arc::new(OnceLock::new());

        let endpoint: Endpoint<endpoint_side::Client> =
            runtime.block_on(async move { Endpoint::client(client_config) })?;

        runtime.spawn(run_client(
            endpoint,
            Destination { url, code },
            config.protocol_id,
            handshake_timeout,
            inbound_tx,
            outbound_rx,
            ClientShared {
                rtt:             rtt.clone(),
                server_tickrate: server_tickrate.clone(),
                connect_error:   connect_error.clone(),
            },
        ));

        Ok(Self {
            _runtime: runtime,
            inbound_rx,
            outbound_tx,
            queue: InboundQueue::new(),
            id: None,
            connected: false,
            rtt,
            server_tickrate,
            connect_error,
        })
    }
}

/// What TLS holds the server to: the strictest check `config` asks for, never a
/// weaker one in its place. `has_code` is whether [`matches_code`] follows it.
fn client_config(config: &NetConfig, has_code: bool) -> io::Result<ClientConfig> {
    let builder: ClientConfigBuilder<WantsRootStore> = ClientConfig::builder().with_bind_default();

    let builder: ClientConfigBuilder<WantsTransportConfigClient> = if let Some(hash) = config.server_cert_hash {
        builder.with_server_certificate_hashes([Sha256Digest::new(hash)])
    } else if config.server_name.is_some() {
        builder.with_native_certs()
    } else if has_code {
        builder.with_no_cert_validation()
    } else if config.insecure_skip_verify {
        log::warn!("Connecting without verifying the server: anyone on the network can pose as it.");
        builder.with_no_cert_validation()
    } else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "refusing to connect with nothing to verify the server by: set its code, certificate hash or name in \
             NetConfig",
        ));
    };

    Ok(builder.build())
}

impl NetworkManager for WebTransportClient {
    fn poll(&mut self) -> Option<NetworkEvent<'_>> {
        self.queue.poll()
    }

    fn send(&mut self, _client: ClientId, channel: NetworkChannel, payload: &[u8]) {
        self.outbound_tx
            .send(Outgoing {
                target: Target::One(SERVER_ID),
                channel,
                payload: Bytes::copy_from_slice(payload),
            })
            .ok();
    }

    fn broadcast(&mut self, channel: NetworkChannel, payload: &[u8]) {
        self.send(SERVER_ID, channel, payload);
    }

    fn is_server(&self) -> bool {
        false
    }

    fn local_client(&self) -> Option<ClientId> {
        self.id
    }

    fn is_connected(&self) -> bool {
        self.connected
    }

    fn connect_error(&self) -> Option<ConnectError> {
        self.connect_error.get().copied()
    }

    fn rtt(&self) -> f32 {
        self.rtt.load(Ordering::Relaxed) as f32 / 1_000_000.0
    }

    fn server_tickrate(&self) -> Option<f64> {
        let rate: f64 = f64::from_bits(self.server_tickrate.load(Ordering::Relaxed));
        (rate > 0.0).then_some(rate)
    }

    fn update(&mut self) {
        self.queue.reset();
        while let Ok(msg) = self.inbound_rx.try_recv() {
            match &msg {
                Inbound::Connected(id) => {
                    self.id = Some(*id);
                    self.connected = true;
                }
                Inbound::Disconnected(..) => self.connected = false,
                Inbound::Message { .. } => {}
            }

            self.queue.push(msg);
        }
    }

    fn flush(&mut self) {}
}

/// Hex-encodes `bytes` as a lowercase string with no separators.
fn to_hex(bytes: &[u8]) -> String {
    let mut out: String = String::with_capacity(bytes.len() * 2);

    for byte in bytes {
        write!(out, "{byte:02x}").expect("writing to a String cannot fail");
    }

    out
}

/// Starts the native WebTransport [`NetworkManager`] for `config`, or reports
/// why it could not. `tickrate` is the local authoritative rate; a server
/// embeds it in its welcome frame, a client ignores its own value and adopts
/// whatever the server announces instead.
pub fn try_build(config: &NetConfig, tickrate: f64) -> io::Result<Box<dyn NetworkManager>> {
    match &config.mode {
        NetMode::Server { bind } => {
            let server: WebTransportServer = WebTransportServer::with_limits(
                *bind,
                &config.cert,
                tickrate,
                config.protocol_id,
                config.max_clients,
                config.peer_limits,
                HANDSHAKE_TIMEOUT,
            )?;
            log::info!(
                "WebTransport server listening on {} (max {} clients).",
                server.local_addr(),
                config.max_clients.max(1)
            );
            if let Some(hash) = server.cert_hash() {
                log::info!("WebTransport server certificate hash (sha-256): {}", to_hex(&hash));
                log::info!("WebTransport server code: {}", certificate_code(&hash));
            }
            Ok(Box::new(server))
        }
        NetMode::Client { connect } => {
            let client: WebTransportClient = WebTransportClient::new(*connect, config)?;
            log::info!("WebTransport client connecting to {connect}.");
            Ok(Box::new(client))
        }
        NetMode::Offline => Ok(Box::new(NoOpNetwork)),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io,
        net::{SocketAddr, UdpSocket},
        path::PathBuf,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc::{Receiver, Sender, channel},
        },
        thread::sleep,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    use redixel_core::{
        ClientId, ConnectError, NetworkChannel, NetworkEvent, NetworkManager, SERVER_ID, net::certificate_code,
    };
    use wtransport::{
        ClientConfig, Connection, Endpoint, Identity, RecvStream, SendStream, ServerConfig,
        config::QuicTransportConfig,
        endpoint::{IncomingSession, endpoint_side},
        tls::{
            Certificate,
            client::ServerHashVerification,
            rustls::{
                client::danger::ServerCertVerifier,
                pki_types::{CertificateDer, ServerName, UnixTime},
            },
        },
    };

    use super::{
        MIN_SEND_QUEUE_BYTES, WebTransportClient, WebTransportServer, read_frame, self_signed_identity, try_build,
        write_frame,
    };
    use crate::config::{CertSource, DEFAULT_PROTOCOL_ID, HANDSHAKE_TIMEOUT, NetConfig, PeerLimits, build};

    const SETTLE_BUDGET: Duration = Duration::from_secs(HANDSHAKE_TIMEOUT.as_secs() * 3);
    const REJECT_BUDGET: Duration = Duration::from_secs(3);
    const MAX_CLIENTS: usize = 4;

    fn server_on_free_port(tickrate: f64) -> WebTransportServer {
        server_with_capacity(tickrate, MAX_CLIENTS)
    }

    fn server_with_capacity(tickrate: f64, max_clients: usize) -> WebTransportServer {
        let bind: SocketAddr = "127.0.0.1:0".parse().expect("valid address");
        WebTransportServer::new(bind, &CertSource::SelfSigned, tickrate, DEFAULT_PROTOCOL_ID, max_clients)
            .expect("server binds")
    }

    fn joining(server: &WebTransportServer) -> NetConfig {
        NetConfig::client(server.local_addr()).with_server_cert_hash(server.cert_hash().expect("self-signed"))
    }

    fn client_to(addr: SocketAddr, config: &NetConfig) -> WebTransportClient {
        WebTransportClient::new(addr, config).expect("client constructs")
    }

    fn loopback_pair() -> (WebTransportServer, WebTransportClient) {
        let server: WebTransportServer = server_on_free_port(60.0);
        let client: WebTransportClient = client_to(server.local_addr(), &joining(&server));
        (server, client)
    }

    fn pump(
        server: &mut WebTransportServer,
        client: &mut WebTransportClient,
        budget: Duration,
        mut done: impl FnMut(&mut WebTransportServer, &mut WebTransportClient) -> bool,
    ) -> bool {
        let deadline: Instant = Instant::now() + budget;

        while Instant::now() < deadline {
            server.update();
            client.update();

            if done(server, client) {
                return true;
            }

            server.flush();
            client.flush();
            sleep(Duration::from_millis(5));
        }

        false
    }

    #[test]
    fn try_build_reports_a_port_already_taken() {
        let taken: WebTransportServer = server_on_free_port(60.0);
        let config: NetConfig = NetConfig::server(taken.local_addr());
        assert!(try_build(&config, 60.0).is_err());
        assert!(!build(&config, 60.0).is_server());

        let free: NetConfig = NetConfig::server("127.0.0.1:0".parse().unwrap());
        assert!(try_build(&free, 60.0).unwrap().is_server());
    }

    #[test]
    fn a_server_gives_browsers_its_certificate_and_a_client_has_none() {
        let (server, client): (WebTransportServer, WebTransportClient) = loopback_pair();
        let hash: Option<[u8; 32]> = NetworkManager::certificate_hash(&server);
        assert!(hash.is_some());
        assert_eq!(hash, server.cert_hash());
        assert_eq!(NetworkManager::certificate_hash(&client), None);
        assert_eq!(NetworkManager::certificate_code(&client), None);
    }

    #[test]
    fn server_binds_and_reports_role() {
        let server: WebTransportServer = server_on_free_port(60.0);
        assert!(server.is_server());
        assert_eq!(server.local_client(), None);
    }

    #[test]
    fn cert_hash_is_some_for_self_signed_and_none_for_pem() {
        let bind: SocketAddr = "127.0.0.1:0".parse().unwrap();
        let self_signed: WebTransportServer =
            WebTransportServer::new(bind, &CertSource::SelfSigned, 60.0, DEFAULT_PROTOCOL_ID, MAX_CLIENTS)
                .expect("server binds");

        assert!(self_signed.cert_hash().is_some());

        let dir: PathBuf = std::env::temp_dir();
        let cert_path: PathBuf = dir.join("redixel-net-test-cert-hash-cert.pem");
        let key_path: PathBuf = dir.join("redixel-net-test-cert-hash-key.pem");

        let identity: Identity = Identity::self_signed(["localhost"]).expect("self-signed identity");
        let runtime: tokio::runtime::Runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        runtime.block_on(async {
            identity
                .certificate_chain()
                .store_pemfile(&cert_path)
                .await
                .expect("store cert pemfile");
            identity
                .private_key()
                .store_secret_pemfile(&key_path)
                .await
                .expect("store key pemfile");
        });

        let pem_server: WebTransportServer = WebTransportServer::new(
            bind,
            &CertSource::Pem {
                cert: cert_path.clone(),
                key:  key_path.clone(),
            },
            60.0,
            DEFAULT_PROTOCOL_ID,
            MAX_CLIENTS,
        )
        .expect("server binds with pem cert");
        assert!(pem_server.cert_hash().is_none());

        std::fs::remove_file(&cert_path).ok();
        std::fs::remove_file(&key_path).ok();
    }

    /// Whether a client with `config` gets in, or the reason it did not.
    fn join(server: &mut WebTransportServer, config: &NetConfig) -> Result<(), ConnectError> {
        let mut client: WebTransportClient = client_to(server.local_addr(), config);
        let settled: bool = pump(
            server,
            &mut client,
            SETTLE_BUDGET,
            |_s: &mut WebTransportServer, c: &mut WebTransportClient| c.is_connected() || c.connect_error().is_some(),
        );
        assert!(settled, "the client neither connected nor failed");
        client.connect_error().map_or(Ok(()), Err)
    }

    #[test]
    fn a_client_connects_only_to_the_certificate_it_was_given() {
        let mut server: WebTransportServer = server_with_capacity(60.0, 16);
        let hash: [u8; 32] = server.cert_hash().expect("self-signed");
        let code: String = NetworkManager::certificate_code(&server).expect("self-signed");
        let client: NetConfig = NetConfig::client(server.local_addr());

        let right_hash: NetConfig = client.clone().with_server_cert_hash(hash);
        assert_eq!(join(&mut server, &right_hash), Ok(()));
        assert_eq!(join(&mut server, &right_hash.with_server_code(&code)), Ok(()));
        assert_eq!(join(&mut server, &client.clone().with_server_code(code.to_lowercase())), Ok(()));

        // Asking for no checks too must not get a client past one that fails.
        let refused: Result<(), ConnectError> = Err(ConnectError::ServerNotVerified);
        let client: NetConfig = client.with_insecure_skip_verify();
        assert_eq!(join(&mut server, &client.clone().with_server_cert_hash([7; 32])), refused);
        assert_eq!(join(&mut server, &client.clone().with_server_code("0000000000")), refused);

        let mut by_name: NetConfig = client.clone();
        by_name.server_name = Some(server.local_addr().ip().to_string());
        assert_eq!(join(&mut server, &by_name), refused, "no authority signed this certificate");

        assert_eq!(join(&mut server, &client), Ok(()));
    }

    #[test]
    fn a_client_with_nothing_to_verify_the_server_by_is_refused() {
        let server: WebTransportServer = server_on_free_port(60.0);
        let config: NetConfig = NetConfig::client(server.local_addr());
        let refused = |config: &NetConfig| try_build(config, 60.0).err().map(|e: io::Error| e.kind());

        assert_eq!(refused(&config), Some(io::ErrorKind::InvalidInput));
        assert_eq!(
            refused(&config.with_server_code("ABCDE").with_insecure_skip_verify()),
            Some(io::ErrorKind::InvalidInput),
            "a malformed code must not count as none"
        );
    }

    #[test]
    fn a_server_with_another_code_is_hung_up_on_before_the_hello() {
        let server: MuteServer = mute_server();
        let config: NetConfig = NetConfig::client(server.addr).with_server_code("0000000000");
        let client: WebTransportClient = client_to(server.addr, &config);

        let deadline: Instant = Instant::now() + SETTLE_BUDGET;
        while Instant::now() < deadline && !(server.hung_up.load(Ordering::Relaxed) && client.connect_error().is_some())
        {
            sleep(Duration::from_millis(5));
        }

        assert!(server.hung_up.load(Ordering::Relaxed), "the client never hung up");
        assert!(!server.stream_opened.load(Ordering::Relaxed), "the hello's stream was opened");
        assert_eq!(client.connect_error(), Some(ConnectError::ServerNotVerified));
    }

    #[test]
    fn a_server_that_does_not_answer_is_not_a_wrong_code() {
        let silent: UdpSocket = UdpSocket::bind("127.0.0.1:0").expect("socket binds");
        let addr: SocketAddr = silent.local_addr().expect("bound");
        let config: NetConfig = NetConfig::client(addr).with_server_code("0000000000");
        let client: WebTransportClient =
            WebTransportClient::with_handshake_timeout(addr, &config, Duration::from_millis(200))
                .expect("client constructs");

        let deadline: Instant = Instant::now() + SETTLE_BUDGET;
        while Instant::now() < deadline && client.connect_error().is_none() {
            sleep(Duration::from_millis(5));
        }
        assert_eq!(client.connect_error(), Some(ConnectError::Failed));
    }

    #[test]
    fn a_self_signed_certificate_can_be_pinned_for_13_days_by_clocks_a_little_off() {
        let identity: Identity = self_signed_identity().expect("self-signed identity");
        let certificate: &Certificate = &identity.certificate_chain().as_slice()[0];
        let verifier: ServerHashVerification = ServerHashVerification::new([certificate.hash()]);
        let now: Duration = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970");
        let accepted = |at: Duration| -> bool {
            verifier
                .verify_server_cert(
                    &CertificateDer::from(certificate.der()),
                    &[],
                    &ServerName::try_from("localhost").expect("valid name"),
                    &[],
                    UnixTime::since_unix_epoch(at),
                )
                .is_ok()
        };

        const HOUR: Duration = Duration::from_secs(60 * 60);
        assert!(accepted(now - 23 * HOUR));
        assert!(accepted(now));
        assert!(accepted(now + (13 * 24 - 1) * HOUR));
        assert!(!accepted(now + (13 * 24 + 1) * HOUR));
    }

    #[test]
    fn webtransport_handshake_over_localhost() {
        let (mut server, mut client): (WebTransportServer, WebTransportClient) = loopback_pair();

        let connected: bool = pump(
            &mut server,
            &mut client,
            SETTLE_BUDGET,
            |_s: &mut WebTransportServer, c: &mut WebTransportClient| c.is_connected(),
        );

        assert!(connected, "client failed to connect over localhost WebTransport");
        assert_eq!(client.server_tickrate(), Some(60.0));
    }

    #[test]
    fn server_at_capacity_turns_away_further_clients() {
        let mut server: WebTransportServer = server_with_capacity(60.0, 1);
        let addr: SocketAddr = server.local_addr();

        let config: NetConfig = joining(&server);

        let mut first: WebTransportClient = client_to(addr, &config);
        assert!(
            pump(
                &mut server,
                &mut first,
                SETTLE_BUDGET,
                |_s: &mut WebTransportServer, c: &mut WebTransportClient| c.is_connected()
            ),
            "the first client must fill the single slot"
        );

        let mut second: WebTransportClient = client_to(addr, &config);
        let admitted: bool = pump(
            &mut server,
            &mut second,
            REJECT_BUDGET,
            |_s: &mut WebTransportServer, c: &mut WebTransportClient| c.is_connected(),
        );

        assert!(!admitted, "server admitted a client past max_clients");
        assert!(first.is_connected(), "rejecting a new peer must not disturb the seated one");
    }

    #[allow(dead_code)]
    struct StalledPeer {
        runtime:    tokio::runtime::Runtime,
        endpoint:   wtransport::Endpoint<wtransport::endpoint::endpoint_side::Client>,
        connection: wtransport::Connection,
        streams:    (wtransport::SendStream, wtransport::RecvStream),
    }

    fn stall_handshake(addr: SocketAddr) -> StalledPeer {
        let runtime: tokio::runtime::Runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("stall runtime builds");

        let (endpoint, connection, streams): (Endpoint<endpoint_side::Client>, Connection, (SendStream, RecvStream)) =
            runtime.block_on(async move {
                // A window far past any limit under test, as a hostile peer would announce.
                let mut transport: QuicTransportConfig = QuicTransportConfig::default();
                transport.stream_receive_window((64u32 * 1024 * 1024).into());

                let mut config: ClientConfig = ClientConfig::builder()
                    .with_bind_default()
                    .with_no_cert_validation()
                    .build();
                config.quic_config_mut().transport_config(Arc::new(transport));

                let endpoint: Endpoint<endpoint_side::Client> = Endpoint::client(config).expect("stall endpoint");
                let connection: Connection = endpoint
                    .connect(format!("https://{addr}"))
                    .await
                    .expect("stall connects");

                let streams: (SendStream, RecvStream) = connection
                    .open_bi()
                    .await
                    .expect("stall open_bi")
                    .await
                    .expect("stall bi ready");

                (endpoint, connection, streams)
            });

        StalledPeer {
            runtime,
            endpoint,
            connection,
            streams,
        }
    }

    #[test]
    fn stalled_handshake_frees_its_slot_after_the_timeout() {
        let handshake_timeout: Duration = Duration::from_millis(500);
        let bind: SocketAddr = "127.0.0.1:0".parse().expect("valid address");
        let mut server: WebTransportServer = WebTransportServer::with_limits(
            bind,
            &CertSource::SelfSigned,
            60.0,
            DEFAULT_PROTOCOL_ID,
            1,
            PeerLimits::default(),
            handshake_timeout,
        )
        .expect("server binds");
        let addr: SocketAddr = server.local_addr();

        let stalled: StalledPeer = stall_handshake(addr);
        sleep(handshake_timeout * 3);

        let mut client: WebTransportClient = client_to(addr, &joining(&server));
        let connected: bool = pump(
            &mut server,
            &mut client,
            SETTLE_BUDGET,
            |_s: &mut WebTransportServer, c: &mut WebTransportClient| c.is_connected(),
        );

        assert!(connected, "the slot was never reclaimed after the stalled handshake timed out");

        drop(stalled);
    }

    fn server_with_limits(max_clients: usize, limits: PeerLimits) -> WebTransportServer {
        let bind: SocketAddr = "127.0.0.1:0".parse().expect("valid address");
        WebTransportServer::with_limits(
            bind,
            &CertSource::SelfSigned,
            60.0,
            DEFAULT_PROTOCOL_ID,
            max_clients,
            limits,
            HANDSHAKE_TIMEOUT,
        )
        .expect("server binds")
    }

    /// A peer that joins and then goes silent, not even acknowledging what it is
    /// sent, until the returned sender is dropped.
    fn connect_and_freeze(addr: SocketAddr) -> (StalledPeer, ClientId, Sender<()>) {
        let mut peer: StalledPeer = stall_handshake(addr);
        let (send, recv): (&mut SendStream, &mut RecvStream) = (&mut peer.streams.0, &mut peer.streams.1);

        let welcome: Vec<u8> = peer.runtime.block_on(async move {
            write_frame(send, &DEFAULT_PROTOCOL_ID.to_le_bytes())
                .await
                .expect("hello is sent");
            read_frame(recv).await.expect("server welcomes the peer")
        });

        let id: ClientId = ClientId::from_le_bytes(welcome[..8].try_into().expect("welcome starts with the id"));
        let (thaw, frozen): (Sender<()>, Receiver<()>) = channel();
        peer.runtime.spawn(async move { frozen.recv().is_ok() });
        (peer, id, thaw)
    }

    fn collect_lost(server: &mut WebTransportServer, lost: &mut Vec<ClientId>) {
        while let Some(event) = server.poll() {
            if let NetworkEvent::Disconnected(id) = event {
                lost.push(id);
            }
        }
    }

    #[test]
    fn a_peer_that_never_reads_is_dropped_and_frees_its_slot() {
        const MESSAGE_LEN: usize = 64 * 1024;
        const MESSAGES: u8 = 16;

        let limits: PeerLimits = PeerLimits {
            send_queue_bytes: 4 * MESSAGE_LEN,
            ..PeerLimits::default()
        };
        let mut server: WebTransportServer = server_with_limits(2, limits);
        let addr: SocketAddr = server.local_addr();
        let (_stalled, stalled_id, _thaw): (StalledPeer, ClientId, Sender<()>) = connect_and_freeze(addr);
        let mut healthy: WebTransportClient = client_to(addr, &joining(&server));

        let mut lost: Vec<ClientId> = Vec::new();
        let mut connected: usize = 0;
        assert!(
            pump(&mut server, &mut healthy, SETTLE_BUDGET, |s, c| {
                while let Some(event) = s.poll() {
                    connected += usize::from(matches!(event, NetworkEvent::Connected(..)));
                }
                connected == 2 && c.is_connected()
            }),
            "both peers must connect"
        );

        // One at a time, each once the healthy peer has the one before, so that only
        // the stalled peer's queue can grow. Together they are four times the limit.
        for number in 0..MESSAGES {
            server.broadcast(NetworkChannel::ReliableOrdered, &[number; MESSAGE_LEN]);

            let delivered: bool = pump(&mut server, &mut healthy, SETTLE_BUDGET, |s, c| {
                collect_lost(s, &mut lost);

                let mut delivered: bool = false;
                while let Some(event) = c.poll() {
                    if let NetworkEvent::Message(_, _, payload) = event {
                        assert_eq!(payload, [number; MESSAGE_LEN]);
                        delivered = true;
                    }
                }
                delivered
            });
            assert!(delivered, "the stalled peer held up message {number} to the healthy one");
        }

        // Well before QUIC's own 30-second idle timeout, which would drop it anyway.
        pump(&mut server, &mut healthy, HANDSHAKE_TIMEOUT, |s, _c| {
            collect_lost(s, &mut lost);
            !lost.is_empty()
        });
        assert_eq!(lost, [stalled_id], "the stalled peer is over its limit and must be dropped");

        let mut next: WebTransportClient = client_to(addr, &joining(&server));
        assert!(
            pump(&mut server, &mut next, SETTLE_BUDGET, |s, c| {
                collect_lost(s, &mut lost);
                c.is_connected()
            }),
            "the dropped peer's slot was never freed"
        );
        assert_eq!(lost, [stalled_id], "only the stalled peer is dropped, and reported once");
    }

    #[test]
    fn a_reliable_message_larger_than_the_outbound_queue_does_not_hang_the_game() {
        let limits: PeerLimits = PeerLimits {
            send_queue_bytes: 0,
            ..PeerLimits::default()
        };
        let mut server: WebTransportServer = server_with_limits(1, limits);
        let payload: Vec<u8> = vec![0; MIN_SEND_QUEUE_BYTES * 4];

        for _ in 0..8 {
            server.broadcast(NetworkChannel::ReliableOrdered, &payload);
        }
    }

    #[test]
    fn a_flooding_client_gets_its_budget_each_tick_and_loses_nothing() {
        const BUDGET: usize = 10;
        const FLOOD: u32 = 500;

        let limits: PeerLimits = PeerLimits {
            messages_per_tick: BUDGET,
            ..PeerLimits::default()
        };
        let mut server: WebTransportServer = server_with_limits(2, limits);
        let addr: SocketAddr = server.local_addr();
        let mut flooder: WebTransportClient = client_to(addr, &joining(&server));
        assert!(pump(&mut server, &mut flooder, SETTLE_BUDGET, |_s, c| c.is_connected()));

        for number in 0..FLOOD {
            flooder.send(SERVER_ID, NetworkChannel::ReliableOrdered, &number.to_le_bytes());
        }

        let mut received: Vec<u32> = Vec::new();
        pump(&mut server, &mut flooder, SETTLE_BUDGET, |s, _c| {
            let before: usize = received.len();
            while let Some(event) = s.poll() {
                if let NetworkEvent::Message(_, _, payload) = event {
                    received.push(u32::from_le_bytes(payload.try_into().expect("four bytes")));
                }
            }
            assert!(received.len() - before <= BUDGET, "one tick took more than the budget");
            received.len() == FLOOD as usize
        });

        assert!(received.iter().copied().eq(0..FLOOD), "{received:?}");
    }

    struct MuteServer {
        _runtime:      tokio::runtime::Runtime,
        addr:          SocketAddr,
        cert_hash:     [u8; 32],
        stream_opened: Arc<AtomicBool>,
        hung_up:       Arc<AtomicBool>,
    }

    impl MuteServer {
        fn joining(&self) -> NetConfig {
            NetConfig::client(self.addr).with_server_code(certificate_code(&self.cert_hash))
        }
    }

    fn mute_server() -> MuteServer {
        let runtime: tokio::runtime::Runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("mute runtime builds");

        let stream_opened: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let hung_up: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
        let identity: Identity = self_signed_identity().expect("self-signed identity");
        let cert_hash: [u8; 32] = *identity.certificate_chain().as_slice()[0].hash().as_ref();

        let (endpoint, addr): (Endpoint<endpoint_side::Server>, SocketAddr) = runtime.block_on(async {
            let config: ServerConfig = ServerConfig::builder()
                .with_bind_address("127.0.0.1:0".parse().expect("valid address"))
                .with_identity(identity)
                .build();

            let endpoint: Endpoint<endpoint_side::Server> = Endpoint::server(config).expect("mute endpoint binds");
            let addr: SocketAddr = endpoint.local_addr().expect("mute endpoint has an address");
            (endpoint, addr)
        });

        let watchers: (Arc<AtomicBool>, Arc<AtomicBool>) = (stream_opened.clone(), hung_up.clone());
        runtime.spawn(async move {
            loop {
                let incoming: IncomingSession = endpoint.accept().await;
                let (stream_opened, hung_up): (Arc<AtomicBool>, Arc<AtomicBool>) = watchers.clone();

                tokio::spawn(async move {
                    let Ok(request) = incoming.await else { return };
                    let Ok(connection) = request.accept().await else { return };
                    let conn: Connection = connection;
                    let _streams = conn
                        .accept_bi()
                        .await
                        .inspect(|_| stream_opened.store(true, Ordering::Relaxed));

                    conn.closed().await;
                    hung_up.store(true, Ordering::Relaxed);
                });
            }
        });

        MuteServer {
            _runtime: runtime,
            addr,
            cert_hash,
            stream_opened,
            hung_up,
        }
    }

    #[test]
    fn client_gives_up_on_a_server_that_never_sends_a_welcome() {
        let handshake_timeout: Duration = Duration::from_millis(500);
        let server: MuteServer = mute_server();

        let mut client: WebTransportClient =
            WebTransportClient::with_handshake_timeout(server.addr, &server.joining(), handshake_timeout)
                .expect("client constructs");

        let deadline: Instant = Instant::now() + handshake_timeout * 10;
        while Instant::now() < deadline && !server.hung_up.load(Ordering::Relaxed) {
            client.update();
            assert!(
                !client.is_connected(),
                "a client must not report connected without a welcome frame"
            );
            sleep(Duration::from_millis(10));
        }

        assert!(
            server.hung_up.load(Ordering::Relaxed),
            "the client hung waiting for a welcome that never came, instead of giving up after the handshake timeout"
        );

        assert!(!client.is_connected());
        assert!(server.stream_opened.load(Ordering::Relaxed));
    }

    #[test]
    fn client_with_mismatched_protocol_id_is_rejected() {
        let server: WebTransportServer = server_on_free_port(60.0);
        let mut config: NetConfig = joining(&server);
        config.protocol_id = DEFAULT_PROTOCOL_ID ^ 0xFFFF;
        let mut client: WebTransportClient = client_to(server.local_addr(), &config);
        let mut server: WebTransportServer = server;

        let connected: bool = pump(
            &mut server,
            &mut client,
            REJECT_BUDGET,
            |_s: &mut WebTransportServer, c: &mut WebTransportClient| c.is_connected(),
        );
        assert!(!connected, "server admitted a client with a mismatched protocol id");
    }

    #[test]
    fn server_announces_connect_before_the_first_message() {
        let (mut server, mut client): (WebTransportServer, WebTransportClient) = loopback_pair();
        let mut events: Vec<&'static str> = Vec::new();
        let mut sent: bool = false;

        pump(
            &mut server,
            &mut client,
            SETTLE_BUDGET,
            |s: &mut WebTransportServer, c: &mut WebTransportClient| {
                if c.is_connected() && !sent {
                    c.send(SERVER_ID, NetworkChannel::ReliableOrdered, b"first");
                    sent = true;
                }

                while let Some(event) = s.poll() {
                    match event {
                        NetworkEvent::Connected(..) => events.push("connected"),
                        NetworkEvent::Message(..) => events.push("message"),
                        NetworkEvent::Disconnected(..) => events.push("disconnected"),
                    }
                }

                events.contains(&"message")
            },
        );

        assert_eq!(
            events.first(),
            Some(&"connected"),
            "the server must observe Connected before the client's first Message, got {events:?}"
        );
    }

    #[test]
    fn webtransport_round_trip_over_localhost() {
        let (mut server, mut client): (WebTransportServer, WebTransportClient) = loopback_pair();

        let mut client_to_server_ok: bool = false;
        let mut server_to_client_ok: bool = false;
        let mut sent_from_client: bool = false;

        pump(
            &mut server,
            &mut client,
            SETTLE_BUDGET,
            |server: &mut WebTransportServer, client: &mut WebTransportClient| {
                if client.is_connected() && !sent_from_client {
                    client.send(SERVER_ID, NetworkChannel::ReliableOrdered, b"ping");
                    sent_from_client = true;
                }

                while let Some(event) = server.poll() {
                    if let NetworkEvent::Message(_, NetworkChannel::ReliableOrdered, payload) = event
                        && payload == b"ping"
                    {
                        client_to_server_ok = true;
                    }
                }

                if client_to_server_ok && !server_to_client_ok {
                    server.broadcast(NetworkChannel::UnreliableSequenced, b"pong");
                }

                while let Some(event) = client.poll() {
                    if let NetworkEvent::Message(from, NetworkChannel::UnreliableSequenced, payload) = event
                        && from == SERVER_ID
                        && payload == b"pong"
                    {
                        server_to_client_ok = true;
                    }
                }

                client_to_server_ok && server_to_client_ok
            },
        );

        assert!(client_to_server_ok, "server never received the client's reliable message");
        assert!(server_to_client_ok, "client never received the server's unreliable reply");
    }

    #[test]
    fn oversized_unreliable_message_is_fragmented_and_reassembled() {
        let (mut server, mut client): (WebTransportServer, WebTransportClient) = loopback_pair();

        let payload: Vec<u8> = (0..32_768u32).map(|i: u32| (i % 251) as u8).collect();
        let mut delivered: bool = false;
        let mut sent: bool = false;

        pump(
            &mut server,
            &mut client,
            SETTLE_BUDGET,
            |server: &mut WebTransportServer, client| {
                if client.is_connected() && !sent {
                    sent = true;
                }

                if sent {
                    server.broadcast(NetworkChannel::UnreliableSequenced, &payload);
                }

                while let Some(event) = client.poll() {
                    if let NetworkEvent::Message(_, channel, received) = event {
                        assert_eq!(
                            channel,
                            NetworkChannel::UnreliableSequenced,
                            "a fragmented unreliable message must stay on its own channel"
                        );
                        if received == payload.as_slice() {
                            delivered = true;
                        }
                    }
                }

                delivered
            },
        );

        assert!(delivered, "client never reassembled the fragmented unreliable message");
    }
}
