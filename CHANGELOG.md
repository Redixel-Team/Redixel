# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),  
and this project adheres to [Semantic Versioning](https://semver.org/).

## [0.9.0]

### Added

- **Core:** `GameContext::load_texture_filtered`, with `TextureFilter`: loads an image with linear filtering, so that smooth artwork does not look jagged when drawn at another size. `load_texture` keeps the hard edges of pixel art. `Renderer::load_texture_filtered` does the work.
- **Core:** `GameContext::request_surface_size`: a game asks for another window size, in physical pixels, while it runs. The window system may adjust or ignore it.

## [0.8.0]

### Added

- **Net:** `NetConfig::peer_limits`, a `PeerLimits` with what each peer may cost a server. See `docs/multiplayer.md`.
  - `send_queue_bytes`: memory for the messages waiting to reach it, 8 MiB by default.
  - `receive_queue_bytes`: memory for the messages arriving from it, 2 MiB by default.
  - `max_message_bytes`: the largest message taken from it, 256 KiB by default.
  - `messages_per_second` and `bytes_per_second`: how fast it is listened to, 2000 and 1 MiB by default.
  - `messages_per_tick`: its messages handed to the game each tick, 256 by default.
- **Net:** `NetConfig::with_server_code` and `NetworkManager::certificate_code`: a player joins a self-signed server by typing its 10-character code. Native only; browsers still need the whole hash.
- **Core:** `NetworkManager::connect_error`: why a client failed to connect, telling a server that is not the one expected from one that did not answer.
- **Tooling:** CI runs the engine under AddressSanitizer, the Vulkan validation layers and Miri, and fails on any memory or validation error. It also fuzzes the network parsers.
- **Docs:** the [API reference](https://redixel-web.vercel.app/api/redixel/index.html) of every engine crate, with all features, published with each release.
- **Docs:** `docs/stability.md`: what the public API is, which changes are breaking and which versions may have them, the platforms CI checks and the minimum toolchain, Rust 1.89, now set as `rust-version`.

### Changed

- **Docs:** the guides explain a game of your own instead of an example, with the `Cargo.toml` and `.cargo/config.toml` settings it needs on Android, iOS and the web.
- **Net:** `NetConfig` gains the public `peer_limits` field. Breaking for code that builds it with a struct literal instead of `server`/`client`.
- **Net:** a server disconnects a peer whose queue has no room for a reliable message, instead of queueing them without end. Raise `send_queue_bytes` if your game sends several megabytes at once.
- **Net:** a server disconnects a client that sends a reliable message over 256 KiB, and drops an unreliable one; the limits were 4 MiB and 1 MiB. Raise `max_message_bytes` and `receive_queue_bytes` if your clients send larger ones.
- **Net:** a native client connecting by IP with nothing to verify the server by is now refused. Give it the server's code or certificate hash, or `NetConfig::with_insecure_skip_verify` in development. Breaking.
- **Net:** `NetConfig` gains the public fields `server_code` and `insecure_skip_verify`, `WebTransportClient::new` takes a `NetConfig`, and `WasmWebTransportClient::new` returns an `io::Error`. Breaking for code using them directly.
- **Net:** a self-signed certificate is dated a day back, so that players whose clock is behind can join. Clients given its hash refuse it after 13 days instead of 14.
- **`shooter_mp`:** the desktop client takes the server's code as `--code=CODE`, or `--insecure`; the Android and iOS ones need `SERVER_CERT_HASH_HEX`, like the browser's.
- **Docs:** Redixel now presents itself as a 2D engine with experimental 3D. `ROADMAP.md` lists what 3D does and does not do today.

### Removed

- **Examples:** the full game that lives in its own repository. `examples/` now holds only small demos of the engine's features.

### Fixed

- **Net:** a client that stops reading, floods a server with messages or announces large ones it never sends no longer grows the server's memory without limit, and a flood no longer lengthens every player's tick.
- **Workspace:** the crates carry the version of the release they belong to; those of 0.7.0 still said 0.6.0, in profiling reports too. `Cargo.toml` is now the only place that states it, and the outdated `VERSION` file is gone.
- **Net:** a client no longer joins a server that announces a tickrate too close to zero to use, which stopped its fixed updates.
- **Net:** native clients ignored `NetConfig::server_cert_hash` and accepted any server when connecting by IP, so anyone on the network could pose as it. The hash is now enforced on every platform.

## [0.7.0]

### Added

- **Core:** `profile`, an opt-in frame profiler behind the `profiling` feature, timing named phases of every frame from input through submit and present. Builds without the feature pay nothing.
- **Runtime:** profiling runs are configured through `REDIXEL_PROFILE*` environment variables, with no rebuild; the app writes a JSON report, prints `REDIXEL_PROFILE_DONE` to stderr and exits. See `docs/profiling.md`.
- **Renderer:** `Renderer::adapter_info` and `Renderer::present_mode`, the mode the surface actually runs with after any fallback.
- **Tooling:** `tools/profile-compare`, which diffs two profile reports phase by phase and says whether the second run is faster, slower or within noise.
- **Renderer:** rectangles and sprites draw as GPU instances, 32 bytes per quad expanded into its four corners by `quad.wgsl`, instead of four vertices and six indices built on the CPU. `Batch2d` keeps quads and triangles in submission order.
- **Runtime:** `RuntimeConfig::with_event_pump_interval` and `window.event_pump_interval_us`: frames run back to back for up to the interval (500 µs by default on desktop) before window events are dispatched, instead of one event-loop round trip per frame. Ignored on Windows and the web.
- **Platform:** `affinity::keep_current_thread_off_gpu_irq_cpus`. On Linux the runtime moves the frame thread off the CPUs servicing GPU interrupts (`RuntimeConfig::with_gpu_irq_avoidance`, `renderer.avoid_gpu_irq_cpus`, on by default), which a frame thread could otherwise share for a whole session at half speed.
- **Tooling:** `FPS_BENCH_QUADS` runs `fps-bench` on a single tier.
- **Renderer:** native targets render directly on `wgpu-hal` instead of `wgpu`, trying Vulkan, Metal, DX12 and GLES in that order (filtered by `renderer.backend`) and falling back to the next when one fails to start. Frames record ahead of the previous present, which runs on a dedicated `redixel-present` thread; Vulkan streams per-frame geometry from write-combined system RAM and reuses swapchain views. The web keeps `wgpu` (WebGPU, WebGL2).
- **Renderer:** `RendererConfig::present_spin` and `renderer.present_spin`: the frame thread busy-waits for at most 2 ms for the previous present instead of sleeping (on by default on desktop, off on Android and iOS).
- **Core:** cameras, set with `GameContext::set_camera_2d` and `set_camera_3d`. Games that set none render as before.
  - `Camera2d`: position, zoom and rotation, with `screen_to_world` to find the world point under the mouse.
  - `Camera3d`: position, target and a perspective or orthographic `Projection`, with `screen_to_ray` for picking.
- **Core:** `Layer` and `GameContext::set_layer`: any number of 2D layers, drawn in ascending order, each with its own camera. Layers below zero draw behind the 3D scene; draws land on `Layer::WORLD` unless told otherwise.
- **Core:** text, with `GameContext::load_font`, `draw_text` and `measure_text`: any TrueType or OpenType font, on any layer and at any size. Scripts that need shaping, such as Arabic, are not supported.
- **Core:** `GameContext::set_internal_resolution`: renders the game at a fixed resolution, scaled to the window without distortion. On desktop, the `renderer.internal_*` settings choose the initial one.
- **Core:** `Blend` and `GameContext::set_blend`: additive blending for fire, lasers and other lights, in 2D and 3D.
- **Core:** `Bloom` and `GameContext::set_bloom`: makes the brightest parts of the image glow, on the layers the game chooses. Off by default, at no cost.
- **Core:** `GameContext::draw_rects` and `draw_sprites`, with `Rect`: many rectangles, or many sprites sharing a texture, in one call.
- **Renderer:** `Renderer::load_texture_rgba` and `Batch2d::push_sprite_region`.
- **Core:** `TextureRegion`, `GameContext::draw_sprite_region` and `draw_sprite_regions`: draws part of a texture, given in its pixels, so that the images of an atlas or the frames of a spritesheet share one file and one batch. `TextureRegion::grid` cuts a sheet into equal frames, row by row. No texel from outside a region shows at its edges: `quad.wgsl` keeps every sample half a texel inside a quad's UVs.
- **Renderer:** the native swapchain prefers `Bgra8UnormSrgb`, the byte order compositors use, and the depth buffer is discarded after each pass instead of stored.
- **Math:** `Mat4::look_at`, `rotate_x`, `rotate_y`, `inverse` and `project_point`.
- **Core:** multitouch, with `InputQuery::touches`: every finger on the screen, each with a `TouchId` that is never reused, its position in surface pixels like `mouse_position`, and a `TouchPhase` (started, held, ended or cancelled). A tap that starts and ends between two frames is still seen. One finger at a time acts as the left mouse button, which `InputBind::set_mouse_emulation` can turn off; losing focus cancels every touch.
- **Core:** `GameContext::set_network`: a game can start hosting, join a server or go back offline from its own menus, after it has started. A client's announced tickrate is adopted as before, and the configured one applies again once the transport announces none.
- **Core:** `NetworkManager::certificate_hash`: the hash of a server's self-signed certificate, for a game hosting from its menus to hand to players joining from a browser.
- **Platform:** `launch_parameter`, what a game was launched with: `?name=value` in the URL of its page in a browser, `--name=value` on the command line elsewhere, so that a link can carry the server to join.
- **Net:** `try_build`, which reports a transport that cannot start, such as a port already taken or a server asked of a browser, instead of falling back to `NoOpNetwork`.
- **Redixel:** a browser game's module exports `shutdown`, which ends the engine's loop and its listeners and destroys its GPU device, returning a promise that settles once it has, and `restart`, which starts the engine again in the same module. A page can show one game after another with one engine running at a time, without loading any twice.
- **Tooling:** `builder` gives each game in `games_manifest.json` a `version` that changes with its web build, for a page to load a new build past the cache.
- **Core:** layered music, with `GameContext::play_music_layers` and `set_music_layer_volume`: clips of the same length start together as the layers of one track and loop in step, while each layer's volume rises or falls over the time asked, without clicks. `play_music` is a track of one layer; the music channel and master volumes, fades and crossfades apply to every layer. Native and web.
- **Core:** `GameContext::set_music_speed`: slows the music down or speeds it up, its pitch with it, over the time asked, every layer in step. It lasts through any change of track. Native and web.
- **Core:** `GameContext::set_keep_screen_on`: keeps the screen from dimming and locking while the game is open, until turned off again. Off by default. It sets `KEEP_SCREEN_ON` on Android, turns off the idle timer on iOS and holds a screen wake lock in the browser, asked for again when the tab becomes visible; it does nothing on desktop. `ScreenAwake` in `redixel-platform` does the work.
- **Core:** `GameContext::set_fullscreen` and `fullscreen`: a game switches between fullscreen and a window while it runs, and can tell which one it is in, including after the player leaves fullscreen some other way. It starts as `window.fullscreen` says. Browsers only allow it right after a click, tap or key press, and phones ignore it.
- **Core:** `GameContext::set_exit_key`: a key that closes the game with no binding of the game's own. None by default.
- **Platform:** `WindowConfig::title_stats` and `window.title_stats`: whether the title bar shows the FPS and network RTT after the title.
- **Core:** `GameContext::set_vsync` and `vsync`: a game turns vsync on and off from its own menus, at any time, and can tell whether it is on. It starts as `renderer.present_mode` says. A screen that cannot do without it keeps it on, as browsers always do. `Renderer::set_vsync` and `vsync` do the work.
- **Core:** `GameContext::set_frame_rate_limit` and `frame_rate_limit`: a game changes the most frames shown a second, or lifts the limit, while it runs. It starts as `window.target_fps` says and does nothing in browsers.
- **Examples:** `sprite` shows the new features: the arrow keys, mouse wheel, Q and E move its 2D camera, L moves the hearts to the interface layer, T shows text, R renders at a low resolution and B turns on lights and bloom. Its last heart beats, drawn a frame at a time out of a spritesheet.
- **Examples:** `voidstrike`, a roguelite space shooter with an arcade look and sound: seven ships, each with its own weapon, ability and relics, nine kinds of enemy and five bosses fought in phases, weapons with a charged shot and two fusions each, a tree of upgrades to spend points on between waves, weapon cards of three tiers to choose from, maps made up on the spot, 25 waves across five sectors to win, and AETERNUM, an endless mode through sectors whose looks, maps, rules, weapons and bosses are made up as it goes. On a touchscreen it is played with two thumbs: one stick to move, one to aim and fire, and buttons for the rest. Up to four can fly a run together, one of them hosting it from the menu and the others joining by address, each with their own ship, upgrades and cards, and bringing back allies who go down. It shows off the engine's sprites, cameras, layers, internal resolution, additive blending, bloom, audio and networking.

### Changed

- **Core:** `GameContext` gains `set_camera_2d`, `set_camera_3d`, `set_layer`, `load_font`, `draw_text`, `measure_text`, `set_internal_resolution`, `set_blend`, `set_bloom`, `set_network`, `play_music_layers`, `set_music_layer_volume`, `draw_sprite_region`, `set_music_speed`, `set_vsync`, `vsync`, `set_frame_rate_limit`, `frame_rate_limit`, `set_fullscreen`, `fullscreen`, `set_exit_key` and `set_keep_screen_on` as required methods. `AudioManager` gains `play_music_layers`, `set_music_layer_volume` and `set_music_speed` as required methods, and `play_music` becomes a provided one. Breaking for out-of-tree implementors.
- **Runtime:** 2D draw calls fill `Batch2d`s the runtime hands over to the renderer each frame; `DrawCommand` loses its `Rect`, `Sprite` and `Triangle` variants. Breaking for code matching on them.
- **Renderer:** `SpriteBatch` is replaced by `Batch2d` (one per layer, in `DrawQueue::layers`), `MeshBatch::new` no longer takes a device, and `Renderer::take_layers` takes over filled batches without copying. Breaking for direct `redixel-renderer` consumers.
- **Runtime:** `RuntimeConfig` gains public `event_pump_interval` and `avoid_gpu_irq_cpus` fields. Breaking for code that builds it with a struct literal instead of `windowed`/`headless`.
- **Renderer:** the crate's modules are private; everything public is re-exported at the root under the same names (`redixel_renderer::Vertex` rather than `redixel_renderer::pipeline::Vertex`). The CPU-side types (`Vertex`, `GlobalUniforms`, `Batch2d`, `QuadInstance`, `RendererConfig`) no longer depend on `wgpu`, only on `wgpu-types`.
- **Runtime, Math, Tooling:** `Backends`, `PresentMode`, `AdapterInfo` and `Color` come from `wgpu-types`, the crate `wgpu` re-exports them from, so the types are unchanged. `redixel-runtime` and `fps-bench` no longer depend on `wgpu`, and `redixel-math`'s `wgpu` feature pulls in only `wgpu-types`.
- **Core:** `RedixelError::Gpu`, for failures reported as text by a graphics backend.
- **Renderer:** `DrawQueue`, `MeshBatch`, `ShapePipeline`, `TextureRegistry`, `UniformBlock` and `Renderer::draw_queue_mut` exist only on the web, where the renderer is still built on `wgpu`. `MeshBatch::flush` takes the `ShapePipeline`, whose pipelines are now private. `RendererConfig` gains public `present_spin` and `internal_resolution` fields. Breaking for direct `redixel-renderer` consumers.
- **Tooling:** `fps-bench` measures each round for 2 seconds instead of 300 frames, which at thousands of FPS spanned a couple of display refreshes and swung with any compositor stall. It also reports the p99 frame time and the 1% low (`median_p99_frame_ms`, `median_low_1pct_fps`), and allocations per frame (`allocs_per_frame`, `bytes_per_frame`) instead of per window; `measure_frames` becomes `measure_ms`.
- **Core:** native builds no longer depend on `wgpu`; the renderer enables `redixel-core`'s `wgpu` feature, and with it the `wgpu` error variants, only on the web.
- **Redixel:** the Android entry point generated by `entry_point!` no longer keeps the screen on for every game; games ask for it with `GameContext::set_keep_screen_on`. The `pong`, `shooter` and `shooter_mp` examples do.
- **Runtime:** the window title shows the FPS and RTT only when `window.title_stats` is on; it is off by default, so a released game keeps its own title. `WindowConfig` gains the `title_stats` field, which breaks struct literals.
- **Examples:** Escape closes every example through `GameContext::set_exit_key` instead of an `Exit` action of their own.

### Fixed

- **Renderer:** on the web, a frame the browser skips no longer has its 3D geometry drawn again in the next one.
- **Platform:** GPU interrupt avoidance narrows the frame thread's CPU affinity instead of replacing it, so it no longer escapes `taskset` or a container's CPU limit.
- **Runtime:** the FPS in the window title counts every frame of the last second, instead of averaging the last 60 frames, which at thousands of FPS spanned a few milliseconds and swung with any single stall.
- **Renderer:** the native present thread starts from the frame thread, so it inherits the frame thread's GPU interrupt avoidance instead of running on any CPU.
- **Renderer:** `wgpu-hal` 30.0.2, whose Vulkan swapchain no longer passes an unreset fence to every image acquire off Windows, which the validation layers reported on every frame.
- **Runtime:** an error that stops the engine is logged on every platform; the browser and iOS used to lose it without a trace. In a browser the page is also told, of a panic too, through a `redixel-fatal` event on the window carrying the message (`FATAL_EVENT`), so it can tell a fatal error from any other line in the console.
- **Redixel:** the `ios_main` that `entry_point!` generates installs a logger, writing to standard error, which Xcode's console shows; the engine's log lines went nowhere on iOS.
- **Input:** keys and mouse buttons held when the window loses focus no longer stay down; they are released, and count again only once pressed anew.
- **Input:** a touch the system cancels, or one held while a mobile app is suspended, no longer leaves the left mouse button down.
- **Input:** a key tapped twice within one frame no longer reads as up while it is still held.

### Removed

- **Platform:** `WindowManager::process_window_event`, which nothing read. Breaking for direct `redixel-platform` consumers.

## [0.6.0]

### Added

- **Renderer:** `GlobalUniforms`, the uniform block at `@group(0) @binding(0)`: `view` and `projection` matrices plus the frame globals `resolution` and `time`, rebuilt every `render` so no frame presents against a stale surface size. Its layout mirrors the WGSL struct field for field, so edit both together.
- **Runtime:** `GameContext::elapsed_time` and `TimeManager::elapsed_time`, seconds of real time since startup, in both the windowed and headless runtimes.
- **Audio:** `redixel-audio`, an optional crate behind the `audio` feature: `cpal` + `symphonia` natively (WAV and OGG Vorbis, decoded off the main thread, up to 32 sound effects at once), the Web Audio API on the web. Falls back to silent `NoOpAudio` when output can't start.
- **Audio:** on the web, sound starts on the page's first key press, click or touch; music started before then waits for it, sound effects are dropped.
- **Core:** `AudioManager`, `SoundId`, `AudioChannel`, `AudioConfig`, `MusicOptions` and `NoOpAudio`, available without the `audio` feature so audio calls need no `#[cfg]`.
- **Core:** `GameContext` gains `load_sound`/`load_sound_file`, `play_sound`/`play_sound_with`, `play_music`/`play_music_with` (looping, fade-in, crossfade), `stop_music`/`stop_music_fade`, and master/per-channel volume getters and setters. Volume and pitch are clamped, and a clip that fails to decode plays silently.
- **Runtime:** `AudioCommand`, buffered by `Context` and dispatched each frame like `DrawCommand`. A sound effect whose clip is still decoding after two seconds is dropped; music waits for its clip. Audio pauses while the app is suspended.
- **Runtime:** `RuntimeConfig::with_audio` and an `audio` section in `config.json`; volumes changed in-game are saved back on a clean exit (desktop only).
- **Runtime:** `EngineSettings::set_path`, `save`, `save_config_json` and `is_loaded`. A `config.json` that failed to load is never overwritten.
- **Examples:** `shooter` plays shot and hit effects and a looping music track.

### Changed

- **Core:** `GameContext` gains `elapsed_time` and the audio methods as required methods. Breaking for out-of-tree implementors.
- **Renderer:** `CameraUniform`/`Camera` are replaced by `GlobalUniforms`/`UniformBlock` (`camera_2d`/`camera_3d` → `globals_2d`/`globals_3d`), and `Renderer::render` takes the elapsed time in seconds. Breaking for direct `redixel-renderer` consumers.
- **Renderer:** the vertex shader transforms by `projection * view`; `view` is the identity for now, so output is unchanged.
- **Runtime:** `RuntimeConfig` gains a public `audio` field. Breaking for code that builds it with a struct literal instead of `windowed`/`headless`.
- **Runtime:** `serde_json` is built with `preserve_order`, so a saved `config.json` keeps its key order.
- **Platform:** the desktop window title shows the configured `app.name` instead of a hardcoded `"Redixel"`.
- **Renderer:** the 3D batch's GPU buffers are labelled `REDIXEL_MESH_BATCH_VB`/`_IB` instead of reusing the sprite batch's labels.
- **Examples:** `shooter` requires Android 8.0 (API level 26), the first release with the AAudio API `cpal` uses.
- **Examples:** `triangle`, `triangle_3d` and `sprite` quit on ESC like the other examples, and `triangle` sets its own clear colour.
- **Examples:** `shooter` times its powerup respawn, dash after-images and bullet trails with countdown clocks instead of `time % period < dt`, which misfired as the clock grew. The powerup returns ten seconds after pickup, as in `shooter_mp`.
- **Tooling:** formatting runs on nightly `rustfmt`, locally and in CI, so the options in `rustfmt.toml` apply. `builder` fails on an example whose `Cargo.toml` does not parse instead of silently skipping it.
- **Docs:** the README is an overview linking to new guides under `docs/` (getting started, web, Android, iOS, multiplayer, architecture), and the ROADMAP matches the code. `CONFIG.md`, the multiplayer guide, `CONTRIBUTING.md` and the crate-level docs are corrected and completed.

## [0.5.0]

### Added

- **Redixel:** `entry_point!`, a macro generating every platform entry point (desktop, Android, iOS, web) from one invocation, so a game boots everywhere without a `#[cfg]` or logger setup of its own. Optional `config:`, `desktop:` and `log_tag:` parameters cover an explicit `RuntimeConfig`, argv-driven desktop runs and the Android logcat tag (default `"REDIXEL_ENGINE"`).

### Changed

- **Examples:** every example boots through `redixel::entry_point!`, dropping its per-platform entry points and target-specific dependencies. `shooter_mp` keeps only its argv parsing and headless server (`src/native.rs`) and its fixed server address (`src/preset.rs`).
- **Redixel:** the crate owns the logging and wasm glue the entry points need, so a game depends on `redixel` alone. `env_logger` is now a dependency of every desktop consumer, headless servers included.
- **`shooter_mp`:** the desktop entry is named `desktop_main` like every other example's, not `native_main`.

### Fixed

- **Renderer:** the web build no longer crashes on browsers that expose `navigator.gpu` without a usable adapter (WebGPU disabled, blocklisted driver, no GPU); it falls back to WebGL2.

## [0.4.0]

### Added

- **Renderer:** texture support: PNG files (no other formats) decoded with the `image` crate and sampled with nearest filtering and clamp-to-edge, so pixel art stays crisp. Shapes and sprites share one batch, keeping their draw order, and a frame that never switches texture is still one draw call.
- **Renderer:** a failed texture load is never fatal: a corrupt file, unreadable path, oversized image or unknown handle draws as a magenta-and-black checkerboard and logs a warning.
- **Core:** `GameContext::load_texture(&[u8])` and, off the web, `load_texture_file(path)`, returning a `TextureId` at once while the upload happens later. Prefer `include_bytes!`; `load_texture_file` resolves paths against the working directory.
- **Core:** `GameContext::draw_sprite`/`draw_sprite_tinted` for 2D and `draw_triangle_3d_textured`/`draw_triangle_3d_textured_tinted` for 3D. The tint multiplies every texel, with `Color::WHITE` as the no-op.
- **Renderer:** a depth buffer, so 3D geometry is occluded by the GPU instead of sorted by hand.
- **Renderer:** `GameContext::draw_triangle_3d`/`Renderer::draw_triangle_3d` and `MeshBatch`, the 3D counterpart of `SpriteBatch`. The 3D camera is fixed and takes coordinates already in view space.
- **Renderer:** separate 2D and 3D pipelines: 3D is depth-tested (`LessEqual`, so coplanar geometry resolves in submission order) and drawn first, 2D lands on top in painter order. Nothing is back-face culled, so triangle winding doesn't matter.
- **Renderer:** `SpriteBatch::index_count()` and `unique_vertex_count()`.
- **Renderer:** the selected GPU adapter is logged at startup, showing whether a session runs on hardware or a software rasteriser.
- **Math:** `Mat4::perspective(fov_y_radians, aspect, near, far)`, a left-handed projection (camera at the origin looking down `+Z`) with WGPU's `[0, 1]` depth range; degenerate arguments are clamped instead of producing `NaN`.
- **Math:** `Vec3`, mirroring `Vec2`'s API, plus `cross`.
- **Math:** `Color::srgb()`/`Color::srgba()` and `Color::to_rgba8()`.
- **Examples:** `sprite`, a textured spinning crate with a row of 2D hearts showing tint and alpha.

### Changed

- **Core:** `GameContext` gains `draw_triangle_3d` and the six texture methods as required methods, and `DrawCommand` gains `Triangle3d`. Breaking for out-of-tree implementors and exhaustive matches; `DrawCommand` is now `#[non_exhaustive]`.
- **Renderer:** `Vertex.position` is `[f32; 3]` and `Vertex` gains `uv: [f32; 2]`, growing from 24 to 36 bytes. 2D calls are unaffected, but every app now also allocates a full-resolution depth buffer (~8 MB at 1080p).
- **Renderer:** breaking for direct `redixel-renderer` consumers:
  - `SpriteBatch` uses indexed draws (4 vertices and 6 indices per quad), and `vertex_count()` is replaced by `unique_vertex_count()`.
  - `SpriteBatch::flush()` takes a `&Device` and a `&TextureRegistry`, `MeshBatch::flush()` a `&TextureRegistry`, and `ShapePipeline::new()` the registry's `&BindGroupLayout`.
  - `MeshBatch::draw_triangle_3d_textured` takes `[Vec3; 3]`/`[Vec2; 3]` arrays instead of six arguments.
  - `DrawQueue.batch` is renamed `batch_2d`, alongside `batch_3d`.
  - The shape pipelines declare a texture and sampler bind group at index 1.
- **Renderer:** `SpriteBatch` no longer caps a frame's geometry; the fixed `MAX_QUADS` limit that silently dropped shapes is gone. Its buffers grow to fit and never shrink.
- **Core:** `wgpu` is optional, behind a `wgpu` feature carrying its error variants, so crates that don't render no longer pull in a graphics API. `RedixelError` is `#[non_exhaustive]`.
- **Math:** `wgpu` is optional, behind a `wgpu` feature carrying `From<Color> for wgpu::Color`.
- **Examples:** the `pong`, `shooter` and `shooter_mp` palettes are authored in sRGB; on-screen colours are unchanged. `Color::rgb()` takes linear components and is unaffected.
- **`shooter_mp`:** `Effect.color` is sent as sRGB bytes. A 0.3.x client and a 0.4.0 server still connect but disagree on effect brightness; set `NetConfig::protocol_id` to make that mismatch fail.
- **`tools/fps-bench`:** each tier reports a median with its range and spread over several interleaved rounds.
- **CI:** the benchmark comment shows run-to-run spread, and the job timeout is 15 minutes.

### Fixed

- **Math:** `Color::from_rgba8()` and `Color::from_hex()` read sRGB input as linear, so `#FF8000` rendered as roughly `#FFBC00`. They now convert from sRGB; alpha and the named constants are unaffected.
- **Math:** the `Color` docs no longer claim the shader does gamma correction; the sRGB surface does.
- **Docs:** `redixel-core` and `redixel-math` build their docs.rs pages with all features, so the `wgpu` items appear.

## [0.3.0]

### Added

- **Core:** a networking API:
  - `NetworkManager` via `ctx.network()`: connection events, reliable and unreliable send and broadcast, RTT and tickrate.
  - `ClientId`/`SERVER_ID`, `NoOpNetwork`, and `SequenceBuffer<T>`, a ring buffer for prediction and reconciliation.
  - `Game::on_fixed_update` and `GameContext::fixed_delta()`/`fixed_tick()`/`fixed_alpha()`, a fixed-step update decoupled from the render framerate.
- **Net:** `redixel-net`, behind the optional `net` feature:
  - `NetworkManager` over WebTransport (QUIC/HTTP-3): `wtransport` natively and `web-sys` in the browser, speaking one wire protocol.
  - Reliable framed streams and sequenced, fragmented, newest-wins unreliable datagrams, with bounded message sizes.
  - `NetConfig`/`NetMode`/`CertSource` (self-signed or PEM), a protocol-id handshake, and a `max_clients` limit with a shared handshake timeout.
  - Self-signed certificate hash pinning, so the browser client can trust a LAN server.
  - `LoopbackNetwork` for tests and single-process hosting.
- **Runtime:** headless mode: `RuntimeConfig::headless()` and `HeadlessRuntime` run the same `Game` as a dedicated server, with no `winit` or `wgpu`.
- **Runtime:** `EngineSettings::load_config_json()`, an `engine.tickrate` key in `config/config.json`, and `TimeManager::interpolation_alpha()`/`set_max_substeps()`.
- **Redixel:** `run_ios`/`run_ios_with`, exposed by each example as `ios_main`, and the prelude re-exports `CertSource`/`DEFAULT_PROTOCOL_ID`.
- **Examples:** `shooter_mp`, an authoritative-server twin-stick shooter (headless server; desktop, Android, iOS and browser clients) with client-side prediction and reconciliation, and buffered interpolation, without extrapolation, for remote players.
- **Examples:** every example adds `staticlib` to its `crate-type`.
- **Tooling:** `tools/fps-bench`, a CI benchmark of engine-side rendering cost that posts its results as a PR comment.
- **CI:** macOS in the desktop matrix, a new iOS job, and a reusable `cargo-each` action running every job against the root workspace and each example.

### Changed

- **Workspace:** examples are no longer root workspace members; each is its own workspace, targeted with `--manifest-path`.
- **Renderer:** `wgpu` v27 → v30, presenting through `queue.present()`.
- **Runtime:** `Runtime` and `HeadlessRuntime` share one fixed-step loop, `SimulationCore`.
- **Docs:** the README has updated example commands and new Multiplayer and Running on iOS sections.
- **CI:** the web deploy finds WASM examples by grepping `examples/*/Cargo.toml` instead of `cargo metadata`, and a shared `CARGO_TARGET_DIR` reuses build artifacts across example workspaces.

## [0.2.0]

### Added

- **Core:** `InputSource`, merging `KeyCode` and `MouseButton` bindings, and mouse queries on `InputQuery`: `mouse_just_pressed`, `mouse_held`, `mouse_just_released`, `mouse_position` and `scroll_delta`.
- **Runtime:** `RuntimeConfig`, passing the window, renderer and target-FPS settings into the engine explicitly.
- **Runtime:** `TimeManager::display_fps()`, a smoothed rolling average of the framerate.
- **Platform:** Android support (`aarch64-linux-android`): an `android_main` entry point, Logcat logging through `android_logger`, and suspend/resume handling that releases graphics resources in the background.
- **Platform:** the desktop, web and Android entry points share one `Game` implementation.
- **CI:** a workflow compiling the examples to WASM and syncing them to the frontend repository.

### Changed

- **Core:** `InputBind::bind` takes an `InputSource` instead of a `KeyCode`. Breaking for existing bindings.
- **Platform:** input events are buffered between frames, so a press and release inside one frame are both seen instead of producing phantom clicks.
- **Runtime:** `Runtime` no longer reads the global `EngineSettings`; `redixel::run` builds the `RuntimeConfig` and passes it in.
- **Runtime:** `every_seconds()` yields the smoothed `display_fps()` instead of the raw FPS, so FPS counters and window titles stop jittering. The simulation still uses the raw `delta_time()`.

## [0.1.0]

### Added

- **Workspace:** the engine as a Cargo workspace (`redixel-core`, `redixel-platform`, `redixel-renderer`, `redixel-runtime`, `redixel-math`) behind the `redixel` facade crate, started with `redixel::init()`, whose `redixel::prelude::*` is the one import a game needs.
- **Core:** the `Game` trait (`on_start`, `on_update`, `on_render`) and `GameContext`, the game's interface to the engine, with a buffered, deduplicated draw queue (`ClearColor`, `Rect`, `Triangle`).
- **Core:** type-safe input: a game-defined `InputAction`, `JustPressed`/`Held`/`JustReleased` states with OS key repeat filtered out, and separate `InputQuery`/`InputBind` traits.
- **Core:** `RedixelError`, one error type wrapping `winit`, `wgpu` and `web-sys` failures. Fatal errors are logged on desktop and thrown as exceptions in the browser instead of panicking.
- **Runtime:** the main loop on `winit::ApplicationHandler`, and `TimeManager` for delta time, FPS and target-framerate limiting through a hybrid sleep/spin wait, precise with little CPU.
- **Runtime:** `EngineSettings`, loading `config.json` with dot-notation lookups (`get_path("renderer.present_mode", ...)`) and mapping integer codes to `wgpu` backends and present modes. A missing or malformed file falls back to defaults with a logged error; `CONFIG.md` documents the schema.
- **Platform:** `WindowManager` and `InputManager` for the window lifecycle and keyboard, mouse and scroll input.
- **Renderer:** a WGPU renderer with clear-colour rendering, a `HighPerformance` adapter preference, automatic sRGB surface format and present-mode selection, and resize handling.
- **Math:** `Vec2`, `Mat4` (column-major, with orthographic projection) and `Color`.
- **Web:** WASM support: the engine injects its own `<canvas>` with no HTML or JavaScript setup, maps panics to the browser console and renders through WebGL.
- **Logging:** `log`, through `env_logger` on desktop and `console_log` on the web.
- **CI:** formatting and clippy checks, and tests of graphics code on CPU-emulated Vulkan. `rust-toolchain.toml` and `rustfmt.toml` pin the toolchain and formatting.
- **Docs:** `CONTRIBUTING.md`, `README.md` and `ROADMAP.md`.
