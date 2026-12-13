//! Legacy-project evidence for the Input LUT adoption.
//!
//! The fixtures are byte-for-byte COPIES of the real export fixture
//! `rust/export/tests/fixtures/simple-video.json` with a Lumetri effect
//! injected. Originals are never modified. Each case verifies that the stored
//! wire value survives load/save, that the bridge resolves it as documented,
//! that a GPU request is CPU-routed only when a real transform is active, and
//! that the rendered frame is written as evidence.

use std::collections::HashMap;
use std::sync::Arc;

use ner_evaluation::{CancellationToken, EvaluationEngine, FrameContext};
use ner_protocol::snapshot::ExportSnapshot;
use ner_renderer::{Backend, RenderPipeline};
use ner_snapshot::ProjectState;

const FIXTURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../verify/fixtures/input-lut/"
);

#[derive(Clone, Copy)]
struct Case {
    file: &'static str,
    wire: &'static str,
    active: bool,
}

const CASES: [Case; 5] = [
    Case { file: "no-lut.json", wire: "", active: false },
    Case { file: "recognized.json", wire: "sony-slog", active: true },
    Case { file: "unsupported-legacy.json", wire: "sony-slog2", active: false },
    Case { file: "unknown-value.json", wire: "invented-log", active: false },
    Case { file: "active-gpu-requested.json", wire: "arri-logc4", active: true },
];

fn wire_of(snapshot: &ExportSnapshot) -> Option<String> {
    snapshot.clips.iter().flat_map(|c| c.applied_effects.iter()).find_map(|fx| {
        fx.params
            .get("basicCorrection")
            .and_then(|v| v.get("inputLut"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
    })
}

#[test]
fn legacy_input_lut_projects_roundtrip_and_route() {
    for case in CASES {
        let raw = std::fs::read_to_string(format!("{FIXTURES}{}", case.file))
            .unwrap_or_else(|e| panic!("{}: {e}", case.file));
        let snapshot: ExportSnapshot = serde_json::from_str(&raw).unwrap();

        // 1. Stored value survives a serialize → parse cycle (save/reload
        //    at the snapshot boundary).
        let saved = serde_json::to_string(&snapshot).unwrap();
        let reloaded: ExportSnapshot = serde_json::from_str(&saved).unwrap();
        let wire = wire_of(&reloaded);
        assert_eq!(wire.as_deref(), if case.wire.is_empty() { None } else { Some(case.wire) },
            "{}: stored wire value must survive save/reload", case.file);

        // 2. Bridge authority resolves the value exactly as documented.
        let idx = ner_color::builtin::input_lut_index(case.wire);
        let has_transform = ner_color::builtin::input_lut_color_space(idx).is_some();
        assert_eq!(has_transform, case.active, "{}: unexpected transform availability", case.file);
        if !case.active && !case.wire.is_empty() {
            let known_legacy = ["sony-slog2", "red-log", "red-log3g", "fuji-flog"].contains(&case.wire);
            if known_legacy {
                assert_ne!(idx, 0, "{}: legacy slot must be preserved, not rewritten to none", case.file);
            } else {
                assert_eq!(idx, 0, "{}: truly unknown wire value must resolve to none", case.file);
            }
        }

        // 3. Evaluation reaches the renderer with the resolved index.
        let project = ProjectState::from_snapshot(reloaded.clone()).unwrap();
        let eval = EvaluationEngine::new();
        let ctx = FrameContext {
            frame_index: 0,
            time_ms: 0.0,
            fps: reloaded.fps,
            width: 64,
            height: 64,
            cancellation: CancellationToken::new(),
            measurer: None,
        };
        let evaluated = eval.evaluate(&project, &ctx);
        let seen = evaluated
            .clips
            .iter()
            .flat_map(|c| c.effects.iter())
            .find(|fx| fx.kind == "ocx-color-grade")
            .map(|fx| fx.params.lumetri_input_lut);
        assert_eq!(seen.unwrap_or(0.0), idx as f32, "{}: bridge must reach EffectParams", case.file);

        // 4. A GPU request must be CPU-routed exactly when a transform exists.
        //    `with_backend_blocking` avoids nesting an executor inside a test.
        let mut pipeline = RenderPipeline::with_backend_blocking(64, 64, Some(Backend::Gpu));
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let rendered = pipeline.render_frame(&evaluated, &providers).unwrap();
        let backend = pipeline.last_backend();
        assert_eq!(
            backend,
            if case.active { Backend::Cpu } else { Backend::Gpu },
            "{}: wrong compositor path",
            case.file
        );

        // 5. Retain real frame evidence (not an in-memory assertion only).
        let out_dir = format!("{FIXTURES}out");
        std::fs::create_dir_all(&out_dir).unwrap();
        let out = format!("{out_dir}/{}.png", case.file.trim_end_matches(".json"));
        image::save_buffer(out, &rendered.rgba, 64, 64, image::ColorType::Rgba8).unwrap();

        println!(
            "[E2E] {} wire={:?} index={} transform={} backend={:?} bytes={}",
            case.file, case.wire, idx, case.active, backend, rendered.rgba.len()
        );
    }
}

/// Batch 4 gap: an active Input LUT and a Creative Look must both survive the
/// same CPU-routed frame; neither operation may silently replace the other.
#[test]
fn creative_look_and_active_input_lut_both_apply() {
    let raw = std::fs::read_to_string(format!("{FIXTURES}recognized.json")).unwrap();
    let mut base: ExportSnapshot = serde_json::from_str(&raw).unwrap();
    // The fixture's media is not supplied to this test, so use a lit colour
    // matte: black would stay black under every look and prove nothing.
    base.clips[0].clip_type = "colormatte".into();
    base.clips[0].details = HashMap::from([(
        "color".to_string(),
        serde_json::Value::String("#808080".to_string()),
    )]);
    // The fixture transform is centred for 1920x1080; at 64x64 it would place
    // the matte entirely off-canvas.
    base.clips[0].transform.x = 0.0;
    base.clips[0].transform.y = 0.0;

    let mut with_look = base.clone();
    with_look.clips[0].applied_effects[0].params.insert(
        "creative".into(),
        serde_json::json!({ "look": "cinematic", "intensity": 100.0, "enabled": true }),
    );

    // Same look, but with the Input LUT explicitly set to none.
    let mut no_lut = with_look.clone();
    if let Some(bc) = no_lut.clips[0].applied_effects[0]
        .params
        .get_mut("basicCorrection")
        .and_then(|v| v.as_object_mut())
    {
        bc.insert("inputLut".into(), serde_json::json!("none"));
    }

    let render = |snap: &ExportSnapshot| {
        let project = ProjectState::from_snapshot(snap.clone()).unwrap();
        let eval = EvaluationEngine::new();
        let ctx = FrameContext {
            frame_index: 0,
            time_ms: 0.0,
            fps: snap.fps,
            width: 64,
            height: 64,
            cancellation: CancellationToken::new(),
            measurer: None,
        };
        let evaluated = eval.evaluate(&project, &ctx);
        let mut pipeline = RenderPipeline::with_backend_blocking(64, 64, Some(Backend::Gpu));
        let providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        let rgba = pipeline.render_frame(&evaluated, &providers).unwrap().rgba;
        (rgba, pipeline.last_backend())
    };

    let (both, both_backend) = render(&with_look);
    let (lut_only, _) = render(&base);
    let (look_only, _) = render(&no_lut);

    assert_eq!(both_backend, Backend::Cpu, "active Input LUT must still force CPU");
    assert_ne!(both, lut_only, "Creative Look must change pixels after the Input LUT");
    assert_ne!(both, look_only, "Input LUT must still change pixels when a look is active");
    println!(
        "[E2E] look+lut interaction: backend={both_backend:?} bytes={} differing_from_lut_only={} differing_from_look_only={}",
        both.len(), both != lut_only, both != look_only
    );
}
