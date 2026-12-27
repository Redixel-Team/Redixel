#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use std::{
    num::ParseFloatError,
    sync::{
        Arc, RwLockWriteGuard, mpsc,
        mpsc::{Receiver, Sender},
    },
    time::Duration,
};

#[cfg(not(feature = "audio"))]
use redixel_core::NoOpAudio;
use redixel_core::{
    AudioConfig, AudioManager, Blend, Game, InternalResolution, Layer, RedixelError, TextureId, game::GameContext,
    net::NetworkManager,
};
#[cfg(feature = "net")]
use redixel_net::NetConfig;
use redixel_platform::{ScreenAwake, WindowManager, window::WindowConfig};
use redixel_profile as profile;
use redixel_renderer::{Renderer, RendererConfig};
#[cfg(target_arch = "wasm32")]
use web_time::Instant;
use wgpu_types::AdapterInfo;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    window::{Window, WindowId},
};

use crate::{
    context::{AudioCommand, Context, DrawCommand, SoundRequest, TextureRequest},
    settings::EngineSettings,
    simulation::{SimulationCore, StepFlow},
    text::PAGE_SIZE,
    time::TimeManager,
};

pub const DEFAULT_TICKRATE: f64 = 60.0;

/// [`RuntimeConfig::event_pump_interval`] unless configured: 500 µs on
/// desktop, one event-loop round trip per frame on mobile and the web.
pub const DEFAULT_EVENT_PUMP_INTERVAL: Duration =
    if cfg!(any(target_os = "android", target_os = "ios", target_arch = "wasm32")) {
        Duration::ZERO
    } else {
        Duration::from_micros(500)
    };

/// Whether frames are driven from `about_to_wait` under `ControlFlow::Poll`,
/// several per event-loop iteration, rather than one per `request_redraw`.
/// Never on the web, where the browser schedules frames, nor on Windows, where
/// dragging or resizing the window blocks `about_to_wait` but not redraws.
fn polls(config: &RuntimeConfig) -> bool {
    !cfg!(any(target_arch = "wasm32", target_os = "windows")) && !config.event_pump_interval.is_zero()
}

/// [`RuntimeConfig::avoid_gpu_irq_cpus`] unless configured: on wherever it
/// does anything, which is Linux.
pub const DEFAULT_AVOID_GPU_IRQ_CPUS: bool = cfg!(target_os = "linux");

/// The event a browser game's window receives when the engine stops over a
/// fatal error, its `detail` the message.
pub const FATAL_EVENT: &str = "redixel-fatal";

#[derive(Clone)]
pub struct RuntimeConfig {
    pub window:              WindowConfig,
    pub renderer:            RendererConfig,
    pub audio:               AudioConfig,
    pub target_fps:          f64,
    /// Fixed-update rate in Hz driving `on_fixed_update` (physics/networking).
    pub tickrate:            f64,
    /// How long frames may run back to back before window events are dispatched
    /// again; see [`with_event_pump_interval`](Self::with_event_pump_interval).
    pub event_pump_interval: Duration,
    /// Whether the frame thread is moved off the CPUs that service GPU
    /// interrupts; see [`with_gpu_irq_avoidance`](Self::with_gpu_irq_avoidance).
    pub avoid_gpu_irq_cpus:  bool,
    /// Networking configuration. `None` installs a zero-cost no-op network.
    #[cfg(feature = "net")]
    pub net:                 Option<NetConfig>,
}

impl RuntimeConfig {
    /// A windowed configuration with networking off. Enable it with
    /// `with_net`.
    ///
    /// Always construct through this (or [`headless`](Self::headless)) from
    /// another crate, never with a struct literal: the `net` field only exists
    /// when *this* crate's `net` feature is on, and that feature can be enabled
    /// by any crate in the dependency graph. A caller that spells out every
    /// field compiles only when its own `net` feature happens to agree.
    pub fn windowed(window: WindowConfig, renderer: RendererConfig, target_fps: f64, tickrate: f64) -> Self {
        Self {
            window,
            renderer,
            audio: AudioConfig::default(),
            target_fps,
            tickrate,
            event_pump_interval: DEFAULT_EVENT_PUMP_INTERVAL,
            avoid_gpu_irq_cpus: DEFAULT_AVOID_GPU_IRQ_CPUS,
            #[cfg(feature = "net")]
            net: None,
        }
    }

    /// Lets frames run back to back for up to `interval` before the event loop
    /// dispatches window events again, instead of returning to it after every
    /// frame. Input is then at most `interval` late, and below `1 / interval`
    /// frames per second nothing changes.
    ///
    /// On by default on desktop (500 µs), where an event-loop round trip per
    /// frame costs a dozen system calls; zero, one round trip per frame, on
    /// mobile and the web. Ignored on the web, where the browser drives frames,
    /// and on Windows, where it would freeze the game while its window is
    /// dragged or resized.
    pub fn with_event_pump_interval(mut self, interval: Duration) -> Self {
        self.event_pump_interval = interval;
        self
    }

    /// Moves the frame thread off the CPUs that service GPU interrupts, once,
    /// when the renderer is up (see [`redixel_platform::affinity`]).
    ///
    /// On by default on Linux, the only platform where it does anything.
    pub fn with_gpu_irq_avoidance(mut self, enabled: bool) -> Self {
        self.avoid_gpu_irq_cpus = enabled;
        self
    }

    /// A configuration for a **headless server**: no window, no GPU, just a
    /// fixed-update tick driving simulation. The window/renderer fields are
    /// placeholders never touched by [`HeadlessRuntime`]. `tickrate` follows
    /// the same `config.json` (`engine.tickrate`) fallback as the windowed
    /// path, defaulting to [`DEFAULT_TICKRATE`] when the file or key is
    /// absent. Enable networking with `with_net`.
    pub fn headless() -> Self {
        EngineSettings::load_config_json();

        let tickrate: f64 = EngineSettings::global_read().get_path("engine.tickrate", DEFAULT_TICKRATE);

        Self {
            target_fps: 0.0,
            tickrate,
            #[cfg(feature = "net")]
            net: None,
            window: WindowConfig {
                title:       String::from("redixel-headless"),
                width:       0,
                height:      0,
                fullscreen:  false,
                title_stats: false,
            },
            renderer: RendererConfig::default(),
            audio: AudioConfig::default(),
            event_pump_interval: Duration::ZERO,
            avoid_gpu_irq_cpus: false,
        }
    }

    /// Enables networking on this configuration with the given transport role.
    #[cfg(feature = "net")]
    pub fn with_net(mut self, net: NetConfig) -> Self {
        self.net = Some(net);
        self
    }

    /// Sets the master and per-channel volume the game starts with.
    pub fn with_audio(mut self, audio: AudioConfig) -> Self {
        self.audio = audio;
        self
    }

    /// Builds the network manager described by the config, or a no-op when
    /// networking is disabled (feature off or no [`net`](Self::net) set).
    pub(crate) fn build_network(&self) -> Box<dyn NetworkManager> {
        #[cfg(feature = "net")]
        {
            match &self.net {
                Some(cfg) => redixel_net::build(cfg, self.tickrate),
                None => Box::new(redixel_core::net::NoOpNetwork),
            }
        }
        #[cfg(not(feature = "net"))]
        {
            Box::new(redixel_core::net::NoOpNetwork)
        }
    }

    /// Builds the audio backend described by the config, or a no-op when the
    /// `audio` feature is disabled or the platform's audio output fails to
    /// start.
    pub(crate) fn build_audio(&self) -> Box<dyn AudioManager> {
        #[cfg(feature = "audio")]
        {
            redixel_audio::build(&self.audio)
        }
        #[cfg(not(feature = "audio"))]
        {
            Box::new(NoOpAudio)
        }
    }
}

/// Runs a game **headless** (server mode): no `winit`, no `wgpu`. Drives only
/// `on_start` then a fixed-rate `on_fixed_update` loop (networking + physics),
/// pacing each tick with a sleep to keep CPU/RAM minimal on a VPS. `on_update`
/// and `on_render` never fire.
///
/// The same `Game` implementation runs here and in the windowed [`Runtime`] —
/// only the rendering callbacks are skipped.
#[cfg(not(target_arch = "wasm32"))]
pub struct HeadlessRuntime<G: Game> {
    sim:      SimulationCore<G>,
    tickrate: f64,
}

#[cfg(not(target_arch = "wasm32"))]
impl<G: Game> HeadlessRuntime<G> {
    /// Builds a headless runner from `config`, installing the configured network
    /// transport. A non-positive tickrate falls back to [`DEFAULT_TICKRATE`].
    pub fn new(game: G, config: RuntimeConfig) -> Self {
        let tickrate: f64 = if config.tickrate > 0.0 {
            config.tickrate
        } else {
            DEFAULT_TICKRATE
        };

        let mut time: TimeManager = TimeManager::new();
        time.set_tickrate(tickrate);

        let context: Context<G::Action> = Context::with_network(config.build_network()).with_audio(config.audio);

        Self {
            sim: SimulationCore::new(time, context, game),
            tickrate,
        }
    }

    /// Runs `on_start`, then the fixed-update loop until the game calls
    /// `ctx.exit()`. Blocks the calling thread; returns any fatal game error.
    pub fn run(mut self) -> Result<(), RedixelError> {
        use std::{thread::sleep, time::Instant};

        self.sim.start()?;

        let mut last: Instant = Instant::now();
        log::info!("Headless runtime started at {} Hz.", self.tickrate);

        loop {
            let now: Instant = Instant::now();
            let frame_delta: f64 = now.duration_since(last).as_secs_f64();
            last = now;

            match self.sim.run_fixed_updates(frame_delta) {
                StepFlow::Exit => {
                    log::info!("Headless runtime stopping (game requested shutdown).");
                    return Ok(());
                }
                StepFlow::Fatal(e) => return Err(e),
                StepFlow::Continue => {}
            }

            self.sim.context.reset_frame();

            let tick_dur: Duration = Duration::from_secs_f64(self.sim.time.fixed_delta());
            let work: Duration = Instant::now().duration_since(now);
            if work < tick_dur {
                sleep(tick_dur - work);
            }
        }
    }
}

/// Thin convenience wrapper around [`HeadlessRuntime::new`] + [`HeadlessRuntime::run`].
#[cfg(not(target_arch = "wasm32"))]
pub fn run_headless<G: Game>(game: G, config: RuntimeConfig) -> Result<(), RedixelError> {
    HeadlessRuntime::new(game, config).run()
}

type BridgePayload = Result<(Renderer, WindowManager), RedixelError>;

struct RunningState<G: Game> {
    renderer: Renderer,
    window:   WindowManager,
    awake:    ScreenAwake,
    sim:      SimulationCore<G>,
    audio:    Box<dyn AudioManager>,
}

enum AppState<G: Game> {
    Initializing,
    Loading,
    Running(Box<RunningState<G>>),
}

/// Implements [`ApplicationHandler`] and drives the engine from creation to
/// shutdown. Owns the application state and the async initialisation bridge.
pub struct Runtime<G: Game> {
    state:        AppState<G>,
    pending_game: Option<G>,
    fatal_error:  Option<RedixelError>,
    bridge_tx:    Sender<BridgePayload>,
    bridge_rx:    Receiver<BridgePayload>,
    config:       RuntimeConfig,
    is_suspended: bool,
}

impl<G: Game> Runtime<G> {
    pub fn new(game: G, config: RuntimeConfig) -> Self {
        let (bridge_tx, bridge_rx): (Sender<BridgePayload>, Receiver<BridgePayload>) = mpsc::channel();
        Self {
            state: AppState::Initializing,
            pending_game: Some(game),
            fatal_error: None,
            bridge_tx,
            bridge_rx,
            config,
            is_suspended: false,
        }
    }

    /// Moves the stored fatal error out of the runtime.
    /// Called by `redixel::run_desktop_with` / `run_android_with` after the
    /// event loop returns.
    pub fn take_error(&mut self) -> Option<RedixelError> {
        self.fatal_error.take()
    }

    /// Stops the engine over `error`, logging it first so that no platform
    /// loses it: the browser and iOS never read it back once the loop ends.
    /// In a browser it is also sent to the page, as a `redixel-fatal` event on
    /// the window whose `detail` is the message, for the page to tell a fatal
    /// error from any other line in the console.
    fn abort(&mut self, event_loop: &dyn ActiveEventLoop, error: RedixelError) {
        log::error!("Fatal engine error: {error}");
        #[cfg(target_arch = "wasm32")]
        announce_fatal(&error.to_string());
        self.fatal_error = Some(error);
        event_loop.exit();
    }

    fn transition_to_running(&mut self, mut renderer: Renderer, window: WindowManager) -> Result<(), RedixelError> {
        if self.config.avoid_gpu_irq_cpus {
            match redixel_platform::affinity::keep_current_thread_off_gpu_irq_cpus() {
                Some(cpus) => log::info!("Frame thread kept off GPU interrupt CPUs; running on {cpus:?}."),
                None => log::debug!("GPU interrupt CPU avoidance left the frame thread's affinity unchanged."),
            }
        }

        let mut time: TimeManager = TimeManager::new();
        time.set_tickrate(self.config.tickrate);

        let initial_size: PhysicalSize<u32> = window.surface_size();
        let mut context: Context<G::Action> =
            Context::with_network(self.config.build_network()).with_audio(self.config.audio);
        context.update_state(initial_size.width, initial_size.height);
        context.set_internal_resolution(self.config.renderer.internal_resolution);
        context.set_vsync(renderer.vsync());
        context.set_frame_rate_limit(Some(self.config.target_fps));
        context.fullscreen = self.config.window.fullscreen;

        let game: G = self.pending_game.take().expect("pending_game already consumed");
        let mut sim: SimulationCore<G> = SimulationCore::new(time, context, game);
        sim.start()?;
        sim.context.set_layer(Layer::WORLD);
        sim.context.set_blend(Blend::Alpha);

        Self::upload_textures(&mut renderer, &mut sim.context);
        let mut audio: Box<dyn AudioManager> = self.config.build_audio();
        Self::upload_sounds(audio.as_mut(), &mut sim.context);

        // Last, because opening the audio device on Windows dispatches window
        // messages: a redraw already pending would be consumed there, before
        // there is a state to draw, and no frame would ever request another.
        window.request_redraw();

        self.state = AppState::Running(Box::new(RunningState {
            renderer,
            window,
            awake: ScreenAwake::new(),
            sim,
            audio,
        }));
        Ok(())
    }

    /// Hands every queued image to the renderer.
    ///
    /// A decode failure is logged and dropped rather than propagated: the
    /// handle was already issued to game code, and an unfilled slot draws the
    /// checkerboard. Taking the process down over a bad asset would be a worse
    /// trade than drawing it loudly.
    ///
    /// Called at startup, since `on_start` loads assets before the first frame,
    /// and again each frame before the draw commands dispatch, so a texture
    /// requested in `on_update` is resident by that frame's `on_render`.
    fn upload_textures(renderer: &mut Renderer, context: &mut Context<G::Action>) {
        for request in context.drain_texture_requests() {
            let TextureRequest { id, bytes, filter } = request;

            if let Err(e) = renderer.load_texture_filtered(id, &bytes, filter) {
                log::warn!(
                    "Failed to load texture {}: {e}. Drawing the missing-texture checkerboard.",
                    id.index()
                );
            }
        }
    }

    /// Hands the renderer every atlas page this frame's text added glyphs to.
    fn upload_glyphs(renderer: &mut Renderer, context: &mut Context<G::Action>) {
        context.fonts.upload(|id: TextureId, texels: &[u8]| {
            if let Err(e) = renderer.load_texture_rgba(id, PAGE_SIZE, PAGE_SIZE, texels) {
                log::warn!("Failed to upload font atlas page {}: {e}", id.index());
            }
        });
    }

    /// Hands every queued sound to the audio backend, which decodes it off
    /// this thread.
    ///
    /// Called at the same two points as [`upload_textures`](Self::upload_textures),
    /// so a sound requested in a frame is loading before any play of it issued
    /// in that frame dispatches.
    fn upload_sounds(audio: &mut dyn AudioManager, context: &mut Context<G::Action>) {
        for request in context.drain_sound_requests() {
            let SoundRequest { id, bytes } = request;
            audio.load_clip(id, bytes);
        }
    }

    async fn init_gpu(
        tx: Sender<BridgePayload>,
        window: Arc<dyn Window>,
        window_mgr: WindowManager,
        proxy: EventLoopProxy,
        config: RendererConfig,
    ) {
        let result: Result<(Renderer, WindowManager), RedixelError> =
            Renderer::new(window, config).await.map(|r: Renderer| (r, window_mgr));

        tx.send(result).ok();
        proxy.wake_up();
    }

    fn spawn_gpu_init(&self, event_loop: &dyn ActiveEventLoop, window_mgr: WindowManager) {
        let tx: Sender<BridgePayload> = self.bridge_tx.clone();
        let window: Arc<dyn Window> = window_mgr.window_arc();
        let proxy: EventLoopProxy = event_loop.create_proxy();
        let config: RendererConfig = self.config.renderer.clone();

        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(Self::init_gpu(tx, window, window_mgr, proxy, config));

        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || pollster::block_on(Self::init_gpu(tx, window, window_mgr, proxy, config)));
    }

    fn on_can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        crate::shutdown::running(event_loop.create_proxy());
        match WindowManager::new(event_loop, &self.config.window) {
            Ok(window) => {
                self.spawn_gpu_init(event_loop, window);
                self.state = AppState::Loading;
            }
            Err(e) => self.abort(event_loop, e),
        }
    }

    fn on_proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        let payload: Result<(Renderer, WindowManager), RedixelError> = match self.bridge_rx.try_recv() {
            Ok(p) => p,
            Err(..) => return,
        };

        match payload {
            Ok((renderer, window)) => {
                if let Err(e) = self.transition_to_running(renderer, window) {
                    self.abort(event_loop, e);
                }
            }
            Err(e) => self.abort(event_loop, e),
        }
    }

    /// Releases every input held, because window events are dropped while
    /// suspended and iOS reports no focus loss, then yields the devices.
    fn on_app_suspended(&mut self) {
        if let AppState::Running(state) = &mut self.state {
            state.sim.context.process_input_event(&WindowEvent::Focused(false));
            state.renderer.suspend();
            state.audio.suspend();
        }
    }

    fn on_app_resumed(&mut self, event_loop: &dyn ActiveEventLoop) {
        self.is_suspended = false;

        let result: Result<(), RedixelError> = if let AppState::Running(state) = &mut self.state {
            state.audio.resume();
            state.renderer.resume(&state.window.window_arc())
        } else {
            Ok(())
        };

        if let Err(e) = result {
            self.abort(event_loop, e);
        }
    }

    fn run_frame(&mut self, event_loop: &dyn ActiveEventLoop) {
        let AppState::Running(state) = &mut self.state else {
            return;
        };

        profile::begin_frame();
        profile::phase("input");
        state.sim.context.tick_input();
        if state.sim.context.should_exit() {
            event_loop.exit();
            return;
        }
        state.sim.time.begin_frame();

        let frame_delta: f64 = state.sim.time.delta_time();
        state.sim.context.update_timing(frame_delta, state.sim.time.fps());

        profile::phase("fixed_update");
        match state.sim.run_fixed_updates(frame_delta) {
            StepFlow::Exit => {
                event_loop.exit();
                return;
            }
            StepFlow::Fatal(e) => {
                self.abort(event_loop, e);
                return;
            }
            StepFlow::Continue => {}
        }

        profile::phase("update");
        state.sim.context.set_fixed_alpha(state.sim.time.interpolation_alpha());
        state.sim.game.on_update(&mut state.sim.context);

        if state.sim.context.should_exit() {
            event_loop.exit();
            return;
        }

        profile::phase("render_callback");
        state.sim.game.on_render(&mut state.sim.context);

        profile::phase("resource_upload");
        Self::upload_textures(&mut state.renderer, &mut state.sim.context);
        Self::upload_glyphs(&mut state.renderer, &mut state.sim.context);
        Self::upload_sounds(state.audio.as_mut(), &mut state.sim.context);

        profile::phase("dispatch");
        let resolution: Option<InternalResolution> = state
            .renderer
            .set_internal_resolution(state.sim.context.internal_resolution);
        state.sim.context.set_internal_resolution(resolution);
        state.renderer.set_bloom(state.sim.context.bloom);
        let vsync: bool = state.renderer.set_vsync(state.sim.context.vsync);
        state.sim.context.set_vsync(vsync);
        state.awake.set(event_loop, state.sim.context.keep_screen_on);
        if let Some(on) = state.sim.context.fullscreen_request.take() {
            state.window.set_fullscreen(on);
        }
        state.sim.context.fullscreen = state.window.fullscreen();
        state.renderer.set_camera_3d(state.sim.context.camera_3d);
        state.renderer.take_layers(&mut state.sim.context.layers);
        state.renderer.set_blend(Blend::Alpha);
        for cmd in state.sim.context.drain_commands() {
            match cmd {
                DrawCommand::Blend(blend) => {
                    state.renderer.set_blend(blend);
                }
                DrawCommand::ClearColor(c) => {
                    state.renderer.set_clear_color(c);
                }
                DrawCommand::Triangle3d { p1, p2, p3, color } => {
                    state.renderer.draw_triangle_3d(p1, p2, p3, color);
                }
                DrawCommand::Triangle3dTextured {
                    points,
                    uvs,
                    texture,
                    tint,
                } => {
                    state.renderer.draw_triangle_3d_textured(points, uvs, texture, tint);
                }
            }
        }

        profile::phase("audio");
        for cmd in state.sim.context.drain_audio_commands() {
            match cmd {
                AudioCommand::PlaySound { clip, volume, pitch } => {
                    state.audio.play_sound(clip, volume, pitch);
                }
                AudioCommand::PlayMusic { clip, options } => {
                    state.audio.play_music(clip, options);
                }
                AudioCommand::PlayMusicLayers { layers, options } => {
                    state.audio.play_music_layers(&layers, options);
                }
                AudioCommand::SetMusicLayerVolume { layer, volume, fade } => {
                    state.audio.set_music_layer_volume(layer, volume, fade);
                }
                AudioCommand::SetMusicSpeed { speed, fade } => state.audio.set_music_speed(speed, fade),
                AudioCommand::StopMusic { fade_out } => {
                    state.audio.stop_music(fade_out);
                }
                AudioCommand::SetMasterVolume(volume) => {
                    state.audio.set_master_volume(volume);
                }
                AudioCommand::SetChannelVolume { channel, volume } => {
                    state.audio.set_channel_volume(channel, volume);
                }
            }
        }
        state.audio.update(frame_delta as f32);

        match state.renderer.render(state.sim.time.elapsed_time() as f32) {
            Ok(()) => {}
            Err(RedixelError::SurfaceIgnored) => {}
            Err(RedixelError::SurfaceNeedsReconfiguration) => {
                state.renderer.resize(state.window.surface_size());
            }
            Err(e) => {
                self.abort(event_loop, e);
                return;
            }
        }

        if let Some((width, height)) = state.sim.context.take_surface_size_request()
            && let Some(size) = state.window.request_surface_size(width, height)
        {
            state.renderer.resize(size);
            state.sim.context.update_state(size.width, size.height);
        }

        profile::phase("frame_end");
        state.sim.context.reset_frame();
        let limit: f64 = state.sim.context.frame_rate_limit.unwrap_or(0.0);
        state.sim.time.set_target_fps(limit);
        state.sim.time.end_frame();

        if self.config.window.title_stats {
            state
                .sim
                .time
                .every_seconds(1.0, |fps: f64| state.window.set_title_stats(fps, state.sim.context.rtt_ms()));
        }

        if !polls(&self.config) {
            state.window.request_redraw();
        }

        if profile::end_frame() {
            match profile::finish(profile_meta(&self.config, &state.renderer)) {
                Ok(()) => event_loop.exit(),
                Err(e) => self.abort(event_loop, e),
            }
        }
    }

    fn on_window_event(&mut self, event_loop: &dyn ActiveEventLoop, event: WindowEvent) {
        let AppState::Running(state) = &mut self.state else {
            return;
        };

        if self.is_suspended {
            return;
        }

        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => {
                event_loop.exit();
            }

            WindowEvent::SurfaceResized(size) => {
                state.renderer.resize(size);
                state.sim.context.update_state(size.width, size.height);
            }

            WindowEvent::RedrawRequested => {
                self.run_frame(event_loop);
            }

            ref e => {
                state.sim.context.process_input_event(e);
            }
        }
    }
}

/// What a frame profile needs to say about the run: the application, the GPU, and the
/// pacing settings that decide whether its numbers mean anything.
///
/// `binary` is the executable's name. It is what tells two games apart: `app` comes from
/// `config.json`'s `app.name`, which two games run from the same directory share.
/// Tells the page a browser game runs in that the engine stopped, over the
/// error `message`, through a [`FATAL_EVENT`] on its window.
#[cfg(target_arch = "wasm32")]
pub fn announce_fatal(message: &str) {
    let init: web_sys::CustomEventInit = web_sys::CustomEventInit::new();
    init.set_detail(&wasm_bindgen::JsValue::from_str(message));
    let event: Option<web_sys::CustomEvent> = web_sys::CustomEvent::new_with_event_init_dict(FATAL_EVENT, &init).ok();
    if let (Some(window), Some(event)) = (web_sys::window(), event) {
        let _ = window.dispatch_event(&event);
    }
}

fn profile_meta(config: &RuntimeConfig, renderer: &Renderer) -> serde_json::Value {
    let info: &AdapterInfo = renderer.adapter_info();
    let (width, height): (u32, u32) = renderer.surface_size();
    let driver: String = format!("{} {}", info.driver.trim(), info.driver_info.trim());
    let binary: String = std::env::current_exe()
        .ok()
        .and_then(|path: std::path::PathBuf| {
            path.file_stem()
                .map(|stem: &std::ffi::OsStr| stem.to_string_lossy().into_owned())
        })
        .unwrap_or_default();

    serde_json::json!({
        "app": config.window.title,
        "binary": binary,
        "adapter": {
            "name": info.name,
            "backend": format!("{:?}", info.backend),
            "device_type": format!("{:?}", info.device_type),
            "driver": driver.trim(),
        },
        "present_mode": format!("{:?}", renderer.present_mode()),
        "surface": [width, height],
        "target_fps": config.target_fps,
        "tickrate": config.tickrate,
    })
}

impl<G: Game> Drop for Runtime<G> {
    /// Writes the volumes back to `config/config.json` if the game changed
    /// them during the session, so they carry over to the next run. In a
    /// browser it also lets a page waiting on the engine to stop know it has.
    fn drop(&mut self) {
        if let AppState::Running(state) = &self.state {
            persist_volumes(self.config.audio.clamped(), state.sim.context.volumes());
        }
        #[cfg(target_arch = "wasm32")]
        crate::shutdown::stopped();
    }
}

/// Writes `current` over the `audio` section of the global settings and saves
/// them, unless it equals `initial`, the volumes the session started with.
fn persist_volumes(initial: AudioConfig, current: AudioConfig) {
    if current == initial {
        return;
    }

    let mut settings: RwLockWriteGuard<'static, EngineSettings> = EngineSettings::global_write();
    settings.set_path("audio.master_volume", json_volume(current.master_volume));
    settings.set_path("audio.sfx_volume", json_volume(current.sfx_volume));
    settings.set_path("audio.music_volume", json_volume(current.music_volume));
    drop(settings);

    EngineSettings::save_config_json();
}

/// `volume` as the `f64` with the same shortest decimal form, so `0.4` is
/// written as `0.4` rather than as the `0.4000000059604645` a plain widening
/// cast produces.
fn json_volume(volume: f32) -> f64 {
    volume
        .to_string()
        .parse()
        .unwrap_or_else(|_: ParseFloatError| f64::from(volume))
}

impl<G: Game> ApplicationHandler for Runtime<G> {
    fn can_create_surfaces(&mut self, event_loop: &dyn ActiveEventLoop) {
        match &mut self.state {
            AppState::Initializing => {
                log::info!("OS requested a surface. Initializing graphics bridge...");
                self.on_can_create_surfaces(event_loop);
            }
            AppState::Loading => {
                log::debug!("OS requested a surface, but ignored (waiting for GPU init).");
            }
            AppState::Running(..) => {
                log::info!("App Resumed. Waking up engine and reconstructing GPU surface.");
                self.on_app_resumed(event_loop);
            }
        }
    }

    fn suspended(&mut self, _event_loop: &dyn ActiveEventLoop) {
        log::info!("OS requested suspension. Halting engine updates.");
        self.is_suspended = true;

        match self.state {
            AppState::Initializing | AppState::Loading => {
                log::debug!("Backgrounded before initialization completed.");
            }
            AppState::Running(..) => {
                log::info!("Dropping active GPU surface to comply with OS background limits.");
                self.on_app_suspended();
            }
        }
    }

    fn proxy_wake_up(&mut self, event_loop: &dyn ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        if crate::shutdown::requested() {
            event_loop.exit();
            return;
        }
        if matches!(self.state, AppState::Loading) {
            log::info!("GPU Initialization completed asynchronously. Transitioning to Running state.");
            self.on_proxy_wake_up(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &dyn ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        self.on_window_event(event_loop, event);
    }

    /// When `polls`, renders frames back to back until the configured
    /// interval has passed, then lets the event loop dispatch window events
    /// again. A frame longer than the interval still gets one dispatch per
    /// frame.
    ///
    /// Otherwise each frame asks for the next, and on Windows a request can be
    /// lost while something else dispatches window messages, leaving the window
    /// blank until it is resized. Asking again here costs nothing, since
    /// requests made before the next redraw add up to one.
    fn about_to_wait(&mut self, event_loop: &dyn ActiveEventLoop) {
        if !polls(&self.config) {
            if cfg!(target_os = "windows")
                && let AppState::Running(state) = &self.state
            {
                state.window.request_redraw();
            }
            return;
        }

        event_loop.set_control_flow(ControlFlow::Poll);
        let started: Instant = Instant::now();

        while !self.is_suspended && !event_loop.exiting() && matches!(self.state, AppState::Running(..)) {
            self.run_frame(event_loop);
            if started.elapsed() >= self.config.event_pump_interval {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mpsc::TryRecvError;
    use redixel_core::{
        AudioChannel, GameContext, KeyCode, MusicOptions, Rect, SoundId, TextureFilter, TextureId, TextureRegion,
        audio::MIN_PITCH,
    };
    use redixel_math::{Color, Vec2};
    use redixel_renderer::QuadInstance;

    use super::*;
    use crate::context::{SoundRequest, TextureRequest};

    struct Dummy;
    impl Game for Dummy {
        type Action = ();
        fn on_start(&mut self, _ctx: &mut dyn GameContext<()>) {}
        fn on_update(&mut self, _ctx: &mut dyn GameContext<()>) {}
        fn on_render(&mut self, _ctx: &mut dyn GameContext<()>) {}
    }

    fn mock_config() -> RuntimeConfig {
        RuntimeConfig::windowed(
            WindowConfig {
                width:       800,
                height:      600,
                fullscreen:  false,
                title_stats: false,
                title:       String::from("TEST_TITLE"),
            },
            RendererConfig::default(),
            60.0,
            60.0,
        )
    }

    #[test]
    fn initial_state_is_initializing() {
        let rt: Runtime<Dummy> = Runtime::new(Dummy, mock_config());
        assert!(matches!(rt.state, AppState::Initializing));
        assert!(rt.fatal_error.is_none());
        assert!(rt.pending_game.is_some());
    }

    #[test]
    fn bridge_channel_is_open() {
        let rt: Runtime<Dummy> = Runtime::new(Dummy, mock_config());
        rt.bridge_tx
            .send(Err(RedixelError::Dummy))
            .expect("channel must be open at construction");
        assert!(rt.bridge_rx.try_recv().is_ok());
    }

    #[test]
    fn bridge_delivers_error_correctly() {
        let rt: Runtime<Dummy> = Runtime::new(Dummy, mock_config());
        rt.bridge_tx.send(Err(RedixelError::Dummy)).unwrap();
        let received: Result<BridgePayload, TryRecvError> = rt.bridge_rx.try_recv();
        assert!(matches!(received.unwrap(), Err(RedixelError::Dummy)));
    }

    #[test]
    fn take_error_moves_and_clears() {
        let mut rt: Runtime<Dummy> = Runtime::new(Dummy, mock_config());
        rt.fatal_error = Some(RedixelError::Dummy);
        assert!(matches!(rt.take_error(), Some(RedixelError::Dummy)));
        assert!(rt.fatal_error.is_none());
    }

    #[test]
    fn context_2d_draws_fill_the_batch_not_the_queue() {
        let mut ctx: Context<()> = Context::new();
        ctx.draw_rect(Vec2::new(0.0, 0.0), Vec2::new(100.0, 50.0), Color::RED);
        ctx.draw_rect(Vec2::new(10.0, 10.0), Vec2::new(20.0, 20.0), Color::BLUE);
        ctx.draw_triangle(Vec2::ZERO, Vec2::X, Vec2::Y, Color::WHITE);

        assert!(ctx.commands.is_empty());
        assert_eq!(ctx.layers.batch().quad_count(), 2);

        ctx.reset_frame();
        assert!(ctx.layers.batch().is_empty(), "a headless tick must not let the 2D batch grow");
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes: Vec<u8> = Vec::new();
        image::RgbaImage::new(width, height)
            .write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn a_region_draws_the_uvs_of_its_pixels_in_its_texture() {
        let mut ctx: Context<()> = Context::new();
        let sheet: TextureId = ctx.load_texture(&png(64, 32));
        let frames: Vec<TextureRegion> = TextureRegion::grid(TextureRegion::new(0, 0, 16, 16), 4, 2);
        ctx.draw_sprite_region(Vec2::ZERO, Vec2::splat(32.0), sheet, frames[5], Color::WHITE);

        let quad: QuadInstance = ctx.layers.batch().quads()[0];
        let expected: QuadInstance =
            QuadInstance::new(Vec2::ZERO, Vec2::splat(32.0), Color::WHITE, [0.25, 0.5], [0.5, 1.0]);
        assert_eq!(quad, expected);
    }

    #[test]
    fn many_regions_queue_what_single_draws_would() {
        let mut one_by_one: Context<()> = Context::new();
        let mut at_once: Context<()> = Context::new();
        let sheet: TextureId = one_by_one.load_texture(&png(30, 10));
        at_once.load_texture(&png(30, 10));
        let sprites: Vec<(Rect, TextureRegion)> = TextureRegion::grid(TextureRegion::new(0, 0, 10, 10), 3, 1)
            .into_iter()
            .enumerate()
            .map(|(i, region): (usize, TextureRegion)| {
                (
                    Rect::new(Vec2::new(i as f32 * 12.0, 0.0), Vec2::splat(10.0), Color::RED),
                    region,
                )
            })
            .collect();
        for (sprite, region) in &sprites {
            one_by_one.draw_sprite_region(sprite.position, sprite.size, sheet, *region, sprite.color);
        }
        at_once.draw_sprite_regions(&sprites, sheet);
        assert_eq!(one_by_one.layers.batch().quads(), at_once.layers.batch().quads());
        assert_eq!(at_once.layers.batch().quad_count(), 3);
    }

    #[test]
    fn a_region_of_an_unreadable_texture_draws_the_whole_of_it() {
        let mut ctx: Context<()> = Context::new();
        let broken: TextureId = ctx.load_texture(b"not an image");
        ctx.draw_sprite_region(Vec2::ZERO, Vec2::ONE, broken, TextureRegion::new(4, 4, 2, 2), Color::WHITE);
        let quad: QuadInstance = ctx.layers.batch().quads()[0];
        assert_eq!((quad.uv_min, quad.uv_max), ([0, 0], [u16::MAX; 2]));
    }

    #[test]
    fn context_clear_color_deduplicates() {
        let mut ctx: Context<()> = Context::new();

        ctx.clear_color(Color::RED);
        ctx.clear_color(Color::BLUE);

        let clears: Vec<&DrawCommand> = ctx
            .commands
            .iter()
            .filter(|c: &&DrawCommand| matches!(c, DrawCommand::ClearColor(..)))
            .collect();

        assert_eq!(clears.len(), 1);
    }

    #[test]
    fn context_exit_flag_roundtrip() {
        let mut ctx: Context<()> = Context::new();
        assert!(!ctx.should_exit());
        ctx.exit();
        assert!(ctx.should_exit());
        ctx.reset_frame();
        assert!(!ctx.should_exit());
    }

    #[test]
    fn keeping_the_screen_on_starts_off_and_lasts_until_turned_off() {
        let mut ctx: Context<()> = Context::new();
        assert!(!ctx.keep_screen_on);
        ctx.set_keep_screen_on(true);
        ctx.reset_frame();
        assert!(ctx.keep_screen_on);
        ctx.set_keep_screen_on(false);
        assert!(!ctx.keep_screen_on);
    }

    fn key(ctx: &mut Context<()>, key: KeyCode, pressed: bool) {
        use winit::{
            event::{ElementState, KeyEvent},
            keyboard::{Key, KeyLocation, NativeKey, PhysicalKey},
        };

        ctx.process_input_event(&WindowEvent::KeyboardInput {
            device_id:    None,
            is_synthetic: false,
            event:        KeyEvent {
                physical_key:            PhysicalKey::Code(key),
                logical_key:             Key::Unidentified(NativeKey::Unidentified),
                text:                    None,
                text_with_all_modifiers: None,
                location:                KeyLocation::Standard,
                state:                   if pressed {
                    ElementState::Pressed
                } else {
                    ElementState::Released
                },
                repeat:                  false,
                key_without_modifiers:   Key::Unidentified(NativeKey::Unidentified),
            },
        });
        ctx.tick_input();
    }

    #[test]
    fn the_exit_key_closes_the_game_only_once_one_is_set_and_only_that_one() {
        let mut ctx: Context<()> = Context::new();
        key(&mut ctx, KeyCode::Escape, true);
        assert!(!ctx.should_exit());

        ctx.set_exit_key(Some(KeyCode::KeyQ));
        key(&mut ctx, KeyCode::KeyW, true);
        assert!(!ctx.should_exit());
        key(&mut ctx, KeyCode::KeyQ, true);
        assert!(ctx.should_exit());

        ctx.reset_frame();
        ctx.set_exit_key(None);
        key(&mut ctx, KeyCode::KeyQ, false);
        key(&mut ctx, KeyCode::KeyQ, true);
        assert!(ctx.input().key_just_pressed(KeyCode::KeyQ));
        assert!(!ctx.should_exit());
    }

    #[test]
    fn asking_for_fullscreen_says_so_at_once_and_is_handed_to_the_window_once() {
        let mut ctx: Context<()> = Context::new();
        assert!(!ctx.fullscreen());
        ctx.set_fullscreen(true);
        assert!(ctx.fullscreen());
        assert_eq!(ctx.fullscreen_request.take(), Some(true));
        assert_eq!(ctx.fullscreen_request, None);
    }

    #[test]
    fn vsync_starts_on_and_lasts_until_changed() {
        let mut ctx: Context<()> = Context::new();
        assert!(ctx.vsync());
        ctx.set_vsync(false);
        ctx.reset_frame();
        assert!(!ctx.vsync());
        ctx.set_vsync(true);
        assert!(ctx.vsync());
    }

    #[test]
    fn a_frame_rate_limit_lasts_until_changed_and_none_below_zero_counts() {
        let mut ctx: Context<()> = Context::new();
        assert_eq!(ctx.frame_rate_limit(), None);
        ctx.set_frame_rate_limit(Some(144.0));
        ctx.reset_frame();
        assert_eq!(ctx.frame_rate_limit(), Some(144.0));
        for none in [None, Some(0.0), Some(-60.0), Some(f64::NAN)] {
            ctx.set_frame_rate_limit(Some(60.0));
            ctx.set_frame_rate_limit(none);
            assert_eq!(ctx.frame_rate_limit(), None);
        }
    }

    #[test]
    fn context_timing_update() {
        let mut ctx: Context<()> = Context::new();
        ctx.update_timing(0.016, 62.5);
        assert!((ctx.delta_time() - 0.016).abs() < 1e-9);
        assert!((ctx.fps() - 62.5).abs() < 1e-9);
    }

    #[test]
    fn surface_size_request_keeps_the_latest_valid_size_and_drains_once() {
        let mut ctx: Context<()> = Context::new();

        ctx.request_surface_size(960, 540);
        ctx.request_surface_size(0, 720);
        ctx.request_surface_size(1920, 1080);

        assert_eq!(ctx.take_surface_size_request(), Some((1920, 1080)));
        assert_eq!(ctx.take_surface_size_request(), None);
    }

    #[test]
    fn reset_frame_discards_an_unhandled_surface_size_request() {
        let mut ctx: Context<()> = Context::new();
        ctx.request_surface_size(1280, 720);

        ctx.reset_frame();

        assert_eq!(ctx.take_surface_size_request(), None);
    }

    #[test]
    fn load_texture_assigns_sequential_ids() {
        let mut ctx: Context<()> = Context::new();

        let first: TextureId = ctx.load_texture(b"first");
        let second: TextureId = ctx.load_texture(b"second");
        let third: TextureId = ctx.load_texture(b"third");

        assert_eq!(
            [first.index(), second.index(), third.index()],
            [0, 1, 2],
            "the renderer indexes its slots by id, so they must stay dense and ordered"
        );
    }

    #[test]
    fn load_texture_queues_the_bytes_against_its_id() {
        let mut ctx: Context<()> = Context::new();
        let id: TextureId = ctx.load_texture(b"png bytes");

        let requests: Vec<TextureRequest> = ctx.drain_texture_requests().collect();

        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].id, id);
        assert_eq!(requests[0].bytes, b"png bytes");
        assert_eq!(requests[0].filter, TextureFilter::Nearest);
    }

    #[test]
    fn filtered_texture_request_keeps_its_sampling_mode() {
        let mut ctx: Context<()> = Context::new();
        let id: TextureId = ctx.load_texture_filtered(b"smooth png", TextureFilter::Linear);

        let requests: Vec<TextureRequest> = ctx.drain_texture_requests().collect();

        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].id, id);
        assert_eq!(requests[0].bytes, b"smooth png");
        assert_eq!(requests[0].filter, TextureFilter::Linear);
    }

    #[test]
    fn texture_requests_drain_once() {
        let mut ctx: Context<()> = Context::new();
        ctx.load_texture(b"first");
        ctx.load_texture(b"second");

        assert_eq!(ctx.drain_texture_requests().count(), 2);
        assert_eq!(
            ctx.drain_texture_requests().count(),
            0,
            "a second drain would re-upload textures that are already resident"
        );
    }

    #[test]
    fn reset_frame_clears_texture_requests() {
        let mut ctx: Context<()> = Context::new();
        ctx.load_texture(b"never drained");

        ctx.reset_frame();

        assert_eq!(
            ctx.drain_texture_requests().count(),
            0,
            "headless never drains the queue; without this it grows forever"
        );
    }

    #[test]
    fn ids_keep_climbing_across_frames() {
        let mut ctx: Context<()> = Context::new();
        ctx.load_texture(b"first");
        ctx.reset_frame();

        let later: TextureId = ctx.load_texture(b"second");

        assert_eq!(later.index(), 1, "reusing an id would alias two images");
    }

    #[test]
    fn draw_sprite_defaults_to_an_untinted_white() {
        let mut ctx: Context<()> = Context::new();
        let id: TextureId = ctx.load_texture(b"png bytes");
        ctx.draw_sprite(Vec2::ZERO, Vec2::ONE, id);

        assert_eq!(
            ctx.layers.batch().quads()[0].color,
            [u16::MAX; 4],
            "the default tint leaves the image untouched"
        );
    }

    #[test]
    fn load_sound_assigns_sequential_ids_and_queues_the_bytes() {
        let mut ctx: Context<()> = Context::new();

        let first: SoundId = ctx.load_sound(b"first");
        let second: SoundId = ctx.load_sound(b"second");

        assert_eq!([first.index(), second.index()], [0, 1]);

        let requests: Vec<SoundRequest> = ctx.drain_sound_requests().collect();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].id, first);
        assert_eq!(requests[0].bytes, b"first");
        assert_eq!(requests[1].bytes, b"second");
    }

    #[test]
    fn play_sound_defaults_to_unity_volume_and_pitch() {
        let mut ctx: Context<()> = Context::new();
        let id: SoundId = ctx.load_sound(b"sfx");

        ctx.play_sound(id);

        let drained: Vec<AudioCommand> = ctx.drain_audio_commands().collect();
        match drained.as_slice() {
            [AudioCommand::PlaySound { clip, volume, pitch }] => {
                assert_eq!(*clip, id);
                assert_eq!(*volume, 1.0);
                assert_eq!(*pitch, 1.0);
            }
            other => panic!("expected a single PlaySound command, got {other:?}"),
        }
    }

    #[test]
    fn play_music_defaults_loop_with_no_fade() {
        let mut ctx: Context<()> = Context::new();
        let id: SoundId = ctx.load_sound(b"music");

        ctx.play_music(id);

        let drained: Vec<AudioCommand> = ctx.drain_audio_commands().collect();
        match drained.as_slice() {
            [AudioCommand::PlayMusic { clip, options }] => {
                assert_eq!(*clip, id);
                assert_eq!(*options, MusicOptions::default());
            }
            other => panic!("expected a single PlayMusic command, got {other:?}"),
        }
    }

    #[test]
    fn stop_music_fade_carries_its_duration() {
        let mut ctx: Context<()> = Context::new();
        ctx.stop_music_fade(2.5);

        let drained: Vec<AudioCommand> = ctx.drain_audio_commands().collect();
        assert!(matches!(drained.as_slice(), [AudioCommand::StopMusic { fade_out }] if *fade_out == 2.5));
    }

    #[test]
    fn music_layers_queue_their_clips_and_volumes_clamped_in_order() {
        let mut ctx: Context<()> = Context::new();
        let (base, drums): (SoundId, SoundId) = (ctx.load_sound(&[1]), ctx.load_sound(&[2]));
        ctx.play_music_layers(&[(base, 1.0), (drums, 3.0)], MusicOptions::default());
        ctx.set_music_layer_volume(1, -1.0, -2.0);

        let drained: Vec<AudioCommand> = ctx.drain_audio_commands().collect();
        match drained.as_slice() {
            [
                AudioCommand::PlayMusicLayers { layers, options },
                AudioCommand::SetMusicLayerVolume { layer, volume, fade },
            ] => {
                assert_eq!(layers, &[(base, 1.0), (drums, 1.0)]);
                assert_eq!(*options, MusicOptions::default());
                assert_eq!((*layer, *volume, *fade), (1, 0.0, 0.0));
            }
            other => panic!("expected the layers then a layer volume, got {other:?}"),
        }
    }

    #[test]
    fn volume_setters_update_the_getters_and_queue_a_command() {
        let mut ctx: Context<()> = Context::new();

        ctx.set_master_volume(0.4);
        ctx.set_channel_volume(AudioChannel::Sfx, 0.6);
        ctx.set_channel_volume(AudioChannel::Music, 0.2);

        assert_eq!(ctx.master_volume(), 0.4);
        assert_eq!(ctx.channel_volume(AudioChannel::Sfx), 0.6);
        assert_eq!(ctx.channel_volume(AudioChannel::Music), 0.2);
        assert_eq!(ctx.drain_audio_commands().count(), 3);
    }

    #[test]
    fn audio_values_are_clamped_before_they_are_queued() {
        let mut ctx: Context<()> = Context::new();
        let id: SoundId = ctx.load_sound(b"sfx");

        ctx.set_master_volume(f32::NAN);
        ctx.play_sound_with(id, 4.0, -1.0);

        let drained: Vec<AudioCommand> = ctx.drain_audio_commands().collect();
        match drained.as_slice() {
            [
                AudioCommand::SetMasterVolume(master),
                AudioCommand::PlaySound { volume, pitch, .. },
            ] => {
                assert_eq!(*master, 0.0);
                assert_eq!(*volume, 1.0);
                assert_eq!(*pitch, MIN_PITCH);
            }
            other => panic!("expected a volume change then a play, got {other:?}"),
        }
        assert_eq!(ctx.master_volume(), 0.0);
    }

    #[test]
    fn a_music_speed_is_clamped_to_one_that_still_advances() {
        let mut ctx: Context<()> = Context::new();
        ctx.set_music_speed(0.0, -1.0);
        ctx.set_music_speed(f32::NAN, 0.5);

        let drained: Vec<AudioCommand> = ctx.drain_audio_commands().collect();
        match drained.as_slice() {
            [
                AudioCommand::SetMusicSpeed { speed: slowest, fade },
                AudioCommand::SetMusicSpeed { speed: usual, .. },
            ] => assert_eq!((*slowest, *fade, *usual), (MIN_PITCH, 0.0, 1.0)),
            other => panic!("expected two changes of speed, got {other:?}"),
        }
    }

    #[test]
    fn with_audio_starts_from_the_clamped_volumes() {
        let ctx: Context<()> = Context::new().with_audio(AudioConfig {
            master_volume: 0.5,
            sfx_volume:    2.0,
            music_volume:  0.25,
        });

        assert_eq!(ctx.master_volume(), 0.5);
        assert_eq!(ctx.channel_volume(AudioChannel::Sfx), 1.0);
        assert_eq!(ctx.channel_volume(AudioChannel::Music), 0.25);
    }

    #[test]
    fn json_volume_keeps_the_shortest_decimal_form() {
        assert_eq!(serde_json::to_string(&json_volume(0.4)).unwrap(), "0.4");
        assert_eq!(serde_json::to_string(&json_volume(1.0)).unwrap(), "1.0");
    }

    #[test]
    fn reset_frame_clears_audio_queues_too() {
        let mut ctx: Context<()> = Context::new();
        let id: SoundId = ctx.load_sound(b"never drained");
        ctx.play_sound(id);

        ctx.reset_frame();

        assert_eq!(
            ctx.drain_sound_requests().count(),
            0,
            "headless never drains sound requests either; without this it grows forever"
        );
        assert_eq!(ctx.drain_audio_commands().count(), 0);
    }
}
