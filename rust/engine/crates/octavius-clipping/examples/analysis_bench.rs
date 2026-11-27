//! Reproducible micro-benchmark for the offline clipping analysis stages.
//!
//! Run (workspace `rust/engine`):
//!   cargo run --release -p octavius-clipping --example analysis_bench
//!   cargo run -p octavius-clipping --example analysis_bench   # debug
//!
//! Measures `pipeline::run` only: no ffmpeg, no model, no network, no disk I/O.
//! Warmup 3 iterations, then n = 7 measured iterations; reports full distribution.

use std::time::{Duration, Instant};

use octavius_clipping::{run, PipelineInput, TimedSentence, TimedWord, PREVIEW_TOP_K};

fn transcript_groups(groups: usize) -> (Vec<TimedSentence>, f64) {
    let mut out = Vec::new();
    for g in 0..groups {
        let base = g as f64 * 50.0;
        let lines = [
            (format!("What is the secret to better focus number {g}?"), 0.0, 5.0),
            ("The process starts with a simple timer and a quiet room.".to_string(), 6.0, 20.0),
            ("You can repeat the timer across a long work session.".to_string(), 21.0, 35.0),
            ("Therefore the takeaway is that focus can be trained.".to_string(), 36.0, 50.0),
        ];
        for (text, from, to) in lines {
            let words = text
                .split_whitespace()
                .enumerate()
                .map(|(i, word)| TimedWord {
                    word: word.to_string(),
                    start_s: base + from + i as f64 * 0.4,
                    end_s: base + from + i as f64 * 0.4 + 0.3,
                    score: 0.9,
                })
                .collect();
            out.push(TimedSentence {
                text,
                start_s: base + from,
                end_s: base + to,
                words,
            });
        }
    }
    (out, groups as f64 * 50.0)
}

fn input_for(groups: usize) -> PipelineInput {
    let (sentences, duration_s) = transcript_groups(groups);
    PipelineInput {
        clip_id: "bench_clip".to_string(),
        asset_fingerprint: "bench-fingerprint".to_string(),
        source_name: "bench_video.mp4".to_string(),
        sentences,
        audio_duration_s: duration_s,
    }
}

fn stats(mut xs: Vec<f64>) -> (f64, f64, f64, f64, f64, f64) {
    xs.sort_by(|a, b| a.total_cmp(b));
    let n = xs.len();
    let pick = |q: f64| {
        let rank = (q * (n as f64 - 1.0)).round() as usize;
        xs[rank.min(n - 1)]
    };
    let mean = xs.iter().sum::<f64>() / n as f64;
    (xs[0], pick(0.5), pick(0.95), pick(0.99), xs[n - 1], mean)
}

fn bench(name: &str, groups: usize, n: usize) {
    let warmup = 3;
    let input = input_for(groups);
    for _ in 0..warmup {
        let r = run(input.clone(), "bench", |_| {}, &|| false);
        if r.is_err() {
            println!("{name}: warmup failed: {:?}", r.err());
            return;
        }
    }
    let mut times = Vec::with_capacity(n);
    let mut candidates = 0usize;
    for _ in 0..n {
        let t = Instant::now();
        let r = run(input.clone(), "bench", |_| {}, &|| false);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        match r {
            Ok(outcome) => candidates = outcome.clip_set.candidates.len(),
            Err(e) => println!("{name}: run failed: {e}"),
        }
    }
    let (min, p50, p95, p99, max, mean) = stats(times);
    println!(
        "workload={name} top_k={PREVIEW_TOP_K} candidates={candidates} n={n} warmup={warmup} \
         min_ms={min:.3} p50_ms={p50:.3} p95_ms={p95:.3} p99_ms={p99:.3} max_ms={max:.3} mean_ms={mean:.3}"
    );
}

fn main() {
    println!("octavius-clipping analysis benchmark ({} profile)", profile_name());
    bench("clipping_4_sentences_50s", 1, 7);
    bench("clipping_48_sentences_600s", 12, 7);
}

fn profile_name() -> &'static str {
    if cfg!(debug_assertions) { "debug" } else { "release" }
}

#[allow(dead_code)]
fn _assert_duration_type(_: Duration) {}
