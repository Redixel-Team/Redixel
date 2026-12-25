use std::net::SocketAddr;

use redixel::prelude::{HeadlessRuntime, NetConfig, RedixelError, RuntimeConfig, launch_parameter};

use crate::{client::Client, server::Server};

const DEFAULT_PORT: u16 = 5000;

/// Desktop is the only platform with argv, so it is the only one that can pick
/// between hosting the authoritative server and joining one. `entry_point!`
/// routes the generated `main()` here with logging already installed.
pub fn run() -> Result<(), RedixelError> {
    let args: Vec<String> = std::env::args().collect();
    let mode: Option<&String> = args.get(1);

    match mode.map(String::as_str) {
        Some("server") => run_server(args.get(2)),
        Some("client") => run_client(&args[2..]),
        _ => {
            eprintln!("usage:");
            eprintln!("  shooter_mp server [BIND_ADDR]     (default 0.0.0.0:5000)");
            eprintln!("  shooter_mp client [SERVER_ADDR] --code=CODE   (default 127.0.0.1:5000)");
            eprintln!("      CODE is what the server logs on startup; for development,");
            eprintln!("      --insecure connects without verifying the server.");
            std::process::exit(2);
        }
    }
}

fn run_server(addr_arg: Option<&String>) -> Result<(), RedixelError> {
    let bind: SocketAddr = parse_addr(addr_arg, [0, 0, 0, 0]);
    let config: RuntimeConfig = RuntimeConfig::headless().with_net(NetConfig::server(bind));
    log::info!("Starting authoritative server on {bind} ...");
    HeadlessRuntime::new(Server::new(), config).run()
}

fn run_client(args: &[String]) -> Result<(), RedixelError> {
    let addr_arg: Option<&String> = args.iter().find(|arg: &&String| !arg.starts_with("--"));
    let connect: SocketAddr = parse_addr(addr_arg, [127, 0, 0, 1]);

    let mut net: NetConfig = NetConfig::client(connect);
    net.server_code = launch_parameter("code");
    net.insecure_skip_verify = args.iter().any(|arg: &String| arg == "--insecure");

    let config: RuntimeConfig = redixel::build_config().with_net(net);
    log::info!("Connecting to {connect} ...");
    redixel::run_desktop_with(Client::new(), config)
}

fn parse_addr(arg: Option<&String>, default_ip: [u8; 4]) -> SocketAddr {
    let default: SocketAddr = SocketAddr::from((default_ip, DEFAULT_PORT));

    let raw: &String = match arg {
        Some(s) => s,
        None => return default,
    };

    if let Ok(addr) = raw.parse::<SocketAddr>() {
        return addr;
    }

    if let Ok(addr) = format!("{raw}:{DEFAULT_PORT}").parse::<SocketAddr>() {
        return addr;
    }

    log::warn!("Could not parse address '{raw}', using {default}.");
    default
}
