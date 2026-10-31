//! Canonicalization of editor-authored matte masks.
//!
//! A matte-backed mask carries no geometry: its coverage comes from a staged
//! matte set referenced by stable id. The editor Mask model always carries
//! `enabled: true`, so this arm has to exist — dropping the entry would make an
//! intelligent-selection mask vanish on the native path while the browser kept
//! painting it.
//!
//! Units match [`crate::masks`]: `feather` and `expansion` are fractions of the
//! element width, and the native evaluator consumes both for matte entries
//! (raster refinement, `ner_mask_intel::refine`).

use serde_json::{Map, Value};

/// Matte-source contract keys. Geometry entries never carry them; matte entries
/// carry them verbatim (never recomputed from geometry units).
pub const MATTE_CONTRACT_KEYS: &[&str] = &[
    "matteSetId",
    "matteAssetId",
    "mattePtsUs",
    "matteTimeDomain",
    "matteVersion",
    "matteWidth",
    "matteHeight",
    "matteFormat",
    "matteAlpha",
    "missingMatte",
];

/// Copy the matte contract from an editor entry into the canonical output.
pub fn copy_matte_contract(src: &Value, out: &mut Map<String, Value>) {
    for key in MATTE_CONTRACT_KEYS {
        if let Some(value) = src.get(*key) {
            out.insert((*key).to_string(), value.clone());
        }
    }
}

/// True when the entry references a matte set it can actually resolve.
pub fn has_matte_set(mask: &Value) -> bool {
    ["matteSetId", "matteSet"]
        .iter()
        .filter_map(|key| mask.get(*key).and_then(Value::as_str))
        .any(|id| !id.is_empty())
}

/// Fill the canonical fields a matte entry needs. Returns `false` when the
/// entry references nothing: an unresolvable matte mask is not a mask, and
/// silently degrading it to an empty geometry mask would hide the mistake.
pub fn fill_matte_canonical(
    out: &mut Map<String, Value>,
    mask: &Value,
    elem_w: f64,
    expansion_px: f64,
) -> bool {
    if !has_matte_set(mask) {
        return false;
    }
    copy_matte_contract(mask, out);
    // Placeholder geometry: sampled by neither backend (coverage comes from the
    // frame), but the canonical shape stays complete and matches the staged
    // entries the rotoscope writes.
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
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::masks::canonicalize_mask;
    use serde_json::json;

    fn editor_matte(extra: Value) -> Value {
        let mut m = json!({
            "enabled": true,
            "id": "m-sel",
            "type": "matte",
            "opacity": 100,
            "feather": 0,
            "combine": "lighten",
            "matteSetId": "select-1",
            "matteVersion": 2,
            "matteTimeDomain": "source",
            "matteWidth": 512,
            "matteHeight": 288,
            "matteFormat": "r8",
            "matteAlpha": "coverage",
            "missingMatte": "fail",
        });
        for (key, value) in extra.as_object().unwrap() {
            m[key] = value.clone();
        }
        m
    }

    #[test]
    fn an_enabled_editor_matte_mask_survives_canonicalization() {
        let out = canonicalize_mask(&editor_matte(json!({})), 1920.0, 1080.0)
            .expect("matte mask must not be dropped");
        assert_eq!(out["type"], "matte");
        assert_eq!(out["matteSetId"], "select-1");
        assert_eq!(out["matteVersion"], 2);
        assert_eq!(out["matteWidth"], 512);
        assert_eq!(out["matteTimeDomain"], "source");
        assert_eq!(out["combine"], "lighten");
        assert_eq!(out["opacity"].as_f64().unwrap(), 1.0);
        assert_eq!(out["x"].as_f64().unwrap(), 0.5);
        assert_eq!(out["width"].as_f64().unwrap(), 0.0);
    }

    #[test]
    fn feather_and_expansion_become_element_fractions_for_matte_masks() {
        // The same two controls the geometry masks use, because the native
        // raster refinement reads exactly these canonical names.
        let out = canonicalize_mask(
            &editor_matte(json!({"feather": 48, "expansion": 24})),
            1920.0,
            1080.0,
        )
        .expect("matte mask");
        assert!((out["feather"].as_f64().unwrap() - 0.025).abs() < 1e-9);
        assert!((out["expansion"].as_f64().unwrap() - 0.0125).abs() < 1e-9);
    }

    #[test]
    fn negative_expansion_survives_as_the_authored_direction() {
        let out = canonicalize_mask(&editor_matte(json!({"expansion": -12})), 1920.0, 1080.0)
            .expect("matte mask");
        assert!((out["expansion"].as_f64().unwrap() + 0.00625).abs() < 1e-9);
    }

    #[test]
    fn a_matte_mask_referencing_nothing_is_rejected_not_degraded() {
        let without_set = json!({"enabled": true, "type": "matte", "opacity": 100});
        assert!(canonicalize_mask(&without_set, 1920.0, 1080.0).is_none());
        let empty_set = editor_matte(json!({"matteSetId": ""}));
        assert!(canonicalize_mask(&empty_set, 1920.0, 1080.0).is_none());
    }

    #[test]
    fn a_disabled_matte_mask_is_dropped_like_every_other_mask() {
        let off = json!({"enabled": false, "type": "matte", "matteSetId": "select-1"});
        assert!(canonicalize_mask(&off, 1920.0, 1080.0).is_none());
    }

    #[test]
    fn canonical_matte_entries_still_pass_through_untouched() {        // The staged rotoscope shape: no `enabled`, neutral geometry.
        let staged = json!({
            "id": "matte-set-a",
            "type": "matte",
            "combine": "lighten",
            "opacity": 1,
            "feather": 0,
            "x": 0.5,
            "y": 0.5,
            "width": 0,
            "height": 0,
            "points": [],
            "matteSetId": "set-a",
            "matteVersion": 4,
            "matteTimeDomain": "source",
            "matteWidth": 256,
            "matteHeight": 144,
            "matteFormat": "r8",
            "matteAlpha": "coverage",
            "missingMatte": "fail",
        });
        let out = canonicalize_mask(&staged, 1920.0, 1080.0).expect("staged entry");
        assert_eq!(out, staged);
    }

    /// The export snapshot is built by `mask-canonicalize.ts` and consumed here,
    /// so the two canonicalizers must produce the same object for the same
    /// input. This golden is the TS test
    /// `the native canonicalizer keeps the same entry`, byte for byte.
    #[test]
    fn the_typescript_canonicalizer_produces_the_same_entry() {
        let out = canonicalize_mask(
            &editor_matte(json!({"feather": 48, "expansion": 24})),
            1920.0,
            1080.0,
        )
        .expect("matte mask");
        assert_eq!(
            out,
            json!({
                "id": "m-sel",
                "enabled": true,
                "type": "matte",
                "x": 0.5,
                "y": 0.5,
                "width": 0.0,
                "height": 0.0,
                "rotation": 0.0,
                "cornerRadius": 0.0,
                "feather": 0.025,
                "expansion": 0.0125,
                "opacity": 1.0,
                "inverted": false,
                "combine": "lighten",
                "matteSetId": "select-1",
                "matteVersion": 2,
                "matteTimeDomain": "source",
                "matteWidth": 512,
                "matteHeight": 288,
                "matteFormat": "r8",
                "matteAlpha": "coverage",
                "missingMatte": "fail",
                "points": []
            })
        );
    }
}
