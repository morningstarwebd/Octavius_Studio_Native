//! Minimal deterministic feature probe for the production render path.
//!
//! A real saved project (`--project`) is used as a schema donor, then reduced
//! to ONE track with ONE procedural solid - no media, no decoder, no fixture
//! noise. Each step changes exactly ONE feature and compares the rendered
//! pixels against the previous frame:
//!
//!   baseline -> transform opacity -> brightness -> contrast -> mask ->
//!   keyframed opacity at two timestamps
//!
//! A feature that reports "INERT (identical pixels)" did not affect the
//! output; differing bytes mean it executed. This separates "the feature is
//! unsupported or not dispatched" from "the big fixture was wrong" without
//! modifying production code.
//!
//! Usage:
//!   cargo run -p octavius-playback --example renderer_probe -- \
//!       --project <project.json>

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use ner_decoder::FrameProvider;
use octavius_core::model::{AppliedEffect, ClipType, TimeRange};
use octavius_playback::scene::rendering::render_monitor_with_providers;

fn mean_rgb(rgba: &[u8]) -> (f64, f64, f64) {
    let n = (rgba.len() / 4).max(1) as f64;
    let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
    for px in rgba.chunks_exact(4) {
        r += px[0] as f64;
        g += px[1] as f64;
        b += px[2] as f64;
    }
    (r / n, g / n, b / n)
}

fn compare(label: &str, prev: &[u8], cur: &[u8]) -> usize {
    let n = prev.len().min(cur.len());
    let mut differing = 0usize;
    let mut abs_sum = 0u64;
    for (a, b) in prev[..n].iter().zip(cur[..n].iter()) {
        if a != b {
            differing += 1;
            abs_sum += (*a as i32 - *b as i32).unsigned_abs() as u64;
        }
    }
    let (pr, pg, pb) = mean_rgb(prev);
    let (cr, cg, cb) = mean_rgb(cur);
    println!(
        "{label:<26} differing_bytes={differing:<9} mean|diff|={:.4}  mean_rgb {:.1}/{:.1}/{:.1} -> {:.1}/{:.1}/{:.1}  {}",
        abs_sum as f64 / n.max(1) as f64,
        pr, pg, pb, cr, cg, cb,
        if differing > 0 { "EXECUTED" } else { "INERT" }
    );
    differing
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    let mut project_path: Option<PathBuf> = None;
    let mut media: Option<PathBuf> = None;
    let mut i = 1;
    while i < argv.len() {
        if argv[i] == "--project" {
            i += 1;
            project_path = argv.get(i).map(PathBuf::from);
        } else if argv[i] == "--media" {
            i += 1;
            media = argv.get(i).map(PathBuf::from);
        }
        i += 1;
    }
    let Some(project_path) = project_path else {
        eprintln!("--project is required");
        std::process::exit(2);
    };

    // The saved project is only a schema donor: it guarantees every field the
    // production reader expects is present and valid.
    let raw = std::fs::read(&project_path).expect("read project");
    let mut project = octavius_format::decode(&raw).expect("decode project").project;

    // Reduce to one video track that actually owns a clip (sorted: HashMap
    // iteration order is not deterministic) and one clip.
    let mut video_tracks: Vec<String> = project
        .tracks
        .iter()
        .filter(|(_, t)| matches!(t.track_type, octavius_core::model::TrackType::Video))
        .map(|(id, _)| id.clone())
        .collect();
    video_tracks.sort();
    let (track_id, clip_id) = video_tracks
        .into_iter()
        .find_map(|tid| {
            project
                .tracks
                .get(&tid)
                .and_then(|t| t.clip_ids.iter().find(|c| project.clips.contains_key(*c)))
                .map(|cid| (tid, cid.clone()))
        })
        .expect("a video track with a clip");
    project.tracks.retain(|id, _| id == &track_id);
    for seq in project.sequences.values_mut() {
        seq.track_ids.retain(|id| id == &track_id);
    }
    project.clips.retain(|id, _| id == &clip_id);
    project.keyframes_by_clip.clear();
    project.transitions.clear();
    if let Some(t) = project.tracks.get_mut(&track_id) {
        t.clip_ids = vec![clip_id.clone()];
        t.applied_effects.clear();
    }
    {
        let c = project.clips.get_mut(&clip_id).expect("clip");
        if media.is_none() {
            c.clip_type = ClipType::ColorMatte;
            c.asset_id = None;
            c.details = serde_json::json!({ "color": "#FF0000", "width": 640, "height": 360 });
        }
        c.applied_effects.clear();
        c.effect_ids.clear();
        c.keyframe_ids.clear();
        c.display = TimeRange { from: 0.0, to: 2000.0 };
        c.trim = TimeRange { from: 0.0, to: 2000.0 };
        c.transform.opacity = 1.0;
    }
    println!(
        "fixture: 1 track ({track_id}), 1 clip ({clip_id}), kind={:?}, canvas from project",
        project.clips.get(&clip_id).map(|c| c.clip_type.clone()).unwrap_or(ClipType::Video)
    );

    let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
    if let Some(media) = &media {
        let src = project
            .clips
            .get(&clip_id)
            .and_then(|c| c.details.get("src"))
            .and_then(|v| v.as_str())
            .unwrap_or("asset-0")
            .to_string();
        let p = ner_decoder::StreamingVideoProvider::open_blocking_with_timeout(
            media,
            std::time::Duration::from_secs(30),
        )
        .expect("open media");
        providers.insert(src.clone(), Arc::new(p));
        println!("provider bound for src={src} -> {}", media.display());
    }
    let render = |project: &octavius_core::model::Project, t: f64| -> Result<Vec<u8>, String> {
        render_monitor_with_providers(project, t, 0, 0, &providers)
            .map(|f| f.rgba)
            .map_err(|e| format!("{e:#}"))
    };

    let base = render(&project, 500.0).expect("baseline render");
    println!("baseline: {} bytes", base.len());

    // 1. Transform opacity.
    project
        .clips
        .get_mut(&clip_id)
        .unwrap()
        .transform
        .opacity = 0.5;
    let f = render(&project, 500.0).expect("opacity render");
    compare("transform opacity 0.5", &base, &f);
    project
        .clips
        .get_mut(&clip_id)
        .unwrap()
        .transform
        .opacity = 1.0;

    // 2. Brightness (browser percent; 100 = identity).
    project
        .clips
        .get_mut(&clip_id)
        .unwrap()
        .applied_effects
        .push(AppliedEffect {
            id: "fx-bright".into(),
            kind: "brightness".into(),
            enabled: true,
            params: serde_json::json!({ "brightness": 150.0 }),
        });
    let f = render(&project, 500.0).expect("brightness render");
    compare("brightness 150%", &base, &f);

    // 3. Contrast on top.
    project
        .clips
        .get_mut(&clip_id)
        .unwrap()
        .applied_effects
        .push(AppliedEffect {
            id: "fx-contrast".into(),
            kind: "contrast".into(),
            enabled: true,
            params: serde_json::json!({ "contrast": 150.0 }),
        });
    let f = render(&project, 500.0).expect("contrast render");
    compare("contrast 150% (+bright)", &base, &f);

    // 4. Mask covering the left half (canonicalized by the production projection).
    if let Some(obj) = project
        .clips
        .get_mut(&clip_id)
        .unwrap()
        .details
        .as_object_mut()
    {
        obj.insert(
            "masks".into(),
            serde_json::json!({ "masks": [{
                "type": "rectangle", "x": 0.0, "y": 0.0, "width": 0.5, "height": 1.0,
                "points": [ {"x": 0.0, "y": 0.0}, {"x": 0.5, "y": 0.0},
                            {"x": 0.5, "y": 1.0}, {"x": 0.0, "y": 1.0} ]
            }]}),
        );
    }
    let f = render(&project, 500.0).expect("mask render");
    compare("mask left half", &base, &f);

    // 5. Keyframed opacity: 1.0 at 0 ms -> 0.0 at 2000 ms.
    project.keyframes_by_clip.insert(
        clip_id.clone(),
        serde_json::json!({ "opacity": { "keyframes": [
            { "time": 0.0, "value": 1.0 },
            { "time": 2000.0, "value": 0.0 }
        ]} }),
    );
    let early = render(&project, 500.0).expect("keyframe early");
    let late = render(&project, 1500.0).expect("keyframe late");
    compare("keyframed opacity @1500", &early, &late);
}
