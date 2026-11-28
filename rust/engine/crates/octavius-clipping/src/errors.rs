//! Typed failures for the clipping pipeline. No silent defaults, no swallowed
//! errors. Extracted from `types.rs` to keep that module within the line limit.

/// Typed failures. No silent defaults, no swallowed errors.
#[derive(Debug, thiserror::Error)]
pub enum ClippingError {
    #[error("invalid clipping input: {0}")]
    InvalidInput(String),
    #[error("clipping cancelled")]
    Cancelled,
    #[error("offline whisper model is not installed: {0}")]
    ModelMissing(String),
    #[error("ffmpeg is unavailable: {0}")]
    FfmpegUnavailable(String),
    #[error("media I/O failed: {0}")]
    MediaIo(String),
    #[error("persistence failed: {0}")]
    Persistence(String),
    #[error("project revision is stale")]
    StaleRevision,
    #[error("no clips could be generated from this source")]
    NoCandidates,
}

/// Result type used throughout the crate.
pub type Result<T> = std::result::Result<T, ClippingError>;
