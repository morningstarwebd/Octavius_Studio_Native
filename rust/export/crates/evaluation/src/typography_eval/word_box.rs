use std::collections::HashMap;

use ner_snapshot::Clip;

use super::*;
use crate::types::*;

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
    // TXT-016 (D4) padding resolution — TWO separate quantities:
    //   clip-level (A): boxPaddingX/Y ?? containerPaddingX/Y ??
    //     padding(X only) ?? (16, 8). Plain text and captions share the
    //     (16, 8) default (the old plain (16, 16) diverged from every TS
    //     surface and was only masked by adapter injection).
    //   per-word (C): ONLY the word entry's boxPaddingX/Y ?? (8, 4) —
    //     clip container padding never inherits into a word pill
    //     (Preview parity: caption-word-renderer per-word span).
    // Explicit 0 is preserved; null/non-numeric counts as absent
    // (as_f64 semantics), never coerced.
    let details_num = |keys: &[&str]| -> Option<f64> {
        keys.iter()
            .find_map(|k| details.get(*k).and_then(|v| v.as_f64()))
            .filter(|v| v.is_finite())
    };
    let word_num = |keys: &[&str]| -> Option<f64> {
        per_word.and_then(|o| {
            keys.iter()
                .find_map(|k| o.get(*k).and_then(|v| v.as_f64()))
                .filter(|v| v.is_finite())
        })
    };
    let (padding_x, padding_y) = if per_word.is_some() {
        (
            word_num(&["boxPaddingX", "box_padding_x"]).unwrap_or(8.0),
            word_num(&["boxPaddingY", "box_padding_y"]).unwrap_or(4.0),
        )
    } else {
        (
            details_num(&["boxPaddingX", "box_padding_x"])
                .or_else(|| details_num(&["containerPaddingX"]))
                .or_else(|| details_num(&["padding"]))
                .unwrap_or(16.0),
            details_num(&["boxPaddingY", "box_padding_y"])
                .or_else(|| details_num(&["containerPaddingY"]))
                .unwrap_or(8.0),
        )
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
    // TEXT-001(a): deterministic ranked selection instead of last-match-
    // wins over project.fonts. A bare family request wants the canonical
    // regular face closest to weight 400; an explicit italic/oblique
    // request wants the italic face closest to 400. Ties break on the
    // PostScript name, so registry order can never change the result.
    let requested = clip
        .details
        .get("fontStyle")
        .and_then(|v| v.as_str())
        .map(crate::text_renderer::canonical_style_name)
        .unwrap_or_else(|| "regular".to_string());
    let mut candidates: Vec<(u16, String, String)> = project
        .fonts
        .iter()
        .filter(|f| {
            canonical_family_key(&infer_font_family_from_postscript(&f.post_script_name))
                == family
        })
        .map(|f| {
            (
                infer_font_weight_from_name(&f.post_script_name, &f.name),
                infer_font_style_from_name(&f.post_script_name, &f.name),
                f.post_script_name.clone(),
            )
        })
        .collect();
    candidates.sort_by_key(|(w, st, ps)| {
        (
            u8::from(crate::text_renderer::canonical_style_name(st) != requested),
            (*w as i32 - 400).unsigned_abs(),
            ps.clone(),
        )
    });
    candidates.into_iter().next().map(|(w, st, _)| (w, st))
}
