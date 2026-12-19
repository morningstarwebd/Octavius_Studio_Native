//! Canonical export error domain for the in-process native export library.
//!
//! Transport concepts (`ExportFailed` WS envelopes, `download_url`, handshake
//! failures) do not belong here. Callers map [`ExportError`] to their own
//! transport (Tauri IPC strings, CLI exit codes, test assertions).

use thiserror::Error;

/// All failure modes of one export job.
#[derive(Error, Debug)]
pub enum ExportError {
    /// Snapshot failed structural validation before any work.
    #[error("invalid snapshot: {0}")]
    InvalidSnapshot(String),

    /// Preflight found blocking capability issues.
    #[error("preflight blocked export: {0}")]
    PreflightBlocked(String),

    /// No render backend (CPU/GPU) can handle the project.
    #[error("no supported backend: {0}")]
    UnsupportedBackend(String),

    /// The selected rendering profile cannot run on the available renderer or
    /// adapter (for example FP16 quality without a GPU that supports it).
    /// Export stops instead of silently downgrading the profile.
    #[error("rendering profile unsupported: {0}")]
    UnsupportedRenderingProfile(String),

    /// A transition kind requires GPU but only CPU is available.
    #[error("transition requires GPU: {0}")]
    GpuRequired(String),

    /// Staged matte data referenced by the project is missing or incomplete.
    /// Export stops instead of writing an unmasked video.
    #[error("matte staging incomplete: {0}")]
    MissingMatteStaging(String),

    /// Asset staging / provider failure.
    #[error("asset error: {0}")]
    Asset(#[from] AssetError),

    /// Frame evaluation / rendering failure.
    #[error("render failed at frame {frame}: {source}")]
    Render {
        frame: u64,
        #[source]
        source: anyhow::Error,
    },

    /// Mux / output failure.
    #[error("mux failed: {0}")]
    Mux(#[from] MuxError),

    /// Audio mix failure.
    #[error("audio mix failed: {0}")]
    AudioMix(String),

    /// Job was cancelled; never reported as success.
    #[error("export cancelled")]
    Cancelled,

    /// Another export is already running (single-flight policy, §11).
    #[error("export busy: job {0} is running")]
    Busy(String),

    /// Job id is unknown to the service.
    #[error("unknown job: {0}")]
    UnknownJob(String),

    /// Filesystem / IO failure with context.
    #[error("io failed: {0}")]
    Io(#[from] std::io::Error),
}

/// Asset staging failures. Kept separate so callers can distinguish
/// "user file missing" from "render math broken".
#[derive(Error, Debug)]
pub enum AssetError {
    #[error("source path does not exist or is not a file: {0}")]
    MissingSource(String),

    #[error("staging failed for {path}: {reason}")]
    Stage { path: String, reason: String },

    #[error("provider failed for {0}: {1}")]
    Provider(String, String),

    /// One or more in-range clip sources could not be resolved to a decodable
    /// file. Export stops rather than writing transparent frames for them.
    #[error("media sources unresolvable for this export: {0:?}")]
    MissingSources(Vec<String>),
}

/// Mux-stage failures.
#[derive(Error, Debug)]
pub enum MuxError {
    #[error("mux backend failed: {0}")]
    Backend(String),

    #[error("output missing after mux: {0}")]
    MissingOutput(String),

    /// The muxed file failed post-mux validation (reopen/decode/stream
    /// checks). The temp output was removed and any previous final output
    /// was left untouched.
    #[error("export validation failed: {0}")]
    Validation(String),
}
