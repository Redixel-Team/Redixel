# API Stability

What a game can rely on when it upgrades Redixel. A change is **breaking** when it makes a game that uses only the [public API](#public-api) stop compiling, starting or connecting, or makes it lose settings, as detailed in [Is this change breaking?](#is-this-change-breaking).

## Public API

A game should depend on the `redixel` crate alone. The public API is:

- Everything in `redixel::prelude`, with its public methods and fields, and the methods of `ctx.input()` and `ctx.input_mut()`.
- `redixel::entry_point!`, its parameters and what it generates: `desktop_main`, `android_main`, `ios_main` and `main`, and in the browser the module's `shutdown` and `restart` and the `redixel-fatal` event.
- `redixel::build_config` and the `run_*` functions.
- The features `net`, `audio` and `profiling` of the `redixel` crate.
- The keys of `config.json`, listed in [Configuration](../config/CONFIG.md).
- The `[package.metadata.game]` table that `tools/builder` reads from a game's `Cargo.toml`, and the fields of the `games_manifest.json` it writes.
- The protocol the engine speaks between client and server.

Everything else is internal and may change in any version:

- The other crates (`redixel-core`, `redixel-math`, `redixel-platform`, `redixel-renderer`, `redixel-runtime`, `redixel-net`, `redixel-audio`, `redixel-profile`), when used directly. Only what the `redixel` crate re-exports from them is public.
- Types that can be reached through the public API but that `redixel` does not re-export, such as the `WindowConfig`, `RendererConfig` and `AudioConfig` inside `RuntimeConfig`. [#114] will settle which of them the facade exports and hide the rest.
- Anything marked `#[doc(hidden)]`, such as `redixel::__private`.
- Shaders, log messages, the profiler's variables and report, the other tools and the examples.

**Experimental:** the 3D API (`Camera3d`, `Projection`, `Ray`, `set_camera_3d` and the `draw_triangle_3d*` methods) may change in any version; see Phase 4 of the [Roadmap](../ROADMAP.md).

The changelog also says `Breaking for direct redixel-renderer consumers` and the like when an internal crate changes. That is a courtesy, not a promise.

## What each version may break

| Release                   | Before 1.0 (`0.MINOR.PATCH`) | From 1.0 on (`MAJOR.MINOR.PATCH`) |
| :------------------------ | :--------------------------- | :-------------------------------- |
| **Patch** (0.8.0 → 0.8.1) | Nothing: fixes only          | Nothing: fixes only               |
| **Minor** (0.8.0 → 0.9.0) | Anything                     | Nothing: additions, deprecations  |
| **Major** (1.0.0 → 2.0.0) | —                            | Anything                          |

One exception, in any version: a security problem that has no compatible fix.

Every breaking change is in the [changelog](../CHANGELOG.md), under **Changed** or **Removed**, with the word "Breaking" and who it breaks.

## Is this change breaking?

| Change to the public API                                                                                          | Breaking?                                          |
| :---------------------------------------------------------------------------------------------------------------- | :------------------------------------------------- |
| Removing or renaming an item, or changing its signature                                                           | Yes                                                |
| Adding a function, type, method or feature                                                                        | No                                                 |
| Adding a **required** method to a trait, `GameContext` and `NetworkManager` included                              | Yes, for code that implements it                   |
| Adding a method with a default body to a trait                                                                    | No                                                 |
| Adding a public field to a struct whose fields are all public, such as `RuntimeConfig`, `NetConfig` or `Camera2d` | Yes, for code that builds it with a struct literal |
| Adding a variant to an enum                                                                                       | Yes, unless it is `#[non_exhaustive]`              |
| Upgrading a dependency whose types are in the API, such as `winit`, where `KeyCode` and `MouseButton` come from   | Yes, if those types change                         |
| Refusing or ignoring something that used to work                                                                  | Yes                                                |
| Making the engine do what its documentation already said                                                          | No, it is a fix                                    |
| Changing a default that the game can set back                                                                     | No, but never in a patch                           |
| Changing performance, or how a frame looks in detail                                                              | No                                                 |
| `config.json`: removing or renaming a key, or changing what its values mean                                       | Yes: the old key would be silently ignored         |
| `config.json`: adding a key                                                                                       | No: a missing key uses its default                 |
| `[package.metadata.game]`: a new required key, or removing or renaming one                                        | Yes                                                |
| `[package.metadata.game]`: a new optional key                                                                     | No                                                 |
| `games_manifest.json`: removing or renaming a field                                                               | Yes, for pages that read it                        |
| Client and server of the two versions no longer understand each other                                             | Yes                                                |
| Raising the minimum toolchain, or the oldest system a platform runs on                                            | No, but never in a patch                           |
| Dropping a [supported platform](#supported-platforms)                                                             | Yes                                                |

A change that is "never in a patch" is listed under **Changed** in the changelog.

**Client and server:** build both from the same version of the engine. Two versions that may not break each other, such as 0.8.0 and 0.8.1, or 1.0.0 and 1.1.0, also work together. What a game puts in its own messages is up to the game: change `NetConfig::protocol_id` whenever they change, so that mismatched builds are refused instead of misreading each other.

## Deprecation

- **Before 1.0**, an item may be removed or renamed without being deprecated first. The changelog entry says what to use instead.
- **From 1.0 on**, an item is first marked `#[deprecated]` in a minor release, with the version and what to use instead, and keeps working until the next major one. A `config.json` key does too, and logs a warning when used.

## Supported platforms

CI checks these on every pull request into `main`, `develop` and `dev-*`, and again after the merge:

| Platform | Target built in CI                               | Lint | Build                       | Tests | Draws frames              |
| :------- | :----------------------------------------------- | :--- | :-------------------------- | :---- | :------------------------ |
| Linux    | The runner's own (`x86_64-unknown-linux-gnu`)    | Yes  | Yes                         | Yes   | Yes, on a software Vulkan |
| Windows  | The runner's own (`x86_64-pc-windows-msvc`)      | Yes  | Yes                         | Yes   | No                        |
| macOS    | The runner's own (`aarch64-apple-darwin`)        | Yes  | Yes                         | Yes   | No                        |
| Web      | `wasm32-unknown-unknown`                         | Yes  | Yes                         | No    | No                        |
| Android  | `aarch64-linux-android`                          | Yes  | APKs of the examples        | No    | No                        |
| iOS      | `aarch64-apple-ios` (devices, not the simulator) | Yes  | Static libs of the examples | No    | No                        |

- **Tests** cover the workspace and the examples, and the `net` and `audio` features, on the three desktop systems. The `profiling` feature is linted on all three but tested only on Linux.
- **Web, Android and iOS** are compiled but never run by CI. They build `net` and `audio` only through the examples that use them.
- **Drawing** is checked by `tools/fps-bench`, on Linux only. No test opens a window or uses a GPU, so Metal, DX12, GLES, WebGPU and WebGL2 are not exercised.
- **Linux only:** the tests also run under AddressSanitizer, `fps-bench` under the Vulkan validation layers, and `redixel-math`, `redixel-core` and part of `redixel-net` under Miri.

Any other target may work, but nothing checks it and it may stop working in any version.

## Minimum toolchain

**Rust 1.89**, set as `rust-version` in the root `Cargo.toml`. It is the oldest that the dependencies in `Cargo.lock` accept (`smol_str`, through `winit`); newer versions of them may ask for more. CI builds with the latest stable Rust, not with the minimum one. Formatting and the sanitizers need nightly.

[#114]: https://github.com/Redixel-Team/Redixel/issues/114
