# Multiplayer

Redixel supports an **authoritative server** architecture via WebTransport (QUIC over UDP). The headless server owns all simulation; clients send input and render server snapshots. Works on LAN out of the box. The game chooses the port, in the address it gives `NetConfig`; for internet play, forward that **UDP** port on the server's router.

With the `net` feature, a game starts as a server or a client through its `RuntimeConfig`:

```rust
// Server, listening on every interface
let config: RuntimeConfig = redixel::build_config().with_net(NetConfig::server("0.0.0.0:5000".parse().unwrap()));

// Client, with the server's address and the 10-character code it logs on startup
let config: RuntimeConfig = redixel::build_config().with_net(NetConfig::client(address).with_server_code(code));
```

The `shooter_mp` example takes both from the command line, on port 5000 unless told otherwise:

```bash
# Server, or pass [bind_addr:port]
cargo run --release --manifest-path examples/shooter_mp/Cargo.toml -- server [bind_addr:port]

# Client, or pass [server_addr:port]
cargo run --release --manifest-path examples/shooter_mp/Cargo.toml -- client [server_addr:port] --code=CODE
```

> If clients on other machines can't connect, check that the server's UDP port is open on its firewall.

**Cross-play:** every platform — Windows, Linux, macOS, Android, iOS, and the browser — shares the exact same `NetworkManager`/WebTransport wire protocol; only the transport binding differs (`wtransport` natively, `web-sys` in the browser). A headless server on Linux, a windowed client on Windows, and a client running in a browser tab can all join the same match interchangeably.

## Verifying the server

An address says nothing about who answers at it, so a client has to be told how to recognize its server. A native client given none of these refuses to connect, and `try_build` returns an `InvalidInput` error:

| `NetConfig` | Accepts | For |
| --- | --- | --- |
| `server_name` | A certificate for that domain signed by a trusted authority | Online servers, with `CertSource::Pem` |
| `with_server_cert_hash` | The one certificate with that SHA-256 | Invite links, and browsers joining a self-signed server |
| `with_server_code` | The one certificate with that 10-character code | Players typing it. Native only |
| `with_insecure_skip_verify` | **Any server** | Development only |

- **The code** is the first 50 bits of the certificate's hash. A server has both, in `ctx.network().certificate_code()` and `certificate_hash()`, and logs them on startup. Case, spaces and hyphens do not matter when typing it; anything that is not 10 valid characters is an `InvalidInput` error before connecting.
- **With several set**, the hash replaces the authority's signature, the code has to match on top of either, and the insecure option counts only on its own. A failed check never falls back to a weaker one.
- **`with_insecure_skip_verify`** lets anyone on the network pose as the server, reading and changing everything the player sends and receives. Never ship a game with it. Browsers ignore it and always verify.
- **Browsers** do not show a page the server's certificate, so they need the whole hash: a code without it is an `Unsupported` error.
- **Self-signed certificates** are made each time a server starts, so the hash and the code change with it. Browsers and native clients refuse a pinned hash once the certificate is 13 days old: restart a server left open for longer. The code has no such limit.

While `ctx.network().is_connected()` is `false`, `connect_error()` tells a client still trying (`None`) from one that gave up, and why:

```rust
match ctx.network().connect_error() {
    Some(ConnectError::ServerNotVerified) => self.show("That is not the server this code belongs to."),
    Some(_) => self.show("The server did not answer."),
    None => {}
}
```

In a browser it is always `ConnectError::Failed`, since browsers do not say why a connection failed.

## Hosting from a game

A game does not have to pick its role at startup. `GameContext::set_network` swaps the transport at any time, so a player can host or join from the game's own menus:

```rust
let tickrate: f64 = 1.0 / ctx.fixed_delta();
match try_build(&NetConfig::server("0.0.0.0:5000".parse().unwrap()), tickrate) {
    Ok(network) => ctx.set_network(network),
    Err(e) => log::warn!("Cannot host: {e}"),
}
```

The hosting game is the server: it owns the simulation and plays its own character straight from it, with no connection to itself. Other players join with `NetConfig::client(address).with_server_code(code)`, given the address and the code the host sees in `ctx.network().certificate_code()`. `ctx.set_network(Box::new(NoOpNetwork))` leaves the match, dropping every connection. A browser can join but never host: `try_build` reports that instead of falling back to `NoOpNetwork`.

### Limits per player

A server bounds what each connected peer can cost it, so that one that stops reading or floods it does not slow down or crash the match for the others. The limits are in `NetConfig::peer_limits`, and only servers use them:

```rust
let mut config: NetConfig = NetConfig::server("0.0.0.0:5000".parse().unwrap());
config.peer_limits.messages_per_tick = 64;
```

| Limit                 | Default | What it bounds                                                                                               | When it is reached                                                                                           |
| --------------------- | ------- | ------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------ |
| `send_queue_bytes`    | 8 MiB   | Memory held by the messages waiting to reach one peer, QUIC's send buffers included.                         | Unreliable messages are dropped. A reliable one disconnects the peer, and the game gets its `Disconnected`.  |
| `messages_per_tick`   | 256     | Messages from one peer the game receives in one tick.                                                        | The rest arrive in the next ticks, in order. Other peers still get their own full share of every tick.       |
| `receive_queue_bytes` | 2 MiB   | Memory held by the messages arriving from one peer or waiting for the game, QUIC's receive buffers included. | Unreliable messages are dropped. Reliable ones wait on the peer's side, in order, until the game catches up. |
| `max_message_bytes`   | 256 KiB | The largest message the server takes from a peer. It can still send larger ones.                             | An unreliable message is dropped. A reliable one disconnects the peer, and the server logs its size.         |
| `messages_per_second` | 2000    | Messages taken from one peer per second, with up to one second's worth at once.                              | Unreliable messages are dropped. Reliable ones are read more slowly, so the peer waits to send more.         |
| `bytes_per_second`    | 1 MiB   | Bytes taken from one peer per second, in the same way.                                                       | The same as `messages_per_second`.                                                                           |

- A quarter of `send_queue_bytes` is QUIC's own buffers. Keep the other three quarters above the largest burst of reliable messages the game sends at once, such as the state of the world to a player who just joined, or that player is disconnected. The minimum is 64 KiB.
- Half of `receive_queue_bytes` is the queue itself; the rest is QUIC's buffers and the messages still arriving. The minimum is 256 KiB. `max_message_bytes` can be at most an eighth of it, so raise both for larger messages, up to 4 MiB for a reliable one and 1 MiB for an unreliable one. A message takes up memory as it arrives, not when it is announced.
- The two rates count each channel on its own, so a large reliable upload does not cost a player its unreliable inputs. Nobody is disconnected for going over them. For scale, a client that sends one input of a few dozen bytes per tick sends 60 messages a second at the default tickrate.
- For the whole server, count on up to `send_queue_bytes` plus `receive_queue_bytes` for each of the `max_clients` peers, plus `send_queue_bytes` once more for the messages the game has just sent. QUIC counts its buffers by their contents, so a hostile peer sending nearly empty packets can take up somewhat more.
- When a peer leaves with more than one tick's worth of messages still waiting, the game receives one last share and then `Disconnected`; the rest is discarded.

### Inviting players from a browser

A browser can join a game hosting from its menus too, given the hash of that game's certificate. `ctx.network().certificate_hash()` has it while hosting; it changes every time hosting starts. Put it in a link to the page the game runs on, with the address to join, and read both back on the browser's side with `launch_parameter`:

```rust
let address: Option<String> = launch_parameter("join");
let hash: Option<String> = launch_parameter("cert");
```

The page has to be served over HTTPS, since browsers only allow WebTransport there.

## Playing from the browser

The browser client needs the WASM toolchain and project configuration from [Running on Web](./platforms/web.md) first. Connecting to a self-signed LAN server requires **pinning its certificate hash**:

1. **Start the server** and copy the hash it logs on startup:

   ```text
   WebTransport server certificate hash (sha-256): <64 hex characters>
   ```

2. **Give it to the client**, as the 32 bytes the hex spells:

   ```rust
   let net: NetConfig = NetConfig::client(address).with_server_cert_hash(hash);
   ```

3. **Run the client:**

   ```bash
   cargo run --release --target wasm32-unknown-unknown
   ```

A browser has no command line, so a build either fixes the address and the hash in its code or reads them from the page's link with `launch_parameter`, as in [Inviting players from a browser](#inviting-players-from-a-browser). The `shooter_mp` example fixes them: paste the hash into `SERVER_CERT_HASH_HEX` in its `src/preset.rs`, change `SERVER_ADDR` there if the server is not on `127.0.0.1:5000`, and run it with `--manifest-path examples/shooter_mp/Cargo.toml`. Its Android and iOS clients take both from the same file.

> Restart the server and the pinned hash goes stale — a fresh self-signed certificate is generated each run, so the client needs the new one. Connecting to a CA-trusted `server_name` deployment needs no pinning.
