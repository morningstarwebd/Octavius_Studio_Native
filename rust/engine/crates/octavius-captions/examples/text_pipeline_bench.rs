//! Reproducible micro-benchmark for the offline caption engine.
//!
//! Run (workspace `rust/engine`):
//!   cargo run --release -p octavius-captions --example text_pipeline_bench
//!   cargo run -p octavius-captions --example text_pipeline_bench   # debug
//!
//! Uses a deterministic sine-wave WAV and an in-memory supplied transcript, so
//! it measures the REAL audio → caption-layer pipeline without whisper.cpp or
//! any network. Warmup 3 iterations, then n measured iterations.

use std::path::PathBuf;
use std::time::Instant;

use octavius_captions::{run_pipeline, CaptionOptions, EngineBundle, PipelineConfig};

fn write_wav(path: &PathBuf, seconds: usize) {
    let mut w = hound::WavWriter::create(
        path,
        hound::WavSpec {
            channels: 1,
            sample_rate: 16_000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .expect("create wav");
    for i in 0..seconds * 16_000 {
        let v = ((i as f32 * 0.01).sin() * 8000.0) as i16;
        w.write_sample(v).expect("write sample");
    }
    w.finalize().expect("finalize wav");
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
    let path = std::env::temp_dir().join(format!(
        "octavius_caption_bench_{}_{}_{}.wav",
        seconds,
        std::process::id(),
        name.len()
    ));
    write_wav(&path, seconds);

    let texts: Vec<String> = vec!["hello world this is a deterministic caption line"; 128]
        .into_iter()
        .map(str::to_string)
        .collect();

    for _ in 0..warmup {
        let engines = EngineBundle::with_transcripts(texts.clone());
        let r = run_pipeline(
            &path,
            &CaptionOptions::default(),
            &engines,
            &PipelineConfig::default(),
            |_| {},
            || false,
        );
        if let Err(e) = r {
            println!("{name}: warmup failed: {e}");
            let _ = std::fs::remove_file(&path);
            return;
        }
    }

    let mut times = Vec::with_capacity(n);
    let mut segments = 0usize;
    for _ in 0..n {
        let engines = EngineBundle::with_transcripts(texts.clone());
        let t = Instant::now();
        let r = run_pipeline(
            &path,
            &CaptionOptions::default(),
            &engines,
            &PipelineConfig::default(),
            |_| {},
            || false,
        );
        times.push(t.elapsed().as_secs_f64() * 1000.0);
        match r {
            Ok(result) => segments = result.segments.len(),
            Err(e) => println!("{name}: run failed: {e}"),
        }
    }
    let _ = std::fs::remove_file(&path);
    let (min, p50, p95, p99, max, mean) = stats(times);
    println!(
        "workload={name} segments={segments} n={n} warmup={warmup} \
         min_ms={min:.3} p50_ms={p50:.3} p95_ms={p95:.3} p99_ms={p99:.3} max_ms={max:.3} mean_ms={mean:.3}"
    );
}

fn main() {
    println!(
        "octavius-captions pipeline benchmark ({} profile)",
        if cfg!(debug_assertions) { "debug" } else { "release" }
    );
    bench("captions_30s_audio", 30, 7);
    bench("captions_120s_audio", 120, 7);
}
