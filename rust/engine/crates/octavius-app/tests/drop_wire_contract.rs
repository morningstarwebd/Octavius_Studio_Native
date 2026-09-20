//! Bridge wire-contract — the `octavius_drop_media` payload shape (Fix 1).
//!
//! WHY THIS FILE EXISTS
//! --------------------
//! `octavius_drop_media` deserializes the drag intent straight into
//! `DropIntent`:
//!
//! ```ignore
//! let intent: DropIntent =
//!     serde_json::from_value(intent).map_err(|e| format!("invalid drop intent: {e:#}"))?;
//! let outcome = commit_external_drop(&mut store, &intent);
//! ```
//!
//! So the wire contract has the same two halves as `octavius_dispatch`, and both
//! must hold:
//!
//!   1. the UI's camelCase intent deserializes into `DropIntent`
//!      (`#[serde(rename_all = "camelCase")]`);
//!   2. `commit_external_drop` APPLIES it to the native project.
//!
//! A silent mismatch in either half is the whole defect: the drag would look
//! correct on the canvas while the native timeline never received the clip. The
//! shapes below are copied from what `apps/editor-ui` sends — see
//! `src/features/editor/bridge/native-drop-client.ts` and
//! `tests/native-drop-client-contract.test.ts` on the TS side, which asserts
//! those payloads leave the UI unmodified.
//!
//! The ABSENT-option path matters most: `timeline.tsx` builds the intent with
//! `dropTimeMs` and `targetTrackId` possibly `undefined`, and JSON drops
//! `undefined` keys — so a drop with neither is the common case (the `+` button
//! append), not an edge case.

use octavius_app::dispatch::Store;
use octavius_app::timeline_ops::{commit_external_drop, DropIntent};
use serde_json::{json, Value};

/// Deserialize exactly the way `octavius_drop_media` does.
fn parse(intent: Value) -> Result<DropIntent, String> {
    serde_json::from_value(intent).map_err(|e| format!("{e:#}"))
}

/// The common drop: a video with no explicit lane and no drop time — the shape
/// `timeline.tsx` sends when the pointer is over empty timeline space.
fn video_intent() -> Value {
    json!({
        "assetId": "asset-1",
        "name": "clip.mp4",
        "fileType": "video",
        "src": "asset://clip.mp4",
        "durationMs": 5000.0,
        "width": 1920.0,
        "height": 1080.0,
        "fps": 30.0,
    })
}

/// The cold-open project's V1 lane id (`create_empty_project` gives it a fresh
/// uuid, so it must be looked up rather than assumed).
fn video_lane(store: &Store) -> String {
    store
        .project
        .tracks
        .values()
        .find(|t| t.name == "V1")
        .map(|t| t.id.clone())
        .expect("the cold-open project has a V1 lane")
}

#[test]
fn a_full_intent_deserializes_and_lands_a_clip() {
    let mut store = Store::new("t");
    let lane = video_lane(&store);
    let intent = parse(json!({
        "assetId": "asset-1",
        "name": "clip.mp4",
        "fileType": "video",
        "src": "asset://clip.mp4",
        "durationMs": 5000.0,
        "width": 1920.0,
        "height": 1080.0,
        "fps": 30.0,
        "dropTimeMs": 1200.0,
        "targetTrackId": lane,
    }))
    .expect("the full intent must deserialize");

    let out = commit_external_drop(&mut store, &intent);
    assert!(out.success, "{:?}", out.error);
    assert!(!out.created_track, "the explicit lane was used");
    let clip = &store.project.clips[out.clip_id.as_deref().unwrap()];
    assert_eq!(clip.display.from, 1200.0);
    assert_eq!(clip.asset_id.as_deref(), Some("asset-1"));
    assert_eq!(clip.details["src"], "asset://clip.mp4");
}

#[test]
fn the_absent_option_keys_are_the_common_path() {
    // `timeline.tsx` omits `dropTimeMs` / `targetTrackId` / `color` whenever the
    // pointer is over empty space, and `JSON.stringify` drops those keys. This is
    // the ordinary drop, so it must deserialize without any default help.
    let intent = parse(video_intent()).expect("an intent with no optional keys is valid");
    assert!(intent.drop_time_ms.is_none());
    assert!(intent.target_track_id.is_none());
    assert!(intent.color.is_none());

    // The cold-open project already has V1, so the drop reuses it (empty lane)
    // rather than creating a lane.
    let mut store = Store::new("t");
    let out = commit_external_drop(&mut store, &intent);
    assert!(out.success, "{:?}", out.error);
    assert!(
        !out.created_track,
        "V1 exists and is empty, so it is reused"
    );
    assert_eq!(
        store.project.clips[out.clip_id.as_deref().unwrap()]
            .display
            .from,
        0.0
    );
}

#[test]
fn explicit_nulls_are_accepted_as_absent() {
    // A caller that spreads an object where the key exists but is `null` must not
    // be rejected — `Option<f64>` accepts null and turns it into `None`.
    let intent = parse(json!({
        "assetId": "asset-1",
        "name": "clip.mp4",
        "fileType": "video",
        "src": "asset://clip.mp4",
        "durationMs": 5000.0,
        "width": 1920.0,
        "height": 1080.0,
        "fps": 30.0,
        "dropTimeMs": Value::Null,
        "targetTrackId": Value::Null,
        "color": Value::Null,
    }))
    .expect("explicit nulls must be accepted");
    assert!(intent.drop_time_ms.is_none());
    assert!(intent.target_track_id.is_none());
    assert!(intent.color.is_none());
}

#[test]
fn the_dimensions_default_to_zero_and_are_sanitized_by_the_intent() {
    // Rust has no `undefined`, so a missing width/height/fps arrives as 0.0. The
    // drop sanitizes those to the TS fallbacks (1920/1080/30) only for a
    // FIRST-video canvas adoption, which is what the TS `|| 1920` does too.
    let intent = parse(json!({
        "assetId": "asset-1",
        "name": "clip.mp4",
        "fileType": "video",
        "src": "asset://clip.mp4",
        "durationMs": 5000.0,
    }))
    .expect("omitted dimensions must be valid");
    assert_eq!(intent.width, 0.0);
    assert_eq!(intent.height, 0.0);
    assert_eq!(intent.fps, 0.0);

    let mut store = Store::new("t");
    let out = commit_external_drop(&mut store, &intent);
    assert!(out.success, "{:?}", out.error);
    // First video with no declared size adopts the TS fallback canvas
    // (1920x1080) over the cold-open 1080x1920 vertical default.
    let seq = &store.project.sequences[&store.project.root_sequence_id];
    assert_eq!(seq.canvas.width, 1920);
    assert_eq!(seq.canvas.height, 1080);
    assert_eq!(seq.fps, 30.0);
}

#[test]
fn a_malformed_intent_does_not_deserialize() {
    // Missing `assetId`: the struct has no default, so this must be an Err rather
    // than a drop that lands with an empty asset id.
    let err = parse(json!({
        "name": "clip.mp4",
        "fileType": "video",
        "src": "asset://clip.mp4",
        "durationMs": 5000.0,
    }))
    .expect_err("a missing assetId must be rejected");
    assert!(err.contains("assetId"), "the error names the field: {err}");
}

#[test]
fn a_refused_drop_reports_the_product_error_and_not_an_ipc_fault() {
    // The native half is what decides legality; the shell wraps the outcome, so
    // the important property here is that a refusal is `Ok(outcome)` with
    // `success: false` — never an Err.
    let mut store = Store::new("t");
    let lane = video_lane(&store);
    let intent = parse(json!({
        "assetId": "asset-1",
        "name": "song.mp3",
        "fileType": "audio",
        "src": "asset://song.mp3",
        "durationMs": 5000.0,
        "targetTrackId": lane,
    }))
    .expect("the intent itself is well formed");

    let out = commit_external_drop(&mut store, &intent);
    assert!(!out.success);
    assert_eq!(
        out.error.as_deref(),
        Some("Audio clips cannot be moved to Video tracks")
    );
    assert!(out.clip_id.is_none());
}

#[test]
fn the_drop_is_one_undo_entry_on_the_wire_path_too() {
    // The whole reason the drop is a single command: the UI's undo must reverse
    // the entire gesture. A VIDEO drop onto the cold-open project also creates
    // nothing, so use an audio drop onto a fresh audio lane to prove the
    // create-then-place pair collapses.
    let mut store = Store::new("t");
    // Remove the cold-open pair so the drop must create its own lane.
    store.project.tracks.clear();
    for seq in store.project.sequences.values_mut() {
        seq.track_ids.clear();
    }
    store.history = octavius_core::history::History::new();

    let intent = parse(video_intent()).expect("valid");
    let out = commit_external_drop(&mut store, &intent);
    assert!(out.success, "{:?}", out.error);
    assert!(out.created_track);
    let track_id = out.track_id.clone().unwrap();
    let clip_id = out.clip_id.clone().unwrap();

    assert_eq!(store.history.depth(), 1, "one entry for the whole gesture");
    assert!(store.undo());
    assert!(!store.project.tracks.contains_key(&track_id));
    assert!(!store.project.clips.contains_key(&clip_id));
}
