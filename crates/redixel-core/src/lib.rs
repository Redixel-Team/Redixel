//! Core traits and types shared by every Redixel crate: `Game`, `GameContext`, input actions, the `NetworkManager` and
//! `AudioManager` traits and `RedixelError`.

pub mod audio;
pub mod blend;
pub mod bloom;
pub mod camera;
pub mod error;
pub mod font;
pub mod game;
pub mod input;
pub mod layer;
pub mod net;
pub mod rect;
pub mod resolution;
pub mod texture;

pub use audio::{AudioChannel, AudioConfig, AudioManager, MusicOptions, NoOpAudio, SoundId};
pub use blend::Blend;
pub use bloom::Bloom;
pub use camera::{Camera2d, Camera3d, Projection, Ray};
pub use error::RedixelError;
pub use font::FontId;
pub use game::{Game, GameContext, InputBind, InputQuery};
pub use input::{InputAction, InputSource, KeyCode, KeyState, MouseButton, Touch, TouchId, TouchPhase};
pub use layer::Layer;
pub use net::{
    ClientId, ConnectError, NetworkChannel, NetworkEvent, NetworkManager, NoOpNetwork, SERVER_ID, SequenceBuffer,
};
pub use rect::Rect;
pub use resolution::{InternalResolution, ScaleFilter, ScaleMode, Viewport};
pub use texture::{TextureFilter, TextureId, TextureRegion};
