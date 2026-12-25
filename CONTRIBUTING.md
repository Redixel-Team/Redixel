## Contributing to Redixel

To ensure your code passes our CI/CD pipeline, you must configure your local environment correctly.

### 1\. Rust Analyzer & Clippy

We strictly enforce **Clippy** lints in our Continuous Integration (CI) pipeline. If your code generates Clippy warnings, **the Pull Request will fail**.

To prevent this, you **must** configure your editor to use `clippy` as the default check command instead of `cargo check`.

**VS Code Configuration (`settings.json`):**

```json
{
  "[rust]": { "editor.defaultFormatter": "rust-lang.rust-analyzer" },
  "rust-analyzer.check.command": "clippy"
}
```

This ensures you see the same errors locally that the CI will report remotely.

### 2\. Formatting (nightly `rustfmt`)

Our `rustfmt.toml` uses options that only the **nightly** `rustfmt` understands (import grouping and merging, struct field alignment), so formatting runs on nightly while the code itself builds on stable. The CI's format check runs `cargo +nightly fmt -- --check`.

Install it once:

```sh
rustup toolchain install nightly --profile minimal --component rustfmt
```

Then format with:

```sh
cargo +nightly fmt
```

Each example, and `fuzz`, is its own Cargo workspace, so format them too: `cargo +nightly fmt --manifest-path examples/<name>/Cargo.toml`.

To format on save in VS Code, point rust-analyzer at the nightly formatter:

```json
{
  "rust-analyzer.rustfmt.extraArgs": ["+nightly"]
}
```

## Code Style & Conventions

We enforce a strict coding style that differs slightly from standard Rust defaults, particularly regarding imports and type definitions.

### 1\. Import Ordering & Grouping

`cargo +nightly fmt` arranges imports for you: one `use` per crate (merged with `{ ... }`), sorted alphabetically, in three blocks separated by a blank line.

1.  **Standard Library** (`std::...`, `core::...`)
2.  **Other Crates** (external and the workspace's own `redixel_*` crates alike)
3.  **This Crate** (`crate::...`, `super::...`, `self::...`)

**Example:**

```rust
mod engine;

use std::{error::Error, sync::Arc};

use redixel_core::RedixelError;
use redixel_renderer::Renderer;
use wgpu::{Adapter, Device};
use winit::{event::WindowEvent, window::Window};

use crate::engine::Engine;
```

### 2\. Type Definitions & Return Types

Avoid fully qualified paths inside function signatures or variable declarations. Always import the type first. This keeps signatures clean and readable.

**Incorrect:**

```rust
// Hard to read, especially with long paths
fn get_adapter() -> wgpu::util::backend::Adapter { ... }
```

**Correct:**

```rust
use wgpu::Instance;

fn create_instance() -> Instance { ... }
```

### 3\. Explicit Typing

While Rust has type inference, we encourage explicit type annotations for variable declarations when initializing complex structs or engine subsystems. This makes the code self-documenting.

**Example:**

```rust
// Clear intent
let instance: Instance = Instance::new(...);
let surface: Surface = instance.create_surface(...);
```

### 4\. Documentation & Comments

- **Self-Documenting Code:** Prioritize clear naming for variables and functions over comments.
- **Context over Triviality:** Do not comment on trivial logic. Use comments to explain **WHY** a specific approach was taken, especially for complex math, unsafe blocks, or platform-specific hacks.

**Incorrect:**

```rust
// Creates a new instance
let instance = Instance::new();
```

**Correct:**

```rust
// Winit's Windows backend explicitly checks thread identity.
// We use `window_handle_any_thread` to bypass this guard safely.
let surface = unsafe { ... };
```

## Development Workflow

### 1\. Protected Branches

You are **strictly forbidden** from pushing directly to the following branches:

- `main`
- `develop`
- `dev-*` (any branch starting with `dev-`)

All changes must go through a Pull Request (PR).

### 2\. Testing

- **Requirement:** Every new feature or bug fix must include relevant tests.
- **Execution:** Ensure all unit tests pass locally by running `cargo test` before opening a PR.
- **Integration:** If your feature affects the rendering pipeline, ensure it does not break existing examples.
- **Sanitizers:** CI also runs the tests under AddressSanitizer, `fps-bench` under it with the Vulkan validation layers on, and `redixel-math`, `redixel-core` and the pure parts of `redixel-net` under Miri. Any memory or validation error fails it. To run the same on Linux, with the `vulkan-validationlayers` package and the nightly named in `.github/workflows/sanitizers.yml` (add the `miri` and `rust-src` components):

  ```sh
  export RUSTUP_TOOLCHAIN=nightly-YYYY-MM-DD
  cargo miri test -p redixel-math -p redixel-core
  cargo miri test -p redixel-net --lib -- --skip webtransport

  export RUSTFLAGS=-Zsanitizer=address RUSTDOCFLAGS=-Zsanitizer=address ASAN_OPTIONS=detect_leaks=0:allow_addr2line=1
  cargo test --workspace --target x86_64-unknown-linux-gnu
  cargo build -p fps-bench --target x86_64-unknown-linux-gnu
  FPS_BENCH_QUADS=500 .github/scripts/vulkan-validated.sh target/x86_64-unknown-linux-gnu/debug/fps-bench /dev/null
  ```

- **Fuzzing:** the targets in `fuzz/` feed random input to the network parsers. CI runs them for a short time on every PR that touches `redixel-net`, and for longer every week. To run one on Linux, with the nightly named in `.github/workflows/fuzz.yml`:

  ```sh
  cargo install cargo-fuzz --version 0.13.2 --locked
  cargo +nightly-YYYY-MM-DD fuzz list
  cargo +nightly-YYYY-MM-DD fuzz run frames -- -max_total_time=300 -max_len=65536 -timeout=10 -rss_limit_mb=1024 -malloc_limit_mb=8
  ```

  A failing input is saved in `fuzz/artifacts/`; in CI, it is an artifact of the run. Pass its path to `fuzz run frames` to repeat the failure. Fix the cause and add the case to the tests of `redixel-net`.

### 3\. Changelog

- **Requirement:** You must update the `CHANGELOG.md` file for every substantive change.
- Add a line describing your change under the section corresponding to the **current relevant version**.
- **Write for the people upgrading**, not the people reviewing:
  - One bullet per change, led by its area (`**Renderer:**`, `**Core:**`, ...) and the item's name. Aim for one sentence, about 25 words; add a second only for something a user must know, such as a cost or a caveat.
  - Say what changed and what it means for a game, not how it works inside. Internal design, data structures and the reasoning behind them belong in doc comments, `docs/architecture.md` or the PR.
  - A breaking change goes under **Changed**, or **Removed**, and ends with who it breaks (`Breaking for out-of-tree implementors.`). [API Stability](./docs/stability.md) says which changes are breaking and which versions may have them.
  - A fix states the symptom users saw and what happens now, not the investigation.
  - Group related items as sub-bullets instead of one long sentence.
- **CI check:** a PR that changes `crates/` or `tools/` without changing `CHANGELOG.md` fails. If the change means nothing to users, such as a refactor or a test, add the `skip-changelog` label to the PR.

### 4\. Examples

`examples/` is for demos, not for games. A new example must:

- Be small and show specific features of the engine.
- Have its code and assets under the engine's Apache License 2.0. The one exception is a third-party font whose license allows redistribution, bundled with its license file next to it.

A full game lives in its own repository, even when it uses the engine.

The documentation explains the engine for the reader's own game. An example may illustrate it, but no rule, requirement or default is explained only through one.

### 5\. Version & Releases

- **Source:** `version` under `[workspace.package]` in the root `Cargo.toml` is the engine's only version number. Do not write it anywhere else.
- **Starting a version:** a branch `dev-X.Y.Z` needs that version set to `X.Y.Z` and a `## [X.Y.Z]` section in `CHANGELOG.md`. CI requires both in every PR into the branch, and in the PR that takes it to `develop` or `main`.
- **Lockfiles:** after changing the version, run `cargo metadata --format-version 1 > /dev/null` in the root, in each `examples/<name>` and in `fuzz`, and commit the updated `Cargo.lock` files.
- **Tagging:** a tag `vX.Y.Z` must match the version in `Cargo.toml`, and its `CHANGELOG.md` section must have at least one entry. CI fails on the tag otherwise.

To run the same checks locally:

```sh
.github/scripts/check-version.sh pr origin/dev-X.Y.Z dev-X.Y.Z my-branch
.github/scripts/check-version.sh tag vX.Y.Z
```

### 6\. Pull Request (PR) Process

1.  Push your feature branch to the repository.
2.  Open a Pull Request targeting the relevant version branch (e.g., `dev-0.6.0`).
3.  **CI Pipeline:** Wait for the Continuous Integration pipeline to pass. It runs against the workspace and every example, on Desktop (Linux, Windows, macOS), Web, Android and iOS:
    - Formatting (`cargo +nightly fmt -- --check`)
    - Linter (`cargo clippy -- -D warnings` - no warnings allowed)
    - Tests (`cargo test`, with and without the `net` feature)
    - Build (`cargo build`, plus `cargo apk build` for Android)
    - Documentation (`RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p 'redixel*' --all-features` - no broken links)
    - Version and changelog (`.github/scripts/check-version.sh`)
    - AddressSanitizer, Vulkan validation layers and Miri (Linux only)
    - Fuzzing, when the PR touches `redixel-net` (Linux only)
4.  **Code Review:** Request a review from a team member. You cannot merge your own code.
5.  Once approved and the pipeline is green, the PR can be merged. The pipeline, except the version and changelog check, runs again on the target branch after the merge.

## License

By contributing to Redixel, you agree that your contributions will be licensed under the **Apache License 2.0**, as defined in the `LICENSE` file.
