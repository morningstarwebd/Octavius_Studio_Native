//! Confidence vocabulary retained from `ranking/confidence.py`.
//!
//! Extracted from `ranking.rs` to keep that module within the project line
//! limit. No behavior change: the function is re-exported from `ranking`.

use crate::ranking_stage::mean;
use crate::types::round4;

/// `confidence.py:14-42` — kept as part of the stage vocabulary.
#[must_use]
pub fn compute_confidence(
    audio_energy_source: &str,
    non_fallback_count: u32,
    transcription_confidence: f64,
    duration_seconds: f64,
) -> f64 {
    let mut signals = vec![if audio_energy_source == "real" {
        0.95
    } else {
        0.45
    }];
    signals.push(f64::from(non_fallback_count) / 4.0);
    signals.push(transcription_confidence);
    signals.push(if (2.0..=30.0).contains(&duration_seconds) {
        0.9
    } else if (1.0..=60.0).contains(&duration_seconds) {
        0.7
    } else {
        0.4
    });
    round4(mean(&signals))
}
