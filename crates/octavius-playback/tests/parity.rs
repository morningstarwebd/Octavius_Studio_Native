//! Preview vs Export frame parity — validates that the SAME evaluate_and_render
//! implementation produces byte-identical frames when called from the preview
//! path and the export path at identical resolution/settings.

use octavius_core::model::*;
use std::collections::HashMap;
use std::sync::Arc;

fn matte_project_with_effect() -> EditorProject {
    let mut p = EditorProject::new("parity");
    p.meta.width = 128;
    p.meta.height = 128;
    p.meta.fps = 30.0;
    p.tracks.push(Track {
        id: "v1".into(), track_type: TrackType::Video, order: 0,
        name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None,
    });
    p.clips.push(Clip {
        id: "c1".into(), clip_type: ClipType::Colormatte, track_id: "v1".into(),
        display: TimeRange { from: 0.0, to: 1000.0 },
        trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: Transform { x: 10.0, y: 20.0, scale_x: 0.8, scale_y: 0.8, rotate: 15.0, opacity: 0.9, anchor_x: 0.5, anchor_y: 0.5, flip_x: false, flip_y: false },
        details: {
            let mut m = HashMap::new();
            m.insert("color".into(), serde_json::json!("#3366CC"));
            m
        },
        applied_effects: vec![
            octavius_core::model::AppliedEffect {
                id: "fx1".into(), kind: "gaussian-blur".into(),
                params: {
                    let mut m = HashMap::new();
                    m.insert("blurriness".into(), serde_json::json!(5.0));
                    m
                },
                enabled: true,
            }
        ],
        effect_ids: vec!["fx1".into()],
        keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: None, label: None, source_fps: None, source_duration: None,
        is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });
    p
}

#[test]
fn preview_export_frame_bytes_identical() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let project = matte_project_with_effect();
    let mut snapshot = octavius_core::model::to_snapshot(&project);
    // asset:// → runtime:// rewrite (normally done by octavius-app snapshot_bridge)
    for c in &mut snapshot.clips {
        if let Some(src) = c.details.get("src").cloned() {
            if let Some(s) = src.as_str() {
                if let Some(hex) = s.strip_prefix("asset://sha256:") {
                    c.details.insert("src".into(), serde_json::json!(format!("runtime://sha256:{hex}")));
                }
            }
        }
    }
    let fps = 30.0;
    let (w, h) = (128, 128);

    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();

    // Two independent pipelines at same resolution — one simulates preview, one export
    let mut preview_pipe = rt.block_on(ner_renderer::RenderPipeline::with_backend(w, h, None));
    let mut export_pipe = rt.block_on(ner_renderer::RenderPipeline::with_backend(w, h, None));

    // Empty providers / font store for colormatte (no media)
    let providers = HashMap::new();
    let font_store = Arc::new(ner_renderer::FontStore::new());
    let eval = ner_evaluation::EvaluationEngine::new();
    let state = ner_snapshot::ProjectState::from_snapshot(snapshot).unwrap();

    for frame in [0u64, 5, 15] {
        let preview = octavius_playback::engine::evaluate_and_render(
            &state, &mut preview_pipe, &providers, &font_store, &eval, fps, w, h, frame,
        ).unwrap();
        let export = octavius_playback::engine::evaluate_and_render(
            &state, &mut export_pipe, &providers, &font_store, &eval, fps, w, h, frame,
        ).unwrap();
        assert_eq!(preview.len(), export.len(), "size mismatch frame {frame}");
        assert_eq!(preview, export, "byte mismatch frame {frame}: preview vs export must be identical");
    }
}

#[test]
fn text_rendering_parity_preview_export() {
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let mut p = EditorProject::new("text-parity");
    p.meta.width = 320; p.meta.height = 240; p.meta.fps = 30.0;
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.tracks.push(Track { id: "t1".into(), track_type: TrackType::Text, order: 1, name: "T1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.clips.push(Clip {
        id: "bg".into(), clip_type: ClipType::Colormatte, track_id: "v1".into(),
        display: TimeRange { from: 0.0, to: 1000.0 }, trim: TimeRange { from: 0.0, to: 1000.0 },
        transform: Transform::default(),
        details: {
            let mut m = HashMap::new();
            m.insert("color".into(), serde_json::json!("#111111"));
            m
        },
        applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: None, label: None, source_fps: None, source_duration: None, is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });
    p.clips.push(Clip {
        id: "txt".into(), clip_type: ClipType::Text, track_id: "t1".into(),
        display: TimeRange { from: 100.0, to: 900.0 }, trim: TimeRange { from: 0.0, to: 800.0 },
        transform: Transform { x: 0.0, y: -30.0, scale_x: 1.0, scale_y: 1.0, rotate: 0.0, opacity: 1.0, anchor_x: 0.5, anchor_y: 0.5, flip_x: false, flip_y: false },
        details: {
            let mut m = HashMap::new();
            m.insert("text".into(), serde_json::json!("PARITY TEST"));
            m.insert("fontFamily".into(), serde_json::json!("Inter"));
            m.insert("fontSize".into(), serde_json::json!(48.0));
            m.insert("color".into(), serde_json::json!("#FFFFFF"));
            m
        },
        applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: HashMap::new(),
        link_group_id: None, label: None, source_fps: None, source_duration: None, is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    });

    let mut snapshot = octavius_core::model::to_snapshot(&p);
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
    let mut pipe_a = rt.block_on(ner_renderer::RenderPipeline::with_backend(320, 240, None));
    let mut pipe_b = rt.block_on(ner_renderer::RenderPipeline::with_backend(320, 240, None));
    let font_store = Arc::new(ner_renderer::FontStore::new());
    let eval = ner_evaluation::EvaluationEngine::new();
    let providers = HashMap::new();

    for frame in [3u64, 12, 20] {
        let a = octavius_playback::engine::evaluate_and_render(&state, &mut pipe_a, &providers, &font_store, &eval, 30.0, 320, 240, frame).unwrap();
        let b = octavius_playback::engine::evaluate_and_render(&state, &mut pipe_b, &providers, &font_store, &eval, 30.0, 320, 240, frame).unwrap();
        assert_eq!(a, b, "text frame {frame} must be byte-identical between preview and export pipelines");
        // Also verify text actually rendered (not just background): frame should not be uniform
        let unique: std::collections::HashSet<_> = a.chunks(4).take(1000).collect();
        assert!(unique.len() > 2, "text frame {frame} appears uniform — text may not have rendered");
    }
}
