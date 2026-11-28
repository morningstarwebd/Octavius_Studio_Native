//! Typed elimination evidence for every candidate rejection.
//!
//! This module only *records* decisions made at their real gates. It never
//! changes a threshold, a score, an ordering or which candidate survives.
//! Every variant maps one-to-one to a condition that exists in the generator,
//! the ranking hard constraints, MMR selection or the shell source-range check.

use serde::{Deserialize, Serialize};

/// The exact decision point that rejected a candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EliminationStage {
    /// `candidates.rs` triple gates and the `PREVIEW_TOP_K` cap.
    CandidateGeneration,
    /// `ranking.rs` `stage_hard_constraints`.
    HardConstraints,
    /// `ranking.rs` `stage_global_optimization` (MMR selection cap).
    GlobalOptimization,
    /// Shell-side Phase 1 timebase filter in `clipping_worker.rs`.
    SourceRangeValidation,
}

/// Which of the two internal gaps failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapSide {
    HookBody,
    BodyEnding,
}

/// A typed rejection reason carrying the values that triggered it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum EliminationReason {
    /// Start times not ordered hook ≤ body ≤ ending.
    NonChronological {
        hook_start_s: f64,
        body_start_s: f64,
        ending_start_s: f64,
    },
    /// A segment ends after the next one starts.
    SegmentOverlap {
        hook_end_s: f64,
        body_start_s: f64,
        body_end_s: f64,
        ending_start_s: f64,
    },
    /// One of the two allowed gaps exceeds `MAX_GAP_SECONDS`.
    ExcessiveGap {
        side: GapSide,
        gap_s: f64,
        maximum_s: f64,
    },
    /// Generator score below `MIN_CANDIDATE_SCORE`.
    CandidateScoreTooLow { observed: f64, minimum: f64 },
    /// Rendered clip duration below `MIN_DURATION_SECONDS`.
    DurationTooShort { observed_s: f64, minimum_s: f64 },
    /// Rendered clip duration above `MAX_DURATION_SECONDS`.
    DurationTooLong { observed_s: f64, maximum_s: f64 },
    /// Raw ranking score below `MIN_RAW_SCORE`.
    RawScoreTooLow { observed: f64, minimum: f64 },
    /// Dropped by a `top_k` cap; `position` is 1-based and deterministic.
    TopKCap { position: usize, limit: usize },
    /// Shell timebase check: candidate not inside the visible source clip.
    SourceRangeNotVisible { hook_start_s: f64, ending_end_s: f64 },
    /// Shell timebase check: one render range failed validation.
    RenderRangeInvalid { start_s: f64, end_s: f64 },
    /// Non-finite source interval (NaN or infinity).
    SourceRangeNonFinite { start_s: f64, end_s: f64 },
    /// Negative source-media start.
    SourceRangeNegative { start_s: f64, end_s: f64 },
    /// Zero-length or reversed source interval.
    SourceRangeEmpty { start_s: f64, end_s: f64 },
    /// Interval extends past the probed media duration.
    SourceRangeExceedsMedia {
        start_s: f64,
        end_s: f64,
        media_duration_s: f64,
    },
}

impl EliminationReason {
    /// Stable key matching the legacy string vocabulary where one exists.
    #[must_use]
    pub fn legacy_key(&self) -> &'static str {
        match self {
            Self::NonChronological { .. } => "non_chronological",
            Self::SegmentOverlap { .. } => "segment_overlap",
            Self::ExcessiveGap { .. } => "excessive_gap",
            Self::CandidateScoreTooLow { .. } => "candidate_score_too_low",
            Self::DurationTooShort { .. } => "duration_too_short",
            Self::DurationTooLong { .. } => "duration_too_long",
            Self::RawScoreTooLow { .. } => "score_too_low",
            Self::TopKCap { .. } => "top_k_cap",
            Self::SourceRangeNotVisible { .. } => "source_range_not_visible",
            Self::RenderRangeInvalid { .. } => "render_range_invalid",
            Self::SourceRangeNonFinite { .. } => "source_range_non_finite",
            Self::SourceRangeNegative { .. } => "source_range_negative",
            Self::SourceRangeEmpty { .. } => "source_range_empty",
            Self::SourceRangeExceedsMedia { .. } => "source_range_exceeds_media",
        }
    }
}

/// One inspectable rejection record. `candidate_id` is the same stable id the
/// generator would have produced (`clip_{hook}_{body}_{ending}`), even for a
/// triple rejected before a `ClipCandidate` was constructed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EliminationEvidence {
    pub candidate_id: String,
    pub stage: EliminationStage,
    pub reason: EliminationReason,
}

impl EliminationReason {
    pub(crate) fn non_chronological(h: f64, b: f64, e: f64) -> Self {
        Self::NonChronological { hook_start_s: h, body_start_s: b, ending_start_s: e }
    }
    pub(crate) fn overlap(he: f64, bs: f64, be: f64, es: f64) -> Self {
        Self::SegmentOverlap { hook_end_s: he, body_start_s: bs, body_end_s: be, ending_start_s: es }
    }
    pub(crate) fn gap(side: GapSide, gap_s: f64, maximum_s: f64) -> Self {
        Self::ExcessiveGap { side, gap_s, maximum_s }
    }
    pub(crate) fn duration_short(observed_s: f64, minimum_s: f64) -> Self {
        Self::DurationTooShort { observed_s, minimum_s }
    }
    pub(crate) fn duration_long(observed_s: f64, maximum_s: f64) -> Self {
        Self::DurationTooLong { observed_s, maximum_s }
    }
    pub(crate) fn raw_score(observed: f64, minimum: f64) -> Self {
        Self::RawScoreTooLow { observed, minimum }
    }
    pub(crate) fn top_k(position: usize, limit: usize) -> Self {
        Self::TopKCap { position, limit }
    }
}

impl EliminationEvidence {
    #[must_use]
    pub fn new(
        candidate_id: impl Into<String>,
        stage: EliminationStage,
        reason: EliminationReason,
    ) -> Self {
        Self {
            candidate_id: candidate_id.into(),
            stage,
            reason,
        }
    }
}
