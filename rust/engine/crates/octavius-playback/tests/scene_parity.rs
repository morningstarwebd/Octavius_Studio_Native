//! Scene render parity — native side.
//!
//! Builds a small set of deterministic scenes (64×64 canvas, a single
//! solid-colour **image** clip with a varying transform/opacity), writes them
//! as `scene-cases.json` (so the WEB renderer renders the byte-identical
//! scenes), and dumps `render_monitor` RGBA to `native_scene_<case>.rgba` for
//! pixel diffing against the web CanvasRenderer.
//!
//! Clip-type note (2026-09-18): an earlier fixture used a `colormatte` clip.
//! The web *golden* path (`render-instruction-builder.ts`) handles only
//! `video`, `image`, `text`, `caption` — there is no `colormatte` case — so the
//! web side rendered nothing and the diff failed for a **harness** reason, not
//! an engine one. `image` is supported by both engines, so it is the correct
//! shared fixture. See `verify/parity/PARITY_REPORT.md` §"Render parity".
//!
//! Case design: all geometry lands on integer pixel boundaries so scaling never
//! introduces anti-aliasing that would differ legitimately between the two
//! rasterisers. The `opacity` case is the one that exercises blend math.

use octavius_core::model::Project;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Deterministic solid-colour frame provider, keyed by the clip's
/// `details.src`. Both engines read the same `src`, so the web harness returns
/// the same solid colour from `resolveMedia` and the two frames are comparable.
struct SolidFrameProvider {
    width: u32,
    height: u32,
    rgba: [u8; 4],
}

impl ner_decoder::FrameProvider for SolidFrameProvider {
    fn dimensions(&self) -> (u32, u32) {
        (self.width, self.height)
    }
    fn get_frame(&self, time_ms: f64) -> anyhow::Result<ner_decoder::VideoFrame> {
        let mut data = Vec::with_capacity((self.width * self.height * 4) as usize);
        for _ in 0..(self.width * self.height) {
            data.extend_from_slice(&self.rgba);
        }
        Ok(ner_decoder::VideoFrame {
            width: self.width,
            height: self.height,
            data,
            pts_ms: time_ms,
            synthetic: false,
        })
    }
}

fn parity_dir() -> PathBuf {
    std::env::var("PARITY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../verify/parity"))
}

/// `(name, transform, opacity)` for one case. All cases use the same 64×64
/// solid-red image clip `img1` (`details.src = "parity-solid"`).
fn case_transforms() -> Vec<(&'static str, Value, f64)> {
    vec![
        // Baseline: the image fills the whole frame.
        (
            "solid",
            serde_json::json!({
                "x": 0, "y": 0, "scaleX": 1, "scaleY": 1, "rotate": 0,
                "opacity": 1, "flipX": false, "flipY": false,
                "anchorX": 0.5, "anchorY": 0.5
            }),
            1.0,
        ),
        // Scale about the centre: a 32×32 red block in the middle, transparent
        // elsewhere. Boundary at integer pixels (16..48) → no AA.
        (
            "scaled",
            serde_json::json!({
                "x": 0, "y": 0, "scaleX": 0.5, "scaleY": 0.5, "rotate": 0,
                "opacity": 1, "flipX": false, "flipY": false,
                "anchorX": 0.5, "anchorY": 0.5
            }),
            1.0,
        ),
        // Translate right by 16px: the left 16 columns are uncovered.
        (
            "offset",
            serde_json::json!({
                "x": 16, "y": 0, "scaleX": 1, "scaleY": 1, "rotate": 0,
                "opacity": 1, "flipX": false, "flipY": false,
                "anchorX": 0.5, "anchorY": 0.5
            }),
            1.0,
        ),
        // Half opacity: exercises the compositing/blend path.
        (
            "opacity",
            serde_json::json!({
                "x": 0, "y": 0, "scaleX": 1, "scaleY": 1, "rotate": 0,
                "opacity": 0.5, "flipX": false, "flipY": false,
                "anchorX": 0.5, "anchorY": 0.5
            }),
            0.5,
        ),
    ]
}

fn build_project(base: &Value, track_id: &str, transform: &Value) -> Value {
    let mut v = base.clone();
    let seq_id = v["rootSequenceId"].as_str().expect("root seq").to_string();
    v["sequences"][&seq_id]["canvas"]["width"] = serde_json::json!(64);
    v["sequences"][&seq_id]["canvas"]["height"] = serde_json::json!(64);

    // `details.src` is the provider key on BOTH sides: the native evaluator
    // (`clip_eval.rs:239`) and the web compiler (`compile-scene.ts:187`) read
    // `clip.details.src`, and the native renderer looks the provider up by it
    // (`renderer/lib.rs:374`). `details.width/height` is the media box both
    // engines use, so a 64×64 image fills the 64×64 canvas at scale 1.
    v["clips"]["img1"] = serde_json::json!({
        "id": "img1",
        "type": "image",
        "trackId": track_id,
        "name": "Solid",
        "display": { "from": 0, "to": 1000 },
        "trim": { "from": 0, "to": 1000 },
        "transform": transform.clone(),
        "details": { "src": "parity-solid", "width": 64, "height": 64 },
        "appliedEffects": [],
        "effectIds": [],
        "keyframeIds": []
    });
    v["tracks"][track_id]["clipIds"] = serde_json::json!(["img1"]);
    v
}

#[test]
fn dump_native_scene_frames_and_shared_projects() {
    let dir = parity_dir();

    // Start from the same empty project the web harness uses (already proven
    // state-identical), then shape each case from it.
    let base: Value = serde_json::to_value(octavius_core::create_empty_project("parity-scene"))
        .expect("serialize empty project");

    let track_id = base["tracks"]
        .as_object()
        .expect("tracks")
        .iter()
        .find(|(_, t)| t["type"] == "video" || t["trackType"] == "video")
        .map(|(id, _)| id.clone())
        .expect("a video track");

    let frame_index = 15usize; // 15 @ 30fps = 500ms
    let mut manifest = Vec::new();

    for (name, transform, _opacity) in case_transforms() {
        let project_json = build_project(&base, &track_id, &transform);

        let project: Project =
            serde_json::from_value(project_json.clone()).expect("case project must deserialize");

        let mut providers: HashMap<String, Arc<dyn ner_decoder::FrameProvider>> = HashMap::new();
        providers.insert(
            "parity-solid".to_string(),
            Arc::new(SolidFrameProvider {
                width: 64,
                height: 64,
                rgba: [255, 0, 0, 255],
            }),
        );

        let frame = octavius_playback::scene::render_monitor_with_providers(
            &project, 500.0, 64, 64, &providers,
        )
        .expect("render_monitor_with_providers must succeed");

        assert_eq!(64 * 64 * 4, frame.rgba.len(), "{name}: 64x64 RGBA frame");
        std::fs::write(dir.join(format!("native_scene_{name}.rgba")), &frame.rgba)
            .expect("write native_scene_<case>.rgba");

        let px = |x: usize, y: usize| {
            let i = (y * 64 + x) * 4;
            (
                frame.rgba[i],
                frame.rgba[i + 1],
                frame.rgba[i + 2],
                frame.rgba[i + 3],
            )
        };
        let is_red = |p: (u8, u8, u8, u8)| p.0 > 200 && p.1 < 60 && p.2 < 60 && p.3 > 200;

        // Per-case guard: the content must be where the transform says it is,
        // otherwise a "match" between two blank frames would be a false PASS.
        // The *background* colour is deliberately not asserted — the native
        // monitor paints an opaque background, so "uncovered" means "not red"
        // rather than "transparent".
        match name {
            "solid" => {
                assert!(
                    is_red(px(32, 32)),
                    "{name}: centre must be red, got {:?}",
                    px(32, 32)
                );
                assert!(
                    is_red(px(0, 0)),
                    "{name}: corner must be red, got {:?}",
                    px(0, 0)
                );
            }
            "scaled" => {
                assert!(
                    is_red(px(32, 32)),
                    "{name}: centre must be red, got {:?}",
                    px(32, 32)
                );
                assert!(
                    !is_red(px(0, 0)),
                    "{name}: corner must be UNCOVERED (scaled to centre), got {:?}",
                    px(0, 0)
                );
            }
            "offset" => {
                assert!(
                    is_red(px(32, 32)),
                    "{name}: centre must be red, got {:?}",
                    px(32, 32)
                );
                assert!(
                    !is_red(px(0, 32)),
                    "{name}: left edge must be uncovered by +16px, got {:?}",
                    px(0, 32)
                );
            }
            "opacity" => {
                let c = px(32, 32);
                assert!(
                    c.0 > 100 && c.1 < 60 && c.2 < 60 && c.3 > 0,
                    "{name}: centre must be a half-strength red, got {c:?}"
                );
            }
            _ => unreachable!(),
        }

        println!(
            "native {name} centre={:?} corner={:?}",
            px(32, 32),
            px(0, 0)
        );

        manifest.push(serde_json::json!({
            "name": name,
            "frameIndex": frame_index,
            "project": project_json,
        }));
    }

    std::fs::write(
        dir.join("scene-cases.json"),
        serde_json::to_string_pretty(&manifest).expect("serialize manifest"),
    )
    .expect("write scene-cases.json");
}
