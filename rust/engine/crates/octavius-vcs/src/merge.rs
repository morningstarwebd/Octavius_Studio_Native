//! Three-way combine (merge) engine for Project Octavius.
//!
//! Uses Lowest Common Ancestor (LCA) base snapshot to merge changes from a source
//! version line into the active version line.
//! Detects entity-level conflicts (clips, tracks, transitions, markers) and produces
//! either a clean merged `Project` or structured `MergeConflict` items for UI resolution.

use octavius_core::model::Project;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "entity", content = "detail")]
pub enum MergeConflictDetail {
    ClipTimingOverlap {
        clip_name: String,
        base_display: (f64, f64),
        our_display: (f64, f64),
        their_display: (f64, f64),
    },
    ClipModifiedAndDeleted {
        clip_name: String,
        deleted_in: String, // "ours" or "theirs"
    },
    ClipConflictingEdits {
        clip_name: String,
        conflicting_fields: Vec<String>,
    },
    TrackConflictingEdits {
        track_name: String,
        conflicting_fields: Vec<String>,
    },
    TrackModifiedAndDeleted {
        track_name: String,
        deleted_in: String,
    },
    TransitionConflict {
        transition_id: String,
        description: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MergeConflict {
    pub conflict_id: String,
    pub entity_type: String, // "clip", "track", "transition", "marker"
    pub entity_id: String,
    pub description: String,
    pub detail: MergeConflictDetail,
    pub base_value: Option<serde_json::Value>,
    pub our_value: Option<serde_json::Value>,
    pub their_value: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ResolutionChoice {
    Ours,
    Theirs,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConflictResolutionMap {
    pub choices: HashMap<String, ResolutionChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MergeResult {
    Clean {
        merged_project: Project,
    },
    Conflicted {
        conflicts: Vec<MergeConflict>,
        partial_project: Project,
    },
}

/// Performs a 3-way merge among `base`, `ours`, and `theirs`.
pub fn three_way_merge(base: &Project, ours: &Project, theirs: &Project) -> MergeResult {
    let mut merged = ours.clone();
    let mut conflicts = Vec::new();

    // 1. Merge Tracks
    let base_tracks = &base.tracks;
    let our_tracks = &ours.tracks;
    let their_tracks = &theirs.tracks;

    let all_track_ids: HashSet<_> = base_tracks
        .keys()
        .chain(our_tracks.keys())
        .chain(their_tracks.keys())
        .collect();

    for &track_id in &all_track_ids {
        let b = base_tracks.get(track_id);
        let o = our_tracks.get(track_id);
        let t = their_tracks.get(track_id);

        match (b, o, t) {
            // Unchanged or identical in both
            (_, Some(o_track), Some(t_track)) if o_track == t_track => {
                merged.tracks.insert(track_id.clone(), o_track.clone());
            }
            // Added only in theirs
            (None, None, Some(t_track)) => {
                merged.tracks.insert(track_id.clone(), t_track.clone());
            }
            // Added only in ours (already in merged)
            (None, Some(_), None) => {}
            // Deleted in theirs, unchanged in ours
            (Some(b_track), Some(o_track), None) if b_track == o_track => {
                merged.tracks.remove(track_id);
            }
            // Deleted in ours, unchanged in theirs
            (Some(b_track), None, Some(t_track)) if b_track == t_track => {
                merged.tracks.remove(track_id);
            }
            // Modified in theirs, unchanged in ours
            (Some(b_track), Some(o_track), Some(t_track)) if b_track == o_track => {
                merged.tracks.insert(track_id.clone(), t_track.clone());
            }
            // Modified in ours, unchanged in theirs
            (Some(b_track), Some(_), Some(t_track)) if b_track == t_track => {
                // Keep ours
            }
            // Modified in one, deleted in other
            (Some(_), Some(o_track), None) => {
                conflicts.push(MergeConflict {
                    conflict_id: format!("track_mod_del_{track_id}"),
                    entity_type: "track".to_string(),
                    entity_id: track_id.clone(),
                    description: format!(
                        "Track '{}' was modified in current version line but deleted in source line",
                        o_track.name
                    ),
                    detail: MergeConflictDetail::TrackModifiedAndDeleted {
                        track_name: o_track.name.clone(),
                        deleted_in: "theirs".to_string(),
                    },
                    base_value: b.and_then(|v| serde_json::to_value(v).ok()),
                    our_value: Some(serde_json::to_value(o_track).unwrap_or_default()),
                    their_value: None,
                });
            }
            (Some(_), None, Some(t_track)) => {
                conflicts.push(MergeConflict {
                    conflict_id: format!("track_mod_del_{track_id}"),
                    entity_type: "track".to_string(),
                    entity_id: track_id.clone(),
                    description: format!(
                        "Track '{}' was deleted in current version line but modified in source line",
                        t_track.name
                    ),
                    detail: MergeConflictDetail::TrackModifiedAndDeleted {
                        track_name: t_track.name.clone(),
                        deleted_in: "ours".to_string(),
                    },
                    base_value: b.and_then(|v| serde_json::to_value(v).ok()),
                    our_value: None,
                    their_value: Some(serde_json::to_value(t_track).unwrap_or_default()),
                });
            }
            // Modified in both differently
            (Some(_), Some(o_track), Some(t_track)) => {
                let mut diff_fields = Vec::new();
                if o_track.name != t_track.name {
                    diff_fields.push("name".to_string());
                }
                if o_track.order != t_track.order {
                    diff_fields.push("order".to_string());
                }
                if o_track.muted != t_track.muted {
                    diff_fields.push("muted".to_string());
                }
                if o_track.locked != t_track.locked {
                    diff_fields.push("locked".to_string());
                }
                if o_track.hidden != t_track.hidden {
                    diff_fields.push("hidden".to_string());
                }

                conflicts.push(MergeConflict {
                    conflict_id: format!("track_conf_{track_id}"),
                    entity_type: "track".to_string(),
                    entity_id: track_id.clone(),
                    description: format!(
                        "Track '{}' modified incompatibly in both version lines ({})",
                        o_track.name,
                        diff_fields.join(", ")
                    ),
                    detail: MergeConflictDetail::TrackConflictingEdits {
                        track_name: o_track.name.clone(),
                        conflicting_fields: diff_fields,
                    },
                    base_value: b.and_then(|v| serde_json::to_value(v).ok()),
                    our_value: Some(serde_json::to_value(o_track).unwrap_or_default()),
                    their_value: Some(serde_json::to_value(t_track).unwrap_or_default()),
                });
            }
            _ => {}
        }
    }

    // 2. Merge Clips
    let base_clips = &base.clips;
    let our_clips = &ours.clips;
    let their_clips = &theirs.clips;

    let all_clip_ids: HashSet<_> = base_clips
        .keys()
        .chain(our_clips.keys())
        .chain(their_clips.keys())
        .collect();

    for &clip_id in &all_clip_ids {
        let b = base_clips.get(clip_id);
        let o = our_clips.get(clip_id);
        let t = their_clips.get(clip_id);

        match (b, o, t) {
            // Unchanged or identical modifications
            (_, Some(o_clip), Some(t_clip)) if o_clip == t_clip => {
                merged.clips.insert(clip_id.clone(), o_clip.clone());
            }
            // Added only in theirs
            (None, None, Some(t_clip)) => {
                merged.clips.insert(clip_id.clone(), t_clip.clone());
            }
            // Added only in ours
            (None, Some(_), None) => {}
            // Deleted in theirs, unchanged in ours
            (Some(b_clip), Some(o_clip), None) if b_clip == o_clip => {
                merged.clips.remove(clip_id);
            }
            // Deleted in ours, unchanged in theirs
            (Some(b_clip), None, Some(t_clip)) if b_clip == t_clip => {
                merged.clips.remove(clip_id);
            }
            // Modified in theirs, unchanged in ours
            (Some(b_clip), Some(o_clip), Some(t_clip)) if b_clip == o_clip => {
                merged.clips.insert(clip_id.clone(), t_clip.clone());
            }
            // Modified in ours, unchanged in theirs
            (Some(b_clip), Some(_), Some(t_clip)) if b_clip == t_clip => {
                // Keep ours
            }
            // Modified in one, deleted in other
            (Some(_), Some(o_clip), None) => {
                conflicts.push(MergeConflict {
                    conflict_id: format!("clip_mod_del_{clip_id}"),
                    entity_type: "clip".to_string(),
                    entity_id: clip_id.clone(),
                    description: format!(
                        "Clip '{}' was modified in current line but removed in source line",
                        o_clip.name
                    ),
                    detail: MergeConflictDetail::ClipModifiedAndDeleted {
                        clip_name: o_clip.name.clone(),
                        deleted_in: "theirs".to_string(),
                    },
                    base_value: b.and_then(|v| serde_json::to_value(v).ok()),
                    our_value: Some(serde_json::to_value(o_clip).unwrap_or_default()),
                    their_value: None,
                });
            }
            (Some(_), None, Some(t_clip)) => {
                conflicts.push(MergeConflict {
                    conflict_id: format!("clip_mod_del_{clip_id}"),
                    entity_type: "clip".to_string(),
                    entity_id: clip_id.clone(),
                    description: format!(
                        "Clip '{}' was removed in current line but modified in source line",
                        t_clip.name
                    ),
                    detail: MergeConflictDetail::ClipModifiedAndDeleted {
                        clip_name: t_clip.name.clone(),
                        deleted_in: "ours".to_string(),
                    },
                    base_value: b.and_then(|v| serde_json::to_value(v).ok()),
                    our_value: None,
                    their_value: Some(serde_json::to_value(t_clip).unwrap_or_default()),
                });
            }
            // Modified in both differently
            (Some(b_clip), Some(o_clip), Some(t_clip)) => {
                // Check if display timing conflict exists
                let o_display_diff = o_clip.display != b_clip.display;
                let t_display_diff = t_clip.display != b_clip.display;

                if o_display_diff && t_display_diff && o_clip.display != t_clip.display {
                    conflicts.push(MergeConflict {
                        conflict_id: format!("clip_timing_{clip_id}"),
                        entity_type: "clip".to_string(),
                        entity_id: clip_id.clone(),
                        description: format!(
                            "Clip '{}' was moved or resized differently in both version lines",
                            o_clip.name
                        ),
                        detail: MergeConflictDetail::ClipTimingOverlap {
                            clip_name: o_clip.name.clone(),
                            base_display: (b_clip.display.from, b_clip.display.to),
                            our_display: (o_clip.display.from, o_clip.display.to),
                            their_display: (t_clip.display.from, t_clip.display.to),
                        },
                        base_value: Some(serde_json::to_value(b_clip).unwrap_or_default()),
                        our_value: Some(serde_json::to_value(o_clip).unwrap_or_default()),
                        their_value: Some(serde_json::to_value(t_clip).unwrap_or_default()),
                    });
                    continue;
                }

                // Check other non-overlapping properties
                let mut combined_clip = o_clip.clone();
                let mut has_conflicts = false;
                let mut conflicting_fields = Vec::new();

                // Name
                if o_clip.name == b_clip.name && t_clip.name != b_clip.name {
                    combined_clip.name = t_clip.name.clone();
                } else if o_clip.name != b_clip.name
                    && t_clip.name != b_clip.name
                    && o_clip.name != t_clip.name
                {
                    has_conflicts = true;
                    conflicting_fields.push("name".to_string());
                }

                // If trim was changed only in theirs
                if o_clip.trim == b_clip.trim && t_clip.trim != b_clip.trim {
                    combined_clip.trim = t_clip.trim;
                } else if o_clip.trim != b_clip.trim
                    && t_clip.trim != b_clip.trim
                    && o_clip.trim != t_clip.trim
                {
                    has_conflicts = true;
                    conflicting_fields.push("trim".to_string());
                }

                // Transform
                if o_clip.transform == b_clip.transform && t_clip.transform != b_clip.transform {
                    combined_clip.transform = t_clip.transform.clone();
                } else if o_clip.transform != b_clip.transform
                    && t_clip.transform != b_clip.transform
                    && o_clip.transform != t_clip.transform
                {
                    has_conflicts = true;
                    conflicting_fields.push("transform".to_string());
                }

                // Effects
                if o_clip.applied_effects == b_clip.applied_effects
                    && t_clip.applied_effects != b_clip.applied_effects
                {
                    combined_clip.applied_effects = t_clip.applied_effects.clone();
                    combined_clip.effect_ids = t_clip.effect_ids.clone();
                } else if o_clip.applied_effects != b_clip.applied_effects
                    && t_clip.applied_effects != b_clip.applied_effects
                    && o_clip.applied_effects != t_clip.applied_effects
                {
                    has_conflicts = true;
                    conflicting_fields.push("appliedEffects".to_string());
                }

                if has_conflicts {
                    conflicts.push(MergeConflict {
                        conflict_id: format!("clip_fields_{clip_id}"),
                        entity_type: "clip".to_string(),
                        entity_id: clip_id.clone(),
                        description: format!(
                            "Clip '{}' has conflicting edits in: {}",
                            o_clip.name,
                            conflicting_fields.join(", ")
                        ),
                        detail: MergeConflictDetail::ClipConflictingEdits {
                            clip_name: o_clip.name.clone(),
                            conflicting_fields,
                        },
                        base_value: Some(serde_json::to_value(b_clip).unwrap_or_default()),
                        our_value: Some(serde_json::to_value(o_clip).unwrap_or_default()),
                        their_value: Some(serde_json::to_value(t_clip).unwrap_or_default()),
                    });
                } else {
                    merged.clips.insert(clip_id.clone(), combined_clip);
                }
            }
            _ => {}
        }
    }

    // 3. Merge Transitions
    let base_transitions = &base.transitions;
    let our_transitions = &ours.transitions;
    let their_transitions = &theirs.transitions;

    let all_trans_ids: HashSet<_> = base_transitions
        .keys()
        .chain(our_transitions.keys())
        .chain(their_transitions.keys())
        .collect();

    for &id in &all_trans_ids {
        let b = base_transitions.get(id);
        let o = our_transitions.get(id);
        let t = their_transitions.get(id);

        match (b, o, t) {
            (None, None, Some(t_trans)) => {
                merged.transitions.insert(id.clone(), t_trans.clone());
            }
            (Some(b_trans), Some(o_trans), None) if b_trans == o_trans => {
                merged.transitions.remove(id);
            }
            (Some(b_trans), None, Some(t_trans)) if b_trans == t_trans => {
                merged.transitions.remove(id);
            }
            (Some(b_trans), Some(o_trans), Some(t_trans))
                if b_trans == o_trans && b_trans != t_trans =>
            {
                merged.transitions.insert(id.clone(), t_trans.clone());
            }
            _ => {}
        }
    }

    // Prune transitions with missing clips
    merged.transitions.retain(|_, trans| {
        let in_ok = trans
            .incoming_clip_id
            .as_ref()
            .map(|id| merged.clips.contains_key(id))
            .unwrap_or(true);
        let out_ok = merged.clips.contains_key(&trans.outgoing_clip_id);
        in_ok && out_ok
    });

    // 4. Merge Captions
    let base_captions = &base.captions;
    let our_captions = &ours.captions;
    let their_captions = &theirs.captions;

    let all_caption_ids: HashSet<_> = base_captions
        .keys()
        .chain(our_captions.keys())
        .chain(their_captions.keys())
        .collect();

    for &cap_id in &all_caption_ids {
        let b = base_captions.get(cap_id);
        let o = our_captions.get(cap_id);
        let t = their_captions.get(cap_id);

        match (b, o, t) {
            (None, None, Some(t_cap)) => {
                merged.captions.insert(cap_id.clone(), t_cap.clone());
            }
            (Some(b_cap), Some(o_cap), None) if b_cap == o_cap => {
                merged.captions.remove(cap_id);
            }
            (Some(b_cap), None, Some(t_cap)) if b_cap == t_cap => {
                merged.captions.remove(cap_id);
            }
            (Some(b_cap), Some(o_cap), Some(t_cap)) if b_cap == o_cap => {
                merged.captions.insert(cap_id.clone(), t_cap.clone());
            }
            (Some(_), Some(o_cap), Some(t_cap)) if o_cap != t_cap => {
                conflicts.push(MergeConflict {
                    conflict_id: format!("caption_{cap_id}"),
                    entity_type: "caption".to_string(),
                    entity_id: cap_id.clone(),
                    description: format!(
                        "Caption '{cap_id}' has conflicting edits in both version lines"
                    ),
                    detail: MergeConflictDetail::TransitionConflict {
                        transition_id: cap_id.clone(),
                        description: "Conflicting caption contents".to_string(),
                    },
                    base_value: b.cloned(),
                    our_value: Some(o_cap.clone()),
                    their_value: Some(t_cap.clone()),
                });
            }
            _ => {}
        }
    }

    // 5. Merge Keyframes by Clip
    let base_kf = &base.keyframes_by_clip;
    let our_kf = &ours.keyframes_by_clip;
    let their_kf = &theirs.keyframes_by_clip;

    let all_kf_clip_ids: HashSet<_> = base_kf
        .keys()
        .chain(our_kf.keys())
        .chain(their_kf.keys())
        .collect();

    for &clip_id in &all_kf_clip_ids {
        if !merged.clips.contains_key(clip_id) {
            merged.keyframes_by_clip.remove(clip_id);
            continue;
        }

        let b_obj = base_kf.get(clip_id).and_then(|v| v.as_object());
        let o_obj = our_kf.get(clip_id).and_then(|v| v.as_object());
        let t_obj = their_kf.get(clip_id).and_then(|v| v.as_object());

        let mut clip_kf_merged = o_obj.cloned().unwrap_or_default();

        let mut all_props: HashSet<String> = HashSet::new();
        if let Some(b) = b_obj {
            all_props.extend(b.keys().cloned());
        }
        if let Some(o) = o_obj {
            all_props.extend(o.keys().cloned());
        }
        if let Some(t) = t_obj {
            all_props.extend(t.keys().cloned());
        }

        for prop in all_props {
            let bp = b_obj.and_then(|m| m.get(&prop));
            let op = o_obj.and_then(|m| m.get(&prop));
            let tp = t_obj.and_then(|m| m.get(&prop));

            match (bp, op, tp) {
                (None, None, Some(tp_val)) => {
                    clip_kf_merged.insert(prop.clone(), tp_val.clone());
                }
                (Some(bp_val), Some(op_val), None) if bp_val == op_val => {
                    clip_kf_merged.remove(&prop);
                }
                (Some(bp_val), None, Some(tp_val)) if bp_val == tp_val => {
                    clip_kf_merged.remove(&prop);
                }
                (Some(bp_val), Some(op_val), Some(tp_val)) if bp_val == op_val => {
                    clip_kf_merged.insert(prop.clone(), tp_val.clone());
                }
                (Some(_), Some(op_val), Some(tp_val)) if op_val != tp_val => {
                    conflicts.push(MergeConflict {
                        conflict_id: format!("kf_{clip_id}_{prop}"),
                        entity_type: "keyframe".to_string(),
                        entity_id: format!("{clip_id}:{prop}"),
                        description: format!(
                            "Keyframe curve for clip '{clip_id}' property '{prop}' has conflicting edits"
                        ),
                        detail: MergeConflictDetail::TransitionConflict {
                            transition_id: format!("{clip_id}:{prop}"),
                            description: "Conflicting keyframe curve".to_string(),
                        },
                        base_value: bp.cloned(),
                        our_value: Some(op_val.clone()),
                        their_value: Some(tp_val.clone()),
                    });
                }
                _ => {}
            }
        }
        if !clip_kf_merged.is_empty() {
            merged.keyframes_by_clip.insert(
                clip_id.clone(),
                serde_json::Value::Object(clip_kf_merged),
            );
        } else {
            merged.keyframes_by_clip.remove(clip_id);
        }
    }

    // 6. Merge Media Assets (Union by ID)
    let our_media_ids: HashSet<_> = ours.media_assets.iter().map(|a| &a.id).collect();
    for ma in &theirs.media_assets {
        if !our_media_ids.contains(&ma.id) {
            merged.media_assets.push(ma.clone());
        }
    }

    // 7. Merge Markers (Union by ID)
    let our_marker_ids: HashSet<_> = ours.timeline_markers.iter().map(|m| &m.id).collect();
    for tm in &theirs.timeline_markers {
        if !our_marker_ids.contains(&tm.id) {
            merged.timeline_markers.push(tm.clone());
        }
    }

    // 8. Merge Effects (3-way merge on effect configs)
    let base_effects = &base.effects;
    let our_effects = &ours.effects;
    let their_effects = &theirs.effects;
    let all_effect_ids: HashSet<_> = base_effects
        .keys()
        .chain(our_effects.keys())
        .chain(their_effects.keys())
        .collect();

    for &eff_id in &all_effect_ids {
        let b = base_effects.get(eff_id);
        let o = our_effects.get(eff_id);
        let t = their_effects.get(eff_id);

        match (b, o, t) {
            (None, None, Some(t_val)) => {
                merged.effects.insert(eff_id.clone(), t_val.clone());
            }
            (Some(b_val), Some(o_val), None) if b_val == o_val => {
                merged.effects.remove(eff_id);
            }
            (Some(b_val), None, Some(t_val)) if b_val == t_val => {
                merged.effects.remove(eff_id);
            }
            (Some(b_val), Some(o_val), Some(t_val)) if b_val == o_val => {
                merged.effects.insert(eff_id.clone(), t_val.clone());
            }
            (Some(_), Some(o_val), Some(t_val)) if o_val != t_val => {
                conflicts.push(MergeConflict {
                    conflict_id: format!("effect_{eff_id}"),
                    entity_type: "effect".to_string(),
                    entity_id: eff_id.clone(),
                    description: format!("Effect '{eff_id}' modified incompatibly in both version lines"),
                    detail: MergeConflictDetail::TransitionConflict {
                        transition_id: eff_id.clone(),
                        description: "Conflicting effect parameter configuration".to_string(),
                    },
                    base_value: b.cloned(),
                    our_value: Some(o_val.clone()),
                    their_value: Some(t_val.clone()),
                });
            }
            _ => {}
        }
    }

    // 9. Merge Project Assets map (3-way merge on assets)
    for (asset_id, t_val) in &theirs.assets {
        let b = base.assets.get(asset_id);
        let o = ours.assets.get(asset_id);
        if b == o && !merged.assets.contains_key(asset_id) {
            merged.assets.insert(asset_id.clone(), t_val.clone());
        }
    }

    // 10. Merge Folders (Union by ID)
    let our_folder_ids: HashSet<_> = ours.folders.iter().map(|f| &f.id).collect();
    for f in &theirs.folders {
        if !our_folder_ids.contains(&f.id) {
            merged.folders.push(f.clone());
        }
    }

    // 11. Merge Uploads (Union by ID)
    let our_upload_ids: HashSet<_> = ours.uploads.iter().map(|u| &u.id).collect();
    for u in &theirs.uploads {
        if !our_upload_ids.contains(&u.id) {
            merged.uploads.push(u.clone());
        }
    }

    if conflicts.is_empty() {
        MergeResult::Clean {
            merged_project: merged,
        }
    } else {
        MergeResult::Conflicted {
            conflicts,
            partial_project: merged,
        }
    }
}

/// Applies user resolutions to a conflicted merge result, producing a finalized `Project`.
///
/// Starts from the partially merged project (which already contains all cleanly merged,
/// non-conflicting additions, modifications, and deletions from both branches), and applies
/// the user's explicit resolutions strictly to the conflicting entities.
pub fn resolve_merge_conflicts(
    base: &Project,
    ours: &Project,
    theirs: &Project,
    resolutions: &ConflictResolutionMap,
) -> Project {
    let partial = match three_way_merge(base, ours, theirs) {
        MergeResult::Clean { merged_project } => merged_project,
        MergeResult::Conflicted { partial_project, .. } => partial_project,
    };
    let mut resolved = partial;

    // 1. Resolve Tracks
    for (track_id, t_track) in &theirs.tracks {
        let conflict_id = format!("track_conf_{track_id}");
        let mod_del_id = format!("track_mod_del_{track_id}");

        if let Some(choice) = resolutions
            .choices
            .get(&conflict_id)
            .or_else(|| resolutions.choices.get(&mod_del_id))
        {
            match choice {
                ResolutionChoice::Theirs => {
                    resolved.tracks.insert(track_id.clone(), t_track.clone());
                }
                ResolutionChoice::Ours => {
                    if let Some(o_track) = ours.tracks.get(track_id) {
                        resolved.tracks.insert(track_id.clone(), o_track.clone());
                    } else {
                        resolved.tracks.remove(track_id);
                    }
                }
            }
        }
    }

    // 2. Resolve Clips
    for (clip_id, t_clip) in &theirs.clips {
        let timing_id = format!("clip_timing_{clip_id}");
        let fields_id = format!("clip_fields_{clip_id}");
        let mod_del_id = format!("clip_mod_del_{clip_id}");

        if let Some(choice) = resolutions
            .choices
            .get(&timing_id)
            .or_else(|| resolutions.choices.get(&fields_id))
            .or_else(|| resolutions.choices.get(&mod_del_id))
        {
            match choice {
                ResolutionChoice::Theirs => {
                    resolved.clips.insert(clip_id.clone(), t_clip.clone());
                }
                ResolutionChoice::Ours => {
                    if let Some(o_clip) = ours.clips.get(clip_id) {
                        resolved.clips.insert(clip_id.clone(), o_clip.clone());
                    } else {
                        resolved.clips.remove(clip_id);
                    }
                }
            }
        }
    }

    // 3. Resolve Captions
    for (cap_id, t_cap) in &theirs.captions {
        let conf_id = format!("caption_{cap_id}");
        if let Some(choice) = resolutions.choices.get(&conf_id) {
            match choice {
                ResolutionChoice::Theirs => {
                    resolved.captions.insert(cap_id.clone(), t_cap.clone());
                }
                ResolutionChoice::Ours => {
                    if let Some(o_cap) = ours.captions.get(cap_id) {
                        resolved.captions.insert(cap_id.clone(), o_cap.clone());
                    } else {
                        resolved.captions.remove(cap_id);
                    }
                }
            }
        }
    }

    // 4. Resolve Keyframes
    for (clip_id, t_kf_val) in &theirs.keyframes_by_clip {
        if let Some(t_obj) = t_kf_val.as_object() {
            for (prop, val) in t_obj {
                let conf_id = format!("kf_{clip_id}_{prop}");
                if let Some(choice) = resolutions.choices.get(&conf_id) {
                    let entry = resolved
                        .keyframes_by_clip
                        .entry(clip_id.clone())
                        .or_insert_with(|| serde_json::json!({}));
                    if let Some(obj) = entry.as_object_mut() {
                        match choice {
                            ResolutionChoice::Theirs => {
                                obj.insert(prop.clone(), val.clone());
                            }
                            ResolutionChoice::Ours => {
                                if let Some(o_val) = ours
                                    .keyframes_by_clip
                                    .get(clip_id)
                                    .and_then(|o| o.as_object())
                                    .and_then(|o| o.get(prop))
                                {
                                    obj.insert(prop.clone(), o_val.clone());
                                } else {
                                    obj.remove(prop);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 5. Resolve Effects
    for (eff_id, t_val) in &theirs.effects {
        let conf_id = format!("effect_{eff_id}");
        if let Some(choice) = resolutions.choices.get(&conf_id) {
            match choice {
                ResolutionChoice::Theirs => {
                    resolved.effects.insert(eff_id.clone(), t_val.clone());
                }
                ResolutionChoice::Ours => {
                    if let Some(o_val) = ours.effects.get(eff_id) {
                        resolved.effects.insert(eff_id.clone(), o_val.clone());
                    } else {
                        resolved.effects.remove(eff_id);
                    }
                }
            }
        }
    }

    resolved
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;
    use octavius_core::model::{Clip, ClipType, TimeRange, Transform};

    #[test]
    fn clean_merge_combines_disjoint_changes() {
        let base = create_test_project("merge_base");
        let mut ours = base.clone();
        let mut theirs = base.clone();

        // Ours: added a new video clip
        let our_clip = Clip {
            id: "our_clip".to_string(),
            clip_type: ClipType::Video,
            track_id: "track_v1".to_string(),
            asset_id: None,
            name: "Our Addition".to_string(),
            display: TimeRange {
                from: 20000.0,
                to: 25000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 5000.0,
            },
            transform: Transform::default(),
            details: serde_json::json!({}),
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        };
        ours.clips.insert("our_clip".to_string(), our_clip);

        // Theirs: added a new audio clip
        let their_clip = Clip {
            id: "their_clip".to_string(),
            clip_type: ClipType::Audio,
            track_id: "track_a1".to_string(),
            asset_id: None,
            name: "Their Addition".to_string(),
            display: TimeRange {
                from: 30000.0,
                to: 35000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 5000.0,
            },
            transform: Transform::default(),
            details: serde_json::json!({}),
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        };
        theirs.clips.insert("their_clip".to_string(), their_clip);

        match three_way_merge(&base, &ours, &theirs) {
            MergeResult::Clean { merged_project } => {
                assert!(merged_project.clips.contains_key("our_clip"));
                assert!(merged_project.clips.contains_key("their_clip"));
            }
            MergeResult::Conflicted { conflicts, .. } => {
                panic!("Expected clean merge but got conflicts: {:?}", conflicts);
            }
        }
    }

    #[test]
    fn conflicting_clip_edits_detected() {
        let base = create_test_project("conflict_test");
        let mut ours = base.clone();
        let mut theirs = base.clone();

        // Both edit clip-video-interview-1 timing incompatibly
        ours.clips.get_mut("clip-video-interview-1").unwrap().display.from = 500.0;
        theirs.clips.get_mut("clip-video-interview-1").unwrap().display.from = 1200.0;

        match three_way_merge(&base, &ours, &theirs) {
            MergeResult::Clean { .. } => panic!("Expected conflict"),
            MergeResult::Conflicted { conflicts, .. } => {
                assert_eq!(conflicts.len(), 1);
                assert_eq!(conflicts[0].entity_type, "clip");
            }
        }
    }

    #[test]
    fn conflict_resolution_preserves_non_conflicting_incoming_changes() {
        let base = create_test_project("resolution_preservation");
        let mut ours = base.clone();
        let mut theirs = base.clone();

        // 1. Both edit clip-video-interview-1 differently (conflict)
        ours.clips.get_mut("clip-video-interview-1").unwrap().name = "Interview (Our Name)".to_string();
        theirs.clips.get_mut("clip-video-interview-1").unwrap().name = "Interview (Their Name)".to_string();

        // 2. Theirs also adds a new effect and a new clip (non-conflicting incoming work)
        theirs.effects.insert("lumetri-color-pass".to_string(), serde_json::json!({
            "tint": 15,
            "saturation": 120
        }));
        let mut incoming_clip = base.clips.get("clip-video-interview-1").unwrap().clone();
        incoming_clip.id = "clip-broll-new".to_string();
        incoming_clip.name = "Incoming B-Roll".to_string();
        theirs.clips.insert("clip-broll-new".to_string(), incoming_clip);

        // Perform merge
        let res = three_way_merge(&base, &ours, &theirs);
        let conflicts = match res {
            MergeResult::Conflicted { conflicts, .. } => conflicts,
            MergeResult::Clean { .. } => panic!("Expected conflict"),
        };
        assert!(!conflicts.is_empty());

        // Resolve conflict choosing 'Ours' for the conflicting clip
        let mut resolutions = ConflictResolutionMap { choices: HashMap::new() };
        for c in &conflicts {
            resolutions.choices.insert(c.conflict_id.clone(), ResolutionChoice::Ours);
        }

        let resolved = resolve_merge_conflicts(&base, &ours, &theirs, &resolutions);

        // Conflicting clip has our resolution
        assert_eq!(resolved.clips.get("clip-video-interview-1").unwrap().name, "Interview (Our Name)");

        // CRITICAL CHECK: Non-conflicting incoming clip and effect from 'theirs' MUST BE PRESERVED!
        assert!(resolved.clips.contains_key("clip-broll-new"), "Incoming B-Roll clip from theirs must survive conflict resolution!");
        assert!(resolved.effects.contains_key("lumetri-color-pass"), "Incoming effect from theirs must survive conflict resolution!");
    }
}
