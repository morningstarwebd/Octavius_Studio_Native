//! Opt-in release harness for the LIVE 4K decoder-window coverage path.
//!
//! Unlike `ab_4k_live_path` (which drives the BLOCKING get_frame path), this
//! harness sets up the same producer/consumer arrangement as the real preview:
//! a live `try_get_frame_for` consumer advances with a wall-clock playhead, and
//! a background warmer primes the decoder ahead of it. This is the arrangement
//! that produced the packaged-release failure (202 misses, 13 restarts), so it
//! is the one that must be measured before and after any lifecycle repair.
//!
//! Run (release, with sampling enabled):
//!   OCTAVIUS_AB_MEDIA=<3840x2160.mp4> OCTAVIUS_PREVIEW_PERF=1 \
//!   cargo test --manifest-path rust/export/Cargo.toml --release -p ner-decoder \
//!     --test live_coverage_4k -- --ignored --nocapture

use ner_decoder::{FrameProvider, StreamingVideoProvider};
use ner_protocol::perf::perf;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn pct(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn line(name: &str, samples: &[u64]) {
    if samples.is_empty() {
        println!("  {name:>26}: n=0");
        return;
    }
    let mut s = samples.to_vec();
    s.sort_unstable();
    let mean = s.iter().sum::<u64>() as f64 / s.len() as f64;
    println!(
        "  {name:>26}: n={} mean={mean:.1}us p50={}us p95={}us max={}us",
        s.len(),
        pct(&s, 0.5),
        pct(&s, 0.95),
        *s.last().unwrap()
    );
}

#[test]
#[ignore = "opt-in 4K live coverage harness; set OCTAVIUS_AB_MEDIA first"]
fn live_4k_window_coverage() {
    let media = PathBuf::from(std::env::var("OCTAVIUS_AB_MEDIA").expect("set OCTAVIUS_AB_MEDIA"));
    assert!(media.is_file(), "media missing: {}", media.display());
    let edge: u32 = std::env::var("OCTAVIUS_AB_EDGE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(960);
    let duration_ms: f64 = std::env::var("OCTAVIUS_AB_DURATION_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6000.0);
    let fps = 25.0_f64;
    let frame_ms = 1000.0 / fps;
    let consumer: String = std::env::var("OCTAVIUS_AB_CONSUMER").unwrap_or_default();
    let tick_delay_ms: u64 = std::env::var("OCTAVIUS_AB_TICK_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    // Mirror production's live decode cap (preview_loop/render.rs):
    // LIVE_MAX_DECODE_EDGE = 1920. An env override above this is clamped for
    // the LIVE path exactly as the shell clamps its typed config.
    const LIVE_MAX_DECODE_EDGE: u32 = 1920;
    let effective_edge = edge.min(LIVE_MAX_DECODE_EDGE);
    println!("[harness] requested edge={edge} -> effective live edge={effective_edge}");
    std::env::set_var("OCTAVIUS_PREVIEW_MAX_EDGE", effective_edge.to_string());

    let provider = Arc::new(
        StreamingVideoProvider::open_blocking_with_timeout(&media, Duration::from_secs(30))
            .expect("open 4K streaming provider"),
    );
    perf().set_enabled(true);
    perf().clear_decode_samples();

    let stop = Arc::new(AtomicBool::new(false));
    let warm_target_us = Arc::new(AtomicU64::new(0));
    let warm_provider = Arc::clone(&provider);
    let warm_stop = Arc::clone(&stop);
    let warm_target = Arc::clone(&warm_target_us);
    let warm_consumer = consumer.clone();
    let warmer = std::thread::Builder::new()
        .name("ab-live-warmer".into())
        .spawn(move || {
            while !warm_stop.load(Ordering::Acquire) {
                let t_ms = warm_target.load(Ordering::Relaxed) as f64 / 1000.0;
                // Mirror queue_fast_path_warm_requests: current + 3 lead frames.
                for step in 0..=3 {
                    warm_provider.prime_for_consumer(&warm_consumer, t_ms + frame_ms * f64::from(step));
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        })
        .expect("warmer spawn");

    let start = Instant::now();
    let mut ticks = 0u64;
    let mut hits = 0u64;
    let mut misses = 0u64;
    let mut first_frame_us = 0u64;
    let mut tick_intervals: Vec<u64> = Vec::new();
    let mut peek_us: Vec<u64> = Vec::new();
    let mut last_tick = Instant::now();
    loop {
        let playhead_ms = start.elapsed().as_secs_f64() * 1000.0;
        if playhead_ms > duration_ms {
            break;
        }
        let now = Instant::now();
        tick_intervals.push(now.duration_since(last_tick).as_micros() as u64);
        last_tick = now;
        warm_target_us.store((playhead_ms * 1000.0) as u64, Ordering::Relaxed);
        let p0 = Instant::now();
        let hit = provider.try_get_frame_for(&consumer, playhead_ms).is_some();
        peek_us.push(p0.elapsed().as_micros() as u64);
        if hit {
            hits += 1;
            if first_frame_us == 0 {
                first_frame_us = start.elapsed().as_micros() as u64;
            }
        } else {
            misses += 1;
        }
        ticks += 1;
        // Drive the 25 fps cadence; the playhead above is wall-clock so the
        // decoder sees the same monotonically advancing target as production.
        // Optional per-tick delay simulates the packaged slow render ticks
        // (raster + GPU upload) that let the wall-clock playhead outrun the
        // decoder window's forward coverage.
        if tick_delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(tick_delay_ms));
        }
        let next = start + Duration::from_secs_f64((ticks as f64) * frame_ms / 1000.0);
        if let Some(wait) = next.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
    }
    stop.store(true, Ordering::Release);
    warmer.join().expect("warmer join");

    let diag = provider.stream_diagnostics().unwrap_or_default();
    let samples = perf().decode_samples();
    let mut miss_reasons: std::collections::BTreeMap<String, u64> = Default::default();
    let mut coverage_ms: Vec<u64> = Vec::new();
    let mut spawn_at_ms: Vec<u64> = Vec::new();
    let mut decoded_frames = 0u64;
    let mut served_frames = 0u64;
    for s in &samples {
        match s.event_kind.as_str() {
            "peek" => {
                if !s.hit && !s.miss_reason.is_empty() {
                    *miss_reasons.entry(s.miss_reason.clone()).or_default() += 1;
                }
                if s.buffer_coverage_ms > 0.0 {
                    coverage_ms.push(s.buffer_coverage_ms.round().max(0.0) as u64);
                }
                decoded_frames += s.pushed;
                served_frames += s.served;
            }
            "spawn" => spawn_at_ms.push(s.at_ms),
            _ => {}
        }
    }

    println!("=== LIVE 4K WINDOW COVERAGE — {edge}px edge, {duration_ms:.0}ms, {fps}fps, consumer={consumer:?}, tick_delay={tick_delay_ms}ms ===");
    println!("  MEASURED live-peek: ticks={ticks} hits={hits} misses={misses} hit_rate={:.1}%",
        if ticks == 0 { 0.0 } else { hits as f64 * 100.0 / ticks as f64 });
    println!("  diagnostics: try_hits={} try_misses={} restarts={} live_windows={} deferrals={} recycled={}",
        diag.try_hits, diag.try_misses, diag.restarts, diag.live_windows,
        diag.capacity_deferrals, diag.recycled_windows);
    println!("  first usable frame after {first_frame_us}us; spawn events={}", spawn_at_ms.len());
    println!("  miss reasons: {:?}", miss_reasons);
    println!("  decoded(pushed)={decoded_frames} served={served_frames}");
    line("tick interval", &tick_intervals);
    line("peek cost", &peek_us);
    line("buffer coverage ms", &coverage_ms);
    println!("  UNMEASURED: WebView paint, CPU/GPU utilisation, process count (see external capture).");
    perf().set_enabled(false);
}
