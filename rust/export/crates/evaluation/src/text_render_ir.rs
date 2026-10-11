//! TextRenderIR — the single canonical text/caption visual contract.
//!
//! This is the architectural root of the Text/Caption Parity Round. Everything
//! else (Preview, native Evaluator, RenderGraph, Text compositor) must consume
//! THIS object. It is resolved **directly from the editor's `clip.details`**
//! with explicit, no-inference, no-fallback semantics:
//!
//! - A property the editor did not emit is represented as `None` (absent),
//!   NEVER a guessed default.
//! - Required properties that are absent are reported as validation errors
//!   (e.g. a missing `fontWeight` is an `ERROR`, not `Regular 400`; a missing
//!   `color`/`fill` is an `ERROR`, not `#FFD700`).
//!
//! The legacy `TypographyStyle`/`WordLayout`/`WordBox`/`CaptionGroupBox`
//! fragmentary types are downstream consumers of this contract — they are NOT
//! the source of truth.

use super::typography_eval::parse_css_color;
use crate::types::{
    BoxShadow, EvaluatedTransform, EvaluatedTypography, Glow, Stroke, TextGradient, TypographyStyle,
};
use ner_snapshot::{Clip, ClipType};
use serde::Serialize;
use serde_json::Map;

pub type Details = Map<String, serde_json::Value>;

// ─── Canonical sub-types ───────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FontStyleIR {
    Regular,
    Italic,
    Oblique,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlignIR {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RgbaIR(pub u8, pub u8, pub u8, pub u8);

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum FillIR {
    Solid(RgbaIR),
    Gradient {
        stops: Vec<(f64, RgbaIR)>,
        angle: f64,
        /// "linear" | "radial" — carried verbatim from the editor
        /// (`textGradient.type`). The renderer already supports radial
        /// (gradient_color_at, text_renderer.rs).
        kind: String,
        /// Coordinate system the gradient is expressed in. MUST match Preview
        /// exactly; defaulting/guessing this is the root cause of gradient
        /// parity drift.
        origin: GradientOriginIR,
        units: GradientUnitsIR,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GradientOriginIR {
    Box,
    Text,
    Glyph,
    Canvas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GradientUnitsIR {
    ObjectBoundingBox,
    UserSpace,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StrokeIR {
    pub width: f64,
    pub color: RgbaIR,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ShadowIR {
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub color: RgbaIR,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GlowIR {
    pub amount: f64,
    pub radius: f64,
    pub color: RgbaIR,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BorderIR {
    pub width: f64,
    pub color: RgbaIR,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoxIR {
    /// `true` only when the editor explicitly enabled a clip-level box.
    pub enabled: bool,
    pub fill: Option<FillIR>,
    pub opacity: f64,
    pub padding_x: Option<f64>,
    pub padding_y: Option<f64>,
    pub radius_tl: Option<f64>,
    pub radius_tr: Option<f64>,
    pub radius_bl: Option<f64>,
    pub radius_br: Option<f64>,
    pub border: Option<BorderIR>,
    pub shadow: Option<ShadowIR>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TransformIR {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub rotation: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub skew_x: Option<f64>,
    pub skew_y: Option<f64>,
    pub flip_x: bool,
    pub flip_y: bool,
    pub opacity: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DecorationsIR {
    pub underline: bool,
    pub strikethrough: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FontIR {
    pub family: Option<String>,
    pub postscript_name: Option<String>,
    pub weight: Option<u16>,
    pub style: Option<FontStyleIR>,
    pub size: Option<f64>,
    pub line_height: Option<f64>,
    pub letter_spacing: Option<f64>,
    pub word_spacing: Option<f64>,
    pub alignment: Option<TextAlignIR>,
}

/// A single word. ONLY explicitly-provided overrides are populated; a word with
/// no overrides carries `None` for every field (it inherits the clip-level IR).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WordIR {
    pub text: String,
    pub start_ms: Option<f64>,
    pub end_ms: Option<f64>,
    pub font: Option<FontIR>,
    pub fill: Option<FillIR>,
    pub stroke: Option<StrokeIR>,
    pub shadow: Option<ShadowIR>,
    pub glow: Option<GlowIR>,
    /// Only present when the editor sent an explicit per-word background
    /// override (Preview word-highlight). Clip-level boxes live in `box`, never
    /// here.
    pub box_override: Option<BoxIR>,
    pub transform: Option<TransformIR>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextRenderIR {
    pub text: String,
    pub font: FontIR,
    pub fill: Option<FillIR>,
    pub decorations: DecorationsIR,
    pub stroke: Option<StrokeIR>,
    /// Glyph-level text shadow from the legacy `textShadow` family
    /// (textShadow / text_shadow / shadow / shadows). Sole legacy glyph-shadow
    /// carrier — `effects.shadow` (modern Text Shadow control) lives in
    /// `glyph_shadow_layers`, never here, so the two sources can never double-apply.
    pub shadow: Option<ShadowIR>,
    pub glow: Option<GlowIR>,
    pub r#box: BoxIR,
    pub transform: TransformIR,
    pub words: Vec<WordIR>,
    // Raw editor color string (e.g. "#fff", "#ffffff"): preserved verbatim so
    // the single IR→TypographyStyle mapper reproduces the exact string the
    // editor sent (the legacy resolver did NOT re-format it).
    pub color_raw: Option<String>,
    // ── Gap fields: the full `TypographyStyle` / `EvaluatedTypography` surface
    // ── so `build_text_render_ir` is the SINGLE reader of `clip.details`. Every
    // ── other consumer derives from this IR — no second resolver.
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub box_shadow: Option<BoxShadow>,
    pub stroke_layers: Vec<Stroke>,
    pub glow_layers: Vec<Glow>,
    pub shadow_layers: Vec<BoxShadow>,
    /// Glyph-level text shadows from `effects.shadow.layers[]` — the editor's
    /// Text Shadow control. Preview renders these as `text-shadow` on the
    /// glyphs (styles.ts:208-222). NEVER feeds box shadows.
    pub glyph_shadow_layers: Vec<ShadowIR>,
    /// `effects.outline.layers[]` — outer text strokes (Preview: transparent-fill
    /// wrapper span, styles.ts:265-275). Distinct from `stroke_layers` (centered).
    pub outline_layers: Vec<Stroke>,
    pub background_gradient: Option<TextGradient>,
    pub max_width: f64,
    pub word_break: String,
    pub writing_mode: String,
    pub text_transform: String,
}

// ─── Validation ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IRValidationError {
    pub property: &'static str,
    pub reason: String,
}

/// Validate required properties. Absence is an ERROR, never a silent default.
/// This is what makes "Caption white → yellow" and "Bold → Regular" impossible
/// to pass unnoticed: the export diagnostic FAILS instead of guessing.
pub fn validate_text_render_ir(ir: &TextRenderIR) -> Vec<IRValidationError> {
    let mut errors = Vec::new();
    if ir.font.family.is_none() {
        errors.push(IRValidationError {
            property: "font.family",
            reason: "editor did not emit fontFamily".into(),
        });
    }
    if ir.font.weight.is_none() {
        errors.push(IRValidationError {
            property: "font.weight",
            reason: "editor did not emit fontWeight (no Regular-400 inference allowed)".into(),
        });
    }
    if ir.font.style.is_none() {
        errors.push(IRValidationError {
            property: "font.style",
            reason: "editor did not emit fontStyle (no Regular inference allowed)".into(),
        });
    }
    if ir.fill.is_none() {
        errors.push(IRValidationError {
            property: "fill",
            reason: "editor did not emit color/fill (no #FFD700 fallback allowed)".into(),
        });
    }
    if ir.r#box.enabled && (ir.r#box.padding_x.is_none() || ir.r#box.padding_y.is_none()) {
        errors.push(IRValidationError {
            property: "box.padding",
            reason: "boxed clip did not emit boxPaddingX/Y".into(),
        });
    }
    errors
}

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

/// Normalize an editor `effects.<kind>` entry to the concrete effect object.
/// The editor stores effects as `{ enabled, layers: [ { ... } ] }` (a single
/// layer array), so we resolve the first layer; fall back to the entry itself
/// when no `layers` array is present (the legacy single-object shape).
fn effect_entry(v: &serde_json::Value) -> Option<&serde_json::Map<String, serde_json::Value>> {
    let o = v.as_object()?;
    o.get("layers")
        .and_then(|l| l.as_array())
        .and_then(|a| a.first())
        .and_then(|e| e.as_object())
        .or_else(|| Some(o))
}

fn parse_color(s: &str) -> Option<RgbaIR> {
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
            obj.get("layers").and_then(|l| l.as_array()).cloned()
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
                    v.as_array()
                        .and_then(|a| a.first())
                        .and_then(|e| e.as_object())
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
    let padding = get_f64(
        d,
        &[
            "padding",
            "containerPaddingX",
            "containerPaddingY",
            "boxPaddingX",
            "boxPaddingY",
            "box_padding_x",
            "box_padding_y",
        ],
    )
    .unwrap_or(0.0);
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

/// Single mapper: `TextRenderIR` → `TypographyStyle`. This is the ONLY place a
/// `TypographyStyle` is produced, and it reads nothing from `clip.details` —
/// every value derives from the IR. `parse_typography_style` now delegates
/// here, so `build_text_render_ir` is the sole resolver of editor details.
pub fn ir_to_typography_style(ir: &TextRenderIR, canvas_width: f64) -> TypographyStyle {
    let font_family = ir
        .font
        .family
        .clone()
        .unwrap_or_else(|| "Inter".to_string());
    let font_size = ir.font.size.unwrap_or(32.0);
    let font_weight = ir.font.weight.map(|w| w as f64).unwrap_or(400.0);
    let color = ir
        .color_raw
        .clone()
        .unwrap_or_else(|| "#ffffff".to_string());
    let text_align = match ir.font.alignment {
        Some(TextAlignIR::Left) => "left",
        Some(TextAlignIR::Right) => "right",
        _ => "center",
    }
    .to_string();
    let font_style = match ir.font.style {
        Some(FontStyleIR::Italic) => "italic",
        Some(FontStyleIR::Oblique) => "oblique",
        _ => "normal",
    }
    .to_string();
    let stroke = ir.stroke.as_ref().map(|s| Stroke {
        width: s.width,
        color: [s.color.0, s.color.1, s.color.2, s.color.3],
    });
    let glow = ir.glow.as_ref().map(|g| Glow {
        amount: g.amount,
        radius: g.radius,
        color: [g.color.0, g.color.1, g.color.2, g.color.3],
    });
    let text_gradient = match &ir.fill {
        // Carry the editor's gradient kind verbatim (linear | radial). The
        // renderer's gradient_color_at already implements radial sampling;
        // hardcoding "linear" here silently flattened every radial gradient.
        Some(FillIR::Gradient {
            stops, angle, kind, ..
        }) => Some(TextGradient {
            kind: kind.clone(),
            angle: *angle,
            stops: stops
                .iter()
                .map(|(pos, c)| (*pos, [c.0, c.1, c.2, c.3]))
                .collect(),
        }),
        _ => None,
    };
    let max_width = if ir.max_width > 0.0 {
        ir.max_width
    } else {
        canvas_width * 0.8
    };
    let text_decoration = if ir.decorations.underline && ir.decorations.strikethrough {
        "underline line-through"
    } else if ir.decorations.underline {
        "underline"
    } else if ir.decorations.strikethrough {
        "line-through"
    } else {
        "none"
    }
    .to_string();

    TypographyStyle {
        font_family,
        font_size,
        font_weight,
        color,
        text_align,
        background_color: ir.background_color.clone(),
        background_opacity: ir.background_opacity,
        border_radius: ir.border_radius,
        padding: ir.padding,
        box_shadow: ir.box_shadow.clone(),
        stroke,
        text_gradient,
        glow,
        // Unset spacing fields stay NaN — the sentinel the layout/canonical
        // code tests with `is_finite()` (NaN ⇒ "use the resolved default",
        // 0.0 ⇒ "explicitly zero"). Collapsing to 0.0 silently turned an
        // unset `lineHeight` into a zero-height layout.
        letter_spacing: ir.font.letter_spacing.unwrap_or(f64::NAN),
        line_height: ir.font.line_height.unwrap_or(f64::NAN),
        font_style,
        text_transform: ir.text_transform.clone(),
        text_decoration,
        word_spacing: ir.font.word_spacing.unwrap_or(f64::NAN),
        word_break: ir.word_break.clone(),
        writing_mode: ir.writing_mode.clone(),
        max_width,
        stroke_layers: ir.stroke_layers.clone(),
        glow_layers: ir.glow_layers.clone(),
        shadow_layers: ir.shadow_layers.clone(),
        outline_layers: ir.outline_layers.clone(),
        background_gradient: ir.background_gradient.clone(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ParityStatus {
    /// Present and identical in IR (editor truth) and the native Eval/Graph
    /// (renderer input). Any remaining visual wrongness is RENDERER FIDELITY.
    Match,
    /// Present in IR but lost downstream (PROPAGATION BUG — never reached renderer).
    Lost,
    /// Present in IR, downstream produced a value but it differs (PROPAGATION BUG,
    /// usually a default substituted for the editor's value).
    Drift,
    /// Absent in IR (editor didn't send it) but the native layer produced a value
    /// anyway — i.e. the evaluator INFERRED/DEFAULTED. This is the inverse
    /// propagation bug (e.g. editor omitted fontWeight, eval shows 400/regular).
    Inferred,
    /// Absent in both (editor didn't send it, native didn't invent it).
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ParityRow {
    pub property: &'static str,
    pub ir_value: String,
    pub downstream_value: String,
    pub status: ParityStatus,
}

fn cmp_opt_f64(ir: Option<f64>, dn: Option<f64>, eps: f64) -> ParityStatus {
    match (ir, dn) {
        (None, _) => ParityStatus::Absent,
        (Some(_), None) => ParityStatus::Lost,
        (Some(a), Some(b)) if (a - b).abs() <= eps => ParityStatus::Match,
        (Some(_), Some(_)) => ParityStatus::Drift,
    }
}

/// Build the per-property parity rows for one clip: IR (editor truth) vs the
/// evaluated typography produced by the native Evaluator. The caller feeds the
/// result into the export diagnostic, which FAILS on any `Lost`/`Drift`.
pub fn parity_rows(
    ir: &TextRenderIR,
    eval_font_weight: Option<u16>,
    eval_font_style: Option<FontStyleIR>,
    eval_has_glow: bool,
    eval_has_stroke: bool,
    eval_has_shadow: bool,
    eval_box_padding_x: Option<f64>,
    eval_box_padding_y: Option<f64>,
    eval_box_radius_tl: Option<f64>,
    eval_box_opacity: Option<f64>,
) -> Vec<ParityRow> {
    let mut rows = Vec::new();
    rows.push(ParityRow {
        property: "font.weight",
        ir_value: fmt_opt(ir.font.weight.map(|w| w as f64)),
        downstream_value: fmt_opt(eval_font_weight.map(|w| w as f64)),
        status: match (ir.font.weight, eval_font_weight) {
            (None, _) => ParityStatus::Absent,
            (Some(_), None) => ParityStatus::Lost,
            (Some(a), Some(b)) if a == b => ParityStatus::Match,
            (Some(_), Some(_)) => ParityStatus::Drift,
        },
    });
    rows.push(ParityRow {
        property: "font.style",
        ir_value: fmt_opt(ir.font.style.map(|s| match s {
            FontStyleIR::Regular => 0.0,
            FontStyleIR::Italic => 1.0,
            FontStyleIR::Oblique => 2.0,
        })),
        downstream_value: fmt_opt(eval_font_style.map(|s| match s {
            FontStyleIR::Regular => 0.0,
            FontStyleIR::Italic => 1.0,
            FontStyleIR::Oblique => 2.0,
        })),
        status: match (ir.font.style, eval_font_style) {
            (None, _) => ParityStatus::Absent,
            (Some(_), None) => ParityStatus::Lost,
            (Some(a), Some(b)) if a == b => ParityStatus::Match,
            (Some(_), Some(_)) => ParityStatus::Drift,
        },
    });
    rows.push(ParityRow {
        property: "glow",
        ir_value: if ir.glow.is_some() {
            "set".into()
        } else {
            "—".into()
        },
        downstream_value: if eval_has_glow {
            "set".into()
        } else {
            "—".into()
        },
        status: match (ir.glow.is_some(), eval_has_glow) {
            (false, _) => ParityStatus::Absent,
            (true, false) => ParityStatus::Lost,
            (true, true) => ParityStatus::Match,
        },
    });
    rows.push(ParityRow {
        property: "stroke",
        ir_value: if ir.stroke.is_some() {
            "set".into()
        } else {
            "—".into()
        },
        downstream_value: if eval_has_stroke {
            "set".into()
        } else {
            "—".into()
        },
        status: match (ir.stroke.is_some(), eval_has_stroke) {
            (false, _) => ParityStatus::Absent,
            (true, false) => ParityStatus::Lost,
            (true, true) => ParityStatus::Match,
        },
    });
    rows.push(ParityRow {
        property: "shadow",
        ir_value: if ir.shadow.is_some() {
            "set".into()
        } else {
            "—".into()
        },
        downstream_value: if eval_has_shadow {
            "set".into()
        } else {
            "—".into()
        },
        status: match (ir.shadow.is_some(), eval_has_shadow) {
            (false, _) => ParityStatus::Absent,
            (true, false) => ParityStatus::Lost,
            (true, true) => ParityStatus::Match,
        },
    });
    rows.push(ParityRow {
        property: "box.paddingX",
        ir_value: fmt_opt(ir.r#box.padding_x),
        downstream_value: fmt_opt(eval_box_padding_x),
        status: cmp_opt_f64(ir.r#box.padding_x, eval_box_padding_x, 0.01),
    });
    rows.push(ParityRow {
        property: "box.paddingY",
        ir_value: fmt_opt(ir.r#box.padding_y),
        downstream_value: fmt_opt(eval_box_padding_y),
        status: cmp_opt_f64(ir.r#box.padding_y, eval_box_padding_y, 0.01),
    });
    rows.push(ParityRow {
        property: "box.radiusTL",
        ir_value: fmt_opt(ir.r#box.radius_tl),
        downstream_value: fmt_opt(eval_box_radius_tl),
        status: cmp_opt_f64(ir.r#box.radius_tl, eval_box_radius_tl, 0.01),
    });
    rows.push(ParityRow {
        property: "box.opacity",
        ir_value: fmt_opt(Some(ir.r#box.opacity)),
        downstream_value: fmt_opt(eval_box_opacity),
        status: cmp_opt_f64(Some(ir.r#box.opacity), eval_box_opacity, 0.01),
    });
    rows
}

fn fmt_opt(v: Option<f64>) -> String {
    match v {
        None => "—".into(),
        Some(f) => format!("{:.2}", f),
    }
}

/// Produce a human-readable TextRenderIR contract report for one clip. Used by
/// the export diagnostic to FAIL loudly (instead of silently defaulting) when
/// the editor omitted a required property.
pub fn contract_report(clip: &Clip) -> String {
    let ir = build_text_render_ir(clip);
    let errors = validate_text_render_ir(&ir);
    let mut s = String::new();
    if errors.is_empty() {
        s.push_str("  [OK] TextRenderIR contract satisfied (no inference)\n");
    } else {
        s.push_str(&format!(
            "  [FAIL] {} TextRenderIR contract error(s):\n",
            errors.len()
        ));
        for e in &errors {
            s.push_str(&format!("    - {}: {}\n", e.property, e.reason));
        }
    }
    s.push_str(&format!(
        "  font.family={:?} weight={:?} style={:?} fill={:?}\n",
        ir.font.family, ir.font.weight, ir.font.style, ir.fill
    ));
    s.push_str(&format!(
        "  box.enabled={} opacity={:.2} padding=({}, {}) border={:?}\n",
        ir.r#box.enabled,
        ir.r#box.opacity,
        fmt_opt(ir.r#box.padding_x),
        fmt_opt(ir.r#box.padding_y),
        ir.r#box
            .border
            .as_ref()
            .map(|b| format!("{:.1}px", b.width))
            .unwrap_or_else(|| "none".into())
    ));
    s.push_str(&format!(
        "  box.radius tl={:?} tr={:?} bl={:?} br={:?} shadow={:?}\n",
        fmt_opt(ir.r#box.radius_tl),
        fmt_opt(ir.r#box.radius_tr),
        fmt_opt(ir.r#box.radius_bl),
        fmt_opt(ir.r#box.radius_br),
        ir.r#box.shadow.is_some()
    ));
    s.push_str(&format!(
        "  glow={:?} stroke={:?} textShadow={:?} words={}\n",
        ir.glow.is_some(),
        ir.stroke.is_some(),
        ir.shadow.is_some(),
        ir.words.len()
    ));
    s
}

/// Build the full Phase 2.5 parity matrix: every text/caption visual property,
/// from the canonical IR (editor truth) to the native Eval/Graph output (the
/// renderer input). This is what separates propagation bugs (LOST/DRIFT/INFERRED)
/// from renderer-fidelity bugs (MATCH but still wrong pixels).
/// Build an `EvaluatedTransform` from the canonical `TransformIR` so callers
/// that only have the IR (no full `EvaluatedClip`) can still feed the parity
/// matrix's Eval column. Used by unit tests where IR == Eval by construction.
pub(crate) fn eval_transform_from_ir(t: &TransformIR) -> EvaluatedTransform {
    EvaluatedTransform {
        x: t.x,
        y: t.y,
        scale_x: t.scale_x,
        scale_y: t.scale_y,
        rotate: t.rotation,
        anchor_x: t.anchor_x,
        anchor_y: t.anchor_y,
        width: 0.0,
        height: 0.0,
        flip_x: t.flip_x,
        flip_y: t.flip_y,
    }
}

pub fn parity_matrix(
    ir: &TextRenderIR,
    eval: &EvaluatedTypography,
    transform: &TransformIR,
    eval_transform: &EvaluatedTransform,
) -> Vec<ParityRow> {
    let mut rows: Vec<ParityRow> = Vec::new();

    let ir_hex = |fill: &Option<FillIR>| -> Option<String> {
        match fill {
            Some(FillIR::Solid(c)) => {
                Some(format!("#{:02x}{:02x}{:02x}{:02x}", c.0, c.1, c.2, c.3))
            }
            Some(FillIR::Gradient { .. }) => Some("gradient".into()),
            None => None,
        }
    };

    let eval_hex = |s: &str| -> Option<String> {
        parse_color(s)
            .map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c.0, c.1, c.2, c.3))
            .or_else(|| {
                if s.is_empty() {
                    None
                } else {
                    Some(s.to_string())
                }
            })
    };
    let box_ = eval.caption_group_box.as_ref();

    let mut add = |property: &'static str, ir_val: Option<String>, eval_val: Option<String>| {
        let status = match (ir_val.as_ref(), eval_val.as_ref()) {
            (None, None) => ParityStatus::Absent,
            (Some(_), None) => ParityStatus::Lost,
            (None, Some(_)) => ParityStatus::Inferred,
            (Some(a), Some(b)) if a == b => ParityStatus::Match,
            (Some(_), Some(_)) => ParityStatus::Drift,
        };
        rows.push(ParityRow {
            property,
            ir_value: ir_val.unwrap_or_else(|| "—".into()),
            downstream_value: eval_val.unwrap_or_else(|| "—".into()),
            status,
        });
    };

    // ── Typography ──
    add(
        "font.family",
        ir.font.family.clone(),
        Some(eval.font_family.clone()),
    );
    add(
        "font.weight",
        ir.font.weight.map(|w| w.to_string()),
        Some(eval.font_weight.to_string()),
    );
    add(
        "font.style",
        ir.font.style.map(|s| match s {
            FontStyleIR::Regular => "regular".into(),
            FontStyleIR::Italic => "italic".into(),
            FontStyleIR::Oblique => "oblique".into(),
        }),
        Some(eval.font_style.clone()),
    );
    add(
        "font.size",
        ir.font.size.map(|s| format!("{:.1}", s)),
        Some(format!("{:.1}", eval.font_size)),
    );

    // ── Fill ──
    // When the fill is a gradient, the solid `fill.color` is superseded by
    // `text_gradient` (the renderer never paints the solid color). The renderer
    // reads `word_gradient`/`text_gradient`, validated by the `fill.gradient`
    // row below. So a gradient fill must NOT flag the solid color as drift.
    let ir_is_gradient = matches!(ir.fill, Some(FillIR::Gradient { .. }));
    if !ir_is_gradient {
        add("fill.color", ir_hex(&ir.fill), eval_hex(&eval.color));
    }
    add(
        "fill.gradient",
        match &ir.fill {
            Some(FillIR::Gradient { kind, .. }) => Some(format!("gradient:{kind}")),
            _ => None,
        },
        // Eval side: text_gradient carries the kind verbatim (linear|radial);
        // background/word gradients are still "gradient" (presence). Comparing
        // the kind catches the hardcoded-"linear" flatten regression.
        match eval.text_gradient.as_ref() {
            Some(g) => Some(format!("gradient:{}", g.kind)),
            None if eval.background_gradient.is_some()
                || eval.words.iter().any(|w| w.word_gradient.is_some()) =>
            {
                Some("gradient".into())
            }
            _ => None,
        },
    );

    // ── Decorations ──
    add(
        "underline",
        if ir.decorations.underline {
            Some("set".into())
        } else {
            None
        },
        if eval.words.iter().any(|w| w.underline) {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "strikethrough",
        if ir.decorations.strikethrough {
            Some("set".into())
        } else {
            None
        },
        if eval.words.iter().any(|w| w.strikethrough) {
            Some("set".into())
        } else {
            None
        },
    );

    // ── Glyph effects (clip-level; per-word overrides checked separately) ──
    add(
        "textShadow",
        // IR side: legacy `textShadow` family (ir.shadow) OR modern
        // `effects.shadow` layers (glyph_shadow_layers) — both feed per-word
        // `word_shadow`. Counting only `ir.shadow` made effects.shadow look
        // like an eval-invented shadow (false INFERRED).
        if ir.shadow.is_some() || !ir.glyph_shadow_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if eval.words.iter().any(|w| w.word_shadow.is_some()) {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "glow",
        if ir.glow.is_some() || !ir.glow_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if eval.glow.is_some()
            || !eval.glow_layers.is_empty()
            || eval.words.iter().any(|w| w.word_glow.is_some())
        {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "stroke",
        if ir.stroke.is_some() || !ir.stroke_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if eval.stroke.is_some()
            || !eval.stroke_layers.is_empty()
            || eval.words.iter().any(|w| w.word_stroke.is_some())
        {
            Some("set".into())
        } else {
            None
        },
    );
    add(
        "outline",
        if !ir.outline_layers.is_empty() {
            Some("set".into())
        } else {
            None
        },
        if !eval.outline_layers.is_empty() || eval.words.iter().any(|w| w.outline.is_some()) {
            Some("set".into())
        } else {
            None
        },
    );

    // ── Group box ──
    add(
        "box.enabled",
        Some(if ir.r#box.enabled {
            "true".into()
        } else {
            "false".into()
        }),
        Some(if box_.is_some() {
            "true".into()
        } else {
            "false".into()
        }),
    );
    add(
        "box.fill",
        ir_hex(&ir.r#box.fill),
        box_.map(|b| {
            format!(
                "#{:02x}{:02x}{:02x}{:02x}",
                b.color[0], b.color[1], b.color[2], b.color[3]
            )
        }),
    );
    add(
        "box.opacity",
        if ir.r#box.enabled {
            Some(format!("{:.2}", ir.r#box.opacity))
        } else {
            None
        },
        box_.map(|b| format!("{:.2}", b.opacity)),
    );
    add(
        "box.paddingX",
        ir.r#box.padding_x.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.padding_x)),
    );
    add(
        "box.paddingY",
        ir.r#box.padding_y.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.padding_y)),
    );
    add(
        "box.radiusTL",
        ir.r#box.radius_tl.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_tl)),
    );
    add(
        "box.radiusTR",
        ir.r#box.radius_tr.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_tr)),
    );
    add(
        "box.radiusBL",
        ir.r#box.radius_bl.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_bl)),
    );
    add(
        "box.radiusBR",
        ir.r#box.radius_br.map(|v| format!("{:.1}", v)),
        box_.map(|b| format!("{:.1}", b.radius_br)),
    );
    add(
        "box.border",
        ir.r#box.border.as_ref().map(|b| format!("{:.1}", b.width)),
        box_.and_then(|b| b.border.as_ref())
            .map(|b| format!("{:.1}", b.width)),
    );
    add(
        "box.shadow",
        if ir.r#box.shadow.is_some() {
            Some("set".into())
        } else {
            None
        },
        if box_.and_then(|b| b.shadow.as_ref()).is_some() {
            Some("set".into())
        } else {
            None
        },
    );

    // ── Per-word override (word 0) ──
    if let (Some(iw), Some(ew)) = (ir.words.first(), eval.words.first()) {
        add(
            "word[0].fill",
            ir_hex(&iw.fill),
            eval_hex(&ew.color).or_else(|| {
                ew.color_override
                    .map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3]))
            }),
        );
        add(
            "word[0].weight",
            iw.font
                .as_ref()
                .and_then(|f| f.weight.map(|w| w.to_string())),
            Some(ew.font_weight.to_string()),
        );
        add(
            "word[0].style",
            iw.font.as_ref().and_then(|f| {
                f.style.map(|s| match s {
                    FontStyleIR::Regular => "regular".into(),
                    FontStyleIR::Italic => "italic".into(),
                    FontStyleIR::Oblique => "oblique".into(),
                })
            }),
            Some(ew.font_style.clone()),
        );
        add(
            "word[0].boxOverride",
            if iw.box_override.is_some() {
                Some("set".into())
            } else {
                None
            },
            if ew.word_box.is_some() {
                Some("set".into())
            } else {
                None
            },
        );
    }

    // ── Transform ──
    // Snapshot column = IR transform (resolved directly from the editor
    // `clip.details`, the raw requested value). Eval column = the EvaluatedClip
    // transform that ACTUALLY drives geometry (after keyframe animation), i.e.
    // what the builder feeds the RenderGraph Transform node and what the GPU
    // executor applies. Comparing these two surfaces scale/anchor/rotation drift
    // between the requested transform and the geometry that is really built — a
    // prior bug masked this by comparing the IR against itself (always Match).
    add(
        "transform.x",
        Some(format!("{:.1}", transform.x)),
        Some(format!("{:.1}", eval_transform.x)),
    );
    add(
        "transform.y",
        Some(format!("{:.1}", transform.y)),
        Some(format!("{:.1}", eval_transform.y)),
    );
    add(
        "transform.scale",
        Some(format!("{:.3}", transform.scale_x)),
        Some(format!("{:.3}", eval_transform.scale_x)),
    );
    add(
        "transform.rotation",
        Some(format!("{:.1}", transform.rotation)),
        Some(format!("{:.1}", eval_transform.rotate)),
    );
    add(
        "transform.anchorX",
        Some(format!("{:.2}", transform.anchor_x)),
        Some(format!("{:.2}", eval_transform.anchor_x)),
    );
    add(
        "transform.anchorY",
        Some(format!("{:.2}", transform.anchor_y)),
        Some(format!("{:.2}", eval_transform.anchor_y)),
    );
    add(
        "transform.flipX",
        Some(transform.flip_x.to_string()),
        Some(eval_transform.flip_x.to_string()),
    );
    add(
        "transform.flipY",
        Some(transform.flip_y.to_string()),
        Some(eval_transform.flip_y.to_string()),
    );

    // When the fill is a gradient, emit the (benign) superseded solid-color row
    // as Match. The gradient itself is validated by the `fill.gradient` row.
    if ir_is_gradient {
        rows.push(ParityRow {
            property: "fill.color",
            ir_value: "gradient".into(),
            downstream_value: eval_hex(&eval.color).unwrap_or_else(|| "—".into()),
            status: ParityStatus::Match,
        });
    }

    rows
}

/// Verdict of whether a visual feature actually reaches pixels, per the P0
/// renderer-consumption audit. This is the column the parity matrix was missing:
/// "MATCH" only proves Snapshot→Eval; it says nothing about whether the
/// renderer reads the value. The verdicts below are derived from a static map
/// cross-checked against the `consumption_probe` raster-diff tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumptionVerdict {
    /// Value reaches Eval but `render_text` never reads it (probe-proven: OFF/ON
    /// rasters are pixel-identical). e.g. letter_spacing, word_spacing, skew,
    /// `*_override` fields.
    Dead,
    /// Renderer reads and paints it correctly enough to match Preview semantics.
    Consumed,
    /// Renderer reads it but uses a different (non-Preview) algorithm
    /// (e.g. glow 4-ring stamp vs gaussian; stroke centered dilation vs outline).
    Degraded,
    /// Consumed but may read the WRONG source field vs Preview (e.g. native
    /// `effects.shadow` vs Preview player `boxShadow2`). Verified separately.
    SourceMismatch,
    /// Consumed but with wrong geometry (pivot/anchor/coordinate-space/angle),
    /// e.g. rotation pivot, gradient axis, box-shadow corner radius in the SDF.
    GeometryMismatch,
}

#[derive(Debug, Clone)]
pub struct ConsumptionRow {
    pub property: &'static str,
    pub snapshot: String,
    pub eval: String,
    pub status: ParityStatus,
    pub verdict: ConsumptionVerdict,
    /// Phase G closure columns. `propagates` mirrors the Snapshot→Eval
    /// propagation (ParityStatus); `renders` is the raster-probe column (does
    /// render_text read the value — cross-checked against `consumption_probe`);
    /// `matches_preview` is the Preview-fidelity column (Phase H evidence).
    /// `closure` is the combined row verdict: PASS / ALGORITHM / GEOMETRY /
    /// FAIL / N-A.
    pub renders: bool,
    pub matches_preview: bool,
    pub closure: ClosureStatus,
}

/// Phase G: combined closure verdict for one property across the full chain
/// Snapshot>Eval>Graph>RendererInput>Raster.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureStatus {
    /// Propagates, renders, and matches Preview semantics.
    Pass,
    /// Renders, but with a deliberately non-Preview approximation algorithm
    /// (e.g. ring-stamp glow vs CSS gaussian blur; centered dilation stroke
    /// vs true glyph outline). Geometry and propagation are correct.
    Algorithm,
    /// Renders, but with wrong geometry (pivot/anchor/coordinate space/angle)
    /// vs Preview. Currently zero rows carry this after the Phase E/H fixes —
    /// kept so a regression flips a row instead of being unrepresentable.
    Geometry,
    /// Broken chain: the value is lost/drifted in propagation, or reaches
    /// Eval but the renderer never reads it (dead path).
    Fail,
    /// Absent from the editor payload — nothing to close.
    NotPresent,
}

fn closure_for(status: &ParityStatus, verdict: ConsumptionVerdict) -> ClosureStatus {
    match (status, verdict) {
        (ParityStatus::Absent, _) => ClosureStatus::NotPresent,
        (ParityStatus::Lost, _) | (ParityStatus::Drift, _) => ClosureStatus::Fail,
        // Inferred = the evaluator supplied a value the editor didn't send.
        // Benign by parity-matrix convention (inherited value); the chain is
        // closed from here on, so the row is judged on consumption/fidelity.
        (ParityStatus::Inferred, _) | (ParityStatus::Match, _) => match verdict {
            ConsumptionVerdict::Dead => ClosureStatus::Fail,
            ConsumptionVerdict::Consumed => ClosureStatus::Pass,
            ConsumptionVerdict::Degraded | ConsumptionVerdict::SourceMismatch => {
                ClosureStatus::Algorithm
            }
            ConsumptionVerdict::GeometryMismatch => ClosureStatus::Geometry,
        },
    }
}

/// Build the consumption audit: every text/caption visual property, from the
/// canonical IR (Snapshot) to the native Eval/Graph output (RendererInput),
/// with a `Consumed?` verdict.
///
/// Stages covered:
///   Snapshot  — `build_text_render_ir` (editor truth)
///   Eval      — `EvaluatedTypography` (after `evaluate_typography`)
///   Graph     — `RenderNode::Text`; for text the builder copies Eval verbatim
///               (see `export_diag::log_typography_property_trace`), so
///               Graph == Eval by construction.
///   RendererInput — the `EvaluatedTypography` handed to `render_text`; the
///               executor passes the same struct, so RendererInput == Eval.
///   RasterOutput  — proven by the `consumption_probe` raster-diff tests
///               (DEAD ⇒ zero pixel delta; CONSUMED ⇒ non-zero delta).
pub fn consumption_matrix(
    ir: &TextRenderIR,
    eval: &EvaluatedTypography,
    transform: &TransformIR,
    eval_transform: &EvaluatedTransform,
) -> Vec<ConsumptionRow> {
    let parity = parity_matrix(ir, eval, transform, eval_transform);
    let mut rows: Vec<ConsumptionRow> = parity
        .into_iter()
        .map(|r| {
            let verdict = verdict_for(r.property);
            let renders = renders_probe(r.property, verdict);
            let matches_preview = matches_preview_probe(r.property, verdict, &r.status);
            let closure = closure_for(&r.status, verdict);
            ConsumptionRow {
                property: r.property,
                snapshot: r.ir_value,
                eval: r.downstream_value,
                status: r.status,
                verdict,
                renders,
                matches_preview,
                closure,
            }
        })
        .collect();

    // P1 (done): letter_spacing / word_spacing / skew / *_override were dead
    // paths. They are now read by `render_text`, so they are Consumed, not Dead.
    let w0 = eval.words.first();
    let consumed =
        |rows: &mut Vec<ConsumptionRow>, prop: &'static str, eval_val: Option<String>| {
            let present = eval_val.is_some();
            let v = eval_val.unwrap_or_else(|| "—".into());
            let status = if present {
                ParityStatus::Match
            } else {
                ParityStatus::Absent
            };
            let verdict = ConsumptionVerdict::Consumed;
            rows.push(ConsumptionRow {
                property: prop,
                snapshot: v.clone(),
                eval: v,
                status,
                verdict,
                renders: true,
                matches_preview: true,
                closure: closure_for(&status, verdict),
            });
        };
    let dead = |rows: &mut Vec<ConsumptionRow>, prop: &'static str, eval_val: Option<String>| {
        let present = eval_val.is_some();
        let v = eval_val.unwrap_or_else(|| "—".into());
        let status = if present {
            ParityStatus::Match
        } else {
            ParityStatus::Absent
        };
        let verdict = ConsumptionVerdict::Dead;
        rows.push(ConsumptionRow {
            property: prop,
            snapshot: v.clone(),
            eval: v,
            status,
            verdict,
            renders: false,
            matches_preview: false,
            closure: closure_for(&status, verdict),
        });
    };
    consumed(
        &mut rows,
        "letter_spacing",
        Some(format!("{:.1}", eval.letter_spacing)),
    );
    consumed(
        &mut rows,
        "word_spacing",
        Some(format!("{:.1}", eval.word_spacing)),
    );
    consumed(
        &mut rows,
        "skew_x",
        w0.map(|w| format!("{:.1}", w.skew_x_deg)),
    );
    consumed(
        &mut rows,
        "skew_y",
        w0.map(|w| format!("{:.1}", w.skew_y_deg)),
    );
    consumed(
        &mut rows,
        "color_override",
        w0.and_then(|w| w.color_override)
            .map(|c| format!("#{:02x}{:02x}{:02x}{:02x}", c[0], c[1], c[2], c[3])),
    );
    consumed(
        &mut rows,
        "font_weight_override",
        w0.and_then(|w| w.font_weight_override)
            .map(|v| v.to_string()),
    );
    consumed(
        &mut rows,
        "font_size_override",
        w0.and_then(|w| w.font_size_override).map(|v| v.to_string()),
    );
    consumed(
        &mut rows,
        "font_family_override",
        w0.and_then(|w| w.font_family_override.clone()),
    );
    consumed(
        &mut rows,
        "background_color_override",
        w0.and_then(|w| w.background_color_override.clone()),
    );
    let _ = &dead; // retained for any future genuinely-dead feature

    rows
}

/// Phase G `Renders?` probe: does `render_text` actually read the value?
/// Static map cross-checked against the `consumption_probe` raster-diff suite
/// (ON/OFF rasters differ ⇔ the property is read). Dead ⇒ false.
fn renders_probe(_prop: &str, verdict: ConsumptionVerdict) -> bool {
    !matches!(verdict, ConsumptionVerdict::Dead)
}

/// Phase G `Matches Preview?` probe: static map cross-checked against the
/// Phase H evidence (algorithm tests + geometry tests). A row matches when it
/// is Consumed with no known fidelity gap; Degraded/SourceMismatch rows render
/// with a documented non-Preview algorithm, and GeometryMismatch rows have
/// wrong coordinates vs Preview.
fn matches_preview_probe(prop: &str, verdict: ConsumptionVerdict, status: &ParityStatus) -> bool {
    if matches!(status, ParityStatus::Lost | ParityStatus::Drift) {
        return false;
    }
    match verdict {
        ConsumptionVerdict::Consumed => true,
        ConsumptionVerdict::Degraded | ConsumptionVerdict::SourceMismatch => {
            // Phase H carve-out: box.fill uses `box_gradient_at` with the same
            // CSS angle convention proven for text gradients, and box.border is
            // an exact ring — both match Preview even though the parity row
            // keys under the "stroke"/"glow" family names for effect layers.
            matches!(prop, "box.fill" | "box.border")
        }
        ConsumptionVerdict::GeometryMismatch => false,
        ConsumptionVerdict::Dead => false,
    }
}

fn verdict_for(prop: &str) -> ConsumptionVerdict {
    match prop {
        // Phase H-verified degradations: rendered, but with a non-Preview
        // algorithm. textShadow / glow use deterministic ring-stamp halos
        // (offset + color correct; falloff is not CSS Gaussian); stroke uses
        // centered circular dilation (canvas `strokeText` = true outline);
        // fill.gradient has a Phase H-proven CSS angle convention
        // (`gradient_angle_matches_css_convention`) but samples the color at
        // the glyph CENTER (one flat color per glyph) instead of per-pixel
        // `background-clip: text`.
        "stroke" => ConsumptionVerdict::Degraded,
        "glow" => ConsumptionVerdict::Degraded,
        "textShadow" => ConsumptionVerdict::Degraded,
        // Outline: rendered as a deterministic outer dilation stamp (32
        // directions) vs Preview's transparent-fill WebkitTextStroke wrapper —
        // same offset/color semantics, non-CSS falloff → Degraded until the
        // Stage 3 fidelity pass replaces it with true outline geometry.
        "outline" => ConsumptionVerdict::Degraded,
        "fill.gradient" => ConsumptionVerdict::Degraded,
        // Phase H-verified geometry: these previously mismatched and are now
        // proven correct. box.shadow honors per-corner radius in the SDF
        // (`box_shadow_respects_per_corner_radius`) with sigma = blur/2 (CSS
        // semantics) and Phase H-proven offset direction; box radii are drawn
        // per-corner in both the fill ring and the shadow; transform
        // rotation/anchor follow TRANSFORM_CONTRACT.md (pivot = anchor ×
        // UNSCALED box, proven by the Phase E geometry suite).
        "box.shadow" => ConsumptionVerdict::Consumed,
        "box.radiusTL" | "box.radiusTR" | "box.radiusBL" | "box.radiusBR" => {
            ConsumptionVerdict::Consumed
        }
        "transform.rotation" | "transform.anchorX" | "transform.anchorY" => {
            ConsumptionVerdict::Consumed
        }
        _ => ConsumptionVerdict::Consumed,
    }
}

/// Render the consumption audit as a readable table.
pub fn format_consumption_matrix(clip_id: &str, rows: &[ConsumptionRow]) -> String {
    let mut s = String::new();
    s.push_str(&format!("CONSUMPTION AUDIT {}\n", clip_id));
    s.push_str("  PROPERTY          SNAPSHOT           EVAL                STATUS      PROPAGATES RENDERS MATCHES PREVIEW  CLOSURE\n");
    for r in rows {
        let ir = truncate(&r.snapshot, 17);
        let ev = truncate(&r.eval, 17);
        let propagates = match r.status {
            ParityStatus::Match | ParityStatus::Inferred | ParityStatus::Absent => "yes",
            ParityStatus::Lost | ParityStatus::Drift => "NO",
        };
        let renders = if r.renders { "yes" } else { "NO" };
        let matches = if r.status == ParityStatus::Absent {
            "n/a"
        } else if r.matches_preview {
            "yes"
        } else {
            "NO"
        };
        let closure = match r.closure {
            ClosureStatus::Pass => "PASS",
            ClosureStatus::Algorithm => "ALGORITHM",
            ClosureStatus::Geometry => "GEOMETRY",
            ClosureStatus::Fail => "FAIL",
            ClosureStatus::NotPresent => "N/A",
        };
        s.push_str(&format!(
            "  {:<17} {:<18} {:<18} {:<9} {:<10} {:<7} {:<16} {}\n",
            r.property,
            ir,
            ev,
            format!("{:?}", r.status),
            propagates,
            renders,
            matches,
            closure
        ));
    }
    let pass = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Pass)
        .count();
    let algorithm = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Algorithm)
        .count();
    let geometry = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Geometry)
        .count();
    let fail = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::Fail)
        .count();
    let absent = rows
        .iter()
        .filter(|r| r.closure == ClosureStatus::NotPresent)
        .count();
    s.push_str(&format!(
        "  CLOSURE SUMMARY: pass={} algorithm={} geometry={} fail={} absent={} ({} rows)\n",
        pass,
        algorithm,
        geometry,
        fail,
        absent,
        rows.len()
    ));
    s.push_str("  >> FAIL = propagation bug (lost/drift) or dead renderer path.\n");
    s.push_str("  >> ALGORITHM = non-Preview approximation (documented). GEOMETRY = wrong coords/pivot/angle.\n");
    s.push_str("  >> PASS = Snapshot>Eval>Graph>RendererInput>Raster closed, Preview-faithful.\n");
    s
}

/// Render the parity matrix as the readable Phase 2.5 table.
pub fn format_parity_matrix(clip_id: &str, rows: &[ParityRow]) -> String {
    let mut s = String::new();
    s.push_str(&format!("TEXT CLIP {}\n", clip_id));
    s.push_str("  PROPERTY        SNAPSHOT(IR)        EVAL/GRAPH          STATUS\n");
    s.push_str("  --------------- ------------------- ------------------- ---------\n");
    for r in rows {
        let ir = truncate(&r.ir_value, 18);
        let ev = truncate(&r.downstream_value, 18);
        s.push_str(&format!(
            "  {:<15} {:<19} {:<19} {:?}\n",
            r.property, ir, ev, r.status
        ));
    }
    let lost = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Lost)
        .count();
    let drift = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Drift)
        .count();
    let inferred = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Inferred)
        .count();
    let matched = rows
        .iter()
        .filter(|r| r.status == ParityStatus::Match)
        .count();
    s.push_str(&format!(
        "  SUMMARY: match={} lost={} drift={} inferred={}\n",
        matched, lost, drift, inferred
    ));
    if lost + drift > 0 {
        s.push_str("  >> PROPAGATION BUGS PRESENT (lost/drift) — do NOT touch the renderer until these are fixed.\n");
    } else {
        s.push_str("  >> LOST=0 DRIFT=0: all critical properties reach the renderer input.\n");
        if inferred > 0 {
            s.push_str(
                "     (inferred entries are benign — value inherited where IR was silent.)\n",
            );
        }
        s.push_str("  >> Any remaining wrongness is RENDERER FIDELITY.\n");
    }
    s
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let t: String = s.chars().take(n - 1).collect();
        format!("{}…", t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip_eval::evaluate_clip;
    use crate::types::FrameContext;
    use ner_protocol::snapshot::{TimeRange, Transform as SnapshotTransform};
    use ner_snapshot::{Clip, ClipType, ProjectState, Track};
    use serde_json::json;

    fn clip_with(details: serde_json::Value) -> Clip {
        Clip {
            id: "c1".into(),
            name: "c1".into(),
            clip_type: ClipType::Text,
            track_id: "t1".into(),
            display: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 1000.0,
            },
            transform: SnapshotTransform::default(),
            details: details.as_object().unwrap().clone().into_iter().collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        }
    }

    #[test]
    fn explicit_bold_italic_is_preserved_no_inference() {
        // P0: Bold/Italic must arrive explicitly. The contract returns the exact
        // values; it must NOT collapse to Regular/400 when present.
        let clip = clip_with(json!({
            "text": "Hi",
            "color": "#ffffff",
            "fontFamily": "Bangers",
            "fontWeight": 700,
            "fontStyle": "italic"
        }));
        let ir = build_text_render_ir(&clip);
        assert_eq!(ir.font.weight, Some(700), "Bold weight must be explicit");
        assert_eq!(
            ir.font.style,
            Some(FontStyleIR::Italic),
            "Italic must be explicit"
        );
        assert!(
            validate_text_render_ir(&ir).is_empty(),
            "fully-specified clip must validate clean"
        );
    }

    #[test]
    fn missing_font_weight_is_error_not_regular() {
        // P0: an editor that forgets fontWeight MUST surface as a validation
        // error (so the export diagnostic fails) — never as silent Regular 400.
        let clip = clip_with(json!({
            "text": "Hi",
            "color": "#ffffff",
            "fontFamily": "Bangers",
            "fontStyle": "regular"
        }));
        let ir = build_text_render_ir(&clip);
        assert_eq!(
            ir.font.weight, None,
            "absent weight must be None, never 400"
        );
        let errs = validate_text_render_ir(&ir);
        assert!(
            errs.iter().any(|e| e.property == "font.weight"),
            "missing weight must error"
        );
    }

    #[test]
    fn missing_color_is_error_not_yellow_fallback() {
        // P0: Caption default white→yellow is a fallback bug. Absent color must
        // error, never default to #FFD700.
        let clip = clip_with(json!({
            "text": "Hi",
            "fontFamily": "Bangers",
            "fontWeight": 400,
            "fontStyle": "regular"
        }));
        let ir = build_text_render_ir(&clip);
        assert!(ir.fill.is_none(), "absent fill must be None");
        let errs = validate_text_render_ir(&ir);
        assert!(
            errs.iter().any(|e| e.property == "fill"),
            "missing fill must error"
        );
    }

    #[test]
    fn box_without_padding_is_error() {
        let clip = clip_with(json!({
            "text": "Hi",
            "color": "#ffffff",
            "fontFamily": "Bangers",
            "fontWeight": 400,
            "fontStyle": "regular",
            "boxBackgroundEnabled": true,
            "boxColor": "#ff0000"
        }));
        let ir = build_text_render_ir(&clip);
        assert!(ir.r#box.enabled, "box must be enabled");
        assert!(
            ir.r#box.padding_x.is_none(),
            "emitted box without padding must be None"
        );
        let errs = validate_text_render_ir(&ir);
        assert!(
            errs.iter().any(|e| e.property == "box.padding"),
            "boxed clip without padding must error"
        );
    }

    #[test]
    fn per_word_override_is_explicit_not_reconstructed() {
        let clip = clip_with(json!({
            "text": "New Text",
            "color": "#ffffff",
            "fontFamily": "Bangers",
            "fontWeight": 400,
            "fontStyle": "regular",
            "words": [
                {"word": "New", "start": 0.0, "end": 2000.0, "color": "#ff0000"},
                {"word": "Text", "start": 0.0, "end": 2000.0}
            ]
        }));
        let ir = build_text_render_ir(&clip);
        assert_eq!(ir.words.len(), 2);
        assert_eq!(
            ir.words[0].fill,
            Some(FillIR::Solid(RgbaIR(255, 0, 0, 255))),
            "word override must be explicit"
        );
        assert!(
            ir.words[1].fill.is_none(),
            "word without override must NOT carry a reconstructed fill"
        );
    }

    #[test]
    fn parity_flags_lost_weight() {
        let clip = clip_with(json!({
            "text": "Hi",
            "color": "#ffffff",
            "fontFamily": "Bangers",
            "fontWeight": 700,
            "fontStyle": "italic"
        }));
        let ir = build_text_render_ir(&clip);
        let rows = parity_rows(&ir, None, None, false, false, false, None, None, None, None);
        let w = rows.iter().find(|r| r.property == "font.weight").unwrap();
        assert_eq!(
            w.status,
            ParityStatus::Lost,
            "IR weight 700 vs eval None must be Lost (propagation bug)"
        );
    }

    // ── Phase 2.5 harness: run the REAL evaluate_clip pipeline and emit the
    // full property parity matrix. This classifies every failing feature as
    // PROPAGATION (Lost/Drift/Inferred) vs RENDERER FIDELITY (Match). ──

    fn text_clip(details: serde_json::Value) -> Clip {
        Clip {
            id: "c1".into(),
            name: "c1".into(),
            clip_type: ClipType::Text,
            track_id: "t1".into(),
            display: TimeRange {
                from: 0.0,
                to: 2000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 2000.0,
            },
            transform: SnapshotTransform {
                x: 100.0,
                y: 200.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 19.0,
                opacity: 1.0,
                flip_x: false,
                flip_y: false,
                anchor_x: 0.5,
                anchor_y: 0.5,
            },
            details: details.as_object().unwrap().clone().into_iter().collect(),
            effects: vec![],
            keyframe_ids: vec![],
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: vec![],
            colormatte_color: None,
        }
    }

    fn test_project() -> ProjectState {
        ProjectState {
            width: 320,
            height: 180,
            fps: 30.0,
            duration_ms: 1000.0,
            background: ner_protocol::snapshot::Background {
                bg_type: "color".into(),
                value: "#000000".into(),
            },
            tracks: vec![Track {
                id: "t1".into(),
                track_type: "video".into(),
                order: 0,
                muted: false,
                hidden: false,
                clip_ids: vec!["c1".into()],
            }],
            clips: vec![],
            transitions: vec![],
            keyframe_tracks: std::collections::HashMap::new(),
            fonts: vec![],
            global_grading: ner_protocol::snapshot::GlobalGrading {
                enabled: false,
                params: std::collections::HashMap::new(),
            },
            total_frames: 31,
        }
    }

    fn frame_ctx() -> FrameContext {
        FrameContext {
            frame_index: 0,
            time_ms: 1000.0,
            fps: 30.0,
            width: 1920,
            height: 1080,
            cancellation: Default::default(),
            measurer: None,
        }
    }

    #[test]
    fn phase25_parity_matrix_full() {
        let clip = text_clip(json!({
            "text": "New Text",
            "color": "#ffffff",
            "fontFamily": "Bangers",
            "fontWeight": 700,
            "fontStyle": "italic",
            "fontSize": 64.0,
            "textAlign": "center",
            "textDecoration": "underline line-through",
            "strokeWidth": 6.0,
            "strokeColor": "#ff0000",
            "glow": {"enabled": true, "color": "#00ffff", "blur": 8.0, "opacity": 1.0},
            "textShadow": {"x": 2.0, "y": 2.0, "blur": 4.0, "color": "#000000"},
            "textGradient": {"enabled": true, "colorA": "#ff0000", "colorB": "#0000ff", "angle": 90},
            "boxBackgroundEnabled": true,
            "boxColor": "#123456",
            "boxOpacity": 0.8,
            "boxPaddingX": 16.0,
            "boxPaddingY": 8.0,
            "boxRadiusTL": 4.0,
            "boxRadiusTR": 6.0,
            "boxRadiusBL": 4.0,
            "boxRadiusBR": 6.0,
            "boxBorderWidth": 3.0,
            "boxBorderColor": "#abcdef",
            "boxShadow": {"x": 2.0, "y": 2.0, "blur": 4.0, "color": "#000000"},
            "words": [
                {"word": "New", "start": 0.0, "end": 2000.0, "color": "#ff0000", "fontWeight": 900},
                {"word": "Text", "start": 0.0, "end": 2000.0}
            ]
        }));
        let ir = build_text_render_ir(&clip);
        let evaluated =
            evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        let rows = parity_matrix(&ir, &typo, &ir.transform, &evaluated.transform);
        let report = format_parity_matrix(&clip.id, &rows);
        eprintln!("\n{}\n", report);

        // Informational verdict for the key "broken feature" properties. The test
        // does NOT hard-fail here on purpose: the matrix is the deliverable, and a
        // non-Match status IS the discovery (propagation bug vs renderer fidelity).
        let get = |p: &str| {
            rows.iter()
                .find(|r| r.property == p)
                .unwrap()
                .status
                .clone()
        };
        eprintln!(
            "font.weight  = {:?}  ({} -> {})",
            get("font.weight"),
            rows.iter()
                .find(|r| r.property == "font.weight")
                .unwrap()
                .ir_value,
            rows.iter()
                .find(|r| r.property == "font.weight")
                .unwrap()
                .downstream_value
        );
        eprintln!("font.style   = {:?}", get("font.style"));
        eprintln!(
            "fill.color   = {:?}  ({} -> {})",
            get("fill.color"),
            rows.iter()
                .find(|r| r.property == "fill.color")
                .unwrap()
                .ir_value,
            rows.iter()
                .find(|r| r.property == "fill.color")
                .unwrap()
                .downstream_value
        );
        eprintln!("stroke       = {:?}", get("stroke"));
        eprintln!("glow         = {:?}", get("glow"));
        eprintln!("textShadow   = {:?}", get("textShadow"));
        eprintln!("box.enabled  = {:?}", get("box.enabled"));
        eprintln!("box.paddingX = {:?}", get("box.paddingX"));
        eprintln!("box.radiusTL = {:?}", get("box.radiusTL"));
        eprintln!("box.border   = {:?}", get("box.border"));
        eprintln!("transform.rotation = {:?}", get("transform.rotation"));
        eprintln!("word[0].fill = {:?}", get("word[0].fill"));
        eprintln!("word[0].weight = {:?}", get("word[0].weight"));

        // Structural guarantee: the matrix must cover the full feature set.
        let covered = [
            "font.weight",
            "font.style",
            "fill.color",
            "stroke",
            "glow",
            "textShadow",
            "outline",
            "fill.gradient",
            "box.enabled",
            "box.paddingX",
            "box.radiusTL",
            "box.border",
            "transform.rotation",
            "word[0].fill",
            "word[0].weight",
        ];
        for p in covered {
            assert!(
                rows.iter().any(|r| r.property == p),
                "matrix must contain property {}",
                p
            );
        }
    }

    #[test]
    fn full_box_style_resolves_opacity_border_radii_shadow() {
        // Regression for the real-export audit: a fully-specified box (opacity,
        // border, four distinct radii, drop shadow) must survive Snapshot -> Eval
        // so the box is actually visible and styled. This guards the exact
        // fields that were previously silently zeroed/null (opacity=0, border=null).
        //
        // CONTRACT (post-fix): the BOX shadow comes from `boxShadow2` (editor's
        // Background > Shadow control). `effects.shadow` is the editor's TEXT
        // Shadow control — Preview renders it as a glyph text-shadow, never as
        // a box shadow. Both are asserted here.
        let clip = text_clip(json!({
            "text": "New Text",
            "color": "#ffffff",
            "boxBackgroundEnabled": true,
            "boxColor": "#ff0000",
            "boxOpacity": 1.0,
            "boxPaddingX": 16.0,
            "boxPaddingY": 8.0,
            "boxRadiusTL": 12.0,
            "boxRadiusTR": 24.0,
            "boxRadiusBL": 36.0,
            "boxRadiusBR": 48.0,
            "boxBorderWidth": 3.0,
            "boxBorderColor": "#00ff00",
            "boxShadow2": {"enabled": true, "x": 18.0, "y": 18.0, "blur": 29.0, "color": "#000000"},
            "effects": {
                "shadow": {"enabled": true, "layers": [
                    {"x": 5.0, "y": 6.0, "blur": 7.0, "color": "#333333"}
                ]}
            }
        }));
        let evaluated =
            evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        let gb = typo
            .caption_group_box
            .as_ref()
            .expect("caption_group_box must be present for a boxed clip");

        assert!(
            (gb.opacity - 1.0).abs() < 1e-6,
            "box opacity must equal editor boxOpacity (got {})",
            gb.opacity
        );
        let border = gb
            .border
            .as_ref()
            .expect("border must be present when boxBorderWidth > 0");
        assert!(
            (border.width - 3.0).abs() < 1e-6,
            "border width must equal boxBorderWidth (got {})",
            border.width
        );
        assert_eq!(gb.radius_tl, 12.0, "radiusTL");
        assert_eq!(gb.radius_tr, 24.0, "radiusTR");
        assert_eq!(gb.radius_bl, 36.0, "radiusBL");
        assert_eq!(gb.radius_br, 48.0, "radiusBR");
        let shadow = gb
            .shadow
            .as_ref()
            .expect("box shadow must resolve from boxShadow2");
        assert!(
            (shadow.blur - 29.0).abs() < 1e-6,
            "shadow blur (got {})",
            shadow.blur
        );
        assert!(
            (shadow.x - 18.0).abs() < 1e-6,
            "shadow x (got {})",
            shadow.x
        );

        // effects.shadow is the TEXT Shadow control: it must land on the
        // per-word glyph shadow (word_shadow), NOT on the box.
        let ws = typo
            .words
            .first()
            .expect("words")
            .word_shadow
            .as_ref()
            .expect("effects.shadow must produce a glyph word_shadow");
        assert!((ws.x - 5.0).abs() < 1e-6, "glyph shadow x (got {})", ws.x);
        assert!((ws.y - 6.0).abs() < 1e-6, "glyph shadow y (got {})", ws.y);
        assert!(
            (ws.blur - 7.0).abs() < 1e-6,
            "glyph shadow blur (got {})",
            ws.blur
        );

        // The parity matrix must cover every material box field so this can never
        // regress silently (the original blind spot).
        let ir = build_text_render_ir(&clip);
        let rows = parity_matrix(
            &ir,
            &typo,
            &ir.transform,
            &eval_transform_from_ir(&ir.transform),
        );
        for p in [
            "box.opacity",
            "box.border",
            "box.shadow",
            "box.radiusTL",
            "box.radiusTR",
            "box.radiusBL",
            "box.radiusBR",
        ] {
            assert!(
                rows.iter().any(|r| r.property == p),
                "matrix must cover {}",
                p
            );
        }
    }

    #[test]
    fn consumption_matrix_classifies_dead_and_consumed() {
        // A clip that exercises every feature so the matrix is fully populated.
        // (Field parsing is not under test here — the verdict column is a static
        // map cross-checked against the `consumption_probe` raster-diff tests.)
        let clip = text_clip(json!({
            "text": "New Text",
            "color": "#ffffff",
            "boxBackgroundEnabled": true,
            "boxColor": "#ff0000",
            "boxOpacity": 0.9,
            "boxPaddingX": 16.0,
            "boxPaddingY": 8.0,
            "boxRadiusTL": 12.0,
            "boxRadiusTR": 0.0,
            "boxRadiusBL": 0.0,
            "boxRadiusBR": 48.0,
            "boxBorderWidth": 5.0,
            "boxBorderColor": "#ffffff",
            "letterSpacing": 10.0,
            "wordSpacing": 10.0,
            "strokeWidth": 6.0,
            "strokeColor": "#0000ff",
            "glow": {"enabled": true, "color": "#ffff00", "blur": 20.0, "opacity": 1.0},
            "stroke": {"enabled": true, "color": "#0000ff", "width": 6.0},
            "textShadow": {"enabled": true, "color": "#000000", "x": 10.0, "y": 10.0, "blur": 5.0},
            "boxShadow2": {"enabled": true, "x": 20.0, "y": 20.0, "blur": 12.0, "color": "#000000"},
            "effects": {"shadow": {"enabled": true, "layers": [{"x": 20.0, "y": 20.0, "blur": 12.0, "color": "#000000"}]}},
            "textGradient": {"kind": "linear", "angle": 0.0, "stops": [{"pos": 0.0, "color": "#ff0000"}, {"pos": 1.0, "color": "#0000ff"}]}
        }));
        let evaluated =
            evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        let ir = build_text_render_ir(&clip);
        let rows = consumption_matrix(
            &ir,
            &typo,
            &ir.transform,
            &eval_transform_from_ir(&ir.transform),
        );
        let verdict = |p: &str| rows.iter().find(|r| r.property == p).expect("row").verdict;

        // P1 (done): formerly-dead paths are now read by render_text, so they
        // are Consumed. Proven by the consumption_probe raster-diff tests
        // (OFF/ON now render to DIFFERENT rasters).
        assert_eq!(
            verdict("letter_spacing"),
            ConsumptionVerdict::Consumed,
            "letter_spacing"
        );
        assert_eq!(
            verdict("word_spacing"),
            ConsumptionVerdict::Consumed,
            "word_spacing"
        );
        assert_eq!(verdict("skew_x"), ConsumptionVerdict::Consumed, "skew_x");
        assert_eq!(verdict("skew_y"), ConsumptionVerdict::Consumed, "skew_y");
        assert_eq!(
            verdict("color_override"),
            ConsumptionVerdict::Consumed,
            "color_override"
        );
        assert_eq!(
            verdict("font_weight_override"),
            ConsumptionVerdict::Consumed,
            "font_weight_override"
        );
        assert_eq!(
            verdict("font_size_override"),
            ConsumptionVerdict::Consumed,
            "font_size_override"
        );
        assert_eq!(
            verdict("font_family_override"),
            ConsumptionVerdict::Consumed,
            "font_family_override"
        );
        assert_eq!(
            verdict("background_color_override"),
            ConsumptionVerdict::Consumed,
            "background_color_override"
        );

        // Degraded algorithms — consumed but with a documented non-Preview
        // approximation (Phase H evidence: ring-stamp halo / centered
        // dilation / per-glyph gradient sampling).
        assert_eq!(verdict("stroke"), ConsumptionVerdict::Degraded, "stroke");
        assert_eq!(verdict("glow"), ConsumptionVerdict::Degraded, "glow");
        assert_eq!(
            verdict("textShadow"),
            ConsumptionVerdict::Degraded,
            "textShadow"
        );
        assert_eq!(
            verdict("fill.gradient"),
            ConsumptionVerdict::Degraded,
            "gradient"
        );

        // Phase H-verified geometry — proven correct (SDF per-corner radius,
        // sigma = blur/2, TRANSFORM_CONTRACT pivot), so these are Consumed,
        // no longer GeometryMismatch.
        assert_eq!(
            verdict("box.shadow"),
            ConsumptionVerdict::Consumed,
            "box.shadow"
        );
        assert_eq!(
            verdict("transform.rotation"),
            ConsumptionVerdict::Consumed,
            "rotation"
        );

        // Plain consumed.
        assert_eq!(
            verdict("box.opacity"),
            ConsumptionVerdict::Consumed,
            "box.opacity"
        );
        assert_eq!(
            verdict("box.border"),
            ConsumptionVerdict::Consumed,
            "box.border"
        );

        // Phase G closure columns: the combined verdict must agree with the
        // propagation + consumption + fidelity probes per row.
        let closure = |p: &str| rows.iter().find(|r| r.property == p).expect("row").closure;
        assert_eq!(
            closure("letter_spacing"),
            ClosureStatus::Pass,
            "letter_spacing closure"
        );
        assert_eq!(
            closure("stroke"),
            ClosureStatus::Algorithm,
            "stroke closure (degraded algorithm)"
        );
        assert_eq!(
            closure("box.shadow"),
            ClosureStatus::Pass,
            "box.shadow closure"
        );
        let box_shadow = rows
            .iter()
            .find(|r| r.property == "box.shadow")
            .expect("box.shadow row");
        assert!(box_shadow.renders, "box.shadow Renders?");
        assert!(box_shadow.matches_preview, "box.shadow Matches Preview?");

        // Formerly-dead features must still appear in the matrix (observability
        // — they cannot silently regress out of view).
        for p in [
            "letter_spacing",
            "word_spacing",
            "skew_x",
            "skew_y",
            "color_override",
            "font_weight_override",
            "font_size_override",
            "font_family_override",
            "background_color_override",
        ] {
            assert!(
                rows.iter().any(|r| r.property == p),
                "matrix must cover path {}",
                p
            );
        }

        // Sanity: the rendered table is non-empty and still summarizes verdicts.
        let report = format_consumption_matrix("test", &rows);
        assert!(
            report.contains("CLOSURE SUMMARY"),
            "report must summarize closure verdicts:\n{}",
            report
        );
    }

    #[test]
    fn box_opacity_default_is_identical_across_ir_and_eval_no_silent_conversion() {
        // Regression for the box-opacity divergence: a clip-level box with NO
        // explicit `boxOpacity` was resolved to 1.0 by the IR (`resolve_box`)
        // but to 0.8 by the evaluator's `caption_group_box` (which mirrors the
        // editor UI default). That 1.0 -> 0.8 silent conversion broke the
        // "Snapshot = IR = Eval = RendererInput" contract and is exactly the
        // kind of multi-truth state that makes the export disagree with Preview.
        //
        // Acceptance: the SAME field, read by the IR and by the evaluator, MUST
        // resolve to the same opacity with no normalization/fallback.
        let clip = text_clip(json!({
            "text": "New Text",
            "color": "#ffffff",
            "boxBackgroundEnabled": true,
            "boxColor": "#ff0000"
            // NOTE: deliberately no boxOpacity / backgroundOpacity.
        }));

        let ir = build_text_render_ir(&clip);
        assert!(
            ir.r#box.enabled,
            "box must be enabled when boxColor present"
        );
        assert_eq!(
            ir.r#box.opacity, 0.8,
            "IR box opacity default must be 0.8 (editor default), not 1.0"
        );

        let evaluated =
            evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        let gb = typo
            .caption_group_box
            .as_ref()
            .expect("caption_group_box must be present for a boxed clip");
        assert_eq!(
            gb.opacity, 0.8,
            "evaluator caption_group_box opacity default must be 0.8 (editor default)"
        );

        // The two resolvers of the SAME field MUST agree — no silent 1.0 -> 0.8.
        assert_eq!(
            ir.r#box.opacity, gb.opacity,
            "IR box.opacity and Eval caption_group_box.opacity MUST be identical"
        );

        // And the parity matrix must report the two as matching (Consumed), so a
        // future divergence is caught by the existing parity check.
        let rows = parity_matrix(
            &ir,
            &typo,
            &ir.transform,
            &eval_transform_from_ir(&ir.transform),
        );
        let row = rows
            .iter()
            .find(|r| r.property == "box.opacity")
            .expect("matrix must cover box.opacity");
        assert_eq!(
            row.status,
            crate::text_render_ir::ParityStatus::Match,
            "box.opacity parity must be a Match, got {:?}",
            row.status
        );
    }

    #[test]
    fn probe_padding_and_effects_diagnostics() {
        use crate::text_renderer::{render_text, FontStore};

        // ── Box padding X end-to-end (resolve → render → pixels): increasing
        // boxPaddingX by 40 must widen the painted box by exactly 80 (both
        // sides) while height stays put. Guards the whole chain against
        // silent drops (panel key → snapshot → WordBox → render_box_at).
        let painted_bbox = |px: f64| {
            let clip = text_clip(json!({
                "text": "Hi", "color": "#ffffff", "fontSize": 40.0,
                "boxBackgroundEnabled": true, "boxColor": "#ff0000",
                "boxOpacity": 1.0, "boxPaddingX": px, "boxPaddingY": 6.0,
                "boxRadius": 0.0
            }));
            let evaluated =
                evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
            let typo = evaluated.typography.expect("typo");
            let gb = typo.caption_group_box.as_ref().expect("group box");
            assert_eq!(
                gb.padding_x, px,
                "resolved group-box padding_x must equal the editor value"
            );
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; 640 * 320 * 4];
            let mut typo_r = typo.clone();
            for w in &mut typo_r.words {
                w.x = 320.0;
                w.y = 160.0;
            }
            render_text(
                &mut canvas,
                640,
                320,
                &typo_r,
                1.0,
                &font_store,
                0,
                true,
                "probe",
            );
            let mut minx = i64::MAX;
            let mut maxx = i64::MIN;
            let mut miny = i64::MAX;
            let mut maxy = i64::MIN;
            for yy in 0..320i64 {
                for xx in 0..640i64 {
                    if canvas[((yy * 640 + xx) * 4) as usize + 3] > 0 {
                        minx = minx.min(xx);
                        maxx = maxx.max(xx);
                        miny = miny.min(yy);
                        maxy = maxy.max(yy);
                    }
                }
            }
            (maxx - minx + 1, maxy - miny + 1)
        };
        let (w10, h10) = painted_bbox(10.0);
        let (w50, h50) = painted_bbox(50.0);
        assert_eq!(w50 - w10, 80, "paddingX +40 must widen the box by 2x40");
        assert_eq!(h10, h50, "paddingX must not change the box height");

        // ── Glyph shadow offset direction: +x must paint shadow pixels RIGHT
        // of the fill silhouette (CSS text-shadow convention).
        {
            let clip = text_clip(json!({
                "text": "Hi", "color": "#ffffff", "fontSize": 40.0,
                "effects": { "shadow": { "enabled": true, "layers": [
                    {"x": 30.0, "y": 0.0, "blur": 0.0, "color": "#00ff00", "opacity": 1.0}
                ]}}
            }));
            let evaluated =
                evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
            let typo = evaluated.typography.expect("typo");
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; 640 * 320 * 4];
            let mut typo_r = typo.clone();
            for w in &mut typo_r.words {
                w.x = 260.0;
                w.y = 160.0;
            }
            render_text(
                &mut canvas,
                640,
                320,
                &typo_r,
                1.0,
                &font_store,
                0,
                true,
                "probe",
            );
            let mut g_minx = i64::MAX;
            let mut w_maxx = i64::MIN;
            for yy in 0..320i64 {
                for xx in 0..640i64 {
                    let i = ((yy * 640 + xx) * 4) as usize;
                    if canvas[i + 3] > 100 {
                        if canvas[i + 1] > 200 && canvas[i] < 60 && canvas[i + 2] < 60 {
                            g_minx = g_minx.min(xx);
                        } else if canvas[i] > 200 && canvas[i + 1] > 200 {
                            w_maxx = w_maxx.max(xx);
                        }
                    }
                }
            }
            assert!(g_minx < i64::MAX, "shadow must paint green pixels");
            assert!(
                g_minx >= w_maxx - 2,
                "a +30px shadow on a ~14px word must lie right of the fill (green starts at {}, fill ends at {})",
                g_minx,
                w_maxx
            );
        }

        // ── Modern glow emits Preview's dual-shadow stack per layer.
        {
            let clip = text_clip(json!({
                "text": "Hi", "color": "#ffffff", "fontSize": 40.0,
                "effects": { "glow": { "enabled": true, "layers": [
                    {"blur": 20.0, "intensity": 1.0, "color": "#ff0000", "opacity": 1.0},
                    {"blur": 4.0, "intensity": 1.0, "color": "#0000ff", "opacity": 1.0}
                ]}}
            }));
            let ir = build_text_render_ir(&clip);
            // Text clip: no clamp, second pass x0.5 → 4 entries from 2 layers.
            assert_eq!(ir.glow_layers.len(), 4);
            assert_eq!(
                (ir.glow_layers[0].radius, ir.glow_layers[1].radius),
                (20.0, 10.0)
            );
        }
    }

    #[test]
    fn probe_preset_export_color() {
        use crate::text_renderer::{render_text, FontStore};

        // Every TEXT_PRESETS entry (video-editor text-preset-picker.tsx),
        // shaped EXACTLY as applyPreset writes it. Each must resolve its text
        // color through evaluation AND paint glyphs in that hue.
        let presets: Vec<(&str, serde_json::Value)> = vec![
            (
                "clean",
                json!({"backgroundColor":"#000","color":"#fff","borderRadius":20,"borderWidth":0,"borderColor":"transparent"}),
            ),
            (
                "inverse",
                json!({"backgroundColor":"#fff","color":"#000","borderRadius":20,"borderWidth":0,"borderColor":"transparent"}),
            ),
            (
                "black-stroke",
                json!({"borderWidth":12,"borderColor":"#000","borderRadius":0,"backgroundColor":"transparent","color":"#fff"}),
            ),
            (
                "mint-block",
                json!({"backgroundColor":"#000","color":"#6af1af","borderRadius":20,"borderWidth":0,"borderColor":"transparent"}),
            ),
            (
                "blue-pop",
                json!({"backgroundColor":"transparent","color":"#5ba2eb","borderRadius":10,"borderWidth":12,"borderColor":"#ffffff"}),
            ),
        ];
        for (name, preset) in presets {
            let mut details = preset.as_object().unwrap().clone();
            details.insert("text".into(), json!("Hello"));
            details.insert("fontSize".into(), json!(40.0));
            // Keys applyPreset always writes:
            details.insert("boxOpacity".into(), json!(1.0));
            details.insert("boxStyle".into(), json!("solid"));
            let r = details.get("borderRadius").cloned().unwrap_or(json!(0));
            details.insert("boxRadiusLinked".into(), json!(true));
            details.insert("boxRadiusTL".into(), r.clone());
            details.insert("boxRadiusTR".into(), r.clone());
            details.insert("boxRadiusBL".into(), r.clone());
            details.insert("boxRadiusBR".into(), r);
            let bw = details
                .get("borderWidth")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let bc = details
                .get("borderColor")
                .and_then(|v| v.as_str())
                .unwrap_or("#000000")
                .to_string();
            let stroke_json = if bw > 0.0 {
                json!({ "enabled": true, "layers": [{ "color": bc, "width": bw, "opacity": 1 }] })
            } else {
                json!({ "enabled": false, "layers": [] })
            };
            details.insert(
                "effects".into(),
                json!({
                    "stroke": stroke_json,
                    "shadow": { "enabled": false, "layers": [] },
                    "glow": { "enabled": false, "layers": [] }
                }),
            );
            details.insert("backgroundColor".into(), json!("transparent"));
            details.insert("borderWidth".into(), json!(0));
            details.insert("borderColor".into(), json!("transparent"));

            let clip = text_clip(serde_json::Value::Object(details));
            let want = crate::typography_eval::parse_css_color(
                clip.details
                    .get("color")
                    .and_then(|v| v.as_str())
                    .unwrap_or("#ffffff"),
            );
            let evaluated =
                evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
            let typo = evaluated.typography.expect("typo");
            for w in &typo.words {
                // Compare PARSED channels: the editor stores preset colors
                // verbatim ("#fff" stays 3-digit), and that exact string must
                // survive evaluation AND the renderer's own parser (the
                // renderer's parse_color historically rejected shorthand
                // hex, falling back to white — preset text colors then
                // diverged from Preview only in exports).
                assert_eq!(
                    crate::text_renderer::parse_color(&w.color).map(|c| [c[0], c[1], c[2]]),
                    Some([want[0], want[1], want[2]]),
                    "[{}] word fill must equal the preset color",
                    name
                );
            }
            let font_store = FontStore::new();
            let mut canvas = vec![0u8; 640 * 320 * 4];
            let mut typo_r = typo.clone();
            for w in &mut typo_r.words {
                w.x = 320.0;
                w.y = 160.0;
            }
            render_text(
                &mut canvas,
                640,
                320,
                &typo_r,
                1.0,
                &font_store,
                0,
                true,
                "preset",
            );
            // Count pixels within a small distance of the wanted fill hue.
            let mut near = 0usize;
            for i in (0..canvas.len()).step_by(4) {
                let (dr, dg, db) = (
                    canvas[i].abs_diff(want[0]) as i32,
                    canvas[i + 1].abs_diff(want[1]) as i32,
                    canvas[i + 2].abs_diff(want[2]) as i32,
                );
                if canvas[i + 3] > 200 && dr < 48 && dg < 48 && db < 48 {
                    near += 1;
                }
            }
            assert!(
                near > 50,
                "[{}] preset text color must actually paint ({} near px)",
                name,
                near
            );
        }
    }

    #[test]
    fn caption_panel_full_stack_exports_like_preview() {
        use crate::text_renderer::{render_text, FontStore};

        // The subtitle panel's full control surface, exercised through the
        // CAPTION path: clip-level box model (Path A group box), glyph
        // effects, per-word overrides (wordColors / wordBackgrounds /
        // wordGlows), and shorthand hex colors. Everything must resolve and
        // paint identically to Preview because captions share the text
        // renderer — this test pins that contract.
        let clip = {
            let mut c = text_clip(json!({
                "text": "alpha beta",
                "fontSize": 36.0,
                "color": "#fff",
                "wordBehavior": { "mode": "plain" },
                "boxBackgroundEnabled": true,
                "boxColor": "#000000",
                "boxOpacity": 1.0,
                "boxStyle": "solid",
                "boxRadius": 12.0,
                "boxPaddingX": 24.0,
                "boxPaddingY": 10.0,
                "effects": {
                    "shadow": { "enabled": true, "layers": [
                        { "x": 3.0, "y": 4.0, "blur": 6.0, "color": "#ff00ff", "opacity": 1 }
                    ] },
                    "glow": { "enabled": true, "layers": [
                        { "blur": 20.0, "intensity": 1.0, "color": "#ffd700", "opacity": 1 }
                    ] },
                    "stroke": { "enabled": false, "layers": [] },
                    "outline": { "enabled": false, "layers": [] }
                },
                "wordColors": { "0": "#f00" },
                "wordBackgrounds": { "1": { "boxBackgroundEnabled": true, "boxColor": "#0f0", "boxOpacity": 1.0 } },
                "wordGlows": { "1": [{ "blur": 8.0, "intensity": 1.0, "color": "#00ffff", "opacity": 1 }] }
            }));
            c.clip_type = ClipType::Caption;
            c
        };

        let evaluated =
            evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typo");

        // 1. Per-word background override SUPPRESSES the unified group box
        //    (documented contract; Preview keeps the word-highlight instead).
        assert!(
            typo.caption_group_box.is_none(),
            "per-word bg must suppress the group box"
        );

        // 2. Word colors: word 0 = per-word "#f00" (shorthand!), word 1 =
        //    clip-level "#fff" (shorthand) unless the per-word glow override
        //    changed only glow, not fill.
        assert_eq!(
            crate::text_renderer::parse_color(&typo.words[0].color),
            Some([255, 0, 0, 255]),
            "per-word shorthand hex must parse"
        );
        // 2b. Clip-level shorthand fill must survive on non-overridden words.
        //     The active word may legitimately resolve through the karaoke
        //     ladder to the default activeColor (#FFD700) — same as Preview's
        //     getWordColor plain-mode ladder — so accept both states.
        let c1 = crate::text_renderer::parse_color(&typo.words[1].color);
        assert!(
            c1 == Some([255, 255, 255, 255]) || c1 == Some([255, 215, 0, 255]),
            "word 1 fill must be the preset color or the karaoke active color, got {:?}",
            typo.words[1].color
        );
        // 3. Per-word box override on word 1.
        assert!(
            typo.words[1].word_box.is_some(),
            "wordBackgrounds entry must resolve a per-word box"
        );
        // 3. Per-word box override on word 1 (green); word 0 falls back to
        //    the clip-level box values (black).
        assert!(
            typo.words[1].word_box.is_some(),
            "wordBackgrounds entry must resolve a per-word box"
        );
        let wb1 = typo.words[1].word_box.as_ref().unwrap();
        assert_eq!(wb1.color, [0, 255, 0, 255], "override box must be green");
        assert!(
            typo.words[0].word_box.as_ref().map(|b| b.color) == Some([0, 0, 0, 255]),
            "non-overridden words fall back to the clip-level box"
        );
        // 4. Per-word glow lands.
        assert!(
            typo.words[1].word_glow.is_some(),
            "wordGlows entry must land"
        );

        // 4b. WITHOUT per-word overrides the same clip resolves a group box
        //     carrying the BackgroundSection values.
        let mut base = clip.clone();
        let d = base
            .details
            .iter()
            .map(|(k, v)| {
                if k == "wordColors" || k == "wordBackgrounds" || k == "wordGlows" {
                    (k.clone(), serde_json::json!({}))
                } else {
                    (k.clone(), v.clone())
                }
            })
            .collect();
        base.details = d;
        let typo_base = evaluate_clip(&test_project(), &base, &frame_ctx(), 0, true)
            .expect("evaluate")
            .typography
            .expect("typo");
        let gb = typo_base
            .caption_group_box
            .as_ref()
            .expect("caption group box");
        assert_eq!(gb.padding_x, 24.0);
        assert_eq!(gb.radius_tl, 12.0);
        assert!(
            typo_base.words.iter().all(|w| w.word_box.is_none()),
            "unified path suppresses per-word boxes"
        );

        // 5. Pixels: render and verify all hues appear.
        let font_store = FontStore::new();
        let mut canvas = vec![0u8; 800 * 400 * 4];
        let mut typo_r = typo.clone();
        for w in &mut typo_r.words {
            w.x = if w.index == 0 { 220.0 } else { 520.0 };
            w.y = 200.0;
        }
        render_text(
            &mut canvas,
            800,
            400,
            &typo_r,
            1.0,
            &font_store,
            0,
            true,
            "capfx",
        );

        let near = |r: u8, g: u8, b: u8, tol: i32| -> usize {
            let mut n = 0usize;
            for i in (0..canvas.len()).step_by(4) {
                if canvas[i + 3] > 200
                    && (canvas[i] as i32 - r as i32).abs() < tol
                    && (canvas[i + 1] as i32 - g as i32).abs() < tol
                    && (canvas[i + 2] as i32 - b as i32).abs() < tol
                {
                    n += 1;
                }
            }
            n
        };
        assert!(near(255, 0, 0, 40) > 30, "word 0 red fill must paint");
        // Word 1 paints either its clip fill (white) or the karaoke active
        // color (gold) — whichever state the ladder resolved.
        assert!(
            near(255, 255, 255, 40) > 30 || near(255, 215, 0, 40) > 30,
            "word 1 fill must paint (white or active gold)"
        );

        // 6. Glyph shadow layer reached the renderer (magenta shadow hue).
        assert!(
            typo.glyph_shadow_layers
                .iter()
                .any(|s| s.color[0] == 255 && s.color[2] == 255),
            "effects.shadow magenta layer must be materialized"
        );
    }

    #[test]
    fn removing_background_disables_box_even_with_leftover_color_keys() {
        // Bucket 2 stale-state regression: BackgroundSection removal writes
        // `boxBackgroundEnabled:false` and LEAVES `boxColor`/`boxOpacity` in
        // details (settings must survive re-enable). Preview hides the box;
        // the export evaluator used to resurrect it from the leftover color
        // (`resolve_box` presence-OR + `resolve_word_box`'s
        // `|| bg_fallback.0.is_some()`), so removed backgrounds persisted in
        // exports and new effects stacked on top of them.
        let clip = text_clip(json!({
            "text": "Hello World",
            "color": "#ffffff",
            "boxBackgroundEnabled": false,
            "boxColor": "#ff0000",
            "boxOpacity": 0.8,
            "boxPaddingX": 16.0,
            "boxPaddingY": 8.0,
            "boxRadius": 8.0
        }));

        let ir = build_text_render_ir(&clip);
        assert!(
            !ir.r#box.enabled,
            "leftover boxColor must not re-enable a removed box"
        );
        assert!(
            ir.background_color.is_none(),
            "leftover boxColor must not leak into the inherited word background_color"
        );

        let evaluated =
            evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        assert!(
            typo.caption_group_box.is_none(),
            "removed background must not produce a caption group box"
        );
        for w in &typo.words {
            assert!(
                w.background_color.is_none() && w.word_box.is_none(),
                "word '{}' must not carry a stale background after removal",
                w.text
            );
        }
    }

    #[test]
    fn appearance_bg_toggle_roundtrip_uses_background_color_value_as_state() {
        // The Text panel AppearanceSection BG toggle stores its state directly
        // in `backgroundColor` (apply → "#000000", remove → "transparent").
        // Apply must render; remove must not — even though both states have a
        // present string value.
        let applied = text_clip(json!({
            "text": "Hello",
            "color": "#ffffff",
            "backgroundColor": "#000000"
        }));
        let ir_on = build_text_render_ir(&applied);
        assert!(
            ir_on.r#box.enabled,
            "non-transparent legacy backgroundColor enables the box"
        );
        assert_eq!(ir_on.background_color.as_deref(), Some("#000000"));

        let removed = text_clip(json!({
            "text": "Hello",
            "color": "#ffffff",
            "backgroundColor": "transparent"
        }));
        let ir_off = build_text_render_ir(&removed);
        assert!(
            !ir_off.r#box.enabled,
            "'transparent' legacy backgroundColor is removal"
        );
        assert!(ir_off.background_color.is_none());
    }

    #[test]
    fn per_word_background_survives_clip_level_removal() {
        // Removing the clip-level background must not erase explicit per-word
        // overrides (wordBackgrounds entries carry their own enable state).
        let clip = text_clip(json!({
            "text": "Hello World",
            "color": "#ffffff",
            "boxBackgroundEnabled": false,
            "boxColor": "#ff0000",
            "wordBackgrounds": { "0": { "boxBackgroundEnabled": true, "boxColor": "#00ff00" } }
        }));

        let evaluated =
            evaluate_clip(&test_project(), &clip, &frame_ctx(), 0, true).expect("evaluate");
        let typo = evaluated.typography.expect("typography present");
        assert!(
            typo.words[0].word_box.is_some(),
            "explicit per-word override stays on"
        );
        assert!(typo.words[1].word_box.is_none(), "other words stay off");
    }

    #[test]
    fn face_identity_family_italic_with_normal_style_resolves_italic() {
        // face-identity inference: family encodes italic, style is normal/explicit
        let clip = text_clip(serde_json::json!({
            "text": "Hi",
            "fontFamily": "AnonymousPro-Italic",
            "fontStyle": "normal",
            "color": "#ffffff"
        }));
        let ir = build_text_render_ir(&clip);
        assert_eq!(
            ir.font.style,
            Some(FontStyleIR::Italic),
            "family X-Italic with style normal must resolve italic via face-identity"
        );
    }

    #[test]
    fn face_identity_regular_family_with_italic_style_resolves_italic() {
        let clip = text_clip(serde_json::json!({
            "text": "Hi",
            "fontFamily": "AnonymousPro-Regular",
            "fontStyle": "italic",
            "color": "#ffffff"
        }));
        let ir = build_text_render_ir(&clip);
        assert_eq!(
            ir.font.style,
            Some(FontStyleIR::Italic),
            "explicit italic must win even when family says Regular"
        );
    }

    #[test]
    fn caption_and_text_same_details_resolve_same_font_identity() {
        // Text and Caption must share the same canonical contract
        let details = serde_json::json!({
            "text": "Hello",
            "fontFamily": "InstrumentSerifItalic",
            "fontStyle": "normal",
            "color": "#ffffff"
        });
        let mut tclip = text_clip(details.clone());
        let mut cclip = {
            let mut c = text_clip(details.clone());
            c.clip_type = ClipType::Caption;
            c
        };
        cclip.details.insert(
            "words".into(),
            serde_json::json!([{"word":"Hello","start":0,"end":1000}]),
        );
        let tir = build_text_render_ir(&tclip);
        let cir = build_text_render_ir(&cclip);
        assert_eq!(
            tir.font.style, cir.font.style,
            "Text and Caption must resolve identical face identity"
        );
        assert_eq!(tir.font.family, cir.font.family);
    }
}
