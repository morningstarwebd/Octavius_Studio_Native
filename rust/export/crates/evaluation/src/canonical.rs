//! Canonical Text Evaluation serializer (Rust side).
//!
//! The Canonical Specification (`specs/canonical-text-schema/*.schema.json`) is
//! the single source of truth for the text-evaluation architecture. This module
//! is the Rust evaluator's serializer: it emits Canonical JSON that MUST be
//! key-for-key identical to the TypeScript serializer
//! (`video-editor/src/features/editor/render/shared/canonical.ts`).
//!
//! Contract:
//! - Every visual property exists on EVERY emitted word (inheritance/merging is
//!   already applied by the evaluator). Renderers never fall back, merge, or
//!   compute anything.
//! - Unknown editor properties fail validation upstream; they are never
//!   silently dropped.
//! - `schemaMajor` = breaking change, `schemaMinor` = new field,
//!   `schemaPatch` = docs/tests only.

use serde::Serialize;

use crate::types::{AnimationKind, BlendMode, TypographyStyle};

// ─── Schema version ─────────────────────────────────────────────────────────

pub const SCHEMA_MAJOR: u32 = 1;
pub const SCHEMA_MINOR: u32 = 1;
pub const SCHEMA_PATCH: u32 = 0;

// ─── Shared value types ─────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalGradientStop {
    pub position: f64,
    pub color: CanonicalColor,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalGradient {
    pub angle: f64,
    pub stops: Vec<CanonicalGradientStop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalStroke {
    pub width: f64,
    pub color: CanonicalColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalShadow {
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub color: CanonicalColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalGlow {
    pub amount: f64,
    pub radius: f64,
    pub color: CanonicalColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalBorder {
    pub width: f64,
    pub color: CanonicalColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalHighlight {
    pub color: CanonicalColor,
    pub opacity: f64,
    pub progress: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalReveal {
    pub progress: f64,
    pub direction: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalTransform2D {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub rotate: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub flip_x: bool,
    pub flip_y: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAnimationMeta {
    pub kind: &'static str,
    pub name: Option<String>,
    pub phase: &'static str,
    pub progress: f64,
    pub easing: &'static str,
    pub delay_ms: f64,
    pub duration_ms: f64,
    pub order: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalAnimOutput {
    pub opacity: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub scale: f64,
    pub rotation_deg: f64,
    pub blur: f64,
}

// ─── Canonical types ────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalTypography {
    pub font_family: String,
    pub font_size: f64,
    pub font_weight: f64,
    pub font_style: &'static str,
    pub letter_spacing: f64,
    pub line_height: f64,
    pub word_spacing: f64,
    pub text_align: &'static str,
    pub writing_mode: &'static str,
    pub text_transform: &'static str,
    pub word_break: &'static str,
    pub max_width: f64,
    pub color: CanonicalColor,
    pub underline: bool,
    pub strikethrough: bool,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub border: Option<CanonicalBorder>,
    pub box_shadow: Option<CanonicalShadow>,
    pub stroke: Option<CanonicalStroke>,
    pub glow: Option<CanonicalGlow>,
    pub text_gradient: Option<CanonicalGradient>,
    pub background_gradient: Option<CanonicalGradient>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalWord {
    pub index: u32,
    pub text: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub line_index: u32,
    pub position_in_line: u32,
    pub line_word_count: u32,
    pub font_family: String,
    pub font_size: f64,
    pub font_weight: f64,
    pub font_style: &'static str,
    pub letter_spacing: f64,
    pub line_height: f64,
    pub word_spacing: f64,
    pub text_align: &'static str,
    pub underline: bool,
    pub strikethrough: bool,
    pub fill_color: CanonicalColor,
    pub fill_gradient: Option<CanonicalGradient>,
    pub background_gradient: Option<CanonicalGradient>,
    pub stroke: Option<CanonicalStroke>,
    pub shadow: Option<CanonicalShadow>,
    pub glow: Option<CanonicalGlow>,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub border: Option<CanonicalBorder>,
    pub opacity: f64,
    pub rotation_deg: f64,
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub skew_x_deg: f64,
    pub skew_y_deg: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub blur: f64,
    pub is_active: bool,
    pub is_appeared: bool,
    pub is_keyword: bool,
    pub is_power: bool,
    pub highlight: Option<CanonicalHighlight>,
    pub reveal: Option<CanonicalReveal>,
    pub blend_mode: &'static str,
    pub clip_opacity: f64,
    pub clip_transform: CanonicalTransform2D,
    pub animation: Option<CanonicalAnimationMeta>,
    pub anim_output: CanonicalAnimOutput,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalSchemaVersion {
    pub schema_major: u32,
    pub schema_minor: u32,
    pub schema_patch: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalLineMetric {
    pub line_index: u32,
    pub height: f64,
    pub width: f64,
    pub start_x: f64,
    pub start_y: f64,
    pub word_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalBounds4 {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalPoint2D {
    pub x: f64,
    pub y: f64,
}

/// Immutable geometry result of the shared layout engine
/// (TRANSFORM_CONTRACT.md §5). Serialized with camelCase keys to match the
/// TS `CanonicalLayout` and `specs/.../canonical.schema.json` `$defs`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalLayout {
    pub version: u32,
    pub box_width: f64,
    pub box_height: f64,
    pub baseline: f64,
    pub content_bounds: CanonicalBounds4,
    pub pivot: CanonicalPoint2D,
    pub line_metrics: Vec<CanonicalLineMetric>,
    pub line_count: u32,
    pub word_count: u32,
    pub layout_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalTextFrame {
    pub schema_version: CanonicalSchemaVersion,
    pub canonical_typography: CanonicalTypography,
    pub canonical_words: Vec<CanonicalWord>,
    pub layout: CanonicalLayout,
}

impl From<&crate::types::LayoutResult> for CanonicalLayout {
    fn from(l: &crate::types::LayoutResult) -> Self {
        CanonicalLayout {
            version: l.version,
            box_width: l.box_width,
            box_height: l.box_height,
            baseline: l.baseline,
            content_bounds: CanonicalBounds4 {
                x0: l.content_bounds.x0,
                y0: l.content_bounds.y0,
                x1: l.content_bounds.x1,
                y1: l.content_bounds.y1,
            },
            pivot: CanonicalPoint2D {
                x: l.pivot.x,
                y: l.pivot.y,
            },
            line_metrics: l
                .line_metrics
                .iter()
                .map(|m| CanonicalLineMetric {
                    line_index: m.line_index,
                    height: m.height,
                    width: m.width,
                    start_x: m.start_x,
                    start_y: m.start_y,
                    word_count: m.word_count,
                })
                .collect(),
            line_count: l.line_count,
            word_count: l.word_count,
            layout_hash: l.layout_hash.clone(),
        }
    }
}

// ─── Typography → CanonicalTypography ───────────────────────────────────────

/// Build a `CanonicalTypography` from a `TypographyStyle` (the parsed
/// evaluator style). Mirrors TS `typographyInputFromDetails` + the
/// `serializeCanonicalTypography` mapping exactly.
pub fn typography_to_canonical(style: &TypographyStyle) -> CanonicalTypography {
    let color = crate::word_resolve::parse_color(&style.color);

    let shadow = style.box_shadow.as_ref().map(|s| CanonicalShadow {
        x: s.x,
        y: s.y,
        blur: s.blur,
        color: CanonicalColor {
            r: s.color[0],
            g: s.color[1],
            b: s.color[2],
            a: s.color[3],
        },
    });

    let stroke = style.stroke.as_ref().map(|s| CanonicalStroke {
        width: s.width,
        color: CanonicalColor {
            r: s.color[0],
            g: s.color[1],
            b: s.color[2],
            a: s.color[3],
        },
    });

    let glow = style.glow.as_ref().map(|g| CanonicalGlow {
        amount: g.amount,
        radius: g.radius,
        color: CanonicalColor {
            r: g.color[0],
            g: g.color[1],
            b: g.color[2],
            a: g.color[3],
        },
    });

    let text_gradient = style.text_gradient.as_ref().map(|g| CanonicalGradient {
        angle: g.angle,
        stops: g
            .stops
            .iter()
            .map(|(pos, col)| CanonicalGradientStop {
                position: *pos,
                color: CanonicalColor {
                    r: col[0],
                    g: col[1],
                    b: col[2],
                    a: col[3],
                },
            })
            .collect(),
    });

    let background_gradient = style
        .background_gradient
        .as_ref()
        .map(|g| CanonicalGradient {
            angle: g.angle,
            stops: g
                .stops
                .iter()
                .map(|(pos, col)| CanonicalGradientStop {
                    position: *pos,
                    color: CanonicalColor {
                        r: col[0],
                        g: col[1],
                        b: col[2],
                        a: col[3],
                    },
                })
                .collect(),
        });

    let underline = style.text_decoration.contains("underline");
    let strikethrough = style.text_decoration.contains("line-through");

    let font_style: &'static str = match style.font_style.as_str() {
        "italic" => "italic",
        "oblique" => "oblique",
        _ => "normal",
    };
    let text_align: &'static str = match style.text_align.as_str() {
        "left" => "left",
        "right" => "right",
        "justify" => "justify",
        _ => "center",
    };
    let writing_mode: &'static str = match style.writing_mode.as_str() {
        "vertical-rl" => "vertical-rl",
        "vertical-lr" => "vertical-lr",
        _ => "horizontal-tb",
    };
    let text_transform: &'static str = match style.text_transform.as_str() {
        "uppercase" => "uppercase",
        "lowercase" => "lowercase",
        "capitalize" => "capitalize",
        _ => "none",
    };
    let word_break: &'static str = match style.word_break.as_str() {
        "break-all" => "break-all",
        "keep-all" => "keep-all",
        _ => "normal",
    };

    CanonicalTypography {
        font_family: style.font_family.clone(),
        font_size: style.font_size,
        font_weight: style.font_weight,
        font_style,
        letter_spacing: if style.letter_spacing.is_finite() {
            style.letter_spacing
        } else {
            0.0
        },
        line_height: if style.line_height.is_finite() {
            if style.line_height <= 10.0 {
                style.font_size * style.line_height
            } else {
                style.line_height
            }
        } else {
            style.font_size * 1.2
        },
        word_spacing: if style.word_spacing.is_finite() {
            style.word_spacing
        } else {
            0.0
        },
        text_align,
        writing_mode,
        text_transform,
        word_break,
        max_width: style.max_width,
        color,
        underline,
        strikethrough,
        background_color: style.background_color.clone(),
        background_opacity: style.background_opacity,
        border_radius: style.border_radius,
        padding: style.padding,
        border: None,
        box_shadow: shadow,
        stroke,
        glow,
        text_gradient,
        background_gradient,
    }
}

/// Build a `CanonicalTypography` honoring the F3 container contract:
/// the typography level mirrors ONLY the legacy text keys
/// (`backgroundColor`/`backgroundOpacity`/`borderRadius`/`padding`/
/// `containerPadding*`/`boxShadow`) plus glyph paint derived from
/// `effects.stroke`, `glow`/`effects.glow`, `textGradient`, and
/// `boxGradientType` → `backgroundGradient`. Caption box-scoped keys
/// (`boxColor`/`boxOpacity`/`boxRadius*`/`boxPadding*`/`boxBorder*`/
/// `boxStyle`/`boxShadow2`) never surface here — they are per-word
/// container styling (see `word_box_state_from_details`).
pub fn typography_to_canonical_with_details(
    style: &crate::types::TypographyStyle,
    details: &std::collections::HashMap<String, serde_json::Value>,
) -> CanonicalTypography {
    let mut t = typography_to_canonical(style);

    let det_str = |k: &str| details.get(k).and_then(|v| v.as_str());
    let det_num = |k: &str| details.get(k).and_then(|v| v.as_f64());

    t.background_color = det_str("backgroundColor").map(|s| s.to_string());
    t.background_opacity = det_num("backgroundOpacity").unwrap_or(0.0);
    t.border_radius = det_num("borderRadius").unwrap_or(0.0);
    // TXT-016 (D4): derived from the same canonical resolution as the IR
    // scalar (resolved padX) — box ?? container ?? legacy scalar ?? 16.
    t.padding = det_num("boxPaddingX")
        .or_else(|| det_num("box_padding_x"))
        .or_else(|| det_num("containerPaddingX"))
        .or_else(|| det_num("padding"))
        .unwrap_or(16.0);

    // Legacy boxShadow only (boxShadow2 is word-scoped, gated on `enabled`).
    t.box_shadow = details
        .get("boxShadow")
        .and_then(|v| v.as_object())
        .map(|s| CanonicalShadow {
            x: s.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
            y: s.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
            blur: s.get("blur").and_then(|v| v.as_f64()).unwrap_or(0.0),
            color: crate::word_resolve::parse_color(
                s.get("color").and_then(|v| v.as_str()).unwrap_or("#000000"),
            ),
        });

    let paint = crate::word_resolve::glyph_paint_from_details(details);
    t.stroke = paint.stroke;
    t.glow = paint.glow;
    t.text_gradient = paint.fill_gradient;

    // Box gradient surfaces at typography level via boxGradientType.
    t.background_gradient = details
        .get("boxGradientType")
        .and_then(|v| v.as_str())
        .map(|_| CanonicalGradient {
            angle: det_num("boxGradientAngle").unwrap_or(90.0),
            stops: vec![
                CanonicalGradientStop {
                    position: 0.0,
                    color: crate::word_resolve::parse_color(
                        det_str("boxGradientColorA").unwrap_or("#000000"),
                    ),
                },
                CanonicalGradientStop {
                    position: 1.0,
                    color: crate::word_resolve::parse_color(
                        det_str("boxGradientColorB").unwrap_or("#000000"),
                    ),
                },
            ],
        });

    t.border = None;
    t
}

// ─── Enum → canonical string mappings (the only place enums map to schema) ──

pub fn canonical_blend_mode_str(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "normal",
        BlendMode::Dissolve => "dissolve",
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
        BlendMode::Overlay => "overlay",
        BlendMode::Darken => "darken",
        BlendMode::Lighten => "lighten",
        BlendMode::ColorDodge => "color-dodge",
        BlendMode::ColorBurn => "color-burn",
        BlendMode::HardLight => "hard-light",
        BlendMode::SoftLight => "soft-light",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
        BlendMode::LinearBurn => "linear-burn",
        BlendMode::DarkerColor => "darker-color",
        BlendMode::LinearDodge => "linear-dodge",
        BlendMode::LighterColor => "lighter-color",
        BlendMode::VividLight => "vivid-light",
        BlendMode::LinearLight => "linear-light",
        BlendMode::PinLight => "pin-light",
        BlendMode::HardMix => "hard-mix",
        BlendMode::Subtract => "subtract",
        BlendMode::Divide => "divide",
    }
}

pub fn canonical_animation_kind_str(kind: AnimationKind) -> &'static str {
    match kind {
        AnimationKind::None => "none",
        AnimationKind::FadeIn => "fade-in",
        AnimationKind::SlideUp => "slide-up",
        AnimationKind::ScalePop => "scale-pop",
        AnimationKind::Bounce => "bounce",
        AnimationKind::PulseGlow => "pulse-glow",
        AnimationKind::WordReveal => "word-reveal",
        AnimationKind::Karaoke => "karaoke",
        AnimationKind::TypeIn => "type-in",
        AnimationKind::SlideUpImpact => "slide-up-impact",
        AnimationKind::StaggeredLineReveal => "staggered-line-reveal",
        AnimationKind::SlideDown => "slide-down",
        AnimationKind::SlideLeft => "slide-left",
        AnimationKind::SlideRight => "slide-right",
        AnimationKind::PopUp => "pop-up",
        AnimationKind::PopDown => "pop-down",
        AnimationKind::ZoomIn => "zoom-in",
        AnimationKind::ZoomOut => "zoom-out",
        AnimationKind::Typewriter => "typewriter",
        AnimationKind::Rotation => "rotation",
        AnimationKind::Flip => "flip",
        AnimationKind::Spin => "spin",
    }
}

// ─── Semantic input (filled by the evaluator; defaults are resolved values) ─

/// All fields are concrete and fully populated by `Default`. The evaluator
/// overrides the fields it computes; anything left at default is a resolved
/// default (see `field-inventory.json`).
#[derive(Debug, Clone, PartialEq)]
pub struct CanonicalWordInput {
    pub index: u32,
    pub text: String,
    pub start_ms: f64,
    pub end_ms: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub line_index: u32,
    pub position_in_line: u32,
    pub line_word_count: u32,
    pub font_family: String,
    pub font_size: f64,
    pub font_weight: f64,
    pub font_style: &'static str,
    pub letter_spacing: f64,
    pub line_height: f64,
    pub word_spacing: f64,
    pub text_align: &'static str,
    pub underline: bool,
    pub strikethrough: bool,
    pub fill_color: CanonicalColor,
    pub fill_gradient: Option<CanonicalGradient>,
    pub background_gradient: Option<CanonicalGradient>,
    pub stroke: Option<CanonicalStroke>,
    pub shadow: Option<CanonicalShadow>,
    pub glow: Option<CanonicalGlow>,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub border: Option<CanonicalBorder>,
    pub opacity: f64,
    pub rotation_deg: f64,
    pub scale: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    pub skew_x_deg: f64,
    pub skew_y_deg: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub blur: f64,
    pub is_active: bool,
    pub is_appeared: bool,
    pub is_keyword: bool,
    pub is_power: bool,
    pub highlight: Option<CanonicalHighlight>,
    pub reveal: Option<CanonicalReveal>,
    pub blend_mode: &'static str,
    pub clip_opacity: f64,
    pub clip_transform: CanonicalTransform2D,
    pub animation: Option<CanonicalAnimationMeta>,
    pub anim_output: CanonicalAnimOutput,
}

impl Default for CanonicalWordInput {
    fn default() -> Self {
        Self {
            index: 0,
            text: String::new(),
            start_ms: 0.0,
            end_ms: 0.0,
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
            line_index: 0,
            position_in_line: 0,
            line_word_count: 0,
            font_family: String::new(),
            font_size: 0.0,
            font_weight: 400.0,
            font_style: "normal",
            letter_spacing: 0.0,
            line_height: 0.0,
            word_spacing: 0.0,
            text_align: "left",
            underline: false,
            strikethrough: false,
            fill_color: CanonicalColor {
                r: 255,
                g: 255,
                b: 255,
                a: 255,
            },
            fill_gradient: None,
            background_gradient: None,
            stroke: None,
            shadow: None,
            glow: None,
            background_color: None,
            background_opacity: 0.0,
            border_radius: 0.0,
            padding: 0.0,
            border: None,
            opacity: 1.0,
            rotation_deg: 0.0,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            skew_x_deg: 0.0,
            skew_y_deg: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            blur: 0.0,
            is_active: false,
            is_appeared: false,
            is_keyword: false,
            is_power: false,
            highlight: None,
            reveal: None,
            blend_mode: "normal",
            clip_opacity: 1.0,
            clip_transform: CanonicalTransform2D {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                flip_x: false,
                flip_y: false,
            },
            animation: None,
            anim_output: CanonicalAnimOutput {
                opacity: 1.0,
                offset_x: 0.0,
                offset_y: 0.0,
                scale: 1.0,
                rotation_deg: 0.0,
                blur: 0.0,
            },
        }
    }
}

impl CanonicalWord {
    pub fn from_input(input: CanonicalWordInput) -> Self {
        Self {
            index: input.index,
            text: input.text,
            start_ms: input.start_ms,
            end_ms: input.end_ms,
            x: input.x,
            y: input.y,
            width: input.width,
            height: input.height,
            line_index: input.line_index,
            position_in_line: input.position_in_line,
            line_word_count: input.line_word_count,
            font_family: input.font_family,
            font_size: input.font_size,
            font_weight: input.font_weight,
            font_style: input.font_style,
            letter_spacing: input.letter_spacing,
            line_height: input.line_height,
            word_spacing: input.word_spacing,
            text_align: input.text_align,
            underline: input.underline,
            strikethrough: input.strikethrough,
            fill_color: input.fill_color,
            fill_gradient: input.fill_gradient,
            background_gradient: input.background_gradient,
            stroke: input.stroke,
            shadow: input.shadow,
            glow: input.glow,
            background_color: input.background_color,
            background_opacity: input.background_opacity,
            border_radius: input.border_radius,
            padding: input.padding,
            border: input.border,
            opacity: input.opacity,
            rotation_deg: input.rotation_deg,
            scale: input.scale,
            offset_x: input.offset_x,
            offset_y: input.offset_y,
            skew_x_deg: input.skew_x_deg,
            skew_y_deg: input.skew_y_deg,
            anchor_x: input.anchor_x,
            anchor_y: input.anchor_y,
            blur: input.blur,
            is_active: input.is_active,
            is_appeared: input.is_appeared,
            is_keyword: input.is_keyword,
            is_power: input.is_power,
            highlight: input.highlight,
            reveal: input.reveal,
            blend_mode: input.blend_mode,
            clip_opacity: input.clip_opacity,
            clip_transform: input.clip_transform,
            animation: input.animation,
            anim_output: input.anim_output,
        }
    }
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn inventory_path() -> std::path::PathBuf {
        let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        manifest_dir
            .join("../../../..")
            .join("specs")
            .join("canonical-text-schema")
            .join("field-inventory.json")
    }

    fn inventory() -> serde_json::Value {
        let raw = std::fs::read_to_string(inventory_path())
            .unwrap_or_else(|e| panic!("cannot read field-inventory.json: {e}"));
        serde_json::from_str(&raw).expect("field-inventory.json is not valid JSON")
    }

    fn inventory_field_names(list: &[serde_json::Value]) -> BTreeSet<String> {
        list.iter()
            .map(|e| e["name"].as_str().unwrap().to_string())
            .collect()
    }

    fn sample_input() -> CanonicalWordInput {
        CanonicalWordInput {
            index: 3,
            text: "Hello".to_string(),
            start_ms: 1000.0,
            end_ms: 2500.0,
            x: 120.0,
            y: 640.0,
            width: 340.0,
            height: 72.0,
            line_index: 1,
            position_in_line: 2,
            line_word_count: 5,
            font_family: "Inter".to_string(),
            font_size: 60.0,
            font_weight: 700.0,
            font_style: "italic",
            letter_spacing: 1.5,
            line_height: 72.0,
            word_spacing: 0.0,
            text_align: "center",
            underline: false,
            strikethrough: true,
            fill_color: CanonicalColor {
                r: 255,
                g: 200,
                b: 50,
                a: 255,
            },
            fill_gradient: Some(CanonicalGradient {
                angle: 90.0,
                stops: vec![
                    CanonicalGradientStop {
                        position: 0.0,
                        color: CanonicalColor {
                            r: 255,
                            g: 255,
                            b: 255,
                            a: 255,
                        },
                    },
                    CanonicalGradientStop {
                        position: 1.0,
                        color: CanonicalColor {
                            r: 0,
                            g: 0,
                            b: 0,
                            a: 255,
                        },
                    },
                ],
            }),
            background_gradient: None,
            stroke: Some(CanonicalStroke {
                width: 2.0,
                color: CanonicalColor {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 255,
                },
            }),
            shadow: Some(CanonicalShadow {
                x: 2.0,
                y: 2.0,
                blur: 4.0,
                color: CanonicalColor {
                    r: 0,
                    g: 0,
                    b: 0,
                    a: 180,
                },
            }),
            glow: None,
            background_color: Some("#00000080".to_string()),
            background_opacity: 0.5,
            border_radius: 8.0,
            padding: 12.0,
            border: None,
            opacity: 0.9,
            rotation_deg: 5.0,
            scale: 1.1,
            offset_x: 3.0,
            offset_y: -2.0,
            skew_x_deg: 0.0,
            skew_y_deg: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            blur: 0.0,
            is_active: true,
            is_appeared: true,
            is_keyword: false,
            is_power: false,
            highlight: None,
            reveal: Some(CanonicalReveal {
                progress: 0.5,
                direction: "left-to-right",
            }),
            blend_mode: "normal",
            clip_opacity: 1.0,
            clip_transform: CanonicalTransform2D {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                flip_x: false,
                flip_y: false,
            },
            animation: Some(CanonicalAnimationMeta {
                kind: "fade-in",
                name: None,
                phase: "in",
                progress: 0.6,
                easing: "ease-out",
                delay_ms: 0.0,
                duration_ms: 500.0,
                order: 2,
            }),
            anim_output: CanonicalAnimOutput {
                opacity: 0.8,
                offset_x: 0.0,
                offset_y: 12.0,
                scale: 1.0,
                rotation_deg: 0.0,
                blur: 0.0,
            },
        }
    }

    #[test]
    fn word_serializer_covers_inventory_exactly() {
        let inv = inventory();
        let expected: BTreeSet<String> =
            inventory_field_names(inv["wordFields"].as_array().unwrap());

        let word = CanonicalWord::from_input(sample_input());
        let json = serde_json::to_value(&word).expect("word serializes");
        let actual: BTreeSet<String> = json.as_object().unwrap().keys().cloned().collect();

        assert_eq!(
            actual,
            expected,
            "CanonicalWord emitted keys must match field-inventory.json wordFields exactly \
             (missing: {:?}, extra: {:?})",
            expected.difference(&actual).collect::<Vec<_>>(),
            actual.difference(&expected).collect::<Vec<_>>()
        );
    }

    #[test]
    fn default_input_emits_frozen_resolved_defaults() {
        let word = CanonicalWord::from_input(CanonicalWordInput::default());
        let json = serde_json::to_value(&word).expect("word serializes");
        let obj = json.as_object().unwrap();

        assert_eq!(obj["opacity"].as_f64().unwrap(), 1.0);
        assert_eq!(obj["scale"].as_f64().unwrap(), 1.0);
        assert_eq!(obj["anchorX"].as_f64().unwrap(), 0.5);
        assert_eq!(obj["anchorY"].as_f64().unwrap(), 0.5);
        assert!(obj["animOutput"]["opacity"].as_f64().unwrap() == 1.0);
        assert!(obj["blendMode"].as_str().unwrap() == "normal");
        assert!(obj["isActive"].as_bool().unwrap() == false);
    }

    #[test]
    fn frame_serializer_is_schema_shaped() {
        let word = CanonicalWord::from_input(sample_input());
        let frame = CanonicalTextFrame {
            schema_version: CanonicalSchemaVersion {
                schema_major: SCHEMA_MAJOR,
                schema_minor: SCHEMA_MINOR,
                schema_patch: SCHEMA_PATCH,
            },
            canonical_typography: CanonicalTypography {
                font_family: "Inter".to_string(),
                font_size: 60.0,
                font_weight: 700.0,
                font_style: "normal",
                letter_spacing: 0.0,
                line_height: 72.0,
                word_spacing: 0.0,
                text_align: "center",
                writing_mode: "horizontal-tb",
                text_transform: "none",
                word_break: "normal",
                max_width: 0.0,
                color: CanonicalColor {
                    r: 255,
                    g: 255,
                    b: 255,
                    a: 255,
                },
                underline: false,
                strikethrough: false,
                background_color: None,
                background_opacity: 0.0,
                border_radius: 0.0,
                padding: 0.0,
                border: None,
                box_shadow: None,
                stroke: None,
                glow: None,
                text_gradient: None,
                background_gradient: None,
            },
            canonical_words: vec![word],
            layout: CanonicalLayout {
                version: 1,
                box_width: 100.0,
                box_height: 60.0,
                baseline: 48.0,
                content_bounds: CanonicalBounds4 {
                    x0: 0.0,
                    y0: 0.0,
                    x1: 100.0,
                    y1: 60.0,
                },
                pivot: CanonicalPoint2D { x: 50.0, y: 30.0 },
                line_metrics: vec![CanonicalLineMetric {
                    line_index: 0,
                    height: 60.0,
                    width: 100.0,
                    start_x: 0.0,
                    start_y: 0.0,
                    word_count: 1,
                }],
                line_count: 1,
                word_count: 1,
                layout_hash: "a1b2c3".to_string(),
            },
        };
        let json = serde_json::to_value(&frame).expect("frame serializes");
        let obj = json.as_object().unwrap();
        assert!(obj.contains_key("schemaVersion"));
        assert!(obj.contains_key("canonicalTypography"));
        assert!(obj.contains_key("canonicalWords"));
        assert!(obj.contains_key("layout"));
        assert_eq!(obj["layout"]["version"].as_u64().unwrap(), 1);
        assert_eq!(
            obj["layout"]["lineMetrics"][0]["lineIndex"]
                .as_u64()
                .unwrap(),
            0
        );
        assert_eq!(
            obj["schemaVersion"]["schemaMajor"].as_u64().unwrap(),
            SCHEMA_MAJOR as u64
        );
    }
}
