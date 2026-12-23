//! The coalesced status event stream.
//!
//! Timeline progress updates coalesce to ~8 Hz so a 100-chunk render never
//! floods the UI thread with 600 events/s. TERMINAL states (Ready / Failed /
//! Stale / Cancelled per chunk) bypass the throttle and flush immediately:
//! a green tile must never wait a tick, and a failure must never linger.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use parking_lot::{Condvar, Mutex};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use octavius_preview_cache::manifest::PreviewSegmentState;
use octavius_preview_cache::time::FrameRange;

/// The event name. Also an allowlist key in `verify/bridge-wiring-allowlist.json`.
pub const STATUS_EVENT: &str = "octavius://preview-render-status";

/// One chunk's status as the UI sees it. Geometry-agnostic: the UI maps
/// `start_frame..end_frame` onto its own ruler with `pixelsPerMs`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentStatusDto {
    pub start_frame: i64,
    pub end_frame_exclusive: i64,
    pub state: String,
    pub expected_key_hash: String,
    pub completed_frames: u64,
    pub total_frames: u64,
    pub failure_code: Option<String>,
    pub failure_message: Option<String>,
}

/// The event payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewRenderStatusDto {
    /// The project snapshot revision the table was computed against. The UI
    /// MAY display it but MUST NOT treat it as identity.
    pub snapshot_revision: u64,
    pub profile_hash: String,
    pub enabled: bool,
    pub width: u32,
    pub height: u32,
    pub fps_frame_budget_us: u64,
    /// Total frames / ready frames across the whole range.
    pub total_frames: u64,
    pub ready_frames: u64,
    pub rendering: bool,
    /// Index of the job the flusher knows about, when one is active.
    pub active_job_id: Option<String>,
    pub segments: Vec<SegmentStatusDto>,
}

#[derive(Debug, Default)]
struct Inner {
    /// Keyed by `(start, end_exclusive)` — `FrameRange` is not `Ord`, and
    /// the pair is its natural identity.
    segments: BTreeMap<(i64, i64), SegmentStatusDto>,
    snapshot_revision: u64,
    profile_hash: String,
    enabled: bool,
    width: u32,
    height: u32,
    fps_frame_budget_us: u64,
    active_job_id: Option<String>,
    immediate: bool,
    dirty: bool,
}

/// The coalescing broadcaster. One flusher thread emits on an interval OR
/// immediately when a terminal state arrived.
pub struct StatusBroadcaster {
    inner: Mutex<Inner>,
    signal: Condvar,
    app: AppHandle,
    stop: Arc<AtomicBool>,
    /// The flusher thread, joined by `PreviewRenderService::shutdown`.
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl StatusBroadcaster {
    /// Build the broadcaster and spawn its flusher thread.
    pub fn start(app: AppHandle) -> Arc<Self> {
        let this = Arc::new(Self {
            inner: Mutex::new(Inner::default()),
            signal: Condvar::new(),
            app,
            stop: Arc::new(AtomicBool::new(false)),
            worker: Mutex::new(None),
        });
        let spawn = this.clone();
        let stop = this.stop.clone();
        let worker = std::thread::Builder::new()
            .name("preview-render-status".into())
            .spawn(move || {
                let mut last_flush = std::time::Instant::now();
                while !stop.load(Ordering::Acquire) {
                    // Wake on the next notify, timing out after the coalesce
                    // interval. `immediate` shortens the minimum gap between
                    // flushes so terminal states never wait a full tick.
                    let min_gap = {
                        let inner = spawn.inner.lock();
                        if inner.immediate {
                            TERMINAL_GAP
                        } else {
                            FLUSH_INTERVAL
                        }
                    };
                    {
                        let mut inner = spawn.inner.lock();
                        spawn.signal.wait_for(&mut inner, min_gap);
                    }
                    if stop.load(Ordering::Acquire) {
                        break;
                    }
                    let snapshot = {
                        let mut inner = spawn.inner.lock();
                        let now = std::time::Instant::now();
                        let elapsed = now.saturating_duration_since(last_flush);
                        // Rate gate: progress at ~8 Hz, terminal at ~30/s,
                        // and a full idle-wait is always consumed before the
                        // next flush either way.
                        if !inner.dirty || elapsed < min_gap {
                            continue;
                        }
                        inner.dirty = false;
                        inner.immediate = false;
                        last_flush = now;
                        PreviewRenderStatusDto {
                            snapshot_revision: inner.snapshot_revision,
                            profile_hash: inner.profile_hash.clone(),
                            enabled: inner.enabled,
                            width: inner.width,
                            height: inner.height,
                            fps_frame_budget_us: inner.fps_frame_budget_us,
                            total_frames: inner.segments.values().map(|s| s.total_frames).sum(),
                            ready_frames: inner
                                .segments
                                .values()
                                .filter(|s| s.state == "ready")
                                .map(|s| s.total_frames)
                                .sum(),
                            rendering: inner.active_job_id.is_some(),
                            active_job_id: inner.active_job_id.clone(),
                            segments: inner.segments.values().cloned().collect(),
                        }
                    };
                    let _ = spawn.app.emit(STATUS_EVENT, &snapshot);
                }
            })
            .expect("spawn preview-render-status");
        *this.worker.lock() = Some(worker);
        this
    }

    /// Stop the flusher.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Release);
        self.signal.notify_all();
    }

    /// Join the flusher within `timeout`. Returns its label when the deadline
    /// expires; the handle is retained for a later retry.
    pub fn join(&self, timeout: std::time::Duration) -> Option<&'static str> {
        let handle = self.worker.lock().take()?;
        let deadline = std::time::Instant::now() + timeout;
        loop {
            if handle.is_finished() {
                let _ = handle.join();
                return None;
            }
            if std::time::Instant::now() >= deadline {
                *self.worker.lock() = Some(handle);
                return Some("preview-render-status");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    /// Replace the geometry context (profile + revision).
    pub fn context(
        &self,
        snapshot_revision: u64,
        profile_hash: &str,
        enabled: bool,
        width: u32,
        height: u32,
        fps_frame_budget_us: u64,
    ) {
        let mut inner = self.inner.lock();
        inner.snapshot_revision = snapshot_revision;
        inner.profile_hash = profile_hash.to_string();
        inner.enabled = enabled;
        inner.width = width;
        inner.height = height;
        inner.fps_frame_budget_us = fps_frame_budget_us;
        inner.dirty = true;
        self.signal.notify_all();
    }

    /// Publish one or more chunk statuses. Terminal states bypass the
    /// throttle (immediate flush); progress states coalesce.
    pub fn publish(&self, updates: impl IntoIterator<Item = (FrameRange, SegmentStatusDto)>) {
        let mut notify = false;
        {
            let mut inner = self.inner.lock();
            for (range, status) in updates {
                let terminal = matches!(
                    status.state.as_str(),
                    "ready" | "failed" | "stale" | "cancelled" | "missing"
                );
                if inner.insert_if_changed(range, status) {
                    notify = true;
                }
                // A terminal state flushes on the next wake instead of
                // waiting the full interval: the broadcast's wait consumed
                // cooldown is invalidated by setting immediate.
                inner.immediate |= terminal;
            }
        }
        if notify {
            self.signal.notify_all();
        }
    }

    /// Mark the active job (for the UI's "Rendering…" affordance).
    pub fn set_active_job(&self, job_id: Option<String>) {
        let mut inner = self.inner.lock();
        if inner.active_job_id != job_id {
            inner.active_job_id = job_id;
            inner.dirty = true;
            self.signal.notify_all();
        }
    }

    /// The CURRENT published wire state for one chunk range, if any.
    ///
    /// The table rebuild consults this so it does not downgrade a live
    /// `rendering`/`queued` entry to `missing` mid-bake.
    pub fn current_state(&self, range: &FrameRange) -> Option<String> {
        let inner = self.inner.lock();
        inner
            .segments
            .get(&(range.start_inclusive, range.end_exclusive))
            .map(|s| s.state.clone())
    }

    /// The full published status dto for one chunk range, if any.
    pub fn current_status(&self, range: &FrameRange) -> Option<SegmentStatusDto> {
        let inner = self.inner.lock();
        inner
            .segments
            .get(&(range.start_inclusive, range.end_exclusive))
            .cloned()
    }
}

/// Terminal-bypass coalesce interval: ~8 Hz for progress.
const FLUSH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(125);

/// Terminal states may flush more often, but still bounded (~30/s) so a
/// burst of terminal updates cannot flood the UI thread either.
const TERMINAL_GAP: std::time::Duration = std::time::Duration::from_millis(33);

impl Inner {
    fn insert_if_changed(&mut self, range: FrameRange, status: SegmentStatusDto) -> bool {
        let key = (range.start_inclusive, range.end_exclusive);
        match self.segments.get(&key) {
            Some(existing) if existing == &status => false,
            _ => {
                self.segments.insert(key, status);
                true
            }
        }
    }
}

/// Map a cache runtime-state to its wire string.
pub fn state_to_wire(state: PreviewSegmentState) -> &'static str {
    match state {
        PreviewSegmentState::Missing => "missing",
        PreviewSegmentState::Queued => "queued",
        PreviewSegmentState::Rendering => "rendering",
        PreviewSegmentState::Ready => "ready",
        PreviewSegmentState::Stale => "stale",
        PreviewSegmentState::Failed => "failed",
    }
}

/// The wire state for a CANCELLED chunk.
///
/// `PreviewSegmentState` has no `Cancelled` variant (cancellation is a
/// session event, not a durable artifact state), but the UI still wants the
/// red flash: cancelled publishes this literal wire string, and the next
/// table rebuild replaces it with the chunk's real durable state.
pub fn cancelled_wire() -> &'static str {
    "cancelled"
}
