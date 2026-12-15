//! Engine runtime for Redixel: the windowed and headless application loops, timing, settings and draw-command dispatch.

#[cfg(target_arch = "wasm32")]
mod shutdown;
mod simulation;
mod text;

pub mod context;
pub mod runtime;
pub mod settings;
pub mod time;

pub use context::{AudioCommand, Context, DrawCommand};
#[cfg(target_arch = "wasm32")]
pub use runtime::announce_fatal;
pub use runtime::{
    DEFAULT_AVOID_GPU_IRQ_CPUS, DEFAULT_EVENT_PUMP_INTERVAL, DEFAULT_TICKRATE, FATAL_EVENT, Runtime, RuntimeConfig,
};
#[cfg(not(target_arch = "wasm32"))]
pub use runtime::{HeadlessRuntime, run_headless};
pub use settings::{EngineSettings, RawBackend, RawPresentMode};
#[cfg(target_arch = "wasm32")]
pub use shutdown::shut_down;
pub use time::TimeManager;
