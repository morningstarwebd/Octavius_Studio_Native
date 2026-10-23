use std::collections::HashMap;
use serde::Serialize;
use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct EvaluatedTypography {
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
    pub stroke_layers: Vec<Stroke>,
    pub glow_layers: Vec<Glow>,
    pub shadow_layers: Vec<BoxShadow>,
    /// Glyph text-shadow layers from `effects.shadow` (the editor's Text
    /// Shadow control) — ALL enabled layers, in order. Preview paints every
    /// layer as a CSS `text-shadow` on the glyphs; the renderer draws them
    /// all behind the glyph run. Distinct from `shadow_layers`, which holds
    /// BOX shadows (`boxShadow` legacy source).
    pub glyph_shadow_layers: Vec<BoxShadow>,
    /// Effect outline layers (`effects.outline.layers[]`). Preview renders
    /// these as an OUTER transparent-fill stroke wrapper, distinct from
    /// `stroke_layers` (centered). The renderer draws them outside the glyph
    /// edge (full-width outward dilation, no fill).
    pub outline_layers: Vec<Stroke>,
    pub background_gradient: Option<TextGradient>,
    pub words: Vec<WordLayout>,
    /// Immutable LayoutResult (§3 of TRANSFORM_CONTRACT.md) — box, pivot,
    /// baseline, content bounds, line metrics, and the deterministic layout
    /// hash. Produced once by `build_layout`; never mutated downstream.
    pub layout: LayoutResult,
    /// Clip-level container background for boxed text. For the "boxed" caption
    /// modes (`splitBlocks` / `stackedLines` / `doubleLine`) AND plain text the
    /// browser paints ONE container-level background from the clip-level `box*`
    /// fields, spanning the whole run (Preview's "text run background"). The
    /// rasterizer draws this behind the words instead of per-word backgrounds,
    /// which are suppressed whenever `caption_group_box` is `Some` and no word
    /// carries its own background override. `None` when no clip-level box is
    /// configured — those clips use the per-word `WordLayout.word_box` path.
    pub caption_group_box: Option<WordBox>,
    /// Canonical projection of the resolved words — the full 55-field per-word
    /// emission mirroring the TS `EvaluatedClip.canonicalWords` contract.
    /// `None` for clips that do not carry canonical words (non-caption text).
    pub canonical_words: Option<Vec<CanonicalWord>>,
    /// Animation/reveal dynamic state for this frame, produced by
    /// `typography::animation::evaluate_dynamic` from the gallery
    /// `animations.*` family and the reveal technology. `None` = static clip
    /// (no animation configured) — the renderer then behaves exactly as
    /// before this field existed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dynamic: Option<TypographyDynamicState>,
}

/// Renderer-independent animation state for ONE word at one frame. Both
/// animation producers (caption karaoke timeline, gallery engine) fold into
/// this shape; the renderer never knows which producer ran.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct WordRenderState {
    pub visible: bool,
    pub opacity: f64,
    pub scale: f64,
    pub translate_x: f64,
    pub translate_y: f64,
    pub rotation_deg: f64,
    /// `Some(p)` — horizontal wipe at fraction `p` of the word's width
    /// (typewriter / clip-path reveals). `None` — no reveal.
    pub reveal_x: Option<f64>,
}

impl Default for WordRenderState {
    fn default() -> Self {
        Self {
            visible: true,
            opacity: 1.0,
            scale: 1.0,
            translate_x: 0.0,
            translate_y: 0.0,
            rotation_deg: 0.0,
            reveal_x: None,
        }
    }
}

/// Container-level + per-word dynamic state for a typography clip at one
/// frame. The container transform is a similarity transform about the block
/// pivot (uniform scale + rotation + translation), matching the CSS wrapper
/// transform in Preview (`AnimationOverlay.getAnimationOverlayStyle`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TypographyDynamicState {
    pub container_opacity: f64,
    pub container_scale: f64,
    pub container_translate_x: f64,
    pub container_translate_y: f64,
    pub container_rotation_deg: f64,
    /// Whole-block horizontal wipe progress [0..1] (container typewriter).
    pub container_reveal_x: Option<f64>,
    /// Capability warnings for forensic reporting (e.g. degraded 3D modes).
    #[serde(skip_serializing)]
    pub warnings: Vec<String>,
    /// Parallel to `EvaluatedTypography.words`.
    pub words: Vec<WordRenderState>,
}

impl Default for TypographyDynamicState {
    fn default() -> Self {
        Self {
            container_opacity: 1.0,
            container_scale: 1.0,
            container_translate_x: 0.0,
            container_translate_y: 0.0,
            container_rotation_deg: 0.0,
            container_reveal_x: None,
            warnings: Vec::new(),
            words: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct BoxShadow {
    pub x: f64,
    pub y: f64,
    pub blur: f64,
    pub color: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Stroke {
    pub width: f64,
    pub color: [u8; 4],
}

/// Text gradient: kind ("linear" | "radial"), angle for linear, N stops.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TextGradient {
    pub kind: String,
    pub angle: f64,
    pub stops: Vec<(f64, [u8; 4])>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Glow {
    pub amount: f64,
    pub radius: f64,
    pub color: [u8; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Border {
    pub width: f64,
    pub color: [u8; 4],
}

/// Box background gradient (linear/radial with 2 stops + angle).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BoxGradient {
    pub kind: String,
    pub angle: f64,
    pub color_a: String,
    pub color_b: String,
}

/// Per-word box model (background, padding, radius, border, shadow, gradient).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WordBox {
    pub enabled: bool,
    pub color: [u8; 4],
    pub opacity: f64,
    pub padding_x: f64,
    pub padding_y: f64,
    pub radius_tl: f64,
    pub radius_tr: f64,
    pub radius_bl: f64,
    pub radius_br: f64,
    pub blur: f64,
    pub border: Option<Border>,
    pub shadow: Option<BoxShadow>,
    pub gradient: Option<BoxGradient>,
}

