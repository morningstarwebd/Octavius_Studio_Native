//! Three-way project merge engine conforming to §7.4, §9.5, §C4, and §C5.

pub mod conflict;
pub mod cycles;
pub mod captions;
pub mod effects;
pub mod grading;
pub mod entity;
pub(crate) mod json_object;
pub(crate) mod json_path;
pub mod merge_base;
pub mod media;
pub mod masks;
pub mod fonts;
pub mod library;
pub mod markers;
pub mod ordering;
pub mod presence;
pub mod resolution;
pub mod transform;
pub mod transitions;
pub mod track;

use std::collections::HashMap;
use octavius_core::model::{Clip, Project, Sequence, Track};
use serde::{Deserialize, Serialize};

pub use conflict::{ConflictKind, ConflictSide, MergeConflict};
pub use ordering::{OrderDecision, OrderOrigin, OrderedSequenceResult};
pub use presence::{merge_membership, MembershipMergeResult};
pub use resolution::{validate_resolution_completeness, Resolution, ResolutionError};
pub use merge_base::{find_unique_merge_base, MergeBaseResult, MergeBaseError};
pub(crate) mod resolve_scope;
use resolve_scope::{apply_project_scope_resolution, ScopeOutcome};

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
    // `version` is a monotonic file/schema counter (Rust & TS both persist it),
    // never user content: deterministic max() — a project that passed through a
    // newer editor carries the newer version. Documented in Item 16 classification.
    merged.version = ours.version.max(theirs.version);
    merged.name = entity::merge_scalar(
        "project.name", "project", &ours.id,
        Some(&base.name), &ours.name, &theirs.name, &mut conflicts,
    );
    merged.root_sequence_id = entity::merge_scalar(
        "project.root_sequence_id", "project", &ours.id,
        Some(&base.root_sequence_id), &ours.root_sequence_id, &theirs.root_sequence_id, &mut conflicts,
    );
    // RS-5: content-bearing root scalars must be merged, not left as ours.
    merged.master_volume = entity::merge_scalar(
        "project.master_volume", "project", &ours.id,
        Some(&base.master_volume), &ours.master_volume, &theirs.master_volume, &mut conflicts,
    );
    merged.view_timeline = entity::merge_scalar(
        "project.view_timeline", "project", &ours.id,
        Some(&base.view_timeline), &ours.view_timeline, &theirs.view_timeline, &mut conflicts,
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
            // Batch 5 (D4): fps + timebase are ONE atomic rate value, not
            // two independent scalars. Merging them separately could
            // Frankenstein a pair neither side wrote (ours fps-only edit +
            // theirs timebase-only edit merging "cleanly" into an
            // inconsistent rate). The pair merges as a unit: unchanged or
            // one-sided edits take that side's whole pair; divergent pair
            // edits conflict at BOTH historical paths (existing resolution
            // consumers keep working) with the candidate defaulting to
            // ours — publication stays blocked until resolution applies a
            // whole pair from one side (see resolve_scope.rs).
            {
                let b_rate = b_opt.map(|b| (b.fps, b.timebase));
                let o_rate = (o.fps, o.timebase);
                let t_rate = (t.fps, t.timebase);
                let (merged_fps, merged_timebase) = if o_rate == t_rate {
                    o_rate
                } else if b_rate == Some(o_rate) {
                    t_rate
                } else if b_rate == Some(t_rate) {
                    o_rate
                } else {
                    for path in ["sequence.fps", "sequence.timebase"] {
                        seq_conflicts.push(MergeConflict::new(
                            path,
                            "sequence",
                            &o.id,
                            ConflictKind::ScalarDivergence,
                            ConflictSide::Both,
                            1,
                            if b_opt.is_some() {
                                format!("Conflicting edits on property {}", path)
                            } else {
                                format!("Conflicting edits on added entity property {}", path)
                            },
                        ));
                    }
                    o_rate
                };
                s.fps = merged_fps;
                s.timebase = merged_timebase;
            }
            s.canvas = entity::merge_scalar(
                "sequence.canvas", "sequence", &o.id,
                b_opt.map(|b| &b.canvas), &o.canvas, &t.canvas, &mut seq_conflicts,
            );
            s.background = entity::merge_scalar(
                "sequence.background", "sequence", &o.id,
                b_opt.map(|b| &b.background), &o.background, &t.background, &mut seq_conflicts,
            );
            // RS-5: persisting pixel aspect was silently taking ours.
            s.pixel_aspect = entity::merge_scalar(
                "sequence.pixel_aspect", "sequence", &o.id,
                b_opt.map(|b| &b.pixel_aspect), &o.pixel_aspect, &t.pixel_aspect, &mut seq_conflicts,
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
        |_id, b_opt, o, t| track::merge_track_fields(b_opt, o, t),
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

    // 5. Merge Media Assets (presence-based; deterministic id-ordered output)
    merged.media_assets = media::merge_media_assets(
        &base.media_assets, &ours.media_assets, &theirs.media_assets, &mut conflicts,
    );

    // 6. Merge Timeline Markers (presence-based; deterministic (time_ms, id) order)
    merged.timeline_markers = markers::merge_timeline_markers(
        &base.timeline_markers, &ours.timeline_markers, &theirs.timeline_markers, &mut conflicts,
    );

    // 6b. Merge Source Markers (Phase 2; presence-based; (asset_id, position_ms, id) order)
    merged.source_markers = markers::merge_source_markers(
        &base.source_markers, &ours.source_markers, &theirs.source_markers, &mut conflicts,
    );

    // 7. Detect relationship conflicts & reconstruct dual projections (§7.5, Invariant I4)
    conflicts.extend(crate::relationships::detect_relationship_conflicts(base, ours, theirs));
    crate::relationships::reconstruct_dual_projections(&mut merged);

    // 8. Merge persistent work-area marks (ui.markIn, ui.markOut)
    merged.ui.mark_in = entity::merge_scalar("ui.markIn", "ui", "singleton", Some(&base.ui.mark_in), &ours.ui.mark_in, &theirs.ui.mark_in, &mut conflicts);
    merged.ui.mark_out = entity::merge_scalar("ui.markOut", "ui", "singleton", Some(&base.ui.mark_out), &ours.ui.mark_out, &theirs.ui.mark_out, &mut conflicts);

    // 9. Merge opaque & partially supported persistent subsystems (fail-closed)
    merged.transitions = transitions::merge_transitions(&base.transitions, &ours.transitions, &theirs.transitions, &ours.id, &mut conflicts);
    merged.folders = library::merge_folders(&base.folders, &ours.folders, &theirs.folders, &mut conflicts);
    merged.uploads = library::merge_uploads(&base.uploads, &ours.uploads, &theirs.uploads, &mut conflicts);
    merged.fonts = fonts::merge_fonts(&base.fonts, &ours.fonts, &theirs.fonts, &mut conflicts);
    merged.assets = entity::merge_opaque_field("project.assets", "project", &ours.id, &base.assets, &ours.assets, &theirs.assets, &mut conflicts);
    merged.effects = effects::merge_effects_map(&base.effects, &ours.effects, &theirs.effects, &ours.id, &mut conflicts);
    merged.captions = captions::merge_captions(&base.captions, &ours.captions, &theirs.captions, &ours.id, &mut conflicts);
    merged.keyframes = json_object::merge_keyed_map("project.keyframes", &ours.id, &base.keyframes, &ours.keyframes, &theirs.keyframes, &mut conflicts);
    // Composite keyframe identity: (clip_id, canonical_property_path)
    merged.keyframes_by_clip = crate::relationships::merge_composite_keyframe_tracks(
        base, ours, theirs, &merged.clips.keys().cloned().collect(), &mut conflicts,
    );
    merged.markers = entity::merge_opaque_field("project.markers", "project", &ours.id, &base.markers, &ours.markers, &theirs.markers, &mut conflicts);
    merged.background = entity::merge_opaque_field("project.background", "project", &ours.id, &base.background, &ours.background, &theirs.background, &mut conflicts);
    merged.global_grading = grading::merge_global_grading(&base.global_grading, &ours.global_grading, &theirs.global_grading, &ours.id, &mut conflicts);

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
        let side = match choice {
            ResolutionChoice::Ours => &ours,
            ResolutionChoice::Theirs => &theirs,
        };
        match apply_project_scope_resolution(&mut resolved, side, conflict) {
            ScopeOutcome::Applied => continue,
            ScopeOutcome::Unsupported => {
                return Err(ResolutionError::UnsupportedResolutionScope(
                    conflict.id.clone(),
                    conflict.path.clone(),
                ))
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
