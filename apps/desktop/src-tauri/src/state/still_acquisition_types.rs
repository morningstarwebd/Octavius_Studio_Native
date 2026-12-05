//! Types for the bounded still-acquisition executor (v13 Phase 4).
//! Split from `still_acquisition` to keep both modules <=320 lines.

use crate::preview_diag::Correlation;
use crate::preview_loop::StillQuality;
use anyhow::Result;
use ner_decoder::{DecodeTimeline, FrameProvider, VideoFrame};
use ner_protocol::perf::StillSourceRef;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Bounded pending queue (precedent: PREFETCH_CAP=8).
pub const STILL_QUEUE_CAPACITY: usize = 8;
/// Cancellation-to-worker-release bound (provisional; JOIN_BUDGET=3 s precedent,
/// far below the 15 s FFMPEG_DECODE_TIMEOUT outer safety limit).
pub const CANCEL_TO_RELEASE_BOUND: Duration = Duration::from_secs(3);
/// Per-attempt still deadline (provisional; < FFMPEG_DECODE_TIMEOUT).
pub const STILL_DECODE_TIMEOUT: Duration = Duration::from_secs(5);

pub fn now_us() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

/// Bounded join slice / budget for worker teardown (warmer precedent).
pub const JOIN_SLICE: Duration = Duration::from_millis(10);
pub const JOIN_BUDGET: Duration = Duration::from_secs(3);

/// Never block shutdown on an ffmpeg child that ignored cancellation: poll
/// `is_finished()` and detach after the budget. No unbounded `join()`.
pub fn bounded_join(handle: std::thread::JoinHandle<()>) {
    let deadline = std::time::Instant::now() + JOIN_BUDGET;
    loop {
        if handle.is_finished() {
            let _ = handle.join();
            return;
        }
        if std::time::Instant::now() >= deadline {
            return; // detached; cannot block process teardown
        }
        std::thread::sleep(JOIN_SLICE);
    }
}

/// One result slot for a submitted still; waited on by the caller.
pub struct StillCompletion {
    pub result: Mutex<Option<std::result::Result<VideoFrame, StillError>>>,
    pub cvar: parking_lot::Condvar,
}
impl StillCompletion {
    pub fn new() -> Self {
        Self { result: Mutex::new(None), cvar: parking_lot::Condvar::new() }
    }
    pub fn set(&self, r: std::result::Result<VideoFrame, StillError>) {
        *self.result.lock() = Some(r);
        self.cvar.notify_all();
    }
}

/// Identity used by the Layer-4 publication gate. Strict equality on all
/// fields: a newer revision or a different media asset can never be matched by
/// an older completed result. `sequence` is deliberately absent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StillIdentity {
    pub request_id: u64,
    pub generation: u64,
    pub revision: u64,
    pub provider_key: String,
    pub source_ref: StillSourceRef,
}

#[derive(Clone)]
pub struct StillRequest {
    pub request_id: u64,
    pub generation: u64,
    pub revision: u64,
    pub provider_key: String,
    pub source_ref: StillSourceRef,
    pub source_ms: f64,
    pub quality: StillQuality,
    /// Installed ONLY on the private fallback child.
    pub cancel: Arc<AtomicBool>,
    pub correlation: Correlation,
    /// The cached shared provider; used for the non-blocking peek and as the
    /// source of the private provider's metadata.
    pub provider: Arc<dyn FrameProvider>,
}

impl StillRequest {
    pub fn identity(&self) -> StillIdentity {
        StillIdentity {
            request_id: self.request_id,
            generation: self.generation,
            revision: self.revision,
            provider_key: self.provider_key.clone(),
            source_ref: self.source_ref,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StillError {
    Cancelled,
    Stale,
    Timeout,
    Unavailable,
    DecodeFailed,
}

/// Full cancellation interval table (v13 Phase 4 §2.5). Zero = not observed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CancellationTimeline {
    pub cancel_requested_us: u64,
    pub cancel_observed_us: u64,
    pub child_terminated_us: u64,
    pub child_reaped_us: u64,
    pub worker_released_us: u64,
    pub worker_quarantined_us: u64,
    pub next_request_start_us: u64,
}

impl CancellationTimeline {
    pub fn cancel_to_worker_release_us(&self) -> u64 {
        if self.cancel_requested_us == 0 || self.worker_released_us == 0 {
            return 0;
        }
        self.worker_released_us.saturating_sub(self.cancel_requested_us)
    }
}

/// Injectable blocking decoder. Production uses a private one-shot provider;
/// tests inject deterministic decoders to exercise adversarial orderings
/// without spawning ffmpeg.
pub trait StillDecode: Send + Sync {
    fn decode(&self, req: &StillRequest, timeline: Arc<DecodeTimeline>) -> Result<VideoFrame>;
}

/// Production decoder: private, cancellable one-shot via the provider trait.
pub struct ProviderStillDecode;
impl StillDecode for ProviderStillDecode {
    fn decode(&self, req: &StillRequest, timeline: Arc<DecodeTimeline>) -> Result<VideoFrame> {
        req.provider.decode_still_for(
            &req.provider_key,
            req.source_ms,
            Arc::clone(&req.cancel),
            timeline,
            STILL_DECODE_TIMEOUT,
        )
    }
}

/// True when two requests ask the decoder for the SAME cursor and source
/// time. Such a request is REUSABLE, not OBSOLETE: the in-flight/completed
/// decode produces exactly the pixels the newer request wants, so it must not
/// be cancelled or rejected as stale.
pub fn same_decode_target(a: &StillRequest, b: &StillRequest) -> bool {
    a.provider_key == b.provider_key && a.source_ref == b.source_ref
}

pub fn is_older(a: &StillIdentity, b: &StillIdentity) -> bool {
    (a.generation, a.revision, a.request_id) < (b.generation, b.revision, b.request_id)
}
pub fn is_newer(a: &StillIdentity, b: &StillIdentity) -> bool {
    (a.generation, a.revision, a.request_id) > (b.generation, b.revision, b.request_id)
}

/// Lifetime counters (plain-value snapshot for the perf artifact).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct StillSnapshot {
    pub submitted: u64,
    pub delivered: u64,
    pub cancelled_pending: u64,
    pub cancelled_inflight: u64,
    pub rejected_stale: u64,
    pub timed_out: u64,
    pub quarantined: u64,
    pub unavailable: u64,
    pub decode_failed: u64,
    pub parked_for_live: u64,
    pub peak_pending: u64,
}

#[derive(Default)]
pub struct StillCounters {
    submitted: AtomicU64,
    delivered: AtomicU64,
    cancelled_pending: AtomicU64,
    cancelled_inflight: AtomicU64,
    rejected_stale: AtomicU64,
    timed_out: AtomicU64,
    quarantined: AtomicU64,
    unavailable: AtomicU64,
    decode_failed: AtomicU64,
    parked_for_live: AtomicU64,
    peak_pending: AtomicU64,
}
impl StillCounters {
    pub fn add(&self, counter: StillCounter) {
        let a = match counter {
            StillCounter::Submitted => &self.submitted,
            StillCounter::Delivered => &self.delivered,
            StillCounter::CancelledPending => &self.cancelled_pending,
            StillCounter::CancelledInflight => &self.cancelled_inflight,
            StillCounter::RejectedStale => &self.rejected_stale,
            StillCounter::TimedOut => &self.timed_out,
            StillCounter::Quarantined => &self.quarantined,
            StillCounter::Unavailable => &self.unavailable,
            StillCounter::DecodeFailed => &self.decode_failed,
            StillCounter::ParkedForLive => &self.parked_for_live,
            // PeakPending is a max, not an increment; handled by set_max.
            StillCounter::PeakPending => &self.peak_pending,
        };
        a.fetch_add(1, Ordering::Relaxed);
    }
    pub fn set_max(&self, counter: StillCounter, value: u64) {
        if let StillCounter::PeakPending = counter {
            self.peak_pending.fetch_max(value, Ordering::Relaxed);
        }
    }
    pub fn snapshot(&self) -> StillSnapshot {
        let g = |a: &AtomicU64| a.load(Ordering::Relaxed);
        StillSnapshot {
            submitted: g(&self.submitted), delivered: g(&self.delivered),
            cancelled_pending: g(&self.cancelled_pending), cancelled_inflight: g(&self.cancelled_inflight),
            rejected_stale: g(&self.rejected_stale), timed_out: g(&self.timed_out),
            quarantined: g(&self.quarantined), unavailable: g(&self.unavailable),
            decode_failed: g(&self.decode_failed), parked_for_live: g(&self.parked_for_live),
            peak_pending: g(&self.peak_pending),
        }
    }
}

#[derive(Clone, Copy)]
pub enum StillCounter {
    Submitted, Delivered, CancelledPending, CancelledInflight, RejectedStale,
    TimedOut, Quarantined, Unavailable, DecodeFailed, ParkedForLive, PeakPending,
}

/// Process-wide still-acquisition view for the perf artifact. Updated by the
/// executor at the same decision points as its instance counters; read by
/// `preview_perf::snapshot()` when exporting a report.
pub static STILL_LAST_CANCEL: Mutex<CancellationTimeline> = Mutex::new(CancellationTimeline {
    cancel_requested_us: 0, cancel_observed_us: 0, child_terminated_us: 0,
    child_reaped_us: 0, worker_released_us: 0, worker_quarantined_us: 0,
    next_request_start_us: 0,
});
pub static STILL_GLOBAL_DELIVERED: AtomicU64 = AtomicU64::new(0);
pub static STILL_GLOBAL_QUARANTINED: AtomicU64 = AtomicU64::new(0);
pub static STILL_GLOBAL_CANCELLED: AtomicU64 = AtomicU64::new(0);

pub fn publish_cancel_to_perf(t: CancellationTimeline) {
    *STILL_LAST_CANCEL.lock() = t;
    STILL_GLOBAL_CANCELLED.fetch_add(1, Ordering::Relaxed);
}

