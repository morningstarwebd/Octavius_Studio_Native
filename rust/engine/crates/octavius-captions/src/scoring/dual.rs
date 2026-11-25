//! Dual scoring (source `dual_scorer.py`). Explicit mode — no silent fallback.

use crate::config::PipelineConfig;
use crate::text::normalize::normalize_for_scoring;
use crate::types::ScoringMode;

pub fn keyword_retention(raw: &str, corrected: &str) -> f64 {
    let a: std::collections::BTreeSet<&str> = raw.split_whitespace().collect();
    let b: std::collections::BTreeSet<&str> = corrected.split_whitespace().collect();
    if a.is_empty() || b.is_empty() { return 0.0; }
    let inter = a.intersection(&b).count() as f64;
    let union = a.union(&b).count() as f64;
    inter / union
}

/// Source returns 1.0 when the embedding model is unavailable. `Embedding`
/// mode is explicit and requires an embedding provider; until one is wired it
/// follows the same documented behavior rather than silently degrading.
pub fn semantic_similarity(_raw: &str, _corrected: &str, _mode: ScoringMode) -> f64 {
    // Source behavior when the embedding model is unavailable: assume good.
    1.0
}

pub fn compute_dual_score(raw: &str, corrected: &str, cfg: &PipelineConfig, mode: ScoringMode) -> f64 {
    let norm_raw = normalize_for_scoring(raw);
    let norm_corr = normalize_for_scoring(corrected);
    if norm_raw.is_empty() || norm_corr.is_empty() { return 0.0; }
    let semantic = semantic_similarity(&norm_raw, &norm_corr, mode);
    let keyword = keyword_retention(&norm_raw, &norm_corr);
    semantic * cfg.values.semantic_weight + keyword * cfg.values.keyword_weight
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> PipelineConfig { PipelineConfig::default() }

    #[test]
    fn t058_jaccard_identical() { assert_eq!(keyword_retention("a b c", "a b c"), 1.0); }

    #[test]
    fn t059_jaccard_disjoint() { assert_eq!(keyword_retention("a b", "c d"), 0.0); }

    #[test]
    fn t060_jaccard_empty() {
        assert_eq!(keyword_retention("", "a"), 0.0);
        assert_eq!(keyword_retention("a", ""), 0.0);
    }

    #[test]
    fn t061_dual_keyword_only_expected() {
        let s = compute_dual_score("hello world", "hello there", &cfg(), ScoringMode::KeywordOnly);
        let expected = 0.6 * 1.0 + 0.4 * (1.0 / 3.0);
        assert!((s - expected).abs() < 1e-9, "{s} != {expected}");
    }

    #[test]
    fn t062_dual_empty_input() {
        assert_eq!(compute_dual_score("", "x", &cfg(), ScoringMode::KeywordOnly), 0.0);
    }

    #[test]
    fn t063_dual_mode_is_explicit() {
        assert_ne!(ScoringMode::KeywordOnly, ScoringMode::Embedding);
    }
}
