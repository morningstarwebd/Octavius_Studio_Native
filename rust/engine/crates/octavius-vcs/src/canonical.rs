//! Canonical serialization, transient UI state stripping, and content hashing.
//!
//! Produces deterministic SHA-256 hashes by recursively sorting all JSON object keys
//! alphabetically and stripping non-editing transient UI states (playhead position,
//! scroll, zoom, export modals) while preserving editing configurations (guides,
//! workspace mode, crop definitions).

use octavius_core::model::Project;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Strips purely transient UI playback and navigation state from a Project Value
/// so that moving the playhead or zooming the timeline does not create a false dirty
/// state or duplicate snapshot.
pub fn strip_transient_ui_state(project_val: &mut Value) {
    if let Some(ui) = project_val.get_mut("ui").and_then(|u| u.as_object_mut()) {
        ui.insert("playheadTime".into(), Value::from(0.0));
        ui.insert("isPlaying".into(), Value::from(false));
        ui.insert("playbackRate".into(), Value::from(1.0));
        ui.insert("zoom".into(), Value::from(1.0));
        ui.insert("scrollX".into(), Value::from(0.0));
        ui.insert("scrollY".into(), Value::from(0.0));
        ui.insert("selection".into(), Value::Array(Vec::new()));
        ui.insert("activeTrackId".into(), Value::Null);
        ui.insert("displayProgressModal".into(), Value::from(false));
        ui.insert("exporting".into(), Value::from(false));
        ui.insert("exportProgress".into(), Value::from(0.0));
        ui.insert("exportStage".into(), Value::from(""));
        ui.insert("exportDetail".into(), Value::from(""));
        ui.insert("exportElapsedMs".into(), Value::from(0));
        ui.insert("exportEstimatedMs".into(), Value::from(0));
        ui.insert("exportTotalFrames".into(), Value::from(0));
        ui.insert("exportCurrentFrame".into(), Value::from(0));
        ui.insert("exportOutput".into(), Value::Null);
        ui.insert("drawerOpen".into(), Value::from(false));
        ui.insert("controItemDrawerOpen".into(), Value::from(false));
        ui.insert("showMenuItem".into(), Value::from(false));
        ui.insert("showControlItem".into(), Value::from(false));
        ui.insert("showToolboxItem".into(), Value::from(false));
        ui.insert("floatingControl".into(), Value::Null);
    }
}

/// Recursively sorts all keys of JSON objects in alphabetical order.
pub fn sort_json_value(val: Value) -> Value {
    match val {
        Value::Object(map) => {
            let mut sorted = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, sort_json_value(v));
            }
            let mut out = Map::with_capacity(sorted.len());
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(arr) => {
            Value::Array(arr.into_iter().map(sort_json_value).collect())
        }
        primitive => primitive,
    }
}

/// Canonicalizes a Project into deterministic compact JSON bytes and computes its
/// content-addressed SHA-256 hash.
pub fn canonicalize_project(project: &Project) -> Result<(Vec<u8>, String), serde_json::Error> {
    let mut val = serde_json::to_value(project)?;
    strip_transient_ui_state(&mut val);
    let sorted = sort_json_value(val);
    let canonical_bytes = serde_json::to_vec(&sorted)?;

    let mut hasher = Sha256::new();
    hasher.update(&canonical_bytes);
    let hash_hex = hex::encode(hasher.finalize());

    Ok((canonical_bytes, hash_hex))
}

/// Hashes any arbitrary byte payload with SHA-256.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;

    #[test]
    fn canonicalization_is_deterministic() {
        let p1 = create_test_project("Determinism Test");
        let p2 = p1.clone();

        let (b1, h1) = canonicalize_project(&p1).unwrap();
        let (b2, h2) = canonicalize_project(&p2).unwrap();

        assert_eq!(h1, h2);
        assert_eq!(b1, b2);
    }

    #[test]
    fn transient_ui_movement_does_not_change_hash() {
        let p1 = create_test_project("UI Test");
        let mut p2 = p1.clone();

        // Alter transient UI properties
        p2.ui.playhead_time = 4250.0;
        p2.ui.zoom = 2.5;
        p2.ui.scroll_x = 120.0;
        p2.ui.is_playing = true;
        p2.ui.selection = vec!["clip-video-interview-1".to_string()];

        let (_, h1) = canonicalize_project(&p1).unwrap();
        let (_, h2) = canonicalize_project(&p2).unwrap();

        assert_eq!(h1, h2, "Playhead/zoom/scroll should not alter canonical snapshot hash");
    }

    #[test]
    fn editing_decision_changes_hash() {
        let p1 = create_test_project("Edit Test");
        let mut p2 = p1.clone();

        // Move a clip
        if let Some(clip) = p2.clips.get_mut("clip-video-interview-1") {
            clip.display.from = 500.0;
        }

        let (_, h1) = canonicalize_project(&p1).unwrap();
        let (_, h2) = canonicalize_project(&p2).unwrap();

        assert_ne!(h1, h2, "Moving a clip must alter canonical snapshot hash");
    }

    #[test]
    fn editing_work_area_marks_changes_hash() {
        let p1 = create_test_project("Marks Test");
        let mut p2 = p1.clone();

        p2.ui.mark_in = Some(1500.0);
        p2.ui.mark_out = Some(8000.0);

        let (_, h1) = canonicalize_project(&p1).unwrap();
        let (_, h2) = canonicalize_project(&p2).unwrap();

        assert_ne!(h1, h2, "Editing persistent work-area marks must alter canonical snapshot hash");
    }
}
