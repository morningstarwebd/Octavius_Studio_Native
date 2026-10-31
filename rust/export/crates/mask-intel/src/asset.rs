use serde::{Deserialize, Serialize};

use crate::source::{MaskSource, SelectionPrompt};
use crate::time::MediaTime;

/// Per-asset tracking configuration. Mirrors the options exposed by the
/// existing tracker plus the neural/flow switches of the future router.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackingSettings {
    pub bidirectional: bool,
    pub use_optical_flow: bool,
    pub use_neural_vos: bool,
    /// Below this composite confidence the frame is marked for review, not
    /// silently accepted.
    pub confidence_threshold: f32,
}

impl Default for TrackingSettings {
    fn default() -> Self {
        Self {
            bidirectional: true,
            use_optical_flow: true,
            use_neural_vos: false,
            confidence_threshold: 0.6,
        }
    }
}

/// Matte refinement applied after the source is rasterized.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatteSettings {
    /// Positive dilates, negative erodes (pixels, source space).
    pub expansion: f32,
    pub feather: f32,
    pub smoothing: f32,
    pub invert: bool,
}

impl Default for MatteSettings {
    fn default() -> Self {
        Self {
            expansion: 0.0,
            feather: 0.0,
            smoothing: 0.0,
            invert: false,
        }
    }
}

/// Correction flavour. Prompt corrections re-run segmentation; direct matte
/// corrections repaint the final alpha and are not re-segmented.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CorrectionKind {
    Prompt,
    DirectMatte,
}

/// One user correction anchored at a source timestamp. Corrections are
/// editable *source* data; the mattes they produce are derived data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CorrectionEvent {
    pub pts: MediaTime,
    pub kind: CorrectionKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompts: Vec<SelectionPrompt>,
    /// When true the correction propagates from `pts` to the end of the
    /// tracked range; when false it applies to this frame only.
    #[serde(default)]
    pub propagate: bool,
}

/// A first-class, shareable mask asset.
///
/// One asset = one logical mask. Any number of effects reference it through
/// [`crate::registry::MaskRegistry`]; correcting the asset updates them all.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaskAsset {
    pub id: String,
    pub clip_id: String,
    pub name: String,
    pub source: MaskSource,
    pub tracking: TrackingSettings,
    pub refinement: MatteSettings,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corrections: Vec<CorrectionEvent>,
    /// Monotonic revision. Any source/prompt/correction/refinement change
    /// bumps it, which invalidates derived matte cache entries.
    #[serde(default)]
    pub revision: u64,
    /// Frame the user authored the selection on.
    pub reference: MediaTime,
    /// Optional tracked bounds (inclusive) in source time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<MediaTime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<MediaTime>,
    /// Matte sequence this asset was last rendered to (None = not rendered).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matte_set_id: Option<String>,
}

impl MaskAsset {
    pub fn new(
        id: impl Into<String>,
        clip_id: impl Into<String>,
        name: impl Into<String>,
        source: MaskSource,
        reference: MediaTime,
    ) -> Self {
        Self {
            id: id.into(),
            clip_id: clip_id.into(),
            name: name.into(),
            source,
            tracking: TrackingSettings::default(),
            refinement: MatteSettings::default(),
            corrections: Vec::new(),
            revision: 0,
            reference,
            start: None,
            end: None,
            matte_set_id: None,
        }
    }

    /// Mark the asset's derived outputs stale. Called for every edit that can
    /// change pixels (prompts, corrections, refinement, tracking settings).
    pub fn bump_revision(&mut self) -> u64 {
        self.revision = self.revision.wrapping_add(1);
        self.revision
    }

    /// Append a correction and bump the revision. Returns the new revision.
    pub fn push_correction(&mut self, correction: CorrectionEvent) -> u64 {
        self.corrections.push(correction);
        self.bump_revision()
    }

    /// True when `pts` falls inside the declared tracked range (inclusive).
    pub fn covers(&self, pts_micros: i64) -> bool {
        let start_ok = self.start.map(|t| pts_micros >= t.micros()).unwrap_or(true);
        let end_ok = self.end.map(|t| pts_micros <= t.micros()).unwrap_or(true);
        start_ok && end_ok
    }
}
