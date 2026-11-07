//! Dual-projection reconstruction and concurrent relationship conflict detection conforming to §7.5.

use octavius_core::model::Project;
use std::collections::HashMap;
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};

/// Reconstructs derived projections from authoritative relationship state.
/// Precondition: Project relationships have been resolved and are non-conflicting.
pub fn reconstruct_dual_projections(project: &mut Project) {
    // 1. Reconstruct Clip.track_id from authoritative Track.clip_ids
    for (track_id, track) in &project.tracks {
        for clip_id in &track.clip_ids {
            if let Some(clip) = project.clips.get_mut(clip_id) {
                clip.track_id = track_id.clone();
            }
        }
    }

    // 2. Normalize clip.effect_ids to applied_effects stack order (§7.5 item 3)
    for clip in project.clips.values_mut() {
        if !clip.applied_effects.is_empty() {
            clip.effect_ids = clip.applied_effects.iter().map(|e| e.id.clone()).collect();
        }
    }
}

/// Detects contradictory relationship changes (e.g. concurrent clip moves to different tracks).
pub fn detect_relationship_conflicts(
    base: &Project,
    ours: &Project,
    theirs: &Project,
) -> Vec<MergeConflict> {
    let mut conflicts = Vec::new();

    // Map clip_id -> owning track_id based on authoritative track.clip_ids
    let get_clip_locations = |p: &Project| -> HashMap<String, String> {
        let mut locs = HashMap::new();
        for (track_id, track) in &p.tracks {
            for clip_id in &track.clip_ids {
                locs.insert(clip_id.clone(), track_id.clone());
            }
        }
        locs
    };

    let base_locs = get_clip_locations(base);
    let ours_locs = get_clip_locations(ours);
    let theirs_locs = get_clip_locations(theirs);

    // Check all clips present in both ours and theirs
    for (clip_id, o_track) in &ours_locs {
        if let Some(t_track) = theirs_locs.get(clip_id) {
            if o_track != t_track {
                let b_track = base_locs.get(clip_id);
                // If both sides moved the clip away from its base track to different tracks
                let ours_moved = b_track.map(|b| b != o_track).unwrap_or(true);
                let theirs_moved = b_track.map(|b| b != t_track).unwrap_or(true);

                if ours_moved && theirs_moved {
                    conflicts.push(MergeConflict::new(
                        "clip.track_id",
                        "clip",
                        clip_id,
                        ConflictKind::DanglingReference,
                        ConflictSide::Both,
                        1,
                        format!(
                            "Concurrent conflicting move of clip '{}': ours moved to track '{}', theirs moved to track '{}'",
                            clip_id, o_track, t_track
                        ),
                    ));
                }
            }
        }
    }

    // Check track deletion vs clip modification:
    // If a track was deleted on one side, but a clip belonging to it was modified on the other side
    for (clip_id, clip) in &ours.clips {
        if let Some(b_track_id) = base_locs.get(clip_id) {
            // Track existed in base. Was track deleted on theirs while clip was modified on ours?
            if !theirs.tracks.contains_key(b_track_id) && base.tracks.contains_key(b_track_id) {
                if let Some(base_clip) = base.clips.get(clip_id) {
                    if base_clip != clip {
                        conflicts.push(MergeConflict::new(
                            "track.clip_ids",
                            "track",
                            b_track_id,
                            ConflictKind::ModifiedDeleted,
                            ConflictSide::Both,
                            1,
                            format!(
                                "Track '{}' deleted on theirs while clip '{}' on that track was modified on ours",
                                b_track_id, clip_id
                            ),
                        ));
                    }
                }
            }
        }
    }

    for (clip_id, clip) in &theirs.clips {
        if let Some(b_track_id) = base_locs.get(clip_id) {
            // Track existed in base. Was track deleted on ours while clip was modified on theirs?
            if !ours.tracks.contains_key(b_track_id) && base.tracks.contains_key(b_track_id) {
                if let Some(base_clip) = base.clips.get(clip_id) {
                    if base_clip != clip {
                        conflicts.push(MergeConflict::new(
                            "track.clip_ids",
                            "track",
                            b_track_id,
                            ConflictKind::ModifiedDeleted,
                            ConflictSide::Both,
                            1,
                            format!(
                                "Track '{}' deleted on ours while clip '{}' on that track was modified on theirs",
                                b_track_id, clip_id
                            ),
                        ));
                    }
                }
            }
        }
    }

    conflicts
}
