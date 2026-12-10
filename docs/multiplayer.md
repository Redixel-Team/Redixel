# Multiplayer

Redixel supports an **authoritative server** architecture via WebTransport (QUIC over UDP). The headless server owns all simulation; clients send input and render server snapshots. Works on LAN out of the box. For internet play, forward **UDP 5000** on the server's router.

```bash
# Server — binds to 0.0.0.0:5000 by default, or pass [bind_addr:port]
cargo run --release --manifest-path examples/shooter_mp/Cargo.toml -- server [bind_addr:port]

# Client — connects to 127.0.0.1:5000 by default, or pass [server_addr:port]
cargo run --release --manifest-path examples/shooter_mp/Cargo.toml -- client [server_addr:port]
```

> If clients on other machines can't connect, check that **UDP 5000** is open on the server's firewall.

**Cross-play:** every platform — Windows, Linux, macOS, Android, iOS, and the browser — shares the exact same `NetworkManager`/WebTransport wire protocol; only the transport binding differs (`wtransport` natively, `web-sys` in the browser). A headless server on Linux, a windowed client on Windows, and a client running in a browser tab can all join the same match interchangeably.

## Hosting from a game

A game does not have to pick its role at startup. `GameContext::set_network` swaps the transport at any time, so a player can host or join from the game's own menus:

```rust
let tickrate: f64 = 1.0 / ctx.fixed_delta();
match try_build(&NetConfig::server("0.0.0.0:5000".parse().unwrap()), tickrate) {
    Ok(network) => ctx.set_network(network),
    Err(e) => log::warn!("Cannot host: {e}"),
}
```

The hosting game is the server: it owns the simulation and plays its own character straight from it, with no connection to itself. Other players join with `NetConfig::client`. `ctx.set_network(Box::new(NoOpNetwork))` leaves the match, dropping every connection. A browser can join but never host: `try_build` reports that instead of falling back to `NoOpNetwork`.

### Inviting players from a browser

A browser can join a game hosting from its menus too, given the hash of that game's certificate. `ctx.network().certificate_hash()` has it while hosting; it changes every time hosting starts. Put it in a link to the page the game runs on, with the address to join, and read both back on the browser's side with `launch_parameter`:

```rust
let address: Option<String> = launch_parameter("join");
let hash: Option<String> = launch_parameter("cert");
```

The page has to be served over HTTPS, since browsers only allow WebTransport there.

## Playing from the browser

The browser client needs the WASM toolchain from [Running on Web](./platforms/web.md) installed first. Browsers cannot simply disable certificate validation the way native/mobile clients do, so connecting to a self-signed LAN server requires **pinning its certificate hash**:

1. **Start the server** and copy the hash it logs on startup:

   ```bash
   cargo run --release --manifest-path examples/shooter_mp/Cargo.toml -- server [bind_addr:port]
   # WebTransport server certificate hash (sha-256): <64 hex characters>
   ```

2. **Paste it** into `SERVER_CERT_HASH_HEX` in `examples/shooter_mp/src/preset.rs`, replacing the `"SERVER_CERT_HASH_HEX"` placeholder. If the server binds to anything other than `127.0.0.1:5000`, also update `SERVER_ADDR` in the same file — the browser client has no argv, so the address is fixed at build time.

3. **Run the client:**

   ```bash
   cargo run --release --manifest-path examples/shooter_mp/Cargo.toml --target wasm32-unknown-unknown
   ```

> Restart the server and the pinned hash goes stale — a fresh self-signed certificate is generated each run, so re-copy it and rebuild the client. Connecting to a CA-trusted `server_name` deployment needs no pinning: leave `SERVER_CERT_HASH_HEX` empty.
