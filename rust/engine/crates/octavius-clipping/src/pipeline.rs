//! Stage orchestration — mirrors `ProductionPipeline.run` including the
//! semantic/story/V10.1 branches. Media I/O and rendering stay in the shell;
//! this module is deterministic and testable without ffmpeg or a GPU.

use crate::candidates::generate_candidates_with_source_range;
use crate::source_range::{filter_accepted_candidates, SourceRangeGate};
use crate::timebase::SourceMapping;
use crate::composer::compose;
use crate::config::{MIN_CANDIDATE_SCORE, PREVIEW_TOP_K};
use crate::features::compute_features_for_all;
use crate::ranking::{rank, RankingResult};
use crate::semantic::{annotate, summarize, topic_blocks};
use crate::story::{build_stories, Blueprint, Coverage};
use crate::types::{
    ClipSet, ClippingError, Phase, ProgressEvent, Result, SemanticSummary, TimedSentence,
};
use crate::v101::{run_v101, EvaluationRecord};

/// Everything the offline ASR adapter hands to the pipeline.
#[derive(Clone, Debug)]
pub struct PipelineInput {
    pub clip_id: String,
    pub asset_fingerprint: String,
    pub source_name: String,
    /// Sentences with real word timings from `octavius-captions`.
    pub sentences: Vec<TimedSentence>,
    pub audio_duration_s: f64,
}

/// Result of the analysis stages, before rendering.
#[derive(Clone, Debug)]
pub struct ClippingOutcome {
    pub clip_set: ClipSet,
    pub ranking: RankingResult,
    pub coverage: Coverage,
    pub blueprints: Vec<Blueprint>,
    pub v101: Vec<EvaluationRecord>,
}

pub use crate::timestamp::now_rfc3339;

fn percent(phase: Phase) -> u32 {
    match phase {
        Phase::Preflight => 1,
        Phase::ExtractAudio => 5,
        Phase::Chunking => 10,
        Phase::Transcribing => 20,
        Phase::Merging => 45,
        Phase::Segmenting => 58,
        Phase::Features => 70,
        Phase::Semantic => 74,
        Phase::Stories => 80,
        Phase::Scoring => 82,
        Phase::Ranking => 85,
        Phase::Rendering => 95,
        Phase::Complete => 100,
        Phase::Failed | Phase::Cancelled => 0,
    }
}

fn check_cancel(job_id: &str, cancelled: &dyn Fn() -> bool) -> Result<()> {
    if cancelled() {
        let _ = job_id;
        Err(ClippingError::Cancelled)
    } else {
        Ok(())
    }
}

/// Run every analysis stage in production order.
pub fn run(
    input: PipelineInput,
    job_id: &str,
    progress: impl FnMut(ProgressEvent),
    cancelled: &dyn Fn() -> bool,
) -> Result<ClippingOutcome> {
    run_with_mapping(input, job_id, None, progress, cancelled)
}

/// Same pipeline with the Phase 1 typed source mapping supplied. The gate is
/// derived from that mapping, so the visible window is enforced in the engine
/// before a candidate enters the accepted result set.
pub fn run_with_mapping(
    input: PipelineInput,
    job_id: &str,
    mapping: Option<SourceMapping>,
    mut progress: impl FnMut(ProgressEvent),
    cancelled: &dyn Fn() -> bool,
) -> Result<ClippingOutcome> {
    let emit = |phase: Phase, stage: &str, completed: u32, total: u32, out: &mut dyn FnMut(ProgressEvent)| {
        out(ProgressEvent {
            job_id: job_id.to_string(),
            phase,
            stage: stage.to_string(),
            percent: percent(phase),
            completed,
            total,
        });
    };

    emit(Phase::Preflight, "Validating source", 0, 1, &mut progress);
    if input.sentences.is_empty()
        || !input.audio_duration_s.is_finite()
        || input.audio_duration_s <= 0.0
    {
        return Err(ClippingError::InvalidInput(
            "no transcript sentences or invalid audio duration".to_string(),
        ));
    }
    let gate = match mapping {
        Some(m) => {
            let mapped = m.audio_duration_seconds();
            if !mapped.is_finite() || (mapped - input.audio_duration_s).abs() > 0.001 {
                return Err(ClippingError::InvalidInput(format!(
                    "source duration {mapped}s does not match pipeline input {}s",
                    input.audio_duration_s
                )));
            }
            SourceRangeGate::from_mapping(m)
        }
        None => SourceRangeGate::from_media(input.audio_duration_s)?,
    };
    check_cancel(job_id, cancelled)?;

    emit(Phase::Chunking, "Building chunk plan", 0, 1, &mut progress);
    let plan = crate::segment::build_chunk_plan(input.audio_duration_s, 0.55);
    let _ranges = crate::segment::build_ranges(
        input.audio_duration_s,
        plan.chunk_seconds,
        plan.overlap_seconds,
    );

    emit(Phase::Transcribing, "Transcription complete", 1, 1, &mut progress);
    let mut chunks = Vec::with_capacity(input.sentences.len());
    let mut word_confidences = Vec::with_capacity(input.sentences.len());
    for (index, sentence) in input.sentences.iter().enumerate() {
        let (chunk, words) = crate::segment::sentence_to_chunk(index, sentence);
        let confidence = words.iter().map(|w| w.score).sum::<f64>() / words.len().max(1) as f64;
        chunks.push(chunk);
        word_confidences.push(if words.is_empty() { 0.5 } else { confidence });
    }
    check_cancel(job_id, cancelled)?;

    emit(Phase::Merging, "Merging transcript", 0, 1, &mut progress);
    let _merged_text = crate::segment::merge_transcript_text(&chunks);

    emit(Phase::Segmenting, "Building atomic segments", 0, 1, &mut progress);
    let segments = crate::segment::build_atomic_segments(&chunks)?;

    emit(Phase::Features, "Computing features", 0, 1, &mut progress);
    let features = compute_features_for_all(&segments, &word_confidences);
    check_cancel(job_id, cancelled)?;

    emit(Phase::Semantic, "Local semantic annotation", 0, 1, &mut progress);
    let summary: SemanticSummary = summarize(&segments);
    let annotations = annotate(&segments, &features, &word_confidences);
    let blocks = topic_blocks(&segments, &annotations);

    emit(Phase::Stories, "Deterministic story composition", 0, 1, &mut progress);
    let boundaries = compose(&segments, &annotations);
    let (stories, blueprints, coverage) = build_stories(&boundaries, &segments, &annotations);
    check_cancel(job_id, cancelled)?;

    emit(Phase::Scoring, "Generating candidates", 0, 1, &mut progress);
    let (candidates, mut eliminations) = generate_candidates_with_source_range(
        &segments,
        &features,
        PREVIEW_TOP_K,
        MIN_CANDIDATE_SCORE,
        &gate,
    );
    if candidates.is_empty() {
        return Err(ClippingError::NoCandidates);
    }

    emit(Phase::Ranking, "Ranking candidates", 0, 1, &mut progress);
    let mut ranking = rank(candidates.clone(), PREVIEW_TOP_K);
    eliminations.extend(ranking.elimination_evidence.iter().cloned());

    // Authoritative engine boundary: no invalid candidate enters the set.
    filter_accepted_candidates(
        &gate,
        &mut ranking.ranked,
        &mut ranking.ranking_evidence,
        &mut eliminations,
    );
    if ranking.ranked.is_empty() {
        return Err(ClippingError::NoCandidates);
    }

    // V10.1 artifact branch: metadata only, never feeds the preview manifest.
    let (portfolio, evaluations) = run_v101(&candidates);

    let now = now_rfc3339();
    let clip_set = ClipSet {
        schema_version: ClipSet::SCHEMA_VERSION,
        clip_id: input.clip_id.clone(),
        asset_fingerprint: input.asset_fingerprint.clone(),
        source_name: input.source_name.clone(),
        candidates: ranking.ranked.clone(),
        ranking_evidence: ranking.ranking_evidence.clone(),
        eliminations,
        render_outputs: Vec::new(),
        summary,
        stories,
        created_at: now.clone(),
        updated_at: now,
    };
    let _ = (blocks, portfolio, blueprints.len());

    emit(Phase::Complete, "Analysis complete", 1, 1, &mut progress);
    Ok(ClippingOutcome {
        clip_set,
        ranking,
        coverage,
        blueprints,
        v101: evaluations,
    })
}

/// Attach rendered file names to the analyzed set (index-aligned).
pub fn finalize(mut outcome: ClippingOutcome, render_outputs: Vec<String>) -> Result<ClipSet> {
    if render_outputs.len() != outcome.clip_set.candidates.len() {
        return Err(ClippingError::InvalidInput(
            "render output count does not match candidate count".to_string(),
        ));
    }
    outcome.clip_set.render_outputs = render_outputs;
    outcome.clip_set.updated_at = now_rfc3339();
    Ok(outcome.clip_set)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{SegmentKind, TimedWord};

    fn input() -> PipelineInput {
        let sentences = vec![
            ("What is the secret to better focus?", 0.0, 5.0, SegmentKind::Hook),
            ("The process starts with a simple timer and a quiet room.", 6.0, 20.0, SegmentKind::Body),
            ("You can repeat the timer across a long work session.", 21.0, 35.0, SegmentKind::Body),
            ("Therefore the takeaway is that focus can be trained.", 36.0, 50.0, SegmentKind::Ending),
        ]
        .into_iter()
        .map(|(text, start, end, _kind)| TimedSentence {
            text: text.to_string(),
            start_s: start,
            end_s: end,
            words: text
                .split_whitespace()
                .enumerate()
                .map(|(i, word)| TimedWord {
                    word: word.to_string(),
                    start_s: start + i as f64 * 0.4,
                    end_s: start + i as f64 * 0.4 + 0.3,
                    score: 0.9,
                })
                .collect(),
        })
        .collect();
        PipelineInput {
            clip_id: "clip_1".to_string(),
            asset_fingerprint: "fingerprint".to_string(),
            source_name: "long_video.mp4".to_string(),
            sentences,
            audio_duration_s: 50.0,
        }
    }

    #[test]
    fn full_pipeline_produces_candidates_and_progress() {
        let mut events = Vec::new();
        let outcome = run(input(), "job_1", |e| events.push(e), &|| false).unwrap();
        assert!(!outcome.clip_set.candidates.is_empty());
        assert!(events.iter().any(|e| e.phase == Phase::Scoring));
        assert_eq!(events.last().unwrap().phase, Phase::Complete);
    }

    #[test]
    fn cancellation_is_reported() {
        let err = run(input(), "job_1", |_| {}, &|| true).unwrap_err();
        assert!(matches!(err, ClippingError::Cancelled));
    }

    #[test]
    fn empty_transcript_fails_closed() {
        let mut empty = input();
        empty.sentences.clear();
        assert!(matches!(
            run(empty, "job_1", |_| {}, &|| false),
            Err(ClippingError::InvalidInput(_))
        ));
    }

    #[test]
    fn finalize_requires_index_aligned_outputs() {
        let outcome = run(input(), "job_1", |_| {}, &|| false).unwrap();
        let count = outcome.clip_set.candidates.len();
        assert!(finalize(outcome, Vec::new()).is_err());
        let outcome = run(input(), "job_1", |_| {}, &|| false).unwrap();
        let outputs = (0..count).map(|i| format!("clip_{i:03}.mp4")).collect();
        assert!(finalize(outcome, outputs).is_ok());
    }
}
