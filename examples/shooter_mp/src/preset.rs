use std::net::SocketAddr;

use redixel::prelude::{NetConfig, RuntimeConfig};

use crate::{client::Client, proto::parse_cert_hash_hex};

/// Android, iOS, and wasm have no argv, so the server address is fixed here —
/// edit it to your PC's LAN IP (e.g. `192.168.0.1:5000`) before building any
/// of those three clients.
const SERVER_ADDR: &str = "127.0.0.1:5000";

/// SHA-256 hash (64 lowercase hex chars, no separators) of the server's
/// self-signed certificate, logged by the native server on startup —
/// paste it here to let these clients trust a self-signed/LAN server.
/// Leave empty when connecting to a CA-trusted `server_name` deployment.
const SERVER_CERT_HASH_HEX: &str = "SERVER_CERT_HASH_HEX";

pub fn client() -> Client {
    Client::new()
}

pub fn config() -> RuntimeConfig {
    let connect: SocketAddr = SERVER_ADDR.parse().expect("SERVER_ADDR must be a valid `ip:port`");

    redixel::build_config().with_net(pin_certificate(NetConfig::client(connect)))
}

fn pin_certificate(net_config: NetConfig) -> NetConfig {
    if SERVER_CERT_HASH_HEX.is_empty() {
        return net_config;
    }

    match parse_cert_hash_hex(SERVER_CERT_HASH_HEX) {
        Some(hash) => net_config.with_server_cert_hash(hash),
        None => {
            log::error!("SERVER_CERT_HASH_HEX is not 64 hex characters; a self-signed server will not be trusted.");
            net_config
        }
    }
}
