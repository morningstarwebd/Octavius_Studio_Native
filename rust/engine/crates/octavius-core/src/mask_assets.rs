//! Clip-scoped shared mask assets.
//!
//! A shared asset owns one mask's geometry or matte source, selection prompts,
//! tracking data, corrections and refinement. Effect/clip bindings in
//! `details.masks` / `effect.params.effectMasks` reference it by `maskAssetId`
//! and carry a materialized canonical copy, so every existing consumer
//! (evaluator, preview, export, tracker) keeps working unchanged.
//!
//! Binding `id` equals the asset id. Tracking tracks are keyed `mask.<id>.*`,
//! so one tracking pass is shared by every effect that links the asset.
//!
//! Legacy masks (no `maskAssetId`) stay untouched: this module is additive.

use serde_json::{Map, Value};

use crate::masks::canonicalize_mask;
use crate::model::Clip;

const REGISTRY: &str = "maskAssets";
const ASSETS: &str = "assets";

fn is_binding(entry: &Value, asset_id: &str) -> bool {
    entry.get("maskAssetId").and_then(Value::as_str) == Some(asset_id)
}

/// Read the clip mask bag `details.masks.masks[]`.
fn clip_bag(items: &Value) -> Option<&Vec<Value>> {
    items
        .get("masks")?
        .get("masks")?
        .as_array()
}

fn clip_bag_mut(items: &mut Value) -> Option<&mut Vec<Value>> {
    items
        .get_mut("masks")?
        .as_object_mut()?
        .get_mut("masks")?
        .as_array_mut()
}

/// Read an effect's `params.effectMasks.masks[]`.
fn effect_bag(params: &Value) -> Option<&Vec<Value>> {
    params
        .get("effectMasks")?
        .get("masks")?
        .as_array()
}

fn effect_bag_mut(params: &mut Value) -> Option<&mut Vec<Value>> {
    params
        .get_mut("effectMasks")?
        .as_object_mut()?
        .get_mut("masks")?
        .as_array_mut()
}

fn target_bag<'a>(clip: &'a Clip, effect_id: Option<&str>) -> Option<&'a Vec<Value>> {
    match effect_id {
        Some(eid) => clip
            .applied_effects
            .iter()
            .find(|e| e.id == eid)
            .and_then(|e| effect_bag(&e.params)),
        None => clip_bag(&clip.details),
    }
}

/// Resolve (creating when absent) the target bag. `None` when the effect id
/// does not exist — callers must not fall back to the clip bag.
fn ensure_target_bag<'a>(
    clip: &'a mut Clip,
    effect_id: Option<&str>,
) -> Option<&'a mut Vec<Value>> {
    let holder = match effect_id {
        Some(eid) => &mut clip.applied_effects.iter_mut().find(|e| e.id == eid)?.params,
        None => &mut clip.details,
    };
    let key = if effect_id.is_some() {
        "effectMasks"
    } else {
        "masks"
    };
    if !holder.is_object() {
        *holder = serde_json::json!({});
    }
    let obj = holder.as_object_mut()?;
    let bag = obj
        .entry(key.to_string())
        .or_insert_with(|| serde_json::json!({ "masks": [] }));
    if !bag.is_object() {
        *bag = serde_json::json!({ "masks": [] });
    }
    let bag = bag.as_object_mut()?;
    if !bag.get("masks").map(Value::is_array).unwrap_or(false) {
        bag.insert("masks".into(), Value::Array(Vec::new()));
    }
    bag.get_mut("masks")?.as_array_mut()
}

/// Existing target bag only — never creates one (safe for unlink/delete).
fn mutable_target_bag<'a>(
    clip: &'a mut Clip,
    effect_id: Option<&str>,
) -> Option<&'a mut Vec<Value>> {
    match effect_id {
        Some(eid) => {
            let params = &mut clip.applied_effects.iter_mut().find(|e| e.id == eid)?.params;
            effect_bag_mut(params)
        }
        None => clip_bag_mut(&mut clip.details),
    }
}

fn assets(items: &Value) -> Option<&Vec<Value>> {
    items.get(REGISTRY)?.get(ASSETS)?.as_array()
}

/// Registry writer; creates the bag on demand.
fn assets_mut(items: &mut Value) -> Option<&mut Vec<Value>> {
    if !items.is_object() {
        *items = serde_json::json!({});
    }
    let obj = items.as_object_mut()?;
    let bag = obj
        .entry(REGISTRY.to_string())
        .or_insert_with(|| serde_json::json!({ ASSETS: [] }));
    if !bag.is_object() {
        *bag = serde_json::json!({ ASSETS: [] });
    }
    let bag = bag.as_object_mut()?;
    if !bag.get(ASSETS).map(Value::is_array).unwrap_or(false) {
        bag.insert(ASSETS.into(), Value::Array(Vec::new()));
    }
    bag.get_mut(ASSETS)?.as_array_mut()
}

/// Shared asset by id (read-only).
pub fn asset<'a>(clip: &'a Clip, asset_id: &str) -> Option<&'a Value> {
    assets(&clip.details)?
        .iter()
        .find(|a| a.get("id").and_then(Value::as_str) == Some(asset_id))
}

/// Number of bindings pointing at `asset_id` across the clip bag and every
/// effect bag. Deleting an asset with references requires `force`.
pub fn reference_count(clip: &Clip, asset_id: &str) -> usize {
    let mut n = clip_bag(&clip.details)
        .map(|arr| arr.iter().filter(|m| is_binding(m, asset_id)).count())
        .unwrap_or(0);
    for e in &clip.applied_effects {
        n += effect_bag(&e.params)
            .map(|arr| arr.iter().filter(|m| is_binding(m, asset_id)).count())
            .unwrap_or(0);
    }
    n
}

/// If the bag entry `mask_id` is a shared-asset binding, return its asset id.
/// Lets `MASK_UPDATE`/`MASK_REMOVE` route to the shared asset instead of
/// forking a private copy.
pub fn bound_asset_id(
    clip: &Clip,
    effect_id: Option<&str>,
    mask_id: &str,
) -> Option<String> {
    let bag = target_bag(clip, effect_id)?;
    let entry = bag
        .iter()
        .find(|m| m.get("id").and_then(Value::as_str) == Some(mask_id))?;
    entry
        .get("maskAssetId")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Build the canonical binding for an asset: the asset's mask payload run
/// through the same canonicalizer the evaluator/export use, stamped with the
/// asset pointer + revision.
fn binding_for(asset: &Value, elem_w: f64, elem_h: f64) -> Option<Value> {
    let id = asset.get("id")?.as_str()?;
    let mut src = asset.get("mask")?.clone();
    let obj = src.as_object_mut()?;
    obj.insert("id".into(), Value::String(id.to_string()));
    obj.insert("enabled".into(), Value::Bool(true));
    let canonical = canonicalize_mask(&src, elem_w, elem_h)?;
    let mut out = canonical.as_object()?.clone();
    out.insert("maskAssetId".into(), Value::String(id.to_string()));
    out.insert(
        "maskAssetRevision".into(),
        Value::from(asset.get("revision").and_then(Value::as_u64).unwrap_or(1)),
    );
    Some(Value::Object(out))
}

fn normalize(asset: &Value, elem_w: f64, elem_h: f64) -> Option<Value> {
    let obj = asset.as_object()?;
    let id = obj
        .get("id")?
        .as_str()
        .filter(|s| !s.is_empty())?
        .to_string();
    let mut mask = obj.get("mask")?.as_object()?.clone();
    mask.insert("id".into(), Value::String(id.clone()));
    mask.insert("enabled".into(), Value::Bool(true));
    let mask = Value::Object(mask);
    canonicalize_mask(&mask, elem_w, elem_h)?;
    let mut out = obj.clone();
    out.insert("id".into(), Value::String(id.clone()));
    out.insert("mask".into(), mask);
    out.insert("revision".into(), Value::from(1));
    out.entry("source".to_string())
        .or_insert_with(|| Value::String("geometry".into()));
    out.entry("name".to_string())
        .or_insert_with(|| Value::String(format!("Mask {id}")));
    Some(Value::Object(out))
}

/// Replace every binding for `asset_id` with `binding`, keeping the per-binding
/// `enabled` flag.
fn rematerialize(clip: &mut Clip, asset_id: &str, binding: &Value) -> usize {
    let mut n = 0;
    if let Some(arr) = clip_bag_mut(&mut clip.details) {
        n += replace_in(arr, asset_id, binding);
    }
    for e in clip.applied_effects.iter_mut() {
        if let Some(arr) = effect_bag_mut(&mut e.params) {
            n += replace_in(arr, asset_id, binding);
        }
    }
    n
}

fn replace_in(arr: &mut [Value], asset_id: &str, binding: &Value) -> usize {
    let mut n = 0;
    for entry in arr.iter_mut() {
        if !is_binding(entry, asset_id) {
            continue;
        }
        let enabled = entry.get("enabled").cloned();
        *entry = binding.clone();
        if let (Some(enabled), Some(obj)) = (enabled, entry.as_object_mut()) {
            obj.insert("enabled".into(), enabled);
        }
        n += 1;
    }
    n
}

/// Register `asset` and bind it to the clip bag (`effect_id` None) or the named
/// effect. Fails on duplicate asset id, duplicate binding id or unknown effect.
pub fn create(
    clip: &mut Clip,
    input: &Value,
    effect_id: Option<&str>,
    elem_w: f64,
    elem_h: f64,
) -> bool {
    let Some(normalized) = normalize(input, elem_w, elem_h) else {
        return false;
    };
    let id = normalized
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if asset(clip, &id).is_some() {
        return false;
    }
    let Some(binding) = binding_for(&normalized, elem_w, elem_h) else {
        return false;
    };
    // Validate the target before mutating anything. The clip bag (and an
    // effect's bag) may not exist yet — `ensure_target_bag` creates it — but an
    // unknown effect id must never fall back to the clip bag.
    if let Some(eid) = effect_id {
        if !clip.applied_effects.iter().any(|e| e.id == eid) {
            return false;
        }
    }
    if bag_has_id(clip, effect_id, &id) {
        return false;
    }
    let Some(list) = assets_mut(&mut clip.details) else {
        return false;
    };
    list.push(normalized);
    let Some(bag) = ensure_target_bag(clip, effect_id) else {
        return false;
    };
    bag.push(binding);
    true
}

/// Merge `patch` into the asset (managed keys ignored), bump `revision` and
/// rewrite every binding that references it. `patch.mask` replaces the mask
/// payload; other keys merge at the asset top level.
pub fn update(
    clip: &mut Clip,
    asset_id: &str,
    patch: &Value,
    elem_w: f64,
    elem_h: f64,
) -> bool {
    let Some(index) = assets(&clip.details)
        .and_then(|list| {
            list.iter()
                .position(|a| a.get("id").and_then(Value::as_str) == Some(asset_id))
        })
    else {
        return false;
    };
    let mut next = assets(&clip.details).unwrap()[index].clone();
    let Some(obj) = next.as_object_mut() else {
        return false;
    };
    if let Some(patch) = patch.as_object() {
        for (key, value) in patch {
            if matches!(key.as_str(), "id" | "revision" | "maskAssetId") {
                continue;
            }
            obj.insert(key.clone(), value.clone());
        }
    }
    let revision = obj.get("revision").and_then(Value::as_u64).unwrap_or(1) + 1;
    obj.insert("id".into(), Value::String(asset_id.to_string()));
    obj.insert("revision".into(), Value::from(revision));
    let Some(binding) = binding_for(&next, elem_w, elem_h) else {
        return false;
    };
    let Some(list) = assets_mut(&mut clip.details) else {
        return false;
    };
    list[index] = next;
    rematerialize(clip, asset_id, &binding) > 0
}

/// Remove the asset. With live references this is refused unless `force`, in
/// which case the referencing bindings are removed too.
pub fn delete(clip: &mut Clip, asset_id: &str, force: bool) -> bool {
    if asset(clip, asset_id).is_none() {
        return false;
    }
    if !force && reference_count(clip, asset_id) > 0 {
        return false;
    }
    if let Some(arr) = clip_bag_mut(&mut clip.details) {
        arr.retain(|m| !is_binding(m, asset_id));
    }
    for e in clip.applied_effects.iter_mut() {
        if let Some(arr) = effect_bag_mut(&mut e.params) {
            arr.retain(|m| !is_binding(m, asset_id));
        }
    }
    let mut empty = false;
    if let Some(list) = assets_mut(&mut clip.details) {
        list.retain(|a| a.get("id").and_then(Value::as_str) != Some(asset_id));
        empty = list.is_empty();
    }
    if empty {
        if let Some(obj) = clip.details.as_object_mut() {
            obj.remove(REGISTRY);
        }
    }
    true
}

/// Duplicate an asset (fresh independent revision 1) and bind the copy.
pub fn duplicate(
    clip: &mut Clip,
    asset_id: &str,
    new_asset_id: &str,
    effect_id: Option<&str>,
    elem_w: f64,
    elem_h: f64,
) -> bool {
    if new_asset_id.is_empty() || asset(clip, new_asset_id).is_some() {
        return false;
    }
    let Some(source) = asset(clip, asset_id).cloned() else {
        return false;
    };
    let Some(mut copy): Option<Map<String, Value>> = source.as_object().cloned() else {
        return false;
    };
    let name = copy
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Mask")
        .to_string();
    copy.insert("id".into(), Value::String(new_asset_id.to_string()));
    copy.insert("revision".into(), Value::from(1));
    copy.insert("name".into(), Value::String(format!("{name} copy")));
    create(clip, &Value::Object(copy), effect_id, elem_w, elem_h)
}

/// Whether a bag already contains a binding with this id.
fn bag_has_id(clip: &Clip, effect_id: Option<&str>, id: &str) -> bool {
    target_bag(clip, effect_id)
        .map(|bag| {
            bag.iter()
                .any(|m| m.get("id").and_then(Value::as_str) == Some(id))
        })
        .unwrap_or(false)
}

/// Bind an existing asset to another bag without duplicating it.
pub fn link(
    clip: &mut Clip,
    asset_id: &str,
    effect_id: Option<&str>,
    elem_w: f64,
    elem_h: f64,
) -> bool {
    let Some(asset) = asset(clip, asset_id).cloned() else {
        return false;
    };
    let Some(binding) = binding_for(&asset, elem_w, elem_h) else {
        return false;
    };
    if let Some(eid) = effect_id {
        if !clip.applied_effects.iter().any(|e| e.id == eid) {
            return false;
        }
    }
    if bag_has_id(clip, effect_id, asset_id) {
        return false;
    }
    let Some(bag) = ensure_target_bag(clip, effect_id) else {
        return false;
    };
    bag.push(binding);
    true
}

/// Remove one binding, leaving the shared asset and its other references.
pub fn unlink(clip: &mut Clip, asset_id: &str, effect_id: Option<&str>) -> bool {
    let Some(bag) = mutable_target_bag(clip, effect_id) else {
        return false;
    };
    let before = bag.len();
    bag.retain(|m| !is_binding(m, asset_id));
    before != bag.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> Clip {
        serde_json::from_value(serde_json::json!({
            "id": "c1",
            "type": "video",
            "trackId": "t1",
            "display": { "from": 0.0, "to": 10_000.0 },
            "trim": { "from": 0.0, "to": 10_000.0 },
            "details": { "width": 1000.0, "height": 500.0 },
            "appliedEffects": [
                { "id": "fx1", "kind": "blur", "params": {} },
                { "id": "fx2", "kind": "color", "params": {} }
            ]
        }))
        .unwrap()
    }

    fn sample_asset(id: &str) -> Value {
        serde_json::json!({
            "id": id,
            "name": "Subject",
            "source": "intelligent",
            "referenceFrameMs": 500.0,
            "prompts": { "positive": [{ "x": 100.0, "y": 50.0 }], "negative": [] },
            "mask": {
                "enabled": true,
                "type": "oval",
                "centerX": 500.0, "centerY": 250.0,
                "radiusX": 200.0, "radiusY": 100.0,
                "feather": 10.0, "opacity": 100.0,
                "inverted": false, "combine": "lighten"
            }
        })
    }

    fn bindings(clip: &Clip, effect_id: Option<&str>) -> Vec<Value> {
        target_bag(clip, effect_id).cloned().unwrap_or_default()
    }

    #[test]
    fn create_binds_and_keeps_prompts() {
        let mut c = clip();
        assert!(create(&mut c, &sample_asset("a1"), None, 1000.0, 500.0));
        let a = asset(&c, "a1").unwrap();
        assert_eq!(a["revision"], 1);
        assert_eq!(a["prompts"]["positive"][0]["x"], 100.0);
        let b = bindings(&c, None);
        assert_eq!(b.len(), 1);
        assert_eq!(b[0]["id"], "a1");
        assert_eq!(b[0]["maskAssetId"], "a1");
        assert_eq!(b[0]["maskAssetRevision"], 1);
        // Canonical geometry: element-local fractions, combined opacity.
        assert!((b[0]["width"].as_f64().unwrap() - 0.4).abs() < 1e-9);
        assert!((b[0]["feather"].as_f64().unwrap() - 0.01).abs() < 1e-9);
        assert_eq!(b[0]["combine"], "lighten");
    }

    #[test]
    fn update_propagates_to_both_effects_and_clip() {
        let mut c = clip();
        assert!(create(&mut c, &sample_asset("a1"), None, 1000.0, 500.0));
        assert!(link(&mut c, "a1", Some("fx1"), 1000.0, 500.0));
        assert!(link(&mut c, "a1", Some("fx2"), 1000.0, 500.0));
        let patch = serde_json::json!({
            "mask": {
                "enabled": true, "type": "oval",
                "centerX": 550.0, "centerY": 250.0,
                "radiusX": 250.0, "radiusY": 100.0,
                "feather": 0.0, "opacity": 80.0,
                "inverted": true, "combine": "darken"
            }
        });
        assert!(update(&mut c, "a1", &patch, 1000.0, 500.0));
        assert_eq!(asset(&c, "a1").unwrap()["revision"], 2);
        for bag in [bindings(&c, None), bindings(&c, Some("fx1")), bindings(&c, Some("fx2"))] {
            assert_eq!(bag.len(), 1);
            let b = &bag[0];
            assert_eq!(b["maskAssetRevision"], 2);
            assert!((b["x"].as_f64().unwrap() - 0.55).abs() < 1e-9);
            assert!((b["opacity"].as_f64().unwrap() - 0.8).abs() < 1e-9);
            assert_eq!(b["inverted"], true);
            assert_eq!(b["combine"], "darken");
        }
    }

    #[test]
    fn delete_guard_and_forced_delete() {
        let mut c = clip();
        assert!(create(&mut c, &sample_asset("a1"), Some("fx1"), 1000.0, 500.0));
        assert_eq!(reference_count(&c, "a1"), 1);
        assert!(!delete(&mut c, "a1", false));
        assert!(asset(&c, "a1").is_some());
        assert!(delete(&mut c, "a1", true));
        assert!(asset(&c, "a1").is_none());
        assert!(bindings(&c, Some("fx1")).is_empty());
        assert!(c.details.get(REGISTRY).is_none());
    }

    #[test]
    fn unlink_keeps_asset_and_other_references() {
        let mut c = clip();
        assert!(create(&mut c, &sample_asset("a1"), Some("fx1"), 1000.0, 500.0));
        assert!(link(&mut c, "a1", Some("fx2"), 1000.0, 500.0));
        assert!(unlink(&mut c, "a1", Some("fx1")));
        assert_eq!(reference_count(&c, "a1"), 1);
        assert!(asset(&c, "a1").is_some());
        assert!(bindings(&c, Some("fx1")).is_empty());
        assert_eq!(bindings(&c, Some("fx2")).len(), 1);
    }

    #[test]
    fn duplicate_is_independent() {
        let mut c = clip();
        assert!(create(&mut c, &sample_asset("a1"), None, 1000.0, 500.0));
        assert!(duplicate(&mut c, "a1", "a2", Some("fx1"), 1000.0, 500.0));
        let patch = serde_json::json!({
            "mask": {
                "enabled": true, "type": "oval",
                "centerX": 100.0, "centerY": 100.0,
                "radiusX": 50.0, "radiusY": 50.0,
                "feather": 0.0, "opacity": 100.0, "inverted": false
            }
        });
        assert!(update(&mut c, "a2", &patch, 1000.0, 500.0));
        let original = &bindings(&c, None)[0];
        assert_eq!(original["maskAssetRevision"], 1);
        assert_eq!(original["id"], "a1");
        let copy = &bindings(&c, Some("fx1"))[0];
        assert_eq!(copy["id"], "a2");
        assert_eq!(copy["maskAssetRevision"], 2);
        assert!((copy["x"].as_f64().unwrap() - 0.1).abs() < 1e-9);
        assert_eq!(asset(&c, "a2").unwrap()["name"], "Subject copy");
    }

    #[test]
    fn duplicate_and_link_reject_unknown_or_duplicate() {
        let mut c = clip();
        assert!(create(&mut c, &sample_asset("a1"), None, 1000.0, 500.0));
        assert!(!create(&mut c, &sample_asset("a1"), Some("fx1"), 1000.0, 500.0));
        assert!(!link(&mut c, "a1", None, 1000.0, 500.0));
        assert!(!link(&mut c, "missing", Some("fx1"), 1000.0, 500.0));
        assert!(!duplicate(&mut c, "a1", "a1", None, 1000.0, 500.0));
        assert!(!create(&mut c, &sample_asset("a9"), Some("nope"), 1000.0, 500.0));
        assert!(asset(&c, "a9").is_none());
    }

    #[test]
    fn legacy_bags_untouched() {
        let mut c = clip();
        c.details["masks"] = serde_json::json!({
            "masks": [{ "id": "legacy", "type": "oval", "x": 0.5, "y": 0.5, "width": 0.2, "height": 0.2 }]
        });
        assert!(create(&mut c, &sample_asset("a1"), Some("fx1"), 1000.0, 500.0));
        let legacy = &bindings(&c, None);
        assert_eq!(legacy.len(), 1);
        assert_eq!(legacy[0]["id"], "legacy");
        assert!(legacy[0].get("maskAssetId").is_none());
        assert!(!delete(&mut c, "a1", false));
        assert!(unlink(&mut c, "legacy", None) == false);
    }
}
