//! Export activity watchdog.
//!
//! A native export can spend minutes in stages that emit no frame progress —
//! provider probing, the audio mix, the final ffprobe validation. The old
//! worker only emitted `export-done` when `block_on` returned, so a job that
//! stalled in one of those stages produced no terminal event at all. This
//! module keeps the job observable and guarantees exactly one terminal event:
//!
//! * a heartbeat progress event after [`HEARTBEAT_AFTER`] of silence, so the
//!   UI (and any harness watching events) can tell "slow" from "dead";
//! * a hard failure after [`STALL_LIMIT`] of silence, which cancels the token
//!   and emits `export-done` with a named error.
//!
//! The worker owns the other path to `export-done`. Both paths claim
//! `done_emitted` with `swap`, so a watchdog failure and a late worker result
//! can never produce two terminal events.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tokio_util::sync::CancellationToken;

use super::export::{ExportDone, ExportProgress};
use crate::state::core::AppState;

/// Silence before a heartbeat is emitted.
pub const HEARTBEAT_AFTER: Duration = Duration::from_secs(60);
/// Silence before the job is declared stalled and failed.
pub const STALL_LIMIT: Duration = Duration::from_secs(15 * 60);
/// Watchdog polling interval.
const POLL: Duration = Duration::from_secs(5);

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Shared handoff between the pipeline's event sink and the watchdog thread.
#[derive(Debug, Clone, Default)]
pub struct ExportWatchdog {
    /// Last progress event from the pipeline, in epoch milliseconds.
    pub last_progress_ms: Arc<AtomicU64>,
    /// Frame counts of that last event, so a heartbeat never resets the UI's
    /// frame counter to zero.
    pub last_frame_index: Arc<AtomicU64>,
    pub last_total_frames: Arc<AtomicU64>,
    /// Claimed by whoever emits the single terminal event.
    pub done_emitted: Arc<AtomicBool>,
}

impl ExportWatchdog {
    pub fn new() -> Self {
        let w = Self::default();
        w.note_progress(0, 0);
        w
    }

    /// Called from `WorkerSink::on_progress` on every pipeline event.
    pub fn note_progress(&self, frame_index: u64, total_frames: u64) {
        self.last_progress_ms.store(now_ms(), Ordering::SeqCst);
        self.last_frame_index.store(frame_index, Ordering::SeqCst);
        self.last_total_frames.store(total_frames, Ordering::SeqCst);
    }

    /// Start the watchdog for one job. The thread exits once either path has
    /// claimed `done_emitted`.
    pub fn spawn(
        &self,
        app: AppHandle,
        job_id: String,
        job_name: String,
        output: String,
        cancel: CancellationToken,
    ) {
        // The caller keeps its handle to claim the terminal event; the thread
        // gets an owned clone of the shared atomics.
        let watchdog = self.clone();
        std::thread::spawn(move || {
            let mut last_heartbeat_ms = now_ms();
            loop {
                std::thread::sleep(POLL);
                if watchdog.done_emitted.load(Ordering::SeqCst) {
                    break;
                }
                let now = now_ms();
                let last = watchdog.last_progress_ms.load(Ordering::SeqCst);
                let idle = now.saturating_sub(last);

                if idle >= STALL_LIMIT.as_millis() as u64 {
                    if watchdog.done_emitted.swap(true, Ordering::SeqCst) {
                        break;
                    }
                    let error = format!(
                        "export stalled: no pipeline progress for {}s",
                        idle / 1000
                    );
                    // Stop cooperatively where the pipeline checks the token;
                    // either way the UI gets a terminal event now, not never.
                    cancel.cancel();
                    let st = app.state::<AppState>();
                    {
                        let mut q = st.export.lock();
                        q.manager.fail(&job_id, &error);
                    }
                    let _ = app.emit(
                        "octavius://export-done",
                        ExportDone {
                            job_id,
                            name: job_name,
                            ok: false,
                            cancelled: false,
                            output,
                            error: Some(error),
                        },
                    );
                    break;
                }

                if idle >= HEARTBEAT_AFTER.as_millis() as u64
                    && now.saturating_sub(last_heartbeat_ms) >= HEARTBEAT_AFTER.as_millis() as u64
                {
                    last_heartbeat_ms = now;
                    let progress = {
                        let st = app.state::<AppState>();
                        let q = st.export.lock();
                        q.manager
                            .get(&job_id)
                            .map(|j| j.progress_0_1)
                            .unwrap_or(0.0)
                    };
                    let _ = app.emit(
                        "octavius://export-progress",
                        ExportProgress {
                            job_id: job_id.clone(),
                            name: job_name.clone(),
                            progress_0_1: progress,
                            stage: "preparing".to_string(),
                            done_frames: watchdog
                                .last_frame_index
                                .load(Ordering::SeqCst)
                                .min(u32::MAX as u64) as u32,
                            total_frames: watchdog
                                .last_total_frames
                                .load(Ordering::SeqCst)
                                .min(u32::MAX as u64) as u32,
                            message: format!(
                                "still working - no new frame in {}s (probing, audio mix, or validation)",
                                idle / 1000
                            ),
                        },
                    );
                }
            }
        });
    }
}
