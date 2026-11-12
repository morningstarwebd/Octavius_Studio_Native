//! rack.rs — Per-clip audio effect rack for native export (contract §5–§14).
//!
//! One `Stage` per effect kind, mirroring the TS preview semantics and the
//! frozen contract math. Automation (`EffectAutomation`) is evaluated per
//! 128-frame block at clip-local time — never per video frame (contract §2).
//!
//! Stages process a whole stereo clip buffer in place. Latency-carrying
//! stages declare `latency_samples`; the host pre-rolls once for the whole
//! rack (see `Rack::latency_samples`). Automation time base: buffer sample i
//! ↔ clip-local ms = i / sr × 1000 (the trimmed buffer starts at clip start).

pub mod adopted;
pub mod automation_helpers;
pub mod builder;
pub mod dereverb;
pub mod dynamics;
pub mod fft_filter;
pub mod modulation_and_filters;
pub mod multiband_compressor;
pub mod reverb_live;
pub mod restoration;
pub mod scientific_filter;
pub mod standalone_filter;
pub mod time_effects;
pub mod types;

pub use adopted::{
    AmbisonicsPanner, Binauralizer, ChannelVolume, Distortion, DynamicsRack, GuitarSuite,
    Mastering, NotchFilter, SimpleEq, SurroundReverb, VocalEnhancer,
};
pub use builder::*;
pub use dereverb::*;
pub use dynamics::*;
pub use fft_filter::*;
pub use modulation_and_filters::*;
pub use multiband_compressor::*;
pub use reverb_live::*;
pub use restoration::*;
pub use scientific_filter::*;
pub use standalone_filter::*;
pub use time_effects::*;
pub use types::*;
