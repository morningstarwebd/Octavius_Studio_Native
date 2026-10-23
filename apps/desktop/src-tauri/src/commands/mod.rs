//! Tauri command endpoints grouped by domain.

pub mod ai_cmd;
pub mod audio;
pub mod browser_cmd;
pub mod cache;
pub mod dispatch;
pub mod export;
pub mod media;
pub mod playback;
pub mod preview;
pub mod project;
pub mod system;

pub use ai_cmd::*;
pub use audio::*;
pub use browser_cmd::*;
pub use cache::*;
pub use dispatch::*;
pub use export::*;
pub use media::*;
pub use playback::*;
pub use preview::*;
pub use project::*;
pub use system::*;
