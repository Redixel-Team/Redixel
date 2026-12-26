use redixel_math::{Color, Vec2, Vec3};
use winit::{event::MouseButton, keyboard::KeyCode};

use crate::{
    InputAction, InputSource, RedixelError, Touch,
    audio::{AudioChannel, MusicOptions, SoundId},
    blend::Blend,
    bloom::Bloom,
    camera::{Camera2d, Camera3d},
    font::FontId,
    layer::Layer,
    net::NetworkManager,
    rect::Rect,
    resolution::InternalResolution,
    texture::{TextureFilter, TextureId, TextureRegion},
};

/// The entry point for user game logic.
///
/// The associated type `Action` is your game's input action enum. The engine
/// is generic over it, so `GameContext` exposes a typed input API: actions are
/// your own enum values, never strings.
///
/// ```rust,ignore
/// #[derive(Clone, PartialEq, Eq, Hash)]
/// enum MyAction { MoveUp, Shoot }
///
/// struct MyGame;
///
/// impl Game for MyGame {
///     type Action = MyAction;
///
///     fn on_start(&mut self, ctx: &mut dyn GameContext<MyAction>) {
///         // Bind keys and mouse buttons using `.into()`
///         ctx.input_mut().bind(MyAction::MoveUp, KeyCode::KeyW.into());
///         ctx.input_mut().bind(MyAction::Shoot, MouseButton::Left.into());
///     }
///
///     fn on_update(&mut self, ctx: &mut dyn GameContext<MyAction>) {
///         if ctx.input().held(MyAction::MoveUp) { /* ... */ }
///         
///         if ctx.input().just_pressed(MyAction::Shoot) {
///             if let Some(pos) = ctx.input().mouse_position() {
///                 // Shoot towards mouse position
///             }
///         }
///     }
///
///     fn on_render(&mut self, ctx: &mut dyn GameContext<MyAction>) {
///         ctx.draw_rect(Vec2::new(0.0, 0.0), Vec2::new(50.0, 50.0), Color::WHITE);
///     }
/// }
/// ```
pub trait Game: 'static {
    /// The action enum that maps to keybinds/mouse for this game.
    ///
    /// Use `type Action = ()` if you don't need input.
    type Action: InputAction;

    /// Called once after the GPU context is ready. Bind keys and load assets here.
    ///
    /// On a headless server there is no GPU context — this still runs first so
    /// the same game code can set up its world and networking.
    fn on_start(&mut self, ctx: &mut dyn GameContext<Self::Action>);

    /// Called on a fixed cadence (the tickrate), decoupled from the render
    /// framerate, using an accumulator in the `TimeManager`. May run zero, one,
    /// or several times per rendered frame.
    ///
    /// Put deterministic simulation here: physics, and **all** networking
    /// (poll inbound events, step the authoritative world, broadcast state).
    /// `ctx.fixed_delta()` is constant; `ctx.fixed_tick()` is a monotonic tick
    /// counter — tag inputs/snapshots with it for prediction/reconciliation.
    ///
    /// This is the **only** game callback invoked in headless/server mode.
    /// Default is a no-op so non-networked games need not implement it.
    fn on_fixed_update(&mut self, _ctx: &mut dyn GameContext<Self::Action>) {}

    /// Called every rendered frame before rendering. Update visual/interpolated
    /// state here. Not invoked in headless/server mode.
    fn on_update(&mut self, ctx: &mut dyn GameContext<Self::Action>);

    /// Called every rendered frame after `on_update`. Issue draw calls here.
    /// Not invoked in headless/server mode.
    fn on_render(&mut self, ctx: &mut dyn GameContext<Self::Action>);
}

/// The interface through which [`Game`] methods talk to the engine each frame.
///
/// Generic over `A: InputAction` so that `input()` returns a view typed by the
/// game's own action enum, with no downcasting.
pub trait GameContext<A: InputAction> {
    /// Requests a clean engine shutdown after the current frame.
    fn exit(&mut self);

    /// Returns `true` if [`exit`](Self::exit) was called this frame.
    fn should_exit(&self) -> bool;

    /// Seconds elapsed between the two most recent frames (delta time).
    ///
    /// Use in `on_update` for frame-rate-dependent visuals. Inside
    /// `on_fixed_update`, prefer [`fixed_delta`](Self::fixed_delta).
    fn delta_time(&self) -> f64;

    /// Seconds of real time since startup.
    ///
    /// The same clock the renderer hands the shader as `globals.time`, so a
    /// value driven from it on the CPU stays in phase with anything a shader
    /// effect animates from that uniform.
    fn elapsed_time(&self) -> f64;

    /// The constant timestep of the fixed-update loop, in seconds (e.g. `1/60`).
    ///
    /// This is the dt to integrate with inside `on_fixed_update` for
    /// deterministic, framerate-independent simulation.
    fn fixed_delta(&self) -> f64;

    /// Monotonic count of fixed-update ticks since startup.
    ///
    /// Stamp inputs and snapshots with this for client-side prediction and
    /// server reconciliation (see [`SequenceBuffer`](crate::net::SequenceBuffer)).
    fn fixed_tick(&self) -> u64;

    /// Fraction `[0, 1)` of the way into the next fixed step, measured at the
    /// moment `on_update`/`on_render` runs for this frame.
    ///
    /// The render framerate rarely lines up with the fixed-update tickrate,
    /// so a value simulated once per tick (a client-predicted local
    /// position, a physics body) sits still for however many rendered frames
    /// land between two ticks unless something accounts for the gap. Scale a
    /// per-tick delta (e.g. a velocity times [`fixed_delta`](Self::fixed_delta))
    /// by this fraction and add it in `on_render` to extrapolate that value
    /// smoothly across those frames, matching the display's own cadence
    /// instead of the simulation's.
    fn fixed_alpha(&self) -> f64;

    /// Instantaneous FPS, measured from the previous frame alone. The window
    /// title shows a smoothed average instead.
    fn fps(&self) -> f64;

    /// Access the networking transport.
    ///
    /// Always returns a valid manager — a zero-cost
    /// [`NoOpNetwork`](crate::net::NoOpNetwork) when networking is disabled — so
    /// game code never needs to branch on whether the net is configured.
    fn network(&mut self) -> &mut dyn NetworkManager;

    /// Replaces the networking transport, dropping (and so disconnecting) the
    /// current one: how a game starts hosting, joins a server, or goes back
    /// offline with a [`NoOpNetwork`](crate::net::NoOpNetwork) after it has
    /// started. A client's announced tickrate is adopted as usual; once the
    /// new transport announces none, the configured tickrate applies again.
    fn set_network(&mut self, network: Box<dyn NetworkManager>);

    /// Renders the game at a fixed resolution, scaled to the window afterwards
    /// without distorting it. It persists until changed again.
    ///
    /// Everything measured in surface pixels follows: `surface_width` and
    /// `surface_height` return the resolution given here, and the mouse
    /// position is in its pixels, however the window is resized.
    ///
    /// `None`, the default, renders straight to the window. So does a resolution
    /// the GPU cannot hold, from the next frame on.
    fn set_internal_resolution(&mut self, resolution: Option<InternalResolution>);

    /// Has every frame wait for the screen's refresh when `on` is set, so that none
    /// shows torn, or else shows each as soon as it is drawn, for the least delay
    /// between the player and the screen. It can change at any time and persists
    /// until changed again; the engine's settings choose the initial state.
    ///
    /// A screen that offers no way to do without it stays in sync, which
    /// [`vsync`](Self::vsync) reports from the next frame on. That is always so in
    /// browsers. [`set_frame_rate_limit`](Self::set_frame_rate_limit) applies either
    /// way.
    fn set_vsync(&mut self, on: bool);

    /// Whether frames wait for the screen's refresh.
    fn vsync(&self) -> bool;

    /// Shows at most `limit` frames a second from the next frame on, or as many as
    /// there can be with `None`, or with a limit that is not above zero. It
    /// persists until changed again; the engine's settings choose the initial one.
    ///
    /// With [`vsync`](Self::vsync) on, the screen paces the frames too, and the
    /// slower of both wins. Does nothing in browsers, which pace every page
    /// themselves.
    fn set_frame_rate_limit(&mut self, limit: Option<f64>);

    /// The most frames shown a second, if there is a limit.
    fn frame_rate_limit(&self) -> Option<f64>;

    /// Keeps the screen from dimming and locking while the game is open in the
    /// foreground, for as long as `on` is set: a phone or tablet left untouched
    /// otherwise darkens and suspends the game, and a browser tab left alone
    /// does the same. Off by default; once turned off, the device dims the
    /// screen as usual again. Does nothing on desktop.
    ///
    /// It does not keep a game running in the background: going there is still
    /// up to the player.
    fn set_keep_screen_on(&mut self, on: bool);

    /// Switches the window between fullscreen and a window while the game
    /// runs. It starts as `window.fullscreen` says.
    ///
    /// A browser lets a page go fullscreen only right after the player clicks,
    /// taps or presses a key, so ask in answer to one: a request made at any
    /// other time is refused, and [`fullscreen`](Self::fullscreen) soon says
    /// so. Does nothing where the game always fills the screen, as on phones.
    fn set_fullscreen(&mut self, on: bool);

    /// Whether the window is fullscreen. While the platform is still answering
    /// a request it says what was asked; then it says what the window really
    /// is, which also follows the player leaving fullscreen some other way,
    /// such as the browser's own key.
    fn fullscreen(&self) -> bool;

    /// Makes pressing `key` close the game, with no binding of the game's own
    /// needed. `None`, the default, leaves every key to the game.
    fn set_exit_key(&mut self, key: Option<KeyCode>);

    /// Width of the rendering surface in pixels.
    fn surface_width(&self) -> u32;

    /// Height of the rendering surface in pixels.
    fn surface_height(&self) -> u32;

    /// Requests a new rendering-surface size in physical pixels.
    ///
    /// Window systems may clamp or ignore the request. The actual applied size
    /// is reported later through [`surface_width`](Self::surface_width) and
    /// [`surface_height`](Self::surface_height). Headless contexts and custom
    /// contexts that do not manage a window may leave the default no-op.
    fn request_surface_size(&mut self, _width: u32, _height: u32) {}

    /// Returns a read-only view of the current input state.
    ///
    /// Use this to query actions, raw keys, and mouse state.
    fn input(&self) -> &dyn InputQuery<A>;

    /// Returns a mutable handle to bind actions to input sources.
    ///
    /// Call this in `on_start` to register your input bindings.
    fn input_mut(&mut self) -> &mut dyn InputBind<A>;

    /// Registers an image for loading and returns the handle to draw it with.
    ///
    /// The handle comes back immediately but the decode and upload happen later
    /// in the frame, since the renderer is not reachable from here. Call this
    /// from `on_start`; a handle is drawable from the frame it was requested in.
    ///
    /// A failed decode is **not** an error: it logs a warning and draws the
    /// missing-texture checkerboard.
    ///
    /// `bytes` is the encoded file, not raw pixels. Prefer `include_bytes!`,
    /// which works identically on desktop, web, and mobile.
    fn load_texture(&mut self, bytes: &[u8]) -> TextureId;

    /// Registers an image using the requested sampling mode.
    ///
    /// The default implementation keeps existing custom contexts compatible
    /// by delegating to [`load_texture`](Self::load_texture). The engine
    /// runtime honours the filter for the uploaded GPU texture.
    fn load_texture_filtered(&mut self, bytes: &[u8], filter: TextureFilter) -> TextureId {
        let _ = filter;
        self.load_texture(bytes)
    }

    /// Reads an image from disk and registers it, as [`load_texture`](Self::load_texture) does.
    ///
    /// `path` is resolved **relative to the process's working directory**, the
    /// same caveat that applies to `config/config.json`. A game that must run
    /// from anywhere should use `include_bytes!` instead. Unavailable on web,
    /// which has no filesystem.
    ///
    /// An unreadable path logs a warning and still yields a handle, drawn as
    /// the checkerboard, so game code never has to unwrap a `None`.
    #[cfg(not(target_arch = "wasm32"))]
    fn load_texture_file(&mut self, path: &str) -> TextureId;

    /// Parses a TrueType or OpenType font and returns the handle to draw text
    /// with.
    ///
    /// A font that fails to parse is **not** an error: it logs a warning and
    /// the handle draws nothing.
    ///
    /// `bytes` is the font file. Prefer `include_bytes!`, which works
    /// identically on desktop, web, and mobile.
    fn load_font(&mut self, bytes: &[u8]) -> FontId;

    /// Registers an audio clip for loading and returns the handle to play it
    /// with.
    ///
    /// The handle comes back immediately but decoding happens later, on a
    /// dedicated thread (native) or through the browser's asynchronous
    /// `decodeAudioData` (web), so a large file never stalls a frame. Call
    /// this from `on_start`: a play issued while the clip is still decoding
    /// starts once it finishes, except a sound effect still waiting a couple
    /// of seconds later, which is dropped. Music waits however long it takes.
    ///
    /// A clip is decoded in full and held as 32-bit float samples — roughly
    /// 20 MB per minute of stereo audio — which suits sound effects and short
    /// loops better than long music tracks.
    ///
    /// A failed decode is **not** an error: it logs a warning and the handle
    /// plays silently forever after.
    ///
    /// `bytes` is the encoded file (WAV or OGG Vorbis), not raw samples.
    /// Prefer `include_bytes!`, which works identically on desktop, web, and
    /// mobile.
    fn load_sound(&mut self, bytes: &[u8]) -> SoundId;

    /// Reads an audio file from disk and registers it, as
    /// [`load_sound`](Self::load_sound) does.
    ///
    /// `path` is resolved **relative to the process's working directory**, the
    /// same caveat that applies to `config/config.json`. A game that must run
    /// from anywhere should use `include_bytes!` instead. Unavailable on web,
    /// which has no filesystem.
    ///
    /// An unreadable path logs a warning and still yields a handle, one that
    /// plays silently, so game code never has to unwrap a `None`.
    #[cfg(not(target_arch = "wasm32"))]
    fn load_sound_file(&mut self, path: &str) -> SoundId;

    /// Sets the background clear colour. It persists across frames until
    /// changed again.
    fn clear_color(&mut self, color: Color);

    /// Sends the 2D draws that follow to `layer`. Every frame starts on
    /// [`Layer::WORLD`].
    ///
    /// Within a layer whatever is drawn last lands on top; between layers their
    /// order decides, however the draws were interleaved.
    fn set_layer(&mut self, layer: Layer);

    /// Sets how the draws that follow, 2D and 3D, combine with what is behind
    /// them. Every frame starts on [`Blend::Alpha`].
    fn set_blend(&mut self, blend: Blend);

    /// Makes the brightest parts of the image glow. It persists across frames
    /// until changed again.
    ///
    /// `None`, the default, costs nothing. While on, the image keeps colours
    /// brighter than white, where the GPU can, so overlapping
    /// [`Blend::Additive`] draws glow more the more light they add.
    fn set_bloom(&mut self, bloom: Option<Bloom>);

    /// Sets where `layer` is seen from. It persists across frames until changed
    /// again, and applies to every draw of the frame on that layer, whether
    /// made before or after. Other layers keep their own cameras, so moving the
    /// world's leaves the interface still.
    ///
    /// `None`, the default, makes the layer the surface itself: coordinates
    /// are pixels, with the origin at the top-left corner.
    ///
    /// [`mouse_position`](InputQuery::mouse_position) is always in surface
    /// pixels; [`Camera2d::screen_to_world`] converts it.
    fn set_camera_2d(&mut self, layer: Layer, camera: Option<Camera2d>);

    /// Sets where the 3D world is seen from. It persists across frames until
    /// changed again, and applies to every 3D draw of the frame, whether made
    /// before or after.
    ///
    /// The default camera sits at the origin looking down `+Z`.
    fn set_camera_3d(&mut self, camera: Camera3d);

    /// Draws a filled triangle.
    ///
    /// - `p1`, `p2`, `p3` — the three vertices, in 2D world units: surface
    ///   pixels (y-down) unless [`set_camera_2d`](Self::set_camera_2d) says otherwise
    /// - `color`          — fill colour
    fn draw_triangle(&mut self, p1: Vec2, p2: Vec2, p3: Vec2, color: Color);

    /// Draws a filled, axis-aligned rectangle.
    ///
    /// - `position` — top-left corner in 2D world units (y-down)
    /// - `size`     — width × height in 2D world units
    /// - `color`    — fill colour
    fn draw_rect(&mut self, position: Vec2, size: Vec2, color: Color);

    /// Draws a texture stretched across an axis-aligned rectangle.
    ///
    /// - `position` — top-left corner in 2D world units (y-down)
    /// - `size`     — width × height in 2D world units
    /// - `texture`  — a handle from [`load_texture`](Self::load_texture)
    ///
    /// The alpha channel is honoured, so a cut-out sprite blends against
    /// whatever was drawn before it. Sprites and solid shapes share one painter
    /// order: whatever is drawn last lands on top.
    fn draw_sprite(&mut self, position: Vec2, size: Vec2, texture: TextureId);

    /// Draws a texture as [`draw_sprite`](Self::draw_sprite) does, multiplying
    /// every sampled texel by `tint`.
    ///
    /// `Color::WHITE` is the no-op tint. Useful for flashing a sprite on damage
    /// or fading one out through the tint's alpha.
    fn draw_sprite_tinted(&mut self, position: Vec2, size: Vec2, texture: TextureId, tint: Color);

    /// Draws every rectangle in `rects`, in order, as
    /// [`draw_rect`](Self::draw_rect) would one by one.
    ///
    /// The fast path for many rectangles: one call for all of them. Filling a
    /// `Vec` the game keeps between frames allocates nothing.
    fn draw_rects(&mut self, rects: &[Rect]) {
        for rect in rects {
            self.draw_rect(rect.position, rect.size, rect.color);
        }
    }

    /// Draws `texture` across every rectangle in `sprites`, in order, as
    /// [`draw_sprite_tinted`](Self::draw_sprite_tinted) would one by one, each
    /// tinted by its own colour.
    ///
    /// The fast path for many sprites sharing one texture.
    fn draw_sprites(&mut self, sprites: &[Rect], texture: TextureId) {
        for sprite in sprites {
            self.draw_sprite_tinted(sprite.position, sprite.size, texture, sprite.color);
        }
    }

    /// Draws `region` of `texture` stretched over the rectangle at `position`
    /// of `size`, multiplying every sampled texel by `tint`, as
    /// [`draw_sprite_tinted`](Self::draw_sprite_tinted) draws the whole
    /// texture: how one image of an atlas or a frame of a spritesheet is drawn.
    ///
    /// No texel from outside the region shows at its edges, at any scale.
    /// Regions of one texture drawn one after another stay in one batch.
    fn draw_sprite_region(
        &mut self,
        position: Vec2,
        size: Vec2,
        texture: TextureId,
        region: TextureRegion,
        tint: Color,
    );

    /// Draws a region of `texture` over each rectangle in `sprites`, in order,
    /// as [`draw_sprite_region`](Self::draw_sprite_region) would one by one,
    /// each tinted by its rectangle's colour.
    ///
    /// The fast path for many images of one atlas, such as the letters of a
    /// bitmap font or the tiles of a map.
    fn draw_sprite_regions(&mut self, sprites: &[(Rect, TextureRegion)], texture: TextureId) {
        for (sprite, region) in sprites {
            self.draw_sprite_region(sprite.position, sprite.size, texture, *region, sprite.color);
        }
    }

    /// Draws `text`, which may span several lines.
    ///
    /// - `font`     — a handle from [`load_font`](Self::load_font)
    /// - `position` — top-left corner of the first line, in 2D world units (y-down)
    /// - `size`     — height of a line, in 2D world units
    ///
    /// Text shares the painter order of its layer with shapes and sprites. It
    /// is rasterised for the zoom its layer's camera has at the time of the
    /// call, so set the camera first.
    fn draw_text(&mut self, font: FontId, text: &str, position: Vec2, size: f32, color: Color);

    /// The width and height [`draw_text`](Self::draw_text) would cover, for
    /// centering or aligning it.
    fn measure_text(&self, font: FontId, text: &str, size: f32) -> Vec2;

    /// Draws a filled triangle in the 3D world.
    ///
    /// - `p1`, `p2`, `p3` — the three vertices, as seen by the camera from
    ///   [`set_camera_3d`](Self::set_camera_3d)
    /// - `color`          — fill colour
    fn draw_triangle_3d(&mut self, p1: Vec3, p2: Vec3, p3: Vec3, color: Color);

    /// Draws a textured triangle in the 3D world.
    ///
    /// - `points`  — the three vertices, as seen by the camera from
    ///   [`set_camera_3d`](Self::set_camera_3d)
    /// - `uvs`     — where each vertex lands on the texture, `(0, 0)` at the
    ///   top-left and `(1, 1)` at the bottom-right
    /// - `texture` — a handle from [`load_texture`](Self::load_texture)
    fn draw_triangle_3d_textured(&mut self, points: [Vec3; 3], uvs: [Vec2; 3], texture: TextureId);

    /// Draws a textured triangle as
    /// [`draw_triangle_3d_textured`](Self::draw_triangle_3d_textured) does,
    /// multiplying every sampled texel by `tint`.
    fn draw_triangle_3d_textured_tinted(&mut self, points: [Vec3; 3], uvs: [Vec2; 3], texture: TextureId, tint: Color);

    /// Plays `sound` once through the [`Sfx`](AudioChannel::Sfx) channel, at
    /// unity volume and pitch. Does not block — see
    /// [`load_sound`](Self::load_sound).
    fn play_sound(&mut self, sound: SoundId);

    /// Plays `sound` as [`play_sound`](Self::play_sound) does, with explicit
    /// `volume` (`0.0` to `1.0`, multiplied with the `Sfx` channel and master
    /// volume) and `pitch` (a playback-rate multiplier — `1.0` is unchanged,
    /// `2.0` is an octave up and twice as fast, `0.5` an octave down and half
    /// as fast).
    ///
    /// Both are clamped: `volume` into `0.0..=1.0` and `pitch` into
    /// [`MIN_PITCH`](crate::audio::MIN_PITCH)`..=`[`MAX_PITCH`](crate::audio::MAX_PITCH).
    fn play_sound_with(&mut self, sound: SoundId, volume: f32, pitch: f32);

    /// Plays `sound` in a loop on the [`Music`](AudioChannel::Music) channel,
    /// cutting whatever is currently playing there.
    fn play_music(&mut self, sound: SoundId);

    /// Plays `sound` on the `Music` channel as [`play_music`](Self::play_music)
    /// does, with explicit [`MusicOptions`] — volume, fade in, and a crossfade
    /// against the outgoing track so switching never leaves a gap of silence.
    fn play_music_with(&mut self, sound: SoundId, options: MusicOptions);

    /// Plays several clips as the layers of one music track, such as a base, a
    /// percussion and a tension layer, each given with the volume it starts
    /// at: they start together on the `Music` channel and stay in step however
    /// long they loop, while [`set_music_layer_volume`](Self::set_music_layer_volume)
    /// raises and lowers each as the game's intensity changes. The layers
    /// should all be the same length.
    ///
    /// Everything else is as [`play_music_with`](Self::play_music_with): the
    /// track replaces what is playing, `options` set its overall volume, fade
    /// in, crossfade and looping, and the music channel and master volumes
    /// apply to every layer. Stopping or switching the music ends all of them.
    fn play_music_layers(&mut self, layers: &[(SoundId, f32)], options: MusicOptions);

    /// Moves layer number `layer` of the music playing, counted in the order
    /// [`play_music_layers`](Self::play_music_layers) was given them, to
    /// `volume` over `fade_seconds`, without a click even at `0.0`. A layer
    /// the music does not have is ignored.
    fn set_music_layer_volume(&mut self, layer: usize, volume: f32, fade_seconds: f32);

    /// Moves the speed the music plays at to `speed` over `fade_seconds`, from
    /// whatever it is, like a record slowed down by hand: `1.0` is as recorded,
    /// below it the music is slower and deeper, above it faster and higher. Every
    /// layer stays in step. It lasts until changed again, through any change of
    /// track, and sounds are not affected.
    fn set_music_speed(&mut self, speed: f32, fade_seconds: f32);

    /// Stops the current music track immediately.
    fn stop_music(&mut self);

    /// Stops the current music track, fading its volume to zero over
    /// `fade_out_seconds` instead of cutting it immediately.
    fn stop_music_fade(&mut self, fade_out_seconds: f32);

    /// The current master volume (`0.0` to `1.0`), applied on top of both
    /// channels.
    fn master_volume(&self) -> f32;

    /// Sets the master volume, clamped into `0.0..=1.0`.
    ///
    /// A volume left changed at the end of a session is written back to
    /// `config/config.json` when the app exits cleanly, so it carries over to
    /// the next run. The web build has no file to write it to.
    fn set_master_volume(&mut self, volume: f32);

    /// The current volume (`0.0` to `1.0`) of `channel`, independent of the
    /// other channel and of the master volume.
    fn channel_volume(&self, channel: AudioChannel) -> f32;

    /// Sets `channel`'s volume, clamped into `0.0..=1.0` and persisted the
    /// same way [`set_master_volume`](Self::set_master_volume) is.
    fn set_channel_volume(&mut self, channel: AudioChannel, volume: f32);

    /// Extracts any pending engine error out of the context.
    fn take_error(&mut self) -> Option<RedixelError>;
}

/// Read-only input queries for the current frame.
pub trait InputQuery<A: InputAction> {
    /// Returns `true` on the exact frame the action's bound input went down.
    fn just_pressed(&self, action: A) -> bool;

    /// Returns `true` every frame the action's bound input is held down.
    fn held(&self, action: A) -> bool;

    /// Returns `true` on the exact frame the action's bound input came up.
    fn just_released(&self, action: A) -> bool;

    /// Returns `true` if the action is down in any capacity.
    fn is_down(&self, action: A) -> bool {
        self.just_pressed(action.clone()) || self.held(action)
    }

    /// Returns `true` if a raw `KeyCode` is currently held, bypassing bindings.
    /// Useful for debug keys or engine-level shortcuts.
    fn key_held(&self, key: KeyCode) -> bool;

    /// Returns `true` if a raw `KeyCode` was just pressed this frame.
    fn key_just_pressed(&self, key: KeyCode) -> bool;

    /// Returns `true` if a raw `KeyCode` was just released this frame.
    fn key_just_released(&self, key: KeyCode) -> bool;

    /// Returns `true` if a raw `MouseButton` is currently held, bypassing bindings.
    fn mouse_held(&self, button: MouseButton) -> bool;

    /// Returns `true` if a raw `MouseButton` was just pressed this frame.
    fn mouse_just_pressed(&self, button: MouseButton) -> bool;

    /// Returns `true` if a raw `MouseButton` was just released this frame.
    fn mouse_just_released(&self, button: MouseButton) -> bool;

    /// Returns the current cursor position in surface pixels. Outside the
    /// surface's bounds when over the bars around an
    /// [`InternalResolution`].
    /// Returns `None` if the cursor is outside the window.
    fn mouse_position(&self) -> Option<Vec2>;

    /// Returns the accumulated mouse scroll delta for the current frame.
    /// `x` represents horizontal scrolling, `y` represents vertical.
    fn scroll_delta(&self) -> Vec2;

    /// Returns every finger on the screen this frame, and those that just left
    /// it, each with its own identity, position and phase. Empty where there is
    /// no touchscreen.
    ///
    /// One finger at a time also acts as the left mouse button: the first to
    /// touch down while no other does, unless [`InputBind::set_mouse_emulation`]
    /// turned that off.
    fn touches(&self) -> &[Touch] {
        &[]
    }
}

/// Mutable binding configuration — call only in `on_start`.
pub trait InputBind<A: InputAction> {
    /// Binds an action to a source (Keyboard Key or Mouse Button).
    /// Multiple sources can share the same action.
    fn bind(&mut self, action: A, source: InputSource);

    /// Removes all bindings for `action`.
    fn unbind(&mut self, action: A);

    /// Removes all bindings entirely.
    fn clear_bindings(&mut self);

    /// Sets whether a finger acts as the left mouse button,
    /// as it does by default, so that games made for the mouse also work by
    /// touch. Unlike bindings, this may change at any time: it applies to the
    /// touches that start afterwards.
    fn set_mouse_emulation(&mut self, _on: bool) {}
}
