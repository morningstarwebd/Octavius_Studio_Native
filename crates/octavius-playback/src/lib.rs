//! Octavius Studio Native — Playback engine
//!
//! Real interactive player: the SAME evaluation + render + audio stack the
//! export uses, driven by an audio-master clock on a dedicated engine thread.
//!
//! ```text
//! Playback Clock (cpal/WASAPI)
//!       ↓
//! Timeline Evaluation (ner-evaluation)
//!       ↓
//! Frame Scheduler (this crate)
//!       ↓
//! Decode / Cache (ner-decoder + LRU frame cache)
//!       ↓
//! GPU Renderer (ner-renderer / ner-gpu / wgpu)
//!       ↓
//! Native Preview
//! ```

pub mod audio_sink;
pub mod engine;
pub mod frame_cache;

pub use audio_sink::{AudioBuffer, AudioSink, SyncState};
pub use engine::{FrameSample, Player, PlayerConfig};
pub use frame_cache::{CachedFrame, FrameCache};
