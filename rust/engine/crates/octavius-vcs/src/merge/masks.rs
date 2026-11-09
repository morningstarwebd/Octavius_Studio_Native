//! Mask & matte merge (Phase 3, Item 6) — clip-scope.
//!
//! Scope: `clip.details.masks` (typed clip masks; ordered), `clip.details.maskAssets`
//! (clip-scoped shared mask asset registry), and the five typed clip-level rotoscope
//! provenance fields. Effect-level `applied_effects[].params.effectMasks.masks[]`
//! is intentionally NOT handled here — it stays owned by EffectAdapter.
//!
//! Merge semantics:
//! - Masks are present-keyed by `id`; order is semantic and preserved (geometric_ordered).
//!   Independent concurrent mask additions survive. Whole-mask concurrent divergence
//!   keeps ours and raises an explicit conflict.
//! - Fields inside a mask (including `points`, the ordered Bézier point list, and
//!   `handleIn`/`handleOut`) use the presence-aware JSON-bag merge: one side changed →
//!   accepted; both changed → explicit conflict with ours kept; delete-vs-modify keeps
//!   the modifier. No silent acceptance of both-changed arrays.
//! - Mask assets are keyed by `id` with the same presence semantics (no order meaning).
//! - `points[]` and Bézier handles merge opaquely per side — point identity merges
//!   per-point are not implemented yet (documented deferral); deletion-vs-modification
//!   within the list fails closed with an explicit conflict.

use serde_json::Value;
use std::collections::BTreeSet;

use super::conflict::{ConflictKind, ConflictSide, MergeConflict};
use super::json_object::merge_json_object;

/// Merges one `{key: [...] }`-style bag (e.g. `{"masks":[...]}` / `{"assets":[...]}`).
/// `inner_key` is the array name inside the bag; items must carry a string `id`.
/// Returns the merged bag and any conflicts.
pub fn merge_mask_bag(
    inner_key: &str,
    base: &Value,
    ours: &Value,
    theirs: &Value,
    path_prefix: &str,
    clip_id: &str,
    conflicts: &mut Vec<MergeConflict>,
) -> Value {
    let list_of = |bag: &Value| -> Vec<Value> {
        bag.get(inner_key)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default()
    };
    let b = list_of(base);
    let o = list_of(ours);
    let t = list_of(theirs);
    let to_id = |v: &Value| v.get("id").and_then(|i| i.as_str()).map(|s| s.to_string());

    let mut merged: Vec<Value> = Vec::new();
    let mut consumed: BTreeSet<String> = BTreeSet::new();
    let mut ids = BTreeSet::new();
    for item in b.iter().chain(o.iter()).chain(t.iter()) {
        if let Some(id) = to_id(item) { ids.insert(id); }
    }

    let by_id = |list: &[Value]| {
        let mut m = std::collections::HashMap::new();
        for item in list {
            if let Some(id) = to_id(item) { m.insert(id, item.clone()); }
        }
        m
    };
    let (b_map, o_map, t_map) = (by_id(&b), by_id(&o), by_id(&t));

    for id in &ids {
        let (be, oe, te) = (b_map.get(id), o_map.get(id), t_map.get(id));
        let path = format!("{}.{}", path_prefix, id);
        match (be, oe, te) {
            (None, Some(o), None) => { merged.push(o.clone()); consumed.insert(id.clone()); }
            (None, None, Some(t)) => { merged.push(t.clone()); consumed.insert(id.clone()); }
            (None, Some(o), Some(t)) => {
                if o == t { merged.push(o.clone()); } else {
                    conflicts.push(MergeConflict::new(&path, "mask", clip_id, ConflictKind::ScalarDivergence, ConflictSide::Both, 1, format!("Conflicting concurrent addition of mask/asset '{}'", id)));
                    merged.push(o.clone());
                }
                consumed.insert(id.clone());
            }
            (Some(_), None, None) => {}
            (Some(b), None, Some(t)) if b == t => {}
            (Some(_b), None, Some(t)) => {
                conflicts.push(MergeConflict::new(&path, "mask", clip_id, ConflictKind::ModifiedDeleted, ConflictSide::Ours, 1, format!("Mask/asset '{}' deleted in ours but modified in theirs; modifier kept", id)));
                merged.push((*t).clone());
                consumed.insert(id.clone());
            }
            (Some(b), Some(o), None) if b == o => {}
            (Some(_b), Some(o), None) => {
                conflicts.push(MergeConflict::new(&path, "mask", clip_id, ConflictKind::ModifiedDeleted, ConflictSide::Theirs, 1, format!("Mask/asset '{}' modified in ours but deleted in theirs; modifier kept", id)));
                merged.push((*o).clone());
                consumed.insert(id.clone());
            }
            (Some(be), Some(oe), Some(te)) => {
                let mut out = oe.clone();
                merge_json_object(&path, "clip", clip_id, Some(be), oe, te, &mut out, conflicts);
                merged.push(out);
                consumed.insert(id.clone());
            }
            (None, None, None) => {}
        }
    }

    // Preserve order: ours first, then theirs' unique additions in theirs' order.
    // Merged items referenced by `consumed` keep their merged order only if ours
    // ordered them. Order the final bag by ours order, then theirs tail.
    let o_order: Vec<String> = o.iter().filter_map(to_id).collect();
    let t_order: Vec<String> = t.iter().filter_map(to_id).collect();
    let mut finals: Vec<Value> = Vec::new();
    let mut seen = BTreeSet::new();
    let iter_ids = o_order.iter().chain(t_order.iter().filter(|i| !o_order.contains(i)));
    for id in iter_ids {
        if seen.insert(id.clone()) {
            if let Some(item) = merged.iter().find(|i| to_id(i).as_deref() == Some(id.as_str())) {
                finals.push(item.clone());
            }
        }
    }

    let mut bag = base.as_object().cloned().unwrap_or_default();
    bag.insert(inner_key.to_string(), Value::Array(finals));
    Value::Object(bag)
}

/// Merges the five typed clip-level rotoscope provenance fields from owned views.
/// The owned view is `{ "rotoscope": { is_rotoscope_subject, ... } }`.
pub fn merge_rotoscope_json(
    base_ref: Option<&Value>,
    ours_ref: &Value,
    theirs_ref: &Value,
    conflicts: &mut Vec<MergeConflict>,
) -> (bool, Option<String>, Option<String>, Option<u64>, Option<String>) {
    use crate::merge::json_object::merge_json_object;
    use serde_json::json;

    let r = |v: &Value| v.get("rotoscope").cloned().unwrap_or(Value::Null);
    let (b, o, t) = (base_ref.map(r).unwrap_or(Value::Null), r(ours_ref), r(theirs_ref));

    let bool_of = |v: &Value| v.get("is_rotoscope_subject").and_then(|x| x.as_bool());
    let str_of = |v: &Value| v.get("rotoscope_source_track_id").map(|x| if x.is_null() { None } else { x.as_str().map(String::from) }).unwrap_or(None);
    let mset_of = |v: &Value| v.get("rotoscope_matte_set_id").map(|x| if x.is_null() { None } else { x.as_str().map(String::from) }).unwrap_or(None);
    let mver_of = |v: &Value| v.get("rotoscope_matte_version").map(|x| if x.is_null() { None } else { x.as_u64().or_else(|| x.as_f64().map(|f| f as u64)) }).unwrap_or(None);
    let mqual_of = |v: &Value| v.get("rotoscope_matte_quality").map(|x| if x.is_null() { None } else { x.as_str().map(String::from) }).unwrap_or(None);

    let mut obj = o.clone();
    // Preserves the historical conflict identity (`clip` type and id) — this
    // helper receives no clip id; the clip-scope arm resolves these conflicts.
    merge_json_object("clip.rotoscope", "clip", "clip", Some(&b), &o, &t, &mut obj, conflicts);
    let _ = json!(());
    (
        bool_of(&obj).unwrap_or(bool_of(&o).unwrap_or(false)),
        str_of(&obj),
        mset_of(&obj),
        mver_of(&obj),
        mqual_of(&obj),
    )
}

/// Merges the legacy asset registry bag (`{"assets":[...]}`) with mask-bag semantics,
/// except that asset objects merge field-by-field (identity `id`).
pub fn merge_mask_asset_bag(
    base: &Value,
    ours: &Value,
    theirs: &Value,
    path_prefix: &str,
    clip_id: &str,
    conflicts: &mut Vec<MergeConflict>,
) -> Value {
    merge_mask_bag("assets", base, ours, theirs, path_prefix, clip_id, conflicts)
}

#[allow(dead_code)]
/// Stub marker for the deferred effect-mask scope. Effect masks remain owned by
/// EffectAdapter in this item.
pub fn effect_mask_scope_deferred() -> &'static str {
    "EffectMaskScope — deferred: applied_effects[].params.effectMasks.masks[] is owned by EffectAdapter."
}
