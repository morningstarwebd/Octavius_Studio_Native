//! Sustained 4K live-decoder stability verification (opt-in, release).
//!
//! Verifies the repaired live-window lifecycle (`a2c8780b6`) over >60 s of
//! playback, including repeated crossings of the WINDOW_ADVANCE_MAX_FRAMES
//! boundary, a genuine backward seek, forward seeks, pause/resume, EOF and
//! recovery. The repair (1920 decode cap, 480-frame advance bound) is NOT
//! modified by this harness.
//!
//! Run:
//!   OCTAVIUS_AB_MEDIA=<3840x2160.mp4> OCTAVIUS_PREVIEW_PERF=1 \
//!   cargo test --manifest-path rust/export/Cargo.toml --release -p ner-decoder \
//!     --test live_coverage_4k_sustain -- --ignored --nocapture

use ner_decoder::{FrameProvider, StreamingVideoProvider};
use ner_protocol::perf::perf;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn pct(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() { return 0; }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}
fn line(name: &str, s: &[u64]) {
    if s.is_empty() { println!("  {name:>28}: n=0"); return; }
    let mut v = s.to_vec(); v.sort_unstable();
    let mean = v.iter().sum::<u64>() as f64 / v.len() as f64;
    println!("  {name:>28}: n={} mean={mean:.1}us p50={}us p95={}us max={}us",
        v.len(), pct(&v, 0.5), pct(&v, 0.95), *v.last().unwrap());
}

#[test]
#[ignore = "opt-in sustained 4K live verification; set OCTAVIUS_AB_MEDIA first"]
fn live_4k_sustained_stability() {
    let media = PathBuf::from(std::env::var("OCTAVIUS_AB_MEDIA").expect("set OCTAVIUS_AB_MEDIA"));
    assert!(media.is_file(), "media missing: {}", media.display());
    let edge: u32 = std::env::var("OCTAVIUS_AB_EDGE").ok().and_then(|v| v.parse().ok()).unwrap_or(1920);
    let fps = 25.0_f64;
    let frame_ms = 1000.0 / fps;
    let duration_ms = 43_800.0_f64;
    // Mirror production live decode cap.
    const LIVE_MAX_DECODE_EDGE: u32 = 1920;
    let effective_edge = edge.min(LIVE_MAX_DECODE_EDGE);
    std::env::set_var("OCTAVIUS_PREVIEW_MAX_EDGE", effective_edge.to_string());

    let provider = Arc::new(
        StreamingVideoProvider::open_blocking_with_timeout(&media, Duration::from_secs(30))
            .expect("open 4K streaming provider"),
    );
    perf().set_enabled(true);
    perf().clear_decode_samples();

    let target_us = Arc::new(AtomicU64::new(0));
    let warm_run = Arc::new(AtomicBool::new(true));
    let paused = Arc::new(AtomicBool::new(false));
    let consumer = "sustain-clip".to_string();

    let wp = Arc::clone(&provider);
    let wt = Arc::clone(&target_us);
    let wr = Arc::clone(&warm_run);
    let wpause = Arc::clone(&paused);
    let wconsumer = consumer.clone();
    let warmer = std::thread::Builder::new().name("sustain-warmer".into()).spawn(move || {
        while wr.load(Ordering::Acquire) {
            if !wpause.load(Ordering::Acquire) {
                let t_ms = wt.load(Ordering::Relaxed) as f64 / 1000.0;
                for step in 0..=3 {
                    wp.prime_for_consumer(&wconsumer, t_ms + frame_ms * f64::from(step));
                }
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }).expect("warmer spawn");

    // Shared metrics accumulators.
    let stats = Arc::new(Mutex::new(Stats::default()));
    let tick_intervals: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new(Vec::new()));
    let warm_peek_us: Arc<Mutex<Vec<u64>>> = Arc::new(Mutex::new(Vec::new()));
    let pts_errors: Arc<Mutex<Vec<f64>>> = Arc::new(Mutex::new(Vec::new()));

    let set_target = |t_ms: f64, s: &Arc<Mutex<Stats>>| {
        target_us.store((t_ms * 1000.0).max(0.0) as u64, Ordering::Relaxed);
        let _ = s;
    };
    let tick = |phase: &str, t_ms: f64, start: &Instant, last: &mut Instant,
                stats: &Arc<Mutex<Stats>>| {
        let now = Instant::now();
        tick_intervals.lock().unwrap().push(now.duration_since(*last).as_micros() as u64);
        *last = now;
        target_us.store((t_ms * 1000.0).max(0.0) as u64, Ordering::Relaxed);
        let p0 = Instant::now();
        let frame = provider.try_get_frame_for(&consumer, t_ms);
        let peek = p0.elapsed().as_micros() as u64;
        let mut st = stats.lock().unwrap();
        st.ticks += 1;
        match frame {
            Some(f) => {
                st.hits += 1;
                if st.first_frame_us == 0 { st.first_frame_us = start.elapsed().as_micros() as u64; }
                warm_peek_us.lock().unwrap().push(peek);
                let err = (f.pts_ms - t_ms).abs();
                if err > frame_ms * 0.5 { pts_errors.lock().unwrap().push(err); }
                st.max_pts_ms = st.max_pts_ms.max(f.pts_ms);
            }
            None => {
                st.misses += 1;
                if st.first_frame_us == 0 { st.cold_misses += 1; }
            }
        }
        let _ = phase;
    };

    // Phase 1: monotonic forward playback 0 -> duration (one full source pass).
    let start = Instant::now();
    let mut last = Instant::now();
    let mut wall = 0.0_f64;
    while wall < duration_ms {
        tick("monotonic", wall, &start, &mut last, &stats);
        let next = start + Duration::from_secs_f64(((tick_count(&stats) as f64) * frame_ms) / 1000.0);
        if let Some(w) = next.checked_duration_since(Instant::now()) { std::thread::sleep(w); }
        wall = start.elapsed().as_secs_f64() * 1000.0;
    }
    let d1 = stats.lock().unwrap().clone();

    // Phase 2: EOF / loop recovery — wrap the wall-clock playhead back to 0.
    let wrap_start = Instant::now();
    let mut wrap_last = Instant::now();
    let mut t = 0.0_f64;
    while wrap_start.elapsed() < Duration::from_secs(6) {
        tick("loop", t, &start, &mut wrap_last, &stats);
        std::thread::sleep(Duration::from_millis(40));
        t += frame_ms;
        if t > duration_ms { t = 0.0; }
    }

    // Phase 3: genuine backward seek 40s -> 5s (obsolete window must not serve).
    set_target(40_000.0, &stats);
    std::thread::sleep(Duration::from_millis(600));
    let seek_back_start = Instant::now();
    let mut sb_last = Instant::now();
    for _ in 0..40 {
        tick("backward-seek", 5_000.0, &seek_back_start, &mut sb_last, &stats);
        std::thread::sleep(Duration::from_millis(40));
    }
    // Every returned frame's PTS is checked in `tick`; any error is collected
    // in `pts_errors` and asserted at the end. Count hits in this phase only.
    let sb_hits = stats.lock().unwrap().hits - d1.hits;

    // Phase 4: forward seeks crossing the 480-frame boundary (19.2s @25fps).
    for target in [25_000.0_f64, 43_000.0, 3_000.0, 40_000.0] {
        set_target(target, &stats);
        let mut fs_last = Instant::now();
        for _ in 0..20 {
            tick("forward-seek", target, &start, &mut fs_last, &stats);
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    // Phase 5: pause (no priming/peek), then resume at a new position.
    paused.store(true, Ordering::Release);
    std::thread::sleep(Duration::from_millis(2000));
    paused.store(false, Ordering::Release);
    set_target(12_000.0, &stats);
    let mut rs_last = Instant::now();
    for _ in 0..60 {
        tick("resume", 12_000.0 + (rs_last.elapsed().as_secs_f64() * 1000.0), &start, &mut rs_last, &stats);
        std::thread::sleep(Duration::from_millis(40));
    }

    // Ensure total wall time >= 60s (pad with continued playback if needed).
    while start.elapsed() < Duration::from_secs(62) {
        let t = (start.elapsed().as_secs_f64() * 1000.0) % duration_ms;
        let mut pl_last = Instant::now();
        tick("pad", t, &start, &mut pl_last, &stats);
        std::thread::sleep(Duration::from_millis(40));
    }

    warm_run.store(false, Ordering::Release);
    warmer.join().expect("warmer join");

    let d = stats.lock().unwrap().clone();
    let diag = provider.stream_diagnostics().unwrap_or_default();
    let samples = perf().decode_samples();
    let mut miss_reasons: std::collections::BTreeMap<String, u64> = Default::default();
    let mut coverage: Vec<u64> = Vec::new();
    let mut spawn_at: Vec<u64> = Vec::new();
    for s in &samples {
        match s.event_kind.as_str() {
            "peek" => {
                if !s.hit && !s.miss_reason.is_empty() { *miss_reasons.entry(s.miss_reason.clone()).or_default() += 1; }
                if s.buffer_coverage_ms > 0.0 { coverage.push(s.buffer_coverage_ms.round().max(0.0) as u64); }
            }
            "spawn" => spawn_at.push(s.at_ms),
            _ => {}
        }
    }

    println!("=== SUSTAINED 4K LIVE VERIFICATION — edge={effective_edge}, wall={:?} ===", start.elapsed());
    println!("  PHASE1 monotonic: ticks={} hits={} misses={}", d1.ticks, d1.hits, d1.misses);
    println!("  TOTAL: ticks={} hits={} misses={} hit_rate={:.1}%", d.ticks, d.hits, d.misses,
        if d.ticks == 0 { 0.0 } else { d.hits as f64 * 100.0 / d.ticks as f64 });
    println!("  diagnostics: try_hits={} try_misses={} restarts={} live_windows={} deferrals={} recycled={}",
        diag.try_hits, diag.try_misses, diag.restarts, diag.live_windows, diag.capacity_deferrals, diag.recycled_windows);
    println!("  cold first frame after {}us; cold misses={}; spawn events={}", d.first_frame_us, d.cold_misses, spawn_at.len());
    println!("  backward-seek phase hits={}", sb_hits);
    println!("  miss reasons: {:?}", miss_reasons);
    line("tick interval", &tick_intervals.lock().unwrap());
    line("warm peek cost", &warm_peek_us.lock().unwrap());
    line("buffer coverage ms", &coverage);
    // Single lock acquisition: two `lock()` calls in ONE println! expression
    // deadlock because the first guard lives to the end of the statement.
    let pts_errs = pts_errors.lock().unwrap();
    println!("  pts errors (|pts-target|>0.5 frame): count={} max={:.3}ms",
        pts_errs.len(), pts_errs.iter().cloned().fold(0.0_f64, f64::max));
    let pts_err_empty = pts_errs.is_empty();
    drop(pts_errs);
    println!("  max returned PTS={:.1}ms (source {:.1}ms)", d.max_pts_ms, duration_ms);
    println!("  UNMEASURED: process count/memory (external capture), WebView paint, CPU/GPU utilisation.");

    // Acceptance assertions (do NOT require zero cold-start misses).
    assert!(d.first_frame_us > 0, "a usable frame must eventually be produced");
    assert!(diag.restarts <= 20, "no restart/respawn feedback loop (got {})", diag.restarts);
    assert!(diag.capacity_deferrals == 0 && diag.recycled_windows == 0, "bounded window policy must not defer/recycle");
    assert!(pts_err_empty, "no frame may serve a wrong source PTS");
    assert!(d.max_pts_ms <= duration_ms + frame_ms, "no frame beyond source duration");
    assert!(d.hits > d.cold_misses, "steady-state hits must exceed cold misses");
    perf().set_enabled(false);
}

fn tick_count(s: &Arc<Mutex<Stats>>) -> u64 { s.lock().unwrap().ticks }

#[derive(Clone, Default)]
struct Stats {
    ticks: u64,
    hits: u64,
    misses: u64,
    first_frame_us: u64,
    cold_misses: u64,
    max_pts_ms: f64,
}
