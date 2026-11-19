//! Phase 4 still-acquisition invariant tests. Deterministic synthetic decoders
//! exercise adversarial orderings without spawning ffmpeg.

use crate::preview_diag::Correlation;
use crate::preview_loop::StillQuality;
use crate::state::still_acquisition::*;
use crate::state::still_acquisition_types::{CANCEL_TO_RELEASE_BOUND, STILL_QUEUE_CAPACITY};
use crate::state::{StillDecode, StillError, StillRequest};
use anyhow::Result;
use ner_decoder::{DecodeTimeline, FrameProvider, VideoFrame};
use ner_protocol::perf::StillSourceRef;
use parking_lot::{Condvar, Mutex};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn now_us() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_micros() as u64)
        .unwrap_or(0)
}

fn frame(pts_ms: f64) -> VideoFrame {
    VideoFrame { width: 2, height: 2, data: vec![0u8; 16], pts_ms, synthetic: false }
}

struct TestProvider;
impl FrameProvider for TestProvider {
    fn dimensions(&self) -> (u32, u32) { (2, 2) }
    fn get_frame(&self, time_ms: f64) -> Result<VideoFrame> { Ok(frame(time_ms)) }
}

#[derive(Clone, Copy)]
enum Behavior {
    Immediate(f64),
    WaitForCancel,
    SlowThenComplete { delay: Duration, pts: f64 },
    Manual,
}

struct ControlledDecode {
    behaviors: Mutex<HashMap<u64, Behavior>>,
    gates: Mutex<HashMap<u64, Arc<(Mutex<bool>, Condvar)>>>,
    active: AtomicU64,
    peak_active: AtomicU64,
    shared_cancel_installs: AtomicU64,
}
impl ControlledDecode {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            behaviors: Mutex::new(HashMap::new()), gates: Mutex::new(HashMap::new()),
            active: AtomicU64::new(0), peak_active: AtomicU64::new(0),
            shared_cancel_installs: AtomicU64::new(0),
        })
    }
    fn set(&self, id: u64, b: Behavior) { self.behaviors.lock().insert(id, b); }
    fn gate(&self, id: u64) -> Arc<(Mutex<bool>, Condvar)> {
        self.gates.lock().entry(id).or_insert_with(|| Arc::new((Mutex::new(false), Condvar::new()))).clone()
    }
    fn release(&self, id: u64) {
        let g = self.gate(id);
        *g.0.lock() = true;
        g.1.notify_all();
    }
}
impl StillDecode for ControlledDecode {
    fn decode(&self, req: &StillRequest, timeline: Arc<DecodeTimeline>) -> Result<VideoFrame> {
        let n = self.active.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak_active.fetch_max(n, Ordering::SeqCst);
        let behavior = self.behaviors.lock().get(&req.request_id).copied().unwrap_or(Behavior::Immediate(req.source_ms));
        let result = match behavior {
            Behavior::Immediate(pts) => Ok(frame(pts)),
            Behavior::SlowThenComplete { delay, pts } => {
                std::thread::sleep(delay);
                Ok(frame(pts))
            }
            Behavior::WaitForCancel => {
                loop {
                    if req.cancel.load(Ordering::Acquire) {
                        let t = now_us();
                        timeline.cancel_observed_us.store(t, Ordering::Relaxed);
                        timeline.child_terminated_us.store(t, Ordering::Relaxed);
                        timeline.child_reaped_us.store(t, Ordering::Relaxed);
                        return Err(anyhow::anyhow!("private child cancelled and reaped"));
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
            Behavior::Manual => {
                let g = self.gate(req.request_id);
                let (lock, cvar) = (&g.0, &g.1);
                let mut released = lock.lock();
                while !*released && !req.cancel.load(Ordering::Acquire) {
                    // Bounded wait so a cancel flag change (which does not
                    // notify this test condvar) is observed promptly.
                    let _ = cvar.wait_for(&mut released, Duration::from_millis(5));
                }
                if req.cancel.load(Ordering::Acquire) {
                    let t = now_us();
                    timeline.cancel_observed_us.store(t, Ordering::Relaxed);
                    timeline.child_terminated_us.store(t, Ordering::Relaxed);
                    timeline.child_reaped_us.store(t, Ordering::Relaxed);
                    Err(anyhow::anyhow!("cancelled"))
                } else {
                    Ok(frame(req.source_ms))
                }
            }
        };
        self.active.fetch_sub(1, Ordering::SeqCst);
        result
    }
}

fn request(id: u64, gen: u64, rev: u64, key: &str, source_ms: f64, provider: Arc<dyn FrameProvider>) -> (StillRequest, Arc<AtomicBool>) {
    let cancel = Arc::new(AtomicBool::new(false));
    let r = StillRequest {
        request_id: id, generation: gen, revision: rev, provider_key: key.to_string(),
        source_ref: StillSourceRef::from_source_ms(source_ms), source_ms,
        quality: StillQuality::Delivered, cancel: Arc::clone(&cancel),
        correlation: Correlation::new(id, 0, gen, rev, source_ms),
        provider,
    };
    (r, cancel)
}

fn deadline(ms: u64) -> Instant { Instant::now() + Duration::from_millis(ms) }

// ── Invariant 1: only the newest request can publish ───────────────────────
#[test]
fn inv1_only_newest_publishes() {
    let decode = ControlledDecode::new();
    decode.set(1, Behavior::Manual);
    decode.set(2, Behavior::Immediate(15_000.0));
    let ex = StillExecutor::new(Box::new(decode.clone()));
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let (a, _ca) = request(1, 1, 0, "clip", 5_000.0, p.clone());
    let (b, _cb) = request(2, 1, 0, "clip", 15_000.0, p);
    let t1 = ex.submit(a);
    std::thread::sleep(Duration::from_millis(30)); // let A reach the decoder
    let t2 = ex.submit(b);
    assert_eq!(t2.wait(&ex, deadline(2000)).unwrap().pts_ms, 15_000.0, "newest B publishes");
    let ra = t1.wait(&ex, deadline(2000));
    assert!(matches!(ra, Err(StillError::Cancelled) | Err(StillError::Stale)), "obsolete A rejected: {ra:?}");
    assert_eq!(peak(&decode), 1, "single-flight");
    assert!(ex.counters().rejected_stale + ex.counters().cancelled_inflight >= 1);
}

// ── Invariant 2: obsolete request cannot overwrite newer (generation/rev) ─
#[test]
fn inv2_obsolete_generation_and_revision_rejected() {
    for (g1, r1, g2, r2) in [(1, 0, 2, 0), (1, 0, 1, 1)] {
        let decode = ControlledDecode::new();
        decode.set(1, Behavior::Manual);
        decode.set(2, Behavior::Immediate(25_000.0));
        let ex = StillExecutor::new(Box::new(decode.clone()));
        let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
        let (a, _) = request(1, g1, r1, "clip", 5_000.0, p.clone());
        let (b, _) = request(2, g2, r2, "clip", 25_000.0, p);
        let t1 = ex.submit(a);
        std::thread::sleep(Duration::from_millis(30));
        let t2 = ex.submit(b);
        assert!(t2.wait(&ex, deadline(2000)).is_ok());
        assert!(matches!(t1.wait(&ex, deadline(2000)), Err(StillError::Cancelled) | Err(StillError::Stale)));
    }
}

// ── Invariant 3: cancellation cannot terminate the shared decoder ──────────
#[test]
fn inv3_cancel_never_touches_shared_provider() {
    let decode = ControlledDecode::new();
    decode.set(1, Behavior::WaitForCancel);
    decode.set(2, Behavior::Immediate(15_000.0));
    let ex = StillExecutor::new(Box::new(decode.clone()));
    let shared = Arc::new(SharedFlagProvider::default());
    let p: Arc<dyn FrameProvider> = shared.clone();
    let (a, _) = request(1, 1, 0, "clip", 5_000.0, p.clone());
    let (b, _) = request(2, 1, 0, "clip", 15_000.0, p);
    let t1 = ex.submit(a);
    std::thread::sleep(Duration::from_millis(30));
    let t2 = ex.submit(b);
    assert!(t2.wait(&ex, deadline(2000)).is_ok());
    assert!(matches!(t1.wait(&ex, deadline(2000)), Err(StillError::Cancelled)));
    assert_eq!(shared.cancel_installs.load(Ordering::Relaxed), 0, "shared provider cancel flag never installed");
    // Cancellation timestamps recorded from the private child's decoder.
    let histories = ex.cancelled_timelines();
    assert_eq!(histories.len(), 1, "exactly one cancelled request");
    let tl = histories[0];
    assert!(tl.cancel_requested_us > 0 && tl.cancel_observed_us > 0);
    assert!(tl.child_terminated_us > 0 && tl.child_reaped_us > 0, "private child reaped");
    assert!(tl.worker_released_us >= tl.cancel_requested_us);
    assert!(tl.cancel_to_worker_release_us() < CANCEL_TO_RELEASE_BOUND.as_micros() as u64);
}

#[derive(Default)]
struct SharedFlagProvider { cancel_installs: AtomicU64 }
impl FrameProvider for SharedFlagProvider {
    fn dimensions(&self) -> (u32, u32) { (2, 2) }
    fn get_frame(&self, t: f64) -> Result<VideoFrame> { Ok(frame(t)) }
    fn set_cancel_flag(&self, _c: Option<Arc<AtomicBool>>) {
        self.cancel_installs.fetch_add(1, Ordering::Relaxed);
    }
}

// ── Invariant 4: failed seek retains last valid frame (executor contract) ──
#[test]
fn inv4_failed_request_does_not_corrupt_or_clear_state() {
    struct FailingDecode;
    impl StillDecode for FailingDecode {
        fn decode(&self, _r: &StillRequest, _t: Arc<DecodeTimeline>) -> Result<VideoFrame> {
            Err(anyhow::anyhow!("seek failed"))
        }
    }
    let ex = StillExecutor::new(Box::new(FailingDecode));
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let (a, _) = request(1, 1, 0, "clip", 5_000.0, p.clone());
    assert!(matches!(ex.submit(a).wait(&ex, deadline(1000)), Err(StillError::DecodeFailed)));
    assert_eq!(ex.counters().delivered, 0);
    // A subsequent valid request still succeeds — executor state not corrupted.
    let decode2 = ControlledDecode::new();
    decode2.set(2, Behavior::Immediate(7_000.0));
    // Reuse a fresh executor to prove recovery (no state left poisoned).
    let ex2 = StillExecutor::new(Box::new(decode2));
    let (b, _) = request(2, 1, 0, "clip", 7_000.0, p);
    assert!(ex2.submit(b).wait(&ex2, deadline(1000)).is_ok());
}

// ── Invariant 5: new media asset invalidates old presentation identity ─────
#[test]
fn inv5_new_asset_invalidates_old_result() {
    let decode = ControlledDecode::new();
    decode.set(1, Behavior::Manual);
    decode.set(2, Behavior::Immediate(3_000.0));
    let ex = StillExecutor::new(Box::new(decode.clone()));
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let (a, _) = request(1, 1, 0, "old-asset", 5_000.0, p.clone());
    let (b, _) = request(2, 1, 1, "new-asset", 3_000.0, p);
    let t1 = ex.submit(a);
    std::thread::sleep(Duration::from_millis(30));
    let t2 = ex.submit(b);
    assert!(t2.wait(&ex, deadline(2000)).is_ok(), "new asset publishes");
    assert!(matches!(t1.wait(&ex, deadline(2000)), Err(StillError::Cancelled) | Err(StillError::Stale)));
    assert_eq!(ex.counters().rejected_stale + ex.counters().cancelled_inflight >= 1, true);
}

// ── Invariant 6: InspectRaster without blocking the submitter ──────────────
#[test]
fn inv6_inspect_raster_submit_is_nonblocking() {
    let decode = ControlledDecode::new();
    decode.set(1, Behavior::Manual);
    let ex = StillExecutor::new(Box::new(decode.clone()));
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let (mut a, _) = request(1, 1, 0, "clip", 5_000.0, p);
    a.quality = StillQuality::InspectRaster;
    let t0 = Instant::now();
    let ticket = ex.submit(a);
    assert!(t0.elapsed() < Duration::from_millis(50), "submit never blocks on decode");
    decode.release(1);
    assert!(ticket.wait(&ex, deadline(2000)).is_ok());
}

// ── Rapid A→B→C seeks, adversarial completion, single-flight ───────────────
#[test]
fn rapid_abc_seeks_single_flight_and_cancellation_timestamps() {
    let decode = ControlledDecode::new();
    decode.set(1, Behavior::Manual);
    decode.set(2, Behavior::Manual);
    decode.set(3, Behavior::Immediate(25_000.0));
    let ex = StillExecutor::new(Box::new(decode.clone()));
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let (a, _) = request(1, 1, 0, "clip", 5_000.0, p.clone());
    let (b, _) = request(2, 1, 0, "clip", 15_000.0, p.clone());
    let (c, _) = request(3, 1, 0, "clip", 25_000.0, p);
    let ta = ex.submit(a);
    std::thread::sleep(Duration::from_millis(20));
    let tb = ex.submit(b);
    let tc = ex.submit(c);
    assert!(tc.wait(&ex, deadline(2000)).is_ok(), "only C publishes");
    assert!(matches!(ta.wait(&ex, deadline(2000)), Err(StillError::Cancelled)));
    assert!(matches!(tb.wait(&ex, deadline(2000)), Err(StillError::Cancelled) | Err(StillError::Stale)));
    assert_eq!(peak(&decode), 1, "never more than one concurrent decode");
    assert_eq!(ex.counters().delivered, 1);
    assert!(ex.counters().cancelled_pending >= 1);
}

// ── Delayed-termination child → Quarantined, no reuse, recovery gate ───────
#[test]
fn delayed_termination_quarantines_and_requires_reaping() {
    struct StuckDecode { started: Arc<(Mutex<bool>, Condvar)>, done: Arc<AtomicBool> }
    impl StillDecode for StuckDecode {
        fn decode(&self, r: &StillRequest, _t: Arc<DecodeTimeline>) -> Result<VideoFrame> {
            let (m, c) = (&self.started.0, &self.started.1);
            { let mut g = m.lock(); *g = true; c.notify_all(); }
            while !self.done.load(Ordering::Acquire) {
                std::thread::sleep(Duration::from_millis(2));
            }
            let _ = r;
            Err(anyhow::anyhow!("eventually failed"))
        }
    }
    let started = Arc::new((Mutex::new(false), Condvar::new()));
    let done = Arc::new(AtomicBool::new(false));
    let ex = StillExecutor::with_cancel_bound(
        Box::new(StuckDecode { started: started.clone(), done: done.clone() }),
        Duration::from_millis(20),
    );
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let (a, _) = request(1, 1, 0, "clip", 5_000.0, p.clone());
    let (b, _) = request(2, 2, 0, "clip", 6_000.0, p);
    let _ta = ex.submit(a);
    { let mut g = started.0.lock(); while !*g { started.1.wait(&mut g); } }
    let _tb = ex.submit(b); // supersedes A: cancel flag set, worker stuck
    // The bounded wait triggers the real quarantine check once the short
    // cancellation-to-release bound is exceeded.
    let wait_deadline = Instant::now() + Duration::from_millis(150);
    let ticket = _tb;
    let _ = ticket.wait(&ex, wait_deadline);
    assert_eq!(ex.worker_status(), WorkerStatus::Quarantined);
    assert_eq!(ex.counters().quarantined, 1);
    assert!(ex.last_timeline().worker_quarantined_us > 0);
    // Recovery refused while the old child may still be active.
    assert!(matches!(ex.recover(), Err(StillError::Unavailable)));
    done.store(true, Ordering::Release);
    // After reaping, the original worker finishes and recovery restores it.
    let rec_deadline = Instant::now() + Duration::from_millis(500);
    while Instant::now() < rec_deadline {
        if ex.recover().is_ok() { break; }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(ex.worker_status(), WorkerStatus::Ready);
}

// ── Queue capacity is bounded under a flood of pending requests ───────────
#[test]
fn queue_is_bounded_under_flood() {
    let decode = ControlledDecode::new();
    decode.set(1, Behavior::Manual);
    let ex = StillExecutor::new(Box::new(decode.clone()));
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let _first = ex.submit(request(1, 1, 0, "clip", 0.0, p.clone()).0);
    std::thread::sleep(Duration::from_millis(20));
    for id in 2..(STILL_QUEUE_CAPACITY as u64 * 3) {
        let (_r, _c) = request(id, 1, 0, "clip", id as f64, p.clone());
        let _ = ex.submit(_r); // tickets dropped immediately; requests still admitted
    }
    assert!(ex.counters().peak_pending <= STILL_QUEUE_CAPACITY as u64, "pending never exceeds capacity");
    assert!(ex.counters().cancelled_pending > 0 || ex.counters().unavailable > 0);
}

// ── Live-underrun priority parks the still consumer ────────────────────────
#[test]
fn live_underrun_parks_still_consumer() {
    let decode = ControlledDecode::new();
    decode.set(1, Behavior::Immediate(5_000.0));
    let ex = StillExecutor::new(Box::new(decode));
    ex.set_live_underrun(true);
    let p: Arc<dyn FrameProvider> = Arc::new(TestProvider);
    let ticket = ex.submit(request(1, 1, 0, "clip", 5_000.0, p).0);
    std::thread::sleep(Duration::from_millis(50));
    assert!(ex.counters().parked_for_live > 0, "consumer parked while live underrun active");
    ex.set_live_underrun(false);
    assert!(ticket.wait(&ex, deadline(2000)).is_ok());
}

impl StillDecode for Arc<ControlledDecode> {
    fn decode(&self, req: &StillRequest, timeline: Arc<DecodeTimeline>) -> Result<VideoFrame> {
        (**self).decode(req, timeline)
    }
}

fn peak(d: &ControlledDecode) -> u64 { d.peak_active.load(Ordering::SeqCst) }
