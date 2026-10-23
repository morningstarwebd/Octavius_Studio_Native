use std::collections::HashMap;
use std::sync::Arc;
use serde::Serialize;
use super::*;

#[derive(Clone, Debug, Serialize)]
pub struct WordLayout {
    pub text: String,
    /// Global word index (0-based, across all lines).
    pub index: u32,
    /// Line ordinal this word sits on (0-based).
    pub line_index: u32,
    /// Position within its line (0-based).
    pub position_in_line: u32,
    /// Total word count on its line.
    pub line_word_count: u32,
    /// Absolute per-word timeline window (resolved; start_ms default 0,
    /// end_ms default f64::MAX when the word carries no explicit window).
    pub start_ms: f64,
    pub end_ms: f64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Whether the current time falls in the per-word active window
    /// (time-based, mirroring the caption layout semantics).
    pub is_active: bool,
    /// Whether the current time is at/past the word's start.
    pub is_appeared: bool,
    /// Whether the word is flagged keyword/power (drives word-behavior modes).
    pub is_keyword: bool,
    pub is_power: bool,
    pub color: String,
    pub opacity: f64,
    pub font_size: f64,
    pub font_weight: f64,
    pub font_family: String,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub color_override: Option<[u8; 4]>,
    pub opacity_override: Option<f64>,
    pub font_size_override: Option<f64>,
    pub font_weight_override: Option<f64>,
    pub font_family_override: Option<String>,
    pub background_color_override: Option<String>,
    pub background_opacity_override: Option<f64>,
    /// Resolved line alignment for this word's line.
    pub text_align: String,
    pub animation: Option<WordAnimation>,
    /// Per-frame animation result: extra opacity multiplier (0..1).
    pub anim_opacity: f64,
    /// Per-frame animation result: horizontal offset in canvas px.
    pub anim_offset_x: f64,
    /// Per-frame animation result: vertical offset in canvas px.
    pub anim_offset_y: f64,
    /// Per-frame animation result: uniform scale factor.
    pub anim_scale: f64,
    /// Per-frame animation result: gaussian blur radius in px.
    pub anim_blur: f64,
    /// Per-frame animation result: clockwise rotation in degrees (2D, around
    /// the word center). Evaluated by the animation evaluator only.
    pub anim_rotation: f64,
    /// Per-word font style ("normal" | "italic" | "oblique") from wordFontStyles map.
    pub font_style: String,
    /// Static per-word rotation in degrees (from wordRotations map).
    pub rotation: f64,
    /// Static per-word scale (from wordScales map).
    pub scale: f64,
    /// Static per-word x offset (from wordXs map).
    pub offset_x: f64,
    /// Static per-word y offset (from wordYs map).
    pub offset_y: f64,
    /// Skew X in degrees.
    pub skew_x_deg: f64,
    /// Skew Y in degrees.
    pub skew_y_deg: f64,
    /// Anchor X (0..1).
    pub anchor_x: f64,
    /// Anchor Y (0..1).
    pub anchor_y: f64,
    /// Static per-word blur radius (from wordBlurAmount map).
    pub blur: f64,
    /// Resolved per-word box model (from box* keys / wordBoxes map).
    pub word_box: Option<WordBox>,
    /// Per-word underline (from wordDecorations map).
    pub underline: bool,
    /// Per-word strikethrough (from wordDecorations map).
    pub strikethrough: bool,
    /// Per-word shadow (from wordShadows map), overrides style layers.
    pub word_shadow: Option<BoxShadow>,
    /// Per-word glow (from wordGlows map), overrides style layers.
    pub word_glow: Option<Glow>,
    /// Per-word stroke (from wordStrokes map), overrides style layers.
    pub word_stroke: Option<Stroke>,
    /// Per-word outline (from wordOutlines map). Distinct from `word_stroke`:
    /// Preview draws stroke centered AND outline as an outer transparent-fill
    /// wrapper when both are set.
    pub outline: Option<Stroke>,
    /// Per-word fill gradient (from wordGradients map), overrides style gradient.
    pub word_gradient: Option<TextGradient>,
    /// Explicit per-word decoration from the `wordDecorations` map (CSS
    /// tokens). Style-level `textDecoration` is deliberately NOT folded into
    /// this: the evaluator keeps style-inherited state only in the
    /// `underline`/`strikethrough` diagnostic flags, so the renderer can
    /// distinguish "the user decorated this word" from "the style decorates
    /// every word" (the latter must consolidate into one continuous line).
    pub decoration_override: Option<String>,
}

/// Canonical per-word data consumed from `details.words[]` plus the parallel
/// per-word override maps (`wordColors`, `wordOpacities`, `wordSizes`, ...).
pub struct WordData {
    pub text: String,
    pub start_ms: Option<f64>,
    pub end_ms: Option<f64>,
    pub is_keyword: bool,
    pub is_power: bool,
    pub color: Option<String>,
    pub opacity: Option<f64>,
    pub font_size: Option<f64>,
    pub font_weight: Option<f64>,
    pub font_family: Option<String>,
    pub background_color: Option<String>,
    pub background_opacity: Option<f64>,
    /// wordFontStyles map → "normal" | "italic" | "oblique".
    pub font_style: Option<String>,
    /// wordDecorations map → CSS decoration tokens ("underline", "line-through").
    pub decoration: Option<String>,
    /// wordLetterSpacings map → extra advance delta in px.
    pub letter_spacing: Option<f64>,
    /// wordWordSpacings map → per-gap spacing in line layout.
    pub word_spacing: Option<f64>,
    /// wordTextTransforms map → CSS transform applied to `text`.
    pub text_transform: Option<String>,
    /// wordTextAligns map → per-line/per-word alignment override.
    pub text_align: Option<String>,
    /// wordXs map → static per-word x offset.
    pub offset_x: Option<f64>,
    /// wordYs map → static per-word y offset.
    pub offset_y: Option<f64>,
    /// wordRotations map → static per-word rotation in deg.
    pub rotation: Option<f64>,
    /// wordScales map → static per-word scale.
    pub scale: Option<f64>,
    /// wordBlurAmount map → static per-word blur radius.
    pub blur: Option<f64>,
    /// wordShadows map → per-word shadow object.
    pub shadow: Option<BoxShadow>,
    /// wordGlows map → per-word glow object.
    pub glow: Option<Glow>,
    /// wordStrokes map → per-word stroke object.
    pub stroke: Option<Stroke>,
    /// wordOutlines map → per-word outline object.
    pub outline: Option<Stroke>,
    /// wordGradients map → per-word fill gradient object.
    pub gradient: Option<TextGradient>,
    /// wordBoxes map → raw per-word box object (box* keys).
    pub word_box: Option<serde_json::Value>,
}

// ─── LayoutResult (immutable after creation; RenderGraph transports only) ───
// TRANSFORM_CONTRACT.md §3. Geometry only — styling never participates in the
// layout hash. Both the TS and Rust layout engines must produce byte-identical
// `layout_hash` for the same inputs (SHA-256 over the parts below).

pub const LAYOUT_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize)]
pub struct Bounds4 {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LineMetric {
    pub line_index: u32,
    pub height: f64,
    pub width: f64,
    pub start_x: f64,
    pub start_y: f64,
    pub word_count: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct LayoutResult {
    pub version: u32,
    pub box_width: f64,
    pub box_height: f64,
    pub baseline: f64,
    pub content_bounds: Bounds4,
    pub pivot: Point2D,
    pub line_metrics: Vec<LineMetric>,
    pub line_count: u32,
    pub word_count: u32,
    /// Resolved `wordBehavior.mode` ("plain" | "currentWord" | ...). Mirrors
    /// the TS `caption-layout.ts` layout result field. Styling never
    /// participates in the layout hash.
    pub word_behavior: String,
    pub layout_hash: String,
}

impl LayoutResult {
    /// Deterministic SHA-256 over version, box, pivot, baseline, line metrics
    /// and word geometry — key-for-key identical to the TS `computeLayoutHash`.
    pub fn compute_hash(&self, words: &[WordLayout]) -> String {
        use sha2::{Digest, Sha256};
        let mut parts: Vec<String> = Vec::new();
        parts.push(format!("v={}", self.version));
        parts.push(format!("box={:.6},{:.6}", self.box_width, self.box_height));
        parts.push(format!("baseline={:.6}", self.baseline));
        parts.push(format!("pivot={:.6},{:.6}", self.pivot.x, self.pivot.y));
        parts.push(format!(
            "bounds={:.6},{:.6},{:.6},{:.6}",
            self.content_bounds.x0,
            self.content_bounds.y0,
            self.content_bounds.x1,
            self.content_bounds.y1
        ));
        for lm in &self.line_metrics {
            parts.push(format!(
                "line={},{:.6},{:.6},{:.6},{:.6},{}",
                lm.line_index, lm.height, lm.width, lm.start_x, lm.start_y, lm.word_count
            ));
        }
        for w in words {
            parts.push(format!(
                "w={},{:.6},{:.6},{:.6},{:.6}",
                w.line_index, w.x, w.y, w.width, w.height
            ));
        }
        let joined = parts.join("|");
        let digest = Sha256::digest(joined.as_bytes());
        hex::encode(digest)
    }
}

/// Text measurement abstraction so layout can use real font metrics (ab_glyph
/// in the renderer) while falling back to the classic 0.6× heuristic when no
/// font is available. Single canonical layout path lives in `typography_eval`.
pub trait TextMeasurer {
    /// Measure the advance width of `text` at the given font size / weight /
    /// family. Falls back to the heuristic when the family cannot be resolved.
    fn measure(&self, text: &str, font_size: f64, weight: u16, family: &str) -> f64;
    /// Style-aware variant: resolves the exact face (family + weight + style)
    /// so italic/oblique faces are measured with their own advances. Layout
    /// parity with the browser requires this — measuring an italic run with
    /// the upright face mis-positions glyphs and mis-triggers wrapping.
    /// Defaults to [`Self::measure`] for measurers that cannot resolve style.
    fn measure_styled(
        &self,
        text: &str,
        font_size: f64,
        weight: u16,
        style: &str,
        family: &str,
    ) -> f64 {
        let _ = style;
        self.measure(text, font_size, weight, family)
    }
    /// Compute line height for a font size. `css` is the optional CSS line-height
    /// value (a multiplier or px) or f64::NAN when unset.
    fn line_height(&self, font_size: f64, css: f64) -> f64;
}

/// Default heuristic measurer (0.6 × fontSize per char, 1.2 line height).
pub struct HeuristicTextMeasurer;

impl TextMeasurer for HeuristicTextMeasurer {
    fn measure(&self, text: &str, font_size: f64, _weight: u16, _family: &str) -> f64 {
        text.chars().count() as f64 * font_size * 0.6
    }
    fn line_height(&self, font_size: f64, css: f64) -> f64 {
        if css.is_finite() && css > 0.0 {
            if css > font_size * 3.0 {
                // Implausibly large as px — treat as a typo, use default.
                font_size * 1.2
            } else if css <= 10.0 {
                // Unitless multiplier (1.0, 1.2, 1.5, etc.) — multiply by font_size.
                font_size * css
            } else {
                // Absolute px value (e.g. 24px, 48px).
                css
            }
        } else {
            font_size * 1.2
        }
    }
}

/// Canonical typography style — all Phase 6 style properties parsed from
/// `clip.details` in the evaluation layer before layout runs.
#[derive(Clone, Debug, Serialize)]
pub struct TypographyStyle {
    pub font_family: String,
    pub font_size: f64,
    pub font_weight: f64,
    pub color: String,
    pub text_align: String,
    pub background_color: Option<String>,
    pub background_opacity: f64,
    pub border_radius: f64,
    pub padding: f64,
    pub box_shadow: Option<BoxShadow>,
    pub stroke: Option<Stroke>,
    pub text_gradient: Option<TextGradient>,
    pub glow: Option<Glow>,
    pub letter_spacing: f64,
    pub line_height: f64,
    pub font_style: String,
    pub text_transform: String,
    pub text_decoration: String,
    pub word_spacing: f64,
    pub word_break: String,
    pub writing_mode: String,
    pub max_width: f64,
    /// All effect stroke layers (effects.stroke.layers[]).
    pub stroke_layers: Vec<Stroke>,
    /// All effect glow layers (effects.glow.layers[]).
    pub glow_layers: Vec<Glow>,
    /// All effect shadow layers (effects.shadow.layers[]).
    pub shadow_layers: Vec<BoxShadow>,
    /// All effect outline layers (effects.outline.layers[]). Preview renders
    /// them as an OUTER transparent-fill stroke wrapper, distinct from
    /// `stroke_layers` (centered).
    pub outline_layers: Vec<Stroke>,
    /// Box background gradient (from word.box.gradient).
    pub background_gradient: Option<TextGradient>,
}

