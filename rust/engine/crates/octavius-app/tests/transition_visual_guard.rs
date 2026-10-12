//! PREVIEW_FIX Phase 6 — video transitions attach to visual clips only.
//!
//! A selected audio clip must never capture a video transition, even when a
//! video clip sits under the playhead. The panels pick a visual target and
//! both reducers reject the rest; this file pins the Rust reducer half
//! through the real `Store`.

use octavius_app::dispatch::Store;
use octavius_app::timeline_ops::{commit_external_drop, DropIntent};
use octavius_core::commands::apply_transition;
use serde_json::json;

fn parse(intent: serde_json::Value) -> DropIntent {
    serde_json::from_value(intent).expect("test intent must deserialize")
}

fn drop_clip(store: &mut Store, file_type: &str, name: &str, lane: Option<String>) -> String {
    let mut value = json!({
        "assetId": "asset-1",
        "name": name,
        "fileType": file_type,
        "src": format!("asset://{name}"),
        "durationMs": 5000.0,
        "width": 1920.0,
        "height": 1080.0,
        "fps": 30.0,
    });
    if let Some(lane) = lane {
        value["targetTrackId"] = json!(lane);
    }
    let out = commit_external_drop(store, &parse(value));
    assert!(out.success, "drop must land: {:?}", out.error);
    out.clip_id.expect("drop reports its clip id")
}

fn lanes(store: &Store) -> (String, String) {
    let video = store
        .project
        .tracks
        .values()
        .find(|t| t.name == "V1")
        .map(|t| t.id.clone())
        .expect("cold-open project has a V1 lane");
    let audio = store
        .project
        .tracks
        .values()
        .find(|t| t.name == "A1")
        .map(|t| t.id.clone())
        .expect("cold-open project has an A1 lane");
    (video, audio)
}

#[test]
fn transition_on_audio_clip_is_rejected() {
    let mut store = Store::new("t");
    let (_video, audio) = lanes(&store);
    let audio_clip = drop_clip(&mut store, "audio", "song.mp3", Some(audio));
    let before = store.project.transitions.len();
    let applied = store.dispatch(apply_transition(
        &audio_clip,
        None,
        "wipe",
        500.0,
        Default::default(),
        None,
        None,
        None,
        None,
    ));
    assert!(!applied, "audio clip must not accept a video transition");
    assert_eq!(
        store.project.transitions.len(),
        before,
        "no transition may be stored on audio"
    );
}

#[test]
fn transition_on_video_clip_is_stored() {
    let mut store = Store::new("t");
    let (video, _audio) = lanes(&store);
    let video_clip = drop_clip(&mut store, "video", "clip.mp4", Some(video));
    let applied = store.dispatch(apply_transition(
        &video_clip,
        None,
        "wipe",
        500.0,
        Default::default(),
        None,
        None,
        None,
        None,
    ));
    assert!(applied, "video clip must accept a video transition");
    assert!(
        store
            .project
            .transitions
            .values()
            .any(|t| t.outgoing_clip_id == video_clip),
        "transition must reference the video clip"
    );
}
