use std::{collections::HashMap, io::Cursor};

use redixel_core::{
    Blend, Bloom, FontId, InternalResolution, Layer, Rect, RedixelError, TextureFilter, TextureId, TextureRegion,
    audio::{AudioChannel, AudioConfig, MusicOptions, SoundId, clamp_fade, clamp_pitch, clamp_volume},
    camera::{Camera2d, Camera3d},
    game::{GameContext, InputBind, InputQuery},
    input::{InputAction, KeyCode},
    net::{NetworkManager, NoOpNetwork},
};
use redixel_math::{Color, Vec2, Vec3};
use redixel_platform::InputManager;
use redixel_renderer::Layers;

use crate::text::{Fonts, Text};

/// A draw command buffered during `on_render` and flushed by the runtime.
///
/// 2D shapes and sprites are not commands: they go straight into the context's
/// 2D layers, in the form the renderer draws them.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum DrawCommand {
    ClearColor(Color),
    /// How the 3D draws that follow blend. 2D draws carry their own.
    Blend(Blend),
    Triangle3d {
        p1:    Vec3,
        p2:    Vec3,
        p3:    Vec3,
        color: Color,
    },
    Triangle3dTextured {
        points:  [Vec3; 3],
        uvs:     [Vec2; 3],
        texture: TextureId,
        tint:    Color,
    },
}

/// An image the game asked to load, waiting for the runtime to hand it to the
/// renderer.
///
/// The bytes are owned because the request outlives the call that made it:
/// game code may pass a temporary, and the upload happens later in the frame.
#[derive(Debug, Clone)]
pub struct TextureRequest {
    pub id:     TextureId,
    pub bytes:  Vec<u8>,
    pub filter: TextureFilter,
}

/// An audio command buffered by `GameContext` and flushed by the runtime, its
/// volumes, pitch and fades already clamped.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum AudioCommand {
    PlaySound {
        clip:   SoundId,
        volume: f32,
        pitch:  f32,
    },
    PlayMusic {
        clip:    SoundId,
        options: MusicOptions,
    },
    PlayMusicLayers {
        layers:  Vec<(SoundId, f32)>,
        options: MusicOptions,
    },
    SetMusicLayerVolume {
        layer:  usize,
        volume: f32,
        fade:   f32,
    },
    SetMusicSpeed {
        speed: f32,
        fade:  f32,
    },
    StopMusic {
        fade_out: f32,
    },
    SetMasterVolume(f32),
    SetChannelVolume {
        channel: AudioChannel,
        volume:  f32,
    },
}

/// An audio clip the game asked to load, waiting for the runtime to hand it
/// to the audio backend.
///
/// The bytes are owned for the same reason [`TextureRequest`]'s are: the
/// request outlives the call that made it.
#[derive(Debug, Clone)]
pub struct SoundRequest {
    pub id:    SoundId,
    pub bytes: Vec<u8>,
}

/// Concrete engine context passed to [`Game`](redixel_core::Game) callbacks each frame.
///
/// Implements [`GameContext`] and is passed as `&mut dyn GameContext` to keep
/// `redixel-core` free of any dependency on `redixel-runtime`.
///
/// Timing fields are updated by the runtime before each `on_update`.
/// Draw commands are accumulated during `on_render` and drained after; 2D draws
/// fill layers the runtime hands over to the renderer instead, with no copy.
pub struct Context<A: InputAction> {
    should_exit: bool,
    error: Option<RedixelError>,
    delta_time: f64,
    elapsed_time: f64,
    fps: f64,
    fixed_delta: f64,
    fixed_tick: u64,
    fixed_alpha: f64,
    surface_width: u32,
    surface_height: u32,
    surface_size_request: Option<(u32, u32)>,
    next_texture_id: u32,
    texture_sizes: HashMap<TextureId, (u32, u32)>,
    next_sound_id: u32,
    volumes: AudioConfig,
    pub(crate) internal_resolution: Option<InternalResolution>,
    pub(crate) bloom: Option<Bloom>,
    pub(crate) keep_screen_on: bool,
    pub(crate) vsync: bool,
    pub(crate) frame_rate_limit: Option<f64>,
    pub(crate) fullscreen: bool,
    pub(crate) fullscreen_request: Option<bool>,
    exit_key: Option<KeyCode>,
    pub(crate) camera_3d: Camera3d,
    pub(crate) input: InputManager<A>,
    pub(crate) commands: Vec<DrawCommand>,
    pub(crate) layers: Layers,
    pub(crate) fonts: Fonts,
    pub(crate) texture_requests: Vec<TextureRequest>,
    pub(crate) audio_commands: Vec<AudioCommand>,
    pub(crate) sound_requests: Vec<SoundRequest>,
    pub(crate) network: Box<dyn NetworkManager>,
}

impl<A: InputAction> Context<A> {
    pub fn new() -> Self {
        Self::with_network(Box::new(NoOpNetwork))
    }

    /// Builds a context driving the given transport. The runtime installs the
    /// real backend here; offline games get a [`NoOpNetwork`] via [`new`](Self::new).
    pub fn with_network(network: Box<dyn NetworkManager>) -> Self {
        Self {
            should_exit: false,
            error: None,
            delta_time: 0.0,
            elapsed_time: 0.0,
            fps: 0.0,
            fixed_delta: 0.0,
            fixed_tick: 0,
            fixed_alpha: 0.0,
            surface_width: 0,
            surface_height: 0,
            surface_size_request: None,
            next_texture_id: 0,
            texture_sizes: HashMap::new(),
            next_sound_id: 0,
            volumes: AudioConfig::default(),
            internal_resolution: None,
            bloom: None,
            keep_screen_on: false,
            vsync: true,
            frame_rate_limit: None,
            fullscreen: false,
            fullscreen_request: None,
            exit_key: None,
            camera_3d: Camera3d::default(),
            input: InputManager::new(),
            commands: Vec::with_capacity(1024),
            layers: Layers::default(),
            fonts: Fonts::default(),
            texture_requests: Vec::new(),
            audio_commands: Vec::new(),
            sound_requests: Vec::new(),
            network,
        }
    }

    /// Starts the context at `volumes`, clamped, so `master_volume` and
    /// `channel_volume` read the configured values before the game sets any.
    pub fn with_audio(mut self, volumes: AudioConfig) -> Self {
        self.volumes = volumes.clamped();
        self
    }

    /// The master and channel volumes as the game last set them.
    pub(crate) fn volumes(&self) -> AudioConfig {
        self.volumes
    }

    /// Reserves a handle with nothing queued against it, which is what a load
    /// that failed before producing bytes needs.
    ///
    /// Ids are sequential and never reused, so the renderer indexes its slots
    /// by id directly, and an unfilled slot draws the checkerboard.
    fn reserve_texture_id(&mut self) -> TextureId {
        let id: TextureId = TextureId::new(self.next_texture_id);
        self.next_texture_id += 1;
        id
    }

    /// Where `region` lies in `texture`, as UV coordinates. A texture whose size
    /// is unknown, because it could not be read, draws whole: it shows as the
    /// missing-texture checkerboard anyway.
    fn region_uv(&self, texture: TextureId, region: TextureRegion) -> ([f32; 2], [f32; 2]) {
        match self.texture_sizes.get(&texture) {
            Some(&(width, height)) => region.uv(width, height),
            None => ([0.0, 0.0], [1.0, 1.0]),
        }
    }

    /// Reserves the next handle and queues `bytes` for the runtime to upload.
    fn queue_texture(&mut self, bytes: Vec<u8>, filter: TextureFilter) -> TextureId {
        let id: TextureId = self.reserve_texture_id();
        if let Some(size) = image_size(&bytes) {
            self.texture_sizes.insert(id, size);
        }

        self.texture_requests.push(TextureRequest { id, bytes, filter });
        id
    }

    /// Reserves a sound handle with nothing queued against it, mirroring
    /// [`reserve_texture_id`](Self::reserve_texture_id) for the same reason:
    /// a load that failed before producing bytes still needs a valid handle.
    fn reserve_sound_id(&mut self) -> SoundId {
        let id: SoundId = SoundId::new(self.next_sound_id);
        self.next_sound_id += 1;
        id
    }

    /// Reserves the next sound handle and queues `bytes` for the runtime to
    /// hand to the audio backend.
    fn queue_sound(&mut self, bytes: Vec<u8>) -> SoundId {
        let id: SoundId = self.reserve_sound_id();

        self.sound_requests.push(SoundRequest { id, bytes });
        id
    }

    /// Updates per-frame timing values. Called before `on_update`.
    pub(crate) fn update_timing(&mut self, delta_time: f64, fps: f64) {
        self.delta_time = delta_time;
        self.fps = fps;
    }

    /// Publishes the wall clock the renderer also feeds the shader. Called once
    /// per frame, before any game callback runs.
    pub(crate) fn set_elapsed(&mut self, elapsed_time: f64) {
        self.elapsed_time = elapsed_time;
    }

    /// Sets the fixed-step timing values. Called before each `on_fixed_update`.
    pub(crate) fn set_fixed(&mut self, fixed_delta: f64, fixed_tick: u64) {
        self.fixed_delta = fixed_delta;
        self.fixed_tick = fixed_tick;
    }

    /// Sets how far into the next fixed step this frame falls. Called once
    /// per frame after the fixed-update loop has consumed every full step
    /// it owed, so the leftover reflects exactly the gap `on_update`/
    /// `on_render` need to extrapolate across.
    pub(crate) fn set_fixed_alpha(&mut self, alpha: f64) {
        self.fixed_alpha = alpha;
    }

    /// Updates the surface dimensions. Called on resize and after init.
    pub(crate) fn update_state(&mut self, width: u32, height: u32) {
        self.surface_width = width;
        self.surface_height = height;
        self.update_mouse_units();
    }

    /// Keeps the mouse position in the same pixels the game draws in.
    fn update_mouse_units(&mut self) {
        let window: Vec2 = Vec2::new(self.surface_width as f32, self.surface_height as f32);
        self.input.set_resolution(window, self.internal_resolution);
    }

    pub(crate) fn take_surface_size_request(&mut self) -> Option<(u32, u32)> {
        self.surface_size_request.take()
    }

    /// Advances input state machine. Called at the start of every frame,
    /// before OS events are processed.
    pub(crate) fn tick_input(&mut self) {
        self.input.tick();
        if self
            .exit_key
            .is_some_and(|key: KeyCode| self.input.key_just_pressed(key))
        {
            self.should_exit = true;
        }
    }

    /// Feeds a raw OS event into the input manager.
    pub(crate) fn process_input_event(&mut self, event: &winit::event::WindowEvent) -> bool {
        self.input.process_event(event)
    }

    /// Drains queued draw commands for the renderer to consume.
    pub(crate) fn drain_commands(&mut self) -> impl Iterator<Item = DrawCommand> + '_ {
        self.commands.drain(..)
    }

    /// Drains queued texture loads for the renderer to upload.
    pub(crate) fn drain_texture_requests(&mut self) -> impl Iterator<Item = TextureRequest> + '_ {
        self.texture_requests.drain(..)
    }

    /// Drains queued audio commands for the audio backend to dispatch.
    pub(crate) fn drain_audio_commands(&mut self) -> impl Iterator<Item = AudioCommand> + '_ {
        self.audio_commands.drain(..)
    }

    /// Drains queued sound loads for the audio backend to decode.
    pub(crate) fn drain_sound_requests(&mut self) -> impl Iterator<Item = SoundRequest> + '_ {
        self.sound_requests.drain(..)
    }

    /// Resets transient per-frame flags. Called after the renderer flushes.
    ///
    /// Texture and sound requests, and audio commands, are cleared here too:
    /// the windowed runtime has already drained them, but headless never
    /// does, and the queues would otherwise grow for the life of the process.
    pub(crate) fn reset_frame(&mut self) {
        self.should_exit = false;
        self.surface_size_request = None;
        self.commands.clear();
        self.layers.clear();
        self.fonts.trim();
        self.texture_requests.clear();
        self.audio_commands.clear();
        self.sound_requests.clear();
    }

    /// Round-trip time to the server in milliseconds, once known — `None`
    /// when offline, unconnected, or acting as the server itself.
    pub(crate) fn rtt_ms(&self) -> Option<f64> {
        (!self.network.is_server() && self.network.is_connected()).then(|| self.network.rtt() as f64 * 1000.0)
    }
}

impl<A: InputAction> Default for Context<A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: InputAction> GameContext<A> for Context<A> {
    fn exit(&mut self) {
        self.should_exit = true;
    }

    fn should_exit(&self) -> bool {
        self.should_exit
    }

    fn delta_time(&self) -> f64 {
        self.delta_time
    }

    fn elapsed_time(&self) -> f64 {
        self.elapsed_time
    }

    fn fixed_delta(&self) -> f64 {
        self.fixed_delta
    }

    fn fixed_tick(&self) -> u64 {
        self.fixed_tick
    }

    fn fixed_alpha(&self) -> f64 {
        self.fixed_alpha
    }

    fn fps(&self) -> f64 {
        self.fps
    }

    fn network(&mut self) -> &mut dyn NetworkManager {
        self.network.as_mut()
    }

    fn set_network(&mut self, network: Box<dyn NetworkManager>) {
        self.network = network;
    }

    fn set_internal_resolution(&mut self, resolution: Option<InternalResolution>) {
        self.internal_resolution = resolution.filter(|r: &InternalResolution| r.width > 0 && r.height > 0);
        self.update_mouse_units();
    }

    fn set_vsync(&mut self, on: bool) {
        self.vsync = on;
    }

    fn vsync(&self) -> bool {
        self.vsync
    }

    fn set_frame_rate_limit(&mut self, limit: Option<f64>) {
        self.frame_rate_limit = limit.filter(|fps: &f64| *fps > 0.0);
    }

    fn frame_rate_limit(&self) -> Option<f64> {
        self.frame_rate_limit
    }

    fn set_keep_screen_on(&mut self, on: bool) {
        self.keep_screen_on = on;
    }

    fn set_fullscreen(&mut self, on: bool) {
        self.fullscreen = on;
        self.fullscreen_request = Some(on);
    }

    fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn set_exit_key(&mut self, key: Option<KeyCode>) {
        self.exit_key = key;
    }

    fn surface_width(&self) -> u32 {
        self.internal_resolution
            .map_or(self.surface_width, |r: InternalResolution| r.width)
    }

    fn surface_height(&self) -> u32 {
        self.internal_resolution
            .map_or(self.surface_height, |r: InternalResolution| r.height)
    }

    fn request_surface_size(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.surface_size_request = Some((width, height));
        }
    }

    fn input(&self) -> &dyn InputQuery<A> {
        &self.input
    }

    fn input_mut(&mut self) -> &mut dyn InputBind<A> {
        &mut self.input
    }

    fn load_texture(&mut self, bytes: &[u8]) -> TextureId {
        self.queue_texture(bytes.to_vec(), TextureFilter::Nearest)
    }

    fn load_texture_filtered(&mut self, bytes: &[u8], filter: TextureFilter) -> TextureId {
        self.queue_texture(bytes.to_vec(), filter)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_texture_file(&mut self, path: &str) -> TextureId {
        match std::fs::read(path) {
            Ok(bytes) => self.queue_texture(bytes, TextureFilter::Nearest),
            Err(e) => {
                log::warn!("Failed to read texture '{path}': {e}. Drawing the missing-texture checkerboard.");
                self.reserve_texture_id()
            }
        }
    }

    fn load_font(&mut self, bytes: &[u8]) -> FontId {
        self.fonts.load(bytes)
    }

    fn load_sound(&mut self, bytes: &[u8]) -> SoundId {
        self.queue_sound(bytes.to_vec())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_sound_file(&mut self, path: &str) -> SoundId {
        match std::fs::read(path) {
            Ok(bytes) => self.queue_sound(bytes),
            Err(e) => {
                log::warn!("Failed to read sound '{path}': {e}. It will play silently.");
                self.reserve_sound_id()
            }
        }
    }

    fn clear_color(&mut self, color: Color) {
        self.commands
            .retain(|c: &DrawCommand| !matches!(c, DrawCommand::ClearColor(..)));
        self.commands.push(DrawCommand::ClearColor(color));
    }

    fn set_layer(&mut self, layer: Layer) {
        self.layers.select(layer);
    }

    fn set_blend(&mut self, blend: Blend) {
        self.layers.set_blend(blend);
        self.commands.push(DrawCommand::Blend(blend));
    }

    fn set_bloom(&mut self, bloom: Option<Bloom>) {
        self.bloom = bloom;
    }

    fn set_camera_2d(&mut self, layer: Layer, camera: Option<Camera2d>) {
        self.layers.set_camera(layer, camera);
    }

    fn set_camera_3d(&mut self, camera: Camera3d) {
        self.camera_3d = camera;
    }

    fn draw_triangle(&mut self, p1: Vec2, p2: Vec2, p3: Vec2, color: Color) {
        self.layers.batch().push_triangle(p1, p2, p3, color);
    }

    fn draw_rect(&mut self, position: Vec2, size: Vec2, color: Color) {
        self.layers.batch().push_rect(position, size, color);
    }

    fn draw_sprite(&mut self, position: Vec2, size: Vec2, texture: TextureId) {
        self.draw_sprite_tinted(position, size, texture, Color::WHITE);
    }

    fn draw_sprite_tinted(&mut self, position: Vec2, size: Vec2, texture: TextureId, tint: Color) {
        self.layers.batch().push_sprite(position, size, texture, tint);
    }

    fn draw_rects(&mut self, rects: &[Rect]) {
        self.layers.batch().push_rects(rects);
    }

    fn draw_sprites(&mut self, sprites: &[Rect], texture: TextureId) {
        self.layers.batch().push_sprites(sprites, texture);
    }

    fn draw_sprite_region(
        &mut self,
        position: Vec2,
        size: Vec2,
        texture: TextureId,
        region: TextureRegion,
        tint: Color,
    ) {
        let (uv_min, uv_max): ([f32; 2], [f32; 2]) = self.region_uv(texture, region);
        self.layers
            .batch()
            .push_sprite_region(position, size, texture, uv_min, uv_max, tint);
    }

    fn draw_sprite_regions(&mut self, sprites: &[(Rect, TextureRegion)], texture: TextureId) {
        for (sprite, region) in sprites {
            let (uv_min, uv_max): ([f32; 2], [f32; 2]) = self.region_uv(texture, *region);
            self.layers
                .batch()
                .push_sprite_region(sprite.position, sprite.size, texture, uv_min, uv_max, sprite.color);
        }
    }

    fn draw_text(&mut self, font: FontId, text: &str, position: Vec2, size: f32, color: Color) {
        let text: Text<'_> = Text {
            font,
            content: text,
            position,
            size,
            color,
        };
        self.fonts.draw(&text, &mut self.layers, &mut self.next_texture_id);
    }

    fn measure_text(&self, font: FontId, text: &str, size: f32) -> Vec2 {
        self.fonts.measure(font, text, size)
    }

    fn draw_triangle_3d(&mut self, p1: Vec3, p2: Vec3, p3: Vec3, color: Color) {
        self.commands.push(DrawCommand::Triangle3d { p1, p2, p3, color });
    }

    fn draw_triangle_3d_textured(&mut self, points: [Vec3; 3], uvs: [Vec2; 3], texture: TextureId) {
        self.draw_triangle_3d_textured_tinted(points, uvs, texture, Color::WHITE);
    }

    fn draw_triangle_3d_textured_tinted(&mut self, points: [Vec3; 3], uvs: [Vec2; 3], texture: TextureId, tint: Color) {
        self.commands.push(DrawCommand::Triangle3dTextured {
            points,
            uvs,
            texture,
            tint,
        });
    }

    fn play_sound(&mut self, sound: SoundId) {
        self.play_sound_with(sound, 1.0, 1.0);
    }

    fn play_sound_with(&mut self, sound: SoundId, volume: f32, pitch: f32) {
        self.audio_commands.push(AudioCommand::PlaySound {
            clip:   sound,
            volume: clamp_volume(volume),
            pitch:  clamp_pitch(pitch),
        });
    }

    fn play_music(&mut self, sound: SoundId) {
        self.play_music_with(sound, MusicOptions::default());
    }

    fn play_music_with(&mut self, sound: SoundId, options: MusicOptions) {
        self.audio_commands.push(AudioCommand::PlayMusic {
            clip:    sound,
            options: options.clamped(),
        });
    }

    fn play_music_layers(&mut self, layers: &[(SoundId, f32)], options: MusicOptions) {
        self.audio_commands.push(AudioCommand::PlayMusicLayers {
            layers:  layers
                .iter()
                .map(|&(clip, volume): &(SoundId, f32)| (clip, clamp_volume(volume)))
                .collect(),
            options: options.clamped(),
        });
    }

    fn set_music_layer_volume(&mut self, layer: usize, volume: f32, fade_seconds: f32) {
        self.audio_commands.push(AudioCommand::SetMusicLayerVolume {
            layer,
            volume: clamp_volume(volume),
            fade: clamp_fade(fade_seconds),
        });
    }

    fn set_music_speed(&mut self, speed: f32, fade_seconds: f32) {
        self.audio_commands.push(AudioCommand::SetMusicSpeed {
            speed: clamp_pitch(speed),
            fade:  clamp_fade(fade_seconds),
        });
    }

    fn stop_music(&mut self) {
        self.stop_music_fade(0.0);
    }

    fn stop_music_fade(&mut self, fade_out_seconds: f32) {
        self.audio_commands.push(AudioCommand::StopMusic {
            fade_out: clamp_fade(fade_out_seconds),
        });
    }

    fn master_volume(&self) -> f32 {
        self.volumes.master_volume
    }

    fn set_master_volume(&mut self, volume: f32) {
        self.volumes.master_volume = clamp_volume(volume);
        self.audio_commands
            .push(AudioCommand::SetMasterVolume(self.volumes.master_volume));
    }

    fn channel_volume(&self, channel: AudioChannel) -> f32 {
        self.volumes.channel(channel)
    }

    fn set_channel_volume(&mut self, channel: AudioChannel, volume: f32) {
        let volume: f32 = clamp_volume(volume);
        self.volumes.set_channel(channel, volume);
        self.audio_commands
            .push(AudioCommand::SetChannelVolume { channel, volume });
    }

    fn take_error(&mut self) -> Option<RedixelError> {
        self.error.take()
    }
}

/// The width and height an image says it has in its header, read without
/// decoding it.
fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}
