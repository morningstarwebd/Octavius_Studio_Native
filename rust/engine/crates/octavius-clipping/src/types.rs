//! Typed contracts for the clipping pipeline.
//!
//! Timings are floating-point **seconds** inside the pipeline (matching
//! Trimora's `AtomicSegment`/`ClipCandidate`), and are converted to the
//! editor's millisecond domain at the Tauri boundary. Never mix the two.

use serde::{Deserialize, Serialize};

use crate::elimination::EliminationEvidence;

/// Round to three decimals, matching Python's `round(x, 3)`.
#[must_use]
pub fn round3(v: f64) -> f64 {
    (v * 1_000.0).round() / 1_000.0
}

/// Round to four decimals, matching Python's `round(x, 4)`.
#[must_use]
pub fn round4(v: f64) -> f64 {
    (v * 10_000.0).round() / 10_000.0
}

/// Clamp into `[0.0, 1.0]`, with NaN mapped to `0.0` (fail-closed score).
#[must_use]
pub fn clamp01(v: f64) -> f64 {
    if v.is_nan() {
        return 0.0;
    }
    v.clamp(0.0, 1.0)
}

/// The role a sentence plays in a short clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SegmentKind {
    Hook,
    Body,
    Ending,
}

impl SegmentKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hook => "hook",
            Self::Body => "body",
            Self::Ending => "ending",
        }
    }
}

/// One timed word from the offline Whisper caption pipeline.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimedWord {
    pub word: String,
    pub start_s: f64,
    pub end_s: f64,
    pub score: f64,
}

/// A sentence with real word timings (the replacement for Trimora's
/// interpolated sentence timestamps). Produced by the caption engine adapter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TimedSentence {
    pub text: String,
    pub start_s: f64,
    pub end_s: f64,
    pub words: Vec<TimedWord>,
}

/// Sentence-level unit of selection (`AtomicSegment` in Trimora).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AtomicSegment {
    pub id: String,
    pub start_s: f64,
    pub end_s: f64,
    pub text: String,
    pub kind: SegmentKind,
    pub order: usize,
}

impl AtomicSegment {
    #[must_use]
    pub fn duration_s(&self) -> f64 {
        (self.end_s - self.start_s).max(0.0)
    }
}

/// Text-heuristic features (`SegmentFeatures` in Trimora).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SegmentFeature {
    pub segment_id: String,
    pub audio_intensity: f64,
    pub text_density: f64,
    pub structure_score: f64,
    pub pattern_score: f64,
    pub total_score: f64,
    pub transcription_confidence: f64,
}

/// A generated short clip. Field names match Trimora's `ClipCandidate`
/// so the results screen keeps the same contract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipCandidate {
    pub id: String,
    pub title: String,
    pub hook_start: f64,
    pub hook_end: f64,
    pub body_start: f64,
    pub body_end: f64,
    pub ending_start: f64,
    pub ending_end: f64,
    /// SOURCE-MEDIA domain: span from hook start to ending end, INCLUDING the
    /// gaps dropped by rendering. Kept verbatim for persisted-input parity;
    /// use `rendered_duration_s()` for anything describing the output clip.
    pub duration: f64,
    pub hook_score: f64,
    pub body_score: f64,
    pub ending_score: f64,
    pub flow_score: f64,
    pub total_score: f64,
    pub status: String,
    pub transcript_snippet: String,
    pub hook_text: String,
    pub body_text: String,
    pub ending_text: String,
    /// Sentence ids, in render order. Used to build "proper lines/sentences".
    pub segment_ids: Vec<String>,
    /// Optional local story label from the deterministic semantic stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_name: Option<String>,
}

impl ClipCandidate {
    /// Source-media span (gaps included). Explicit name for the persisted
    /// `duration` field; ranking evidence reports it as `duration_span_s`.
    #[must_use]
    pub fn source_span_s(&self) -> f64 {
        self.duration
    }

    /// Source ranges in the order ffmpeg must concatenate them.
    #[must_use]
    pub fn ranges(&self) -> [(f64, f64); 3] {
        [
            (self.hook_start, self.hook_end),
            (self.body_start, self.body_end),
            (self.ending_start, self.ending_end),
        ]
    }

    /// RENDERED-CLIP domain: sum of the three concatenated ranges, with the
    /// inter-segment gaps dropped. This is the actual output/timeline length.
    #[must_use]
    pub fn rendered_duration_s(&self) -> f64 {
        self.ranges()
            .iter()
            .map(|(start, end)| (end - start).max(0.0))
            .sum()
    }
}

/// Deterministic, offline replacement for the LLM summary stage.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SemanticSummary {
    pub main_topic: String,
    pub major_topics: Vec<String>,
    pub keywords: Vec<String>,
}

/// Deterministic story boundary produced without any LLM.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StorySummary {
    pub story_id: String,
    pub name: String,
    pub summary: String,
    pub segment_ids: Vec<String>,
    pub quality_score: f64,
}

/// Serialized evidence for one ranked candidate.
///
/// Every value computed by the ranking stage chain is preserved so the editor
/// can explain a decision. This is additive: older persisted sets simply have
/// an empty evidence vector.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RankEvidence {
    pub candidate_id: String,
    pub rank: usize,
    /// SOURCE-MEDIA span (includes dropped gaps).
    pub duration_span_s: f64,
    /// RENDERED-CLIP duration (gaps dropped). Additive with a default so older
    /// Slice 1 evidence still deserializes.
    #[serde(default)]
    pub rendered_duration_s: f64,
    pub raw_score: f64,
    pub hook_quality_score: f64,
    pub hook_quality_confidence: f64,
    pub narrative_score: f64,
    pub narrative_confidence: f64,
    pub context_score: f64,
    pub context_confidence: f64,
    pub density_score: f64,
    pub density_confidence: f64,
    pub retention_score: f64,
    pub retention_confidence: f64,
    pub novelty_score: f64,
    pub novelty_confidence: f64,
    pub final_score: f64,
    pub overall_confidence: f64,
}

/// The persisted result of one "Clip this video" run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipSet {
    pub schema_version: u32,
    /// Timeline clip id this set was generated from.
    pub clip_id: String,
    /// SHA-256 of the resolved source media, used to detect stale results.
    pub asset_fingerprint: String,
    pub source_name: String,
    pub candidates: Vec<ClipCandidate>,
    /// Ranking evidence, index-aligned with `candidates` where available.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ranking_evidence: Vec<RankEvidence>,
    /// Every rejection recorded at its real decision point, in stage order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub eliminations: Vec<EliminationEvidence>,
    /// Rendered MP4 file names, index-aligned with `candidates`.
    #[serde(default)]
    pub render_outputs: Vec<String>,
    #[serde(default)]
    pub summary: SemanticSummary,
    #[serde(default)]
    pub stories: Vec<StorySummary>,
    pub created_at: String,
    pub updated_at: String,
}

impl ClipSet {
    pub const SCHEMA_VERSION: u32 = 1;
}

/// Pipeline phases. Names deliberately mirror Trimora's progress vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Preflight,
    ExtractAudio,
    Chunking,
    Transcribing,
    Merging,
    Segmenting,
    Features,
    Semantic,
    Stories,
    Scoring,
    Ranking,
    Rendering,
    Complete,
    Failed,
    Cancelled,
}

impl Phase {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Preflight => "preflight",
            Self::ExtractAudio => "extracting_audio",
            Self::Chunking => "chunking",
            Self::Transcribing => "transcribing",
            Self::Merging => "merging",
            Self::Segmenting => "segmenting",
            Self::Features => "analyzing",
            Self::Semantic => "analyzing",
            Self::Stories => "analyzing",
            Self::Scoring => "scoring",
            Self::Ranking => "scoring",
            Self::Rendering => "rendering",
            Self::Complete => "complete",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Terminal/live state of a clipping job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClippingStatus {
    Queued,
    Running,
    Complete,
    Failed,
    Cancelled,
}

/// Progress event relayed to the editor over `octavius://clipping-progress`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProgressEvent {
    pub job_id: String,
    pub phase: Phase,
    pub stage: String,
    pub percent: u32,
    #[serde(default)]
    pub completed: u32,
    #[serde(default)]
    pub total: u32,
}

pub use crate::errors::{ClippingError, Result};
