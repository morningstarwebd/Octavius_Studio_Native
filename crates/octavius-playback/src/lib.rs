//! Octavius Studio Native — Playback engine
//!
//! Real interactive player: decode → evaluation → GPU render → vsync.
//! Reuses `ner-evaluation` / `ner-renderer` / `ner-gpu` / `ner-decoder` / `ner-audio`.
//! Audio clock is master; video follows.

pub mod clock;
pub mod decode_session;
pub mod frame_cache;
pub mod scheduler;

pub use clock::{AudioClock, PlaybackClock, PlaybackState};
pub use decode_session::{DecodeSession, DecodeError};
pub use frame_cache::{FrameCache, CachedFrame};
pub use scheduler::{FrameRequest, PlaybackScheduler};
