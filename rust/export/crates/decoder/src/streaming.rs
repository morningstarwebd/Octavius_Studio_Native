//! Persistent streaming video decode for continuous native preview playback.
//!
//! The per-frame path (`VideoProvider::decode_frame_sync_with_timeout`) spawns
//! a fresh `ffmpeg -ss … -frames:v 1` child per cache miss (~58 ms mean at the
//! measured fixture). This provider instead opens ONE ffmpeg child emitting a
//! continuous rawvideo pipe and serves sequential `get_frame` calls from it,
//! restarting the child only on large seeks. It implements the same
//! `FrameProvider` contract, so it is a drop-in `Arc<dyn FrameProvider>`;
//! `VideoProvider` is retained as the random-access fallback (and as the
//! pixel-correctness oracle in tests).
//!
//! Design constraints (reviewed):
//!
//! * Prefetch is deliberately shallow (`PREFETCH_CAP` frames): the preview
//!   renderer decides which frame it wants, so a deep buffer would decode
//!   frames a scrub discards. The reader parks on backpressure instead of
//!   dropping, so pause/resume always finds the resume frame buffered.
//! * Decode failures are NEVER fabricated into gray frames here. A dead or
//!   stalled stream is killed and the request is retried through the proven
//!   single-frame path; only if that also fails does `get_frame` return `Err`
//!   (the renderer then reports the clip skipped — an honest signal).
//! * No `unsafe`. Pipes use the same drain-thread discipline as
//!   `run_ffmpeg_bounded`, and child teardown reuses `kill_child_tree`
//!   (`taskkill /PID /T /F` on Windows).



pub mod process;
pub mod provider;
pub mod tail;
pub mod types;
pub mod windows;

#[cfg(test)]
mod tests;

pub use process::*;
pub use provider::*;
pub use tail::*;
pub use types::*;
pub use windows::*;
