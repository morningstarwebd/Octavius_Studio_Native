//! Scene render parity — native side.
//!
//! Builds one small deterministic scene (64×64 canvas, a single solid-red
//! ColorMatte clip), writes it as `scene-project.json` (so the WEB renderer
//! renders the byte-identical scene), and dumps `render_monitor` RGBA to
//! `native_scene.rgba` for pixel diffing against the web CanvasRenderer.

use octavius_core::model::Project;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn parity_dir() -> PathBuf {
    std::env::var("PARITY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../verify/parity")
        })
}

#[test]
fn dump_native_scene_frame_and_shared_project() {
    let dir = parity_dir();

    // Start from the same empty project the web harness uses (already proven
    // state-identical), then shape it into the parity scene.
    let mut v: Value = serde_json::to_value(octavius_core::create_empty_project("parity-scene"))
        .expect("serialize empty project");

    let seq_id = v["rootSequenceId"].as_str().expect("root seq").to_string();
    v["sequences"][&seq_id]["canvas"]["width"] = serde_json::json!(64);
    v["sequences"][&seq_id]["canvas"]["height"] = serde_json::json!(64);

    let track_id = v["tracks"]
        .as_object()
        .expect("tracks")
        .iter()
        .find(|(_, t)| t["type"] == "video" || t["trackType"] == "video")
        .map(|(id, _)| id.clone())
        .expect("a video track");

    let clip = serde_json::json!({
        "id": "cm1",
        "type": "colormatte",
        "trackId": track_id,
        "name": "Color Matte",
        "display": { "from": 0, "to": 1000 },
        "trim": { "from": 0, "to": 1000 },
        "transform": {
            "x": 0, "y": 0, "scaleX": 1, "scaleY": 1, "rotate": 0,
            "opacity": 1, "flipX": false, "flipY": false,
            "anchorX": 0.5, "anchorY": 0.5
        },
        // Web reads `details.color` for colormatte (frame-renderer.tsx:394).
        "details": { "color": "#ff0000" },
        "appliedEffects": [],
        "effectIds": [],
        "keyframeIds": []
    });
    v["clips"]["cm1"] = clip;
    v["tracks"][&track_id]["clipIds"] = serde_json::json!(["cm1"]);

    std::fs::write(
        dir.join("scene-project.json"),
        serde_json::to_string_pretty(&v).expect("serialize"),
    )
    .expect("write scene-project.json");

    let project: Project = serde_json::from_value(v).expect("scene project must deserialize");
    let frame = octavius_playback::scene::render_monitor(&project, 500.0, 64, 64)
        .expect("render_monitor must succeed");

    assert_eq!(64 * 64 * 4, frame.rgba.len(), "64x64 RGBA frame");
    std::fs::write(dir.join("native_scene.rgba"), &frame.rgba).expect("write native_scene.rgba");

    // Sanity: a solid red matte must actually be red, otherwise a "match"
    // between two blank frames would be a false PASS.
    let (r, g, b, a) = (frame.rgba[0], frame.rgba[1], frame.rgba[2], frame.rgba[3]);
    println!("native center pixel rgba = {r},{g},{b},{a}");
    assert!(r > 200 && g < 60 && b < 60 && a > 200, "expected solid red, got {r},{g},{b},{a}");
}
