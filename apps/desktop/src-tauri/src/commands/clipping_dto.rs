//! Wire DTOs for the offline clipping subsystem. All types are explicit and
//! serde-typed; no untyped JSON crosses the native boundary.

use octavius_clipping::{
    ClipCandidate, ClipSet, ClippingError, ClippingStatus, EliminationEvidence, EliminationReason,
    EliminationStage, Phase, RankEvidence,
};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClippingStartResult {
    pub job_id: String,
    pub clip_id: String,
    pub status: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClippingStatusDto {
    pub job_id: String,
    pub clip_id: String,
    pub status: &'static str,
    pub phase: &'static str,
    pub stage: String,
    pub percent: u32,
    pub preview_count: usize,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClippingProgress {
    pub job_id: String,
    pub phase: String,
    pub stage: String,
    pub percent: u32,
    pub completed: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClippingDone {
    pub job_id: String,
    pub clip_id: String,
    pub ok: bool,
    pub cancelled: bool,
    pub error: Option<String>,
    pub preview_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClipCandidateDto {
    pub id: String,
    pub title: String,
    pub source_in_ms: f64,
    pub source_out_ms: f64,
    pub duration_ms: f64,
    pub total_score: f64,
    pub transcript_snippet: String,
    pub lines: Vec<String>,
    pub story_name: Option<String>,
    pub output_path: String,
}

/// Additive ranking evidence DTO — snake_case matches the rest of this bridge.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct RankEvidenceDto {
    pub candidate_id: String,
    pub rank: usize,
    pub duration_span_s: f64,
    /// Additive: rendered (gap-free) duration for the same candidate.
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

impl From<&RankEvidence> for RankEvidenceDto {
    fn from(e: &RankEvidence) -> Self {
        Self {
            candidate_id: e.candidate_id.clone(),
            rank: e.rank,
            duration_span_s: e.duration_span_s,
            rendered_duration_s: e.rendered_duration_s,
            raw_score: e.raw_score,
            hook_quality_score: e.hook_quality_score,
            hook_quality_confidence: e.hook_quality_confidence,
            narrative_score: e.narrative_score,
            narrative_confidence: e.narrative_confidence,
            context_score: e.context_score,
            context_confidence: e.context_confidence,
            density_score: e.density_score,
            density_confidence: e.density_confidence,
            retention_score: e.retention_score,
            retention_confidence: e.retention_confidence,
            novelty_score: e.novelty_score,
            novelty_confidence: e.novelty_confidence,
            final_score: e.final_score,
            overall_confidence: e.overall_confidence,
        }
    }
}

/// One typed rejection on the wire. The nested enums keep the reason and the
/// evidence that triggered it together; no stringly-typed reason is emitted.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct EliminationEvidenceDto {
    pub candidate_id: String,
    pub stage: EliminationStage,
    pub reason: EliminationReason,
}

impl From<&EliminationEvidence> for EliminationEvidenceDto {
    fn from(e: &EliminationEvidence) -> Self {
        Self {
            candidate_id: e.candidate_id.clone(),
            stage: e.stage,
            reason: e.reason.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClipSetDto {
    pub clip_id: String,
    pub asset_fingerprint: String,
    pub source_name: String,
    pub main_topic: String,
    pub candidates: Vec<ClipCandidateDto>,
    /// Additive: older persisted sets simply produce an empty vector.
    pub ranking_evidence: Vec<RankEvidenceDto>,
    /// Additive: older persisted sets simply produce an empty vector.
    pub eliminations: Vec<EliminationEvidenceDto>,
    pub stories: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClippingImportResult {
    pub success: bool,
    pub error: Option<String>,
    pub clip_ids: Vec<String>,
    pub project: serde_json::Value,
    /// Additive typed evidence for candidates rejected by import-time
    /// source-range revalidation.
    pub rejections: Vec<EliminationEvidence>,
}

impl ClippingStatusDto {
    pub(crate) fn new(job_id: &str, clip_id: &str, status: ClippingStatus) -> Self {
        Self {
            job_id: job_id.to_string(),
            clip_id: clip_id.to_string(),
            status: match status {
                ClippingStatus::Queued => "queued",
                ClippingStatus::Running => "running",
                ClippingStatus::Complete => "complete",
                ClippingStatus::Failed => "failed",
                ClippingStatus::Cancelled => "cancelled",
            },
            phase: Phase::Preflight.as_str(),
            stage: String::new(),
            percent: 0,
            preview_count: 0,
            error: None,
        }
    }
}

/// Turn a persisted set into the exact shape the results panel consumes.
pub(crate) fn clip_set_dto(set: &ClipSet, root: &std::path::Path) -> ClipSetDto {
    let candidates = set
        .candidates
        .iter()
        .zip(set.render_outputs.iter())
        .map(|(candidate, output)| clip_candidate_dto(candidate, output, root, &set.clip_id))
        .collect();
    ClipSetDto {
        clip_id: set.clip_id.clone(),
        asset_fingerprint: set.asset_fingerprint.clone(),
        source_name: set.source_name.clone(),
        main_topic: set.summary.main_topic.clone(),
        candidates,
        ranking_evidence: set.ranking_evidence.iter().map(RankEvidenceDto::from).collect(),
        eliminations: set.eliminations.iter().map(EliminationEvidenceDto::from).collect(),
        stories: set.stories.iter().map(|story| story.name.clone()).collect(),
        created_at: set.created_at.clone(),
        updated_at: set.updated_at.clone(),
    }
}

fn clip_candidate_dto(
    candidate: &ClipCandidate,
    output: &str,
    root: &std::path::Path,
    clip_id: &str,
) -> ClipCandidateDto {
    ClipCandidateDto {
        id: candidate.id.clone(),
        title: candidate.title.clone(),
        source_in_ms: candidate.hook_start * 1000.0,
        source_out_ms: candidate.ending_end * 1000.0,
        duration_ms: candidate.rendered_duration_s() * 1000.0,
        total_score: candidate.total_score,
        transcript_snippet: candidate.transcript_snippet.clone(),
        lines: vec![
            candidate.hook_text.clone(),
            candidate.body_text.clone(),
            candidate.ending_text.clone(),
        ],
        story_name: candidate.story_name.clone(),
        output_path: root.join(clip_id).join(output).to_string_lossy().into_owned(),
    }
}

pub(crate) fn error_text(error: &ClippingError) -> String {
    error.to_string()
}
