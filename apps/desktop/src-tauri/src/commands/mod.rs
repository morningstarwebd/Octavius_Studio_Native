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

pub(crate) use ai_cmd::*;
pub(crate) use audio::*;
pub(crate) use browser_cmd::*;
pub(crate) use cache::*;
pub(crate) use dispatch::*;
pub(crate) use export::*;
pub(crate) use media::*;
pub(crate) use playback::*;
pub(crate) use preview::*;
pub(crate) use project::*;
pub(crate) use system::*;
