use std::{io, net::SocketAddr, path::PathBuf, time::Duration};

use redixel_core::{
    NetworkManager, NoOpNetwork,
    net::{certificate_code, parse_certificate_code},
};

/// Default netcode protocol id. Override per game to reject clients built
/// against a mismatched version early.
pub const DEFAULT_PROTOCOL_ID: u64 = 0x5245_4449_5845_4C00;

/// How long a handshake may take before either side gives up on it.
///
/// A server reclaims the `max_clients` slot a pending handshake occupies, so a
/// peer cannot open the cap's worth of connections, never send its hello frame,
/// and lock every slot indefinitely.
///
/// A client bounds the **whole** handshake — opening the session, opening the
/// stream, and waiting for the welcome frame — not just its last step, so an
/// unresponsive server cannot hang it at any one of them.
///
/// Shared by every backend so the two ends cannot disagree on the budget.
pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// What role this peer plays on the network.
#[derive(Debug, Clone)]
pub enum NetMode {
    Server { bind: SocketAddr },
    Client { connect: SocketAddr },
    Offline,
}

/// TLS certificate source for the server. `SelfSigned` (default) works for
/// LAN/self-host: clients are given its hash or its code to recognize it by. It
/// lasts as long as the server runs, but clients given the hash refuse it once it
/// is 13 days old. Use `Pem` with a real domain certificate for public/online
/// hosting.
#[derive(Debug, Clone, Default)]
pub enum CertSource {
    #[default]
    SelfSigned,
    Pem {
        cert: PathBuf,
        key:  PathBuf,
    },
}

/// What a server lets a single peer cost it, so that one that stops reading or
/// floods it hurts nobody else. Clients ignore these.
#[derive(Debug, Clone, Copy)]
pub struct PeerLimits {
    /// Most bytes of outgoing messages held in memory for one peer, QUIC's own
    /// send buffers included (a quarter of it). Unreliable messages that do not fit
    /// are dropped. A **reliable** one that does not fit disconnects the peer: it
    /// stopped reading, or cannot keep up, and a reliable stream cannot skip a
    /// message.
    ///
    /// Keep three quarters of it above the largest reliable burst the game sends,
    /// such as the state of the world to a player who just joined. Clamped to a
    /// minimum of 64 KiB. 8 MiB by default.
    pub send_queue_bytes:    usize,
    /// Most messages from one peer handed to the game in one tick; the rest wait,
    /// in order, for the next ones. Clamped to a minimum of 1. 256 by default.
    pub messages_per_tick:   usize,
    /// Most bytes of incoming messages held in memory for one peer: those waiting
    /// for the game (half of it), those still arriving, and QUIC's own receive
    /// buffers. With no room left, unreliable messages are dropped and reliable ones
    /// wait on the peer's side of the connection, in order, until the game catches
    /// up. Clamped to a minimum of 256 KiB. 2 MiB by default.
    pub receive_queue_bytes: usize,
    /// Largest message the server takes from a peer. A **reliable** one over it
    /// disconnects the peer, since it was announced and cannot be skipped; an
    /// unreliable one is dropped. What the server itself sends is not affected.
    ///
    /// Clamped between 1 KiB and an eighth of `receive_queue_bytes`, and never over
    /// 4 MiB, or 1 MiB for unreliable messages. 256 KiB by default.
    pub max_message_bytes:   usize,
    /// Most messages per second taken from one peer, with up to one second's worth
    /// at once. Past it, unreliable messages are dropped and reliable ones are read
    /// more slowly, which makes the peer wait to send more; nobody is disconnected
    /// for it. Each channel is counted on its own, so that a large reliable transfer
    /// does not cost a player its unreliable inputs. Clamped to a minimum of 1.
    /// 2000 by default.
    pub messages_per_second: usize,
    /// Most bytes per second taken from one peer, limited in the same way as
    /// `messages_per_second`. Clamped to a minimum of 16 KiB. 1 MiB by default.
    pub bytes_per_second:    usize,
}

impl Default for PeerLimits {
    fn default() -> Self {
        Self {
            send_queue_bytes:    8 * 1024 * 1024,
            messages_per_tick:   256,
            receive_queue_bytes: 2 * 1024 * 1024,
            max_message_bytes:   256 * 1024,
            messages_per_second: 2000,
            bytes_per_second:    1024 * 1024,
        }
    }
}

/// Declarative networking configuration consumed by [`build`].
///
/// - `max_clients` (server only): peers admitted simultaneously. Further
///   sessions are turned away during the handshake, before the game ever sees
///   them. Clamped to a minimum of 1.
/// - `peer_limits` (server only): the memory and tick time each of those peers
///   may take up, and how fast it may send. See [`PeerLimits`].
/// - `protocol_id`: rejects a peer whose id differs, closing the connection
///   during the handshake. Both sides must agree — bump it per game (and per
///   wire-format change) so mismatched builds fail loudly instead of exchanging
///   garbage.
///
/// The rest is how a client knows the server is the one it means to join. A
/// native client given none of it refuses to connect.
/// - `server_name`: the server's domain, connected to instead of the IP, whose
///   certificate a trusted authority must have signed (online).
/// - `server_cert_hash`: SHA-256 digest of the server's self-signed certificate,
///   from [`NetworkManager::certificate_hash`]. No other certificate is accepted.
/// - `server_code`: that hash as a short code a player can type, from
///   [`NetworkManager::certificate_code`]. Native only: a browser does not show
///   the certificate, so it is given the hash, and refuses a code on its own.
/// - `insecure_skip_verify`: accepts **any** server, so anyone on the network can
///   pose as it. For development only. Browsers ignore it and always verify.
///
/// When several are set, `server_cert_hash` replaces the authority's signature
/// `server_name` asks for, `server_code` must match on top of either, and
/// `insecure_skip_verify` counts only with none of the others. A check that
/// fails is never retried with a weaker one.
#[derive(Debug, Clone)]
pub struct NetConfig {
    pub mode:                 NetMode,
    pub max_clients:          usize,
    pub peer_limits:          PeerLimits,
    pub protocol_id:          u64,
    pub cert:                 CertSource,
    pub server_name:          Option<String>,
    pub server_cert_hash:     Option<[u8; 32]>,
    pub server_code:          Option<String>,
    pub insecure_skip_verify: bool,
}

impl NetConfig {
    /// A server bound to `bind` with sensible defaults.
    pub fn server(bind: SocketAddr) -> Self {
        Self {
            mode:                 NetMode::Server { bind },
            max_clients:          64,
            peer_limits:          PeerLimits::default(),
            protocol_id:          DEFAULT_PROTOCOL_ID,
            cert:                 CertSource::default(),
            server_name:          None,
            server_cert_hash:     None,
            server_code:          None,
            insecure_skip_verify: false,
        }
    }

    /// A client connecting to `connect` with sensible defaults. It still has to be
    /// told how to verify the server (see [`NetConfig`]).
    pub fn client(connect: SocketAddr) -> Self {
        Self {
            mode:                 NetMode::Client { connect },
            max_clients:          1,
            peer_limits:          PeerLimits::default(),
            protocol_id:          DEFAULT_PROTOCOL_ID,
            cert:                 CertSource::default(),
            server_name:          None,
            server_cert_hash:     None,
            server_code:          None,
            insecure_skip_verify: false,
        }
    }

    /// Accepts only the server whose certificate has this SHA-256 hash.
    pub fn with_server_cert_hash(mut self, hash: [u8; 32]) -> Self {
        self.server_cert_hash = Some(hash);
        self
    }

    /// Accepts only the server whose certificate has this code, as the player
    /// typed it. Native clients only.
    pub fn with_server_code(mut self, code: impl Into<String>) -> Self {
        self.server_code = Some(code.into());
        self
    }

    /// Connects to whatever answers, with nothing to tell the server from
    /// somebody posing as it. For development only.
    pub fn with_insecure_skip_verify(mut self) -> Self {
        self.insecure_skip_verify = true;
        self
    }

    /// `server_code` in the form [`certificate_code`] gives, or an error if it is
    /// malformed or of another certificate than `server_cert_hash`.
    pub(crate) fn parsed_server_code(&self) -> io::Result<Option<String>> {
        let Some(text): Option<&String> = self.server_code.as_ref() else {
            return Ok(None);
        };

        let code: String = parse_certificate_code(text).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{text:?} is not a server code, which is 10 letters and digits"),
            )
        })?;

        if self
            .server_cert_hash
            .is_some_and(|hash: [u8; 32]| certificate_code(&hash) != code)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the server code and the certificate hash are of different certificates",
            ));
        }

        Ok(Some(code))
    }
}

/// Builds the [`NetworkManager`] for `config` on the current platform.
///
/// `tickrate` is the local authoritative rate: a server embeds it in its
/// welcome frame for clients to adopt; a client ignores its own value entirely
/// and adopts whatever the server announces instead (see
/// [`redixel_core::NetworkManager::server_tickrate`]).
///
/// Never fails fatally: a transport that cannot start (e.g. a server whose
/// socket fails to bind) logs an error and degrades to a [`NoOpNetwork`] so the
/// game keeps running. Use [`try_build`] to handle that failure instead.
pub fn build(config: &NetConfig, tickrate: f64) -> Box<dyn NetworkManager> {
    try_build(config, tickrate).unwrap_or_else(|e: io::Error| {
        log::error!("Failed to start the network: {e}. Falling back to no-op network.");
        Box::new(NoOpNetwork)
    })
}

/// [`build`], but reporting a transport that cannot start, such as a server
/// whose port is taken or one asked of a browser, so that a game starting the
/// network from its own menus can tell the player why it did not.
pub fn try_build(config: &NetConfig, tickrate: f64) -> io::Result<Box<dyn NetworkManager>> {
    if matches!(config.mode, NetMode::Offline) {
        return Ok(Box::new(NoOpNetwork));
    }

    #[cfg(not(target_arch = "wasm32"))]
    {
        crate::webtransport::try_build(config, tickrate)
    }

    #[cfg(target_arch = "wasm32")]
    {
        crate::wasm::try_build(config, tickrate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_server_cert_hash_round_trips() {
        let hash: [u8; 32] = [7; 32];
        let config: NetConfig = NetConfig::client("127.0.0.1:0".parse().unwrap()).with_server_cert_hash(hash);
        assert_eq!(config.server_cert_hash, Some(hash));
    }

    #[test]
    fn a_server_code_is_checked_before_connecting() {
        let hash: [u8; 32] = [7; 32];
        let code: String = certificate_code(&hash);
        let client: NetConfig = NetConfig::client("127.0.0.1:0".parse().unwrap());
        assert_eq!(client.parsed_server_code().unwrap(), None);

        let typed: NetConfig = client.clone().with_server_code(code.to_lowercase());
        assert_eq!(typed.parsed_server_code().unwrap(), Some(code.clone()));
        assert_eq!(
            typed.with_server_cert_hash(hash).parsed_server_code().unwrap(),
            Some(code.clone())
        );

        let short: NetConfig = client.clone().with_server_code(&code[..9]);
        assert_eq!(short.parsed_server_code().unwrap_err().kind(), io::ErrorKind::InvalidInput);

        let contradictory: NetConfig = client.with_server_code(code).with_server_cert_hash([8; 32]);
        assert_eq!(
            contradictory.parsed_server_code().unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
    }
}
