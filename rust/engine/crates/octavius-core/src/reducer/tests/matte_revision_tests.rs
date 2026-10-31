#![allow(non_snake_case)]

//! Project-side matte revision pointers.
//!
//! Pixels live in immutable content revisions (browser/matte-store); the project
//! only stores which revision each referencing clip resolves. Preview and
//! export resolve through BOTH carriers, so a committed correction must move
//! them together — exactly `planMatteRevisionBump` in the editor UI.

use super::super::*;
use super::helpers::*;
use crate::commands::*;
use serde_json::{json, Value};

fn matte_bag(version: u64) -> Value {
    json!({
        "masks": [
            {"id": "geo", "type": "rectangle", "enabled": true, "x": 0.1},
            {"id": "m-sel", "type": "matte", "combine": "lighten", "opacity": 1,
             "matteSetId": "set-a", "matteVersion": version,
             "matteTimeDomain": "source", "matteWidth": 256,
             "matteHeight": 144, "matteFormat": "r8",
             "matteAlpha": "coverage", "missingMatte": "fail"}
        ],
        "activeMaskId": "m-sel"
    })
}

fn stamp_version(version: u64) -> EditorCommand {
    EditorCommand::SetClipRotoscopeFlags {
        clipId: "a".into(),
        isRotoscopeSubject: Some(json!(true)),
        rotoscopeSourceTrackId: None,
        rotoscopeMatteSetId: None,
        rotoscopeMatteVersion: Some(json!(version)),
        rotoscopeMatteQuality: None,
    }
}

#[test]
fn a_matte_revision_bump_moves_typed_and_canonical_pointers() {
    let mut p = seeded();
    assert!(reduce(
        &mut p,
        EditorCommand::SetClipRotoscopeFlags {
            clipId: "a".into(),
            isRotoscopeSubject: Some(json!(true)),
            rotoscopeSourceTrackId: None,
            rotoscopeMatteSetId: Some(json!("set-a")),
            rotoscopeMatteVersion: Some(json!(2)),
            rotoscopeMatteQuality: None,
        }
    ));
    assert!(reduce(
        &mut p,
        update_details("a", json!({ "masks": matte_bag(2) }))
    ));

    // One finished stroke published revision 3: bump both carriers.
    assert!(reduce(&mut p, stamp_version(3)));
    assert!(reduce(
        &mut p,
        update_details("a", json!({ "masks": matte_bag(3) }))
    ));

    let clip = &p.clips["a"];
    assert_eq!(clip.rotoscope_matte_version, Some(3));
    assert_eq!(clip.rotoscope_matte_set_id.as_deref(), Some("set-a"));
    assert_eq!(clip.details["volume"], 100, "unrelated details survive");
    let entry = &clip.details["masks"]["masks"][1];
    assert_eq!(entry["matteVersion"], 3);
    assert_eq!(entry["matteSetId"], "set-a");
    assert_eq!(entry["matteTimeDomain"], "source");
    assert_eq!(entry["missingMatte"], "fail");
    assert_eq!(clip.details["masks"]["masks"][0]["x"], 0.1);
    assert!(
        clip.details["masks"]["masks"][0].get("matteVersion").is_none(),
        "geometry masks never gain a matte pointer"
    );
    assert_eq!(clip.details["masks"]["activeMaskId"], "m-sel");
}

/// Undo restores the whole project snapshot, so the previous revision pointer
/// comes back without any matte pixels being touched.
#[test]
fn reverting_to_the_previous_snapshot_restores_the_old_pointer() {
    let mut p = seeded();
    assert!(reduce(
        &mut p,
        EditorCommand::SetClipRotoscopeFlags {
            clipId: "a".into(),
            isRotoscopeSubject: Some(json!(true)),
            rotoscopeSourceTrackId: None,
            rotoscopeMatteSetId: Some(json!("set-a")),
            rotoscopeMatteVersion: Some(json!(2)),
            rotoscopeMatteQuality: None,
        }
    ));
    assert!(reduce(
        &mut p,
        update_details("a", json!({ "masks": matte_bag(2) }))
    ));
    let before = p.clone();

    assert!(reduce(&mut p, stamp_version(3)));
    assert!(reduce(
        &mut p,
        update_details("a", json!({ "masks": matte_bag(3) }))
    ));
    assert_eq!(p.clips["a"].rotoscope_matte_version, Some(3));

    p = before.clone();
    assert_eq!(p.clips["a"].rotoscope_matte_version, Some(2));
    assert_eq!(p.clips["a"].details["masks"]["masks"][1]["matteVersion"], 2);
}
