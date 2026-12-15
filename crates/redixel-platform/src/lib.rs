//! OS abstraction layer for the Redixel engine: window management and input handling over `winit`.

pub mod affinity;
pub mod awake;
pub mod input;
pub mod launch;
pub mod window;

pub use awake::ScreenAwake;
pub use input::InputManager;
pub use launch::launch_parameter;
pub use window::{WindowConfig, WindowManager};
