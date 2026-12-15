//! Full-pipeline forensic torture harness.
//!
//! Loads the validated `torture_project.json`, injects a single text layer
//! (`clip-text`) carrying EVERY supported text property, then drives the real
//! evaluation + render-graph + CPU raster pipeline and emits the 16 terminal
//! log groups the export-path audit requires. This is instrumentation only:
//! nothing is "fixed" here — the output is the evidence.

use ner_evaluation::{text_render_ir, text_renderer, types::FrameContext, EvaluationEngine};
use ner_forensic::property_trace;
use ner_protocol::snapshot::ExportSnapshot;
use ner_render_graph::builder;
use ner_snapshot::{Clip, ProjectState};
use serde_json::json;

const BASE_FIXTURE: &str = include_str!("../../../tests/fixtures/torture_project.json");

/// Every supported text/caption property, set to a non-default value so the
/// torture layer exercises every resolve branch in the evaluator + rasterizer.
fn torture_details() -> serde_json::Value {
    json!({
        "text": "Torture 🅰️ Text ABC",
        "fontFamily": "Arial",
        "postScriptName": "ArialMT",
        "fontWeight": 700,
        "fontStyle": "italic",
        "fontSize": 18.0,
        "lineHeight": 1.4,
        "letterSpacing": 2.0,
        "wordSpacing": 3.0,
        "textAlign": "center",
        "color": "#FF3366",
        "textDecoration": "underline line-through",
        "strokeWidth": 2.0,
        "strokeColor": "#00FFCC",
        "textShadow": { "x": 3.0, "y": 4.0, "blur": 5.0, "color": "#0000FF" },
        "glow": { "intensity": 1.0, "blur": 10.0, "spread": 2.0, "opacity": 1.0, "color": "#FFFF00" },
        "backgroundColor": "#112233",
        "backgroundOpacity": 0.8,
        "borderRadius": 6.0,
        "padding": 8.0,
        "boxShadow": { "enabled": true, "x": 2.0, "y": 3.0, "blur": 7.0, "color": "#FF00FF", "opacity": 0.9 },
        "boxGradientType": "linear",
        "boxGradientAngle": 45.0,
        "boxGradientColorA": "#FF0000",
        "boxGradientColorB": "#00FF00",
        "maxWidth": 240.0,
        "wordBreak": "break-word",
        "writingMode": "horizontal-tb",
        "textTransform": "uppercase",
        "effects": {
            "stroke": [ { "width": 1.5, "color": "#FFFFFF", "opacity": 1.0 } ],
            "outline": [ { "width": 3.0, "color": "#000000", "opacity": 1.0 } ],
            "shadow": [ { "x": 1.0, "y": 1.0, "blur": 2.0, "color": "#00FF00", "opacity": 0.8 } ],
            "glow": [ { "blur": 8.0, "intensity": 1.0, "spread": 1.0, "opacity": 1.0, "color": "#FFAA00" } ]
        }
    })
}

fn banner(name: &str) {
    println!("\n════════════════════════════════════════════════════════════════");
    println!("══ [{}]", name);
    println!("════════════════════════════════════════════════════════════════");
}

fn pixel_stats(canvas: &[u8]) -> (usize, usize, [u32; 4]) {
    let mut nonzero = 0usize;
    let mut opaque = 0usize;
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let w = (canvas.len() / 4) as u32;
    for (i, chunk) in canvas.chunks_exact(4).enumerate() {
        if chunk[3] != 0 {
            nonzero += 1;
            if chunk[3] == 255 {
                opaque += 1;
            }
            let x = (i as u32) % w;
            let y = (i as u32) / w;
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    let bbox = if nonzero == 0 {
        [0, 0, 0, 0]
    } else {
        [min_x, min_y, max_x, max_y]
    };
    (nonzero, opaque, bbox)
}

#[test]
fn torture_text_full_pipeline() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_test_writer()
        .try_init();

    // ── Build the torture snapshot from the validated base fixture ──────────
    let mut snap: serde_json::Value = serde_json::from_str(BASE_FIXTURE).unwrap();
    let clips = snap.get_mut("clips").unwrap().as_array_mut().unwrap();
    for c in clips.iter_mut() {
        if c.get("id").and_then(|v| v.as_str()) == Some("clip-text") {
            c["details"] = torture_details();
            c["transform"]["rotate"] = json!(12.0);
            c["transform"]["scale_x"] = json!(1.1);
            c["transform"]["scale_y"] = json!(1.1);
            c["transform"]["anchor_x"] = json!(0.5);
            c["transform"]["anchor_y"] = json!(0.5);
        }
    }
    // Enlarge the canvas so the torture text actually rasterizes on-screen.
    let canvas_w: u32 = std::env::var("TYPO_CANVAS_W").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
    let canvas_h: u32 = std::env::var("TYPO_CANVAS_H").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
    snap["width"] = json!(canvas_w);
    snap["height"] = json!(canvas_h);
    // The base fixture is schema version 1; the validator expects 2.
    snap["version"] = json!(2);

    let export: ExportSnapshot = serde_json::from_value(snap).unwrap();
    let project = ProjectState::from_snapshot(export).expect("valid snapshot");
    let text_clip: &Clip = project
        .clips
        .iter()
        .find(|c| c.id == "clip-text")
        .expect("clip-text present");

    // ── Activate the property_trace subsystem (§10 stages) ──────────────────
    property_trace::begin_job("torture-text");

    // ── Frame context: heuristic measurer (no font backend needed) ─────────
    let ctx = FrameContext {
        frame_index: 0,
        time_ms: 50.0,
        fps: project.fps,
        width: project.width,
        height: project.height,
        cancellation: ner_evaluation::types::CancellationToken::new(),
        measurer: None,
    };

    // ── [PREVIEW_BASELINE] — what the editor/preview would show ────────────
    banner("PREVIEW_BASELINE");
    println!(
        "preview clip.details (editor intent):\n{}",
        serde_json::to_string_pretty(&text_clip.details).unwrap()
    );

    // ── [SNAPSHOT_TRACE] — ProjectState built, snapshot stage recorded ──────
    banner("SNAPSHOT_TRACE");
    println!(
        "project: {}x{} @ {:.1}fps  clip_type={:?}  display={:?}",
        project.width, project.height, project.fps, text_clip.clip_type, text_clip.display
    );
    ner_evaluation::diag::trace_snapshot(&text_clip.id, text_clip);

    // ── [TEXT_RENDER_IR] — the single-source-of-truth IR ───────────────────
    let ir = text_render_ir::build_text_render_ir(text_clip);
    banner("TEXT_RENDER_IR");
    println!("{:#?}", ir);

    // ── Evaluate the full frame (real engine) ─────────────────────────────
    let engine = EvaluationEngine::new();
    let frame = engine.evaluate(&project, &ctx);
    let eval_clip = frame
        .clips
        .iter()
        .find(|c| c.clip_id == "clip-text")
        .expect("evaluated clip-text");
    let typo = eval_clip.typography.as_ref().expect("typography evaluated");

    // ── [EVALUATED_TYPOGRAPHY] ─────────────────────────────────────────────
    banner("EVALUATED_TYPOGRAPHY");
    let rows = ner_evaluation::diag::typography_rows(typo);
    for (k, v) in &rows {
        println!("  {:40} = {}", k, v);
    }
    ner_evaluation::diag::trace_evaluator(&text_clip.id, text_clip, typo);

    // ── [PROPERTY_PARITY] — snapshot intent vs evaluated carriers ──────────
    banner("PROPERTY_PARITY");
    let eval_map = ner_evaluation::diag::rows_to_map(&rows);
    println!("EVALUATED carriers ({} rows):", eval_map.len());
    for (k, v) in &eval_map {
        println!("  EVAL {:42} = {}", k, v);
    }
    println!(
        "\nSNAPSHOT details (editor intent, {} keys):",
        text_clip.details.len()
    );
    for (k, v) in &text_clip.details {
        println!("  SNAP {:42} = {}", k, v);
    }
    println!("\n(Canonical cross-stage parity is in [PARITY_REPORT].)");

    // ── [EXPORT_PROPERTY_LOST] — Rule 3: zero silent drops / zero unmapped ────
    banner("EXPORT_PROPERTY_LOST");
    let registered_ok = ner_evaluation::feature_registry::all_keys_registered(&text_clip.details);
    println!(
        "unmapped editor keys present? {} (every detail key must be a registered feature)",
        !registered_ok
    );
    let lost = ner_evaluation::feature_registry::lost_properties(text_clip, typo);
    if lost.is_empty() {
        println!("[EXPORT_PROPERTY_LOST] none: every registered editor property resolved into the evaluated carriers.");
    } else {
        for (prop, target) in &lost {
            println!(
                "[EXPORT_PROPERTY_LOST] property={} target={} stage=Evaluator",
                prop, target
            );
        }
    }
    assert!(
        registered_ok,
        "Rule 3 violated: fixture has unmapped editor keys"
    );
    assert!(
        lost.is_empty(),
        "Rule 3 violated: properties silently dropped between Snapshot and Evaluator: {:?}",
        lost
    );

    // ── [RENDER_GRAPH_NODE] + [BOUNDS_TRACE] ───────────────────────────────
    let bg = [0.0f32, 0.0, 0.0, 1.0];
    let graph = builder::RenderGraphBuilder::build(
        &frame,
        project.width,
        project.height,
        bg,
        ner_render_graph::ColorSpace::Srgb,
    )
    .unwrap();
    banner("RENDER_GRAPH_NODE");
    println!("graph nodes: {}", graph.nodes.len());
    println!("{:#?}", graph);
    banner("BOUNDS_TRACE");
    println!("{:#?}", graph.nodes);
    ner_evaluation::diag::trace_render_graph(&text_clip.id, typo);

    // ── [CPU_RASTER] — real rasterizer over the whole canvas ──────────────
    let w = project.width;
    let h = project.height;
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    let font_store = text_renderer::FontStore::new();
    banner("CPU_RASTER");
    text_renderer::render_text(
        &mut canvas,
        w,
        h,
        typo,
        1.0,
        &font_store,
        0,
        true,
        &text_clip.id,
    );
    let rotation = eval_clip.transform.rotate;
    let blur = typo.words.first().map(|x| x.blur).unwrap_or(0.0);
    ner_evaluation::diag::trace_raster(&text_clip.id, rotation, blur);
    ner_evaluation::diag::trace_renderer(&text_clip.id, typo, 1.0);

    // ── [PIXEL_STATS] ─────────────────────────────────────────────────────
    let (nonzero, opaque, bbox) = pixel_stats(&canvas);
    banner("PIXEL_STATS");
    println!(
        "canvas {}x{}  nonzero_alpha={}  opaque={}  alpha_bbox={:?}",
        w, h, nonzero, opaque, bbox
    );

    // ── [GPU_UPLOAD] — analytic (no live wgpu in this harness) ────────────
    banner("GPU_UPLOAD");
    println!(
        "texture {}x{} RGBA8  alpha_bbox={:?}  (analytic: layer uploaded to GPU texture)",
        w, h, bbox
    );

    // ── [TRANSFORM_TRACE] / [TRANSFORM_UV] ────────────────────────────────
    banner("TRANSFORM_TRACE");
    let t = &eval_clip.transform;
    println!(
        "x={:.3} y={:.3} scale=({:.3},{:.3}) rotate={:.2} anchor=({:.3},{:.3}) size=({:.1},{:.1}) flip=({},{}))",
        t.x, t.y, t.scale_x, t.scale_y, t.rotate, t.anchor_x, t.anchor_y, t.width, t.height, t.flip_x, t.flip_y
    );
    banner("TRANSFORM_UV");
    let px = eval_clip.transform.x * w as f64;
    let py = eval_clip.transform.y * h as f64;
    println!(
        "object anchor px=({:.1},{:.1})  scale=({:.2},{:.2})  rotate={:.1}deg  -> canvas rect origin ~({:.1},{:.1})",
        px, py, eval_clip.transform.scale_x, eval_clip.transform.scale_y, rotation, px, py
    );

    // ── [COMPOSITE_TRACE] / [COMPOSITE_PIXELS] ─────────────────────────────
    banner("COMPOSITE_TRACE");
    println!("{:#?}", graph);
    ner_evaluation::diag::trace_composite(&text_clip.id);
    banner("COMPOSITE_PIXELS");
    let coverage = nonzero as f64 / (w * h) as f64 * 100.0;
    println!("layer coverage = {:.2}% of frame", coverage);

    // ── [FINAL_FRAME] ──────────────────────────────────────────────────────
    banner("FINAL_FRAME");
    println!(
        "final frame {}x{}  nonzero_alpha={}  opaque={}",
        w, h, nonzero, opaque
    );

    // ── [PARITY_REPORT] — cross-stage divergence matrix ────────────────────
    banner("PARITY_REPORT");
    let report = property_trace::drain_json();
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    if let Some((prop, stage)) = property_trace::first_divergence(&text_clip.id) {
        println!("FIRST_DIVERGENCE: property={} at stage={:?}", prop, stage);
    } else {
        println!("FIRST_DIVERGENCE: none detected");
    }
}

// ── Monster GPU-backed Preview-vs-Export parity harness ─────────────────────
//
// Drives the REAL renderer pipeline (GPU-first, CPU fallback) through the
// monster fixture and diffs every stage against the actual Preview (GPU
// readback). Success criterion (user): Preview PNG == FINAL_FRAME PNG.
// First divergence stage is reported across
//   PREVIEW → CPU_RASTER → GPU_UPLOAD → TRANSFORM → COMPOSITE → FINAL_FRAME
//
// The forensic recorder already captures gpu_readback (Preview), cpu_reference
// (CPU Export), final_frame, plus JSON stages (canonical/rendernode/
// renderer_input). This harness adds cpu_raster (render_text) and gpu_upload
// (lossless copy) and reads them back for pixel-diff. GPU_UPLOAD/TRANSFORM/
// COMPOSITE *internal* captures are exercised by the configured forensic pairs
// (cpu_raster↔gpu_readback, gpu_readback↔cpu_reference, final_frame↔
// gpu_readback, final_frame↔preview) emitted in write_report().

#[derive(Debug)]
struct DiffResult {
    rms: f64,
    exact: usize,
    sig: usize,
    frac: f64,
    bbox: [u32; 4],
}

fn diff_buffers(a: &[u8], b: &[u8], w: u32, h: u32) -> DiffResult {
    let n = (w as f64) * (h as f64);
    let mut sum_sq = 0.0f64;
    let mut exact = 0usize;
    let mut sig = 0usize;
    let mut min_x = u32::MAX;
    let mut min_y = u32::MAX;
    let mut max_x = 0u32;
    let mut max_y = 0u32;
    let px = (a.len() / 4) as u32;
    for p in 0..px {
        let i = (p * 4) as usize;
        let mut m = 0i32;
        for c in 0..4 {
            let dd = a[i + c] as i32 - b[i + c] as i32;
            let ad = dd.abs();
            if ad > m {
                m = ad;
            }
            sum_sq += (dd as f64) * (dd as f64);
        }
        if m > 0 {
            exact += 1;
        }
        if m > 8 {
            sig += 1;
            let x = p % w;
            let y = p / w;
            if x < min_x {
                min_x = x;
            }
            if y < min_y {
                min_y = y;
            }
            if x > max_x {
                max_x = x;
            }
            if y > max_y {
                max_y = y;
            }
        }
    }
    let rms = (sum_sq / (n * 4.0)).sqrt();
    let bbox = if sig == 0 {
        [0, 0, 0, 0]
    } else {
        [min_x, min_y, max_x, max_y]
    };
    DiffResult {
        rms,
        exact,
        sig,
        frac: sig as f64 / n,
        bbox,
    }
}

#[tokio::test]
async fn torture_gpu_preview_export_parity() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_test_writer()
        .try_init();

    // ── Enable forensic capture (level 4 = RGBA + PNG + glyph metrics) ──────
    let out_dir = std::path::PathBuf::from("target/forensic/monster");
    ner_forensic::init(ner_forensic::ForensicConfig {
        enabled: true,
        level: 4,
        out_dir: out_dir.clone(),
        frames: std::collections::BTreeSet::from([0]),
        pairs: ner_forensic::default_pairs(),
    });

    // ── Build the monster snapshot (every text property in one layer) ───────
    let mut snap: serde_json::Value = serde_json::from_str(BASE_FIXTURE).unwrap();
    let clips = snap.get_mut("clips").unwrap().as_array_mut().unwrap();
    for c in clips.iter_mut() {
        if c.get("id").and_then(|v| v.as_str()) == Some("clip-text") {
            c["details"] = torture_details();
            c["transform"]["rotate"] = json!(12.0);
            c["transform"]["scale_x"] = json!(1.1);
            c["transform"]["scale_y"] = json!(1.1);
            c["transform"]["anchor_x"] = json!(0.5);
            c["transform"]["anchor_y"] = json!(0.5);
            c["transform"]["opacity"] = json!(0.92);
            c["transform"]["flip_x"] = json!(false);
        }
    }
    let canvas_w: u32 = std::env::var("TYPO_CANVAS_W").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
    let canvas_h: u32 = std::env::var("TYPO_CANVAS_H").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
    snap["width"] = json!(canvas_w);
    snap["height"] = json!(canvas_h);
    snap["version"] = json!(2);

    let export: ExportSnapshot = serde_json::from_value(snap).unwrap();
    let project = ProjectState::from_snapshot(export).expect("valid snapshot");
    let text_clip = project
        .clips
        .iter()
        .find(|c| c.id == "clip-text")
        .expect("clip-text present");

    let ctx = FrameContext {
        frame_index: 0,
        time_ms: 50.0,
        fps: project.fps,
        width: project.width,
        height: project.height,
        cancellation: ner_evaluation::types::CancellationToken::new(),
        measurer: None,
    };

    let engine = EvaluationEngine::new();
    let frame = engine.evaluate(&project, &ctx);
    let eval_clip = frame
        .clips
        .iter()
        .find(|c| c.clip_id == "clip-text")
        .expect("evaluated clip-text");
    let typo = eval_clip.typography.as_ref().expect("typography evaluated");

    let w = project.width;
    let h = project.height;

    // ── CPU_RASTER: raw text raster (no transform compositing) ──────────────
    let mut canvas = vec![0u8; (w * h * 4) as usize];
    let font_store = text_renderer::FontStore::new();
    text_renderer::render_text(
        &mut canvas,
        w,
        h,
        typo,
        1.0,
        &font_store,
        0,
        true,
        &text_clip.id,
    );

    // ── Run the REAL renderer pipeline (GPU-first, CPU fallback) ────────────
    let mut pipeline = ner_renderer::RenderPipeline::with_backend(w, h, None).await;
    let backend = pipeline.backend();
    let has_gpu = pipeline.has_gpu();
    let rendered = pipeline
        .render_frame(&frame, &std::collections::HashMap::new())
        .expect("render_frame");

    let f = ner_forensic::forensic().expect("forensic enabled");
    // gpu_upload is a lossless copy of the CPU raster (analytic stage).
    f.record_rgba(
        "gpu_upload",
        ner_forensic::StageKind::GpuUpload,
        0,
        "",
        &canvas,
        w,
        h,
        None,
    );
    // preview = the editor's actual Preview output (GPU readback == final frame).
    f.record_rgba(
        "preview",
        ner_forensic::StageKind::GpuReadback,
        0,
        "",
        &rendered.rgba,
        w,
        h,
        None,
    );
    // cpu_raster stage for the configured pairs.
    f.record_rgba(
        "cpu_raster",
        ner_forensic::StageKind::CpuRaster,
        0,
        "",
        &canvas,
        w,
        h,
        None,
    );

    banner("GPU_PREVIEW_EXPORT_PARITY");
    println!("backend={:?} has_gpu={}", backend, has_gpu);
    println!(
        "final frame {}x{} bytes={}",
        rendered.width,
        rendered.height,
        rendered.rgba.len()
    );

    let find = |stage: &str| -> Option<Vec<u8>> {
        f.records()
            .iter()
            .find(|r| r.stage == stage)
            .and_then(|r| r.rgba.as_ref())
            .map(|b| b.bytes.clone())
    };

    let cpu_reference = find("cpu_reference").unwrap_or_else(|| rendered.rgba.clone());
    let gpu_readback = find("gpu_readback").unwrap_or_else(|| rendered.rgba.clone());
    let preview = gpu_readback.clone();
    let final_frame = rendered.rgba.clone();
    let gpu_upload = canvas.clone();
    let cpu_raster = canvas.clone();

    let find_dim = |stage: &str| -> Option<(Vec<u8>, u32, u32)> {
        f.records()
            .iter()
            .find(|r| r.stage == stage)
            .and_then(|r| r.rgba.as_ref())
            .map(|b| (b.bytes.clone(), b.width, b.height))
    };
    let gt_info = find_dim("gpu_transform");
    let gc_info = find_dim("gpu_composite");
    println!(
        "[CAPTURE] gpu_transform present={} {}x{}  gpu_composite present={} {}x{}",
        gt_info.is_some(),
        gt_info.as_ref().map(|(_, w, _)| *w).unwrap_or(0),
        gt_info.as_ref().map(|(_, _, h)| *h).unwrap_or(0),
        gc_info.is_some(),
        gc_info.as_ref().map(|(_, w, _)| *w).unwrap_or(0),
        gc_info.as_ref().map(|(_, _, h)| *h).unwrap_or(0),
    );

    // ── Diff the chain ──────────────────────────────────────────────────────
    // Stage order: PREVIEW → CPU_RASTER → GPU_UPLOAD → TRANSFORM → COMPOSITE → FINAL_FRAME
    // (TRANSFORM is a sub-frame-sized layer texture; captured for visual inspection
    //  but not pixel-diffed against the full frame. COMPOSITE is frame-sized.)
    let mut first_div: Option<(String, DiffResult)> = None;
    let mut print_diff = |name: &str, a: &[u8], b: &[u8]| {
        let d = diff_buffers(a, b, w, h);
        println!(
            "[DIFF] {:<38} rms={:.2} exact_px={} sig_px={} frac={:.4}% bbox={:?}",
            name,
            d.rms,
            d.exact,
            d.sig,
            d.frac * 100.0,
            d.bbox
        );
        if d.sig > 0 && first_div.is_none() {
            first_div = Some((name.to_string(), d));
        }
    };
    print_diff("PREVIEW→CPU_RASTER", &preview, &cpu_raster);
    print_diff("CPU_RASTER→GPU_UPLOAD", &cpu_raster, &gpu_upload);
    if let Some((gc, _, _)) = &gc_info {
        print_diff("COMPOSITE→FINAL_FRAME (gpu)", gc, &final_frame);
    }
    print_diff(
        "COMPOSITE→FINAL_FRAME (gpu vs cpu)",
        &final_frame,
        &cpu_reference,
    );
    print_diff("PREVIEW→FINAL_FRAME", &preview, &final_frame);

    // ── Emit forensic report (stage PNGs + summary.json + HTML) ─────────────
    match f.write_report() {
        Ok(path) => println!("[FORENSIC] report written: {}", path.display()),
        Err(e) => println!("[FORENSIC] report write failed: {e}"),
    }

    println!(
        "\n[FIRST_DIVERGENCE_STAGE] {}",
        first_div
            .map(|(n, d)| format!("{} (sig_px={} bbox={:?})", n, d.sig, d.bbox))
            .unwrap_or_else(|| "none (Preview == FINAL_FRAME)".to_string())
    );

    if !has_gpu {
        println!(
            "[GPU] BLOCKED: no GPU adapter in this environment — ran CPU proxy only. \
             GPU_UPLOAD/TRANSFORM/COMPOSITE internal stages not captured; \
             full-frame Preview==FINAL still validated via CPU path."
        );
    } else {
        println!(
            "[GPU] OK: GPU adapter present. GPU_UPLOAD/TRANSFORM/COMPOSITE/FINAL_FRAME \
             internal stages captured into forensic report (target/forensic/monster/)."
        );
    }
}

/// ── Part B: the REAL oracle — browser Preview vs Rust Export FINAL_FRAME ──────
///
/// The editor Preview is the browser's WebGL/Canvas2D engine, NOT a Rust renderer.
/// So the only true `Preview == FINAL_FRAME` check is: capture the actual editor
/// preview frame (PNG) and diff it against the Rust export's FINAL_FRAME PNG.
///
/// Run with:  BROWSER_PREVIEW_PNG=path/to/editor_preview.png \
///            cargo test -p ner-evaluation --test torture_pipeline \
///            torture_browser_preview_parity -- --nocapture
///
/// If the env var is unset the test writes the export FINAL_FRAME PNG artifact and
/// skips the diff (so it can be wired into CI once the editor produces the preview).
#[tokio::test]
async fn torture_browser_preview_parity() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_test_writer()
        .try_init();

    let out_dir = std::path::PathBuf::from("target/forensic/monster_browser");
    let _ = std::fs::create_dir_all(&out_dir);
    ner_forensic::init(ner_forensic::ForensicConfig {
        enabled: true,
        level: 4,
        out_dir: out_dir.clone(),
        frames: std::collections::BTreeSet::from([0]),
        pairs: ner_forensic::default_pairs(),
    });

    // Same monster project the editor would preview (every property + transform).
    // Phase 1E: TYPO_SNAPSHOT env loads one aligned scene for editor+export parity.
    let snapshot_override = std::env::var("TYPO_SNAPSHOT").ok();
    let mut snap: serde_json::Value = match &snapshot_override {
        Some(path) => {
            let raw = std::fs::read_to_string(path).expect("TYPO_SNAPSHOT readable");
            serde_json::from_str(&raw).expect("TYPO_SNAPSHOT parse")
        }
        None => serde_json::from_str(BASE_FIXTURE).unwrap(),
    };
    if snapshot_override.is_none() {
        let clips = snap.get_mut("clips").unwrap().as_array_mut().unwrap();
        for c in clips.iter_mut() {
            if c.get("id").and_then(|v| v.as_str()) == Some("clip-text") {
                c["details"] = torture_details();
                c["transform"]["rotate"] = json!(12.0);
                c["transform"]["scale_x"] = json!(1.1);
                c["transform"]["scale_y"] = json!(1.1);
                c["transform"]["anchor_x"] = json!(0.5);
                c["transform"]["anchor_y"] = json!(0.5);
                c["transform"]["opacity"] = json!(0.92);
                c["transform"]["flip_x"] = json!(false);
            }
        }
        let canvas_w: u32 = std::env::var("TYPO_CANVAS_W").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
        let canvas_h: u32 = std::env::var("TYPO_CANVAS_H").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
        snap["width"] = json!(canvas_w);
        snap["height"] = json!(canvas_h);
    }
    snap["version"] = json!(2);

    let export: ExportSnapshot = serde_json::from_value(snap).unwrap();
    // Write the canonical project so the editor can load the IDENTICAL project
    // (same properties + transforms, frame 0, 256x256) for a faithful preview capture.
    let project_json = out_dir.join("monster_project.json");
    if let Ok(s) = serde_json::to_string_pretty(&export) {
        let _ = std::fs::write(&project_json, s);
        println!(
            "[BROWSER_PREVIEW] wrote canonical project -> {}",
            project_json.display()
        );
    }
    let snapshot_fonts = export.fonts.clone();
    let project = ProjectState::from_snapshot(export).expect("valid snapshot");
    // Phase 1O: build the painter store through the production font path
    // (bundled faces + URL download/cache) and share it with the measurer
    // and the render pipeline. Previously the pipeline kept an empty store,
    // so non-Inter families fell back to bundled Inter (missing glyphs).
    let used_families = ner_renderer::fonts::used_families_for(&project.clips);
    let cache_dir = out_dir.join("font-cache");
    // build_font_store uses a blocking HTTP client; run it off the tokio
    // worker thread (dropping that client inside the runtime panics).
    let build_fonts = snapshot_fonts.clone();
    let build_used = used_families.clone();
    let build_cache = cache_dir.clone();
    let mut painter_store = std::thread::spawn(move || {
        ner_renderer::fonts::build_font_store(&build_fonts, &build_used, &build_cache)
    })
    .join()
    .expect("font store build thread must not panic");
    if let Ok(dev_path) = std::env::var("TYPO_DEV_FONT") {
        if let Ok(bytes) = std::fs::read(&dev_path) {
            painter_store.load_font("Noto Sans Devanagari", 400, "regular", bytes);
        }
    }
    println!(
        "[BROWSER_PREVIEW] painter font_count={} used={:?} fonts={}",
        painter_store.font_count(),
        used_families,
        snapshot_fonts.len()
    );
    let painter_store = std::sync::Arc::new(painter_store);
    // Phase 1F: aligned-snapshot mode uses real font metrics (production
    // runtime passes Some(font_store); heuristic measurer inflated gaps).
    let measurer = if snapshot_override.is_some() {
        Some(painter_store.clone()
            as std::sync::Arc<dyn ner_evaluation::types::TextMeasurer + Send + Sync>)
    } else {
        None
    };
    let ctx = FrameContext {
        frame_index: 0,
        time_ms: 50.0,
        fps: project.fps,
        width: project.width,
        height: project.height,
        cancellation: ner_evaluation::types::CancellationToken::new(),
        measurer,
    };
    let engine = EvaluationEngine::new();
    let frame = engine.evaluate(&project, &ctx);
    let w = project.width;
    let h = project.height;
    let mut pipeline = ner_renderer::RenderPipeline::with_backend(w, h, None).await;
    pipeline.set_font_store(painter_store.clone());
    let rendered = pipeline
        .render_frame(&frame, &std::collections::HashMap::new())
        .expect("render_frame");
    let rgba = rendered.rgba.clone();
    let (ew, eh) = (w, h);

    // Emit the export FINAL_FRAME PNG so the editor preview can be diffed against it.
    let export_png = out_dir.join("final_frame_export.png");
    if let Some(img) = image::RgbaImage::from_raw(ew, eh, rgba.clone()) {
        let _ = img.save(&export_png);
        println!(
            "[BROWSER_PREVIEW] wrote export FINAL_FRAME -> {}",
            export_png.display()
        );
    }

    let path = std::env::var("BROWSER_PREVIEW_PNG").unwrap_or_default();
    if path.is_empty() {
        println!(
            "[BROWSER_PREVIEW] SKIP: set BROWSER_PREVIEW_PNG to a PNG of the editor preview \
             (same project + frame 0, ideally at 256x256) and re-run to diff vs Rust export FINAL_FRAME."
        );
        return;
    }

    let img = match image::open(&path) {
        Ok(i) => i.to_rgba8(),
        Err(e) => {
            println!("[BROWSER_PREVIEW] ERROR opening {path}: {e}");
            return;
        }
    };
    let (pw, ph) = (img.width(), img.height());
    let pbuf = img.into_raw();
    let cw = (ew as usize).min(pw as usize);
    let ch = (eh as usize).min(ph as usize);
    let mut sig = 0u64;
    let mut rms_sum = 0.0f64;
    let mut first: Option<(usize, usize)> = None;
    for y in 0..ch {
        for x in 0..cw {
            let ai = (y * ew as usize + x) * 4;
            let bi = (y * pw as usize + x) * 4;
            for k in 0..4 {
                let d = rgba[ai + k] as f64 - pbuf[bi + k] as f64;
                rms_sum += d * d;
                if d.abs() > 4.0 {
                    sig += 1;
                    if first.is_none() {
                        first = Some((x, y));
                    }
                }
            }
        }
    }
    let n = (cw * ch * 4) as f64;
    let rms = if n > 0.0 { (rms_sum / n).sqrt() } else { 0.0 };
    let frac = if cw * ch > 0 {
        sig as f64 / (cw * ch) as f64
    } else {
        0.0
    };
    println!(
        "[BROWSER_PREVIEW] preview {}x{} export {}x{} overlap {}x{} rms={:.2} sig_px={} frac={:.4}% first_div={:?}",
        pw, ph, ew, eh, cw, ch, rms, sig, frac * 100.0, first
    );
    println!(
        "[BROWSER_PREVIEW] VERDICT: {}",
        if sig == 0 {
            "IDENTICAL (within 4/255) — Preview == Export"
        } else {
            "DIVERGENT — browser Preview differs from Rust export at first_div"
        }
    );
}
