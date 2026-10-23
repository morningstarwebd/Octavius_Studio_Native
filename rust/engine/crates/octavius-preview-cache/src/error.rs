//! Typed failures for the preview-artifact cache.
//!
//! Every failure mode a caller can branch on is a VARIANT, never a string.
//! Messages exist for logs and for the UI's "why is this red" tooltip, but
//! application logic switches on the enum.

use std::path::PathBuf;

/// A failure in the preview-artifact subsystem.
#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    #[error("invalid frame range {start}..{end}")]
    InvalidRange { start: i64, end: i64 },

    #[error("chunk frame count must be positive")]
    InvalidChunkSize,

    #[error("invalid frame rate {0}")]
    InvalidFps(f64),

    #[error("non-finite value reached the canonical serializer")]
    NonFinite,

    #[error("path escapes the preview cache root: {0}")]
    PathEscape(PathBuf),

    #[error("io failure at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("the preview cache index could not be replaced after {attempts} attempts: {source}")]
    IndexSwapFailed {
        attempts: u32,
        #[source]
        source: std::io::Error,
    },

    #[error("preview cache storage is full: {used} bytes used, {limit} byte budget")]
    StorageFull { used: u64, limit: u64 },

    #[error("the preview codec {codec} is not available in this ffmpeg build")]
    CodecUnavailable { codec: String },

    #[error("ffmpeg is not available: {0}")]
    FfmpegUnavailable(String),

    #[error("ffprobe is not available: {0}")]
    FfprobeUnavailable(String),

    #[error("the encoder process failed: {0}")]
    EncoderFailed(String),

    #[error("the decoder process failed: {0}")]
    DecoderFailed(String),

    #[error("the decoded frame count {actual} does not match the expected {expected}")]
    FrameCountMismatch { actual: u64, expected: u64 },

    #[error("the decoded dimensions {actual_w}x{actual_h} do not match the profile {expected_w}x{expected_h}")]
    DimensionMismatch {
        actual_w: u32,
        actual_h: u32,
        expected_w: u32,
        expected_h: u32,
    },

    #[error("the decoded pixel format {actual} does not match the profile {expected}")]
    PixelFormatMismatch { actual: String, expected: String },

    #[error("the artifact checksum does not match its manifest")]
    ChecksumMismatch,

    #[error("the chunk is no longer current: {reason}")]
    StaleContent { reason: String },

    #[error("the chunk was cancelled")]
    Cancelled,

    #[error("a required media source is missing: {0}")]
    MissingMedia(String),

    #[error("the renderer could not produce a complete frame: {0}")]
    RenderFailed(String),

    #[error("preview cache serialization failed: {0}")]
    Serialization(String),

    #[error("the preview cache index is corrupt: {0}")]
    CorruptIndex(String),
}

impl From<std::io::Error> for PreviewError {
    fn from(source: std::io::Error) -> Self {
        Self::Io {
            path: PathBuf::new(),
            source,
        }
    }
}

impl PreviewError {
    /// Attach a path to an io error.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }

    /// A stable, machine-readable failure code for the UI and the logs.
    ///
    /// This is the string the timeline bar shows in its failure tooltip. The
    /// UI branches on the enum in Rust; this code exists so the TypeScript
    /// side can also branch without parsing prose.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidRange { .. } => "invalid_range",
            Self::InvalidChunkSize => "invalid_chunk_size",
            Self::InvalidFps(_) => "invalid_fps",
            Self::NonFinite => "non_finite",
            Self::PathEscape(_) => "path_escape",
            Self::Io { .. } => "io",
            Self::IndexSwapFailed { .. } => "index_swap_failed",
            Self::StorageFull { .. } => "storage_full",
            Self::CodecUnavailable { .. } => "codec_unavailable",
            Self::FfmpegUnavailable(_) => "ffmpeg_unavailable",
            Self::FfprobeUnavailable(_) => "ffprobe_unavailable",
            Self::EncoderFailed(_) => "encode_failed",
            Self::DecoderFailed(_) => "decode_failed",
            Self::FrameCountMismatch { .. } => "frame_count_mismatch",
            Self::DimensionMismatch { .. } => "dimension_mismatch",
            Self::PixelFormatMismatch { .. } => "pixel_format_mismatch",
            Self::ChecksumMismatch => "checksum_mismatch",
            Self::StaleContent { .. } => "stale_content",
            Self::Cancelled => "cancelled",
            Self::MissingMedia(_) => "missing_media",
            Self::RenderFailed(_) => "render_failed",
            Self::Serialization(_) => "serialization",
            Self::CorruptIndex(_) => "corrupt_index",
        }
    }
}

/// A failure while planning chunks.
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    #[error("the frame range is empty or reversed")]
    InvalidRange,
    #[error("the chunk size must be positive")]
    InvalidChunkSize,
}
