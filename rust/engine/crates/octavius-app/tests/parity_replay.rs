//! Parity replay — native side.
//!
//! Reads the SAME `verify/parity/sequence.json` the web runner replays and
//! dispatches it through the native `Store`. `EditorCommand` is
//! `#[serde(tag="type",content="payload")]` SCREAMING_SNAKE, i.e. byte-identical
//! to the TS action objects, so one sequence drives both engines and the two
//! resulting projects can be diffed (N3/N4 acceptance).
//!
//! The default V1/A1 lane ids are uuids generated at init, so the sequence
//! refers to them as `@video`/`@audio` and this runner resolves them against
//! its own project — exactly what the web runner does.

use octavius_app::dispatch::Store;
use octavius_core::commands::EditorCommand;
use octavius_core::model::TrackType;
use serde_json::Value;
use std::path::{Path, PathBuf};

fn parity_dir() -> PathBuf {
    std::env::var("PARITY_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../verify/parity"))
}

fn subst(v: &mut Value, video: &str, audio: &str) {
    match v {
        Value::String(s) => {
            if s == "@video" {
                *s = video.to_string();
            } else if s == "@audio" {
                *s = audio.to_string();
            }
        }
        Value::Array(a) => {
            for c in a.iter_mut() {
                subst(c, video, audio);
            }
        }
        Value::Object(o) => {
            for (_, c) in o.iter_mut() {
                subst(c, video, audio);
            }
        }
        _ => {}
    }
}

#[test]
fn replay_shared_sequence_and_dump_project() {
    let dir = parity_dir();
    let raw = std::fs::read_to_string(dir.join("sequence.json"))
        .expect("verify/parity/sequence.json must exist");
    let seq: Value = serde_json::from_str(&raw).expect("sequence.json must be valid JSON");

    let mut store = Store::new("Untitled video");

    let mut video = String::new();
    let mut audio = String::new();
    for t in store.project.tracks.values() {
        match t.track_type {
            TrackType::Video => video = t.id.clone(),
            TrackType::Audio => audio = t.id.clone(),
            _ => {}
        }
    }
    assert!(
        !video.is_empty() && !audio.is_empty(),
        "default V1/A1 lanes"
    );

    let actions = seq
        .get("actions")
        .and_then(|a| a.as_array())
        .expect("sequence.json must have an `actions` array")
        .clone();

    for action in actions {
        let mut v = action;
        subst(&mut v, &video, &audio);
        let cmd: EditorCommand =
            serde_json::from_value(v).expect("action must deserialize into EditorCommand");
        store.dispatch(cmd);
    }

    std::fs::write(
        dir.join("native-project.json"),
        serde_json::to_string_pretty(&store.project).expect("serialize project"),
    )
    .expect("write native-project.json");

    println!(
        "native: dispatched {} actions",
        seq["actions"].as_array().unwrap().len()
    );
}
