//! Octavius Studio Native — Application shell orchestration
//!
//! Owns the top-level app state, coordinates editor core, media, playback,
//! and export. No UI framework types here — the `apps/desktop` crate binds
//! this to Slint.

pub mod app_state;
pub mod export_manager;
pub mod inspectors;
pub mod snapshot_bridge;
pub mod timeline;

pub use app_state::{AppState, AppError};
pub use export_manager::{ExportJob, ExportPreset, ExportProgress, ExportManager};
pub use snapshot_bridge::engine_snapshot;
