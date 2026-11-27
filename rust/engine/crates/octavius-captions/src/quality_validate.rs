//! Evidence-based quality validation.
//!
//! The old gate could never reject anything: refinement was identity, the
//! semantic score was a constant 1.0, and word scores were always 1.0. This
//! validator uses independent, observable dimensions. Missing evidence earns a
//! warning — never a perfect score.

use crate::alignment::evidence::WordEvidence;
use crate::text::hallucination::{check_hallucination, repeat_ngram_check};
use crate::types::Language;

#[derive(Clone, Debug, PartialEq)]
pub enum QualityVerdict {
    Accept,
    AcceptWithWarnings(Vec<String>),
    Reject(Vec<String>),
}

impl QualityVerdict {
    #[must_use]
    pub fn is_rejected(&self) -> bool {
        matches!(self, Self::Reject(_))
    }

    #[must_use]
    pub fn warnings(&self) -> &[String] {
        match self {
            Self::Accept => &[],
            Self::AcceptWithWarnings(w) | Self::Reject(w) => w,
        }
    }
}

#[derive(Clone, Debug)]
pub struct QualityInput<'a> {
    pub raw_text: &'a str,
    pub final_text: &'a str,
    /// Word timing evidence from Whisper. Empty means no acoustic evidence.
    pub evidence: &'a [WordEvidence],
    pub chunk_start: f64,
    pub chunk_end: f64,
    pub detected: Language,
    pub target: Language,
    pub previous_final_text: Option<&'a str>,
}

fn word_count(text: &str) -> usize {
    text.split_whitespace().count()
}

fn repeated_word_ratio(text: &str) -> f64 {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return 0.0;
    }
    let mut counts = std::collections::HashMap::new();
    for word in &words {
        *counts.entry(word.to_lowercase()).or_insert(0usize) += 1;
    }
    let max = counts.values().copied().max().unwrap_or(0);
    max as f64 / words.len() as f64
}

fn evidence_confidence(evidence: &[WordEvidence]) -> Option<f32> {
    let values: Vec<f32> = evidence
        .iter()
        .filter_map(|w| w.confidence)
        .filter(|p| p.is_finite() && (0.0..=1.0).contains(p))
        .collect();
    if values.is_empty() {
        return None;
    }
    Some(values.iter().sum::<f32>() / values.len() as f32)
}

fn timing_is_invalid(input: &QualityInput<'_>) -> bool {
    input.evidence.iter().any(|w| {
        !w.start_s.is_finite()
            || !w.end_s.is_finite()
            || w.end_s <= w.start_s
            || w.start_s < input.chunk_start - 0.05
            || w.end_s > input.chunk_end + 0.05
    }) || input.evidence.windows(2).any(|pair| {
        pair[1].start_s < pair[0].end_s - 0.02
    })
}

fn chunk_duplicate(input: &QualityInput<'_>) -> bool {
    let previous = match input.previous_final_text {
        Some(text) => text.split_whitespace().collect::<Vec<_>>(),
        None => return false,
    };
    let current: Vec<&str> = input.final_text.split_whitespace().collect();
    if previous.len() < 4 || current.len() < 4 {
        return false;
    }
    let tail = &previous[previous.len().saturating_sub(6)..];
    current.starts_with(tail)
}

/// Evaluate independent dimensions and return a single typed verdict.
pub fn validate_chunk(input: &QualityInput<'_>) -> QualityVerdict {
    let mut rejects: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    // 1. Transcript integrity.
    if input.final_text.trim().is_empty() {
        rejects.push("empty_transcript".to_string());
    }
    let words = word_count(input.final_text);
    if words < 2 && !input.final_text.trim().is_empty() {
        warnings.push("single_word_transcript".to_string());
    }
    if repeated_word_ratio(input.final_text) > 0.6 && words >= 4 {
        rejects.push("repetitive_transcript".to_string());
    }

    // 2. ASR confidence — absence is not a perfect score.
    match evidence_confidence(input.evidence) {
        Some(mean) if mean < 0.40 => rejects.push(format!("low_asr_confidence:{mean:.2}")),
        Some(mean) if mean < 0.70 => warnings.push(format!("uncertain_asr_confidence:{mean:.2}")),
        Some(_) => {}
        None => warnings.push("no_asr_confidence_evidence".to_string()),
    }

    // 3. Speech coverage / timing provenance.
    if input.evidence.is_empty() {
        warnings.push("timing_is_interpolated".to_string());
    } else {
        let coverage = input.evidence.len() as f64 / words.max(1) as f64;
        if coverage < 0.5 {
            warnings.push("partial_word_timing_coverage".to_string());
        }
    }

    // 4. Timing integrity.
    if timing_is_invalid(input) {
        rejects.push("invalid_word_boundaries".to_string());
    }

    // 5. Language consistency.
    if input.detected != input.target && input.target != Language::Hinglish {
        warnings.push(format!(
            "language_mismatch:{}!={}",
            input.detected.detected_name(),
            input.target.detected_name()
        ));
    }

    // 6. Hallucination / unsupported transcription.
    if !input.raw_text.trim().is_empty() && !check_hallucination(input.raw_text, input.final_text) {
        rejects.push("hallucination_word_count".to_string());
    }
    // `repeat_ngram_check` returns true when the text PASSES the check.
    if !repeat_ngram_check(input.final_text, 3, 3) {
        warnings.push("repeated_ngram".to_string());
    }

    // 7. Chunk-boundary consistency.
    if chunk_duplicate(input) {
        warnings.push("chunk_boundary_duplicate".to_string());
    }

    if !rejects.is_empty() {
        QualityVerdict::Reject(rejects)
    } else if warnings.is_empty() {
        QualityVerdict::Accept
    } else {
        QualityVerdict::AcceptWithWarnings(warnings)
    }
}
