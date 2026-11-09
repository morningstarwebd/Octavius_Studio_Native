//! Presence-aware JSON object bag merge shared by the clip details and
//! effect params merges (Phase 3, Items 3-4).
//!
//! A path_prefix scopes conflict paths (clip.details.<key>,
//! clip.applied_effects.<id>.params.<key>). Delete-vs-modify keeps the
//! modifier's value; one-sided additions survive; divergent both-additions
//! and both-modified scalars raise explicit conflicts (ours kept).
//!
//! Typed-mask bags (`clip.details.masks.masks` / `clip.details.maskAssets.assets`)
//! are merged through the dedicated mask merge, and only when this merger is
//! called on the clip details root — the actual owning path is derived from
//! `path_prefix`, never hardcoded. Any other object bag carrying a `masks`/
//! `maskAssets` key (e.g. `project.global_grading.params`) merges under the
//! ordinary presence rules below.

use serde_json::Value;

use super::conflict::{ConflictKind, ConflictSide, MergeConflict};
/// Presence-aware three-way merge of a JSON object bag with recursive nesting.
/// `path_prefix` scopes conflict paths (e.g. "clip.details" or
/// "clip.applied_effects.<id>.params" → "<prefix>.<key>").
///
/// Delete-vs-modify keeps the modifier's value (fail-closed, no data loss);
/// one-sided additions are kept; divergent both-additions and both-modified
/// scalars raise explicit conflicts and keep ours (publication blocks).
/// `entity_type` tags every conflict created here (`"clip"` for details/
/// effect params; `"project"` for `project.global_grading.params`) so the
/// resolver can dispatch path-aware arms without misattributing ownership.
pub(crate) fn merge_json_object(
    path_prefix: &str,
    entity_type: &str,
    entity_id: &str,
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
                let path = format!("{}.{}", path_prefix, key);
                let b_val = b_map.and_then(|m| m.get(key));
                let o_val = o_map.get(key);
                let t_val = t_map.get(key);

                // Mask bags live exclusively at the clip details root — merge them
                // with the dedicated mask merge only there, deriving the inner
                // conflict prefix from `path_prefix` (F-2). Unrelated bags with a
                // `masks`/`maskAssets` key fall through to the presence rules.
                if path_prefix == "clip.details" && (key == "masks" || key == "maskAssets") {
                    let inner = if key == "masks" { "masks" } else { "assets" };
                    let prefix = format!("{}.{}.{}", path_prefix, key, inner);
                    let merged = crate::merge::masks::merge_mask_bag(
                        inner,
                        b_val.unwrap_or(&Value::Null),
                        o_val.unwrap_or(&Value::Null),
                        t_val.unwrap_or(&Value::Null),
                        prefix.as_str(),
                        entity_id,
                        conflicts,
                    );
                    merged_obj.insert(key.clone(), merged);
                    continue;
                }

                match (b_val, o_val, t_val) {
                    (None, Some(ov), None) => { merged_obj.insert(key.clone(), ov.clone()); }
                    (None, None, Some(tv)) => { merged_obj.insert(key.clone(), tv.clone()); }
                    (None, Some(ov), Some(tv)) => {
                        if ov == tv {
                            merged_obj.insert(key.clone(), ov.clone());
                        } else {
                            conflicts.push(MergeConflict::new(
                                &path, entity_type, entity_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                                format!("Conflicting addition in {}", path),
                            ));
                            merged_obj.insert(key.clone(), ov.clone());
                        }
                    }
                    (Some(bv), None, Some(tv)) if bv == tv => {}
                    (Some(bv), Some(ov), None) if bv == ov => {}
                    (Some(_), None, None) => {}
                    (Some(_), None, Some(tv)) => {
                        conflicts.push(MergeConflict::new(
                            &path, entity_type, entity_id, ConflictKind::ModifiedDeleted, ConflictSide::Ours, 1,
                            format!("Key {} was deleted in ours but modified in theirs", key),
                        ));
                        merged_obj.insert(key.clone(), tv.clone()); // keep the modifier
                    }
                    (Some(_), Some(ov), None) => {
                        conflicts.push(MergeConflict::new(
                            &path, entity_type, entity_id, ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1,
                            format!("Key {} was modified in ours but deleted in theirs", key),
                        ));
                        merged_obj.insert(key.clone(), ov.clone()); // keep the modifier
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
                            merge_json_object(&path, entity_type, entity_id, Some(bv), ov, tv, &mut sub_target, conflicts);
                            merged_obj.insert(key.clone(), sub_target);
                        } else {
                            conflicts.push(MergeConflict::new(
                                &path, entity_type, entity_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                                format!("Conflicting edit in {}", path),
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
                path_prefix, entity_type, entity_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                format!("Value type divergence at {}", path_prefix),
            ));
        }
    }
}

/// Presence merge of an optional opaque JSON bag (e.g. media asset probe /
/// provenance). Deletion-vs-modification keeps the modifier (fail-closed);
/// both-additions diverge → typed `ScalarDivergence` (ours kept); nested
/// object divergence recurses through `merge_json_object`. Callers decide
/// whether the result is a raw `Value` (probe) or re-deserialized (provenance).
pub(crate) fn merge_optional_json_bag(
    path: &str,
    entity_type: &str,
    entity_id: &str,
    base: Option<Value>,
    ours: Option<Value>,
    theirs: Option<Value>,
    conflicts: &mut Vec<MergeConflict>,
) -> Option<Value> {
    match (base, ours, theirs) {
        (None, None, None) => None,
        (Some(_), None, None) => None,
        (None, Some(o), None) => Some(o),
        (None, None, Some(t)) => Some(t),
        (None, Some(o), Some(t)) => {
            if o == t {
                Some(o)
            } else {
                conflicts.push(MergeConflict::new(
                    path, entity_type, entity_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                    format!("Conflicting concurrent addition of {}", path),
                ));
                Some(o)
            }
        }
        (Some(b), None, Some(t)) => {
            if b == t {
                None // ours deleted, theirs unchanged: delete wins
            } else {
                conflicts.push(MergeConflict::new(
                    path, entity_type, entity_id, ConflictKind::ModifiedDeleted, ConflictSide::Ours, 1,
                    format!("{} was deleted in ours but modified in theirs; modifier kept", path),
                ));
                Some(t)
            }
        }
        (Some(b), Some(o), None) => {
            if b == o {
                None // theirs deleted, ours unchanged: delete wins
            } else {
                conflicts.push(MergeConflict::new(
                    path, entity_type, entity_id, ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1,
                    format!("{} was modified in ours but deleted in theirs; modifier kept", path),
                ));
                Some(o)
            }
        }
        (Some(b), Some(o), Some(t)) => {
            if o == t {
                Some(o)
            } else if b == o {
                Some(t) // only theirs changed
            } else if b == t {
                Some(o) // only ours changed
            } else if o.is_object() && t.is_object() {
                let mut merged = o.clone();
                merge_json_object(path, entity_type, entity_id, Some(&b), &o, &t, &mut merged, conflicts);
                Some(merged)
            } else {
                conflicts.push(MergeConflict::new(
                    path, entity_type, entity_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                    format!("Conflicting edits in {}", path),
                ));
                Some(o)
            }
        }
    }
}

pub(crate) fn merge_details_json(
    clip_id: &str,
    base: Option<&Value>,
    ours: &Value,
    theirs: &Value,
    target: &mut Value,
    conflicts: &mut Vec<MergeConflict>,
) {
    merge_json_object("clip.details", "clip", clip_id, base, ours, theirs, target, conflicts)
}

/// Presence-aware three-way merge of a keyed JSON definition map with
/// per-key semantics identical to the details merge: independent adds on
/// both sides survive; same-key divergent adds conflict; delete-vs-modify
/// keeps the modifier; both-modified divergently conflicts. `prefix` scopes
/// conflict paths ("project.effects" -> "project.effects.<key>").
pub(crate) fn merge_keyed_map(
    prefix: &str,
    entity_id: &str,
    base: &std::collections::HashMap<String, Value>,
    ours: &std::collections::HashMap<String, Value>,
    theirs: &std::collections::HashMap<String, Value>,
    conflicts: &mut Vec<MergeConflict>,
) -> std::collections::HashMap<String, Value> {
    use std::collections::{BTreeSet, HashMap};
    let mut all_keys = BTreeSet::new();
    all_keys.extend(base.keys());
    all_keys.extend(ours.keys());
    all_keys.extend(theirs.keys());
    let mut out = HashMap::new();
    for key in all_keys {
        let path = format!("{}.{}", prefix, key);
        let (b_val, o_val, t_val) = (base.get(key), ours.get(key), theirs.get(key));
        match (b_val, o_val, t_val) {
            (None, Some(o), None) => { out.insert(key.clone(), o.clone()); }
            (None, None, Some(t)) => { out.insert(key.clone(), t.clone()); }
            (None, Some(o), Some(t)) => {
                if o == t {
                    out.insert(key.clone(), o.clone());
                } else {
                    conflicts.push(MergeConflict::new(
                        &path, "project", entity_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                        "Conflicting concurrent additions of the same definition key",
                    ));
                    out.insert(key.clone(), o.clone());
                }
            }
            (Some(_), None, None) => {} // deleted both
            (Some(t), None, Some(t2)) if t == t2 => {} // ours deleted, theirs unchanged
            (Some(_), None, Some(t)) => {
                conflicts.push(MergeConflict::new(
                    &path, "project", entity_id, ConflictKind::ModifiedDeleted, ConflictSide::Ours, 1,
                    "Definition was deleted in ours but modified in theirs; modifier kept",
                ));
                out.insert(key.clone(), t.clone());
            }
            (Some(b), Some(o), None) if b == o => {} // theirs deleted, ours unchanged
            (Some(_), Some(o), None) => {
                conflicts.push(MergeConflict::new(
                    &path, "project", entity_id, ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1,
                    "Definition was modified in ours but deleted in theirs; modifier kept",
                ));
                out.insert(key.clone(), o.clone());
            }
            (Some(b), Some(o), Some(t)) => {
                if b == o && b != t {
                    out.insert(key.clone(), t.clone());
                } else if b != o && b == t {
                    out.insert(key.clone(), o.clone());
                } else if o == t {
                    out.insert(key.clone(), o.clone());
                } else {
                    conflicts.push(MergeConflict::new(
                        &path, "project", entity_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1,
                        "Definition modified independently in both branches",
                    ));
                    out.insert(key.clone(), o.clone());
                }
            }
            (None, None, None) => {}
        }
    }
    out
}

