use crate::types::{BoxShadow, Glow, Stroke, TextGradient};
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

