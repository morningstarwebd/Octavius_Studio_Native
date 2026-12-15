use super::types::*;
use crate::types::{BoxShadow, Glow, Stroke, TextGradient};
use crate::typography_eval::parse_css_color;
use ner_snapshot::{Clip, ClipType};
use serde_json::Map;

// ─── Helpers ───────────────────────────────────────────────────────────────

fn get<'a>(d: &'a Details, keys: &[&str]) -> Option<&'a serde_json::Value> {
    for k in keys {
        if let Some(v) = d.get(*k) {
            if !v.is_null() {
                return Some(v);
            }
        }
    }
    None
}

fn get_str(d: &Details, keys: &[&str]) -> Option<String> {
    get(d, keys).and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn get_f64(d: &Details, keys: &[&str]) -> Option<f64> {
    get(d, keys).and_then(|v| v.as_f64())
}

/// Tolerant numeric reader — accepts JSON numbers AND editor CSS strings
/// ("5.5px", "5.5", "12"). Mirrors the TS preview `parseFloat(String(v))`:
/// unparseable strings ("normal", "auto", "") yield None → the downstream
/// NaN unset sentinel, NOT silent zero. The Spacing panel writes
/// `letterSpacing`/`wordSpacing` as `"Npx"` and `lineHeight` as String(N)
/// (spacing-section.tsx:49-70, caption-template-apply.ts:60-61); `as_f64()`
/// alone drops all of them.
fn get_f64_lenient(d: &Details, keys: &[&str]) -> Option<f64> {
    match get(d, keys)? {
        serde_json::Value::Number(_) => get(d, keys).and_then(|v| v.as_f64()),
        serde_json::Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                return None;
            }
            let t = t
                .strip_suffix("px")
                .or_else(|| t.strip_suffix("rem"))
                .or_else(|| t.strip_suffix("em"))
                .or_else(|| t.strip_suffix("pt"))
                .unwrap_or(t);
            t.trim().parse::<f64>().ok()
        }
        _ => None,
    }
}

fn get_bool(d: &Details, keys: &[&str]) -> Option<bool> {
    get(d, keys).and_then(|v| v.as_bool())
}

/// Parse a CSS font-weight value: number, numeric string ("700"), or keyword
/// ("bold" → 700, "normal" → 400, …). Presets and the per-word maps carry
/// keyword weights; numeric-only parsing silently dropped them, so preset
/// bold/semibold/etc. exported as Regular while Preview showed the real
/// weight.
pub(crate) fn parse_font_weight_value(v: &serde_json::Value) -> Option<f64> {
    match v {
        serde_json::Value::Number(_) => v.as_f64(),
        serde_json::Value::String(s) => {
            let t = s.trim().trim_end_matches("px").trim();
            if let Ok(n) = t.parse::<f64>() {
                return Some(n);
            }
            match t.to_lowercase().as_str() {
                "thin" => Some(100.0),
                "extralight" | "extra-light" | "ultralight" | "ultra-light" => Some(200.0),
                "light" => Some(300.0),
                "normal" | "regular" | "book" => Some(400.0),
                "medium" => Some(500.0),
                "semibold" | "semi-bold" | "demibold" | "demi-bold" => Some(600.0),
                "bold" => Some(700.0),
                "extrabold" | "extra-bold" | "ultrabold" | "ultra-bold" => Some(800.0),
                "black" | "heavy" => Some(900.0),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Fold a per-effect-layer opacity into an RGBA color (Preview helper
/// `applyOpacityToColor` → `rgba(r,g,b,a)`).
fn fold_layer_rgba(color: RgbaIR, opacity: f64) -> RgbaIR {
    let a = (color.3 as f64 / 255.0) * opacity.clamp(0.0, 1.0);
    RgbaIR(color.0, color.1, color.2, (a * 255.0).round() as u8)
}

/// Same fold for the [u8;4] color form used by downstream layer structs.
fn fold_layer_opacity(color: [u8; 4], opacity: f64) -> [u8; 4] {
    let a = (color[3] as f64 / 255.0) * opacity.clamp(0.0, 1.0);
    [color[0], color[1], color[2], (a * 255.0).round() as u8]
}

/// A layer/object is disabled only when `enabled` is explicitly `false`.
/// A missing (or non-boolean) `enabled` retains the layer — TS parity:
/// every preview surface skips only explicit `enabled === false`.
fn object_explicitly_disabled(o: &serde_json::Map<String, serde_json::Value>) -> bool {
    matches!(o.get("enabled").and_then(|e| e.as_bool()), Some(false))
}

/// Normalize an editor `effects.<kind>` entry to the concrete effect object.
/// The editor stores effects as `{ enabled, layers: [ { ... } ] }`, so we
/// resolve the first *eligible* layer (explicitly disabled layers are
/// skipped; TXT-013/D1). A wrapper with explicit `enabled: false` disables
/// the whole entry. When no `layers` array is present, fall back to the
/// entry itself (the legacy single-object shape), unless it is explicitly
/// disabled.
fn effect_entry(v: &serde_json::Value) -> Option<&serde_json::Map<String, serde_json::Value>> {
    let o = v.as_object()?;
    if let Some(a) = o.get("layers").and_then(|l| l.as_array()) {
        if object_explicitly_disabled(o) {
            return None;
        }
        return a
            .iter()
            .filter_map(|e| e.as_object())
            .find(|layer| !object_explicitly_disabled(layer));
    }
    if object_explicitly_disabled(o) {
        return None;
    }
    Some(o)
}

pub(crate) fn parse_color(s: &str) -> Option<RgbaIR> {
    let s = s.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("transparent") {
        return None;
    }
    let hex = s.strip_prefix('#').unwrap_or(s);
    let bytes = match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            [r, g, b, 255]
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            [r, g, b, a]
        }
        _ => return None,
    };
    Some(RgbaIR(bytes[0], bytes[1], bytes[2], bytes[3]))
}

fn parse_font_style(s: &str) -> Option<FontStyleIR> {
    match s.to_ascii_lowercase().as_str() {
        "italic" => Some(FontStyleIR::Italic),
        "oblique" => Some(FontStyleIR::Oblique),
        "normal" | "regular" => Some(FontStyleIR::Regular),
        _ => None,
    }
}

/// Face-identity inference: when the PostScript/family name itself encodes
/// an italic/oblique face (e.g. "AnonymousPro-Italic", "InstrumentSerifItalic"),
/// the face *is* italic. This mirrors the browser, which renders the italic
/// file regardless of `font-style`. Called "face-identity inference" to
/// distinguish it from synthetic style.
fn face_encodes_italic(ps: Option<&str>, family: Option<&str>) -> bool {
    let mut buf = String::new();
    if let Some(p) = ps {
        buf.push_str(&p.to_ascii_lowercase());
        buf.push(' ');
    }
    if let Some(f) = family {
        buf.push_str(&f.to_ascii_lowercase());
    }
    buf.contains("italic") || buf.contains("oblique")
}

fn parse_align(s: &str) -> Option<TextAlignIR> {
    match s.to_ascii_lowercase().as_str() {
        "left" => Some(TextAlignIR::Left),
        "center" | "centre" => Some(TextAlignIR::Center),
        "right" => Some(TextAlignIR::Right),
        _ => None,
    }
}

fn resolve_fill(d: &Details) -> Option<FillIR> {
    // Gradient takes precedence when present AND enabled. Preview gates on
    // `gradient?.enabled` before applying the gradient fill (styles.ts:325);
    // the editor keeps the {colorA,colorB,angle} object alive after toggling
    // the switch OFF, so presence of colors alone is not enough.
    let grad = get(
        d,
        &[
            "textGradient",
            "text_gradient",
            "fillGradient",
            "fill_gradient",
        ],
    );
    if let Some(g) = grad.and_then(|v| v.as_object()) {
        let enabled = g.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true);
        if enabled {
            let color_a = get(g, &["colorA", "color_a", "from"])
                .and_then(|v| v.as_str())
                .as_deref()
                .and_then(parse_color);
            let color_b = get(g, &["colorB", "color_b", "to"])
                .and_then(|v| v.as_str())
                .as_deref()
                .and_then(parse_color);
            if let (Some(a), Some(b)) = (color_a, color_b) {
                let angle = get_f64(g, &["angle"]).unwrap_or(90.0);
                let kind = get_str(g, &["type", "kind"]).unwrap_or_else(|| "linear".to_string());
                return Some(FillIR::Gradient {
                    stops: vec![(0.0, a), (1.0, b)],
                    angle,
                    kind,
                    origin: GradientOriginIR::Text,
                    units: GradientUnitsIR::ObjectBoundingBox,
                });
            }
        }
    }
    get(
        d,
        &[
            "color",
            "fillColor",
            "fill_color",
            "textColor",
            "text_color",
        ],
    )
    .and_then(|v| v.as_str())
    .as_deref()
    .and_then(parse_color)
    .map(FillIR::Solid)
}

/// Single authority for "does this clip have a visible box background".
///
/// Two editor controls write background state:
///   • Subtitle BackgroundSection — `boxBackgroundEnabled` flag + `boxColor`
///     etc. Removing the effect writes the flag to `false` and LEAVES the
///     color keys in details so settings survive a re-enable
///     (background-section.tsx only toggles the boolean).
///   • Text AppearanceSection BG toggle — stores state directly in
///     `backgroundColor` ("#000000" on, "transparent" off;
///     appearance-section.tsx:559-567).
///
/// Presence of a color value therefore proves nothing about enablement.
/// Preview gates strictly (styles.ts:278, preview-evaluation.ts:287,
/// caption-word-evaluator.ts boxBackgroundOn); any presence-based check on
/// the export side resurrects removed backgrounds — the stale-state bug where
/// "Remove Background" disappears in Preview but persists in export, and a
/// newly applied effect renders ON TOP of the old one.
pub(crate) fn box_background_visible(d: &Details) -> bool {
    box_background_visible_from(
        get_bool(d, &["boxBackgroundEnabled", "box_background_enabled"]),
        get_str(d, &["backgroundColor"]).as_deref(),
    )
}

/// Keyless core of [`box_background_visible`] so resolvers holding raw
/// `HashMap` details (e.g. `typography_eval::resolve_word_box`) share the
/// exact same authority without a type conversion.
pub(crate) fn box_background_visible_from(flag: Option<bool>, legacy_bg: Option<&str>) -> bool {
    if flag.unwrap_or(false) {
        return true;
    }
    match legacy_bg {
        Some(s) => !s.trim().is_empty() && !s.eq_ignore_ascii_case("transparent"),
        None => false,
    }
}

fn resolve_box(d: &Details) -> BoxIR {
    let enabled = box_background_visible(d);
    if !enabled {
        return BoxIR {
            enabled: false,
            fill: None,
            opacity: 1.0,
            padding_x: None,
            padding_y: None,
            radius_tl: None,
            radius_tr: None,
            radius_bl: None,
            radius_br: None,
            border: None,
            shadow: None,
        };
    }
    let fill = get_str(d, &["boxColor", "box_color"])
        .as_deref()
        .and_then(parse_color)
        .map(FillIR::Solid);
    let border = {
        let bw = get_f64(d, &["boxBorderWidth", "box_border_width"]).unwrap_or(0.0);
        (bw > 0.0).then(|| BorderIR {
            width: bw,
            color: get_str(d, &["boxBorderColor", "box_border_color"])
                .as_deref()
                .and_then(parse_color)
                .unwrap_or(RgbaIR(255, 255, 255, 255)),
        })
    };
    let shadow = {
        // Box shadow comes ONLY from the editor's box-shadow controls
        // (`boxShadow2` modern / `boxShadow` legacy). `effects.shadow` is the
        // editor's TEXT Shadow control — Preview renders it as CSS text-shadow
        // on the glyphs (styles.ts:208-222), never on the box. Feeding it into
        // the box model mis-renders glyph shadows as box shadows and erases
        // the glyph shadow. Carried separately via `glyph_shadow_layers`.
        get(d, &["boxShadow2", "box_shadow2", "boxShadow", "box_shadow"])
            .and_then(effect_entry)
            .and_then(|o| {
                // Honor the editor's boxShadow2.enabled flag (background-section).
                let enabled = o.get("enabled").and_then(|e| e.as_bool()).unwrap_or(true);
                enabled.then(|| ShadowIR {
                    x: get_f64(o, &["x"]).unwrap_or(0.0),
                    y: get_f64(o, &["y"]).unwrap_or(0.0),
                    blur: get_f64(o, &["blur"]).unwrap_or(0.0),
                    color: fold_layer_rgba(
                        get_str(o, &["color"])
                            .as_deref()
                            .and_then(parse_color)
                            .unwrap_or(RgbaIR(0, 0, 0, 255)),
                        get_f64(o, &["opacity"]).unwrap_or(1.0),
                    ),
                })
            })
    };
    BoxIR {
        enabled: true,
        fill,
        // Clip-level box opacity default must match BOTH the per-word IR box
        // override (`resolve_word_box_override`, 0.8) and the evaluator's
        // `resolve_word_box`/`caption_group_box` (0.8), which mirror the editor
        // UI default (`boxOpacity` defaults to 0.8). A 1.0 default here created a
        // silent 1.0 -> 0.8 divergence between the IR and the rendered box — the
        // same field read by two resolvers with two defaults. No conversion
        // allowed: Snapshot = IR = Eval = RendererInput.
        opacity: get_f64(d, &["boxOpacity", "box_opacity"]).unwrap_or(0.8),
        padding_x: get_f64(d, &["boxPaddingX", "box_padding_x"]),
        padding_y: get_f64(d, &["boxPaddingY", "box_padding_y"]),
        radius_tl: get_f64(d, &["boxRadiusTL", "box_radius_tl"]),
        radius_tr: get_f64(d, &["boxRadiusTR", "box_radius_tr"]),
        radius_bl: get_f64(d, &["boxRadiusBL", "box_radius_bl"]),
        radius_br: get_f64(d, &["boxRadiusBR", "box_radius_br"]),
        border,
        shadow,
    }
}

fn resolve_transform(clip: &Clip) -> TransformIR {
    let t = &clip.transform;
    TransformIR {
        x: t.x,
        y: t.y,
        scale_x: t.scale_x,
        scale_y: t.scale_y,
        rotation: t.rotate,
        anchor_x: t.anchor_x,
        anchor_y: t.anchor_y,
        skew_x: None,
        skew_y: None,
        flip_x: t.flip_x,
        flip_y: t.flip_y,
        opacity: t.opacity,
    }
}

/// Read the enabled `layers[]` of an `effects.<key>` entry (single source for
/// stroke/glow/shadow multi-layer resolution).
fn read_effect_layers(
    fx: Option<&Map<String, serde_json::Value>>,
    key: &str,
) -> Vec<serde_json::Value> {
    fx.and_then(|o| o.get(key))
        .and_then(|v| v.as_object())
        .and_then(|o| {
            o.get("enabled")
                .and_then(|e| e.as_bool())
                .unwrap_or(false)
                .then_some(())
        })
        .and_then(|_| {
            let obj = fx.and_then(|o| o.get(key)).and_then(|v| v.as_object())?;
            obj.get("layers").and_then(|l| l.as_array()).map(|a| {
                a.iter()
                    .filter(|layer| {
                        !matches!(
                            layer.as_object().map(object_explicitly_disabled),
                            Some(true)
                        )
                    })
                    .cloned()
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// Build the canonical `TextRenderIR` from editor `clip.details`, explicitly,
/// with no inference. Required-field presence is checked separately by
/// [`validate_text_render_ir`].
pub fn build_text_render_ir(clip: &Clip) -> TextRenderIR {
    // `clip.details` is a `HashMap`; nested objects from `as_object()` are a
    // `Map`. Normalize to `Map` once so every helper call is uniform.
    let d: Details = clip
        .details
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let d = &d;
    let text = get_str(d, &["text"]).unwrap_or_default();

    // — Face-identity inference (R2) —
    // A picked italic face writes `fontFamily = "AnonymousPro-Italic"` with no
    // `fontStyle`; the browser renders the italic file. Legacy snapshots carry
    // `fontStyle:"normal"` from adapter injection. The face *is* italic, so
    // `fontStyle:"normal"` must not suppress it (matches browser). Explicit
    // `italic`/`oblique` always wins; face-identity wins over absent/normal.
    let raw_ps = get_str(
        d,
        &["postScriptName", "postscript_name", "fontPostScriptName"],
    );
    let raw_family = get_str(d, &["fontFamily", "font_family"]);
    let explicit_style =
        get_str(d, &["fontStyle", "font_style"]).and_then(|s| parse_font_style(&s));
    let inferred_italic = face_encodes_italic(raw_ps.as_deref(), raw_family.as_deref());
    let resolved_style = match explicit_style {
        Some(FontStyleIR::Italic) | Some(FontStyleIR::Oblique) => explicit_style,
        _ if inferred_italic => Some(FontStyleIR::Italic),
        other => other,
    };

    let font = FontIR {
        family: raw_family,
        postscript_name: raw_ps,
        // The editor may emit weight as number (400) OR string ("700"); both
        // must parse (lenient reader).
        weight: get(d, &["fontWeight", "font_weight"])
            .and_then(|v| parse_font_weight_value(&v))
            .map(|w| w as u16),
        style: resolved_style,
        size: get_f64(d, &["fontSize", "font_size"]),
        // Spacing fields: the editor's Spacing panel writes these as CSS
        // strings ("5.5px" / "1.4") — see get_f64_lenient.
        line_height: get_f64_lenient(d, &["lineHeight", "line_height"]),
        letter_spacing: get_f64_lenient(d, &["letterSpacing", "letter_spacing"]),
        word_spacing: get_f64_lenient(d, &["wordSpacing", "word_spacing"]),
        alignment: get_str(d, &["textAlign", "text_align"]).and_then(|s| parse_align(&s)),
    };

    let fill = resolve_fill(d);
    let color_raw = get_str(
        d,
        &[
            "color",
            "fillColor",
            "fill_color",
            "textColor",
            "text_color",
        ],
    );

    let decorations = DecorationsIR {
        underline: get_str(d, &["textDecoration", "text_decoration", "decoration"])
            .map(|s| s.contains("underline"))
            .unwrap_or(false),
        strikethrough: get_str(d, &["textDecoration", "text_decoration", "decoration"])
            .map(|s| s.contains("line-through"))
            .unwrap_or(false),
    };

    let stroke = {
        let w = get_f64(
            d,
            &["strokeWidth", "stroke_width", "borderWidth", "border_width"],
        )
        .unwrap_or(0.0);
        get_str(
            d,
            &["strokeColor", "stroke_color", "borderColor", "border_color"],
        )
        .as_deref()
        .and_then(parse_color)
        .or_else(|| {
            get(d, &["stroke", "strokes", "effects"])
                .and_then(|v| v.as_object())
                .and_then(|o| get_str(o, &["color"]))
                .as_deref()
                .and_then(parse_color)
        })
        .map(|c| StrokeIR { width: w, color: c })
        .filter(|s| s.width > 0.0)
    };

    let shadow = {
        // Legacy glyph shadow family (textShadow / text_shadow / shadow /
        // shadows). Accepts the object shape, the `{enabled, layers:[...]}`
        // wrapper, or a bare single-element array. The modern `effects.shadow`
        // layers are resolved separately into `glyph_shadow_layers` — reading
        // them here too would double-apply.
        get(d, &["textShadow", "text_shadow", "shadow", "shadows"])
            .and_then(|v| {
                effect_entry(&v).or_else(|| {
                    v.as_array().and_then(|a| {
                        a.iter()
                            .filter_map(|e| e.as_object())
                            .find(|o| !object_explicitly_disabled(o))
                    })
                })
            })
            .map(|o| ShadowIR {
                x: get_f64(o, &["x"]).unwrap_or(0.0),
                y: get_f64(o, &["y"]).unwrap_or(0.0),
                blur: get_f64(o, &["blur"]).unwrap_or(0.0),
                color: get_str(o, &["color"])
                    .as_deref()
                    .and_then(parse_color)
                    .unwrap_or(RgbaIR(0, 0, 0, 255)),
            })
    };

    let glow = {
        // Legacy single-object glow (`glow`/`glows`). The modern
        // `effects.glow` multi-layer form is resolved into `glow_layers`
        // below — reading it here too would double-apply.
        //
        // Radius parity with the two legacy DOM consumers:
        //   • captions (caption-word-renderer.tsx legacy branch): clamp 14,
        //     × intensity, + spread.
        //   • plain text (styles.ts legacy branch): raw blur only — intensity
        //     and spread are not consumed there.
        let legacy_is_caption =
            matches!(clip.clip_type, ClipType::Caption) || d.contains_key("wordBehavior");
        get(d, &["glow", "glows"]).and_then(effect_entry).map(|o| {
            let intensity = get_f64(o, &["intensity"]).unwrap_or(1.0).max(0.0);
            let radius = get_f64(o, &["radius", "blur"]).unwrap_or(0.0).max(0.0);
            let spread = get_f64(o, &["spread"]).unwrap_or(0.0).max(0.0);
            GlowIR {
                amount: get_f64(o, &["amount", "opacity"]).unwrap_or(1.0),
                radius: if legacy_is_caption {
                    radius.min(14.0) * intensity + spread
                } else {
                    radius
                },
                color: get_str(o, &["color"])
                    .as_deref()
                    .and_then(parse_color)
                    .unwrap_or(RgbaIR(255, 255, 255, 255)),
            }
        })
    };

    let words = parse_words(d);

    // ── Gap fields: the full style surface, resolved here so this IR is the
    // ── ONLY reader of `clip.details`. Every downstream consumer derives from
    // ── it (no second resolver in the evaluator).
    // `background_color` is the WORD-level box-fill source: it is inherited by
    // every word (typography_eval) and consumed as `bg_fallback` by
    // `resolve_word_box`. It must follow Preview's word-level rule
    // (caption-word-evaluator.ts boxBackgroundOn): only visible when the
    // modern flag is on (color: boxColor ?? backgroundColor) or the legacy key
    // itself carries a non-transparent color (AppearanceSection toggle). A
    // bare leftover `boxColor` with the flag OFF must NOT surface — that is
    // exactly the removed-background resurrection fixed by
    // `box_background_visible`.
    let background_color = if box_background_visible(d) {
        let c = get_str(d, &["boxColor", "box_color"]).or_else(|| get_str(d, &["backgroundColor"]));
        c.filter(|s| !s.trim().is_empty() && !s.eq_ignore_ascii_case("transparent"))
    } else {
        None
    };
    let background_opacity =
        get_f64(d, &["backgroundOpacity", "boxOpacity", "box_opacity"]).unwrap_or(0.0);
    let border_radius = get_f64(d, &["borderRadius", "boxRadius", "box_radius"]).unwrap_or(0.0);
    // TXT-016 (D4): the scalar is a DERIVED view of canonical quantity A
    // (resolved padX) — box ?? container ?? legacy scalar ?? 16. It no
    // longer resolves its own precedence. Explicit 0 at any slot wins;
    // null/non-numeric counts as absent at ITS slot (per-key probing —
    // get_f64 stops at the first present key regardless of type, which
    // would let a malformed string block the fallthrough).
    let padding = [
        "boxPaddingX",
        "box_padding_x",
        "containerPaddingX",
        "padding",
    ]
    .iter()
    .find_map(|k| {
        d.get(*k)
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite())
    })
    .unwrap_or(16.0);
    let box_shadow = get(d, &["boxShadow2", "boxShadow"])
        .and_then(effect_entry)
        .and_then(|o| {
            o.get("enabled")
                .and_then(|e| e.as_bool())
                .unwrap_or(true)
                .then(|| BoxShadow {
                    x: get_f64(o, &["x"]).unwrap_or(0.0),
                    y: get_f64(o, &["y"]).unwrap_or(0.0),
                    blur: get_f64(o, &["blur"]).unwrap_or(0.0),
                    color: fold_layer_opacity(
                        parse_css_color(
                            o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000"),
                        ),
                        get_f64(o, &["opacity"]).unwrap_or(1.0),
                    ),
                })
        });
    let fx = d.get("effects").and_then(|v| v.as_object());
    let mut stroke_layers: Vec<Stroke> = read_effect_layers(fx, "stroke")
        .iter()
        .filter_map(|l| {
            l.as_object().map(|o| Stroke {
                width: get_f64(o, &["width"]).unwrap_or(1.0),
                color: fold_layer_opacity(
                    parse_css_color(o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000")),
                    get_f64(o, &["opacity"]).unwrap_or(1.0),
                ),
            })
        })
        .collect();
    // Effect outline layers (effects.outline.layers[]) — Preview's outer
    // transparent-fill text stroke wrapper. Distinct from centered strokes.
    let outline_layers: Vec<Stroke> = read_effect_layers(fx, "outline")
        .iter()
        .filter_map(|l| {
            l.as_object().map(|o| Stroke {
                width: get_f64(o, &["width"]).unwrap_or(2.0),
                color: fold_layer_opacity(
                    parse_css_color(o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000")),
                    get_f64(o, &["opacity"]).unwrap_or(1.0),
                ),
            })
        })
        .collect();
    // Glyph text shadows — the editor's Text Shadow control (effects.shadow).
    // Preview renders these as CSS `text-shadow` on the glyphs, NOT as a box
    // shadow. They land on per-word `word_shadow` in the evaluator.
    // Layer opacity defaults to 0.5 — Preview's shadow branch uses
    // `l.opacity ?? 0.5` (styles.ts), so legacy layers without an explicit
    // opacity exported twice as intense as the preview showed.
    let glyph_shadow_layers: Vec<ShadowIR> = read_effect_layers(fx, "shadow")
        .iter()
        .filter_map(|l| {
            l.as_object().map(|o| ShadowIR {
                x: get_f64(o, &["x"]).unwrap_or(0.0),
                y: get_f64(o, &["y"]).unwrap_or(0.0),
                blur: get_f64(o, &["blur"]).unwrap_or(0.0),
                color: fold_layer_rgba(
                    get_str(o, &["color"])
                        .as_deref()
                        .and_then(parse_color)
                        .unwrap_or(RgbaIR(0, 0, 0, 255)),
                    get_f64(o, &["opacity"]).unwrap_or(0.5),
                ),
            })
        })
        .collect();
    // A top-level `borderWidth`/`borderColor` (or `strokeWidth`/`strokeColor`)
    // is the editor's single-stroke form and must surface as a stroke layer.
    let border_stroke = {
        let w = get_f64(
            d,
            &["strokeWidth", "stroke_width", "borderWidth", "border_width"],
        )
        .unwrap_or(0.0);
        get_str(
            d,
            &["strokeColor", "stroke_color", "borderColor", "border_color"],
        )
        .as_deref()
        .map(parse_css_color)
        .map(|c| Stroke { width: w, color: c })
        .filter(|s| s.width > 0.0)
    };
    if let Some(s) = border_stroke {
        stroke_layers.push(s);
    }
    // Modern glow layers emit the EXACT text-shadow stack Preview builds:
    //   • captions (caption-word-renderer.tsx:533-544): two shadows per layer,
    //     radius clamped to 14 before intensity, spread added after, second
    //     pass × 0.4:
    //       `0 0 (min(blur,14)*intensity+spread) px C, 0 0 R*0.4 px C`
    //   • plain text (styles.ts:224-235): no clamp, second pass × 0.5.
    // Each entry is painted as an independent zero-offset gaussian of the run
    // silhouette (sigma = radius/2), so N entries == N CSS shadows. `spread`
    // widens BOTH passes because the DOM folds it into the shared radius R
    // before the ×0.4/×0.5 second pass is derived.
    let is_caption = matches!(clip.clip_type, ClipType::Caption) || d.contains_key("wordBehavior");
    let glow_layers: Vec<Glow> = read_effect_layers(fx, "glow")
        .iter()
        .flat_map(|l| {
            let o = match l.as_object() {
                Some(o) => o,
                None => return Vec::new(),
            };
            let intensity = get_f64(o, &["intensity"]).unwrap_or(1.0).max(0.0);
            let blur = get_f64(o, &["blur"]).unwrap_or(18.0).max(0.0);
            let spread = get_f64(o, &["spread"]).unwrap_or(0.0).max(0.0);
            let amount = get_f64(o, &["opacity"]).unwrap_or(1.0).clamp(0.0, 1.0);
            let color =
                parse_css_color(o.get("color").and_then(|v| v.as_str()).unwrap_or("#ffffff"));
            let r = if is_caption { blur.min(14.0) } else { blur } * intensity + spread;
            vec![
                Glow {
                    amount,
                    radius: r,
                    color,
                },
                Glow {
                    amount,
                    radius: r * if is_caption { 0.4 } else { 0.5 },
                    color,
                },
            ]
        })
        .collect();
    // Box shadow layers come ONLY from the editor's box-shadow sources
    // (`boxShadow` legacy object). `effects.shadow` is the editor's TEXT
    // Shadow control (glyph shadow) and must NOT leak onto the box — it is
    // carried separately via `glyph_shadow_layers`.
    let mut shadow_layers: Vec<BoxShadow> = Vec::new();
    if shadow_layers.is_empty() {
        if let Some(o) = d.get("boxShadow").and_then(|v| v.as_object()) {
            shadow_layers.push(BoxShadow {
                x: get_f64(o, &["x"]).unwrap_or(0.0),
                y: get_f64(o, &["y"]).unwrap_or(0.0),
                blur: get_f64(o, &["blur"]).unwrap_or(0.0),
                color: fold_layer_opacity(
                    parse_css_color(o.get("color").and_then(|v| v.as_str()).unwrap_or("#000000")),
                    get_f64(o, &["opacity"]).unwrap_or(1.0),
                ),
            });
        }
    }
    // Box gradient (boxStyle == "gradient" + colors). Gated on the Fill
    // dropdown value, mirroring Preview: stale boxGradientType/ColorA keys
    // (left behind by the editor's "Reset to defaults") must NOT resurrect a
    // gradient when boxStyle is back to "solid".
    let background_gradient = (get_str(d, &["boxStyle", "box_style"]).as_deref()
        == Some("gradient"))
    .then(|| {
        d.get("boxGradientType")
            .and_then(|v| v.as_str())
            .map(|kind| TextGradient {
                kind: kind.to_string(),
                angle: get_f64(d, &["boxGradientAngle"]).unwrap_or(90.0),
                stops: vec![
                    (
                        0.0,
                        parse_css_color(
                            d.get("boxGradientColorA")
                                .and_then(|v| v.as_str())
                                .unwrap_or("#000000"),
                        ),
                    ),
                    (
                        1.0,
                        parse_css_color(
                            d.get("boxGradientColorB")
                                .and_then(|v| v.as_str())
                                .unwrap_or("#000000"),
                        ),
                    ),
                ],
            })
    })
    .flatten();
    let max_width = get_f64(d, &["maxWidth"])
        .or_else(|| get_f64(d, &["width"]))
        .unwrap_or(0.0);
    let word_break = get_str(d, &["wordBreak"]).unwrap_or_else(|| "normal".to_string());
    let writing_mode = get_str(d, &["writingMode"]).unwrap_or_else(|| "horizontal-tb".to_string());
    let text_transform = get_str(d, &["textTransform"]).unwrap_or_else(|| "none".to_string());

    TextRenderIR {
        text,
        font,
        fill,
        decorations,
        stroke,
        shadow,
        glow,
        r#box: resolve_box(d),
        transform: resolve_transform(clip),
        words,
        color_raw,
        background_color,
        background_opacity,
        border_radius,
        padding,
        box_shadow,
        stroke_layers,
        glow_layers,
        shadow_layers,
        glyph_shadow_layers,
        outline_layers,
        background_gradient,
        max_width,
        word_break,
        writing_mode,
        text_transform,
    }
}

fn parse_words(d: &Details) -> Vec<WordIR> {
    let raw = get(d, &["words"]).and_then(|v| v.as_array());
    let mut out = Vec::new();
    if let Some(arr) = raw {
        for w in arr {
            if let Some(o) = w.as_object() {
                let text = get_str(o, &["word", "text"]).unwrap_or_default();
                let start_ms = get_f64(o, &["start", "startMs", "start_ms"]);
                let end_ms = get_f64(o, &["end", "endMs", "end_ms"]);
                let font = {
                    let family = get_str(o, &["fontFamily", "font_family"]);
                    let weight = get(o, &["fontWeight", "font_weight"])
                        .and_then(|v| parse_font_weight_value(&v))
                        .map(|w| w as u16);
                    let style =
                        get_str(o, &["fontStyle", "font_style"]).and_then(|s| parse_font_style(&s));
                    if family.is_some() || weight.is_some() || style.is_some() {
                        Some(FontIR {
                            family,
                            postscript_name: None,
                            weight,
                            style,
                            size: get_f64(o, &["fontSize", "font_size"]),
                            line_height: None,
                            letter_spacing: None,
                            word_spacing: None,
                            alignment: None,
                        })
                    } else {
                        None
                    }
                };
                let fill = get_str(o, &["color", "fillColor", "fill_color"])
                    .as_deref()
                    .and_then(parse_color)
                    .map(FillIR::Solid);
                let box_override = {
                    let on = get_bool(o, &["boxBackgroundEnabled", "box_background_enabled"])
                        .unwrap_or(false)
                        || get_str(o, &["boxColor", "box_color"]).is_some();
                    if on {
                        Some(BoxIR {
                            enabled: true,
                            fill: get_str(o, &["boxColor", "box_color"])
                                .as_deref()
                                .and_then(parse_color)
                                .map(FillIR::Solid),
                            opacity: get_f64(o, &["boxOpacity", "box_opacity"]).unwrap_or(0.8),
                            padding_x: get_f64(o, &["boxPaddingX", "box_padding_x"]),
                            padding_y: get_f64(o, &["boxPaddingY", "box_padding_y"]),
                            radius_tl: get_f64(o, &["boxRadiusTL", "box_radius_tl"]),
                            radius_tr: get_f64(o, &["boxRadiusTR", "box_radius_tr"]),
                            radius_bl: get_f64(o, &["boxRadiusBL", "box_radius_bl"]),
                            radius_br: get_f64(o, &["boxRadiusBR", "box_radius_br"]),
                            border: None,
                            shadow: None,
                        })
                    } else {
                        None
                    }
                };
                out.push(WordIR {
                    text,
                    start_ms,
                    end_ms,
                    font,
                    fill,
                    stroke: None,
                    shadow: None,
                    glow: None,
                    box_override,
                    transform: None,
                });
            }
        }
    }
    out
}

// ─── Parity matrix (Phase 2) ────────────────────────────────────────────────
//
// Compares the canonical IR (the explicit editor truth) against whatever the
// native pipeline actually produced (Eval/Graph/Render). Any drift means the
// native layer INFERRED or DEFAULTED a property the editor sent — which is now
// a hard parity failure instead of a silently-wrong render.
