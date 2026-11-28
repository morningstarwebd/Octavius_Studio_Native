//! Reproducible micro-benchmark for the offline caption text pipeline.
//!
//! Run (workspace `rust/engine`):
//!   cargo run --release -p octavius-captions --example text_pipeline_bench
//!   cargo run -p octavius-captions --example text_pipeline_bench   # debug
//!
//! Uses a deterministic sine-wave WAV and an in-memory supplied transcript, so
//! it measures the real audio -> caption-layer pipeline without whisper.cpp or
//! any network. No GGUF model and no native toolchain are required. Warmup 3
//! iterations, then n = 7 measured iterations; reports the full distribution.

use std::path::{Path, PathBuf};
use std::time::Instant;

use octavius_captions::{
    run_pipeline, CaptionOptions, EngineBundle, PipelineConfig, ProgressEvent,
};

fn write_wav(p: &Path, seconds: usize) {
    let mut w = hound::WavWriter::create(
        p,
        hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for i in 0..seconds * 16_000 {
        let v = ((i as f32 * 0.01).sin() * 8000.0) as i16;
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

fn wav(seconds: usize) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "octavius_caption_bench_{}_{}.wav",
        seconds,
        std::process::id()
    ));
    write_wav(&p, seconds);
    p
}

fn engines(seconds: usize) -> EngineBundle {
    let texts: Vec<String> = (0..seconds / 5)
        .map(|i| format!("This is supplied transcript chunk number {i} for the benchmark."))
        .collect();
    EngineBundle::with_transcripts(texts)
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

fn bench(name: &str, seconds: usize, n: usize) {
    let warmup = 3;
    let path = wav(seconds);
    let engines = engines(seconds);
    let opts = CaptionOptions::default();
    let cfg = PipelineConfig::default();

    for _ in 0..warmup {
        let r = run_pipeline(&path, &opts, &engines, &cfg, |_: ProgressEvent| {}, || false);
        if let Err(e) = r {
            println!("{name}: warmup failed: {e}");
            let _ = std::fs::remove_file(&path);
            return;
        }
    }

    let mut times = Vec::with_capacity(n);
    let mut segments = 0usize;
    for _ in 0..n {
        let t = Instant::now();
        let r = run_pipeline(&path, &opts, &engines, &cfg, |_: ProgressEvent| {}, || false);
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        match r {
            Ok(result) => segments = result.segments.len(),
            Err(e) => println!("{name}: run failed: {e}"),
        }
    }
    let (min, p50, p95, p99, max, mean) = stats(times);
    println!(
        "workload={name} segments={segments} n={n} warmup={warmup} \
         min_ms={min:.3} p50_ms={p50:.3} p95_ms={p95:.3} p99_ms={p99:.3} max_ms={max:.3} mean_ms={mean:.3}"
    );
    let _ = std::fs::remove_file(&path);
}

fn main() {
    println!(
        "octavius-captions text pipeline benchmark ({} profile)",
        profile_name()
    );
    bench("captions_30s_audio", 30, 7);
    bench("captions_120s_audio", 120, 7);
}

fn profile_name() -> &'static str {
    if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    }
}
