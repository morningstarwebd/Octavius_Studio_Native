use crate::*;

/// Phase timings collected by the render loop (Fix 6 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â measurement only).
///
/// The render loop runs at frame rate, so per-frame timings must not be logged
/// per frame: that would either spam stderr or need throttling that distorts the
/// very numbers being collected. Instead each tap accumulates into a fixed-slot
/// ring, and `octavius_perf_snapshot` drains it on demand for the manual test.
///
/// Fixed slots (no allocation, no lock ordering concerns, safe to call from the
/// render thread): last sample plus an exponentially weighted mean, which is
/// what makes a per-frame jitter spike visible without storing every frame.
///
/// Phase 0: a LAST value cannot answer a frame-budget question. "40ms on the
/// last frame" is indistinguishable from "40ms every frame" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â one slow frame
/// versus a renderer that simply cannot keep up. Each phase therefore also keeps
/// a fixed-size ring of recent samples so the snapshot can report p50/p95/max
/// over real playback, which is the only form in which the number can be
/// compared against `frame_deadline(fps)`.
#[derive(Default)]
pub struct PerfCounters {
    /// Last observed duration per phase, in microseconds.
    pub last_us: parking_lot::Mutex<std::collections::HashMap<&'static str, u64>>,
    /// Monotonic event counters (emitted / dropped-stale / overrun). Kept next
    /// to the timings so one snapshot answers both "where is the time going"
    /// and "is the preview falling behind".
    pub counts: parking_lot::Mutex<std::collections::HashMap<&'static str, u64>>,
    /// Recent samples per phase, for percentiles. Bounded and allocation-free
    /// after first use: each phase allocates its ring once, then only overwrites
    /// slots.
    samples: parking_lot::Mutex<std::collections::HashMap<&'static str, PhaseSamples>>,
    /// Achieved frame rate over a rolling window.
    ///
    /// WHY THIS IS NOT A COUNTER DIVISION. `render-loop.published` is monotonic
    /// since process start, so dividing it by uptime averages over every paused
    /// period, every park, and every project the user has opened ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â it cannot
    /// answer "how fast is it playing RIGHT NOW", which is the only question
    /// that matters when the symptom is a slideshow. Publications are counted
    /// into a window that is reset on read, and the rate is scaled by the
    /// window's real elapsed time.
    throughput: parking_lot::Mutex<ThroughputWindow>,
    /// Bounded per-frame stage stamps (Phase 0 playback instrumentation).
    pub frame_latency: FrameLatencyAccumulator,
}

const FRAME_LATENCY_SLOTS: usize = 120;

struct FrameLatencyInner {
    samples: std::collections::VecDeque<(ner_protocol::perf::FrameTimings, &'static str, i64)>,
    decisions: std::collections::HashMap<&'static str, u64>,
    presented: u64,
    dropped: u64,
    held: u64,
}

impl Default for FrameLatencyInner {
    fn default() -> Self {
        Self {
            // Preallocated once: the hot path never allocates after warmup.
            samples: std::collections::VecDeque::with_capacity(FRAME_LATENCY_SLOTS),
            decisions: std::collections::HashMap::new(),
            presented: 0,
            dropped: 0,
            held: 0,
        }
    }
}

/// Fixed-capacity accumulator of completed frame timings. Measurement only:
/// no presentation decision reads this state.
#[derive(Default)]
pub struct FrameLatencyAccumulator {
    inner: parking_lot::Mutex<FrameLatencyInner>,
}

fn nearest_rank_us(values: &mut [u64], percentile: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let rank = ((percentile / 100.0) * values.len() as f64).ceil() as usize;
    values[rank.saturating_sub(1).min(values.len() - 1)]
}

impl FrameLatencyAccumulator {
    pub(crate) fn record_frame(
        &self,
        timings: ner_protocol::perf::FrameTimings,
        decision: &'static str,
        age_us: i64,
    ) {
        let mut inner = self.inner.lock();
        if inner.samples.len() >= FRAME_LATENCY_SLOTS {
            inner.samples.pop_front();
        }
        inner.samples.push_back((timings, decision, age_us));
        *inner.decisions.entry(decision).or_insert(0) += 1;
        match decision {
            "Present" | "PresentLate" => inner.presented += 1,
            "Drop" => inner.dropped += 1,
            "HoldPrevious" => inner.held += 1,
            _ => {}
        }
    }

    /// Flat numeric keys compatible with the existing `HashMap<String, u64>` snapshot.
    pub(crate) fn stats(&self) -> std::collections::HashMap<String, u64> {
        use std::time::Instant;
        let inner = self.inner.lock();
        let mut decode_to_eval: Vec<u64> = Vec::new();
        let mut composite: Vec<u64> = Vec::new();
        let mut ring_wait: Vec<u64> = Vec::new();
        let mut gate: Vec<u64> = Vec::new();
        let mut ages: Vec<u64> = Vec::new();
        let delta = |a: Option<Instant>, b: Option<Instant>| -> Option<u64> {
            match (a, b) {
                (Some(from), Some(to)) => Some(to.saturating_duration_since(from).as_micros() as u64),
                _ => None,
            }
        };
        for (t, _, age) in inner.samples.iter() {
            if let Some(v) = delta(t.decode_complete_at, t.eval_start_at) {
                decode_to_eval.push(v);
            }
            if let Some(v) = delta(t.eval_start_at, t.readback_complete_at) {
                composite.push(v);
            }
            if let Some(v) = delta(t.ring_publish_at, t.delivery_take_at) {
                ring_wait.push(v);
            }
            if let Some(v) = delta(t.delivery_take_at, t.ipc_send_at) {
                gate.push(v);
            }
            ages.push((*age).max(0) as u64);
        }
        let mut out = std::collections::HashMap::new();
        for (name, values) in [
            ("frame.decode_to_eval", &mut decode_to_eval),
            ("frame.composite", &mut composite),
            ("frame.ring_wait", &mut ring_wait),
            ("frame.gate", &mut gate),
            ("frame.gate_age", &mut ages),
        ] {
            out.insert(format!("{name}.p50_us"), nearest_rank_us(values, 50.0));
            out.insert(format!("{name}.p95_us"), nearest_rank_us(values, 95.0));
            out.insert(format!("{name}.max_us"), values.iter().copied().max().unwrap_or(0));
        }
        out.insert("frame.presented".into(), inner.presented);
        out.insert("frame.dropped".into(), inner.dropped);
        out.insert("frame.held".into(), inner.held);
        for (decision, count) in inner.decisions.iter() {
            out.insert(format!("frame.decision.{decision}"), *count);
        }
        out
    }
}

/// Rolling publication-rate window (measurement only).
#[derive(Debug, Default)]
pub(crate) struct ThroughputWindow {
    /// Publications counted in the current window.
    published: u64,
    /// When the current window opened. `None` until the first publication, so
    /// the window is measured from real traffic rather than from process start.
    started: Option<std::time::Instant>,
    /// Last reported rate, so a read between publications still answers.
    last_fps_milli: u64,
}

impl ThroughputWindow {
    /// Count one publication.
    fn note_publish(&mut self) {
        let now = std::time::Instant::now();
        let started = *self.started.get_or_insert(now);
        // A window that has been open far longer than any plausible playback
        // rate has gone stale (playback stopped); rebase it on new traffic so
        // the next read reports a real rate instead of a decaying average.
        if now.saturating_duration_since(started) > std::time::Duration::from_secs(10) {
            self.started = Some(now);
        }
        self.published += 1;
    }

    /// Achieved frames per second, scaled ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â1000 so a sub-1 fps reading is still
    /// visible in a `u64` snapshot map.
    fn read_fps_milli(&mut self) -> u64 {
        let now = std::time::Instant::now();
        let Some(started) = self.started else {
            return 0;
        };
        let elapsed_ms = now.saturating_duration_since(started).as_millis() as u64;
        // Below 200ms the window is too short to divide by: a 1-frame window
        // would report an enormous, meaningless rate.
        if elapsed_ms < 200 {
            return self.last_fps_milli;
        }
        let fps_milli = (self.published as u128 * 1_000_000 / elapsed_ms as u128) as u64;
        self.published = 0;
        self.started = Some(now);
        self.last_fps_milli = fps_milli;
        fps_milli
    }
}

/// How many recent samples per phase the percentile window keeps.
///
/// 128 samples is a little over four seconds at 30fps ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â long enough to cover a
/// clip boundary, short enough that a phase which stopped running ages out of
/// the answer instead of reporting a stale p95 forever.
const PHASE_SAMPLE_RING: usize = 128;

/// Fixed-size sample ring for one phase.
#[derive(Debug, Clone)]
pub(crate) struct PhaseSamples {
    values: Vec<u64>,
    cursor: usize,
    len: usize,
}

impl PhaseSamples {
    fn new() -> Self {
        Self {
            values: vec![0; PHASE_SAMPLE_RING],
            cursor: 0,
            len: 0,
        }
    }

    fn push(&mut self, value: u64) {
        self.values[self.cursor] = value;
        self.cursor = (self.cursor + 1) % PHASE_SAMPLE_RING;
        if self.len < PHASE_SAMPLE_RING {
            self.len += 1;
        }
    }

    /// p50 / p95 / max over the recorded window. Percentiles use the
    /// nearest-rank method on a sorted copy: no interpolation, so a reported
    /// value is always a duration that actually occurred.
    fn percentiles(&self) -> Option<(u64, u64, u64)> {
        if self.len == 0 {
            return None;
        }
        let mut sorted: Vec<u64> = self.values[..self.len].to_vec();
        sorted.sort_unstable();
        let p50 = sorted[((self.len as f64) * 0.50).floor() as usize];
        let p95 = sorted[((self.len as f64) * 0.95).floor() as usize];
        let max = sorted[self.len - 1];
        Some((p50, p95, max))
    }
}

impl PerfCounters {
    pub(crate) fn record(&self, phase: &'static str, micros: u64) {
        {
            let mut last_us = self.last_us.lock();
            last_us.insert(phase, micros);
        }
        let mut samples = self.samples.lock();
        samples
            .entry(phase)
            .or_insert_with(PhaseSamples::new)
            .push(micros);
    }

    pub(crate) fn increment(&self, counter: &'static str) {
        self.increment_by(counter, 1);
    }

    pub(crate) fn increment_by(&self, counter: &'static str, count: u64) {
        *self.counts.lock().entry(counter).or_insert(0) += count;
    }

    /// Read one monotonic counter. Measurement only: used by the per-second
    /// `[SUPPLY]` record so one line carries every stage's counter without a
    /// second snapshot call.
    pub(crate) fn counter(&self, counter: &str) -> u64 {
        *self.counts.lock().get(counter).unwrap_or(&0)
    }

    /// Record one frameÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢s staged render costs. Measurement only: the worker
    /// already has the frame, so recording cannot change pixels or scheduling.
    pub(crate) fn record_timing(&self, timing: &PreviewTiming) {
        for (phase, micros) in timing.counter_samples() {
            self.record(phase, micros);
        }
        // Backend share. The `path=cpu|gpu` on a summary line proves ONE frame
        // rendered where; these counters prove the session — a GPU session that
        // silently degrades to CPU (per-frame executor failures falling back)
        // shows up in `octavius_perf_snapshot` even when nobody is reading the
        // logs. Keyed `render.frames.*` so they sort next to the render phases.
        self.increment(match timing.backend() {
            octavius_playback::scene::PreviewBackend::Gpu => "render.frames.gpu",
            octavius_playback::scene::PreviewBackend::Cpu => "render.frames.cpu",
        });
    }

    /// Percentile view of every phase that has samples.
    ///
    /// Keys are `"<phase>.p50"`, `"<phase>.p95"` and `"<phase>.max"`, in
    /// microseconds, so a caller can read a p95 without parsing a structure.
    pub(crate) fn percentile_samples(&self) -> std::collections::HashMap<String, u64> {
        let samples = self.samples.lock();
        let mut out = std::collections::HashMap::new();
        for (phase, ring) in samples.iter() {
            if let Some((p50, p95, max)) = ring.percentiles() {
                out.insert(format!("{phase}.p50"), p50);
                out.insert(format!("{phase}.p95"), p95);
                out.insert(format!("{phase}.max"), max);
            }
        }
        out
    }

    /// Count one published frame toward the rolling rate window.
    pub(crate) fn note_publish(&self) {
        self.throughput.lock().note_publish();
    }

    /// Achieved frames per second ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â1000 over the rolling window.
    pub(crate) fn achieved_fps_milli(&self) -> u64 {
        self.throughput.lock().read_fps_milli()
    }
}

/// Record a per-frame phase duration. Takes the start `Instant` so the tap site
/// stays a single call; the `Instant::now()` cost is the same as any timer.
pub(crate) fn trace_perf(state: &AppState, phase: &'static str, start: std::time::Instant) {
    state.perf.record(phase, start.elapsed().as_micros() as u64);
}

/// Bump a monotonic render-loop event counter (emitted / dropped-stale /
/// overrun). Single call at the site, like `trace_perf`.
pub(crate) fn trace_counter(state: &AppState, counter: &'static str) {
    state.perf.increment(counter);
}

