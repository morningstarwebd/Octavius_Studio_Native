//! Word lists for the deterministic hook-quality stage.
//! Extracted from `ranking.rs`/`ranking_stage.rs` to keep both within 320 lines.

pub(crate) const STOP_WORDS: &[&str] = &[
    "the", "a", "an", "is", "are", "was", "were", "in", "on", "at", "to", "for", "of", "and",
    "or", "but", "it", "that", "this", "with", "as", "by", "from", "be", "been", "being", "have",
    "has", "had", "do", "does", "did", "will", "would", "can", "could", "may", "might", "shall",
    "should", "not", "no", "nor", "so", "if", "then", "than", "too", "very", "just", "about",
    "also", "more", "some", "any", "each", "every", "all", "both", "few", "most", "other", "into",
    "over", "such", "only", "own", "same",
];

pub(crate) const PRONOUNS: &[&str] = &["he", "she", "it", "they", "him", "her", "his", "their"];
