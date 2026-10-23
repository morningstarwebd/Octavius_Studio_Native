use ner_snapshot::Clip;

use crate::types::*;

pub fn evaluate_masks(clip: &Clip) -> Vec<Mask> {
    parse_mask_bag(clip.details.get("masks"))
}

/// Parse a canonical mask bag (`{ masks: [...] }` — the ClipMasks schema used
/// by both clip-level opacity masks and per-effect `effectMasks`). Shared by
/// the opacity-mask evaluator and the effect-mask evaluator so the geometry,
/// feather, expansion, inversion and multi-mask semantics stay identical.
pub fn parse_mask_bag(value: Option<&serde_json::Value>) -> Vec<Mask> {
    let masks_obj = match value.and_then(|v| v.as_object()) {
        Some(obj) => obj,
        None => return Vec::new(),
    };
    let mask_list = match masks_obj.get("masks").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => return Vec::new(),
    };

    let mut result = Vec::new();
    for m in mask_list {
        // Disabled masks are skipped — matches the preview (`getMaskStyle`
        // returns {} for `enabled === false`).
        if m.get("enabled").and_then(|v| v.as_bool()) == Some(false) {
            continue;
        }
        let mask_type_str = match m.get("type").and_then(|v| v.as_str()) {
            Some(t) => t,
            None => continue,
        };
        let mask_shape = match mask_type_str {
            "oval" | "ellipse" => MaskShape::Oval,
            "rectangle" | "rect" => MaskShape::Rectangle,
            "custom" | "polygon" => MaskShape::Custom,
            _ => continue,
        };
        let points: Vec<(f64, f64)> = m
            .get("points")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|p| {
                        let x = p.get("x").and_then(|v| v.as_f64())?;
                        let y = p.get("y").and_then(|v| v.as_f64())?;
                        Some((x, y))
                    })
                    .collect()
            })
            .unwrap_or_default();
        result.push(Mask {
            mask_type: mask_shape,
            x: m.get("x").and_then(|v| v.as_f64()).unwrap_or(0.5),
            y: m.get("y").and_then(|v| v.as_f64()).unwrap_or(0.5),
            width: m.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0),
            height: m.get("height").and_then(|v| v.as_f64()).unwrap_or(0.0),
            rotation: m.get("rotation").and_then(|v| v.as_f64()).unwrap_or(0.0),
            inverted: m.get("inverted").and_then(|v| v.as_bool()).unwrap_or(false),
            feather_norm: m.get("feather").and_then(|v| v.as_f64()).unwrap_or(0.0),
            corner_radius: m
                .get("cornerRadius")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0),
            opacity: m.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0),
            // Pen/polygon expansion as a fraction of the element width. Absent
            // (legacy fixtures / oval/rect, whose expansion is pre-applied into
            // their geometry) means 0.
            expansion_norm: m.get("expansion").and_then(|v| v.as_f64()).unwrap_or(0.0),
            points,
        });
    }
    result
}
