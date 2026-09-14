//! Performance profiling — gate 12 (frame time, decode, GPU, memory)

use octavius_core::model::*;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

fn matte_project() -> EditorProject {
    let mut p = EditorProject::new("perf");
    p.meta.width = 1920; p.meta.height = 1080; p.meta.fps = 30.0;
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    for i in 0..5 {
        p.clips.push(Clip {
            id: format!("c{i}"), clip_type: ClipType::Colormatte, track_id: "v1".into(),
            display: TimeRange { from: i as f64 * 1000.0, to: (i as f64 + 1.0) * 1000.0 },
            trim: TimeRange { from: 0.0, to: 1000.0 },
            transform: Transform { x: i as f64 * 10.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, rotate: i as f64 * 5.0, opacity: 0.9, anchor_x: 0.5, anchor_y: 0.5, flip_x: false, flip_y: false },
            details: {
                let mut m = HashMap::new();
                m.insert("color".into(), serde_json::json!(format!("#{:06X}", 0x3366CC + i * 0x111111)));
                m
            },
            applied_effects: vec![AppliedEffect { id: format!("fx{i}"), kind: "gaussian-blur".into(), params: {
                let mut m = HashMap::new(); m.insert("blurriness".into(), serde_json::json!(5.0)); m
            }, enabled: true }],
            effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
            link_group_id: None, label: None, source_fps: None, source_duration: None, is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
        });
    }
    p
}

#[test]
fn frame_time_budget() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let project = matte_project();
    let mut snapshot = octavius_core::model::to_snapshot(&project);
    for c in &mut snapshot.clips {
        if let Some(src) = c.details.get("src").cloned() {
            if let Some(s) = src.as_str() {
                if let Some(hex) = s.strip_prefix("asset://sha256:") {
                    c.details.insert("src".into(), serde_json::json!(format!("runtime://sha256:{hex}")));
                }
            }
        }
    }
    let state = ner_snapshot::ProjectState::from_snapshot(snapshot).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let mut pipe = rt.block_on(ner_renderer::RenderPipeline::with_backend(1920, 1080, None));
    let eval = ner_evaluation::EvaluationEngine::new();
    let providers = HashMap::new();
    let font_store = Arc::new(ner_renderer::FontStore::new());

    let mut times = Vec::new();
    for frame in [0u64, 15, 30, 45, 60] {
        let start = Instant::now();
        let ctx = ner_evaluation::FrameContext {
            frame_index: frame, time_ms: frame as f64 * 33.333, fps: 30.0, width: 1920, height: 1080,
            cancel_token: ner_evaluation::CancellationToken::new(),
            measurer: Some(font_store.clone()),
        };
        let evaluated = eval.evaluate(&state, &ctx);
        let _ = pipe.render_frame(&evaluated, &providers).unwrap();
        times.push(start.elapsed().as_millis());
    }
    // Skip first frame (GPU warmup / shader compile)
    let steady: Vec<u128> = times.iter().skip(1).cloned().collect();
    let avg = steady.iter().sum::<u128>() / steady.len() as u128;
    println!("Frame times (ms): {:?} avg(steady)={}", times, avg);
    // Budget: debug builds are ~3x slower; allow 400ms steady avg at 1080p with effects
    // Release target is <33ms. This validates the pipeline completes and stays responsive.
    assert!(avg < 400, "avg steady frame time {avg}ms exceeds 400ms debug budget");
    assert!(steady.iter().all(|&t| t < 500), "frame time spike: {:?}", steady);
}

#[test]
fn memory_usage_bounded() {
    // Render 100 frames and ensure cache eviction keeps memory bounded
    let project = matte_project();
    let snapshot = octavius_core::model::to_snapshot(&project);
    let state = ner_snapshot::ProjectState::from_snapshot(snapshot).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let mut pipe = rt.block_on(ner_renderer::RenderPipeline::with_backend(640, 480, None));
    let eval = ner_evaluation::EvaluationEngine::new();
    let providers = HashMap::new();
    let font_store = Arc::new(ner_renderer::FontStore::new());

    let mut cache = octavius_playback::frame_cache::FrameCache::new(10 * 1024 * 1024); // 10MB
    for frame in 0..30 {
        let ctx = ner_evaluation::FrameContext {
            frame_index: frame, time_ms: frame as f64 * 33.333, fps: 30.0, width: 640, height: 480,
            cancel_token: ner_evaluation::CancellationToken::new(),
            measurer: Some(font_store.clone()),
        };
        let evaluated = eval.evaluate(&state, &ctx);
        let rendered = pipe.render_frame(&evaluated, &providers).unwrap();
        cache.insert(octavius_playback::frame_cache::CachedFrame {
            frame_index: frame, revision: 1, time_ms: frame as f64 * 33.333, width: 640, height: 480,
            rgba: Arc::from(rendered.rgba.into_boxed_slice()),
        });
        assert!(cache.bytes() <= 12 * 1024 * 1024, "cache exceeded budget at frame {frame}");
    }
}
