//! Public, cancellable one-shot still decode (Phase 4 private fallback).
//!
//! This is the ONLY blocking path a still request may take. It builds a
//! PRIVATE `VideoProvider` (never the shared streaming provider), installs the
//! request's own cancel flag on it, and runs the decode under a thread-local
//! [`DecodeTimeline`] so cancellation/reaping timestamps are observable.
//!
//! `run_ffmpeg_bounded` polls the flag every 10 ms and calls `kill_child_tree`
//! (kill + `wait`, i.e. reap) on cancel — so when this function returns after
//! cancellation the private child is confirmed terminated AND reaped. There is
//! exactly one wait owner: the decoder. Callers must not `wait()` the child.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;

use crate::{
    install_timeline, DecodeTimeline, FrameProvider, VideoProvider, FFMPEG_DECODE_TIMEOUT,
};

/// Parameters for one private still decode. Owned by the executor; the caller
/// keeps the `Arc<AtomicBool>` alive for the whole call (the provider stores a
/// `Weak`, so dropping it would silently disable cancellation).
pub struct PrivateStillSpec {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub duration_ms: f64,
    pub fps: f64,
    pub last_pts_ms: Option<f64>,
    pub source_ms: f64,
    /// Optional per-operation decode edge; `None` keeps the provider default.
    pub decode_config: Option<crate::PreviewDecodeConfig>,
    pub cancel: Arc<AtomicBool>,
    pub timeline: Arc<DecodeTimeline>,
    /// Outer safety bound; clamped to `FFMPEG_DECODE_TIMEOUT`.
    pub timeout: Duration,
}

/// Decode one still frame through a private, cancellable one-shot provider.
///
/// On cancellation the decoder kills and reaps its own child before returning
/// `Err(preview_cancel_error())`; `timeline` then has non-zero
/// `cancel_observed_us` / `child_terminated_us` / `child_reaped_us`.
pub fn decode_still_once(spec: PrivateStillSpec) -> Result<crate::VideoFrame> {
    let provider = VideoProvider::from_parts_with_last_pts(
        spec.width,
        spec.height,
        spec.duration_ms,
        spec.fps,
        spec.path.clone(),
        spec.last_pts_ms,
    );
    // Keep a strong Arc alive locally; the provider holds only a Weak.
    let cancel = Arc::clone(&spec.cancel);
    if let Some(config) = spec.decode_config {
        provider.set_decode_config(config);
    }
    provider.set_cancel_flag(Some(cancel));
    let _scope = install_timeline(Arc::clone(&spec.timeline));
    let outcome = provider.decode_frame_sync_with_timeout(
        spec.source_ms,
        spec.timeout.min(FFMPEG_DECODE_TIMEOUT),
    );
    provider.set_cancel_flag(None);
    outcome
}

/// Convenience for callers that only have a path (no probed metadata): probe
/// once, then decode. Probing is itself bounded and happens before the private
/// child is spawned.
pub fn probe_and_decode_still_once(
    path: &Path,
    source_ms: f64,
    cancel: Arc<AtomicBool>,
    timeline: Arc<DecodeTimeline>,
    timeout: Duration,
) -> Result<crate::VideoFrame> {
    let info = crate::probe_video_sync_with_timeout(path, timeout)?;
    decode_still_once(PrivateStillSpec {
        path: path.to_path_buf(),
        width: info.width,
        height: info.height,
        duration_ms: info.duration_ms,
        fps: info.fps,
        last_pts_ms: info.last_pts_ms,
        source_ms,
        decode_config: None,
        cancel,
        timeline,
        timeout,
    })
}
