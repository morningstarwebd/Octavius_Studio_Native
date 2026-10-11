use std::collections::HashMap;

use ner_protocol::snapshot::TimeRange;
use ner_snapshot::Clip;

use super::animation_eval::{self, AnimationConfig, GalleryAnimation};
use super::types::*;
use super::word_animation;
use super::word_resolve;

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
    // Multi-layer per-word overrides render their first layer (matching the
    // single-slot WordLayout fields).
    #[allow(clippy::borrowed_box)]
    fn first_layer_obj(
        v: &serde_json::Value,
    ) -> Option<&serde_json::Map<String, serde_json::Value>> {
        if let Some(o) = v.as_object() {
            Some(o)
        } else {
            v.as_array()
                .and_then(|a| a.first())
                .and_then(|e| e.as_object())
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

/// Parse the 13 Phase 6 typography style properties from `clip.details`.
pub fn parse_typography_style(clip: &Clip, canvas_width: f64) -> TypographyStyle {
    // Single-source: all `clip.details` resolution now lives in
    // `build_text_render_ir`; this is a thin mapper over the IR.
    let ir = crate::text_render_ir::build_text_render_ir(clip);
    crate::text_render_ir::ir_to_typography_style(&ir, canvas_width)
}

/// Resolve a per-word box model (§3b). Per-word overrides (from the `wordBoxes`
/// map or object-form `wordBackgrounds` map) win; clip-level `box*` keys fill the
/// remaining fields. All keys are `box*`-prefixed in both sources — the editor
/// stores per-word box objects with the same key names as the clip-level keys.
pub(crate) fn resolve_word_box(
    details: &HashMap<String, serde_json::Value>,
    index: usize,
    bg_fallback: (Option<&str>, f64),
) -> Option<WordBox> {
    let per_word = details
        .get("wordBoxes")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get(&index.to_string()))
        .and_then(|v| v.as_object())
        .or_else(|| {
            details
                .get("wordBackgrounds")
                .and_then(|v| v.as_object())
                .and_then(|o| o.get(&index.to_string()))
                .and_then(|v| v.as_object())
        });

    // The editor sends box properties under snake_case keys (box_color,
    // box_opacity, box_background_enabled, box_border_width, box_padding_y,
    // box_radius_tl, ...). We used to read only the camelCase variants
    // (boxColor, boxOpacity, ...), so every snake_case box field was silently
    // dropped — canonical backgroundColor/opacity/radius/padding all came out
    // defaulted even though the box was clearly configured in the snapshot.
    // Try every candidate key (per-word object first, then clip-level
    // details) so both conventions resolve to the same WordBox.
    let get_bool = |o: Option<&serde_json::Map<String, serde_json::Value>>,
                    keys: &[&str],
                    def: bool|
     -> bool {
        for k in keys {
            if let Some(v) = o.and_then(|o| o.get(*k)).and_then(|v| v.as_bool()) {
                return v;
            }
            if let Some(v) = details.get(*k).and_then(|v| v.as_bool()) {
                return v;
            }
        }
        def
    };
    let get_str = |o: Option<&serde_json::Map<String, serde_json::Value>>,
                   keys: &[&str],
                   def: &str|
     -> String {
        for k in keys {
            if let Some(v) = o.and_then(|o| o.get(*k)).and_then(|v| v.as_str()) {
                return v.to_string();
            }
            if let Some(v) = details.get(*k).and_then(|v| v.as_str()) {
                return v.to_string();
            }
        }
        def.to_string()
    };
    let get_f64 =
        |o: Option<&serde_json::Map<String, serde_json::Value>>, keys: &[&str], def: f64| -> f64 {
            for k in keys {
                if let Some(v) = o.and_then(|o| o.get(*k)).and_then(|v| v.as_f64()) {
                    return v;
                }
                if let Some(v) = details.get(*k).and_then(|v| v.as_f64()) {
                    return v;
                }
            }
            def
        };

    let enabled = if per_word.is_some() {
        // Explicit per-word box entry drives its own enable flag (default on).
        get_bool(
            per_word,
            &["boxBackgroundEnabled", "box_background_enabled"],
            true,
        )
    } else {
        // Clip-level: same authority as the IR (`box_background_visible`) —
        // the flag or a non-transparent legacy `backgroundColor`, NEVER the
        // presence of a color value. The old `|| bg_fallback.0.is_some()`
        // resurrected removed backgrounds from leftover boxColor keys.
        let clip_flag = details
            .get("boxBackgroundEnabled")
            .and_then(|v| v.as_bool())
            .or_else(|| {
                details
                    .get("box_background_enabled")
                    .and_then(|v| v.as_bool())
            });
        let legacy_bg = details.get("backgroundColor").and_then(|v| v.as_str());
        crate::text_render_ir::box_background_visible_from(clip_flag, legacy_bg)
    };

    if !enabled {
        return None;
    }

    let radius_linked = get_bool(per_word, &["boxRadiusLinked", "box_radius_linked"], true);
    // When radius is unlinked the shared radius is ignored; only explicit
    // per-corner values apply (Preview: borderRadiusCss = "0px").
    let radius = if radius_linked {
        get_f64(per_word, &["boxRadius", "box_radius"], f64::NAN)
    } else {
        f64::NAN
    };
    let corner = |o: Option<&serde_json::Map<String, serde_json::Value>>, keys: &[&str]| -> f64 {
        let v = get_f64(o, keys, f64::NAN);
        if v.is_finite() {
            v
        } else if radius.is_finite() {
            radius
        } else {
            // Editor fallback for a corner with NO explicit value and NO shared
            // boxRadius: Preview resolves `details.boxRadiusX ?? details.boxRadius ?? 8`
            // everywhere (styles.ts:286-290, preview-evaluation.ts:295-299,
            // text-feature.ts:141-145, caption-word-renderer.tsx:723-726). The
            // old 0.0 fallback rendered square corners (radius=(120,0,0,120) in
            // the export trace) where Preview showed the 8px default roundness.
            8.0
        }
    };

    let color_str = get_str(
        per_word,
        &["boxColor", "box_color"],
        bg_fallback.0.unwrap_or("#000000"),
    );
    let mut opacity = {
        let o = get_f64(per_word, &["boxOpacity", "box_opacity"], f64::NAN);
        if o.is_finite() {
            o
        } else if bg_fallback.0.is_some() && bg_fallback.1 > 0.0 {
            // Legacy `backgroundColor` carried an explicit alpha in `bg_fallback.1`.
            bg_fallback.1
        } else {
            // An enabled box (boxColor or legacy backgroundColor) with no explicit
            // opacity is visible by default — matching the editor UI (boxOpacity
            // defaults to 0.8) and the TextRenderIR contract. The old NaN→0.0
            // fallback (via `background_opacity`) made the box silently invisible
            // in real exports even though padding/radius/shadow all propagated.
            0.8
        }
    };

    // boxStyle = box fill type ("solid" | "gradient" | "glass"; Preview
    // default "solid"). "glass" paints a translucent white pill (opacity x
    // 0.15) with a forced backdrop blur, matching the caption templates.
    let fill_type = get_str(per_word, &["boxStyle", "box_style"], "solid");
    let glass = fill_type == "glass";
    let mut color = parse_css_color(&color_str);
    if glass {
        color = [255, 255, 255, 255];
        opacity *= 0.15;
    }

    let border = {
        let bw = get_f64(per_word, &["boxBorderWidth", "box_border_width"], 0.0);
        (bw > 0.0).then(|| Border {
            width: bw,
            color: parse_css_color(&get_str(
                per_word,
                &["boxBorderColor", "box_border_color"],
                "#ffffff",
            )),
        })
    };

    let shadow = {
        let v = per_word
            .and_then(|o| o.get("boxShadow2").cloned())
            .or_else(|| details.get("boxShadow2").cloned())
            .or_else(|| per_word.and_then(|o| o.get("box_shadow2").cloned()))
            .or_else(|| details.get("box_shadow2").cloned());
        v.and_then(|v| {
            v.as_object().and_then(|o| {
                // Honor the editor's boxShadow2.enabled flag (Background >
                // Shadow switch); disabled must mean no shadow, mirroring the
                // TextRenderIR resolve_box gate.
                let enabled = o.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true);
                enabled.then(|| BoxShadow {
                    x: o.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    y: o.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    blur: o.get("blur").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    color: parse_css_color(
                        o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000"),
                    ),
                })
            })
        })
    };

    let gradient = {
        // "gradient" boxStyle activates the box gradient — mirroring the
        // Preview gradientOn check EXACTLY: Preview paints the gradient only
        // when the Fill dropdown says "gradient" (and colors exist). The old
        // code ALSO activated on the mere presence of boxGradientType /
        // boxGradientColorA keys, so stale keys left behind by the editor's
        // "Reset to defaults" (which writes gradient defaults while setting
        // boxStyle back to "solid") resurrected a gradient in exports that
        // neither the panel nor the preview showed.
        let colors_present = per_word
            .map(|o| o.contains_key("boxGradientColorA") || o.contains_key("boxGradientColorB"))
            .unwrap_or(false)
            || details.contains_key("boxGradientColorA")
            || details.contains_key("boxGradientColorB")
            || per_word
                .map(|o| {
                    o.contains_key("box_gradient_color_a") || o.contains_key("box_gradient_color_b")
                })
                .unwrap_or(false)
            || details.contains_key("box_gradient_color_a")
            || details.contains_key("box_gradient_color_b");
        let has_gradient = fill_type == "gradient" && colors_present;
        if !has_gradient {
            None
        } else {
            Some(BoxGradient {
                kind: get_str(
                    per_word,
                    &["boxGradientType", "box_gradient_type"],
                    "linear",
                ),
                angle: get_f64(per_word, &["boxGradientAngle", "box_gradient_angle"], 90.0),
                color_a: get_str(
                    per_word,
                    &["boxGradientColorA", "box_gradient_color_a"],
                    "#000000",
                ),
                color_b: get_str(
                    per_word,
                    &["boxGradientColorB", "box_gradient_color_b"],
                    "#000000",
                ),
            })
        }
    };

    // Legacy keys consumed as fallbacks so older clips resolve identically to
    // Preview: containerPaddingX/Y = flat box padding when the per-word
    // boxPaddingX/Y fields are absent; backdropBlur = box blur.
    let blur = {
        let b = get_f64(per_word, &["boxBlur", "box_blur"], f64::NAN);
        if b.is_finite() {
            b
        } else {
            get_f64(None, &["backdropBlur"], 0.0)
        }
    };
    // Padding DEFAULTS are path-specific in Preview:
    //   • per-word background span: `${boxPaddingY ?? 4}px ${boxPaddingX ?? 8}px`
    //     (caption-word-renderer.tsx:749)
    //   • clip-level text box: 16px / 16px (styles.ts:293-294)
    // The old `?? 0` default rendered a zero-padding box wherever the editor
    // had never written an explicit value — visibly "padding not working".
    let (default_pad_x, default_pad_y) = if per_word.is_some() {
        (8.0, 4.0)
    } else if details.contains_key("wordBehavior") {
        // Caption container defaults (caption-word-renderer.tsx:896-897).
        (16.0, 8.0)
    } else {
        // Plain text item defaults (styles.ts:284-285).
        (16.0, 16.0)
    };
    let pad_x = get_f64(per_word, &["boxPaddingX", "box_padding_x"], f64::NAN);
    let pad_y = get_f64(per_word, &["boxPaddingY", "box_padding_y"], f64::NAN);
    let padding_x = if pad_x.is_finite() {
        pad_x
    } else {
        get_f64(None, &["containerPaddingX"], default_pad_x)
    };
    let padding_y = if pad_y.is_finite() {
        pad_y
    } else {
        get_f64(None, &["containerPaddingY"], default_pad_y)
    };

    Some(WordBox {
        enabled: true,
        color,
        opacity,
        padding_x,
        padding_y,
        radius_tl: corner(per_word, &["boxRadiusTL", "box_radius_tl"]),
        radius_tr: corner(per_word, &["boxRadiusTR", "box_radius_tr"]),
        radius_bl: corner(per_word, &["boxRadiusBL", "box_radius_bl"]),
        radius_br: corner(per_word, &["boxRadiusBR", "box_radius_br"]),
        blur,
        border,
        shadow,
        gradient,
    })
}

/// Recover the family name from a PostScript name ("Pacifico-Regular" →
/// "Pacifico"). Mirrors the runtime loader's inference so weight/style resolved
/// here match the faces actually registered in the font store.
fn infer_font_family_from_postscript(post_script_name: &str) -> String {
    let ps = post_script_name.to_string();
    const STYLE_SUFFIXES: &[&str] = &[
        "extrabolditalic",
        "extralightitalic",
        "ultrabolditalic",
        "ultralightitalic",
        "semibolditalic",
        "semi-bolditalic",
        "demibolditalic",
        "demi-bolditalic",
        "mediumitalic",
        "lightitalic",
        "bolditalic",
        "regularitalic",
        "thinitalic",
        "blackitalic",
        "heavyitalic",
        "extrabold",
        "extralight",
        "ultrabold",
        "ultralight",
        "semibold",
        "semi-bold",
        "demi-bold",
        "demibold",
        "medium",
        "regular",
        "bold",
        "light",
        "thin",
        "black",
        "heavy",
        "book",
        "italic",
    ];
    let lower = ps.to_lowercase();
    for suffix in STYLE_SUFFIXES {
        if let Some(stripped) = lower.strip_suffix(suffix) {
            let family = stripped.trim_end_matches('-').trim();
            if !family.is_empty() {
                return family.to_string();
            }
        }
    }
    ps
}

/// Infer weight (100..900) from a PostScript/family name; unidentifiable → 400.
fn infer_font_weight_from_name(post_script_name: &str, name: &str) -> u16 {
    let combined = format!("{} {}", post_script_name, name).to_lowercase();
    if combined.contains("thin") {
        100
    } else if combined.contains("extralight") || combined.contains("ultralight") {
        200
    } else if combined.contains("light") {
        300
    } else if combined.contains("medium") {
        500
    } else if combined.contains("semibold") || combined.contains("demibold") {
        600
    } else if combined.contains("bold") {
        700
    } else if combined.contains("extrabold") || combined.contains("ultrabold") {
        800
    } else if combined.contains("black") || combined.contains("heavy") {
        900
    } else {
        400
    }
}

/// Infer italic/oblique style from a PostScript/family name.
fn infer_font_style_from_name(post_script_name: &str, name: &str) -> String {
    let combined = format!("{} {}", post_script_name, name).to_lowercase();
    if combined.contains("italic") || combined.contains("oblique") {
        "italic".to_string()
    } else {
        "regular".to_string()
    }
}

/// Resolve the weight/style for a text clip from the font it references in the
/// project. Returns `Some((weight, style))` when a `project.fonts` entry matches
/// the clip's `fontFamily`; `None` otherwise. This is the fallback used when the
/// editor didn't set an explicit `fontWeight`/`fontStyle` but shipped a face
/// whose PostScript name encodes the intended weight/style.
pub fn infer_clip_font(
    project: &ner_snapshot::ProjectState,
    clip: &ner_snapshot::Clip,
) -> Option<(u16, String)> {
    use crate::text_renderer::canonical_family_key;
    let raw = clip.details.get("fontFamily").and_then(|v| v.as_str())?;
    let family = canonical_family_key(raw);
    if family.is_empty() {
        return None;
    }
    let mut matched: Option<(u16, String)> = None;
    let wants_italic = clip
        .details
        .get("fontStyle")
        .and_then(|v| v.as_str())
        .map(|s| s == "italic")
        .unwrap_or(false);
    for f in &project.fonts {
        let fam = canonical_family_key(&infer_font_family_from_postscript(&f.post_script_name));
        if fam != family {
            continue;
        }
        let w = infer_font_weight_from_name(&f.post_script_name, &f.name);
        let st = infer_font_style_from_name(&f.post_script_name, &f.name);
        // Prefer the entry that satisfies an explicit italic request.
        if wants_italic && st == "italic" {
            return Some((w, st));
        }
        matched = Some((w, st));
    }
    matched
}

/// Parse a CSS color `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, or
/// `rgb(r,g,b)` / `rgba(r,g,b,a)`.
pub(crate) fn parse_css_color(hex: &str) -> [u8; 4] {
    let trimmed = hex.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("rgba(") || lower.starts_with("rgb(") {
        let is_alpha = lower.starts_with("rgba(");
        let open = trimmed.find('(').map(|i| i + 1).unwrap_or(0);
        let close = trimmed.rfind(')').unwrap_or(trimmed.len());
        let parts: Vec<f64> = trimmed[open..close]
            .split(',')
            .map(|p| {
                let p = p.trim();
                if let Some(num) = p.strip_suffix('%') {
                    num.trim().parse::<f64>().unwrap_or(0.0) * 255.0 / 100.0
                } else {
                    p.parse::<f64>().unwrap_or(255.0)
                }
            })
            .collect();
        if parts.len() >= 3 {
            let clamp_channel = |v: f64| v.round().clamp(0.0, 255.0) as u8;
            let a = if is_alpha {
                parts
                    .get(3)
                    .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                    .unwrap_or(255)
            } else {
                255
            };
            return [
                clamp_channel(parts[0]),
                clamp_channel(parts[1]),
                clamp_channel(parts[2]),
                a,
            ];
        }
    }
    let hex = hex.trim_start_matches('#');
    let parse_pair = |s: &str| u8::from_str_radix(s, 16).unwrap_or(255);
    match hex.len() {
        3 => [
            parse_pair(&hex[0..1].repeat(2)),
            parse_pair(&hex[1..2].repeat(2)),
            parse_pair(&hex[2..3].repeat(2)),
            255,
        ],
        4 => [
            parse_pair(&hex[0..1].repeat(2)),
            parse_pair(&hex[1..2].repeat(2)),
            parse_pair(&hex[2..3].repeat(2)),
            parse_pair(&hex[3..4].repeat(2)),
        ],
        6 => [
            parse_pair(&hex[0..2]),
            parse_pair(&hex[2..4]),
            parse_pair(&hex[4..6]),
            255,
        ],
        8 => [
            parse_pair(&hex[0..2]),
            parse_pair(&hex[2..4]),
            parse_pair(&hex[4..6]),
            parse_pair(&hex[6..8]),
        ],
        _ => [255, 255, 255, 255],
    }
}

pub fn layout_caption(
    text: &str,
    font_size: f64,
    align: &str,
    canvas_width: f64,
    canvas_height: f64,
) -> Vec<WordLayout> {
    let style = TypographyStyle {
        font_family: "Arial".to_string(),
        font_size,
        font_weight: 400.0,
        color: "#ffffff".to_string(),
        text_align: align.to_string(),
        background_color: None,
        background_opacity: 0.0,
        border_radius: 0.0,
        padding: 0.0,
        box_shadow: None,
        stroke: None,
        text_gradient: None,
        glow: None,
        letter_spacing: f64::NAN,
        line_height: f64::NAN,
        font_style: "normal".to_string(),
        text_transform: "none".to_string(),
        text_decoration: "none".to_string(),
        word_spacing: f64::NAN,
        word_break: "normal".to_string(),
        writing_mode: "horizontal-tb".to_string(),
        max_width: canvas_width * 0.8,
        stroke_layers: Vec::new(),
        glow_layers: Vec::new(),
        shadow_layers: Vec::new(),
        outline_layers: Vec::new(),
        background_gradient: None,
    };
    let measurer = HeuristicTextMeasurer;
    let words = layout_with_style(
        text,
        &style,
        canvas_width,
        canvas_height,
        &empty_clip(),
        &measurer,
        0.0,
        30.0,
    );
    words
}

pub fn layout_caption_with_style(
    text: &str,
    font_size: f64,
    font_weight: f64,
    font_family: &str,
    color: &str,
    align: &str,
    background_color: Option<&str>,
    background_opacity: f64,
    canvas_width: f64,
    canvas_height: f64,
    clip: &Clip,
) -> Vec<WordLayout> {
    let style = TypographyStyle {
        font_family: font_family.to_string(),
        font_size,
        font_weight,
        color: color.to_string(),
        text_align: align.to_string(),
        background_color: background_color.map(|s| s.to_string()),
        background_opacity,
        border_radius: 0.0,
        padding: 0.0,
        box_shadow: None,
        stroke: None,
        text_gradient: None,
        glow: None,
        letter_spacing: f64::NAN,
        line_height: f64::NAN,
        font_style: "normal".to_string(),
        text_transform: "none".to_string(),
        text_decoration: "none".to_string(),
        word_spacing: f64::NAN,
        word_break: "normal".to_string(),
        writing_mode: "horizontal-tb".to_string(),
        max_width: canvas_width * 0.8,
        stroke_layers: Vec::new(),
        glow_layers: Vec::new(),
        shadow_layers: Vec::new(),
        outline_layers: Vec::new(),
        background_gradient: None,
    };
    let measurer = HeuristicTextMeasurer;
    layout_with_style(
        text,
        &style,
        canvas_width,
        canvas_height,
        clip,
        &measurer,
        0.0,
        30.0,
    )
}

/// Core layout output: box-relative words plus per-line metrics. Words are
/// positioned with the layout box's top-left at (0,0); `build_layout` applies
/// the object placement (transform.x/y) and resolves the pivot/bounds/hash.
pub struct LayoutOutput {
    pub words: Vec<WordLayout>,
    pub line_metrics: Vec<LineMetric>,
    pub total_height: f64,
    pub box_width: f64,
}

/// Backwards-compatible wrapper returning only the words.
pub fn layout_with_style(
    text: &str,
    style: &TypographyStyle,
    canvas_width: f64,
    canvas_height: f64,
    clip: &Clip,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
) -> Vec<WordLayout> {
    layout_with_style_full(
        text,
        style,
        canvas_width,
        canvas_height,
        clip,
        measurer,
        time_ms,
        fps,
    )
    .words
}

/// Full layout (TRANSFORM_CONTRACT.md §2/§5): measure into a content-sized
/// box (width = details.width || canvas width, height = total line height),
/// box-relative words, top-aligned (start_y = 0). No vertical centering of
/// the block inside the canvas — the editor preview is the ground truth.
pub fn layout_with_style_full(
    text: &str,
    style: &TypographyStyle,
    canvas_width: f64,
    canvas_height: f64,
    clip: &Clip,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
) -> LayoutOutput {
    let box_width = clip
        .details
        .get("width")
        .and_then(|v| v.as_f64())
        .filter(|w| *w > 0.0)
        .unwrap_or(canvas_width);

    // Determine word list.
    let parsed_words = parse_word_data(clip);
    let word_count = if parsed_words.is_empty() {
        text.split_whitespace().count()
    } else {
        parsed_words.len()
    };

    let font_size = style.font_size;
    let letter_spacing = if style.letter_spacing.is_finite() {
        style.letter_spacing
    } else {
        0.0
    };
    let word_spacing = if style.word_spacing.is_finite() {
        style.word_spacing
    } else {
        0.0
    };
    // Natural inter-word space advance: the width of a space glyph. `word_spacing`
    // is EXTRA spacing on top of this; without the space advance, words render
    // stuck together ("New"+"Text" instead of "New Text"). `text.split_whitespace()`
    // discards the literal space, so we recover its width from the measurer.
    let space_advance = measurer.measure(
        " ",
        style.font_size,
        style.font_weight as u16,
        &style.font_family,
    );

    // Caption clips use TS-parity layout (center coords, lineBreaks, no width-wrap).
    let is_caption = clip.clip_type == ner_snapshot::ClipType::Caption
        || clip
            .details
            .get("wordBehavior")
            .and_then(|v| v.as_object())
            .is_some();

    if is_caption {
        let (words, line_metrics) = layout_caption_ts_parity(
            style,
            box_width,
            canvas_height,
            clip,
            measurer,
            time_ms,
            fps,
            &parsed_words,
            letter_spacing,
            word_spacing,
        );
        let total_height: f64 = line_metrics.iter().map(|m| m.height).sum();
        return LayoutOutput {
            words,
            line_metrics,
            total_height,
            box_width,
        };
    }

    // ── Plain text clips: width-based layout (DOM parity) ──────────────────
    let line_height = measurer.line_height(font_size, style.line_height);
    // Wrap-width parity with the DOM text layer (styles.ts:356): the text div
    // is constrained by `maxWidth: details.maxWidth || details.width || 600`
    // inside a container of `details.width || canvas width`, and wraps at that
    // content width. The old `box_width * 0.8` fallback wrapped at a width the
    // preview never used, so exports re-flowed lines (2 lines in Preview ↔
    // 1 line in export and vice versa).
    let css_max_width = if style.max_width > 0.0 {
        style.max_width
    } else {
        600.0
    };
    // Border-box parity: with the box background enabled the container's
    // padding sits INSIDE its width (the editor's global `box-sizing:
    // border-box` reset), so the wrap width shrinks by the horizontal
    // padding. Precedence matches resolve_word_box's plain-text defaults.
    let box_wrap_inset = {
        let flag = clip
            .details
            .get("boxBackgroundEnabled")
            .and_then(|v| v.as_bool())
            .or_else(|| {
                clip.details
                    .get("box_background_enabled")
                    .and_then(|v| v.as_bool())
            });
        let legacy_bg = clip.details.get("backgroundColor").and_then(|v| v.as_str());
        if crate::text_render_ir::box_background_visible_from(flag, legacy_bg) {
            let pad_x = clip
                .details
                .get("boxPaddingX")
                .and_then(|v| v.as_f64())
                .or_else(|| clip.details.get("box_padding_x").and_then(|v| v.as_f64()))
                .or_else(|| {
                    clip.details
                        .get("containerPaddingX")
                        .and_then(|v| v.as_f64())
                })
                .unwrap_or(16.0);
            2.0 * pad_x.max(0.0)
        } else {
            0.0
        }
    };
    let max_line_width = (css_max_width.min(box_width) - box_wrap_inset).max(0.0);

    struct Item {
        text: String,
        width: f64,
        color: Option<String>,
        opacity: Option<f64>,
        font_size: f64,
        font_weight: f64,
        font_family: String,
        font_style: String,
        background_color: Option<String>,
        background_opacity: Option<f64>,
        start_ms: Option<f64>,
        end_ms: Option<f64>,
        is_keyword: bool,
        is_power: bool,
        decoration: Option<String>,
        text_align: Option<String>,
        offset_x: Option<f64>,
        offset_y: Option<f64>,
        rotation: Option<f64>,
        scale: Option<f64>,
        blur: Option<f64>,
        shadow: Option<BoxShadow>,
        glow: Option<Glow>,
        stroke: Option<Stroke>,
        outline: Option<Stroke>,
        gradient: Option<TextGradient>,
    }

    let mut items: Vec<Item> = Vec::with_capacity(word_count);

    if parsed_words.is_empty() {
        for tok in text.split_whitespace() {
            let transformed = apply_text_transform(tok, &style.text_transform);
            let mut item = Item {
                text: transformed,
                width: 0.0,
                color: None,
                opacity: None,
                font_size: style.font_size,
                font_weight: style.font_weight,
                font_family: style.font_family.clone(),
                font_style: style.font_style.clone(),
                background_color: None,
                background_opacity: None,
                start_ms: None,
                end_ms: None,
                is_keyword: false,
                is_power: false,
                decoration: None,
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
            };
            item.width = measurer.measure_styled(
                &item.text,
                item.font_size,
                item.font_weight as u16,
                &item.font_style,
                &item.font_family,
            ) + letter_spacing * item.text.chars().count() as f64;
            items.push(item);
        }
    } else {
        for w in &parsed_words {
            let transformed = apply_text_transform(
                &w.text,
                w.text_transform.as_deref().unwrap_or(&style.text_transform),
            );
            let f_size = w.font_size.unwrap_or(style.font_size);
            let f_weight = w.font_weight.unwrap_or(style.font_weight);
            let mut item = Item {
                text: transformed,
                width: 0.0,
                color: w.color.clone(),
                opacity: w.opacity,
                font_size: f_size,
                font_weight: f_weight,
                font_family: w
                    .font_family
                    .clone()
                    .unwrap_or_else(|| style.font_family.clone()),
                font_style: w
                    .font_style
                    .clone()
                    .unwrap_or_else(|| style.font_style.clone()),
                background_color: w.background_color.clone(),
                background_opacity: w.background_opacity,
                start_ms: w.start_ms,
                end_ms: w.end_ms,
                is_keyword: w.is_keyword,
                is_power: w.is_power,
                decoration: w.decoration.clone(),
                text_align: w.text_align.clone(),
                offset_x: w.offset_x,
                offset_y: w.offset_y,
                rotation: w.rotation,
                scale: w.scale,
                blur: w.blur,
                shadow: w.shadow,
                glow: w.glow,
                stroke: w.stroke,
                outline: w.outline,
                gradient: w.gradient.clone(),
            };
            item.width = measurer.measure_styled(
                &item.text,
                item.font_size,
                item.font_weight as u16,
                &item.font_style,
                &item.font_family,
            ) + (w.letter_spacing.unwrap_or(letter_spacing))
                * item.text.chars().count() as f64;
            items.push(item);
        }
    }

    // Line wrapping (width-based for plain text).
    let mut lines: Vec<Vec<usize>> = vec![vec![]];
    let mut current_line_width = 0.0;
    for (i, item) in items.iter().enumerate() {
        let gap = if lines.last().unwrap().is_empty() {
            0.0
        } else {
            space_advance + word_spacing
        };
        let item_w = item.width + gap;
        if current_line_width + item_w > max_line_width && !lines.last().unwrap().is_empty() {
            lines.push(vec![]);
            current_line_width = 0.0;
        }
        lines.last_mut().unwrap().push(i);
        current_line_width += item_w;
    }

    let total_height = lines.len() as f64 * line_height;
    // Box top at (0,0) — placement is applied by `build_layout` from the
    // object's transform. The block is never centered inside the canvas.
    let start_y = 0.0;

    let vertical = style.writing_mode.contains("vertical");

    // Unified animation config (gallery `animations.*` + template schema).
    // Parsed once per clip; gallery takes precedence over template.
    let anim_config = AnimationConfig::from_clip(clip);

    // Caption clips resolve per-word color/opacity through the word-behavior
    // modes (parity with the TS headless evaluator). Plain text clips keep the
    // legacy color/opacity contract.
    let is_caption = clip.clip_type == ner_snapshot::ClipType::Caption
        || clip
            .details
            .get("wordBehavior")
            .and_then(|v| v.as_object())
            .is_some();
    let caption_ctx: Option<(
        word_resolve::WordBehavior,
        word_resolve::WordBehaviorDefaults,
    )> = if is_caption {
        Some((
            word_resolve::read_word_behavior(clip),
            word_resolve::read_word_defaults(clip),
        ))
    } else {
        None
    };

    let mut result = Vec::new();
    let mut line_metrics: Vec<LineMetric> = Vec::new();
    let mut y = start_y;

    for (line_idx, line) in lines.iter().enumerate() {
        let line_width: f64 = line.iter().map(|&i| items[i].width).sum::<f64>()
            + (space_advance + word_spacing) * (line.len().saturating_sub(1)) as f64;
        // DOM parity (styles.ts): the text div has no hardcoded horizontal
        // inset — lines start flush at the box edge (left) or end flush at
        // the box edge (right). The old ±20px margins shifted every
        // left/right-aligned line and pushed right-aligned text into the
        // raster clamp (letters cut at the right edge).
        let start_x = match style.text_align.as_str() {
            "center" => (box_width - line_width) / 2.0,
            "right" => box_width - line_width,
            _ => 0.0,
        };

        line_metrics.push(LineMetric {
            line_index: line_idx as u32,
            height: line_height,
            width: line_width,
            start_x,
            start_y: line_idx as f64 * line_height,
            word_count: line.len() as u32,
        });

        let mut x = start_x;
        for (pos, &i) in line.iter().enumerate() {
            let item = &items[i];
            let gap_before = if pos == 0 {
                0.0
            } else {
                space_advance + word_spacing
            };
            x += gap_before;

            // Per-word animation timing (frame-based parity).
            let state = evaluate_word_animation(
                item.start_ms,
                item.end_ms,
                time_ms,
                clip,
                &anim_config,
                i as u32,
                fps,
            );

            let (resolved_color, resolved_opacity) = match &caption_ctx {
                Some((wb, defaults)) => {
                    let mode = wb.mode.clone();
                    let color = item.color.clone().unwrap_or_else(|| {
                        word_resolve::resolve_word_color(
                            item.is_keyword || item.is_power,
                            state.active,
                            state.is_appeared,
                            wb,
                            defaults,
                        )
                    });
                    let opacity = item.opacity.unwrap_or_else(|| {
                        word_resolve::resolve_word_opacity(
                            &mode,
                            state.active,
                            state.is_appeared,
                            state.opacity,
                            wb.inactive_word_opacity,
                        )
                    });
                    (color, opacity)
                }
                None => (
                    item.color.clone().unwrap_or_else(|| style.color.clone()),
                    item.opacity.unwrap_or(1.0),
                ),
            };

            let word = WordLayout {
                text: item.text.clone(),
                index: i as u32,
                line_index: line_idx as u32,
                position_in_line: pos as u32,
                line_word_count: line.len() as u32,
                start_ms: item.start_ms.unwrap_or(0.0),
                end_ms: item.end_ms.unwrap_or(f64::MAX),
                // Center-point contract (parity with the caption path below and
                // the browser: word.x/y = the word's CENTER).
                x: x + item.width / 2.0,
                y: y + line_height / 2.0,
                width: item.width,
                height: line_height,
                is_active: state.active,
                is_appeared: state.is_appeared,
                is_keyword: item.is_keyword,
                is_power: item.is_power,
                color: resolved_color,
                opacity: resolved_opacity,
                font_size: item.font_size,
                font_weight: item.font_weight,
                font_family: item.font_family.clone(),
                background_color: item
                    .background_color
                    .clone()
                    .or_else(|| style.background_color.clone()),
                background_opacity: item.background_opacity.unwrap_or(style.background_opacity),
                color_override: None,
                opacity_override: item.opacity,
                font_size_override: None,
                font_weight_override: None,
                font_family_override: None,
                background_color_override: item.background_color.clone(),
                background_opacity_override: item.background_opacity,
                text_align: item
                    .text_align
                    .clone()
                    .unwrap_or_else(|| style.text_align.clone()),
                animation: state.meta,
                anim_opacity: state.opacity,
                anim_offset_x: state.offset_x,
                anim_offset_y: state.offset_y,
                anim_scale: state.scale,
                anim_blur: state.blur,
                anim_rotation: state.rotation,
                font_style: item.font_style.clone(),
                rotation: item.rotation.unwrap_or(0.0),
                scale: item.scale.unwrap_or(1.0),
                offset_x: item.offset_x.unwrap_or(0.0),
                offset_y: item.offset_y.unwrap_or(0.0),
                skew_x_deg: 0.0,
                skew_y_deg: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                // Per-word wordBlurAmount wins; backdropBlur is the legacy
                // clip-level fallback (canonicalWord.blur parity with Preview).
                blur: item
                    .blur
                    .or_else(|| clip.details.get("backdropBlur").and_then(|v| v.as_f64()))
                    .unwrap_or(0.0),
                word_box: resolve_word_box(
                    &clip.details,
                    i,
                    (
                        item.background_color
                            .as_deref()
                            .or(style.background_color.as_deref()),
                        item.background_opacity.unwrap_or(style.background_opacity),
                    ),
                ),
                // Style-inherited diagnostic flags (canonicalWord parity).
                // The renderer must not consult these for painting — the
                // style-level decoration lives on `typography.text_decoration`
                // and is consolidated line-continuously there. Explicit
                // per-word decoration from `wordDecorations` is carried
                // separately in `decoration_override`.
                underline: item
                    .decoration
                    .as_deref()
                    .unwrap_or(&style.text_decoration)
                    .contains("underline"),
                strikethrough: item
                    .decoration
                    .as_deref()
                    .unwrap_or(&style.text_decoration)
                    .contains("line-through"),
                word_shadow: item.shadow,
                word_glow: item.glow,
                word_stroke: item.stroke,
                outline: item.outline,
                word_gradient: item.gradient.clone(),
                decoration_override: item.decoration.clone(),
            };

            if vertical {
                // Vertical writing: each word below the previous.
                let _ = pos;
                result.push(WordLayout { y: x, x: y, ..word });
            } else {
                result.push(word);
            }
            x += item.width;
        }
        y += line_height;
    }

    LayoutOutput {
        words: result,
        line_metrics,
        total_height,
        box_width,
    }
}

/// Output of a single `build_layout` invocation: the immutable geometry
/// summary plus the canvas-absolute word snapshot it was derived from.
pub struct BuiltLayout {
    pub layout: LayoutResult,
    pub words: Vec<WordLayout>,
}

/// Build the full immutable `LayoutResult` (§3/§5): measure into the content
/// box, then place the box with its top-left at the object's position. Words
/// are returned canvas-absolute and final; `layout_hash` is deterministic.
pub fn build_layout(
    clip: &Clip,
    canvas_width: f64,
    canvas_height: f64,
    transform: &EvaluatedTransform,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
) -> BuiltLayout {
    let text = clip
        .details
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    // Caption clips may carry a `words` array with no `text` field (the TS
    // evaluator lays out purely from details.words). Proceed whenever either
    // source is present; only bail when both are empty.
    let has_parsed_words = !parse_word_data(clip).is_empty();

    let mut out = if text.is_empty() && !has_parsed_words {
        LayoutOutput {
            words: Vec::new(),
            line_metrics: Vec::new(),
            total_height: 0.0,
            box_width: canvas_width,
        }
    } else {
        let style = parse_typography_style(clip, canvas_width);
        layout_with_style_full(
            text,
            &style,
            canvas_width,
            canvas_height,
            clip,
            measurer,
            time_ms,
            fps,
        )
    };

    let box_x = transform.x;
    let box_y = transform.y;
    let box_w = out.box_width;
    let box_h = out.total_height;

    // Place the box (top-left lands at the object's position).
    for w in &mut out.words {
        w.x += box_x;
        w.y += box_y;
    }

    let content_bounds = Bounds4 {
        x0: box_x,
        y0: box_y,
        x1: box_x + box_w,
        y1: box_y + box_h,
    };
    let pivot = Point2D {
        x: box_x + transform.anchor_x * box_w,
        y: box_y + transform.anchor_y * box_h,
    };
    let baseline = box_y + out.line_metrics.first().map(|m| m.height).unwrap_or(0.0) * 0.8;

    let line_count = out.line_metrics.len() as u32;
    let word_count = out.words.len() as u32;
    let word_behavior = clip
        .details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("mode"))
        .and_then(|v| v.as_str())
        .unwrap_or("plain")
        .to_string();
    let mut layout = LayoutResult {
        version: LAYOUT_VERSION,
        box_width: box_w,
        box_height: box_h,
        baseline,
        content_bounds,
        pivot,
        line_metrics: out.line_metrics,
        line_count,
        word_count,
        word_behavior,
        layout_hash: String::new(),
    };
    layout.layout_hash = layout.compute_hash(&out.words);
    BuiltLayout {
        layout,
        words: out.words,
    }
}

// ─── Caption TS-parity layout ──────────────────────────────────────────────

/// Compute line break indices for a caption clip, mirroring TS
/// `computeLineBreaks` / `splitIntoRows`. Returns `Vec<Vec<usize>>` of lines,
/// each containing word indices.
fn compute_caption_lines(parsed_words: &[WordData], clip: &Clip) -> Vec<Vec<usize>> {
    let details = &clip.details;

    // Manual line breaks from details.lineBreaks.
    let mut manual_breaks: Vec<usize> = details
        .get("lineBreaks")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_f64().map(|n| n as usize))
                .collect()
        })
        .unwrap_or_default();

    // wordBehavior break-mode: if layoutMode == "break", insert breaks around
    // the keyword/power word (matching TS computeBreakLineBreaks).
    let wb = details.get("wordBehavior").and_then(|v| v.as_object());
    let layout_mode = wb
        .and_then(|o| o.get("layoutMode"))
        .and_then(|v| v.as_str())
        .unwrap_or("straight");
    if layout_mode == "break" && manual_breaks.is_empty() {
        let power_idx = parsed_words.iter().position(|w| w.is_power || w.is_keyword);
        if let Some(idx) = power_idx {
            let before = idx;
            let after = parsed_words.len() - idx - 1;
            if before > 0 {
                manual_breaks.push(idx);
            }
            if after > 0 {
                manual_breaks.push(idx + 1);
            }
        }
    }

    manual_breaks.sort();
    manual_breaks.dedup();

    // Split into lines based on break indices.
    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut current_line: Vec<usize> = Vec::new();
    let mut break_idx = 0;
    for (i, _w) in parsed_words.iter().enumerate() {
        if break_idx < manual_breaks.len()
            && i == manual_breaks[break_idx]
            && !current_line.is_empty()
        {
            lines.push(current_line);
            current_line = Vec::new();
            break_idx += 1;
        }
        current_line.push(i);
    }
    if !current_line.is_empty() {
        lines.push(current_line);
    }
    lines
}

/// Caption TS-parity layout: center coordinates, lineBreaks-based splitting,
/// no width-wrapping, left=0/right=boxWidth-lineWidth alignment margins.
/// Words are box-relative (top-left at 0,0). Matches TS
/// `evaluateCaptionWordAtTime` + `evaluateCaptionLayout` exactly.
#[allow(clippy::too_many_arguments)]
fn layout_caption_ts_parity(
    style: &TypographyStyle,
    box_width: f64,
    _canvas_height: f64,
    clip: &Clip,
    measurer: &dyn TextMeasurer,
    time_ms: f64,
    fps: f64,
    parsed_words: &[WordData],
    letter_spacing: f64,
    word_spacing: f64,
) -> (Vec<WordLayout>, Vec<LineMetric>) {
    let details = &clip.details;

    if parsed_words.is_empty() {
        return (Vec::new(), Vec::new());
    }

    // ── Read per-word overrides from details maps (TS parity) ──────────────
    let word_colors = details.get("wordColors").and_then(|v| v.as_object());
    let word_opacities = details.get("wordOpacities").and_then(|v| v.as_object());
    let word_sizes = details.get("wordSizes").and_then(|v| v.as_object());
    let word_weights = details.get("wordWeights").and_then(|v| v.as_object());
    let word_font_families = details.get("wordFontFamilies").and_then(|v| v.as_object());
    let word_font_styles = details.get("wordFontStyles").and_then(|v| v.as_object());

    let word_behavior_mode = details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("mode"))
        .and_then(|v| v.as_str())
        .unwrap_or("plain");
    // Caption mode rendering: `splitBlocks` / `stackedLines` / `doubleLine`
    // paint a single container/line background (resolved into `caption_group_box`
    // by the caller) and suppress per-word backgrounds; `retroPixel` forces a
    // 2px letter-spacing unless an explicit spacing is already set. Plain text
    // also unifies onto the same group-box path when a clip-level box is present
    // A per-word background override (Preview word-highlight) lives in the
    // `wordBoxes` / `wordBackgrounds` detail objects — the same `per_word` latch
    // `resolve_word_box` uses to enable a word's own box. When present we keep
    // the per-word path; otherwise the clip-level group box is unified.
    let has_per_word_bg = details
        .get("wordBoxes")
        .and_then(|v| v.as_object())
        .map_or(false, |o| !o.is_empty())
        || details
            .get("wordBackgrounds")
            .and_then(|v| v.as_object())
            .map_or(false, |o| !o.is_empty());
    // and no word carries its own background override — see `resolve_text_group_box`.
    // Use the SAME resolution the clip-level evaluator uses (`resolve_text_group_box`)
    // rather than `caption_group_box_for`, which incorrectly requires the raw
    // `boxBackgroundEnabled` boolean and therefore disagrees with the clip path that
    // enables a box whenever `boxColor` is present. Using the clip-consistent path
    // keeps `suppress_per_word_bg` correct so a clip-level box suppresses the
    // redundant per-word boxes and renders as one unified `caption_group_box`.
    let caption_group = crate::word_resolve::resolve_text_group_box(
        clip,
        (style.background_color.as_deref(), style.background_opacity),
        has_per_word_bg,
    );
    let suppress_per_word_bg = caption_group.is_some() && !has_per_word_bg;
    let eff_letter_spacing = if word_behavior_mode == "retroPixel" {
        if letter_spacing == 0.0 {
            2.0
        } else {
            letter_spacing
        }
    } else {
        letter_spacing
    };
    // Natural inter-word space advance (width of a space glyph). `word_spacing` is
    // an EXTRA spacing; without the space advance, words render stuck together.
    // `text.split_whitespace()` discards the literal space, so recover its width.
    let space_advance = measurer.measure(
        " ",
        style.font_size,
        style.font_weight as u16,
        &style.font_family,
    );
    let active_color = details
        .get("activeColor")
        .and_then(|v| v.as_str())
        .unwrap_or("#FFD700");
    let appeared_color = details
        .get("appearedColor")
        .and_then(|v| v.as_str())
        .unwrap_or("#FFFFFF");
    let is_keyword_color = details
        .get("isKeywordColor")
        .and_then(|v| v.as_str())
        .unwrap_or("transparent");
    let inactive_word_opacity = details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("inactiveWordOpacity"))
        .and_then(|v| v.as_f64());
    let active_word_color = details
        .get("wordBehavior")
        .and_then(|v| v.as_object())
        .and_then(|o| o.get("activeWordColor"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let is_caption = clip.clip_type == ner_snapshot::ClipType::Caption
        || details
            .get("wordBehavior")
            .and_then(|v| v.as_object())
            .is_some();

    // ── Build items with per-word font overrides from maps ─────────────────
    struct CaptionItem {
        text: String,
        width: f64,
        color: Option<String>,
        opacity: Option<f64>,
        font_size: f64,
        font_weight: f64,
        font_family: String,
        font_style: String,
        background_color: Option<String>,
        background_opacity: Option<f64>,
        start_ms: Option<f64>,
        end_ms: Option<f64>,
        is_keyword: bool,
        is_power: bool,
        decoration: Option<String>,
        text_align: Option<String>,
        offset_x: Option<f64>,
        offset_y: Option<f64>,
        rotation: Option<f64>,
        scale: Option<f64>,
        blur: Option<f64>,
        shadow: Option<BoxShadow>,
        glow: Option<Glow>,
        stroke: Option<Stroke>,
        outline: Option<Stroke>,
        gradient: Option<TextGradient>,
    }

    let mut items: Vec<CaptionItem> = Vec::with_capacity(parsed_words.len());
    for (i, w) in parsed_words.iter().enumerate() {
        let key = i.to_string();
        let f_size = word_sizes
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| w.font_size.unwrap_or(style.font_size));
        let f_weight = word_weights
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_f64())
            .unwrap_or_else(|| w.font_weight.unwrap_or(style.font_weight));
        let f_family = word_font_families
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| {
                w.font_family
                    .clone()
                    .unwrap_or_else(|| style.font_family.clone())
            });
        let f_style = word_font_styles
            .and_then(|o| o.get(&key))
            .and_then(|v| v.as_str())
            .unwrap_or(&style.font_style)
            .to_string();

        let item_text = apply_text_transform(
            &w.text,
            w.text_transform.as_deref().unwrap_or(&style.text_transform),
        );
        let width =
            measurer.measure_styled(&item_text, f_size, f_weight as u16, &f_style, &f_family)
                + (w.letter_spacing.unwrap_or(eff_letter_spacing))
                    * item_text.chars().count() as f64;

        items.push(CaptionItem {
            text: item_text,
            width,
            color: w.color.clone(),
            opacity: w.opacity,
            font_size: f_size,
            font_weight: f_weight,
            font_family: f_family,
            font_style: f_style,
            background_color: w
                .background_color
                .clone()
                .or_else(|| style.background_color.clone()),
            background_opacity: w.background_opacity.or(Some(style.background_opacity)),
            start_ms: w.start_ms,
            end_ms: w.end_ms,
            is_keyword: w.is_keyword,
            is_power: w.is_power,
            decoration: w.decoration.clone(),
            text_align: w.text_align.clone(),
            offset_x: w.offset_x,
            offset_y: w.offset_y,
            rotation: w.rotation,
            scale: w.scale,
            blur: w.blur,
            shadow: w.shadow,
            glow: w.glow,
            stroke: w.stroke,
            outline: w.outline,
            gradient: w.gradient.clone(),
        });
    }

    // ── Compute line breaks from details.lineBreaks or wordBehavior ────────
    let lines = compute_caption_lines(parsed_words, clip);

    // ── Compute per-line heights and total height ──────────────────────────
    let line_heights: Vec<f64> = lines
        .iter()
        .map(|line| {
            if line.is_empty() {
                measurer.line_height(style.font_size, style.line_height)
            } else {
                let first_idx = line[0];
                measurer.line_height(items[first_idx].font_size, style.line_height)
            }
        })
        .collect();
    // Box height = sum of line heights; box top at (0,0). No vertical
    // centering inside the canvas (preview is the ground truth).

    // ── Compute word positions ─────────────────────────────────────────────
    let anim_config = AnimationConfig::from_clip(clip);

    let mut result: Vec<WordLayout> = Vec::with_capacity(parsed_words.len());
    let mut line_metrics: Vec<LineMetric> = Vec::with_capacity(lines.len());
    let mut global_idx = 0;

    for (line_idx, line) in lines.iter().enumerate() {
        let line_height = line_heights[line_idx];
        // TS parity: a line sits at `lineIndex * lineHeight` from the box top
        // (each word's own line-height drives its center y).
        let line_top = line_idx as f64 * line_height;

        // Line width = sum(word widths) PLUS the inter-word gaps. Word
        // positions below advance by the same per-gap step, so the line box
        // must include those gaps too — otherwise center/right alignment
        // shifts the line by half the missing space (Preview centers the flex
        // row INCLUDING gaps).
        //
        // Gap model parity with the TS canonical evaluator
        // (caption-word-evaluator.ts:884-902), which generates the golden
        // files this gate is checked against: EVERY layout — caption or
        // plain text — advances words by the natural space-glyph width
        // (+ configured wordSpacing). The earlier caption-only 2px flex-gap
        // matched the DOM preview renderer but drifted from the canonical
        // evaluator by ~0.55em per gap, shifting every centered/right line.
        let inter_gap = space_advance + word_spacing;
        let inter_extra_ls = if is_caption { 0.0 } else { eff_letter_spacing };
        let gap_step = inter_gap + inter_extra_ls;
        // Inline-block reflow: a word carrying its own background box grows by
        // its horizontal padding + border on BOTH sides — exactly like a CSS
        // inline-block span whose border box pushes flex neighbors apart
        // (caption-word-renderer.tsx:751-755). Without this, adjacent padded
        // boxes overlap in the middle because glyph positions never shift.
        // Uses the same resolve_word_box call (and the same global word
        // ordinal as map key) the WordLayout construction below uses.
        let ordinal_base = global_idx;
        let box_extra = |pos: usize, item: &CaptionItem| -> f64 {
            if suppress_per_word_bg {
                return 0.0;
            }
            match resolve_word_box(
                &clip.details,
                ordinal_base + pos,
                (
                    item.background_color
                        .as_deref()
                        .or(style.background_color.as_deref()),
                    item.background_opacity.unwrap_or(style.background_opacity),
                ),
            ) {
                Some(b) => 2.0 * (b.padding_x + b.border.as_ref().map_or(0.0, |bd| bd.width)),
                None => 0.0,
            }
        };
        let line_width: f64 = line
            .iter()
            .enumerate()
            .map(|(pos, &i)| items[i].width + box_extra(pos, &items[i]))
            .sum::<f64>()
            + gap_step * (line.len().saturating_sub(1)) as f64;

        // start_x: center→(box_width-line_width)/2, right→box_width-line_width, left→0
        let start_x = match style.text_align.as_str() {
            "center" => (box_width - line_width) / 2.0,
            "right" => box_width - line_width,
            _ => 0.0, // left
        };

        line_metrics.push(LineMetric {
            line_index: line_idx as u32,
            height: line_height,
            width: line_width,
            start_x,
            start_y: line_top,
            word_count: line.len() as u32,
        });

        let mut x = start_x;

        for (pos, &i) in line.iter().enumerate() {
            let item = &items[i];

            // Per-word animation state.
            let state = evaluate_word_animation(
                item.start_ms,
                item.end_ms,
                time_ms,
                clip,
                &anim_config,
                global_idx as u32,
                fps,
            );

            // Resolve color: wordColors map first, then mode logic.
            let key = i.to_string();
            let override_color = word_colors
                .and_then(|o| o.get(&key))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let resolved_color = override_color.unwrap_or_else(|| {
                // Words WITHOUT karaoke timings must never run the ladder:
                // Preview's plain-text fallback (caption.tsx →
                // calculateTextStyles) shows them in the clip fill color,
                // while `unwrap_or(0.0)..unwrap_or(f64::MAX)` below would mark
                // them permanently active and paint every word in
                // activeColor (#FFD700 yellow). That is exactly the
                // "white in preview, yellow on export" bug.
                if is_caption && item.start_ms.is_some() && item.end_ms.is_some() {
                    crate::word_resolve::resolve_word_color(
                        item.is_keyword || item.is_power,
                        state.active,
                        state.is_appeared,
                        &crate::word_resolve::WordBehavior {
                            mode: word_behavior_mode.to_string(),
                            active_word_color: active_word_color.clone(),
                            inactive_word_opacity,
                        },
                        &crate::word_resolve::WordBehaviorDefaults {
                            color: style.color.clone(),
                            active_color: active_color.to_string(),
                            appeared_color: appeared_color.to_string(),
                            is_keyword_color: is_keyword_color.to_string(),
                        },
                    )
                } else {
                    item.color.clone().unwrap_or_else(|| style.color.clone())
                }
            });

            // Resolve opacity: wordOpacities map first, then mode logic.
            let override_opacity = word_opacities.and_then(|o| o.get(&key)).and_then(|v| {
                v.as_f64()
                    .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            });
            let resolved_opacity = override_opacity.unwrap_or_else(|| {
                if is_caption {
                    crate::word_resolve::resolve_word_opacity(
                        word_behavior_mode,
                        state.active,
                        state.is_appeared,
                        state.opacity,
                        inactive_word_opacity,
                    )
                } else {
                    item.opacity.unwrap_or(1.0)
                }
            });

            // Build WordLayout with CENTER coordinates.
            let word = WordLayout {
                text: item.text.clone(),
                index: global_idx as u32,
                line_index: line_idx as u32,
                position_in_line: pos as u32,
                line_word_count: line.len() as u32,
                start_ms: item.start_ms.unwrap_or(0.0),
                end_ms: item.end_ms.unwrap_or(f64::MAX),
                x: x + item.width / 2.0,         // CENTER x
                y: line_top + line_height / 2.0, // CENTER y (box-relative)
                width: item.width,
                height: line_height,
                is_active: state.active,
                is_appeared: state.is_appeared,
                is_keyword: item.is_keyword,
                is_power: item.is_power,
                color: resolved_color,
                opacity: resolved_opacity,
                font_size: item.font_size,
                font_weight: item.font_weight,
                font_family: item.font_family.clone(),
                background_color: item.background_color.clone(),
                background_opacity: item.background_opacity.unwrap_or(0.0),
                color_override: None,
                opacity_override: item.opacity,
                font_size_override: None,
                font_weight_override: None,
                font_family_override: None,
                background_color_override: item.background_color.clone(),
                background_opacity_override: item.background_opacity,
                text_align: item
                    .text_align
                    .clone()
                    .unwrap_or_else(|| style.text_align.clone()),
                animation: state.meta,
                anim_opacity: state.opacity,
                anim_offset_x: state.offset_x,
                anim_offset_y: state.offset_y,
                anim_scale: state.scale,
                anim_blur: state.blur,
                anim_rotation: state.rotation,
                font_style: item.font_style.clone(),
                rotation: item.rotation.unwrap_or(0.0),
                scale: item.scale.unwrap_or(1.0),
                offset_x: item.offset_x.unwrap_or(0.0),
                offset_y: item.offset_y.unwrap_or(0.0),
                skew_x_deg: 0.0,
                skew_y_deg: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                // Per-word wordBlurAmount wins; backdropBlur is the legacy
                // clip-level fallback (canonicalWord.blur parity with Preview).
                blur: item
                    .blur
                    .or_else(|| clip.details.get("backdropBlur").and_then(|v| v.as_f64()))
                    .unwrap_or(0.0),
                word_box: if suppress_per_word_bg {
                    None
                } else {
                    resolve_word_box(
                        &clip.details,
                        global_idx,
                        (
                            item.background_color
                                .as_deref()
                                .or(style.background_color.as_deref()),
                            item.background_opacity.unwrap_or(style.background_opacity),
                        ),
                    )
                },
                // Style-inherited diagnostic flags (canonicalWord parity).
                // The renderer must not consult these for painting — the
                // style-level decoration lives on `typography.text_decoration`
                // and is consolidated line-continuously there. Explicit
                // per-word decoration from `wordDecorations` is carried
                // separately in `decoration_override`.
                underline: item
                    .decoration
                    .as_deref()
                    .unwrap_or(&style.text_decoration)
                    .contains("underline"),
                strikethrough: item
                    .decoration
                    .as_deref()
                    .unwrap_or(&style.text_decoration)
                    .contains("line-through"),
                word_shadow: item.shadow,
                word_glow: item.glow,
                word_stroke: item.stroke,
                outline: item.outline,
                word_gradient: item.gradient.clone(),
                decoration_override: item.decoration.clone(),
            };

            result.push(word);
            // Advance past this word (plus its own box padding, which occupies
            // layout space like an inline-block border box) plus the inter-word
            // gap. `gap_step` carries the caption flex-gap / text space-advance
            // model resolved above.
            x += item.width + box_extra(pos, item) + gap_step;
            global_idx += 1;
        }
    }

    (result, line_metrics)
}

/// Apply CSS `text-transform` to a word.
fn apply_text_transform(word: &str, transform: &str) -> String {
    match transform {
        "uppercase" => word.to_uppercase(),
        "lowercase" => word.to_lowercase(),
        "capitalize" => {
            let mut chars = word.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        }
        _ => word.to_string(),
    }
}

/// Per-word evaluated animation state. `meta` carries the canonical
/// `WordAnimation` (kind + timing) recorded on the `WordLayout`; it is `None`
/// for static words and `Some(..)` whenever an animation is active.
struct WordAnimState {
    active: bool,
    is_appeared: bool,
    opacity: f64,
    offset_x: f64,
    offset_y: f64,
    scale: f64,
    rotation: f64,
    blur: f64,
    meta: Option<WordAnimation>,
}

/// Evaluate per-word animation state at `time_ms` (absolute timeline).
///
/// Gallery animations (`animations.*`, browser parity) take precedence over
/// the template schema (`animation` / `animationDuration`) when both exist.
/// The template path is frame-based: it calls the headless evaluator
/// (`word_animation::evaluate_word_animation_at_frame`), the Rust port of the
/// TS evaluator shared by preview + export.
#[allow(clippy::too_many_arguments)]
fn evaluate_word_animation(
    start_ms: Option<f64>,
    end_ms: Option<f64>,
    time_ms: f64,
    clip: &Clip,
    config: &AnimationConfig,
    word_index: u32,
    fps: f64,
) -> WordAnimState {
    // ── Gallery schema (`animations.*`) — browser parity ────────────────
    if let Some(ref gallery) = config.gallery {
        return evaluate_gallery_word(gallery, time_ms, clip, word_index);
    }

    // ── Template (caption-preset) schema — frame-based parity ───────────
    let (start, end) = (start_ms.unwrap_or(0.0), end_ms.unwrap_or(f64::MAX));
    let is_active = time_ms >= start && time_ms < end;
    let is_appeared = time_ms >= start;

    let entry = config.template.kind.as_str();
    let anim_duration_ms = config.template.duration_ms;
    let per_word_stagger = config.template.per_word_stagger_ms;
    let frame = (time_ms / 1000.0 * fps).round();

    let resolved = word_animation::evaluate_word_animation_at_frame(
        start,
        end,
        word_index,
        frame,
        fps,
        entry,
        per_word_stagger,
        anim_duration_ms / 1000.0,
    );

    let meta = if word_animation::animation_kind_for(entry) == "none" {
        start_ms.map(|s| WordAnimation {
            kind: AnimationKind::None,
            delay_ms: s,
            duration_ms: 0.0,
            order: word_index,
        })
    } else {
        Some(WordAnimation {
            kind: word_animation::animation_kind_from_key(entry),
            delay_ms: per_word_stagger * word_index as f64,
            duration_ms: anim_duration_ms,
            order: word_index,
        })
    };

    WordAnimState {
        active: is_active,
        is_appeared,
        opacity: resolved.opacity,
        offset_x: resolved.translate_x,
        offset_y: resolved.translate_y,
        scale: resolved.scale,
        rotation: 0.0,
        blur: resolved.blur,
        meta,
    }
}

/// Evaluate the gallery (`animations.*`) animation for a single word.
fn evaluate_gallery_word(
    gallery: &GalleryAnimation,
    time_ms: f64,
    clip: &Clip,
    word_index: u32,
) -> WordAnimState {
    let clip_duration = (clip.display.to - clip.display.from).max(0.0);
    let rel = (time_ms - clip.display.from).max(0.0);

    let per_word = animation_eval::gallery_per_word_targeted(gallery);

    // Per-word mode: only words listed in `animatedWordIndices` animate.
    // Unlisted words stay static (matches player/items/text.tsx).
    if per_word && !animation_eval::gallery_word_listed(gallery, word_index) {
        return WordAnimState {
            active: true,
            is_appeared: true,
            opacity: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale: 1.0,
            rotation: 0.0,
            blur: 0.0,
            meta: None,
        };
    }

    let frame = if per_word {
        animation_eval::evaluate_gallery_per_word(gallery, rel, clip_duration, word_index)
    } else {
        animation_eval::evaluate_gallery_whole_text(gallery, rel, clip_duration)
    };

    // Canonical metadata: the resolved animation kind + timing.
    let meta = if per_word {
        gallery
            .in_name
            .clone()
            .or_else(|| gallery.out_name.clone())
            .and_then(|n| animation_eval::resolve_gallery_animation(&n))
            .map(|resolved| WordAnimation {
                kind: animation_eval::animation_kind_for(resolved),
                delay_ms: word_index as f64 * gallery.per_word_stagger_ms.unwrap_or(40.0).max(0.0),
                duration_ms: gallery.duration_ms.unwrap_or(280.0).max(120.0),
                order: word_index,
            })
    } else {
        animation_eval::gallery_whole_text_name(gallery, rel, clip_duration).map(|resolved| {
            WordAnimation {
                kind: animation_eval::animation_kind_for(resolved),
                delay_ms: 0.0,
                duration_ms: gallery.duration_ms.unwrap_or(280.0).max(120.0),
                order: word_index,
            }
        })
    };

    WordAnimState {
        active: true,
        is_appeared: true,
        opacity: frame.opacity,
        offset_x: frame.offset_x,
        offset_y: frame.offset_y,
        scale: frame.scale,
        rotation: frame.rotation_deg,
        blur: 0.0,
        meta,
    }
}

fn empty_clip() -> Clip {
    Clip {
        id: String::new(),
        name: String::new(),
        clip_type: ner_snapshot::ClipType::Text,
        track_id: String::new(),
        display: TimeRange { from: 0.0, to: 0.0 },
        trim: TimeRange { from: 0.0, to: 0.0 },
        transform: ner_protocol::snapshot::Transform::default(),
        details: std::collections::HashMap::new(),
        effects: Vec::new(),
        keyframe_ids: Vec::new(),
        source_fps: None,
        source_duration: None,
        is_merged: false,
        merged_clip_data: Vec::new(),
        colormatte_color: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ner_snapshot::Clip;
    use std::collections::HashMap;

    fn clip_with_details(details: HashMap<String, serde_json::Value>) -> Clip {
        empty_clip().with_details(details)
    }

    #[test]
    fn text_transform_uppercase() {
        assert_eq!(apply_text_transform("hello", "uppercase"), "HELLO");
    }

    #[test]
    fn text_transform_capitalize() {
        assert_eq!(apply_text_transform("hello", "capitalize"), "Hello");
    }

    #[test]
    fn parse_word_data_consumes_words_array() {
        let details = serde_json::json!({
            "text": "Hello world",
            "words": [
                {"word": "Hello", "start": 0.0, "end": 500.0, "is_keyword": true},
                {"word": "world", "start": 500.0, "end": 1000.0}
            ]
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let data = parse_word_data(&clip_with_details(map));
        assert_eq!(data.len(), 2);
        assert_eq!(data[0].text, "Hello");
        assert_eq!(data[0].start_ms, Some(0.0));
        assert_eq!(data[0].is_keyword, true);
        assert_eq!(data[1].end_ms, Some(1000.0));
    }

    #[test]
    fn layout_preserves_inter_word_space() {
        // Regression (Round 8 / Fix A): "New Text" must lay out with a real
        // inter-word space advance, not as "New"+"Text" concatenated. The native
        // tokenizer (`split_whitespace`) discards the literal space, so the layout
        // must recover the space-glyph width; otherwise the line width equals the
        // bare sum of word widths and the words render stuck together.
        let details = serde_json::json!({
            "text": "New Text",
            "words": [
                {"word": "New", "start": 0.0, "end": 1000.0},
                {"word": "Text", "start": 0.0, "end": 1000.0}
            ],
            "wordBehavior": {"mode": "plain"},
            "fontSize": 48.0
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let out = layout_with_style_full(
            "New Text",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let words = &out.words;
        assert_eq!(words.len(), 2, "two words laid out");
        let w0 = &words[0];
        let w1 = &words[1];
        // Right edge of "New" to left edge of "Text" must be a positive gap.
        let gap = (w1.x - w1.width / 2.0) - (w0.x + w0.width / 2.0);
        assert!(
            gap > 1.0,
            "inter-word space advance must separate 'New' and 'Text' (got gap={})",
            gap
        );
        // Line width must exceed the bare sum of word widths by the space advance.
        let line_w = out.line_metrics[0].width;
        let bare = w0.width + w1.width;
        assert!(
            line_w > bare + 1.0,
            "line width must include space advance (line={}, bare={})",
            line_w,
            bare
        );
    }

    #[test]
    fn parse_word_data_applies_override_maps() {
        let details = serde_json::json!({
            "text": "Hello world",
            "words": [
                {"word": "Hello", "start": 0.0, "end": 500.0},
                {"word": "world", "start": 500.0, "end": 1000.0}
            ],
            "wordColors": {"0": "#ff0000"},
            "wordOpacities": {"1": 0.5}
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let data = parse_word_data(&clip_with_details(map));
        assert_eq!(data[0].color.as_deref(), Some("#ff0000"));
        assert_eq!(data[1].opacity, Some(0.5));
    }

    #[test]
    fn parse_word_data_falls_back_to_plain_text() {
        let details = serde_json::json!({ "text": "One two three" });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let data = parse_word_data(&clip_with_details(map));
        assert_eq!(data.len(), 3);
        assert_eq!(data[1].text, "two");
    }

    #[test]
    fn parse_style_reads_flat_fields() {
        let details = serde_json::json!({
            "fontFamily": "Inter",
            "fontSize": 48.0,
            "fontWeight": 700.0,
            "color": "#000000",
            "textAlign": "right",
            "letterSpacing": 2.0,
            "lineHeight": 1.5,
            "textTransform": "uppercase",
            "textDecoration": "underline",
            "writingMode": "horizontal-tb",
            "maxWidth": 800.0
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let style = parse_typography_style(&clip_with_details(map), 1920.0);
        assert_eq!(style.font_family, "Inter");
        assert_eq!(style.font_size, 48.0);
        assert_eq!(style.text_transform, "uppercase");
        assert_eq!(style.text_decoration, "underline");
        assert_eq!(style.max_width, 800.0);
        assert_eq!(style.letter_spacing, 2.0);
    }

    #[test]
    fn parse_style_reads_string_font_weight() {
        // The editor serializes fontWeight as a string for some clips.
        let details = serde_json::json!({ "fontWeight": "700" });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let style = parse_typography_style(&clip_with_details(map), 1920.0);
        assert_eq!(style.font_weight, 700.0);
    }

    #[test]
    fn preset_keyword_font_weights_resolve() {
        // Presets and per-word maps carry CSS keyword weights ("bold",
        // "semibold"). Numeric-only parsing silently dropped them, so preset
        // bold exported as Regular while Preview showed bold.
        for (kw, want) in [
            ("bold", 700.0f64),
            ("normal", 400.0),
            ("semibold", 600.0),
            ("black", 900.0),
            ("light", 300.0),
        ] {
            let details = serde_json::json!({ "fontWeight": kw, "text": "x" });
            let map = details
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let style = parse_typography_style(&clip_with_details(map), 1920.0);
            assert_eq!(style.font_weight, want, "keyword '{kw}' must resolve");
        }
        // Per-word map + words-array forms too.
        let details = serde_json::json!({
            "text": "a b",
            "wordWeights": { "0": "bold" },
            "words": [ {"word": "a", "start": 0.0, "end": 500.0, "fontWeight": "bold"},
                       {"word": "b", "start": 500.0, "end": 1000.0} ]
        });
        let parsed = parse_word_data(&clip_with_details(
            details
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        ));
        assert_eq!(parsed[0].font_weight, Some(700.0));
        let style = parse_typography_style(
            &clip_with_details(
                serde_json::json!({ "text": "a b", "wordWeights": { "1": "semibold" } })
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ),
            1920.0,
        );
        // Style-level stays default; the map is consumed at layout time —
        // just verify the helper path directly:
        assert_eq!(
            crate::text_render_ir::parse_font_weight_value(&serde_json::json!("semibold")),
            Some(600.0)
        );
        let _ = style;
    }

    #[test]
    fn resolve_word_box_reads_snake_case_keys() {
        // The editor sends box properties under snake_case keys
        // (box_color, box_opacity, box_background_enabled, box_padding_y,
        // box_border_width, box_radius_*). Previously only camelCase was read,
        // so the box resolved to default (no color/opacity/padding/radius).
        let details = serde_json::json!({
            "text": "New Text",
            "box_background_enabled": true,
            "box_color": "#f90707",
            "box_opacity": 1.0,
            "box_padding_y": 57.0,
            "box_border_width": 10.0,
            "box_radius_tl": 120.0,
            "box_radius_tr": 0.0,
            "box_radius_br": 120.0,
            "box_radius_bl": 0.0
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
        assert_eq!(b.color, [249, 7, 7, 255]);
        assert_eq!(b.opacity, 1.0);
        assert_eq!(b.padding_y, 57.0);
        assert_eq!(b.radius_tl, 120.0);
        assert_eq!(b.radius_br, 120.0);
        assert_eq!(b.radius_tr, 0.0);
        assert_eq!(b.border.as_ref().unwrap().width, 10.0);
    }

    #[test]
    fn missing_corners_fall_back_to_editor_default_8_not_zero() {
        // Regression: a project that sets ONLY boxRadiusTL/boxRadiusBR (the
        // BackgroundSection per-corner sliders write individual keys; shared
        // boxRadius is absent) rendered radius=(120,0,0,120) in native export
        // while Preview showed (120,8,8,120). The renderer was faithful to
        // bad data — the corner resolver dropped missing corners to 0.0 where
        // the editor falls back to its 8px default.
        let details = serde_json::json!({
            "text": "New Text",
            "boxBackgroundEnabled": true,
            "boxColor": "#d54040",
            "boxOpacity": 0.8,
            "boxPaddingX": 16.0,
            "boxPaddingY": 8.0,
            "boxRadiusTL": 120.0,
            "boxRadiusBR": 120.0
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
        assert_eq!(b.radius_tl, 120.0, "explicit TL must win");
        assert_eq!(b.radius_br, 120.0, "explicit BR must win");
        assert_eq!(
            b.radius_tr, 8.0,
            "missing TR falls back to editor default 8"
        );
        assert_eq!(
            b.radius_bl, 8.0,
            "missing BL falls back to editor default 8"
        );
    }

    #[test]
    fn unlinked_radius_still_falls_back_to_editor_default_8_for_missing_corners() {
        // boxRadiusLinked=false suppresses the SHARED boxRadius in Preview,
        // but a corner with no explicit value still resolves through the
        // editor chain `?? boxRadius ?? 8` — never to square 0.
        let details = serde_json::json!({
            "text": "New Text",
            "boxBackgroundEnabled": true,
            "boxColor": "#d54040",
            "boxRadiusLinked": false,
            "boxRadiusTL": 120.0,
            "boxRadiusBR": 120.0
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let b = resolve_word_box(&map, 0, (None, 0.0)).expect("box should be enabled");
        assert_eq!(b.radius_tr, 8.0);
        assert_eq!(b.radius_bl, 8.0);
    }

    #[test]
    fn parse_style_reads_box_shadow_and_stroke() {
        let details = serde_json::json!({
            "boxShadow": {"x": 2.0, "y": 3.0, "blur": 4.0, "color": "#000000"},
            "borderWidth": 2.0,
            "borderColor": "#ff0000"
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let style = parse_typography_style(&clip_with_details(map), 1920.0);
        let bs = style.box_shadow.unwrap();
        assert_eq!(bs.x, 2.0);
        assert_eq!(bs.blur, 4.0);
        let st = style.stroke.unwrap();
        assert_eq!(st.width, 2.0);
        assert_eq!(st.color, [255, 0, 0, 255]);
    }

    #[test]
    fn parse_style_reads_gradient_and_glow() {
        let details = serde_json::json!({
            "textGradient": {"enabled": true, "colorA": "#ffffff", "colorB": "#ff0000", "angle": 45.0},
            "glow": {"enabled": true, "color": "#00ff00", "blur": 10.0, "opacity": 0.8}
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let style = parse_typography_style(&clip_with_details(map), 1920.0);
        let tg = style.text_gradient.unwrap();
        assert_eq!(tg.stops[0].1, [255, 255, 255, 255]);
        assert_eq!(tg.stops[1].1, [255, 0, 0, 255]);
        let glow = style.glow.unwrap();
        assert_eq!(glow.color, [0, 255, 0, 255]);
        assert_eq!(glow.radius, 10.0);
    }

    #[test]
    fn layout_respects_max_width_and_align() {
        let details = serde_json::json!({
            "text": "one two three four five six seven eight nine ten",
            "maxWidth": 300.0,
            "textAlign": "center",
            "textPosition": "center"
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        assert!(!words.is_empty());
        // Multiple lines are produced when wrapping at 300px.
        let ys: Vec<f64> = words.iter().map(|w| w.y).collect();
        assert!(
            ys.windows(2).any(|w| w[0] != w[1]),
            "expected line wrapping"
        );
    }

    #[test]
    fn layout_applies_text_transform() {
        let details = serde_json::json!({
            "text": "hello world",
            "textTransform": "uppercase"
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        assert_eq!(words[0].text, "HELLO");
        assert_eq!(words[1].text, "WORLD");
    }

    #[test]
    fn caption_animation_is_frame_based_and_settles() {
        let details = serde_json::json!({
            "text": "Hello world",
            "animation": "fadeIn",
            "animationDuration": 200.0,
            "perWordStaggerMs": 0.0,
            "words": [
                {"word": "Hello", "start": 0.0, "end": 2000.0},
                {"word": "world", "start": 0.0, "end": 2000.0}
            ]
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut clip = clip_with_details(map);
        clip.clip_type = ner_snapshot::ClipType::Caption;
        let style = parse_typography_style(&clip, 1920.0);
        // Mid-entry: opacity partial.
        let mid = layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            100.0,
            30.0,
        );
        assert!(mid[0].anim_opacity < 1.0);
        assert!(mid[0].opacity < 1.0);
        assert!(mid[0].is_active);
        assert!(mid[0].is_appeared);
        // Settled after animation window.
        let settled = layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            1000.0,
            30.0,
        );
        assert_eq!(settled[0].anim_opacity, 1.0);
        assert_eq!(settled[0].opacity, 1.0);
    }

    #[test]
    fn caption_word_behavior_resolves_color_and_opacity() {
        let details = serde_json::json!({
            "text": "Hello world",
            "words": [
                {"word": "Hello", "start": 0.0, "end": 1000.0, "is_keyword": true},
                {"word": "world", "start": 1000.0, "end": 2000.0}
            ],
            "wordBehavior": {"mode": "currentWord", "activeWordColor": "#00ff00"},
            "activeColor": "#ff0000",
            "appearedColor": "#888888",
            "color": "#ffffff"
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut clip = clip_with_details(map);
        clip.clip_type = ner_snapshot::ClipType::Caption;
        let style = parse_typography_style(&clip, 1920.0);
        // Word 0 is active at t=500ms → activeColor.
        let words = layout_with_style(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            500.0,
            30.0,
        );
        assert_eq!(words[0].color, "#00ff00");
        assert_eq!(words[0].opacity, 1.0);
        // Word 1 not yet appeared → inactive opacity.
        assert_eq!(words[1].color, "#ffffff");
    }

    #[test]
    fn box_model_resolves_word_box_from_flat_keys() {
        let details = serde_json::json!({
            "text": "Hello world",
            "boxBackgroundEnabled": true,
            "boxColor": "#ff0000",
            "boxOpacity": 0.5,
            "boxPaddingX": 6.0,
            "boxPaddingY": 4.0,
            "boxRadius": 8.0,
            "boxBorderWidth": 2.0,
            "boxBorderColor": "#00ff00",
            "boxBlur": 3.0,
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let wb = words.words[0].word_box.as_ref().expect("word box resolved");
        assert_eq!(wb.color, [255, 0, 0, 255]);
        assert_eq!(wb.opacity, 0.5);
        assert_eq!(wb.padding_x, 6.0);
        assert_eq!(wb.padding_y, 4.0);
        // radiusLinked defaults true → all corners follow boxRadius.
        assert_eq!(wb.radius_tl, 8.0);
        assert_eq!(wb.radius_br, 8.0);
        assert_eq!(wb.blur, 3.0);
        let border = wb.border.as_ref().expect("border");
        assert_eq!(border.width, 2.0);
        assert_eq!(border.color, [0, 255, 0, 255]);
    }

    #[test]
    fn box_style_glass_and_gradient_consume_fill_type() {
        let details = serde_json::json!({
            "text": "Hello world",
            "boxBackgroundEnabled": true,
            "boxStyle": "glass",
            "boxColor": "#ff0000",
            "boxOpacity": 0.8,
            "boxPaddingX": 6.0,
            "boxPaddingY": 4.0,
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let wb = words.words[0].word_box.as_ref().expect("word box resolved");
        // glass forces a white pill at opacity x 0.15.
        assert_eq!(wb.color, [255, 255, 255, 255]);
        assert!((wb.opacity - 0.8 * 0.15).abs() < 1e-9);
        assert!(wb.gradient.is_none());

        let details = serde_json::json!({
            "text": "Hello world",
            "boxBackgroundEnabled": true,
            "boxStyle": "gradient",
            "boxGradientColorA": "#ff0000",
            "boxGradientColorB": "#0000ff",
            "boxGradientAngle": 45.0,
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let wb = words.words[0].word_box.as_ref().expect("word box resolved");
        let g = wb.gradient.as_ref().expect("gradient via boxStyle");
        assert_eq!(g.color_a, "#ff0000");
        assert_eq!(g.color_b, "#0000ff");
        assert_eq!(g.angle, 45.0);
    }

    #[test]
    fn container_padding_and_backdrop_blur_fall_back_from_legacy_keys() {
        let details = serde_json::json!({
            "text": "Hello world",
            "boxBackgroundEnabled": true,
            "containerPaddingX": 12.0,
            "containerPaddingY": 8.0,
            "backdropBlur": 6.0,
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let wb = words.words[0].word_box.as_ref().expect("word box resolved");
        assert_eq!(wb.padding_x, 12.0);
        assert_eq!(wb.padding_y, 8.0);
        assert_eq!(wb.blur, 6.0);
        // canonicalWord.blur falls back to backdropBlur too.
        assert_eq!(words.words[0].blur, 6.0);
        // Flat style padding prefers the explicit key over containerPaddingX.
        assert_eq!(style.padding, 12.0);
    }

    #[test]
    fn per_word_box_overrides_clip_box() {
        let details = serde_json::json!({
            "text": "Hello world",
            "boxBackgroundEnabled": true,
            "boxColor": "#ffffff",
            "wordBoxes": {
                "0": {"boxBackgroundEnabled": true, "boxColor": "#ff0000", "boxPaddingX": 10.0, "boxRadius": 4.0, "boxBorderWidth": 1.0}
            }
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let wb0 = words.words[0].word_box.as_ref().expect("word 0 box");
        assert_eq!(wb0.color, [255, 0, 0, 255]);
        assert_eq!(wb0.padding_x, 10.0);
        assert_eq!(wb0.radius_tl, 4.0);
        let wb1 = words.words[1]
            .word_box
            .as_ref()
            .expect("word 1 inherits clip box");
        assert_eq!(wb1.color, [255, 255, 255, 255]);
    }

    #[test]
    fn per_word_maps_land_on_word_layout() {
        let details = serde_json::json!({
            "text": "alpha beta gamma",
            "wordRotations": {"0": 15.0},
            "wordScales": {"1": 1.5},
            "wordXs": {"2": 7.0},
            "wordYs": {"2": -3.0},
            "wordBlurAmount": {"2": 4.0},
            "wordFontStyles": {"0": "italic"},
            "wordDecorations": {"1": "underline line-through"},
            "wordTextTransforms": {"1": "uppercase"},
            "wordShadows": {"0": {"x": 1.0, "y": 2.0, "blur": 3.0, "color": "#111111"}},
            "wordGlows": {"1": {"color": "#00ff00", "blur": 9.0, "opacity": 0.7}},
            "wordStrokes": {"2": {"width": 3.0, "color": "#0000ff"}},
            "wordGradients": {"0": {"type": "linear", "angle": 45.0, "colorA": "#ff0000", "colorB": "#00ff00"}},
            "wordBackgrounds": {"0": "#222222"},
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut clip = clip_with_details(map);
        clip.clip_type = ner_snapshot::ClipType::Caption;
        let style = parse_typography_style(&clip, 1920.0);
        let out = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let words = out.words;
        assert_eq!(words[0].rotation, 15.0);
        assert_eq!(words[0].font_style, "italic");
        assert_eq!(words[1].scale, 1.5);
        assert_eq!(words[1].text, "BETA");
        assert!(words[1].underline);
        assert!(words[1].strikethrough);
        assert_eq!(words[2].offset_x, 7.0);
        assert_eq!(words[2].offset_y, -3.0);
        assert_eq!(words[2].blur, 4.0);
        let sh = words[0].word_shadow.as_ref().expect("shadow");
        assert_eq!(sh.blur, 3.0);
        assert_eq!(sh.color, [17, 17, 17, 255]);
        let gl = words[1].word_glow.as_ref().expect("glow");
        assert_eq!(gl.radius, 9.0);
        let st = words[2].word_stroke.as_ref().expect("stroke");
        assert_eq!(st.width, 3.0);
        assert_eq!(st.color, [0, 0, 255, 255]);
        let gr = words[0].word_gradient.as_ref().expect("gradient");
        assert_eq!(gr.angle, 45.0);
        assert_eq!(gr.stops.len(), 2);
        assert_eq!(
            words[0].background_color_override.as_deref(),
            Some("#222222")
        );
    }

    #[test]
    fn style_decoration_is_not_frozen_into_word_flags() {
        // Regression (Phase 1a contract): the style-level textDecoration must
        // NOT be stamped into per-word explicit-decoration state. The renderer
        // consolidates the style line only when every word's
        // `decoration_override` is None — style-inherited state lives solely
        // in `typography.text_decoration`. The old evaluator collapsed both
        // into `word.underline`, making the renderer's consolidation gate
        // unsatisfiable in production (segmented per-word underlines).
        let details = serde_json::json!({
            "text": "alpha beta gamma",
            "textDecoration": "underline",
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        assert_eq!(style.text_decoration, "underline");
        let out = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        assert!(style.text_decoration.contains("underline"));
        for w in &out.words {
            assert!(
                w.decoration_override.is_none(),
                "word {} must not carry an explicit decoration override",
                w.index
            );
        }

        // Explicit per-word decoration still lands on that word only.
        let details = serde_json::json!({
            "text": "alpha beta gamma",
            "wordDecorations": {"1": "underline line-through"},
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let clip = clip_with_details(map);
        let style = parse_typography_style(&clip, 1920.0);
        let out = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        assert_eq!(
            out.words[1].decoration_override.as_deref(),
            Some("underline line-through")
        );
        assert!(out.words[0].decoration_override.is_none());
        assert!(out.words[2].decoration_override.is_none());
    }

    #[test]
    fn per_word_effect_maps_accept_layer_arrays() {
        // The subtitle panel writes per-word effects as LAYER ARRAYS
        // (Record<number, Layer[]>). The parser previously required a bare
        // object, so arrays hit `as_object()` → None and the override was
        // silently dropped. Arrays must resolve to their first layer, with
        // glow radius following Preview semantics blur*intensity+spread.
        let details = serde_json::json!({
            "text": "alpha beta gamma",
            "wordGlows": {"0": [{"color": "#ffff00", "blur": 10.0, "intensity": 1.5, "spread": 2.0, "opacity": 0.9}]},
            "wordShadows": {"1": [{"x": 3.0, "y": 4.0, "blur": 5.0, "color": "#010203", "opacity": 0.8}]},
            "wordStrokes": {"2": [{"width": 4.0, "color": "#112233", "opacity": 0.5}]},
            "wordOutlines": {"2": [{"width": 6.0, "color": "#445566"}]}
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut clip = clip_with_details(map);
        clip.clip_type = ner_snapshot::ClipType::Caption;
        let style = parse_typography_style(&clip, 1920.0);
        let out = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        let words = out.words;

        let gl = words[0].word_glow.as_ref().expect("array glow must land");
        assert_eq!(gl.amount, 0.9);
        // Preview caption DOM (caption-word-renderer.tsx:533-544) clamps the
        // radius to 14 BEFORE intensity, then spread widens the shared radius:
        // min(10,14)*1.5 + 2 = 17.
        assert_eq!(gl.radius, 17.0, "radius = min(blur,14)*intensity + spread");
        assert_eq!(gl.color, [255, 255, 0, 255]);

        let sh = words[1]
            .word_shadow
            .as_ref()
            .expect("array shadow must land");
        assert_eq!(sh.x, 3.0);
        assert_eq!(sh.blur, 5.0);

        let st = words[2]
            .word_stroke
            .as_ref()
            .expect("array stroke must land");
        assert_eq!(st.width, 4.0);
        let ol = words[2].outline.as_ref().expect("array outline must land");
        assert_eq!(ol.width, 6.0);
    }

    #[test]
    fn untimed_caption_words_keep_base_color_not_active_yellow() {
        // Regression: caption clips WITHOUT a `words` timing array (typed or
        // phrase-level captions) split into untimed words. The old
        // `unwrap_or(0.0)..unwrap_or(f64::MAX)` marked every word permanently
        // active, so the plain-mode ladder painted them all in activeColor
        // (#FFD700) — "white in preview, yellow on export". Untimed words
        // must resolve to the clip fill color like Preview's plain-text
        // fallback (caption.tsx → calculateTextStyles).
        let details = serde_json::json!({
            "text": "alpha beta",
            "color": "#ffffff",
            "wordBehavior": { "mode": "plain" }
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut clip = clip_with_details(map);
        clip.clip_type = ner_snapshot::ClipType::Caption;
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            1500.0,
            30.0,
        )
        .words;
        for w in &words {
            assert_eq!(
                crate::text_renderer::parse_color(&w.color),
                Some([255, 255, 255, 255]),
                "untimed word must keep the base fill, got {}",
                w.color
            );
        }

        // Timed words still follow the karaoke ladder: the active window
        // resolves activeColor.
        let timed = serde_json::json!({
            "text": "alpha beta",
            "color": "#ffffff",
            "words": [
                {"word": "alpha", "start": 0.0, "end": 1000.0},
                {"word": "beta", "start": 1000.0, "end": 2000.0}
            ],
            "wordBehavior": { "mode": "plain" }
        });
        let map = timed
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut clip = clip_with_details(map);
        clip.clip_type = ner_snapshot::ClipType::Caption;
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            500.0,
            30.0,
        )
        .words;
        assert_eq!(
            crate::text_renderer::parse_color(&words[0].color),
            Some([255, 215, 0, 255]),
            "active timed word keeps the karaoke ladder"
        );
    }

    #[test]
    fn caption_inter_word_gap_is_space_advance_plus_word_spacing() {
        // Parity with the TS canonical evaluator (caption-word-evaluator.ts:890):
        // the inter-word gap is the natural space-glyph width
        // (HeuristicTextMeasurer: fontSize * 0.6) plus configured wordSpacing.
        // This is the model the canonical goldens are generated with.
        let mk = |ws: f64| {
            let mut d = serde_json::Map::new();
            d.insert("text".into(), serde_json::json!("alpha beta"));
            d.insert("fontSize".into(), serde_json::json!(48.0));
            if ws > 0.0 {
                d.insert("wordSpacing".into(), serde_json::json!(format!("{ws}px")));
            }
            let mut clip = clip_with_details(d.into_iter().collect());
            clip.clip_type = ner_snapshot::ClipType::Caption;
            clip
        };
        let eval = |clip: &Clip| {
            let style = parse_typography_style(clip, 1920.0);
            layout_with_style_full(
                "",
                &style,
                1920.0,
                1080.0,
                clip,
                &HeuristicTextMeasurer,
                0.0,
                30.0,
            )
            .words
        };

        // Default: space-glyph advance (48 * 0.6 = 28.8px) between word boxes.
        let words = eval(&mk(0.0));
        let delta = (words[1].x - words[1].width * 0.5) - (words[0].x + words[0].width * 0.5);
        assert!(
            (delta - 28.8).abs() < 0.01,
            "gap must be fontSize*0.6, got {delta}"
        );

        // wordSpacing set: added on top of the space-glyph advance.
        let words = eval(&mk(10.0));
        let delta = (words[1].x - words[1].width * 0.5) - (words[0].x + words[0].width * 0.5);
        assert!(
            (delta - 38.8).abs() < 0.01,
            "gap must be fontSize*0.6 + wordSpacing, got {delta}"
        );
    }

    #[test]
    fn per_word_letter_spacing_expands_measured_width() {
        let details = serde_json::json!({
            "text": "alpha beta",
            "wordLetterSpacings": {"0": 10.0}
        });
        let map = details
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let mut clip = clip_with_details(map);
        clip.clip_type = ner_snapshot::ClipType::Caption;
        let style = parse_typography_style(&clip, 1920.0);
        let words = layout_with_style_full(
            "",
            &style,
            1920.0,
            1080.0,
            &clip,
            &HeuristicTextMeasurer,
            0.0,
            30.0,
        );
        // "alpha" has 5 glyphs × 10px spacing added.
        let w0 = words.words[0].width;
        let w1 = words.words[1].width;
        assert!(
            (w0 - w1).abs() > 40.0,
            "letter-spaced word is wider by 5×10px"
        );
    }

    #[test]
    fn text_preset_suite_resolves() {
        // Mirrors video-editor/src/features/editor/control-item/floating-controls/text-preset-picker.tsx TEXT_PRESETS.
        let presets: Vec<serde_json::Value> = serde_json::json!([
            {"backgroundColor":"#000","color":"#fff","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"#fff","color":"#000","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"borderWidth":12,"borderColor":"#000","borderRadius":0,"backgroundColor":"transparent","color":"#fff"},
            {"borderWidth":12,"borderColor":"#fff","borderRadius":0,"backgroundColor":"transparent","color":"#000"},
            {"backgroundColor":"#8120fd","color":"#fff","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"#ffde00","color":"#000","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"transparent","color":"#6eb5d6","borderRadius":10,"borderWidth":12,"borderColor":"#0f1fac","boxShadow":{"color":"#0f1fac","x":-12,"y":12,"blur":0}},
            {"backgroundColor":"transparent","color":"#fff","borderRadius":10,"borderWidth":12,"borderColor":"#000","boxShadow":{"color":"#000","x":-12,"y":12,"blur":0}},
            {"backgroundColor":"#000","color":"#6af1af","borderRadius":20,"borderWidth":0,"borderColor":"transparent"},
            {"backgroundColor":"transparent","color":"#fff","borderRadius":10,"borderWidth":12,"borderColor":"#dd4882","boxShadow":{"color":"#dd4882","x":0,"y":0,"blur":100}},
            {"backgroundColor":"transparent","color":"#000000","borderRadius":10,"borderWidth":0,"borderColor":"transparent","boxShadow":{"color":"#5ed869","x":8,"y":8,"blur":0}},
            {"backgroundColor":"transparent","color":"#f5be36","borderRadius":10,"borderWidth":0,"borderColor":"transparent","boxShadow":{"color":"#b12019","x":8,"y":8,"blur":0}},
            {"backgroundColor":"transparent","color":"#eed955","borderRadius":10,"borderWidth":12,"borderColor":"#000000"},
            {"backgroundColor":"transparent","color":"#5ba2eb","borderRadius":10,"borderWidth":12,"borderColor":"#ffffff"}
        ]).as_array().unwrap().clone();

        for preset in &presets {
            let obj = preset.as_object().unwrap();
            let mut details = HashMap::new();
            details.insert("text".to_string(), serde_json::json!("Hello"));
            for (k, v) in obj {
                details.insert(k.clone(), v.clone());
            }
            let clip = clip_with_details(details);
            let style = parse_typography_style(&clip, 1920.0);
            // Every preset key must be consumed by the resolver.
            for (k, v) in obj {
                match k.as_str() {
                    // A transparent legacy backgroundColor means "no
                    // background" (removal state) — it must resolve to None,
                    // not to a transparent paint.
                    "backgroundColor" => {
                        let v = v.as_str().unwrap();
                        if v.eq_ignore_ascii_case("transparent") {
                            assert_eq!(style.background_color, None);
                        } else {
                            assert_eq!(style.background_color.as_deref(), Some(v));
                        }
                    }
                    "color" => assert_eq!(style.color, *v.as_str().unwrap()),
                    "borderRadius" => {
                        assert!((style.border_radius - v.as_f64().unwrap()).abs() < 1e-9)
                    }
                    "borderWidth" => {
                        let bw = v.as_f64().unwrap();
                        let stroke = style.stroke_layers.first().map(|s| s.width);
                        if bw > 0.0 {
                            assert_eq!(
                                stroke,
                                Some(bw),
                                "borderWidth {} must produce a stroke layer",
                                bw
                            );
                        }
                    }
                    "borderColor" => {
                        if let Some(layer) = style.stroke_layers.first() {
                            assert_eq!(layer.color, parse_css_color(v.as_str().unwrap()));
                        }
                    }
                    "boxShadow" => {
                        let shadow = style.shadow_layers.first();
                        assert!(shadow.is_some(), "boxShadow must produce a shadow layer");
                    }
                    _ => {}
                }
            }
        }
    }
}
