//! Composite KeyframeTrack merge conforming to §7.5, §C4, and Invariant I4.
//!
//! Composite identity: `(clip_id, canonical_property_path)`.
//! Keyframes for distinct clips or distinct property paths merge independently without collisions.

use octavius_core::model::Project;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};

/// Performs fine-grained three-way merge for `Project.keyframes_by_clip` using
/// composite keyframe track identity `(clip_id, canonical_property_path)`.
pub fn merge_composite_keyframe_tracks(
    base: &Project,
    ours: &Project,
    theirs: &Project,
    surviving_clip_ids: &HashSet<String>,
    conflicts: &mut Vec<MergeConflict>,
) -> HashMap<String, Value> {
    let mut merged_map: HashMap<String, Value> = HashMap::new();

    // Collect all clip IDs referenced across base, ours, and theirs
    let mut all_clips = HashSet::new();
    all_clips.extend(base.keyframes_by_clip.keys().cloned());
    all_clips.extend(ours.keyframes_by_clip.keys().cloned());
    all_clips.extend(theirs.keyframes_by_clip.keys().cloned());

    for clip_id in all_clips {
        // Only retain keyframes for surviving clips (explicit deletion decision per §7.5)
        if !surviving_clip_ids.contains(&clip_id) {
            continue;
        }

        let b_tracks = extract_clip_tracks(&base.keyframes_by_clip, &clip_id);
        let o_tracks = extract_clip_tracks(&ours.keyframes_by_clip, &clip_id);
        let t_tracks = extract_clip_tracks(&theirs.keyframes_by_clip, &clip_id);

        let mut all_paths = HashSet::new();
        all_paths.extend(b_tracks.keys().cloned());
        all_paths.extend(o_tracks.keys().cloned());
        all_paths.extend(t_tracks.keys().cloned());

        let mut merged_clip_tracks = serde_json::Map::new();

        for prop_path in all_paths {
            let b_val = b_tracks.get(&prop_path);
            let o_val = o_tracks.get(&prop_path);
            let t_val = t_tracks.get(&prop_path);

            let composite_path = format!("keyframes.{}.{}", clip_id, prop_path);

            match (b_val, o_val, t_val) {
                // Both added or both unchanged identically
                (Some(_b), Some(o), Some(t)) if o == t => {
                    merged_clip_tracks.insert(prop_path, (*o).clone());
                }
                // Modified on ours, unchanged on theirs
                (Some(b), Some(o), Some(t)) if b == t && b != o => {
                    merged_clip_tracks.insert(prop_path, (*o).clone());
                }
                // Modified on theirs, unchanged on ours
                (Some(b), Some(o), Some(t)) if b == o && b != t => {
                    merged_clip_tracks.insert(prop_path, (*t).clone());
                }
                // Divergent modifications on both sides
                (Some(_b), Some(o), Some(_t)) => {
                    conflicts.push(MergeConflict::new(
                        &composite_path,
                        "keyframe_track",
                        &clip_id,
                        ConflictKind::ScalarDivergence,
                        ConflictSide::Both,
                        1,
                        format!("Divergent keyframe edits on property '{}' for clip '{}'", prop_path, clip_id),
                    ));
                    merged_clip_tracks.insert(prop_path, (*o).clone());
                }
                // Added on ours only
                (None, Some(o), None) => {
                    merged_clip_tracks.insert(prop_path, (*o).clone());
                }
                // Added on theirs only
                (None, None, Some(t)) => {
                    merged_clip_tracks.insert(prop_path, (*t).clone());
                }
                // Added on both identically
                (None, Some(o), Some(t)) if o == t => {
                    merged_clip_tracks.insert(prop_path, (*o).clone());
                }
                // Added on both differently
                (None, Some(o), Some(_t)) => {
                    conflicts.push(MergeConflict::new(
                        &composite_path,
                        "keyframe_track",
                        &clip_id,
                        ConflictKind::ScalarDivergence,
                        ConflictSide::Both,
                        1,
                        format!("Conflicting keyframe track additions on property '{}' for clip '{}'", prop_path, clip_id),
                    ));
                    merged_clip_tracks.insert(prop_path, (*o).clone());
                }
                // Deleted on ours, untouched on theirs
                (Some(b), None, Some(t)) if b == t => {
                    // Cleanly deleted
                }
                // Deleted on theirs, untouched on ours
                (Some(b), Some(o), None) if b == o => {
                    // Cleanly deleted
                }
                // Modified on one side, deleted on the other (ModifiedDeleted conflict)
                (Some(_), Some(o), None) => {
                    conflicts.push(MergeConflict::new(
                        &composite_path,
                        "keyframe_track",
                        &clip_id,
                        ConflictKind::ModifiedDeleted,
                        ConflictSide::Both,
                        1,
                        format!("Keyframe track '{}' modified on ours but deleted on theirs", composite_path),
                    ));
                    merged_clip_tracks.insert(prop_path, (*o).clone());
                }
                (Some(_), None, Some(t)) => {
                    conflicts.push(MergeConflict::new(
                        &composite_path,
                        "keyframe_track",
                        &clip_id,
                        ConflictKind::ModifiedDeleted,
                        ConflictSide::Both,
                        1,
                        format!("Keyframe track '{}' modified on theirs but deleted on ours", composite_path),
                    ));
                    merged_clip_tracks.insert(prop_path, (*t).clone());
                }
                // Both deleted
                (Some(_), None, None) => {}
                (None, None, None) => {}
            }
        }

        if !merged_clip_tracks.is_empty() {
            // Sort keys canonically for determinism
            let sorted_tracks: BTreeMap<String, Value> = merged_clip_tracks.into_iter().collect();
            merged_map.insert(clip_id, serde_json::to_value(sorted_tracks).unwrap());
        }
    }

    merged_map
}

fn extract_clip_tracks<'a>(
    keyframes_by_clip: &'a HashMap<String, Value>,
    clip_id: &str,
) -> HashMap<String, &'a Value> {
    let mut tracks = HashMap::new();
    if let Some(val) = keyframes_by_clip.get(clip_id) {
        if let Some(obj) = val.as_object() {
            for (k, v) in obj {
                tracks.insert(k.clone(), v);
            }
        }
    }
    tracks
}
