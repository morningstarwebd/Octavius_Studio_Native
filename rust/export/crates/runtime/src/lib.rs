//! In-process native export library: the canonical export boundary.
//!
//! Target architecture: Tauri hosts this library directly — no WebSocket, no
//! localhost HTTP, no service registration, no bootstrap process. The legacy
//! binary (`main.rs` + `server/session/http_server/registration/lifecycle`)
//! remains for development/CI until the parity gate passes, then retires.
//!
//! Module responsibilities (one owner each):
//! - [`service`]: job lifecycle — submit/cancel/status, single-flight
//!   execution, immutable snapshots, exactly-once terminal outcomes.
//! - [`pipeline`]: export execution — preflight, assets, eval, render,
//!   encode, audio, mux. Ported from the production `job.rs` stages.
//! - [`assets`]: path-based staging (never bulk `&[u8]` over IPC).
//! - [`events`]: transport-independent progress/log/outcome sink.
//! - [`error`]: `thiserror` domain errors (no transport envelopes).
//! - [`native_config`]: Rust-owned directories (no ports/hosts/origins).
//!
//! Deliberately NOT re-exported here: `server`, `session`, `http_server`,
//! `registration`, `lifecycle`, `config` (legacy transport), `job`
//! (WS-coupled manager), `bake_job`/`package_job` (Phase B).

pub mod assets;
pub mod error;
pub mod events;
pub mod export_diag;
pub mod native_config;
pub mod pipeline;
pub mod profile;
pub mod provider_map;
pub mod service;
pub(crate) mod validate;

#[cfg(test)]
mod baseline_recovery_tests;
#[cfg(test)]
mod export_lifecycle_tests;
#[cfg(test)]
mod transport_parity;

// Test-only inclusion of the legacy WS-coupled pipeline for the
// transport-parity gate: the differential harness drives
// `job::run_export_pipeline` in-process without sockets. These modules are
// compiled into test builds only; the production library API is unchanged
// and their behavior is untouched.
#[cfg(test)]
mod job;
#[cfg(test)]
mod lifecycle;
#[cfg(test)]
mod registration;

pub use assets::{hash_file, is_staged_id, stage_path, StagedAsset};
pub use error::{AssetError, ExportError, MuxError};
pub use events::{
    Completed, EventSink, Failed, Level, LogRecord, NullSink, Outcome, Progress, RecordingSink,
    Stage,
};
pub use native_config::NativeDirs;
pub use pipeline::{
    default_assets_dir, discard_partial_output, run_export_job, PipelineInput, PipelineSummary,
};
pub use service::{cleanup_output, ExportService, JobStatus, SubmitRequest};
