use std::collections::HashMap;

use serde::Serialize;

// ─── Render Graph ─────────────────────────────────────────────────────────────
// A RenderGraph represents exactly one evaluated output frame.
// It is a DAG of RenderNodes connected via Port references.
// All values are already-evaluated concrete floats — no timeline logic.
// Renderer-agnostic: no GPU handles, no CPU buffer references.
// Serialize is required for the forensic subsystem to dump graph stages as JSON.

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum ColorSpace {
    Srgb,
    Linear,
}

/// Storage and colour semantics of graph colour textures. FP16 execution is
/// limited to nodes whose linear-premultiplied passes are qualified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum WorkingFormat {
    Rgba8Srgb,
    Rgba16FloatLinear,
}

impl Default for WorkingFormat {
    fn default() -> Self { Self::Rgba8Srgb }
}

impl WorkingFormat {
    pub const fn bytes_per_pixel(self) -> u32 {
        match self { Self::Rgba8Srgb => 4, Self::Rgba16FloatLinear => 8 }
    }
    pub const fn alpha_mode(self) -> AlphaMode {
        match self { Self::Rgba8Srgb => AlphaMode::Straight, Self::Rgba16FloatLinear => AlphaMode::Premultiplied }
    }
    pub const fn color_space(self) -> ColorSpace {
        match self { Self::Rgba8Srgb => ColorSpace::Srgb, Self::Rgba16FloatLinear => ColorSpace::Linear }
    }
    /// The graph working format selected by the authoritative production
    /// rendering profile. This is the only mapping profile -> graph format.
    pub const fn from_profile(profile: ner_protocol::rendering_profile::RenderingProfile) -> Self {
        match profile {
            ner_protocol::rendering_profile::RenderingProfile::Rgba8Fast => Self::Rgba8Srgb,
            ner_protocol::rendering_profile::RenderingProfile::Rgba16FloatQuality => Self::Rgba16FloatLinear,
        }
    }
}

impl Default for ColorSpace {
    fn default() -> Self {
        ColorSpace::Srgb
    }
}

#[cfg(test)]
mod profile_format_tests {
    use super::*;
    use ner_protocol::rendering_profile::RenderingProfile;

    #[test]
    fn profile_maps_to_working_format() {
        let fast = WorkingFormat::from_profile(RenderingProfile::Rgba8Fast);
        assert_eq!(fast, WorkingFormat::Rgba8Srgb);
        assert_eq!(fast.alpha_mode(), AlphaMode::Straight);
        assert_eq!(fast.color_space(), ColorSpace::Srgb);

        let quality = WorkingFormat::from_profile(RenderingProfile::Rgba16FloatQuality);
        assert_eq!(quality, WorkingFormat::Rgba16FloatLinear);
        assert_eq!(quality.alpha_mode(), AlphaMode::Premultiplied);
        assert_eq!(quality.color_space(), ColorSpace::Linear);
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderGraph {
    pub nodes: Vec<RenderNode>,
    pub output_node: String,
    pub frame_width: u32,
    pub frame_height: u32,
    pub background_color: [f32; 4],
    pub working_format: WorkingFormat,
    /// Alpha representation stored in colour textures; must match `working_format`.
    pub alpha_mode: AlphaMode,
    /// Colour encoding stored in colour textures; must match `working_format`.
    pub color_space: ColorSpace,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum AlphaMode {
    Straight,
    Premultiplied,
}

impl Default for AlphaMode {
    fn default() -> Self {
        AlphaMode::Premultiplied
    }
}

// ─── Port ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Port {
    pub node_id: String,
}

impl Port {
    pub fn new(node_id: &str) -> Self {
        Self {
            node_id: node_id.to_string(),
        }
    }
}

impl From<&str> for Port {
    fn from(s: &str) -> Self {
        Port::new(s)
    }
}

/// Evaluated temporal neighbour blend attached to a `RenderNode::Media`.
///
/// The executor decodes the neighbour source frame at `neighbour_time_ms` and
/// blends it over the primary frame with `weight` (0..1) in the graph working
/// format: linear premultiplied for the FP16 quality profile, the same
/// semantics as the CPU `vendor::temporal::blend_frames` cross-fade.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct MediaTemporalBlend {
    /// Source-local time of the neighbour frame, in milliseconds.
    pub neighbour_time_ms: f64,
    /// Weight of the neighbour frame (0 = primary only, 1 = neighbour only).
    pub weight: f32,
}

// ─── Render Nodes ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub enum RenderNode {
    /// A decoded media frame (video or image) sourced from a FrameProvider
    Media {
        node_id: String,
        /// Canonical source identifier (the file the clip references). Used for
        /// asset identity, failure attribution, and diagnostics — NOT for the
        /// provider lookup.
        src: String,
        /// Opaque provider-map token naming the decoder CURSOR this node uses.
        /// Equals `src` for a single-owner source; a distinct token when two
        /// concurrent clips share one source and need independent decoder
        /// positions (see `ner_evaluation::provider_key_for`). NEVER a
        /// filesystem path and never used to resolve a file.
        provider_key: String,
        /// Media-local time in ms for seeking
        local_time_ms: f64,
        /// Native dimensions of the decoded frame
        width: f32,
        height: f32,
        /// Optional temporal neighbour blend (Time Interpolation or legacy
        /// Frame Blend %). Evaluated concrete values: the neighbour source
        /// time and the neighbour's blend weight. `None` means the primary
        /// frame is used unchanged. Omitted from serialized graphs when
        /// absent so existing graph dumps/fixtures stay byte-identical.
        #[serde(skip_serializing_if = "Option::is_none")]
        temporal_blend: Option<MediaTemporalBlend>,
    },

    /// Copy/passthrough: samples input texture into a new render target.
    Copy { node_id: String, input: Port },

    /// A solid color fill (background, color matte)
    SolidColor {
        node_id: String,
        color: [f32; 4],
        width: f32,
        height: f32,
    },

    /// A shape clip: solid fill with optional rounded corners. Mirrors the
    /// preview's `player/items/shape.tsx` (a solid rect + border radius).
    Shape {
        node_id: String,
        color: [f32; 4],
        /// Border radius as a fraction (0..1) of half the smaller rect
        /// dimension. 0 = square corners.
        border_radius_norm: f32,
        width: f32,
        height: f32,
    },

    /// Spatial transform (scale, rotation, anchor, flip).
    ///
    /// The output of this node is a **box-sized** texture
    /// (`source_size × scale`). `x`/`y` is the **resolved box-local pivot**
    /// — the anchor point's position in the output texture's pixel space
    /// (`anchor × box_size`), computed by the builder per TRANSFORM_CONTRACT.md
    /// §2.1/§6. The object's top-left position (`transform.x/y`) rides on the
    /// composite layer's `dest_rect`, never here. Renderers consume this
    /// directly and must not re-derive placement from the anchor.
    Transform {
        node_id: String,
        input: Port,
        /// Resolved box-local pivot X (`anchorX * source_width * |scaleX|`).
        x: f64,
        /// Resolved box-local pivot Y (`anchorY * source_height * |scaleY|`).
        y: f64,
        scale_x: f64,
        scale_y: f64,
        rotate: f64,
        anchor_x: f64,
        anchor_y: f64,
        flip_x: bool,
        flip_y: bool,
        /// Source dimensions for computing the transform
        source_width: f32,
        source_height: f32,
    },

    /// Crop (fractional of source dimensions)
    Crop {
        node_id: String,
        input: Port,
        top: f64,
        right: f64,
        bottom: f64,
        left: f64,
    },

    /// Ordered effect stack with pipeline stage metadata
    EffectStack {
        node_id: String,
        input: Port,
        effects: Vec<EffectOp>,
    },

    /// Two-input transition blend
    Transition {
        node_id: String,
        input_a: Port,
        input_b: Port,
        progress: f64,
        kind: String,
        params: HashMap<String, f64>,
        /// Destination rect of the OUTGOING side (input_a) on the canvas.
        /// `None` = full canvas. G1 (PREV-001): carried so the executor can
        /// place each side at its own geometry instead of conforming both
        /// to the outgoing rect.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dest_rect_a: Option<LayerRect>,
        /// Destination rect of the INCOMING side (input_b). `None` = full
        /// canvas. Edge (IN/OUT) placements carry the clip rect on both
        /// sides to preserve the legacy max-target blend path.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dest_rect_b: Option<LayerRect>,
    },

    /// Layer compositing (ordered list with blend modes)
    Composite {
        node_id: String,
        layers: Vec<CompositeLayer>,
    },

    /// Adjustment layer — effects applied to the entire accumulated frame
    Adjustment {
        node_id: String,
        input: Port,
        effects: Vec<EffectOp>,
        opacity: f64,
    },

    /// Text/caption overlay with full typography data.
    ///
    /// `bounds` is the canonical bounding rectangle (x0, y0, x1, y1) in canvas
    /// pixel coordinates, computed by the evaluator/builder. The executor
    /// rasterizes ONLY this region — it never computes layout itself.
    Text {
        node_id: String,
        /// Source clip id (Text/Caption) — carried so the executor can keep
        /// the always-on property trace keyed by clip identity.
        clip_id: String,
        /// The single IR-derived resolved typography (RendererInput). Carried
        /// verbatim from the evaluator; the executor consumes it directly with
        /// NO re-synthesis (Phase D2/D3). This is the only typography object
        /// that flows to the renderer.
        typography: EvaluatedTypography,
        position_x: f64,
        position_y: f64,
        opacity: f64,
        /// Canonical bounding box (x0, y0, x1, y1) in canvas px.
        /// Includes padding for stroke/shadow/glow. Computed by the builder.
        bounds: (f64, f64, f64, f64),
    },

    /// Mask — applies one or more masks to an input
    MaskNode {
        node_id: String,
        input: Port,
        masks: Vec<MaskParams>,
    },

    /// Global color grading — full-frame post pass applied after compositing.
    /// Carries the browser-uniform grading params; renderers pass through
    /// (no-op) when `params.enabled` is false.
    GlobalGrading {
        node_id: String,
        input: Port,
        params: GlobalGradingParams,
    },

    /// Final output — the single texture that is the frame result
    Output { node_id: String, input: Port },
}

impl RenderNode {
    pub fn node_id(&self) -> &str {
        match self {
            RenderNode::Media { node_id, .. } => node_id,
            RenderNode::Copy { node_id, .. } => node_id,
            RenderNode::SolidColor { node_id, .. } => node_id,
            RenderNode::Shape { node_id, .. } => node_id,
            RenderNode::Transform { node_id, .. } => node_id,
            RenderNode::Crop { node_id, .. } => node_id,
            RenderNode::EffectStack { node_id, .. } => node_id,
            RenderNode::Transition { node_id, .. } => node_id,
            RenderNode::Composite { node_id, .. } => node_id,
            RenderNode::Adjustment { node_id, .. } => node_id,
            RenderNode::Text { node_id, .. } => node_id,
            RenderNode::MaskNode { node_id, .. } => node_id,
            RenderNode::GlobalGrading { node_id, .. } => node_id,
            RenderNode::Output { node_id, .. } => node_id,
        }
    }
}

// ─── Effect operation ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct EffectOp {
    pub effect_id: String,
    pub kind: String,
    pub params: EffectParams,
    pub pipeline_stage: PipelineStage,
    /// Canonical per-effect masks (from `effect.params.effectMasks`).
    /// Empty = no masking; the effect pass runs exactly as before.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<MaskParams>,
}

pub use ner_evaluation::types::BlendMode;
/// Canonical effect parameters in factor space (1.0 = identity)
pub use ner_evaluation::types::EffectParams;
/// Re-use PipelineStage from evaluation to maintain a single canonical definition
pub use ner_evaluation::types::PipelineStage;

// ─── Build errors ────────────────────────────────────────────────────────────

/// Why a render graph could not be built for an evaluated frame.
///
/// The builder used to `panic!` when a BETWEEN transition's partner clip was
/// missing, and to silently substitute a cross-dissolve when the transition
/// kind was not recognised. Both are wrong in a live preview: the first kills
/// the render worker, the second publishes a DIFFERENT transition than the
/// user chose while looking like the frame worked.
///
/// Every variant carries the identity needed to find the offending object in
/// the project: the transition, the clips involved, and the frame.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum RenderGraphBuildError {
    /// A BETWEEN transition's partner clip is not in the evaluated frame.
    ///
    /// A BETWEEN transition must always wire two REAL clip chains — never an
    /// opaque-black or transparent placeholder — so the frame cannot be
    /// built at all. The caller holds its last complete frame and reports
    /// the error.
    #[error(
        "BETWEEN transition {transition_id} (kind '{kind}') is missing its paired clip: expected '{expected_pair}', found '{missing_clip_id}' (frame {frame_index}, t={time_ms:.2}ms)"
    )]
    MissingTransitionPair {
        transition_id: String,
        kind: String,
        expected_pair: String,
        missing_clip_id: String,
        frame_index: u64,
        time_ms: f64,
    },
    /// The transition kind is not one the renderer knows.
    ///
    /// Substituting a cross-dissolve here would publish a transition the user
    /// did not choose. The caller holds its last complete frame and reports
    /// the error.
    #[error(
        "unsupported transition kind '{kind}' on transition {transition_id} (frame {frame_index}, t={time_ms:.2}ms)"
    )]
    UnsupportedTransitionKind {
        transition_id: String,
        kind: String,
        frame_index: u64,
        time_ms: f64,
    },
}

// ─── Composite layer ──────────────────────────────────────────────────────────
/// Placement of one source texture onto the output canvas. `None` means
/// "cover the whole texture / whole frame" — the pre-placement default.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Per-layer placement, reserved for layers whose source texture is placed via
/// an explicit affine transform rather than a plain rect (e.g. future sticker /
/// rotation layers). Currently `None` everywhere; kept so the compositor
/// contract does not need a schema break later.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerTransform {
    pub dx: f64,
    pub dy: f64,
    pub scale: f64,
    pub rotation_degrees: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct CompositeLayer {
    pub input: Port,
    pub blend_mode: BlendMode,
    pub opacity: f64,
    pub z_index: i32,
    /// Source region of the input texture to sample. `None` = whole texture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_rect: Option<LayerRect>,
    /// Destination region on the output canvas. `None` = whole canvas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dest_rect: Option<LayerRect>,
    /// Reserved for future affine placement; `None` = rect placement only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<LayerTransform>,
    /// When true the source may carry alpha that is NOT the scene background
    /// (e.g. a mask that clips the clip to transparency). Forces the compositor
    /// to seed the accumulator with the scene background and draw this layer
    /// over it, instead of the legacy "opaque seed copy" used for plain
    /// full-canvas layers. Without this, masked full-canvas clips render the
    /// unmasked regions as transparent-black instead of the background.
    #[serde(default, skip_serializing_if = "is_false")]
    pub source_has_alpha: bool,
    /// Blend-mode param: for Dissolve carries per-clip hash seed 0..1; for HSL formerly 0.5 (now unused but kept for compat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blend_mode_param: Option<f64>,
    /// Composite ordering tiebreaker WITHIN an equal `z_index` band. `0` for
    /// ordinary layers — a stable sort then preserves their insertion order
    /// exactly as before. `1` for the incoming additive-dissolve layer, which
    /// MUST sort ABOVE its outgoing partner so the outgoing clip is always the
    /// opaque seed the additive mix (A + B·progress) depends on. Same-track
    /// clips collide on `z_index` (track_order·1000); without this tiebreaker
    /// the pair's order falls to insertion order and the incoming side can be
    /// captured as the seed, collapsing the dissolve. Not serialized — golden
    /// graph shapes are unchanged.
    #[serde(skip)]
    pub order_rank: u8,
}

fn is_false(v: &bool) -> bool {
    !*v
}

impl Default for CompositeLayer {
    fn default() -> Self {
        Self {
            input: Port::new(""),
            blend_mode: BlendMode::Normal,
            opacity: 1.0,
            z_index: 0,
            source_rect: None,
            dest_rect: None,
            transform: None,
            source_has_alpha: false,
            blend_mode_param: None,
            order_rank: 0,
        }
    }
}

// ─── Text types ───────────────────────────────────────────────────────────────

pub use ner_evaluation::types::LayoutResult;
/// Re-use WordLayout / TypographyStyle (and their field types) from evaluation
/// to maintain a single canonical definition.
pub use ner_evaluation::types::WordLayout;

pub use ner_evaluation::types::WordBox;

pub use ner_evaluation::canonical::CanonicalWord;
pub use ner_evaluation::types::AnimationKind;
pub use ner_evaluation::types::BoxShadow;
pub use ner_evaluation::types::EvaluatedTypography;
pub use ner_evaluation::types::Glow;
pub use ner_evaluation::types::Stroke;
pub use ner_evaluation::types::TextGradient;
pub use ner_evaluation::types::TypographyStyle;
pub use ner_evaluation::types::WordAnimation;

/// Re-use the global grading params (browser-uniform space) from evaluation.
pub use ner_evaluation::grading::GlobalGradingParams;

// ─── Mask types ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
pub struct MaskParams {
    pub shape: MaskShape,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub rotation: f64,
    pub inverted: bool,
    /// How this mask folds into the coverage accumulated by earlier masks.
    pub combine: ner_mask_intel::CombineMode,
    /// Feather distance as a fraction of the element width (0..1). 0 = hard
    /// edge. σ = ½·feather (the slider value is the visible transition width).
    pub feather_norm: f64,
    /// Rounded-rect corner radius as a fraction of half the smaller rect
    /// dimension (0..1). Ignored for oval/custom.
    pub corner_radius: f64,
    /// Mask strength 0..1 — multiplies the mask coverage.
    pub opacity: f64,
    /// Pen/polygon expansion as a fraction of the element width. Consumed by
    /// the custom-shape SDF (`d - expansion_norm * elem_w`); oval/rect
    /// pre-apply expansion into their geometry.
    pub expansion_norm: f64,
    /// Custom polygon vertices in normalized element coordinates (0..1).
    pub points: Vec<(f64, f64)>,
    /// Optional per-frame matte source. When present the resolved matte
    /// replaces the shape coverage; geometry fields above are ignored.
    pub matte: Option<ner_mask_intel::MatteInput>,
}

impl Default for MaskParams {
    fn default() -> Self {
        Self {
            shape: MaskShape::Oval,
            x: 0.5,
            y: 0.5,
            width: 0.0,
            height: 0.0,
            rotation: 0.0,
            inverted: false,
            combine: ner_mask_intel::CombineMode::Lighten,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 1.0,
            expansion_norm: 0.0,
            points: Vec::new(),
            matte: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum MaskShape {
    Oval,
    Rectangle,
    Custom,
}
