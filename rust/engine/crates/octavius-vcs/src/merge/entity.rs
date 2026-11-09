//! Entity property merge conforming to §C5, §5.5, §C3, and §I14.

use octavius_core::model::{Clip, TimeRange, Track};
use super::conflict::{ConflictKind, ConflictSide, MergeConflict};
use super::json_object::merge_details_json;

pub fn merge_scalar<T: PartialEq + Clone>(
    path: &str,
    entity_type: &str,
    entity_id: &str,
    base: Option<&T>,
    ours: &T,
    theirs: &T,
    conflicts: &mut Vec<MergeConflict>,
) -> T {
    if ours == theirs {
        return ours.clone();
    }
    match base {
        Some(b) => {
            let b_o = b == ours;
            let b_t = b == theirs;
            if !b_o && b_t {
                ours.clone()
            } else if b_o && !b_t {
                theirs.clone()
            } else {
                conflicts.push(MergeConflict::new(
                    path,
                    entity_type,
                    entity_id,
                    ConflictKind::ScalarDivergence,
                    ConflictSide::Both,
                    1,
                    format!("Conflicting edits on property {}", path),
                ));
                ours.clone()
            }
        }
        None => {
            conflicts.push(MergeConflict::new(
                path,
                entity_type,
                entity_id,
                ConflictKind::ScalarDivergence,
                ConflictSide::Both,
                1,
                format!("Conflicting edits on added entity property {}", path),
            ));
            ours.clone()
        }
    }
}

pub fn merge_time_range(
    path: &str,
    entity_type: &str,
    entity_id: &str,
    base: Option<&TimeRange>,
    ours: &TimeRange,
    theirs: &TimeRange,
    conflicts: &mut Vec<MergeConflict>,
) -> TimeRange {
    let from = merge_scalar(
        &format!("{}.from", path),
        entity_type,
        entity_id,
        base.map(|b| &b.from),
        &ours.from,
        &theirs.from,
        conflicts,
    );
    let to = merge_scalar(
        &format!("{}.to", path),
        entity_type,
        entity_id,
        base.map(|b| &b.to),
        &ours.to,
        &theirs.to,
        conflicts,
    );
    TimeRange { from, to }
}

pub fn merge_track_fields(
    base: Option<&Track>,
    ours: &Track,
    theirs: &Track,
) -> (Track, Vec<MergeConflict>) {
    let mut conflicts = Vec::new();
    let mut merged = ours.clone();

    merged.name = merge_scalar(
        "track.name",
        "track",
        &ours.id,
        base.map(|b| &b.name),
        &ours.name,
        &theirs.name,
        &mut conflicts,
    );
    merged.order = merge_scalar(
        "track.order",
        "track",
        &ours.id,
        base.map(|b| &b.order),
        &ours.order,
        &theirs.order,
        &mut conflicts,
    );
    merged.locked = merge_scalar(
        "track.locked",
        "track",
        &ours.id,
        base.map(|b| &b.locked),
        &ours.locked,
        &theirs.locked,
        &mut conflicts,
    );
    merged.muted = merge_scalar(
        "track.muted",
        "track",
        &ours.id,
        base.map(|b| &b.muted),
        &ours.muted,
        &theirs.muted,
        &mut conflicts,
    );
    merged.hidden = merge_scalar(
        "track.hidden",
        "track",
        &ours.id,
        base.map(|b| &b.hidden),
        &ours.hidden,
        &theirs.hidden,
        &mut conflicts,
    );
    merged.paired_track_id = merge_scalar(
        "track.paired_track_id",
        "track",
        &ours.id,
        base.map(|b| &b.paired_track_id),
        &ours.paired_track_id,
        &theirs.paired_track_id,
        &mut conflicts,
    );
    merged.track_type = merge_scalar(
        "track.track_type",
        "track",
        &ours.id,
        base.map(|b| &b.track_type),
        &ours.track_type,
        &theirs.track_type,
        &mut conflicts,
    );
    merged.group = merge_scalar(
        "track.group",
        "track",
        &ours.id,
        base.map(|b| &b.group),
        &ours.group,
        &theirs.group,
        &mut conflicts,
    );

    (merged, conflicts)
}

pub fn merge_clip_fields(
    base: Option<&Clip>,
    ours: &Clip,
    theirs: &Clip,
) -> (Clip, Vec<MergeConflict>) {
    let mut conflicts = Vec::new();
    let mut merged = ours.clone();

    // Clip type is fundamental identity of the record (text/caption/video ...);
    // divergent types must not merge silently.
    merged.clip_type = merge_scalar(
        "clip.clip_type",
        "clip",
        &ours.id,
        base.map(|b| &b.clip_type),
        &ours.clip_type,
        &theirs.clip_type,
        &mut conflicts,
    );
    merged.name = merge_scalar(
        "clip.name",
        "clip",
        &ours.id,
        base.map(|b| &b.name),
        &ours.name,
        &theirs.name,
        &mut conflicts,
    );
    // Track ownership is derived from authoritative Track.clip_ids (§7.5, Correction 1)
    merged.track_id = ours.track_id.clone();
    merged.asset_id = merge_scalar(
        "clip.asset_id",
        "clip",
        &ours.id,
        base.map(|b| &b.asset_id),
        &ours.asset_id,
        &theirs.asset_id,
        &mut conflicts,
    );
    merged.display = merge_time_range(
        "clip.display",
        "clip",
        &ours.id,
        base.map(|b| &b.display),
        &ours.display,
        &theirs.display,
        &mut conflicts,
    );
    merged.trim = merge_time_range(
        "clip.trim",
        "clip",
        &ours.id,
        base.map(|b| &b.trim),
        &ours.trim,
        &theirs.trim,
        &mut conflicts,
    );

    merged.applied_effects = super::effects::merge_effect_stack(
        &ours.id,
        base.map(|b| b.applied_effects.as_slice()),
        &ours.applied_effects,
        &theirs.applied_effects,
        &mut conflicts,
    );
    // effect_ids is a derived projection of applied_effects (like Clip.track_id
    // for Track.clip_ids); it is reconstructed, never merged independently.
    merged.effect_ids = merged.applied_effects.iter().map(|e| e.id.clone()).collect();

    merged.transform = super::transform::merge_transform(
        &ours.id,
        base.map(|b| &b.transform),
        &ours.transform,
        &theirs.transform,
        &mut conflicts,
    );
    let (label, link_group_id) = super::transform::merge_clip_scalar_overlay(
        &ours.id,
        base,
        ours,
        theirs,
        &mut conflicts,
    );
    merged.label = label;
    merged.link_group_id = link_group_id;
    merged.is_rotoscope_subject = merge_scalar(
        "clip.is_rotoscope_subject",
        "clip",
        &ours.id,
        base.map(|b| &b.is_rotoscope_subject),
        &ours.is_rotoscope_subject,
        &theirs.is_rotoscope_subject,
        &mut conflicts,
    );
    merged.rotoscope_source_track_id = merge_scalar(
        "clip.rotoscope_source_track_id",
        "clip",
        &ours.id,
        base.map(|b| &b.rotoscope_source_track_id),
        &ours.rotoscope_source_track_id,
        &theirs.rotoscope_source_track_id,
        &mut conflicts,
    );
    merged.rotoscope_matte_set_id = merge_scalar(
        "clip.rotoscope_matte_set_id",
        "clip",
        &ours.id,
        base.map(|b| &b.rotoscope_matte_set_id),
        &ours.rotoscope_matte_set_id,
        &theirs.rotoscope_matte_set_id,
        &mut conflicts,
    );
    merged.rotoscope_matte_version = merge_scalar(
        "clip.rotoscope_matte_version",
        "clip",
        &ours.id,
        base.map(|b| &b.rotoscope_matte_version),
        &ours.rotoscope_matte_version,
        &theirs.rotoscope_matte_version,
        &mut conflicts,
    );
    merged.rotoscope_matte_quality = merge_scalar(
        "clip.rotoscope_matte_quality",
        "clip",
        &ours.id,
        base.map(|b| &b.rotoscope_matte_quality),
        &ours.rotoscope_matte_quality,
        &theirs.rotoscope_matte_quality,
        &mut conflicts,
    );
    // Item 16 (Legacy/reserved collections): the remaining persistent clip
    // fields are merged fail-closed — divergence is a typed conflict, never
    // silent ours. (Keyframe refs, edit metadata, merge-node data, source
    // media stats, insertion bounds.)
    merged.keyframe_ids = merge_scalar(
        "clip.keyframe_ids",
        "clip",
        &ours.id,
        base.map(|b| &b.keyframe_ids),
        &ours.keyframe_ids,
        &theirs.keyframe_ids,
        &mut conflicts,
    );
    merged.metadata = merge_scalar(
        "clip.metadata",
        "clip",
        &ours.id,
        base.map(|b| &b.metadata),
        &ours.metadata,
        &theirs.metadata,
        &mut conflicts,
    );
    merged.is_merged = merge_scalar(
        "clip.is_merged",
        "clip",
        &ours.id,
        base.map(|b| &b.is_merged),
        &ours.is_merged,
        &theirs.is_merged,
        &mut conflicts,
    );
    merged.merged_clip_data = merge_scalar(
        "clip.merged_clip_data",
        "clip",
        &ours.id,
        base.map(|b| &b.merged_clip_data),
        &ours.merged_clip_data,
        &theirs.merged_clip_data,
        &mut conflicts,
    );
    merged.source_fps = merge_scalar(
        "clip.source_fps",
        "clip",
        &ours.id,
        base.map(|b| &b.source_fps),
        &ours.source_fps,
        &theirs.source_fps,
        &mut conflicts,
    );
    merged.source_duration = merge_scalar(
        "clip.source_duration",
        "clip",
        &ours.id,
        base.map(|b| &b.source_duration),
        &ours.source_duration,
        &theirs.source_duration,
        &mut conflicts,
    );
    merged.insertion_in = merge_scalar(
        "clip.insertion_in",
        "clip",
        &ours.id,
        base.map(|b| &b.insertion_in),
        &ours.insertion_in,
        &theirs.insertion_in,
        &mut conflicts,
    );
    merged.insertion_out = merge_scalar(
        "clip.insertion_out",
        "clip",
        &ours.id,
        base.map(|b| &b.insertion_out),
        &ours.insertion_out,
        &theirs.insertion_out,
        &mut conflicts,
    );

    merge_details_json(
        &ours.id,
        base.map(|b| &b.details),
        &ours.details,
        &theirs.details,
        &mut merged.details,
        &mut conflicts,
    );

    (merged, conflicts)
}

/// Merges an opaque subsystem or whole collection with fail-closed scalar divergence detection.
pub fn merge_opaque_field<T: PartialEq + Clone>(
    path: &str,
    entity_type: &str,
    entity_id: &str,
    base: &T,
    ours: &T,
    theirs: &T,
    conflicts: &mut Vec<MergeConflict>,
) -> T {
    merge_scalar(path, entity_type, entity_id, Some(base), ours, theirs, conflicts)
}
