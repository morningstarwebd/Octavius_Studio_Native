//! Typed, actionable diagnostics for the FFmpeg toolchain.
//!
//! Every failure that leaves this module carries a concrete type so callers
//! can branch on *what went wrong* instead of string-matching stderr. The three
//! distinct failure families are:
//!
//! 1. **Integrity** — the binary is present but its bytes do not match the
//!    pinned build. This is NOT the same as a missing binary (the file is
//!    there, it is just not the one we pinned) and NOT the same as a version
//!    mismatch (both files exist and run, they just disagree).
//! 2. **Identity** — ffmpeg and ffprobe exist and run, but report different
//!    versions. Pairing tools from different builds is the failure this type
//!    exists to prevent.
//! 3. **Timeout** — a bounded subprocess exceeded its wall-clock budget.

use std::path::Path;
use std::time::Duration;

/// A binary was found but its SHA-256 does not match the pinned build.
///
/// Distinguished from [`FfmpegMissing`] (nothing was found) and
/// [`FfmpegVersionMismatch`] (both run but disagree): an integrity failure
/// means the bytes on disk cannot be trusted at all, so the resolver must not
/// execute them.
#[derive(thiserror::Error, Debug)]
pub enum FfmpegIntegrityError {
    #[error("FFmpeg binary integrity failure: {path} could not be read: {source}")]
    ReadError {
        path: String,
        source: std::io::Error,
    },
    #[error(
        "FFmpeg binary integrity failure: {path} SHA-256 {actual} does not match pinned {expected}"
    )]
    ChecksumMismatch {
        path: String,
        actual: String,
        expected: String,
    },
}

/// A required binary could not be located at all.
#[derive(thiserror::Error, Debug)]
pub enum FfmpegMissing {
    #[error("FFmpeg binary not found (env override, packaged build, PATH scan and well-known dirs all failed): {tool}")]
    ToolNotFound { tool: String },
}

/// FFmpeg and FFprobe were found but report different versions.
///
/// They must come from the exact same build. Pairing a 9.0.2 ffmpeg with a
/// 8.1 ffprobe (or vice versa) produces subtle, hard-to-diagnose failures —
/// different default pixel formats, different `-read_intervals` semantics — so
/// this is rejected before either tool is used.
#[derive(thiserror::Error, Debug)]
pub enum FfmpegVersionMismatch {
    #[error(
        "FFmpeg/FFprobe version mismatch: ffmpeg={ffmpeg} ffprobe={ffprobe}. They must come from the same build."
    )]
    PairMismatch { ffmpeg: String, ffprobe: String },
}

/// A bounded ffmpeg invocation exceeded its budget.
///
/// The child is killed and reaped before this is returned, so no orphan
/// ffmpeg survives the call.
#[derive(thiserror::Error, Debug)]
pub enum FfmpegTimeout {
    #[error("ffmpeg {op} timed out after {timeout:?} for {path}")]
    TimedOut {
        op: &'static str,
        timeout: Duration,
        path: String,
    },
}

impl FfmpegTimeout {
    /// Construct a timeout error for a path that may be a [`Path`] or a raw
    /// string, without the caller having to format it.
    pub fn for_path(op: &'static str, timeout: Duration, path: &Path) -> Self {
        FfmpegTimeout::TimedOut {
            op,
            timeout,
            path: path.display().to_string(),
        }
    }
}
