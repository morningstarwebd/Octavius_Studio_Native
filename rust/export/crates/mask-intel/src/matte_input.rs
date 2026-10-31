use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::error::{MaskError, MaskResult};
use crate::matte::{MatteFormat, MatteFrame};
use crate::provider::MatteFrameProvider;
use crate::refine::{refine_frame, MatteRefine};
use crate::time::MediaTime;

/// How stored matte values map to mask coverage.
///
/// A matte is single-channel; this controls whether `1` means included or
/// excluded. The mask-level `inverted` switch is applied AFTER this, so the two
/// never silently cancel each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatteAlpha {
    /// Stored `1` = fully included (the normal soft-alpha matte).
    #[default]
    Coverage,
    /// Stored `1` = excluded. Useful for imported alpha channels that were
    /// authored the other way round.
    Inverted,
}

impl MatteAlpha {
    pub fn from_wire(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "coverage" | "alpha" | "include" => Some(MatteAlpha::Coverage),
            "inverted" | "invert" | "exclude" => Some(MatteAlpha::Inverted),
            _ => None,
        }
    }

    pub fn index(self) -> u32 {
        match self {
            MatteAlpha::Coverage => 1,
            MatteAlpha::Inverted => 2,
        }
    }
}

/// Which clock a matte `pts` was authored against.
///
/// The default is [`MatteTimeDomain::Clip`] so existing projects (whose
/// `mattePtsUs` was written as clip-local time) keep their exact output.
/// Rotoscope-style sets are indexed by source-media time, so authors that
/// bind one to a mask select [`MatteTimeDomain::Source`]. An explicit
/// `mattePtsUs` always wins over the domain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatteTimeDomain {
    /// Time relative to the clip's displayed start (`timeline - display.from`).
    #[default]
    Clip,
    /// Source-media time after trim, speed and reverse mapping.
    Source,
    /// Absolute timeline time.
    Timeline,
}

impl MatteTimeDomain {
    pub fn from_wire(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "clip" | "cliplocal" | "clip-local" => Some(MatteTimeDomain::Clip),
            "source" | "media" => Some(MatteTimeDomain::Source),
            "timeline" | "sequence" | "global" => Some(MatteTimeDomain::Timeline),
            _ => None,
        }
    }
}

/// Deterministic behaviour when the requested matte frame is absent.
///
/// The default is [`MissingMattePolicy::Fail`]: a missing frame is an error,
/// never an unrelated mask or an incidental full-frame reveal. The two constant
/// policies exist for explicit user choices (e.g. "treat untracked frames as
/// empty") and are applied only when authored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MissingMattePolicy {
    /// Error the render. The caller decides whether to hold the last frame.
    #[default]
    Fail,
    /// Coverage 0 (mask excludes everything).
    Transparent,
    /// Coverage 1 (mask includes everything).
    Opaque,
}

impl MissingMattePolicy {
    pub fn from_wire(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "fail" | "error" | "strict" => Some(MissingMattePolicy::Fail),
            "transparent" | "empty" | "zero" => Some(MissingMattePolicy::Transparent),
            "opaque" | "full" | "one" => Some(MissingMattePolicy::Opaque),
            _ => None,
        }
    }

    pub fn index(self) -> u32 {
        match self {
            MissingMattePolicy::Fail => 0,
            MissingMattePolicy::Transparent => 1,
            MissingMattePolicy::Opaque => 2,
        }
    }
}

/// The typed matte input contract carried by a mask entry.
///
/// Identity: `asset_id` names the logical [`crate::MaskAsset`] (diagnostics and
/// registry), `set_id` names the concrete matte sequence the provider resolves.
/// Lookup: `pts` is a source timestamp, quantized to microseconds.
/// Storage: `width`/`height`/`format` are REQUIRED and validated against the
/// frame returned by the provider; a mismatch is an error, never a rescale.
/// Alpha: see [`MatteAlpha`].
/// Missing frames: see [`MissingMattePolicy`].
/// Ownership: resolution returns an `Arc<MatteFrame>`; the renderer holds it for
/// the duration of the frame. The provider owns storage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatteInput {
    /// Logical mask-asset identity. May be empty for imported matte sequences.
    #[serde(default)]
    pub asset_id: String,
    /// Matte sequence identity passed to [`MatteFrameProvider::get_matte`].
    pub set_id: String,
    /// Source presentation timestamp for this frame's matte.
    pub pts: MediaTime,
    /// Clock `pts` was authored against. Defaults to clip-local time.
    #[serde(default)]
    pub time_domain: MatteTimeDomain,
    /// Contractual matte width in pixels. Must match the resolved frame.
    pub width: u32,
    /// Contractual matte height in pixels. Must match the resolved frame.
    pub height: u32,
    pub format: MatteFormat,
    #[serde(default)]
    pub alpha: MatteAlpha,
    #[serde(default)]
    pub missing: MissingMattePolicy,
}

impl MatteInput {
    /// Build an input whose timestamp is a clip-local value in milliseconds.
    pub fn at_ms(
        asset_id: impl Into<String>,
        set_id: impl Into<String>,
        time_ms: f64,
        width: u32,
        height: u32,
        format: MatteFormat,
    ) -> Self {
        let micros = (time_ms * 1000.0).round() as i64;
        Self {
            asset_id: asset_id.into(),
            set_id: set_id.into(),
            pts: MediaTime::new(micros, 1, 1_000_000).expect("1/1e6 is a valid time base"),
            time_domain: MatteTimeDomain::Clip,
            width,
            height,
            format,
            alpha: MatteAlpha::Coverage,
            missing: MissingMattePolicy::Fail,
        }
    }

    /// Resolve this input against a provider, applying the missing-frame policy
    /// and the mask's raster refinement (feather / expansion).
    ///
    /// `refine` is a required argument because a matte that is silently served
    /// unrefined is a silent fallback: the authored soft edge would exist in
    /// one backend and not the other. Both the CPU evaluator and the GPU
    /// executor resolve through here, so they refine the same bytes.
    ///
    /// A provider error other than "unknown set" is propagated unchanged; it is
    /// evidence of a real storage failure, not an absent frame.
    pub fn resolve(
        &self,
        provider: Option<&dyn MatteFrameProvider>,
        refine: MatteRefine,
    ) -> MaskResult<ResolvedMatte> {
        let Some(provider) = provider else {
            return self.on_missing();
        };
        match provider.get_matte(&self.set_id, self.pts) {
            Ok(Some(frame)) => {
                self.validate(&frame)?;
                let refined = refine_frame(&frame, refine.for_alpha(self.alpha));
                Ok(ResolvedMatte::Frame(refined.unwrap_or(frame)))
            }
            Ok(None) | Err(MaskError::UnknownMatteSet(_)) => self.on_missing(),
            Err(err) => Err(err),
        }
    }

    fn on_missing(&self) -> MaskResult<ResolvedMatte> {
        match self.missing {
            MissingMattePolicy::Fail => Err(MaskError::MissingMatte {
                set_id: self.set_id.clone(),
                pts_us: self.pts.micros(),
            }),
            MissingMattePolicy::Transparent => Ok(ResolvedMatte::Constant(0.0)),
            MissingMattePolicy::Opaque => Ok(ResolvedMatte::Constant(1.0)),
        }
    }

    /// The contract is enforced, not repaired: a frame with different
    /// dimensions or storage format can never be silently rescaled or
    /// reinterpreted.
    fn validate(&self, frame: &MatteFrame) -> MaskResult<()> {
        if frame.width != self.width || frame.height != self.height {
            return Err(MaskError::InvalidMatte(format!(
                "set '{}' at {}us: contract {}x{} but frame is {}x{}",
                self.set_id,
                self.pts.micros(),
                self.width,
                self.height,
                frame.width,
                frame.height
            )));
        }
        if frame.format != self.format {
            return Err(MaskError::InvalidMatte(format!(
                "set '{}' at {}us: contract {:?} but frame stores {:?}",
                self.set_id,
                self.pts.micros(),
                self.format,
                frame.format
            )));
        }
        Ok(())
    }

    /// Coverage at a normalized position, with this input's alpha
    /// interpretation applied.
    pub fn sample(&self, resolved: &ResolvedMatte, nx: f64, ny: f64) -> f64 {
        let raw = resolved.sample(nx, ny);
        match self.alpha {
            MatteAlpha::Coverage => raw,
            MatteAlpha::Inverted => 1.0 - raw,
        }
    }
}

/// A matte resolved for one frame: either real pixels or an explicit constant
/// produced by a non-failing missing-frame policy.
#[derive(Clone, Debug)]
pub enum ResolvedMatte {
    Frame(Arc<MatteFrame>),
    Constant(f64),
}

impl ResolvedMatte {
    /// Raw stored coverage at `(nx, ny)` — no alpha interpretation, no mask
    /// opacity/inversion. `Constant` values are clamped.
    pub fn sample(&self, nx: f64, ny: f64) -> f64 {
        match self {
            ResolvedMatte::Frame(frame) => frame.sample_norm(nx, ny),
            ResolvedMatte::Constant(value) => value.clamp(0.0, 1.0),
        }
    }

    pub fn frame(&self) -> Option<&Arc<MatteFrame>> {
        match self {
            ResolvedMatte::Frame(frame) => Some(frame),
            ResolvedMatte::Constant(_) => None,
        }
    }
}
