# Getting Started

## Prerequisites

Before you can build and run the project, you'll need to have the Rust compiler and Cargo (Rust's package manager and build tool) installed on your system. If you don't have Rust installed, follow these steps:

1. Visit [https://www.rust-lang.org/](https://www.rust-lang.org/) and follow the installation instructions for your operating system.

2. Install Rust directly via the command line:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

3. After installation, verify that Rust is installed by running:

   ```bash
   rustc --version
   ```

> This should output the installed version of the Rust compiler, which must be at least the [minimum toolchain](./stability.md#minimum-toolchain).

> **Linux only:** with the `audio` feature enabled, the native audio backend links against ALSA, so install its development headers before building:
>
> ```sh
> # Debian/Ubuntu
> sudo apt-get install libasound2-dev
>
> # Fedora
> sudo dnf install alsa-lib-devel
> ```

## Your game's project

A game depends on the [`redixel`](./stability.md#public-api) crate alone. To run on every platform it is a library, which calls `redixel::entry_point!` once, with a binary that calls into it. For a package named `my_game`:

```rust
// src/lib.rs
redixel::entry_point!(MyGame);
```

```rust
// src/main.rs
fn main() {
    my_game::main();
}
```

Android and iOS load the library itself, so `Cargo.toml` has to ask for it:

```toml
[lib]
crate-type = ["cdylib", "staticlib", "rlib"]
```

## Running Native (Windows/Linux/macOS)

From your game's directory:

```sh
cargo run --release
```

To try the engine before writing a game, run one of its [examples](../README.md#examples) from the root of a clone of the repository:

```sh
cargo run --release --manifest-path examples/shooter/Cargo.toml
```

> **Note:** The `--release` flag compiles the engine with maximum optimizations, which is highly recommended to ensure stable framerates. For faster compilation times during development, you can omit this flag.

## Next Steps

The commands in these guides are run from your game's directory. Those that use the examples or the engine's tools are run from the root of a clone of the repository.

- [Running on Web (WASM)](./platforms/web.md)
- [Running on Android](./platforms/android.md)
- [Running on iOS](./platforms/ios.md)
- [Multiplayer](./multiplayer.md)
- [Configuration](../config/CONFIG.md)
