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



pub mod automation_helpers;
pub mod builder;
pub mod dynamics;
pub mod modulation_and_filters;
pub mod restoration;
pub mod time_effects;
pub mod types;

pub use builder::*;
pub use dynamics::*;
pub use modulation_and_filters::*;
pub use restoration::*;
pub use time_effects::*;
pub use types::*;
