//! Three-way project merge engine conforming to §7.4, §9.5, §C4, and §C5.

pub mod conflict;
pub mod cycles;
pub mod entity;
pub mod merge_base;
pub mod ordering;
pub mod presence;
pub mod resolution;

use std::collections::HashMap;
use octavius_core::model::{Clip, MediaAsset, Project, Sequence, TimelineMarker, Track};
use serde::{Deserialize, Serialize};

pub use conflict::{ConflictKind, ConflictSide, MergeConflict};
pub use ordering::{OrderDecision, OrderOrigin, OrderedSequenceResult};
pub use presence::{merge_membership, MembershipMergeResult};
pub use resolution::{validate_resolution_completeness, Resolution, ResolutionError};
pub use merge_base::{find_unique_merge_base, MergeBaseResult, MergeBaseError};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ResolutionChoice {
    Ours,
    Theirs,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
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

#[derive(Clone, Debug)]
pub struct ThreeWayMergeResult {
    pub merged: Project,
    pub conflicts: Vec<MergeConflict>,
    pub order_decisions: Vec<OrderDecision>,
    pub order_origin: OrderOrigin,
}

pub fn three_way_merge(base: &Project, ours: &Project, theirs: &Project) -> MergeResult {
    let outcome = three_way_merge_accumulate(base, ours, theirs);
    if outcome.conflicts.is_empty() {
        MergeResult::Clean {
            merged_project: outcome.merged,
        }
    } else {
        MergeResult::Conflicted {
            conflicts: outcome.conflicts,
            partial_project: outcome.merged,
        }
    }
}

pub fn three_way_merge_accumulate(
    base: &Project,
    ours: &Project,
    theirs: &Project,
) -> ThreeWayMergeResult {
    let mut merged = ours.clone();
    let mut conflicts = Vec::new();
    let mut order_decisions = Vec::new();
    let mut origin = OrderOrigin::UserReorder;

    // 1. Merge scalar root fields
    merged.name = entity::merge_scalar(
        "project.name", "project", &ours.id,
        Some(&base.name), &ours.name, &theirs.name, &mut conflicts,
    );
    merged.root_sequence_id = entity::merge_scalar(
        "project.root_sequence_id", "project", &ours.id,
        Some(&base.root_sequence_id), &ours.root_sequence_id, &theirs.root_sequence_id, &mut conflicts,
    );

    // 2. Merge Sequences
    let seq_merge = presence::merge_membership(
        &base.sequences, &ours.sequences, &theirs.sequences, "sequence",
        |a: &Sequence, b: &Sequence| a == b,
        |_id, b_opt, o, t| {
            let mut seq_conflicts = Vec::new();
            let mut s = o.clone();
            s.name = entity::merge_scalar(
                "sequence.name", "sequence", &o.id,
                b_opt.map(|b| &b.name), &o.name, &t.name, &mut seq_conflicts,
            );
            s.duration = entity::merge_scalar(
                "sequence.duration", "sequence", &o.id,
                b_opt.map(|b| &b.duration), &o.duration, &t.duration, &mut seq_conflicts,
            );
            s.fps = entity::merge_scalar(
                "sequence.fps", "sequence", &o.id,
                b_opt.map(|b| &b.fps), &o.fps, &t.fps, &mut seq_conflicts,
            );
            (s, seq_conflicts)
        },
    );
    merged.sequences = seq_merge.entities;
    conflicts.extend(seq_merge.conflicts);

    for (seq_id, seq) in merged.sequences.iter_mut() {
        let b_tids = base.sequences.get(seq_id).map(|s| s.track_ids.as_slice()).unwrap_or(&[]);
        let o_tids = ours.sequences.get(seq_id).map(|s| s.track_ids.as_slice()).unwrap_or(&[]);
        let t_tids = theirs.sequences.get(seq_id).map(|s| s.track_ids.as_slice()).unwrap_or(&[]);

        let res = ordering::merge_sequence("sequence.track_ids", b_tids, o_tids, t_tids);
        seq.track_ids = res.order;
        conflicts.extend(res.conflicts);
        if res.origin == OrderOrigin::SynthesisedConvention {
            origin = OrderOrigin::SynthesisedConvention;
        }
        order_decisions.extend(res.decisions);
    }

    // 3. Merge Tracks
    let track_merge = presence::merge_membership(
        &base.tracks, &ours.tracks, &theirs.tracks, "track",
        |a: &Track, b: &Track| a == b,
        |_id, b_opt, o, t| entity::merge_track_fields(b_opt, o, t),
    );
    merged.tracks = track_merge.entities;
    conflicts.extend(track_merge.conflicts);

    for (tr_id, tr) in merged.tracks.iter_mut() {
        let b_cids = base.tracks.get(tr_id).map(|t| t.clip_ids.as_slice()).unwrap_or(&[]);
        let o_cids = ours.tracks.get(tr_id).map(|t| t.clip_ids.as_slice()).unwrap_or(&[]);
        let t_cids = theirs.tracks.get(tr_id).map(|t| t.clip_ids.as_slice()).unwrap_or(&[]);

        let res = ordering::merge_sequence("track.clip_ids", b_cids, o_cids, t_cids);
        tr.clip_ids = res.order;
        conflicts.extend(res.conflicts);
        if res.origin == OrderOrigin::SynthesisedConvention {
            origin = OrderOrigin::SynthesisedConvention;
        }
        order_decisions.extend(res.decisions);
    }

    // 4. Merge Clips
    let clip_merge = presence::merge_membership(
        &base.clips, &ours.clips, &theirs.clips, "clip",
        |a: &Clip, b: &Clip| a == b,
        |_id, b_opt, o, t| entity::merge_clip_fields(b_opt, o, t),
    );
    merged.clips = clip_merge.entities;
    conflicts.extend(clip_merge.conflicts);

    // 5. Merge Media Assets (presence-based, fixing Defect D5)
    let b_media: HashMap<String, MediaAsset> = base.media_assets.iter().map(|m| (m.id.clone(), m.clone())).collect();
    let o_media: HashMap<String, MediaAsset> = ours.media_assets.iter().map(|m| (m.id.clone(), m.clone())).collect();
    let t_media: HashMap<String, MediaAsset> = theirs.media_assets.iter().map(|m| (m.id.clone(), m.clone())).collect();
    let media_merge = presence::merge_membership(
        &b_media, &o_media, &t_media, "media_asset",
        |a: &MediaAsset, b: &MediaAsset| a == b,
        |_id, b_opt, o, t| {
            let mut sub_c = Vec::new();
            let mut m = o.clone();
            m.name = entity::merge_scalar("media_asset.name", "media_asset", &o.id, b_opt.map(|b| &b.name), &o.name, &t.name, &mut sub_c);
            (m, sub_c)
        },
    );
    merged.media_assets = media_merge.entities.into_values().collect();
    conflicts.extend(media_merge.conflicts);

    // 6. Merge Timeline Markers (presence-based + sorted time, fixing Defect D5)
    let b_markers: HashMap<String, TimelineMarker> = base.timeline_markers.iter().map(|m| (m.id.clone(), m.clone())).collect();
    let o_markers: HashMap<String, TimelineMarker> = ours.timeline_markers.iter().map(|m| (m.id.clone(), m.clone())).collect();
    let t_markers: HashMap<String, TimelineMarker> = theirs.timeline_markers.iter().map(|m| (m.id.clone(), m.clone())).collect();
    let marker_merge = presence::merge_membership(
        &b_markers, &o_markers, &t_markers, "timeline_marker",
        |a: &TimelineMarker, b: &TimelineMarker| a == b,
        |_id, b_opt, o, t| {
            let mut sub_c = Vec::new();
            let mut m = o.clone();
            m.label = entity::merge_scalar("timeline_marker.label", "timeline_marker", &o.id, b_opt.map(|b| &b.label), &o.label, &t.label, &mut sub_c);
            m.time_ms = entity::merge_scalar("timeline_marker.time_ms", "timeline_marker", &o.id, b_opt.map(|b| &b.time_ms), &o.time_ms, &t.time_ms, &mut sub_c);
            (m, sub_c)
        },
    );
    merged.timeline_markers = marker_merge.entities.into_values().collect();
    merged.timeline_markers.sort_by(|a, b| a.time_ms.partial_cmp(&b.time_ms).unwrap_or(std::cmp::Ordering::Equal));
    conflicts.extend(marker_merge.conflicts);

    // 7. Detect relationship conflicts & reconstruct dual projections (§7.5, Invariant I4)
    conflicts.extend(crate::relationships::detect_relationship_conflicts(base, ours, theirs));
    crate::relationships::reconstruct_dual_projections(&mut merged);

    // 8. Merge persistent work-area marks (ui.markIn, ui.markOut)
    merged.ui.mark_in = entity::merge_scalar("ui.markIn", "ui", "singleton", Some(&base.ui.mark_in), &ours.ui.mark_in, &theirs.ui.mark_in, &mut conflicts);
    merged.ui.mark_out = entity::merge_scalar("ui.markOut", "ui", "singleton", Some(&base.ui.mark_out), &ours.ui.mark_out, &theirs.ui.mark_out, &mut conflicts);

    // 9. Merge opaque & partially supported persistent subsystems (fail-closed)
    merged.transitions = entity::merge_opaque_field("project.transitions", "project", &ours.id, &base.transitions, &ours.transitions, &theirs.transitions, &mut conflicts);
    merged.folders = entity::merge_opaque_field("project.folders", "project", &ours.id, &base.folders, &ours.folders, &theirs.folders, &mut conflicts);
    merged.fonts = entity::merge_opaque_field("project.fonts", "project", &ours.id, &base.fonts, &ours.fonts, &theirs.fonts, &mut conflicts);
    merged.uploads = entity::merge_opaque_field("project.uploads", "project", &ours.id, &base.uploads, &ours.uploads, &theirs.uploads, &mut conflicts);
    merged.assets = entity::merge_opaque_field("project.assets", "project", &ours.id, &base.assets, &ours.assets, &theirs.assets, &mut conflicts);
    merged.effects = entity::merge_opaque_field("project.effects", "project", &ours.id, &base.effects, &ours.effects, &theirs.effects, &mut conflicts);
    merged.captions = entity::merge_opaque_field("project.captions", "project", &ours.id, &base.captions, &ours.captions, &theirs.captions, &mut conflicts);
    merged.keyframes = entity::merge_opaque_field("project.keyframes", "project", &ours.id, &base.keyframes, &ours.keyframes, &theirs.keyframes, &mut conflicts);
    // Composite keyframe identity: (clip_id, canonical_property_path)
    merged.keyframes_by_clip = crate::relationships::merge_composite_keyframe_tracks(
        base, ours, theirs, &merged.clips.keys().cloned().collect(), &mut conflicts,
    );
    merged.markers = entity::merge_opaque_field("project.markers", "project", &ours.id, &base.markers, &ours.markers, &theirs.markers, &mut conflicts);
    merged.background = entity::merge_opaque_field("project.background", "project", &ours.id, &base.background, &ours.background, &theirs.background, &mut conflicts);
    merged.global_grading = entity::merge_opaque_field("project.global_grading", "project", &ours.id, &base.global_grading, &ours.global_grading, &theirs.global_grading, &mut conflicts);

    // 10. Validate relationship closure on clean merge (§7.6, Invariant I4)
    if conflicts.is_empty() {
        if let Err(e) = crate::relationships::validate_project_relationships(&merged) {
            conflicts.push(MergeConflict::new(
                "project.relationships",
                "project",
                &merged.id,
                ConflictKind::DanglingReference,
                ConflictSide::Both,
                1,
                format!("Relationship closure violation: {}", e),
            ));
        }
    }

    conflicts.sort_by(conflict::conflict_order_key);

    ThreeWayMergeResult {
        merged,
        conflicts,
        order_decisions,
        order_origin: origin,
    }
}

pub fn resolve_merge_conflicts(
    base: &Project,
    ours: &Project,
    theirs: &Project,
    resolutions: &ConflictResolutionMap,
) -> Result<Project, ResolutionError> {
    let outcome = three_way_merge_accumulate(base, ours, theirs);
    if outcome.conflicts.is_empty() {
        return Ok(outcome.merged);
    }

    let mut typed_res = HashMap::new();
    for (k, v) in &resolutions.choices {
        let r = match v {
            ResolutionChoice::Ours => Resolution::KeepOurs,
            ResolutionChoice::Theirs => Resolution::KeepTheirs,
        };
        typed_res.insert(k.clone(), r);
    }

    validate_resolution_completeness(&outcome.conflicts, &typed_res)?;

    let mut resolved = outcome.merged;
    for conflict in &outcome.conflicts {
        let choice = &resolutions.choices[&conflict.id];
        match choice {
            ResolutionChoice::Theirs => {
                match conflict.entity_type.as_str() {
                    "track" => {
                        if let Some(t) = theirs.tracks.get(&conflict.entity_id) {
                            resolved.tracks.insert(conflict.entity_id.clone(), t.clone());
                        } else {
                            resolved.tracks.remove(&conflict.entity_id);
                        }
                    }
                    "clip" => {
                        if let Some(c) = theirs.clips.get(&conflict.entity_id) {
                            resolved.clips.insert(conflict.entity_id.clone(), c.clone());
                        } else {
                            resolved.clips.remove(&conflict.entity_id);
                        }
                    }
                    _ => {}
                }
            }
            ResolutionChoice::Ours => {
                match conflict.entity_type.as_str() {
                    "track" => {
                        if let Some(t) = ours.tracks.get(&conflict.entity_id) {
                            resolved.tracks.insert(conflict.entity_id.clone(), t.clone());
                        } else {
                            resolved.tracks.remove(&conflict.entity_id);
                        }
                    }
                    "clip" => {
                        if let Some(c) = ours.clips.get(&conflict.entity_id) {
                            resolved.clips.insert(conflict.entity_id.clone(), c.clone());
                        } else {
                            resolved.clips.remove(&conflict.entity_id);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    crate::relationships::reconstruct_dual_projections(&mut resolved);
    if let Err(e) = crate::relationships::validate_project_relationships(&resolved) {
        return Err(ResolutionError::IllegalResolution(
            format!("Relationship closure violation: {}", e),
            ConflictKind::DanglingReference,
        ));
    }
    Ok(resolved)
}
