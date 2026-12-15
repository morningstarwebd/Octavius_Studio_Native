use ner_snapshot::Clip;

use super::*;
use crate::types::*;

/// Parse `details.words[]` plus parallel per-word override maps into canonical
/// `WordData`. When `details.words[]` is absent we fall back to splitting the
/// plain text string (each word gets no per-word overrides).
pub fn parse_word_data(clip: &Clip) -> Vec<WordData> {
    let details = &clip.details;

    let raw_words: Vec<WordData> = details
        .get("words")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|w| {
                    let text = w.get("word").and_then(|v| v.as_str())?.to_string();
                    Some(WordData {
                        text,
                        start_ms: w.get("start").and_then(|v| v.as_f64()),
                        end_ms: w.get("end").and_then(|v| v.as_f64()),
                        is_keyword: w
                            .get("is_keyword")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false),
                        is_power: w.get("is_power").and_then(|v| v.as_bool()).unwrap_or(false),
                        color: w
                            .get("color")
                            .and_then(|v| v.as_str())
                            .or_else(|| w.get("fillColor").and_then(|v| v.as_str()))
                            .map(|s| s.to_string()),
                        opacity: None,
                        font_size: None,
                        font_weight: w
                            .get("fontWeight")
                            .and_then(crate::text_render_ir::parse_font_weight_value),
                        font_family: None,
                        background_color: None,
                        background_opacity: None,
                        font_style: w
                            .get("fontStyle")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string()),
                        decoration: None,
                        letter_spacing: None,
                        word_spacing: None,
                        text_transform: None,
                        text_align: None,
                        offset_x: None,
                        offset_y: None,
                        rotation: None,
                        scale: None,
                        blur: None,
                        shadow: None,
                        glow: None,
                        stroke: None,
                        outline: None,
                        gradient: None,
                        word_box: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    // Fallback: when no `words` array exists, split plain text. Maps below apply
    // to this list too (index-keyed).
    let result = if raw_words.is_empty() {
        let text = clip
            .details
            .get("text")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        text.split_whitespace()
            .map(|t| WordData {
                text: t.to_string(),
                start_ms: None,
                end_ms: None,
                is_keyword: false,
                is_power: false,
                color: None,
                opacity: None,
                font_size: None,
                font_weight: None,
                font_family: None,
                background_color: None,
                background_opacity: None,
                font_style: None,
                decoration: None,
                letter_spacing: None,
                word_spacing: None,
                text_transform: None,
                text_align: None,
                offset_x: None,
                offset_y: None,
                rotation: None,
                scale: None,
                blur: None,
                shadow: None,
                glow: None,
                stroke: None,
                outline: None,
                gradient: None,
                word_box: None,
            })
            .collect()
    } else {
        raw_words
    };

    // Apply per-word override maps keyed by index.
    let mut result = result;
    let get_str_map = |key: &str| -> Vec<(usize, String)> {
        details
            .get(key)
            .and_then(|v| v.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| {
                        k.parse::<usize>()
                            .ok()
                            .zip(v.as_str().map(|s| s.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    let get_f64_map = |key: &str| -> Vec<(usize, f64)> {
        details
            .get(key)
            .and_then(|v| v.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| k.parse::<usize>().ok().zip(v.as_f64()))
                    .collect()
            })
            .unwrap_or_default()
    };
    let get_value_map = |key: &str| -> Vec<(usize, serde_json::Value)> {
        details
            .get(key)
            .and_then(|v| v.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| k.parse::<usize>().ok().map(|i| (i, v.clone())))
                    .collect()
            })
            .unwrap_or_default()
    };
    // Weights arrive as numbers OR CSS keywords ("bold", "semibold") from the
    // per-word maps; numeric-only parsing dropped the keywords.
    let get_weight_map = |key: &str| -> Vec<(usize, f64)> {
        details
            .get(key)
            .and_then(|v| v.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, v)| {
                        k.parse::<usize>()
                            .ok()
                            .zip(crate::text_render_ir::parse_font_weight_value(v))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };

    let word_colors = get_str_map("wordColors");
    let word_opacities = get_f64_map("wordOpacities");
    let word_sizes = get_f64_map("wordSizes");
    let word_weights = get_weight_map("wordWeights");
    let word_families = get_str_map("wordFontFamilies");
    let word_backgrounds = get_str_map("wordBackgrounds");
    let word_background_opacities = get_f64_map("wordBackgroundOpacities");

    // ── Extended per-word override maps (§3c) ──────────────────────────────
    let word_font_styles = get_str_map("wordFontStyles");
    let word_decorations = get_str_map("wordDecorations");
    let word_letter_spacings = get_f64_map("wordLetterSpacings");
    let word_word_spacings = get_f64_map("wordWordSpacings");
    let word_text_transforms = get_str_map("wordTextTransforms");
    let word_text_aligns = get_str_map("wordTextAligns");
    let word_xs = get_f64_map("wordXs");
    let word_ys = get_f64_map("wordYs");
    let word_rotations = get_f64_map("wordRotations");
    let word_scales = get_f64_map("wordScales");
    let word_blur_amounts = get_f64_map("wordBlurAmount");
    let word_boxes = get_value_map("wordBoxes");
    let word_shadows = get_value_map("wordShadows");
    let word_glows = get_value_map("wordGlows");
    let word_strokes = get_value_map("wordStrokes");
    let word_outlines = get_value_map("wordOutlines");
    let word_gradients = get_value_map("wordGradients");

    // Per-word effect values arrive as LAYER ARRAYS from the subtitle panel
    // (Record<number, Layer[]>); the legacy object form is also accepted.
    // Multi-layer per-word overrides render their first eligible layer —
    // layers with explicit `enabled: false` are skipped, a missing `enabled`
    // retains the layer (TXT-013/D1, matching the single-slot WordLayout
    // fields).
    #[allow(clippy::borrowed_box)]
    fn first_layer_obj(
        v: &serde_json::Value,
    ) -> Option<&serde_json::Map<String, serde_json::Value>> {
        let explicitly_disabled =
            |o: &serde_json::Map<String, serde_json::Value>| {
                matches!(o.get("enabled").and_then(|e| e.as_bool()), Some(false))
            };
        if let Some(o) = v.as_object() {
            if explicitly_disabled(o) {
                None
            } else {
                Some(o)
            }
        } else {
            v.as_array().and_then(|a| {
                a.iter()
                    .filter_map(|e| e.as_object())
                    .find(|o| !explicitly_disabled(o))
            })
        }
    }

    // Apply maps by original index.
    for (i, w) in result.iter_mut().enumerate() {
        if let Some((_, v)) = word_colors.iter().find(|(idx, _)| *idx == i) {
            w.color = Some(v.clone());
        }
        if let Some((_, v)) = word_opacities.iter().find(|(idx, _)| *idx == i) {
            w.opacity = Some(*v);
        }
        if let Some((_, v)) = word_sizes.iter().find(|(idx, _)| *idx == i) {
            w.font_size = Some(*v);
        }
        if let Some((_, v)) = word_weights.iter().find(|(idx, _)| *idx == i) {
            w.font_weight = Some(*v);
        }
        if let Some((_, v)) = word_families.iter().find(|(idx, _)| *idx == i) {
            w.font_family = Some(v.clone());
        }
        if let Some((_, v)) = word_backgrounds.iter().find(|(idx, _)| *idx == i) {
            w.background_color = Some(v.clone());
        }
        if let Some((_, v)) = word_background_opacities.iter().find(|(idx, _)| *idx == i) {
            w.background_opacity = Some(*v);
        }
        if let Some((_, v)) = word_font_styles.iter().find(|(idx, _)| *idx == i) {
            w.font_style = Some(v.clone());
        }
        if let Some((_, v)) = word_decorations.iter().find(|(idx, _)| *idx == i) {
            w.decoration = Some(v.clone());
        }
        if let Some((_, v)) = word_letter_spacings.iter().find(|(idx, _)| *idx == i) {
            w.letter_spacing = Some(*v);
        }
        if let Some((_, v)) = word_word_spacings.iter().find(|(idx, _)| *idx == i) {
            w.word_spacing = Some(*v);
        }
        if let Some((_, v)) = word_text_transforms.iter().find(|(idx, _)| *idx == i) {
            w.text_transform = Some(v.clone());
        }
        if let Some((_, v)) = word_text_aligns.iter().find(|(idx, _)| *idx == i) {
            w.text_align = Some(v.clone());
        }
        if let Some((_, v)) = word_xs.iter().find(|(idx, _)| *idx == i) {
            w.offset_x = Some(*v);
        }
        if let Some((_, v)) = word_ys.iter().find(|(idx, _)| *idx == i) {
            w.offset_y = Some(*v);
        }
        if let Some((_, v)) = word_rotations.iter().find(|(idx, _)| *idx == i) {
            w.rotation = Some(*v);
        }
        if let Some((_, v)) = word_scales.iter().find(|(idx, _)| *idx == i) {
            w.scale = Some(*v);
        }
        if let Some((_, v)) = word_blur_amounts.iter().find(|(idx, _)| *idx == i) {
            w.blur = Some(*v);
        }
        if let Some((_, v)) = word_boxes.iter().find(|(idx, _)| *idx == i) {
            w.word_box = Some(v.clone());
        }
        if let Some((_, v)) = word_shadows.iter().find(|(idx, _)| *idx == i) {
            // The editor writes per-word effects as LAYER ARRAYS
            // (subtitle-edit-panel -> wordShadows: Record<number, Layer[]>);
            // a bare object is the legacy form. Accept both.
            w.shadow = first_layer_obj(v).map(|o| BoxShadow {
                x: o.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                y: o.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                blur: o.get("blur").and_then(|v| v.as_f64()).unwrap_or(0.0),
                color: parse_css_color(
                    o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000"),
                ),
            });
        }
        if let Some((_, v)) = word_glows.iter().find(|(idx, _)| *idx == i) {
            // Layer-array or object; radius follows the Preview caption DOM
            // (caption-word-renderer.tsx:533-544): clamped to 14 before
            // intensity, then spread widens the shared radius. The renderer
            // derives the ×0.4 second pass from this entry (dual-stack).
            w.glow = first_layer_obj(v).map(|o| Glow {
                amount: o.get("opacity").and_then(|v| v.as_f64()).unwrap_or(1.0),
                radius: o
                    .get("blur")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(18.0)
                    .min(14.0)
                    * o.get("intensity")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0)
                        .max(0.0)
                    + o.get("spread")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                        .max(0.0),
                color: parse_css_color(
                    o.get("color").and_then(|v| v.as_str()).unwrap_or("#ffffff"),
                ),
            });
        }
        if let Some((_, v)) = word_strokes.iter().find(|(idx, _)| *idx == i) {
            w.stroke = first_layer_obj(v).map(|o| Stroke {
                width: o.get("width").and_then(|v| v.as_f64()).unwrap_or(1.0),
                color: parse_css_color(
                    o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000"),
                ),
            });
        }
        if let Some((_, v)) = word_outlines.iter().find(|(idx, _)| *idx == i) {
            w.outline = first_layer_obj(v).map(|o| Stroke {
                width: o.get("width").and_then(|v| v.as_f64()).unwrap_or(1.0),
                color: parse_css_color(
                    o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000"),
                ),
            });
        }
        if let Some((_, v)) = word_gradients.iter().find(|(idx, _)| *idx == i) {
            w.gradient = v.as_object().map(|o| {
                let stops = o
                    .get("stops")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|s| {
                                let pos = s.get("position").and_then(|v| v.as_f64())?;
                                let col = parse_css_color(
                                    s.get("color").and_then(|v| v.as_str()).unwrap_or("#ffffff"),
                                );
                                Some((pos, col))
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_else(|| {
                        vec![
                            (
                                0.0,
                                parse_css_color(
                                    o.get("colorA")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("#ffffff"),
                                ),
                            ),
                            (
                                1.0,
                                parse_css_color(
                                    o.get("colorB")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("#c4b5fd"),
                                ),
                            ),
                        ]
                    });
                TextGradient {
                    kind: o
                        .get("type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("linear")
                        .to_string(),
                    angle: o.get("angle").and_then(|v| v.as_f64()).unwrap_or(90.0),
                    stops,
                }
            });
        }
    }

    result
}
