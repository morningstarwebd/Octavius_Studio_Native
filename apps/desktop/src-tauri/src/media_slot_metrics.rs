//! Instrumentation for the native media lanes and timeline readiness.
//!
//! OBSERVATIONAL ONLY. This module measures how long operations WAIT for a
//! media lane versus how long they HOLD it, and records the timeline insertion
//! milestones. It does not change locking, scheduling or any pipeline behavior.
//!
//! Item 2 split the synchronization: `import`/`blob_finish`/`thumbnail` still
//! contend for the heavy copy/probe `import_slot`, while `audio_extract` runs
//! on its own bounded lane. Each sample records which `lane` it timed, so the
//! shared-slot contention from Item 1 is still directly comparable.
//!
//! Why a separate ring rather than `preview_perf::ImportSample`: three of the
//! four operations (thumbnail, audio extraction, blob finish) are not imports
//! and have no `ImportSample`. The media lanes are exactly the thing under
//! investigation, so they get one bounded ring keyed by operation type, plus a
//! second ring for the timeline-readiness milestones that previously lived only
//! in suppressed `console.debug` output.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;

/// Bounded sample rings (recent operations only — enough for p50/p95).
const RING_CAP: usize = 512;

/// The operations whose WAIT vs HOLD is measured.
///
/// Item 2 moved [`SlotOp::AudioExtract`] onto its own bounded lane; the other
/// three remain on the heavy `import_slot`. The operation label is unchanged
/// so a before/after comparison groups the same samples; the `lane` field
/// records which mechanism the sample timed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SlotOp {
    Import,
    BlobFinish,
    Thumbnail,
    AudioExtract,
}

impl SlotOp {
    pub fn as_str(self) -> &'static str {
        match self {
            SlotOp::Import => "import",
            SlotOp::BlobFinish => "blob_finish",
            SlotOp::Thumbnail => "thumbnail",
            SlotOp::AudioExtract => "audio_extract",
        }
    }

    /// Which bound the sample was measured against.
    ///
    /// `heavy` = the shared copy/probe `import_slot`; `audio` = the dedicated
    /// bounded audio-extraction lane introduced by Item 2.
    pub fn lane(self) -> &'static str {
        match self {
            SlotOp::AudioExtract => "audio",
            _ => "heavy",
        }
    }
}

pub const ALL_OPS: [SlotOp; 4] = [
    SlotOp::Import,
    SlotOp::BlobFinish,
    SlotOp::Thumbnail,
    SlotOp::AudioExtract,
];

#[derive(Clone)]
pub struct SlotSample {
    pub request_id: u64,
    pub op: &'static str,
    /// `heavy` (shared copy/probe slot) or `audio` (dedicated audio lane).
    pub lane: &'static str,
    pub wait_us: u64,
    pub hold_us: u64,
    pub total_us: u64,
    pub ok: bool,
}

#[derive(Clone)]
pub struct TimelineSample {
    pub stage: String,
    pub elapsed_us: u64,
    pub clip_id: Option<String>,
}

static SEQ: AtomicU64 = AtomicU64::new(1);
static SLOT_RING: Mutex<Vec<SlotSample>> = Mutex::new(Vec::new());
static TIMELINE_RING: Mutex<Vec<TimelineSample>> = Mutex::new(Vec::new());

/// Correlation id, shared by every sample this process records.
pub fn next_request_id() -> u64 {
    SEQ.fetch_add(1, Ordering::Relaxed)
}

fn push_bounded<T>(ring: &Mutex<Vec<T>>, item: T) {
    if let Ok(mut ring) = ring.lock() {
        if ring.len() >= RING_CAP {
            ring.remove(0);
        }
        ring.push(item);
    }
}

pub fn record_slot(sample: SlotSample) {
    push_bounded(&SLOT_RING, sample);
}

pub fn record_timeline(stage: &str, elapsed_us: u64, clip_id: Option<&str>) {
    push_bounded(
        &TIMELINE_RING,
        TimelineSample {
            stage: stage.to_string(),
            elapsed_us,
            clip_id: clip_id.map(str::to_string),
        },
    );
}

/// RAII timer: created BEFORE acquiring the slot, marked [`acquired`] once the
/// guard is held, and [`complete_ok`] on success. On drop it records wait, hold
/// and total. A `?` that aborts the operation before `complete_ok` records
/// `ok=false`, so a failed acquisition (wait timeout) and a failed operation
/// are both distinguishable from a success.
///
/// [`acquired`]: SlotTimer::acquired
/// [`complete_ok`]: SlotTimer::complete_ok
pub struct SlotTimer {
    request_id: u64,
    op: SlotOp,
    /// The lane actually timed (normally `op.lane()`; a diagnostic override is
    /// used when reproducing the pre-Item-2 coupling for an A/B run).
    lane: &'static str,
    call_t: Instant,
    acquired_t: Option<Instant>,
    ok: bool,
}

impl SlotTimer {
    pub fn begin(op: SlotOp) -> Self {
        Self::begin_on(op, op.lane())
    }

    /// Begin a timer whose sample is labelled with an explicit lane.
    ///
    /// Used only by the `OCTAVIUS_AUDIO_LANE=heavy` diagnostic control, which
    /// reproduces the old single-slot behaviour in the same binary so a
    /// before/after run is measured against identical code. Production always
    /// calls [`SlotTimer::begin`].
    pub fn begin_on(op: SlotOp, lane: &'static str) -> Self {
        Self {
            request_id: next_request_id(),
            op,
            lane,
            call_t: Instant::now(),
            acquired_t: None,
            ok: false,
        }
    }

    pub fn acquired(&mut self) {
        self.acquired_t = Some(Instant::now());
    }

    pub fn complete_ok(&mut self) {
        self.ok = true;
    }

    pub fn request_id(&self) -> u64 {
        self.request_id
    }
}

impl Drop for SlotTimer {
    fn drop(&mut self) {
        let now = Instant::now();
        let wait_us = self
            .acquired_t
            .map(|t| (t - self.call_t).as_micros() as u64)
            .unwrap_or_else(|| (now - self.call_t).as_micros() as u64);
        let hold_us = self
            .acquired_t
            .map(|t| (now - t).as_micros() as u64)
            .unwrap_or(0);
        let total_us = (now - self.call_t).as_micros() as u64;
        record_slot(SlotSample {
            request_id: self.request_id,
            op: self.op.as_str(),
            lane: self.lane,
            wait_us,
            hold_us,
            total_us,
            ok: self.ok,
        });
    }
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = (((sorted.len() as f64 - 1.0) * p).round() as usize).min(sorted.len() - 1);
    sorted[idx]
}

fn stats(values: &[u64]) -> serde_json::Value {
    if values.is_empty() {
        return serde_json::json!({ "count": 0 });
    }
    let mut v = values.to_vec();
    v.sort_unstable();
    serde_json::json!({
        "count": v.len(),
        "min_us": v[0],
        "p50_us": percentile(&v, 0.50),
        "p95_us": percentile(&v, 0.95),
        "max_us": v[v.len() - 1],
        "sum_us": v.iter().sum::<u64>(),
    })
}

pub fn slot_report() -> serde_json::Value {
    let samples: Vec<SlotSample> = SLOT_RING.lock().map(|r| r.clone()).unwrap_or_default();
    let mut per_op = serde_json::Map::new();
    for op in ALL_OPS {
        let owned: Vec<&SlotSample> = samples.iter().filter(|s| s.op == op.as_str()).collect();
        let wait: Vec<u64> = owned.iter().map(|s| s.wait_us).collect();
        let hold: Vec<u64> = owned.iter().map(|s| s.hold_us).collect();
        let total: Vec<u64> = owned.iter().map(|s| s.total_us).collect();
        per_op.insert(
            op.as_str().to_string(),
            serde_json::json!({
                "samples": owned.len(),
                "ok": owned.iter().filter(|s| s.ok).count(),
                "lane": op.lane(),
                "wait": stats(&wait),
                "hold": stats(&hold),
                "total": stats(&total),
            }),
        );
    }
    serde_json::json!({
        "per_op": per_op,
        "raw": samples.iter().map(|s| serde_json::json!({
            "request_id": s.request_id,
            "op": s.op,
            "lane": s.lane,
            "wait_us": s.wait_us,
            "hold_us": s.hold_us,
            "total_us": s.total_us,
            "ok": s.ok,
        })).collect::<Vec<_>>(),
    })
}

pub fn timeline_report() -> serde_json::Value {
    let samples: Vec<TimelineSample> =
        TIMELINE_RING.lock().map(|r| r.clone()).unwrap_or_default();
    let mut stages: Vec<String> = samples.iter().map(|s| s.stage.clone()).collect();
    stages.sort();
    stages.dedup();
    let mut per_stage = serde_json::Map::new();
    for stage in stages {
        let vals: Vec<u64> = samples
            .iter()
            .filter(|s| s.stage == stage)
            .map(|s| s.elapsed_us)
            .collect();
        per_stage.insert(stage, stats(&vals));
    }
    serde_json::json!({
        "per_stage": per_stage,
        "raw": samples.iter().map(|s| serde_json::json!({
            "stage": s.stage,
            "elapsed_us": s.elapsed_us,
            "clip_id": s.clip_id,
        })).collect::<Vec<_>>(),
    })
}

pub fn reset() {
    if let Ok(mut r) = SLOT_RING.lock() {
        r.clear();
    }
    if let Ok(mut r) = TIMELINE_RING.lock() {
        r.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentiles_are_clamped_and_ordered() {
        let v = [10u64, 20, 30, 40, 50];
        assert_eq!(percentile(&v, 0.0), 10);
        assert_eq!(percentile(&v, 1.0), 50);
        assert_eq!(percentile(&v, 0.5), 30);
        assert_eq!(percentile(&[], 0.5), 0);
    }

    fn find(id: u64) -> SlotSample {
        SLOT_RING
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.request_id == id)
            .cloned()
            .expect("sample recorded")
    }

    #[test]
    fn begin_on_records_the_explicit_lane() {
        // The `OCTAVIUS_AUDIO_LANE=heavy` A/B control must label its samples
        // honestly so a "before" run is not mistaken for the new lane.
        let id = {
            let mut t = SlotTimer::begin_on(SlotOp::AudioExtract, "heavy");
            let id = t.request_id();
            t.acquired();
            t.complete_ok();
            id
        };
        assert_eq!(find(id).lane, "heavy");
    }

    #[test]
    fn slot_timer_records_wait_hold_and_total() {
        let id = {
            let mut t = SlotTimer::begin(SlotOp::Import);
            let id = t.request_id();
            t.acquired();
            std::thread::sleep(std::time::Duration::from_millis(2));
            t.complete_ok();
            id
        };
        let s = find(id);
        assert_eq!(s.op, "import");
        assert!(s.ok, "a completed operation is recorded ok");
        assert!(s.hold_us >= 1_000, "hold spans the sleep: {}", s.hold_us);
        assert!(s.total_us >= s.hold_us + s.wait_us);
    }

    #[test]
    fn an_aborted_operation_is_recorded_not_ok() {
        let id = {
            let t = SlotTimer::begin(SlotOp::Thumbnail);
            let id = t.request_id();
            drop(t); // never acquired, never completed
            id
        };
        let s = find(id);
        assert_eq!(s.op, "thumbnail");
        assert!(!s.ok, "an aborted operation is not a success");
        assert_eq!(s.hold_us, 0, "never acquired → no hold");
    }
}
