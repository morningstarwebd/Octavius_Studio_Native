//! octavius-playback — native playback path (N5).
//!
//! TS sources:
//! - `player/live-playhead.ts`, `player/media-playhead.ts`
//! - `render/preview-cache/*` invalidation rules
//! - `audio/preview-mixer.ts` scheduling (WebAudio replaced by native sink;
//!   DSP math reused from `ner-audio`)
//!
//! Frame evaluation itself stays in `ner-evaluation`; this crate owns transport
//! + frame cache + audio sink binding.

pub mod audio_sink;
pub mod engine;
pub mod frame_cache;

pub use engine::{PlaybackEngine, TransportState};
