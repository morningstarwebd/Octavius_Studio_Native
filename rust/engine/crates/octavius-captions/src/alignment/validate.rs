//! Alignment quality validation (source `alignment_validator.py`).
//! Failure is a warning only — the pipeline continues.

use crate::config::PipelineConfig;
use crate::types::{AdaptiveThresholds, Segment};

pub fn validate_alignment(
    segments: &[Segment],
    thresholds: &AdaptiveThresholds,
    cfg: &PipelineConfig,
) -> bool {
    if segments.is_empty() { return false; }
    let scores: Vec<f64> = segments.iter()
        .flat_map(|s| s.words.iter().map(|w| w.score))
        .collect();
    if scores.is_empty() { return false; }
    let avg = scores.iter().sum::<f64>() / scores.len() as f64;
    let low = scores.iter().filter(|s| **s < cfg.values.align_word_threshold).count();
    let ratio = low as f64 / scores.len() as f64;
    avg >= thresholds.align_avg && ratio <= cfg.values.align_low_ratio_max
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Word;

    fn cfg() -> PipelineConfig { PipelineConfig::default() }
    fn th() -> AdaptiveThresholds { AdaptiveThresholds { dual_score: 0.8, align_avg: 0.65, confidence: 0.5 } }
    fn seg(scores: &[f64]) -> Segment {
        Segment {
            text: "x".into(), start: 0.0, end: 1.0,
            words: scores.iter().map(|s| Word::new("x", 0.0, 0.1, *s)).collect(),
        }
    }

    #[test]
    fn t048_validate_pass() {
        assert!(validate_alignment(&[seg(&[0.9, 0.8, 0.7])], &th(), &cfg()));
    }

    #[test]
    fn t049_validate_low_avg() {
        assert!(!validate_alignment(&[seg(&[0.3, 0.3])], &th(), &cfg()));
    }

    #[test]
    fn t050_validate_low_ratio() {
        assert!(!validate_alignment(&[seg(&[0.9, 0.9, 0.9, 0.9, 0.4, 0.4])], &th(), &cfg()));
    }

    #[test]
    fn t051_validate_empty() {
        assert!(!validate_alignment(&[], &th(), &cfg()));
    }

    #[test]
    fn t052_validate_no_word_scores() {
        assert!(!validate_alignment(&[seg(&[])], &th(), &cfg()));
    }
}
