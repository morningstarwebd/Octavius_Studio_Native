//! Whisper token timing evidence → word-level timing.
//!
//! This module never invents acoustic timing. If a token has no usable t0/t1,
//! the resulting word is explicitly marked `Interpolated` with `None`
//! confidence. Measured and estimated boundaries are never conflated.

use crate::types::{AlignmentMethod, Segment, TimedText, Word};

/// A neutral token record. The whisper.cpp adapter converts its own token data
/// into this shape; no whisper-rs type leaks into the engine.
#[derive(Clone, Debug, PartialEq)]
pub struct RawToken {
    pub text: String,
    /// Token start in the transcriber's local timebase (seconds).
    pub t0: f64,
    /// Token end in the transcriber's local timebase (seconds).
    pub t1: f64,
    /// Per-token probability supplied by inference, if available.
    pub probability: Option<f32>,
}

/// Reconstructed word with genuine timing evidence.
#[derive(Clone, Debug, PartialEq)]
pub struct WordEvidence {
    pub text: String,
    pub start_s: f64,
    pub end_s: f64,
    pub confidence: Option<f32>,
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

pub fn normalize_word(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_special(token: &str) -> bool {
    let t = token.trim();
    (t.starts_with("<|") && t.ends_with("|>")) || t.starts_with("<|")
}

/// Reassemble BPE/subword tokens into words. A token beginning with whitespace
/// starts a new word; punctuation and continuation pieces attach to the
/// current word. Tokens without valid time boundaries are discarded — they are
/// not promoted to acoustic evidence by interpolation here.
pub fn reconstruct_words(
    tokens: &[RawToken],
    offset_s: f64,
    segment_start_s: f64,
    segment_end_s: f64,
) -> Vec<WordEvidence> {
    let mut out: Vec<WordEvidence> = Vec::new();
    let mut current: Option<WordEvidence> = None;

    let flush = |current: &mut Option<WordEvidence>, out: &mut Vec<WordEvidence>| {
        if let Some(word) = current.take() {
            if !normalize_word(&word.text).is_empty() {
                out.push(word);
            }
        }
    };

    for token in tokens {
        if is_special(&token.text) {
            continue;
        }
        if !token.t0.is_finite() || !token.t1.is_finite() || token.t1 <= token.t0 {
            continue;
        }
        let start = token.t0 + offset_s;
        let end = token.t1 + offset_s;
        // Outside the owning segment: not trustworthy evidence.
        if start < segment_start_s - 0.02 || end > segment_end_s + 0.02 {
            continue;
        }
        let starts_new = token.text.starts_with(char::is_whitespace)
            || current.is_none()
            || token.text.trim().is_empty();
        if starts_new {
            flush(&mut current, &mut out);
            current = Some(WordEvidence {
                text: token.text.trim().to_string(),
                start_s: round3(start),
                end_s: round3(end),
                confidence: token.probability.filter(|p| p.is_finite() && (0.0..=1.0).contains(p)),
            });
        } else if let Some(word) = current.as_mut() {
            word.text.push_str(token.text.trim());
            word.end_s = round3(end);
            if let (Some(existing), Some(p)) = (word.confidence.as_mut(), token.probability) {
                if p.is_finite() && (0.0..=1.0).contains(&p) {
                    *existing = (*existing + p) / 2.0;
                }
            } else if let Some(p) = token.probability {
                if p.is_finite() && (0.0..=1.0).contains(&p) {
                    word.confidence = Some(p);
                }
            }
        }
    }
    flush(&mut current, &mut out);
    out
}

/// Collapse overlap-duplicated words and enforce monotonic boundaries.
pub fn dedupe_and_make_monotonic(words: Vec<WordEvidence>) -> Vec<WordEvidence> {
    let mut sorted = words;
    sorted.sort_by(|a, b| a.start_s.total_cmp(&b.start_s).then(a.end_s.total_cmp(&b.end_s)));
    let mut out: Vec<WordEvidence> = Vec::with_capacity(sorted.len());
    for mut word in sorted {
        word.start_s = round3(word.start_s);
        word.end_s = round3(word.end_s);
        if word.end_s <= word.start_s {
            continue;
        }
        if let Some(prev) = out.last() {
            if normalize_word(&prev.text) == normalize_word(&word.text)
                && (word.start_s - prev.start_s).abs() < 0.08
            {
                continue; // duplicate from a chunk overlap
            }
            if word.start_s < prev.end_s {
                word.start_s = round3(prev.end_s);
            }
            if word.end_s <= word.start_s {
                continue;
            }
        }
        out.push(word);
    }
    out
}

/// Explicit estimated fallback. Boundaries are evenly distributed and the
/// caller must never present them as acoustic.
pub fn interpolate_words(text: &str, start: f64, end: f64) -> Vec<WordEvidence> {
    let raw: Vec<&str> = text.split_whitespace().collect();
    if raw.is_empty() || end <= start {
        return Vec::new();
    }
    let step = (end - start) / raw.len() as f64;
    raw.iter()
        .enumerate()
        .map(|(i, word)| WordEvidence {
            text: (*word).to_string(),
            start_s: round3(start + i as f64 * step),
            end_s: if i + 1 == raw.len() {
                round3(end)
            } else {
                round3(start + (i + 1) as f64 * step)
            },
            confidence: None,
        })
        .collect()
}

/// Build caption segments from timed text windows, using genuine evidence
/// where it matches and labelled interpolation everywhere else.
pub fn align_with_evidence(timed_texts: &[TimedText], evidence: &[WordEvidence]) -> Vec<Segment> {
    let mut used = vec![false; evidence.len()];
    let mut segments = Vec::with_capacity(timed_texts.len());
    for text in timed_texts {
        let expected: Vec<&str> = text.text.split_whitespace().collect();
        let mut words: Vec<Word> = Vec::with_capacity(expected.len());
        let mut prev_end = f64::NEG_INFINITY;
        for raw in expected.iter().copied() {
            let key = normalize_word(raw);
            let found = evidence.iter().enumerate().find(|(index, candidate)| {
                !used[*index]
                    && normalize_word(&candidate.text) == key
                    && candidate.start_s >= text.start - 0.02
                    && candidate.end_s <= text.end + 0.02
            });
            let (start, end, method, confidence) = match found {
                Some((index, candidate)) => {
                    used[index] = true;
                    (
                        candidate.start_s,
                        candidate.end_s,
                        AlignmentMethod::WhisperToken,
                        candidate.confidence,
                    )
                }
                None => (
                    f64::NAN,
                    f64::NAN,
                    AlignmentMethod::Interpolated,
                    None,
                ),
            };
            let (mut start, mut end) = if start.is_nan() {
                // Local interpolation for a single unmatched word inside the
                // sentence window, split by remaining word count.
                let remaining = expected.len().saturating_sub(words.len());
                let step = (text.end - text.start).max(0.0) / remaining.max(1) as f64;
                let s = round3(text.start + words.len() as f64 * step);
                (s, round3(s + step))
            } else {
                (start, end)
            };
            if start < prev_end {
                start = round3(prev_end);
            }
            if end <= start {
                end = round3(start + 0.01);
            }
            prev_end = end;
            words.push(Word {
                word: raw.to_string(),
                start: round3(start),
                end: round3(end),
                score: confidence.unwrap_or(0.0) as f64,
                is_power: false,
                alignment: method,
                timing_confidence: confidence,
            });
        }
        segments.push(Segment {
            text: text.text.clone(),
            start: round3(text.start),
            end: round3(text.end),
            words,
        });
    }
    segments
}
