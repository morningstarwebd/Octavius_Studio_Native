//! Entity property merge conforming to §C5, §5.5, §C3, and §I14.

use octavius_core::model::{Clip, TimeRange, Track};
use serde_json::Value;
use super::conflict::{ConflictKind, ConflictSide, MergeConflict};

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

    (merged, conflicts)
}

pub fn merge_clip_fields(
    base: Option<&Clip>,
    ours: &Clip,
    theirs: &Clip,
) -> (Clip, Vec<MergeConflict>) {
    let mut conflicts = Vec::new();
    let mut merged = ours.clone();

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

fn merge_details_json(
    clip_id: &str,
    base: Option<&Value>,
    ours: &Value,
    theirs: &Value,
    target: &mut Value,
    conflicts: &mut Vec<MergeConflict>,
) {
    if ours == theirs {
        *target = ours.clone();
        return;
    }
    match (ours, theirs) {
        (Value::Object(o_map), Value::Object(t_map)) => {
            let b_map = base.and_then(|b| b.as_object());
            let mut all_keys = std::collections::BTreeSet::new();
            for k in o_map.keys() { all_keys.insert(k); }
            for k in t_map.keys() { all_keys.insert(k); }
            if let Some(bm) = b_map {
                for k in bm.keys() { all_keys.insert(k); }
            }

            let mut merged_obj = serde_json::Map::new();
            for key in all_keys {
                let path = format!("clip.details.{}", key);
                let b_val = b_map.and_then(|m| m.get(key));
                let o_val = o_map.get(key);
                let t_val = t_map.get(key);

                match (b_val, o_val, t_val) {
                    (None, Some(ov), None) => { merged_obj.insert(key.clone(), ov.clone()); }
                    (None, None, Some(tv)) => { merged_obj.insert(key.clone(), tv.clone()); }
                    (None, Some(ov), Some(tv)) => {
                        if ov == tv {
                            merged_obj.insert(key.clone(), ov.clone());
                        } else {
                            conflicts.push(MergeConflict::new(
                                &path, "clip", clip_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                                format!("Conflicting addition in details.{}", key),
                            ));
                            merged_obj.insert(key.clone(), ov.clone());
                        }
                    }
                    (Some(bv), None, Some(tv)) if bv == tv => {}
                    (Some(bv), Some(ov), None) if bv == ov => {}
                    (Some(_), None, None) => {}
                    (Some(_), None, Some(_)) => {
                        conflicts.push(MergeConflict::new(
                            &path, "clip", clip_id, ConflictKind::ModifiedDeleted, ConflictSide::Ours, 1,
                            format!("Details key {} was deleted in ours but modified in theirs", key),
                        ));
                    }
                    (Some(_), Some(_), None) => {
                        conflicts.push(MergeConflict::new(
                            &path, "clip", clip_id, ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1,
                            format!("Details key {} was modified in ours but deleted in theirs", key),
                        ));
                    }
                    (Some(bv), Some(ov), Some(tv)) => {
                        if bv == ov && bv != tv {
                            merged_obj.insert(key.clone(), tv.clone());
                        } else if bv != ov && bv == tv {
                            merged_obj.insert(key.clone(), ov.clone());
                        } else if ov == tv {
                            merged_obj.insert(key.clone(), ov.clone());
                        } else if ov.is_object() && tv.is_object() {
                            let mut sub_target = ov.clone();
                            merge_details_json(clip_id, Some(bv), ov, tv, &mut sub_target, conflicts);
                            merged_obj.insert(key.clone(), sub_target);
                        } else {
                            conflicts.push(MergeConflict::new(
                                &path, "clip", clip_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                                format!("Conflicting edit in details.{}", key),
                            ));
                            merged_obj.insert(key.clone(), ov.clone());
                        }
                    }
                    (None, None, None) => {}
                }
            }
            *target = Value::Object(merged_obj);
        }
        _ => {
            conflicts.push(MergeConflict::new(
                "clip.details", "clip", clip_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                "Clip details type divergence",
            ));
        }
    }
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
