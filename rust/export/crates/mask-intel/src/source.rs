use serde::{Deserialize, Serialize};

use crate::combine::CombineMode;
use crate::time::MediaTime;

/// Polarity of an interactive selection prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PromptPolarity {
    Positive,
    Negative,
}

impl PromptPolarity {
    pub fn sign(self) -> i8 {
        match self {
            PromptPolarity::Positive => 1,
            PromptPolarity::Negative => -1,
        }
    }
}

/// One interactive selection prompt, in normalized source-frame coordinates
/// (`0..1`). Coordinates are never stored in viewer space: the viewer can be
/// scaled, cropped, rotated or showing proxy media.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SelectionPrompt {
    Point {
        position: [f32; 2],
        polarity: PromptPolarity,
    },
    /// `[x, y, width, height]` in normalized coordinates.
    Box {
        bounds: [f32; 4],
        polarity: PromptPolarity,
    },
    Scribble {
        points: Vec<[f32; 2]>,
        polarity: PromptPolarity,
    },
    Text {
        query: String,
    },
    /// Visual exemplar crop, `[x, y, width, height]`.
    Exemplar {
        bounds: [f32; 4],
    },
    ExistingMask {
        mask_id: String,
    },
}

/// Conventional geometric shapes already supported by the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GeometryKind {
    Oval,
    Rectangle,
    Custom,
}

/// AI/manual pixel segmentation provenance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentationSource {
    /// Backend + model identity, e.g. `onnx:mobile-sam:1.0`. Changing it
    /// invalidates derived mattes.
    pub backend_id: String,
    pub prompts: Vec<SelectionPrompt>,
    /// Source time the prompts were authored at (the reference frame).
    pub reference: MediaTime,
}

/// Painting / rotoscoping provenance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaintedSource {
    /// Number of committed strokes. The stroke payload itself stays in the
    /// project document; this is the revision-relevant summary.
    pub stroke_count: u32,
    pub reference: MediaTime,
}

/// Which propagation algorithm produced (or should produce) the matte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrackStrategy {
    /// Affine/similarity fit over geometric mask points (existing tracker).
    Geometric,
    SparseFlow,
    Planar,
    DenseFlow,
    NeuralVos,
    Hybrid,
}

impl TrackStrategy {
    /// True when the strategy needs a neural inference backend.
    pub fn requires_inference(self) -> bool {
        matches!(self, TrackStrategy::NeuralVos | TrackStrategy::Hybrid)
    }
}

/// Tracking direction for temporal propagation and dependency invalidation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrackDirection {
    Forward,
    Backward,
    Bidirectional,
}

/// Tracking provenance for an asset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackedSource {
    pub strategy: TrackStrategy,
    pub reference: MediaTime,
    /// Mask the propagation started from (self for first-pass tracks).
    pub seed_mask_id: Option<String>,
}

/// Reference to an imported/generated per-frame matte sequence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatteSequence {
    pub set_id: String,
    pub version: u32,
}

/// One input of a composite mask: another asset plus its combine mode.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompositeLayer {
    pub mask_id: String,
    pub combine: CombineMode,
}

/// Where a mask's pixels come from. Sources are provenance, not raster data:
/// the raster is produced by the evaluator and cached separately.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "camelCase")]
pub enum MaskSource {
    Geometry {
        kind: GeometryKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<crate::geometry::BezierPath>,
    },
    Segmentation(SegmentationSource),
    Painted(PaintedSource),
    Tracked(TrackedSource),
    Matte(MatteSequence),
    Composite { layers: Vec<CompositeLayer> },
}

impl MaskSource {
    /// True when a matte must be resolved from a provider rather than
    /// evaluated from parameters.
    pub fn needs_matte_provider(&self) -> bool {
        matches!(self, MaskSource::Matte(_))
    }

    /// True when producing/updating this source requires a neural backend.
    pub fn requires_inference(&self) -> bool {
        match self {
            MaskSource::Segmentation(_) => true,
            MaskSource::Tracked(t) => t.strategy.requires_inference(),
            MaskSource::Composite { layers } => !layers.is_empty(),
            _ => false,
        }
    }

    /// Stable tag used in cache keys so a backend swap invalidates mattes.
    pub fn tag(&self) -> &'static str {
        match self {
            MaskSource::Geometry { .. } => "geometry",
            MaskSource::Segmentation(_) => "segmentation",
            MaskSource::Painted(_) => "painted",
            MaskSource::Tracked(_) => "tracked",
            MaskSource::Matte(_) => "matte",
            MaskSource::Composite { .. } => "composite",
        }
    }
}
