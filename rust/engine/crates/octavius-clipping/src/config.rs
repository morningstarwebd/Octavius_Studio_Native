//! Ported deterministic constants from Trimora's `config/*.py`.
//!
//! No environment variables, no YAML, no network. Every value here is a
//! compile-time constant so a clipping run is reproducible on every machine.

/// A sentence shorter than this is merged into its neighbour (`MIN_SEGMENT_SECONDS`).
pub const MIN_SEGMENT_SECONDS: f64 = 1.2;

/// Candidate score gate (`MIN_CANDIDATE_SCORE`).
pub const MIN_CANDIDATE_SCORE: f64 = 0.35;
/// Maximum number of candidates shown and rendered (`PREVIEW_TOP_K`).
pub const PREVIEW_TOP_K: usize = 20;

/// Candidate score weights (`SCORING_WEIGHTS`).
pub const SCORE_HOOK: f64 = 0.35;
pub const SCORE_BODY: f64 = 0.25;
pub const SCORE_ENDING: f64 = 0.20;
pub const SCORE_FLOW: f64 = 0.20;

/// Pruning caps (`PRUNING_MAX_HOOKS`, `_BODIES`, `_ENDINGS`, `_MIN_SEGMENT_SCORE`).
pub const MAX_HOOKS: usize = 15;
pub const MAX_BODIES: usize = 40;
pub const MAX_ENDINGS: usize = 10;
pub const MIN_PRUNE_SEGMENT_SCORE: f64 = 0.2;

/// Maximum gap between hook/body and body/ending in seconds (`MAX_GAP_SECONDS`).
pub const MAX_GAP_SECONDS: f64 = 30.0;
/// Ranking duration window (`MIN_DURATION_SECONDS`..`MAX_DURATION_SECONDS`).
pub const MIN_DURATION_SECONDS: f64 = 15.0;
pub const MAX_DURATION_SECONDS: f64 = 90.0;
pub const MIN_RAW_SCORE: f64 = 0.15;

/// Ranking stage weights (`RANKING_STAGE_WEIGHTS`).
pub const W_HOOK_QUALITY: f64 = 0.25;
pub const W_NARRATIVE: f64 = 0.20;
pub const W_CONTEXT: f64 = 0.15;
pub const W_DENSITY: f64 = 0.15;
pub const W_RETENTION: f64 = 0.15;
pub const W_NOVELTY: f64 = 0.10;

/// Penalty thresholds (`NARRATIVE_*`, `CONTEXT_*`).
pub const NARRATIVE_PENALTY_THRESHOLD: f64 = 0.3;
pub const NARRATIVE_PENALTY_FACTOR: f64 = 0.7;
pub const CONTEXT_PENALTY_THRESHOLD: f64 = 0.3;
pub const CONTEXT_PENALTY_FACTOR: f64 = 0.8;

/// Hook quality bands (`HOOK_*`).
pub const HOOK_IDEAL_MIN: f64 = 3.0;
pub const HOOK_IDEAL_MAX: f64 = 7.0;
pub const HOOK_ACCEPTABLE_MIN: f64 = 2.0;
pub const HOOK_ACCEPTABLE_MAX: f64 = 10.0;

/// Information density bands (`DENSITY_*`), words per second.
pub const DENSITY_IDEAL_MIN: f64 = 2.5;
pub const DENSITY_IDEAL_MAX: f64 = 3.5;
pub const DENSITY_ACCEPTABLE_MIN: f64 = 1.5;
pub const DENSITY_ACCEPTABLE_MAX: f64 = 4.5;

/// Retention bands (`RETENTION_*`), seconds.
pub const RETENTION_IDEAL_MIN: f64 = 30.0;
pub const RETENTION_IDEAL_MAX: f64 = 60.0;
pub const RETENTION_ACCEPTABLE_MIN: f64 = 20.0;
pub const RETENTION_ACCEPTABLE_MAX: f64 = 75.0;

/// Novelty (`SEMANTIC_SIMILARITY_THRESHOLD`, `NOVELTY_*`).
pub const SEMANTIC_SIMILARITY_THRESHOLD: f64 = 0.75;
pub const NOVELTY_HOOK_THRESHOLD: f64 = 2.0;
pub const NOVELTY_BODY_THRESHOLD: f64 = 5.0;

/// Global MMR optimization (`GLOBAL_OPTIMIZATION_*`).
pub const MMR_QUALITY: f64 = 0.7;
pub const MMR_DIVERSITY: f64 = 0.3;

/// Final rank blend (`FINAL_RANKING_*`).
pub const FINAL_STAGE_WEIGHT: f64 = 0.7;
pub const FINAL_RAW_WEIGHT: f64 = 0.3;

/// Embedding width of the offline hashed TF-IDF fallback
/// (`embedding_service.py:89-100` uses 384 dimensions).
pub const EMBEDDING_DIM: usize = 384;

/// Snippet word limit used by `transcript_snippet(..., limit=24)`.
pub const SNIPPET_WORDS: usize = 24;

// --- Deterministic story composer (`semantic_config.py:13-65`) ---

pub const STORY_QUALITY_COMPLETENESS: f64 = 0.25;
pub const STORY_QUALITY_COHERENCE: f64 = 0.25;
pub const STORY_QUALITY_HOOK: f64 = 0.15;
pub const STORY_QUALITY_ENDING: f64 = 0.15;
pub const STORY_QUALITY_CONTINUITY: f64 = 0.10;
pub const STORY_QUALITY_EMOTIONAL_ARC: f64 = 0.10;

pub const REJECT_QUALITY_TOO_LOW: f64 = 0.30;
pub const REJECT_INCOMPLETE_ARC: f64 = 0.30;
pub const REJECT_WEAK_HOOK: f64 = 0.20;
pub const REJECT_WEAK_ENDING: f64 = 0.20;

pub const MIN_STORY_SEGMENTS: usize = 3;
pub const MAX_SEGMENT_GAP: f64 = 5.0;
pub const OVERLAP_TOLERANCE: f64 = 0.5;
pub const DUPLICATE_SIMILARITY_THRESHOLD: f64 = 0.90;
pub const DUPLICATE_SEGMENT_OVERLAP: f64 = 0.95;
pub const BLUEPRINT_SHORT_MAX: f64 = 90.0;

pub const COMPOSER_BEAM_WIDTH: usize = 3;
pub const COMPOSER_MAX_SEGMENTS: usize = 8;
pub const COMPOSER_MIN_SCORE: f64 = 0.3;
pub const COMPOSER_TARGET_DURATION: f64 = 60.0;
pub const COMPOSER_MIN_DURATION: f64 = 30.0;
pub const COMPOSER_MAX_DURATION: f64 = 90.0;
pub const COMPOSER_QUALITY_THRESHOLD: f64 = -0.3;
pub const COMPOSER_MIN_IMPROVEMENT: f64 = 0.1;
pub const COMPOSER_MIN_CONFIDENCE: f64 = 0.3;
pub const COMPOSER_MIN_IMPORTANCE: f64 = 0.3;
pub const COMPOSER_MAX_REPEATED_ENTITIES: usize = 2;
pub const COMPOSER_MONOTONE_EMOTION_COUNT: usize = 3;
pub const COMPOSER_DEDUP_JACCARD: f64 = 0.40;
