//! Entity merge algorithm for the `clip-transform` subsystem adapter (Phase 3, Item 3).
//!
//! Cohesive three-way merge over one clip's owned subview: transform fields,
//! presence-aware details keys (speed/volume/muted), and top-level label /
//! link_group_id. Extracted from `clip_transform.rs` to keep modules small,
//! not to change behavior — semantics are identical.

use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};
use crate::merge::entity::merge_scalar;
use serde_json::{json, Map, Value};

/// Owned scalar paths -> values, used by adapter diff and plan_restore attribution.
pub(crate) fn owned_scalars(v: &Value) -> Vec<(String, Value)> {
    let mut out = Vec::new();
    if let Some(t) = v.get("transform") {
        for (k, path) in [("x", "clip.transform.position.x"), ("y", "clip.transform.position.y"),
            ("scaleX", "clip.transform.scale.x"), ("scaleY", "clip.transform.scale.y"),
            ("rotate", "clip.transform.rotation"), ("opacity", "clip.transform.opacity"),
            ("flipX", "clip.transform.flip_x"), ("flipY", "clip.transform.flip_y"),
            ("anchorX", "clip.transform.anchor_x"), ("anchorY", "clip.transform.anchor_y")] {
            if let Some(n) = t.get(k) { out.push((path.to_string(), n.clone())); }
        }
    }
    if let Some(d) = v.get("details") {
        for (k, path) in [("speed", "clip.details.speed"), ("volume", "clip.details.volume"),
            ("muted", "clip.details.muted")] {
            if let Some(n) = d.get(k) { out.push((path.to_string(), n.clone())); }
        }
    }
    if let Some(l) = v.get("label") { out.push(("clip.label".to_string(), l.clone())); }
    if let Some(l) = v.get("link_group_id") { out.push(("clip.link_group_id".to_string(), l.clone())); }
    out
}

pub(super) fn num_scalar_conflict(id: &str, side: ConflictSide, key: &str) -> MergeConflict {
    MergeConflict::new(format!("clip.details.{}", key), "clip", id, ConflictKind::ScalarDivergence,
        side, 1, format!("Clip details.{} contains a non-scalar value", key))
}

pub(super) fn presence_conflict(path: &str, id: &str, side: ConflictSide, message: &str) -> MergeConflict {
    MergeConflict::new(path, "clip", id, ConflictKind::ModifiedDeleted, side, 1, message)
}

fn check_num(v: &Value, side: ConflictSide, id: &str, key: &str, conflicts: &mut Vec<MergeConflict>) {
    if v.as_f64().is_none() {
        conflicts.push(num_scalar_conflict(id, side, key));
    }
}

fn check_details_scalars(d: &Value, side: ConflictSide, id: &str, conflicts: &mut Vec<MergeConflict>) {
    if let Some(v) = d.get("speed") { check_num(v, side, id, "speed", conflicts); }
    if let Some(v) = d.get("volume") { check_num(v, side, id, "volume", conflicts); }
    if let Some(v) = d.get("muted") {
        if !v.is_boolean() { conflicts.push(num_scalar_conflict(id, side, "muted")); }
    }
}

/// Three-way merge of one clip's owned subview. `base = None` means the clip was
/// added on both sides concurrently; divergent scalar fields then conflict
/// explicitly instead of falling back to ours.
pub(super) fn merge_entity(
    base: Option<&Value>,
    ours: &Value,
    theirs: &Value,
    id: &str,
    conflicts: &mut Vec<MergeConflict>,
) -> Value {
    let b_t = base.map(|v| &v["transform"]);
    let (o_t, t_t) = (&ours["transform"], &theirs["transform"]);
    let b_d = base.map(|v| &v["details"]);
    let (o_d, t_d) = (&ours["details"], &theirs["details"]);

    // Transform keys always exist in adapter-normalized state. A missing key indicates
    // invalid/partial external state -> conflict (fail-closed), never a silent default.
    let mut transform = Map::new();
    for (k, path) in [("x", "clip.transform.position.x"), ("y", "clip.transform.position.y"),
        ("scaleX", "clip.transform.scale.x"), ("scaleY", "clip.transform.scale.y"),
        ("rotate", "clip.transform.rotation"), ("opacity", "clip.transform.opacity"),
        ("flipX", "clip.transform.flip_x"), ("flipY", "clip.transform.flip_y"),
        ("anchorX", "clip.transform.anchor_x"), ("anchorY", "clip.transform.anchor_y")] {
        let b = b_t.and_then(|o| o.get(k)).cloned();
        let o = o_t.get(k).cloned();
        let t = t_t.get(k).cloned();
        match (o, t) {
            (Some(o), Some(t)) => {
                transform.insert(k.to_string(), merge_scalar(path, "clip", id, b.as_ref(), &o, &t, conflicts));
            }
            (Some(o), None) | (None, Some(o)) => {
                conflicts.push(num_scalar_conflict(id, ConflictSide::Both, path));
                transform.insert(k.to_string(), o);
            }
            (None, None) => {
                conflicts.push(num_scalar_conflict(id, ConflictSide::Both, path));
            }
        }
    }

    // Details keys: presence-aware merge. Both deleted -> absent. One deleted cleanly
    // -> absent. Deleted vs modified -> ModifiedDeleted conflict, keep the modifier.
    // One-sided addition -> keep the addition; both present -> scalar merge.
    let mut details = Map::new();
    for (k, path) in [("speed", "clip.details.speed"), ("volume", "clip.details.volume"),
        ("muted", "clip.details.muted")] {
        let b = b_d.and_then(|o| o.get(k)).cloned();
        let o = o_d.get(k).cloned();
        let t = t_d.get(k).cloned();
        match (o, t) {
            (None, None) => {} // deleted on both sides: stays absent
            (Some(o), None) => {
                if b.is_none() {
                    // ours ADDED the key; nothing existed to delete -> clean addition
                    details.insert(k.to_string(), o);
                } else if b.as_ref() == Some(&o) {
                    // ours unchanged, theirs deleted -> accept deletion
                } else {
                    conflicts.push(MergeConflict::new(path, "clip", id, ConflictKind::ModifiedDeleted,
                        ConflictSide::Theirs, 1, format!("Clip details.{} was modified in ours but deleted in theirs", k)));
                    details.insert(k.to_string(), o);
                }
            }
            (None, Some(t)) => {
                if b.is_none() {
                    // theirs ADDED the key; nothing existed to delete -> clean addition
                    details.insert(k.to_string(), t);
                } else if b.as_ref() == Some(&t) {
                    // theirs unchanged, ours deleted -> accept deletion
                } else {
                    conflicts.push(MergeConflict::new(path, "clip", id, ConflictKind::ModifiedDeleted,
                        ConflictSide::Ours, 1, format!("Clip details.{} was deleted in ours but modified in theirs", k)));
                    details.insert(k.to_string(), t);
                }
            }
            (Some(o), Some(t)) => {
                details.insert(k.to_string(), merge_scalar(path, "clip", id, b.as_ref(), &o, &t, conflicts));
            }
        }
    }

    check_details_scalars(o_d, ConflictSide::Ours, id, conflicts);
    check_details_scalars(t_d, ConflictSide::Theirs, id, conflicts);

    let b_l = base.and_then(|v| v.get("label")).cloned();
    let b_link = base.and_then(|v| v.get("link_group_id")).cloned();
    let label = merge_scalar("clip.label", "clip", id, b_l.as_ref(), &ours["label"], &theirs["label"], conflicts);
    let link_group_id = merge_scalar("clip.link_group_id", "clip", id, b_link.as_ref(), &ours["link_group_id"], &theirs["link_group_id"], conflicts);

    json!({ "transform": transform, "details": details, "label": label, "link_group_id": link_group_id })
}

