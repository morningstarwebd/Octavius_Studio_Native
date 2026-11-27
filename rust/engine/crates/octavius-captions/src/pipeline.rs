//! In-process orchestrator. Reduced source sequence: no video extraction,
//! no renderer, no temp files, no export (D-11/D-12).

use std::path::Path;

use crate::alignment::drift::clamp_alignment_drift;
use crate::alignment::evidence::{
    align_with_evidence, dedupe_and_make_monotonic, reconstruct_words, WordEvidence,
};
use crate::alignment::validate::validate_alignment;
use crate::audio::{apply_fade, decode_wav, overlap_chunk};
use crate::config::PipelineConfig;
use crate::error::CaptionError;
use crate::inference::EngineBundle;
use crate::language::detect_language;
use crate::llm::refine::refine_transcript;
use crate::observability::{ChunkLog, PipelineLogger};
use crate::power::detect::detect_power_words;
use crate::quality_validate::{validate_chunk, QualityInput};
use crate::quality::{adaptive_thresholds, measure_audio_quality_safe};
use crate::scoring::confidence::determine_confidence_threshold;
use crate::scoring::dual::compute_dual_score;
use crate::scoring::lm_check::lightweight_lm_check;
use crate::text::filler::remove_fillers;
use crate::text::hallucination::check_hallucination;
use crate::text::merge::merge_chunks;
use crate::text::sentences::split_sentences_v2;
use crate::types::{
    CaptionOptions, Language, LlmMode, PipelineResult, ProgressEvent, ProgressPhase, TimedText,
};

fn round3(v: f64) -> f64 { (v * 1000.0).round() / 1000.0 }

/// Run the caption engine on timeline audio. The caller owns placement of
/// `result.segments` as caption layers; no other artifact is produced.
pub fn run_pipeline(
    audio_path: &Path,
    options: &CaptionOptions,
    engines: &EngineBundle,
    cfg: &PipelineConfig,
    mut progress: impl FnMut(ProgressEvent),
    cancel: impl Fn() -> bool,
) -> Result<PipelineResult, CaptionError> {
    let mut logger = PipelineLogger::new(
        audio_path.file_name().and_then(|n| n.to_str()).unwrap_or("audio")
    );
    logger.start_run();

    macro_rules! emit {
        ($phase:expr, $stage:expr, $pct:expr) => {{
            let e = ProgressEvent::new($phase, $stage, $pct);
            progress(e);
        }};
    }

    macro_rules! fail {
        ($e:expr) => {{
            let e = $e;
            emit!(ProgressPhase::Failed, "Failed", -1);
            logger.end_run(Some(e.message.clone()));
            return Err(e);
        }};
    }

    emit!(ProgressPhase::Init, "Initializing via Audio Analyzer", 5);

    let audio = match decode_wav(audio_path) {
        Ok(a) => a,
        Err(e) => fail!(e),
    };
    let audio_duration_s = audio.duration_s();

    emit!(ProgressPhase::Quality, "Estimating Audio Quality", 10);
    let metrics = measure_audio_quality_safe(&audio.samples, audio.sample_rate);
    let adaptive = adaptive_thresholds(metrics.snr_db, metrics.speech_rate, cfg);
    let is_strict = metrics.snr_db < 10.0;

    emit!(ProgressPhase::Chunking, "Chunking Audio", 15);
    let mut chunks = overlap_chunk(&audio, is_strict);
    let total = chunks.len();
    // Acoustic evidence collected per chunk, in source-media time.
    let mut word_evidence: Vec<WordEvidence> = Vec::new();
    let mut previous_final_text: Option<String> = None;

    for (i, chunk) in chunks.iter_mut().enumerate() {
        if cancel() {
            fail!(CaptionError::new(crate::error::ErrorCode::Cancelled, "chunk", "cancelled by user"));
        }
        let pct = 15 + ((i as f64 / total.max(1) as f64) * 50.0) as i32;
        emit!(ProgressPhase::Chunk, format!("Processing Chunk {}/{}", i + 1, total), pct);

        if let Err(e) = apply_fade(&mut chunk.samples, audio.sample_rate, 50) { fail!(e); }

        let timed = match engines.transcriber.transcribe_timed(&chunk.samples, chunk.start_time) {
            Ok(t) => t,
            Err(e) => fail!(e),
        };
        // Token times are already in source-media time; reconstruct BPE pieces
        // into words within this chunk's source window.
        let evidence = dedupe_and_make_monotonic(reconstruct_words(
            &timed.tokens,
            0.0,
            chunk.start_time,
            chunk.end_time,
        ));
        word_evidence.extend(evidence.iter().cloned());
        let raw_text = timed.text.trim().to_string();
        chunk.raw_text = Some(raw_text.clone());
        if raw_text.trim().is_empty() {
            // B-13: empty transcript chunks are appended but never logged.
            continue;
        }

        let mut detected = detect_language(
            &raw_text.split_whitespace().map(str::to_string).collect::<Vec<_>>(),
        );
        match options.target_lang {
            Language::Hinglish => detected = Language::Hinglish,
            Language::Hi => detected = Language::Hi,
            Language::En => detected = Language::En,
            Language::Bn => {}
        }
        chunk.language = Some(detected);

        let clean = remove_fillers(&raw_text);
        let mode = if is_strict { LlmMode::Critical } else { LlmMode::Normal };
        let mut refined = match refine_transcript(&clean, detected, mode, options.target_lang, cfg, engines.refiner.as_ref()) {
            Ok(t) => t,
            Err(e) => fail!(e),
        };

        if options.target_lang != Language::Hinglish && !check_hallucination(&clean, &refined) {
            refined = clean.clone();
        }

        // Evidence-based gate: unlike the old constant-score gate this can
        // actually reject a chunk. Missing evidence is a warning, not a pass.
        let quality = validate_chunk(&QualityInput {
            raw_text: &raw_text,
            final_text: &refined,
            evidence: &evidence,
            chunk_start: chunk.start_time,
            chunk_end: chunk.end_time,
            detected,
            target: options.target_lang,
            previous_final_text: previous_final_text.as_deref(),
        });
        let (score, final_text) = if quality.is_rejected() {
            (0.0f64, String::new())
        } else if options.target_lang == Language::Hinglish {
            (1.0f64, refined.clone())
        } else {
            let lm = lightweight_lm_check(&refined, Some(detected.detected_name()));
            let threshold = determine_confidence_threshold(&refined, &adaptive, cfg);
            let score = if lm > 0.9 {
                lm
            } else {
                compute_dual_score(&clean, &refined, cfg, options.scoring_mode)
            };
            let final_text = if score >= threshold {
                refined.clone()
            } else if score >= cfg.values.min_score_fallback {
                clean.clone()
            } else {
                String::new()
            };
            (score, final_text)
        };
        chunk.score = score;
        chunk.final_text = Some(final_text.clone());
        previous_final_text = Some(final_text.clone());

        logger.log_chunk(ChunkLog {
            index: i,
            lang: detected.detected_name().to_string(),
            raw: clean,
            refined,
            final_text,
            score,
        });
    }

    emit!(ProgressPhase::Merge, "Merging Timelines", 70);
    let merged = merge_chunks(&chunks);

    emit!(ProgressPhase::Sentences, "Splitting Sentences", 80);
    let mut timed: Vec<TimedText> = Vec::new();
    for seg in &merged.segments {
        if cancel() {
            fail!(CaptionError::new(crate::error::ErrorCode::Cancelled, "sentences", "cancelled by user"));
        }
        let sentences = split_sentences_v2(
            &seg.text, &[], is_strict,
            cfg.values.sentence_max_words, cfg.values.sentence_max_words_strict,
        );
        let n = sentences.len();
        if n == 0 { continue; }
        let step = (seg.end - seg.start) / n as f64;
        for (i, text) in sentences.into_iter().enumerate() {
            timed.push(TimedText {
                text,
                start: round3(seg.start + i as f64 * step),
                end: round3(seg.start + (i + 1) as f64 * step),
            });
        }
    }

    emit!(ProgressPhase::Align, "Word-Level Alignment", 85);
    let mut segments = if word_evidence.is_empty() {
        // No acoustic evidence: the existing aligner produces explicitly
        // interpolated words. Never label them as measured.
        match engines.aligner.align(&timed, audio_duration_s) {
            Ok(s) => s,
            Err(e) => fail!(e),
        }
    } else {
        align_with_evidence(&timed, &dedupe_and_make_monotonic(word_evidence))
    };
    for seg in segments.iter_mut() {
        seg.words = clamp_alignment_drift(&seg.words, cfg.values.drift_min_gap);
    }

    emit!(ProgressPhase::Validate, "Validating Alignments", 90);
    let _valid = validate_alignment(&segments, &adaptive, cfg); // warning only

    emit!(ProgressPhase::Power, "Analyzing Power Words", 92);
    detect_power_words(&mut segments, options.intensity, cfg);

    emit!(ProgressPhase::Complete, "Completed", 100);
    // End the run on success as well as on failure: without this the duration
    // metric is always 0 and JSONL logging never runs for a successful job.
    logger.end_run(None);
    let summary = logger.summary();
    let result = PipelineResult::success(segments, summary, audio_duration_s);
    debug_assert!(result.has_no_export_fields());
    Ok(result)
}
