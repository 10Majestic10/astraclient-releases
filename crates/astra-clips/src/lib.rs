//! Astra Clips: an instant-replay buffer for the game window.
//!
//! Capture (window → BGRA frames) → convert (NV12, scaled) → encode (H.264, GPU when possible)
//! → ring buffer (compressed, RAM, last N seconds) → export on the hotkey (MP4 with game audio)
//! → library (the launcher's Clips page). Everything stays on this PC; nothing is uploaded.

pub mod audio;
pub mod buffer;
pub mod convert;
pub mod export;
pub mod library;
pub mod notify;
#[cfg(windows)]
pub mod recorder;
pub mod settings;
#[cfg(windows)]
pub mod win;

pub use settings::{ClipSettings, Hotkey, Quality, Resolution};
#[cfg(windows)]
pub mod video;
