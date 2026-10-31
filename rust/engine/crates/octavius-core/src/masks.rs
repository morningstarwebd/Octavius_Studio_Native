//! N11 mask geometry + canonicalization.
//!
//! Source authority (frozen, behavioral spec):
//! - `render/export/mask-canonicalize.ts` — editor Mask (canvas pixels) →
//!   canonical wire schema (element-local 0..1 fractions, opacity 0..1,
//!   feather = fraction of width, expansion = fraction of element width).
//!   Runtime `parse_mask_bag` (`ner-evaluation/src/clip_eval.rs:669`) and
//!   the GPU mask evaluator consume exactly this shape.
//! - `render/mask-geometry.ts` — flatten cubic Béziers into dense polygons
//!   (centralized, `SEGMENTS_PER_CURVE = 32`); erode polygons for miter
//!   offset (custom masks only; oval/rect pre-apply expansion into geometry).
//!
//! Coordinate space: editor stores `centerX`, `top-left x/y`, `points[]` in
//! CANVAS pixels (the MaskOverlay draws over the canvas at canvas dims, not
//! over details.width — i.e. source dims). Native must match precisely or
//! mask geometry resizes for every non-canvas-sized source.
//!
//! Mask types: `oval` (centerX/centerY/radiusX/radiusY, px), `rectangle`
//! (x/y/width/height/cornerRadius, px), `custom` (points[] with optional
//! bezier handles, px), `matte` (no geometry; the `matte*` contract, see
//! [`crate::masks_matte`]).

use std::collections::HashMap;

use crate::masks_matte::{copy_matte_contract, fill_matte_canonical};

/// Match TS source literally — the runtime uses the same constant.
pub const SEGMENTS_PER_CURVE: usize = 32;

/// Cubic bezier point evaluator (matches `mask-geometry.ts:flattenCubic`).
pub fn flatten_cubic(
    p0: [f64; 2],
    p1: [f64; 2],
    p2: [f64; 2],
    p3: [f64; 2],
    segments: usize,
) -> Vec<[f64; 2]> {
    let mut out = Vec::with_capacity(segments);
    for i in 1..=segments {
        let t = i as f64 / segments as f64;
        let u = 1.0 - t;
        let a = u * u * u;
        let b = 3.0 * u * u * t;
        let c = 3.0 * u * t * t;
        let d = t * t * t;
        out.push([
            a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
            a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1],
        ]);
    }
    out
}

/// Editor mask point with optional bezier handles.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskPointLike {
    pub x: f64,
    pub y: f64,
    pub handle_in: Option<[f64; 2]>,
    pub handle_out: Option<[f64; 2]>,
}

/// Mirror of TS `flattenMaskPoints(pts, closed)`. Closed paths flatten bezier
/// curves with `SEGMENTS_PER_CURVE` segments; open paths use straight segments.
pub fn flatten_mask_points(pts: &[MaskPointLike], closed: bool) -> Vec<[f64; 2]> {
    let mut out = Vec::new();
    let n = pts.len();
    if n == 0 {
        return out;
    }
    for i in 0..n {
        let curr = &pts[i];
        let next = &pts[(i + 1) % n];
        let has_curve = closed && (curr.handle_out.is_some() || next.handle_in.is_some());
        if has_curve {
            let seg = flatten_cubic(
                [curr.x, curr.y],
                curr.handle_out.unwrap_or([curr.x, curr.y]),
                next.handle_in.unwrap_or([next.x, next.y]),
                [next.x, next.y],
                SEGMENTS_PER_CURVE,
            );
            out.extend(seg);
        } else {
            out.push([curr.x, curr.y]);
        }
    }
    out
}

/// Read one bezier handle in either wire shape: the `[x, y]` array form or
/// the `{x, y}` object form the TS editor writes (mask-geometry.ts `Pt`).
/// Non-finite components reject the handle (fall back to straight segments).
fn handle_pair(obj: &serde_json::Map<String, Value>, key: &str) -> Option<[f64; 2]> {
    let h = obj.get(key)?;
    if let Some(a) = h.as_array() {
        if a.len() == 2 {
            let (x, y) = (a[0].as_f64()?, a[1].as_f64()?);
            (x.is_finite() && y.is_finite()).then_some([x, y])
        } else {
            None
        }
    } else {
        let o = h.as_object()?;
        let (x, y) = (o.get("x")?.as_f64()?, o.get("y")?.as_f64()?);
        (x.is_finite() && y.is_finite()).then_some([x, y])
    }
}

/// Canonize one editor mask (canvas pixels) → runtime canonical schema
/// (element-local fractions). Returns `None` if disabled/invalid.
pub fn canonicalize_mask(mask: &Value, elem_w: f64, elem_h: f64) -> Option<Value> {
    // Already-canonical entries (no `enabled` flag) pass through. The editor
    // Mask model ALWAYS carries `enabled: bool`; the runtime wire schema
    // omits it, so `enabled === undefined` is the unambiguous discriminator
    // (mask-canonicalize.ts:42-48).
    if !mask.is_object() {
        return None;
    }
    if mask.get("enabled").is_none() {
        let t = mask.get("type").and_then(Value::as_str);
        if matches!(t, Some("oval") | Some("rectangle") | Some("custom") | Some("matte")) {
            return Some(mask.clone());
        }
        return None;
    }
    let enabled = mask
        .get("enabled")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !enabled {
        return None;
    }
    let opacity_raw = mask.get("opacity").and_then(Value::as_f64).unwrap_or(100.0);
    let opacity = (opacity_raw / 100.0).clamp(0.0, 1.0);
    let feather_px = mask.get("feather").and_then(Value::as_f64).unwrap_or(0.0);
    let feather = if elem_w > 0.0 {
        feather_px.max(0.0) / elem_w
    } else {
        0.0
    };
    let inverted = mask
        .get("inverted")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let expansion_px = mask.get("expansion").and_then(Value::as_f64).unwrap_or(0.0);
    let mtype = mask.get("type").and_then(Value::as_str).unwrap_or("");
    let mut out = serde_json::Map::new();
    // The id links the mask to its `mask.{id}.*` tracking tracks; canonical
    // geometry alone cannot be matched back to a tracker pass.
    if let Some(id) = mask.get("id").and_then(Value::as_str) {
        out.insert("id".into(), Value::String(id.to_string()));
    }
    out.insert("enabled".into(), Value::Bool(true));
    out.insert("type".into(), Value::String(mtype.to_string()));
    out.insert("rotation".into(), Value::from(0.0));
    out.insert("cornerRadius".into(), Value::from(0.0));
    out.insert("feather".into(), Value::from(feather));
    out.insert("opacity".into(), Value::from(opacity));
    out.insert("inverted".into(), Value::Bool(inverted));
    out.insert("points".into(), Value::Array(Vec::new()));
    // Combine mode is part of the canonical wire schema (TS emits it for every
    // editor mask). Dropping it silently collapsed non-lighten stacks to union.
    if let Some(combine) = mask.get("combine").and_then(Value::as_str) {
        out.insert("combine".into(), Value::String(combine.to_string()));
    }
    // Shared-asset bindings carry their asset pointer through canonicalization:
    // the reducer uses it to propagate edits to every referencing effect.
    for key in ["maskAssetId", "maskAssetRevision"] {
        if let Some(value) = mask.get(key) {
            out.insert(key.into(), value.clone());
        }
    }
    // Matte-source fields are additive: geometry entries never contain them,
    // matte entries carry them verbatim (the native evaluator reads these exact
    // wire names). Never recomputed from geometry units.
    copy_matte_contract(mask, &mut out);
    match mtype {
        "oval" => {
            let cx = mask.get("centerX").and_then(Value::as_f64).unwrap_or(0.0);
            let cy = mask.get("centerY").and_then(Value::as_f64).unwrap_or(0.0);
            let rx = mask
                .get("radiusX")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .max(0.0);
            let ry = mask
                .get("radiusY")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .max(0.0);
            let rx_e = (rx + expansion_px).max(0.0);
            let ry_e = (ry + expansion_px).max(0.0);
            out.insert(
                "x".into(),
                Value::from(if elem_w > 0.0 { cx / elem_w } else { 0.5 }),
            );
            out.insert(
                "y".into(),
                Value::from(if elem_h > 0.0 { cy / elem_h } else { 0.5 }),
            );
            out.insert(
                "width".into(),
                Value::from(if elem_w > 0.0 {
                    (2.0 * rx_e) / elem_w
                } else {
                    0.0
                }),
            );
            out.insert(
                "height".into(),
                Value::from(if elem_h > 0.0 {
                    (2.0 * ry_e) / elem_h
                } else {
                    0.0
                }),
            );
        }
        "rectangle" => {
            let x = mask.get("x").and_then(Value::as_f64).unwrap_or(0.0);
            let y = mask.get("y").and_then(Value::as_f64).unwrap_or(0.0);
            let w = mask
                .get("width")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .max(0.0);
            let h = mask
                .get("height")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .max(0.0);
            let cr = mask
                .get("cornerRadius")
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .max(0.0);
            let cx = x + w / 2.0;
            let cy = y + h / 2.0;
            let exp = expansion_px;
            let x_e = cx - (w / 2.0 + exp);
            let y_e = cy - (h / 2.0 + exp);
            let w_e = w + exp * 2.0;
            let h_e = h + exp * 2.0;
            // cornerRadius (px) → fraction r so physical px matches on the
            // EXPANDED box (TS expands first, then divides: r = 2*cr/w_e).
            let cr_frac = if w_e > 0.0 {
                (2.0 * cr / w_e).clamp(0.0, 1.0)
            } else {
                0.0
            };
            out.insert(
                "x".into(),
                Value::from(if elem_w > 0.0 {
                    (x_e + w_e / 2.0) / elem_w
                } else {
                    0.5
                }),
            );
            out.insert(
                "y".into(),
                Value::from(if elem_h > 0.0 {
                    (y_e + h_e / 2.0) / elem_h
                } else {
                    0.5
                }),
            );
            out.insert(
                "width".into(),
                Value::from(if elem_w > 0.0 { w_e / elem_w } else { 0.0 }),
            );
            out.insert(
                "height".into(),
                Value::from(if elem_h > 0.0 { h_e / elem_h } else { 0.0 }),
            );
            out.insert("cornerRadius".into(), Value::from(cr_frac));
        }
        "custom" => {
            let pts_v = mask
                .get("points")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            if pts_v.len() < 3 {
                return None;
            }
            let closed = mask.get("closed").and_then(Value::as_bool).unwrap_or(true);
            let mut pts_like: Vec<MaskPointLike> = Vec::with_capacity(pts_v.len());
            for p in &pts_v {
                let Some(o) = p.as_object() else { continue };
                let x = o.get("x").and_then(Value::as_f64).unwrap_or(0.0);
                let y = o.get("y").and_then(Value::as_f64).unwrap_or(0.0);
                let hi = handle_pair(o, "handleIn");
                let ho = handle_pair(o, "handleOut");
                pts_like.push(MaskPointLike {
                    x,
                    y,
                    handle_in: hi,
                    handle_out: ho,
                });
            }
            // Normalize THEN flatten (matches mask-canonicalize.ts:117-127).
            let norm = |v: f64, e: f64| if e > 0.0 { v / e } else { 0.0 };
            let mut norm_pts: Vec<MaskPointLike> = Vec::with_capacity(pts_like.len());
            for p in &pts_like {
                norm_pts.push(MaskPointLike {
                    x: norm(p.x, elem_w),
                    y: norm(p.y, elem_h),
                    handle_in: p
                        .handle_in
                        .map(|h| [norm(h[0], elem_w), norm(h[1], elem_h)]),
                    handle_out: p
                        .handle_out
                        .map(|h| [norm(h[0], elem_w), norm(h[1], elem_h)]),
                });
            }
            let flat = flatten_mask_points(&norm_pts, closed);
            let mut pts_out: Vec<Value> = Vec::with_capacity(flat.len());
            for p in flat {
                pts_out.push(serde_json::json!({ "x": p[0], "y": p[1] }));
            }
            out.insert("x".into(), Value::from(0.5));
            out.insert("y".into(), Value::from(0.5));
            out.insert("width".into(), Value::from(0.0));
            out.insert("height".into(), Value::from(0.0));
            out.insert(
                "expansion".into(),
                Value::from(if elem_w > 0.0 {
                    expansion_px / elem_w
                } else {
                    0.0
                }),
            );
            out.insert("points".into(), Value::Array(pts_out));
        }
        // A matte-backed mask carries no geometry; its coverage comes from the
        // staged set named by `matteSetId`. It must survive canonicalization or
        // the native path masks nothing while the browser paints the matte.
        "matte" => {
            if !fill_matte_canonical(&mut out, mask, elem_w, expansion_px) {
                return None;
            }
        }
        _ => return None,
    }
    Some(Value::Object(out))
}

/// Canonize `details.masks.masks[]` in place (returns the same `Value::Object`
/// with `masks` rewritten to the canonical array).
pub fn canonicalize_clip_masks(details: &mut Value, elem_w: f64, elem_h: f64) {
    let Some(d) = details.as_object_mut() else {
        return;
    };
    let Some(masks) = d.get("masks").cloned() else {
        return;
    };
    let Some(arr) = masks
        .as_object()
        .and_then(|o| o.get("masks"))
        .and_then(Value::as_array)
        .cloned()
    else {
        return;
    };
    let out: Vec<Value> = arr
        .iter()
        .filter_map(|m| canonicalize_mask(m, elem_w, elem_h))
        .collect();
    d.insert("masks".into(), serde_json::json!({ "masks": out }));
}

/// Apply `canonicalizeEffectMasks` rules to effect `params`:
/// - `effectMasks.masks[]` → canonical schema
/// - legacy `cdlMasks.masks[]` → migrates into `effectMasks` (then removed)
pub fn canonicalize_effect_masks(params: &mut Value, elem_w: f64, elem_h: f64) {
    if let Some(em) = params
        .as_object_mut()
        .and_then(|o| o.get_mut("effectMasks"))
    {
        if let Some(arr) = em
            .as_object_mut()
            .and_then(|o| o.get_mut("masks"))
            .and_then(Value::as_array_mut)
        {
            let new_arr: Vec<Value> = arr
                .iter()
                .filter_map(|m| canonicalize_mask(m, elem_w, elem_h))
                .collect();
            *arr = new_arr;
        }
    }
    // Migrate legacy cdlMasks when no effectMasks present.
    if !params
        .as_object()
        .map(|o| o.contains_key("effectMasks"))
        .unwrap_or(false)
    {
        if let Some(cdl) = params
            .as_object_mut()
            .and_then(|o| o.get_mut("cdlMasks"))
            .and_then(|c| c.as_object_mut())
            .and_then(|o| o.get_mut("masks"))
            .and_then(Value::as_array_mut)
        {
            let new_arr: Vec<Value> = cdl
                .iter()
                .filter_map(|m| canonicalize_mask(m, elem_w, elem_h))
                .collect();
            params.as_object_mut().unwrap().insert(
                "effectMasks".into(),
                serde_json::json!({ "masks": new_arr }),
            );
        }
    }
    if let Some(o) = params.as_object_mut() {
        o.remove("cdlMasks");
    }
}

use serde_json::Value;

/// Resolve the `{ masks: [ ... ] }` bag under `holder[key]`, creating it when
/// absent. Returns `None` when `holder` is not an object.
fn mask_bag_mut<'a>(holder: &'a mut Value, key: &str) -> Option<&'a mut Vec<Value>> {
    let obj = holder.as_object_mut()?;
    let entry = obj
        .entry(key.to_string())
        .or_insert_with(|| serde_json::json!({ "masks": [] }));
    if !entry.is_object() {
        *entry = serde_json::json!({ "masks": [] });
    }
    let bag = entry.as_object_mut()?;
    if !bag.get("masks").map(Value::is_array).unwrap_or(false) {
        bag.insert("masks".into(), Value::Array(Vec::new()));
    }
    bag.get_mut("masks")?.as_array_mut()
}

/// Read-only twin of [`mask_bag_mut`] for guards.
fn mask_bag_len(holder: &Value, key: &str) -> usize {
    holder
        .get(key)
        .and_then(|b| b.get("masks"))
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0)
}

/// `MASK_ADD` — canonicalize `mask` and append it to `holder[key].masks`.
///
/// Guards mirror the TS editor: an un-canonicalizable mask (disabled, unknown
/// `type`, `< 3` custom points) is rejected, and a duplicate `id` is rejected
/// so the bag never grows two entries with the same identity. Returns `false`
/// when the bag was not changed.
pub fn mask_bag_add(holder: &mut Value, key: &str, mask: &Value, elem_w: f64, elem_h: f64) -> bool {
    let Some(canonical) = canonicalize_mask(mask, elem_w, elem_h) else {
        return false;
    };
    let id = mask.get("id").and_then(Value::as_str).map(str::to_string);
    if let Some(id) = id.as_deref() {
        let duplicate = holder
            .get(key)
            .and_then(|b| b.get("masks"))
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .any(|m| m.get("id").and_then(Value::as_str) == Some(id))
            })
            .unwrap_or(false);
        if duplicate {
            return false;
        }
    }
    let Some(bag) = mask_bag_mut(holder, key) else {
        return false;
    };
    let mut entry = canonical;
    if let (Some(id), Some(obj)) = (id, entry.as_object_mut()) {
        obj.insert("id".into(), Value::String(id));
    }
    bag.push(entry);
    true
}

/// `MASK_UPDATE` — canonicalize `mask`, force its identity to `mask_id`, and
/// replace the matching entry in `holder[key].masks`. Returns `false` when no
/// entry carries that id (guards against silent inserts).
pub fn mask_bag_update(
    holder: &mut Value,
    key: &str,
    mask_id: &str,
    mask: &Value,
    elem_w: f64,
    elem_h: f64,
) -> bool {
    if mask_bag_len(holder, key) == 0 {
        return false;
    }
    let Some(mut canonical) = canonicalize_mask(mask, elem_w, elem_h) else {
        return false;
    };
    if let Some(obj) = canonical.as_object_mut() {
        obj.insert("id".into(), Value::String(mask_id.to_string()));
    }
    let Some(bag) = mask_bag_mut(holder, key) else {
        return false;
    };
    let Some(slot) = bag
        .iter_mut()
        .find(|m| m.get("id").and_then(Value::as_str) == Some(mask_id))
    else {
        return false;
    };
    *slot = canonical;
    true
}

/// `MASK_REMOVE` — drop the entry with `mask_id`. Returns `false` when absent.
pub fn mask_bag_remove(holder: &mut Value, key: &str, mask_id: &str) -> bool {
    let Some(bag) = mask_bag_mut(holder, key) else {
        return false;
    };
    let before = bag.len();
    bag.retain(|m| m.get("id").and_then(Value::as_str) != Some(mask_id));
    before != bag.len()
}

/// Inventory hash map of canonical outputs to feed parity tests.
pub fn mask_inventory(details: &Value) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    let Some(m) = details.get("masks").and_then(|x| x.get("masks")) else {
        return out;
    };
    let Some(arr) = m.as_array() else { return out };
    for entry in arr {
        if let Some(t) = entry.get("type").and_then(Value::as_str) {
            *out.entry(t.to_string()).or_insert(0) += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn disable_mask_returns_none() {
        let m = json!({"enabled": false, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 50, "radiusY": 50});
        assert!(canonicalize_mask(&m, 100.0, 100.0).is_none());
    }

    #[test]
    fn already_canonical_passes_through_unchanged() {
        let m = json!({"type": "rectangle", "x": 0.5, "y": 0.5, "width": 0.4, "height": 0.4, "feather": 0.0, "opacity": 1.0, "inverted": false, "points": []});
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        assert_eq!(out["x"], 0.5);
        assert_eq!(out["width"], 0.4);
    }

    #[test]
    fn oval_center_radius_maps_to_fractions() {
        let m = json!({"enabled": true, "type": "oval", "centerX": 100, "centerY": 50, "radiusX": 25, "radiusY": 10});
        let out = canonicalize_mask(&m, 200.0, 100.0).unwrap();
        assert_eq!(out["type"], "oval");
        assert!((out["x"].as_f64().unwrap() - 0.5).abs() < 1e-9);
        assert!((out["y"].as_f64().unwrap() - 0.5).abs() < 1e-9);
        assert!((out["width"].as_f64().unwrap() - 0.25).abs() < 1e-9);
        assert!((out["height"].as_f64().unwrap() - 0.2).abs() < 1e-9);
    }

    #[test]
    fn oval_expansion_adds_to_radius_before_fraction_conversion() {
        let m = json!({"enabled": true, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 10, "radiusY": 10, "expansion": 5});
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        // rx=10, expansion=5 → rx_e=15 → width = 2*15/100 = 0.3
        assert!((out["width"].as_f64().unwrap() - 0.3).abs() < 1e-9);
        assert!((out["height"].as_f64().unwrap() - 0.3).abs() < 1e-9);
    }

    #[test]
    fn rectangle_corner_radius_maps_to_fraction_of_width() {
        let m = json!({"enabled": true, "type": "rectangle", "x": 0, "y": 0, "width": 100, "height": 50, "cornerRadius": 10});
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        // cr_frac = 2*10/100 = 0.2
        assert!((out["cornerRadius"].as_f64().unwrap() - 0.2).abs() < 1e-9);
    }

    /// Denominator parity (plan V2 Phase 5): TS divides by the EXPANDED width
    /// (mask-canonicalize.ts expands first, then `2*cornerRadius/w`), so Rust
    /// must use w_e, not the unexpanded w. With expansion the two disagree.
    #[test]
    fn rectangle_corner_radius_uses_expanded_width_denominator() {
        let m = json!({"enabled": true, "type": "rectangle", "x": 0, "y": 0, "width": 100, "height": 50, "cornerRadius": 10, "expansion": 5});
        let out = canonicalize_mask(&m, 200.0, 100.0).unwrap();
        // w_e = 100 + 2*5 = 110 → cr_frac = 2*10/110 ≈ 0.1818 (NOT 2*10/100).
        let cr = out["cornerRadius"].as_f64().unwrap();
        assert!(
            (cr - 20.0 / 110.0).abs() < 1e-9,
            "corner fraction must use expanded width, got {cr}"
        );
    }

    #[test]
    fn custom_mask_normalizes_points_then_flattens() {
        let m = json!({
            "enabled": true, "type": "custom", "closed": true,
            "points": [
                {"x": 0, "y": 0},
                {"x": 100, "y": 0},
                {"x": 100, "y": 100},
                {"x": 0, "y": 100}
            ]
        });
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        let arr = out["points"].as_array().unwrap();
        // closed square without bezier handles → 4 corners.
        assert_eq!(4, arr.len());
        assert!((arr[0]["x"].as_f64().unwrap() - 0.0).abs() < 1e-9);
        assert!((arr[1]["y"].as_f64().unwrap() - 0.0).abs() < 1e-9);
        assert!((arr[2]["x"].as_f64().unwrap() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn custom_mask_with_bezier_handles_flattens_to_dense_polygon() {
        // Closed square with handles set on BOTH sides of every vertex so each
        // of the 4 edges becomes a cubic-curve flatten with SEGMENTS_PER_CURVE
        // samples ⇒ 4 × 32 = 128. (Without handles every edge becomes a
        // straight 1-vertex segment, and the policy is OR not AND.)
        let m = json!({
            "enabled": true, "type": "custom", "closed": true,
            "points": [
                {"x": 0, "y": 0, "handleIn": [0, -25], "handleOut": [25, 0]},
                {"x": 100, "y": 0, "handleIn": [-25, 0], "handleOut": [25, 0]},
                {"x": 100, "y": 100, "handleIn": [-25, 0], "handleOut": [0, 25]},
                {"x": 0, "y": 100, "handleIn": [0, 25], "handleOut": [0, -25]}
            ]
        });
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        let arr = out["points"].as_array().unwrap();
        assert_eq!(SEGMENTS_PER_CURVE * 4, arr.len());
    }

    /// Wire-shape parity (plan V2 Phase 5): the TS editor writes bezier
    /// handles as `{x, y}` objects (mask-geometry.ts `Pt`), not `[x, y]`
    /// arrays. The canonicalizer must accept both, or custom-mask curves
    /// silently degrade to straight segments on the native path.
    #[test]
    fn custom_mask_accepts_object_shaped_handles_like_ts() {
        let m = json!({
            "enabled": true, "type": "custom", "closed": true,
            "points": [
                {"x": 0, "y": 0, "handleIn": {"x": 0, "y": -25}, "handleOut": {"x": 25, "y": 0}},
                {"x": 100, "y": 0, "handleIn": {"x": -25, "y": 0}, "handleOut": {"x": 25, "y": 0}},
                {"x": 100, "y": 100, "handleIn": {"x": -25, "y": 0}, "handleOut": {"x": 0, "y": 25}},
                {"x": 0, "y": 100, "handleIn": {"x": 0, "y": 25}, "handleOut": {"x": 0, "y": -25}}
            ]
        });
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        let arr = out["points"].as_array().unwrap();
        assert_eq!(
            SEGMENTS_PER_CURVE * 4,
            arr.len(),
            "object handles must curve-flatten exactly like array handles"
        );
    }

    #[test]
    fn custom_mask_open_path_uses_straight_segments() {
        let m = json!({
            "enabled": true, "type": "custom", "closed": false,
            "points": [
                {"x": 0, "y": 0},
                {"x": 50, "y": 50},
                {"x": 100, "y": 0}
            ]
        });
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        assert_eq!(3, out["points"].as_array().unwrap().len());
    }

    #[test]
    fn feather_is_fraction_of_element_width() {
        let m = json!({"enabled": true, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 10, "radiusY": 10, "feather": 20});
        let out = canonicalize_mask(&m, 100.0, 100.0).unwrap();
        assert!((out["feather"].as_f64().unwrap() - 0.2).abs() < 1e-9);
    }

    #[test]
    fn opacity_is_clamped_0_to_1() {
        let high = json!({"enabled": true, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 10, "radiusY": 10, "opacity": 250});
        let out = canonicalize_mask(&high, 100.0, 100.0).unwrap();
        assert!((out["opacity"].as_f64().unwrap() - 1.0).abs() < 1e-9);
        let low = json!({"enabled": true, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 10, "radiusY": 10, "opacity": -10});
        let out = canonicalize_mask(&low, 100.0, 100.0).unwrap();
        assert!((out["opacity"].as_f64().unwrap() - 0.0).abs() < 1e-9);
    }

    #[test]
    fn canonicalize_clip_masks_drops_disabled_and_writes_bag() {
        let mut d = json!({
            "masks": {"masks": [
                {"enabled": true, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 10, "radiusY": 10},
                {"enabled": false, "type": "rectangle", "x": 0, "y": 0, "width": 50, "height": 50}
            ]}
        });
        canonicalize_clip_masks(&mut d, 100.0, 100.0);
        let arr = d["masks"]["masks"].as_array().unwrap();
        assert_eq!(1, arr.len());
        assert_eq!("oval", arr[0]["type"]);
    }

    #[test]
    fn legacy_cdl_masks_migrated_into_effect_masks() {
        let mut p = json!({
            "cdlMasks": {"masks": [
                {"enabled": true, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 10, "radiusY": 10}
            ]}
        });
        canonicalize_effect_masks(&mut p, 100.0, 100.0);
        assert!(p
            .get("effectMasks")
            .map(|x| x["masks"].as_array().map(|a| a.len() == 1).unwrap_or(false))
            .unwrap_or(false));
        assert!(p.get("cdlMasks").is_none());
    }

    #[test]
    fn cdl_masks_does_not_clobber_existing_effect_masks() {
        let mut p = json!({
            "effectMasks": {"masks": [{"enabled": true, "type": "rectangle", "x": 0, "y": 0, "width": 20, "height": 20}]},
            "cdlMasks": {"masks": [{"enabled": true, "type": "oval", "centerX": 0, "centerY": 0, "radiusX": 10, "radiusY": 10}]}
        });
        canonicalize_effect_masks(&mut p, 100.0, 100.0);
        assert_eq!(p["effectMasks"]["masks"].as_array().unwrap().len(), 1);
        assert_eq!(p["effectMasks"]["masks"][0]["type"], "rectangle");
        assert!(p.get("cdlMasks").is_none());
    }

    // -- §10.1 MASK_ADD / MASK_UPDATE / MASK_REMOVE bag helpers ---------------

    fn oval(id: &str) -> Value {
        json!({
            "id": id, "enabled": true, "type": "oval",
            "centerX": 50.0, "centerY": 50.0, "radiusX": 10.0, "radiusY": 10.0
        })
    }

    #[test]
    fn mask_bag_add_canonicalizes_and_keeps_id() {
        let mut d = json!({});
        assert!(mask_bag_add(&mut d, "masks", &oval("m1"), 100.0, 100.0));
        let arr = d["masks"]["masks"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], "m1");
        assert_eq!(arr[0]["type"], "oval");
        // Canonical space is element-local fractions, not canvas px.
        assert_eq!(arr[0]["x"].as_f64().unwrap(), 0.5);
    }

    #[test]
    fn mask_bag_add_rejects_duplicate_id_and_disabled_mask() {
        let mut d = json!({});
        assert!(mask_bag_add(&mut d, "masks", &oval("m1"), 100.0, 100.0));
        assert!(!mask_bag_add(&mut d, "masks", &oval("m1"), 100.0, 100.0));
        assert_eq!(d["masks"]["masks"].as_array().unwrap().len(), 1);
        let mut disabled = oval("m2");
        disabled["enabled"] = Value::Bool(false);
        assert!(!mask_bag_add(&mut d, "masks", &disabled, 100.0, 100.0));
    }

    #[test]
    fn mask_bag_update_replaces_in_place_and_guards_missing() {
        let mut d = json!({});
        assert!(mask_bag_add(&mut d, "masks", &oval("m1"), 100.0, 100.0));
        let mut moved = oval("m1");
        moved["centerX"] = json!(25.0);
        assert!(mask_bag_update(&mut d, "masks", "m1", &moved, 100.0, 100.0));
        let arr = d["masks"]["masks"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["x"].as_f64().unwrap(), 0.25);
        // Unknown id must not silently insert.
        assert!(!mask_bag_update(
            &mut d,
            "masks",
            "nope",
            &oval("nope"),
            100.0,
            100.0
        ));
        assert_eq!(d["masks"]["masks"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn mask_bag_remove_drops_only_the_named_entry() {
        let mut d = json!({});
        assert!(mask_bag_add(&mut d, "masks", &oval("m1"), 100.0, 100.0));
        assert!(mask_bag_add(&mut d, "masks", &oval("m2"), 100.0, 100.0));
        assert!(mask_bag_remove(&mut d, "masks", "m1"));
        let arr = d["masks"]["masks"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], "m2");
        assert!(!mask_bag_remove(&mut d, "masks", "m1"));
    }

    #[test]
    fn matte_entries_pass_through_and_keep_their_contract() {
        let matte = json!({
            "id": "roto-m1",
            "type": "matte",
            "matteSetId": "set-a",
            "matteVersion": 4,
            "matteTimeDomain": "source",
            "matteWidth": 256,
            "matteHeight": 144,
            "matteFormat": "r8",
            "matteAlpha": "coverage",
            "missingMatte": "fail",
            "combine": "lighten",
            "opacity": 1.0,
            "inverted": false,
            "points": []
        });
        let out = canonicalize_mask(&matte, 1920.0, 1080.0).expect("matte entry");
        assert_eq!(out["matteSetId"], "set-a");
        assert_eq!(out["matteVersion"], 4);
        assert_eq!(out["matteTimeDomain"], "source");
        assert_eq!(out["matteWidth"], 256);
        assert_eq!(out["combine"], "lighten");
    }

    #[test]
    fn editor_matte_masks_keep_source_fields_and_combine() {
        let editor = json!({
            "enabled": true,
            "id": "m-matte",
            "type": "rectangle",
            "x": 0.0,
            "y": 0.0,
            "width": 10.0,
            "height": 10.0,
            "opacity": 100,
            "combine": "subtract",
            "matteSetId": "set-b",
            "matteWidth": 64,
            "matteHeight": 48,
            "matteFormat": "r8",
            "matteAlpha": "inverted",
            "missingMatte": "transparent"
        });
        let out = canonicalize_mask(&editor, 100.0, 100.0).expect("mask");
        assert_eq!(out["combine"], "subtract");
        assert_eq!(out["matteSetId"], "set-b");
        assert_eq!(out["matteWidth"], 64);
        assert_eq!(out["matteAlpha"], "inverted");
        assert_eq!(out["missingMatte"], "transparent");
    }
}
