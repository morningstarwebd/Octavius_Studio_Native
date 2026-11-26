//! Port of `backend/services/segmentation_service.py`,
//! `backend/utils/text_utils.py`, `backend/utils/audio_utils.py` and
//! `_merge_transcripts`/`_build_ranges` in `production_pipeline.py`.
//!
//! Sentence times are interpolated across each chunk exactly as in Trimora.
//! Word timings from the offline Whisper engine travel with the sentences for
//! caption-line construction, but they deliberately do NOT replace the cut
//! algorithm ("do not destroy any logic during conversion").

use std::collections::HashSet;

use crate::config::MIN_SEGMENT_SECONDS;
use crate::types::{round3, AtomicSegment, SegmentKind, TimedSentence};
use crate::{ClippingError, Result};

/// `ChunkPlan` from `audio_utils.py`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChunkPlan {
    pub chunk_seconds: u32,
    pub overlap_seconds: u32,
    pub worker_limit: u32,
}

/// `build_chunk_plan(duration, speech_density=0.55)` as called by
/// `production_pipeline.py:341`.
#[must_use]
pub fn build_chunk_plan(duration_seconds: f64, speech_density: f64) -> ChunkPlan {
    let duration = duration_seconds.max(1.0);
    let density_bias = 1.0 + (0.5 - speech_density) * 0.6;
    let (chunk, workers) = if duration < 600.0 {
        (30i32, 3i32)
    } else if duration < 3_600.0 {
        (45, 5)
    } else {
        (90, 5)
    };
    let biased = (chunk as f64 * density_bias).round() as i32;
    let chunk = biased.clamp(20, 120) as u32;
    let worker_limit = workers.clamp(1, 5) as u32;
    let overlap = (2.0 + (1.0 - speech_density) * 2.0).round().max(2.0) as u32;
    ChunkPlan {
        chunk_seconds: chunk,
        overlap_seconds: overlap,
        worker_limit,
    }
}

/// `_build_ranges` from `production_pipeline.py:904-916`.
#[must_use]
pub fn build_ranges(duration: f64, chunk_seconds: u32, overlap_seconds: u32) -> Vec<(usize, f64, f64)> {
    let duration = duration.max(1.0);
    let mut ranges = Vec::new();
    let mut start = 0.0f64;
    let mut idx = 0usize;
    while start < duration {
        let end = duration.min(start + f64::from(chunk_seconds));
        ranges.push((idx, round3(start), round3(end)));
        if end >= duration {
            break;
        }
        start = (end - f64::from(overlap_seconds)).max(start + 0.5);
        idx += 1;
    }
    ranges
}

/// `normalize_text` + `split_sentences` from `text_utils.py`.
#[must_use]
pub fn split_sentences(text: &str) -> Vec<String> {
    let cleaned: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return Vec::new();
    }
    let mut sentences = Vec::new();
    let mut start = 0usize;
    let bytes = cleaned.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if matches!(bytes[i], b'.' | b'!' | b'?') {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() {
                let piece = cleaned[start..i + 1].trim();
                if !piece.is_empty() {
                    sentences.push(piece.to_string());
                }
                start = j;
                i = j;
                continue;
            }
        }
        i += 1;
    }
    let tail = cleaned[start..].trim();
    if !tail.is_empty() {
        sentences.push(tail.to_string());
    }
    sentences
}

/// `_merge_transcripts` from `production_pipeline.py:893-902`.
#[must_use]
pub fn merge_transcript_text(chunks: &[TranscriptChunk]) -> String {
    let mut seen: HashSet<String> = HashSet::new();
    let mut sentences: Vec<String> = Vec::new();
    for chunk in chunks {
        for sentence in split_sentences(&chunk.text) {
            let normalized = sentence.trim().to_lowercase();
            if seen.insert(normalized) {
                sentences.push(sentence);
            }
        }
    }
    sentences.join(" ")
}

/// `TranscriptChunk` from `backend/models/transcript.py`.
#[derive(Clone, Debug, PartialEq)]
pub struct TranscriptChunk {
    pub chunk_id: String,
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub confidence: f64,
}

/// Convert a caption-engine sentence into a transcript chunk while retaining
/// its real word timings. Chunk id follows the pipeline's `chunk_000` shape.
#[must_use]
pub fn sentence_to_chunk(index: usize, sentence: &TimedSentence) -> (TranscriptChunk, Vec<crate::types::TimedWord>) {
    (
        TranscriptChunk {
            chunk_id: format!("chunk_{index:03}"),
            start: sentence.start_s,
            end: sentence.end_s,
            text: sentence.text.clone(),
            confidence: sentence.words.iter().map(|w| w.score).sum::<f64>()
                / sentence.words.len().max(1) as f64,
        },
        sentence.words.clone(),
    )
}

fn starts_with_any(lower: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| lower.starts_with(p))
}

fn contains_any(lower: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| lower.contains(p))
}

const HOOK_PREFIXES: &[&str] = &[
    "what ", "how ", "why ", "when ", "where ", "who ", "did you know", "have you ever",
    "imagine", "here's the thing", "let me tell you", "the secret is", "nobody talks about",
    "question:", "challenge:", "problem:", "you need to know", "listen to this",
];

const HOOK_WORDS: &[&str] = &["what", "how", "why", "imagine"];

const ENDING_FRAGMENTS: &[&str] = &[
    "so that's", "therefore", "in summary", "that's why", "the takeaway is", "subscribe",
    "follow", "like this", "comment below", "share this", "next time", "see you",
    "thanks for watching", "until next time",
];

const ENDING_WORDS: &[&str] = &["so", "therefore", "that is why", "in summary"];

/// `_kind_for_text` from `segmentation_service.py:119-133`.
#[must_use]
pub fn kind_for_text(text: &str, idx: usize, total: usize) -> SegmentKind {
    let lower = text.to_lowercase();
    if idx == 0 && (starts_with_any(&lower, HOOK_PREFIXES) || contains_any(&lower, HOOK_WORDS)) {
        return SegmentKind::Hook;
    }
    if idx == total.saturating_sub(1)
        && (contains_any(&lower, ENDING_FRAGMENTS) || contains_any(&lower, ENDING_WORDS))
    {
        return SegmentKind::Ending;
    }
    SegmentKind::Body
}

/// `build_atomic_segments` + `_merge_small_segments` from
/// `segmentation_service.py:60-117`.
pub fn build_atomic_segments(chunks: &[TranscriptChunk]) -> Result<Vec<AtomicSegment>> {
    if chunks.is_empty() {
        return Err(ClippingError::InvalidInput(
            "transcript contains no chunks".to_string(),
        ));
    }
    let mut segments: Vec<AtomicSegment> = Vec::new();
    let mut counter = 0usize;
    for chunk in chunks {
        let mut sentences = split_sentences(&chunk.text);
        if sentences.is_empty() {
            sentences.push(chunk.text.trim().to_string());
        }
        if sentences.iter().all(|s| s.is_empty()) {
            continue;
        }
        let span = (chunk.end - chunk.start).max(0.1);
        let step = span / sentences.len().max(1) as f64;
        for (i, sentence) in sentences.iter().enumerate() {
            let seg_start = chunk.start + i as f64 * step;
            let seg_end = chunk.end.min(seg_start + step);
            segments.push(AtomicSegment {
                id: format!("seg_{}_{}", chunk.chunk_id, i),
                start_s: round3(seg_start),
                end_s: round3(seg_end),
                text: sentence.clone(),
                kind: kind_for_text(sentence, i, sentences.len()),
                order: counter,
            });
            counter += 1;
        }
    }
    Ok(merge_small_segments(segments, MIN_SEGMENT_SECONDS))
}

/// `_merge_small_segments` — preserves the original's asymmetric merge:
/// a short first segment mutates the next one; all others merge backwards.
#[must_use]
pub fn merge_small_segments(segments: Vec<AtomicSegment>, min_duration: f64) -> Vec<AtomicSegment> {
    if segments.is_empty() {
        return segments;
    }
    let mut source = segments;
    let mut merged: Vec<AtomicSegment> = Vec::with_capacity(source.len());
    let mut i = 0usize;
    while i < source.len() {
        let seg = source[i].clone();
        let duration = seg.duration_s();
        if duration < min_duration {
            if let Some(prev) = merged.last_mut() {
                prev.end_s = seg.end_s;
                prev.text.push(' ');
                prev.text.push_str(&seg.text);
            } else if source.len() > 1 {
                // Python mutates `segments[1]` in place and drops the first.
                let next = &mut source[i + 1];
                next.start_s = seg.start_s;
                next.text = format!("{} {}", seg.text, next.text);
            } else {
                merged.push(seg);
            }
        } else {
            merged.push(seg);
        }
        i += 1;
    }
    merged
}

