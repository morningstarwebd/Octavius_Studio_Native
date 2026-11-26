//! Wire DTOs for the offline clipping subsystem. All types are explicit and
//! serde-typed; no untyped JSON crosses the native boundary.

use octavius_clipping::{ClipCandidate, ClipSet, ClippingError, ClippingStatus, Phase};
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

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClipSetDto {
    pub clip_id: String,
    pub asset_fingerprint: String,
    pub source_name: String,
    pub main_topic: String,
    pub candidates: Vec<ClipCandidateDto>,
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
