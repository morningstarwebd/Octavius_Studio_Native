//! Preview backend benchmark — the measurement behind the GPU integration.
//!
//! `path=cpu|gpu` on the preview summary line proves WHERE a frame rendered;
//! this proves whether it was worth it. Both passes render the same evaluated
//! timeline (a color matte under a real four-effect stack, 1280×720 canvas
//! delivered at 640×360) through the production preview entry point
//! `PreviewRenderContext::render_preview_cancellable_with_state`, differing
//! only in backend policy:
//!
//!   * `Disabled` — the CPU path every one-shot caller still uses,
//!   * `Auto`     — the live worker's path (tries the GPU once, reuses it).
//!
//! Run:
//!
//! ```text
//! cargo test -p octavius-playback --test preview_backend_bench -- --nocapture
//! cargo test --release -p octavius-playback --test preview_backend_bench -- --nocapture
//! ```
//!
//! The `--release` run is the one to quote: the frame budget (33.3 ms at
//! 30 fps) applies to the release build, and the eval/raster/scale split it
//! prints is the same split `octavius_perf_snapshot` reports live.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use octavius_core::commands::apply_effect;
use octavius_core::reducer::reduce;
use octavius_playback::scene::{
    project_to_state, scene_fps, GpuBackendPolicy, PreviewBackend, PreviewRenderContext,
};

const CANVAS_W: u32 = 1280;
const CANVAS_H: u32 = 720;
const OUT_W: u32 = 640;
const OUT_H: u32 = 360;
const FRAMES: u32 = 20;
const FPS_START_MS: f64 = 500.0;

/// Real registry kinds, applied through the real command/reducer path — the
/// effects stage is the one that dominated the slow frames this integration
/// exists to fix, so it has to be on the canvas for the number to mean
/// anything.
fn fixture() -> octavius_core::model::Project {
    let mut p = octavius_playback::effect_chain::matte_project();
    for seq in p.sequences.values_mut() {
        seq.canvas.width = CANVAS_W;
        seq.canvas.height = CANVAS_H;
    }
    for kind in ["brightness", "contrast", "saturation", "gaussian-blur"] {
        assert!(
            reduce(
                &mut p,
                apply_effect("c1", kind, serde_json::json!({}), None)
            ),
            "effect {kind} must apply to the fixture"
        );
    }
    p
}

/// Nearest-rank percentiles, same definition as `octavius_perf_snapshot`, so
/// this table and a live session are comparable.
fn stats(label: &str, mut samples: Vec<u64>) {
    samples.sort_unstable();
    let n = samples.len();
    assert!(n > 0, "{label} produced no samples");
    let at = |q: f64| samples[((n as f64 * q).floor() as usize).min(n - 1)];
    let mean = samples.iter().sum::<u64>() as f64 / n as f64;
    println!(
        "{label:>18}: n={n} mean={mean:.0}us p50={}us p95={}us max={}us",
        at(0.5),
        at(0.95),
        samples[n - 1]
    );
}

struct Pass {
    eval_us: Vec<u64>,
    raster_us: Vec<u64>,
    scale_us: Vec<u64>,
    total_us: Vec<u64>,
    backends: Vec<PreviewBackend>,
    last_rgba: Vec<u8>,
}

fn run_pass(
    policy: GpuBackendPolicy,
    state: &octavius_playback::scene::ProjectState,
    fps: f64,
) -> (PreviewRenderContext, Pass) {
    let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
    let font_store = Arc::new(ner_renderer::FontStore::new());
    let cancel = Arc::new(AtomicBool::new(false));
    let mut ctx = PreviewRenderContext::new_with_gpu_policy(policy);
    let mut pass = Pass {
        eval_us: Vec::new(),
        raster_us: Vec::new(),
        scale_us: Vec::new(),
        total_us: Vec::new(),
        backends: Vec::new(),
        last_rgba: Vec::new(),
    };

    for i in 0..FRAMES {
        let time_ms = FPS_START_MS + i as f64 * 1000.0 / fps;
        let t0 = std::time::Instant::now();
        let Some((rendered, stages)) = ctx
            .render_preview_cancellable_with_state(
                state,
                fps,
                time_ms,
                OUT_W,
                OUT_H,
                &providers,
                &font_store,
                &cancel,
                1.0,
            )
            .expect("render must succeed")
        else {
            panic!("an unflagged benchmark frame must not be cancelled");
        };
        pass.total_us.push(t0.elapsed().as_micros() as u64);
        pass.eval_us.push(stages.eval_us);
        pass.raster_us.push(stages.raster_us);
        pass.scale_us.push(stages.scale_us);
        pass.backends.push(stages.backend);
        assert_eq!(
            (rendered.width, rendered.height),
            (OUT_W, OUT_H),
            "both backends deliver the same output contract"
        );
        pass.last_rgba = rendered.rgba;
    }
    (ctx, pass)
}

#[test]
fn preview_backend_benchmark_reports_stage_percentiles_per_backend() {
    let project = fixture();
    let state = project_to_state(&project);
    let fps = scene_fps(&project);

    println!();
    println!(
        "preview backend benchmark: {FRAMES} frames, canvas {CANVAS_W}x{CANVAS_H} \
         delivered at {OUT_W}x{OUT_H}, fps={fps},4 effects"
    );

    // CPU first so its (absent) init cost cannot be mistaken for the GPU's.
    let (cpu_ctx, cpu) = run_pass(GpuBackendPolicy::Disabled, &state, fps);
    let (gpu_ctx, gpu) = run_pass(GpuBackendPolicy::Auto, &state, fps);

    println!(
        "gpu init: attempted={} us={:?} adapter_available={}",
        gpu_ctx.gpu_initialization_attempted(),
        gpu_ctx.gpu_init_elapsed_us(),
        gpu_ctx.gpu_pipeline_ready(),
    );
    // Frame 0 is warm-up on the GPU path only (shader/PSO compilation and
    // texture-pool priming happen on the first submission), so it is reported
    // SEPARATELY instead of being allowed to define the percentile — a
    // 20-frame window where one warm-up frame sets p95 tells you nothing about
    // playback. Everything below is steady state (frames 1..).
    println!(
        "warm-up frame 0: cpu.raster={}us gpu.raster={}us gpu.total={}us",
        cpu.raster_us[0], gpu.raster_us[0], gpu.total_us[0]
    );
    for (label, pass) in [("cpu", &cpu), ("gpu", &gpu)] {
        stats(&format!("{label}.eval"), pass.eval_us[1..].to_vec());
        stats(&format!("{label}.raster"), pass.raster_us[1..].to_vec());
        stats(&format!("{label}.scale"), pass.scale_us[1..].to_vec());
        stats(&format!("{label}.total"), pass.total_us[1..].to_vec());
    }

    // ---- Contract the numbers are only allowed to have if the passes are ----
    // ---- comparable: same frames, same sizes, honest backend reporting.   ----
    assert_eq!(cpu.backends.len(), FRAMES as usize);
    assert_eq!(gpu.backends.len(), FRAMES as usize);
    assert!(
        !cpu_ctx.gpu_initialization_attempted(),
        "the CPU pass must never probe for an adapter"
    );
    assert!(gpu_ctx.gpu_initialization_attempted(), "the GPU pass probes once");
    assert_eq!(
        gpu_ctx.gpu_init_elapsed_us().is_some(),
        true,
        "the one-time init is timed so it cannot hide inside a frame"
    );
    assert!(
        cpu.backends.iter().all(|b| *b == PreviewBackend::Cpu),
        "every CPU-pass frame must report path=cpu"
    );
    let expected_gpu = if gpu_ctx.gpu_pipeline_ready() {
        PreviewBackend::Gpu
    } else {
        PreviewBackend::Cpu
    };
    assert!(
        gpu.backends.iter().all(|b| *b == expected_gpu),
        "every GPU-pass frame must report the same backend ({}), got {:?}",
        expected_gpu.as_str(),
        gpu.backends
            .iter()
            .map(|b| b.as_str())
            .collect::<Vec<_>>()
    );

    // Diagnostic, not an assertion: CPU and GPU rounding differs, so parity is
    // measured and printed here rather than pinned — a large number is the
    // signal that a backend change altered pixels.
    assert_eq!(cpu.last_rgba.len(), gpu.last_rgba.len());
    let diff = cpu
        .last_rgba
        .iter()
        .zip(gpu.last_rgba.iter())
        .map(|(a, b)| a.abs_diff(*b) as u64)
        .sum::<u64>() as f64
        / cpu.last_rgba.len().max(1) as f64;
    println!(
        "cpu vs gpu last-frame mean abs diff: {diff:.2} (0=identical; rounding is expected)"
    );

    // The headline this whole file exists to print — steady state, warm-up
    // excluded, against the 33.3 ms frame budget at 30 fps.
    if gpu_ctx.gpu_pipeline_ready() {
        let p95 = |xs: &[u64]| {
            let mut s = xs.to_vec();
            s.sort_unstable();
            s[((s.len() as f64 * 0.95).floor() as usize).min(s.len() - 1)]
        };
        let cpu_p95 = p95(&cpu.raster_us[1..]);
        let gpu_p95 = p95(&gpu.raster_us[1..]);
        let budget_us = 33_333;
        println!(
            "steady-state raster p95: cpu={cpu_p95}us gpu={gpu_p95}us speedup={:.2}x \
             (budget={budget_us}us; cpu {}, gpu {})",
            cpu_p95 as f64 / gpu_p95.max(1) as f64,
            if cpu_p95 <= budget_us { "fits" } else { "OVER" },
            if gpu_p95 <= budget_us { "fits" } else { "OVER" },
        );
    }
}
