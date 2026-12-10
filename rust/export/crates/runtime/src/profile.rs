//! Low-overhead, opt-in stage timing for the export pipeline.
//!
//! Nothing is measured unless `OCTAVIUS_EXPORT_PROFILE` is set in the
//! environment. When it is unset, [`StageGuard::new`] stores `None` and its
//! `Drop` is a no-op — no allocation, no lock, no `Instant::now` on the frame
//! path. This matters because the profile must not distort the profile.
//!
//! Timers are aggregated (call count, total, max), not logged per frame.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static ENABLED: OnceLock<AtomicBool> = OnceLock::new();
static DATA: OnceLock<Mutex<BTreeMap<&'static str, Accum>>> = OnceLock::new();
static COUNTS: OnceLock<Mutex<BTreeMap<&'static str, u64>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, Default)]
struct Accum {
    calls: u64,
    total: Duration,
    min: Option<Duration>,
    max: Duration,
}

/// One aggregated stage measurement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageStat {
    pub stage: &'static str,
    pub calls: u64,
    pub total_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub avg_ms: f64,
}

/// An aggregated integer measurement (bytes, frames, backend selections).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CounterStat {
    pub name: &'static str,
    pub value: u64,
}

pub fn enabled() -> bool {
    ENABLED
        .get_or_init(|| {
            AtomicBool::new(
                std::env::var_os("OCTAVIUS_EXPORT_PROFILE").is_some()
                    && std::env::var("OCTAVIUS_EXPORT_PROFILE").as_deref() != Ok("0"),
            )
        })
        .load(Ordering::Relaxed)
}

fn data() -> &'static Mutex<BTreeMap<&'static str, Accum>> {
    DATA.get_or_init(|| Mutex::new(BTreeMap::new()))
}

fn counts() -> &'static Mutex<BTreeMap<&'static str, u64>> {
    COUNTS.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Record a sub-stage duration already measured by a lower layer (for example
/// the renderer's per-node microsecond timings). It is opt-in exactly like the
/// drop guards: disabled runs pay one predictable boolean check.
pub fn record_us(stage: &'static str, micros: u64) {
    if !enabled() {
        return;
    }
    record_us_inner(stage, micros);
}

fn record_us_inner(stage: &'static str, micros: u64) {
    let elapsed = Duration::from_micros(micros);
    if let Ok(mut map) = data().lock() {
        let a = map.entry(stage).or_default();
        a.calls += 1;
        a.total += elapsed;
        a.min = Some(a.min.map_or(elapsed, |m| m.min(elapsed)));
        a.max = a.max.max(elapsed);
    }
}

/// Accumulate an integer counter (bytes read back, frames encoded, backend
/// selections). Never a floating-point estimate.
pub fn record_count(name: &'static str, value: u64) {
    if !enabled() {
        return;
    }
    record_count_inner(name, value);
}

fn record_count_inner(name: &'static str, value: u64) {
    if let Ok(mut map) = counts().lock() {
        *map.entry(name).or_default() += value;
    }
}

/// Drop guard that records elapsed time into the named stage.
#[must_use = "a dropped StageGuard record is what produces the measurement"]
pub struct StageGuard {
    stage: &'static str,
    start: Option<Instant>,
}

impl StageGuard {
    pub fn new(stage: &'static str) -> Self {
        Self {
            stage,
            start: enabled().then(Instant::now),
        }
    }
}

impl Drop for StageGuard {
    fn drop(&mut self) {
        let Some(start) = self.start else { return };
        let elapsed = start.elapsed();
        if let Ok(mut map) = data().lock() {
            let a = map.entry(self.stage).or_default();
            a.calls += 1;
            a.total += elapsed;
            a.min = Some(a.min.map_or(elapsed, |m| m.min(elapsed)));
            a.max = a.max.max(elapsed);
        }
    }
}

/// Clear all accumulated measurements (call once before a benchmark run).
pub fn reset() {
    if let Ok(mut map) = data().lock() {
        map.clear();
    }
    if let Ok(mut map) = counts().lock() {
        map.clear();
    }
}

/// Snapshot the aggregate, sorted by stage name for stable reports.
pub fn snapshot() -> Vec<StageStat> {
    data()
        .lock()
        .map(|map| {
            map.iter()
                .map(|(&stage, a)| StageStat {
                    stage,
                    calls: a.calls,
                    total_ms: a.total.as_secs_f64() * 1000.0,
                    min_ms: a.min.unwrap_or(a.max).as_secs_f64() * 1000.0,
                    max_ms: a.max.as_secs_f64() * 1000.0,
                    avg_ms: a.total.as_secs_f64() * 1000.0 / a.calls.max(1) as f64,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Snapshot integer counters, sorted by name.
pub fn counter_snapshot() -> Vec<CounterStat> {
    counts()
        .lock()
        .map(|map| {
            map.iter()
                .map(|(&name, &value)| CounterStat { name, value })
                .collect()
        })
        .unwrap_or_default()
}

/// Emit the aggregated profile summary (stages + counters) when profiling
/// is enabled. Called once per export job after the frame loop. Disabled
/// runs pay one boolean check and log nothing.
pub fn log_summary_if_enabled() {
    if !enabled() {
        return;
    }
    for stat in snapshot() {
        tracing::info!(
            target: "ner_runtime::profile",
            stage = %stat.stage,
            calls = stat.calls,
            total_ms = stat.total_ms,
            avg_ms = stat.avg_ms,
            max_ms = stat.max_ms,
            "export profile stage",
        );
    }
    for counter in counter_snapshot() {
        tracing::info!(
            target: "ner_runtime::profile",
            counter = %counter.name,
            value = counter.value,
            "export profile counter",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_guards_do_not_create_entries() {
        // The env var is process-global; this test only asserts the guard type
        // is usable and that a snapshot is always well-formed.
        let _g = StageGuard::new("test_stage");
        drop(_g);
        for s in snapshot() {
            assert!(s.calls > 0);
            assert!(s.total_ms >= 0.0);
        }
    }

    #[test]
    fn stats_are_sorted_and_have_consistent_aggregates() {
        reset();
        {
            let _a = StageGuard::new("zeta");
            let _b = StageGuard::new("alpha");
        }
        let s = snapshot();
        assert!(s.windows(2).all(|w| w[0].stage <= w[1].stage));
        for stat in s {
            assert!((stat.avg_ms - stat.total_ms / stat.calls as f64).abs() < 1e-9);
            assert!(stat.min_ms <= stat.max_ms);
        }
    }

    #[test]
    fn recorded_microsecond_stages_keep_min_and_max_distinct() {
        reset();
        record_us_inner("raster.media_fetch", 100);
        record_us_inner("raster.media_fetch", 900);
        let s = snapshot()
            .into_iter()
            .find(|s| s.stage == "raster.media_fetch")
            .expect("recorded stage must be in the snapshot");
        assert_eq!(s.calls, 2);
        assert!((s.min_ms - 0.1).abs() < 1e-9);
        assert!((s.max_ms - 0.9).abs() < 1e-9);
        assert!((s.total_ms - 1.0).abs() < 1e-9);
    }

    #[test]
    fn counters_accumulate_and_reset_clears_them() {
        reset();
        record_count_inner("frame.readback_bytes", 4096);
        record_count_inner("frame.readback_bytes", 1024);
        record_count_inner("backend.gpu_frames", 1);
        let c = counter_snapshot();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].name, "backend.gpu_frames");
        assert_eq!(c[1].value, 5120);
        reset();
        assert!(counter_snapshot().is_empty());
    }
}
