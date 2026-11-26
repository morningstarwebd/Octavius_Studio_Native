//! Offline replacement for the two LLM-dependent Trimora stages
//! (`TranscriptSummarizer` + `SemanticService` Pass 1).
//!
//! The data shapes and downstream gates are preserved; the `provider.complete`
//! network calls are replaced by deterministic extractive statistics computed
//! from the transcript and the ported segment features. No model download and
//! no API key is involved.

use std::collections::{HashMap, HashSet};

use crate::config::*;
use crate::embed::tokenize;
use crate::types::{round4, AtomicSegment, SemanticSummary, SegmentFeature, SegmentKind};

/// `SegmentAnnotation` (`models/semantic.py:6-30`) with all downstream fields.
#[derive(Clone, Debug, PartialEq)]
pub struct SegmentAnnotation {
    pub segment_id: String,
    pub story_role: SegmentKind,
    pub topic: String,
    pub subtopic: String,
    pub intent: String,
    pub emotion: String,
    pub emotion_intensity: f64,
    pub importance_score: f64,
    pub hook_strength: f64,
    pub ending_strength: f64,
    pub curiosity_score: f64,
    pub information_density: f64,
    pub standalone_score: f64,
    pub completeness_score: f64,
    pub context_dependency: String,
    pub previous_segment_dependency: String,
    pub next_segment_expectation: String,
    pub topic_transition: String,
    pub key_entities: Vec<String>,
    pub keywords: Vec<String>,
    pub confidence_score: f64,
}

/// `LLMStoryBoundary` (`models/semantic.py:41-51`).
#[derive(Clone, Debug, PartialEq)]
pub struct StoryBoundary {
    pub block_ids: Vec<String>,
    pub boundary_segments: Vec<String>,
    pub story_summary: String,
    pub suggested_name: String,
    pub start_confidence: f64,
    pub end_confidence: f64,
    pub boundary_confidence: f64,
    pub structural_confidence: f64,
    pub semantic_confidence: f64,
    pub ambiguous_segments: Vec<String>,
}

const STOP: &[&str] = &[
    "the", "a", "an", "is", "are", "was", "were", "in", "on", "at", "to", "for", "of", "and",
    "or", "but", "it", "that", "this", "with", "as", "by", "from", "be", "been", "being", "have",
    "has", "had", "do", "does", "did", "will", "would", "can", "could", "may", "might", "shall",
    "should", "not", "no", "nor", "so", "if", "then", "than", "too", "very", "just", "about",
    "also", "more", "some", "any", "each", "every", "all", "both", "few", "most", "other", "into",
    "over", "such", "only", "own", "same", "you", "your", "we", "our", "they", "their", "he",
    "she", "his", "her", "what", "how", "why", "when", "where", "who",
];

fn significant_terms(text: &str) -> Vec<String> {
    tokenize(text)
        .into_iter()
        .filter(|word| word.len() > 3 && !STOP.contains(&word.as_str()) && !word.chars().all(|c| c.is_ascii_digit()))
        .collect()
}

fn top_keywords(text: &str, limit: usize) -> Vec<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for term in significant_terms(text) {
        *counts.entry(term).or_insert(0) += 1;
    }
    let mut terms: Vec<(String, usize)> = counts.into_iter().collect();
    terms.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    terms.into_iter().take(limit).map(|(term, _)| term).collect()
}

/// Local equivalent of `TranscriptSummarizer.create_request` +
/// `parse_result` (`transcript_summarizer.py:58-82`).
#[must_use]
pub fn summarize(segments: &[AtomicSegment]) -> SemanticSummary {
    let full = segments
        .iter()
        .map(|s| s.text.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let major = top_keywords(&full, 5);
    let main_topic = major
        .first()
        .cloned()
        .unwrap_or_else(|| segments.first().map_or_else(String::new, |s| s.text.clone()));
    SemanticSummary {
        main_topic,
        major_topics: major.clone(),
        keywords: major,
    }
}

/// Local equivalent of `SemanticService.create_requests` + `parse_result`
/// (`semantic_service.py:74-141`). Produces one annotation per segment with
/// the same field set so every downstream stage is unchanged.
#[must_use]
pub fn annotate(
    segments: &[AtomicSegment],
    features: &[SegmentFeature],
    confidences: &[f64],
) -> Vec<SegmentAnnotation> {
    let feature_map: HashMap<&str, &SegmentFeature> = features
        .iter()
        .map(|f| (f.segment_id.as_str(), f))
        .collect();
    let summary = summarize(segments);
    let mut annotations = Vec::with_capacity(segments.len());

    for (i, segment) in segments.iter().enumerate() {
        let text = &segment.text;
        let lower = text.to_lowercase();
        let keywords = top_keywords(text, 5);
        let importance = feature_map
            .get(segment.id.as_str())
            .map_or(0.5, |f| f.total_score);
        let confidence = confidences.get(i).copied().unwrap_or(0.5);
        let question = text.contains('?');
        let exclamation = text.contains('!');
        let digits = text.chars().any(|c| c.is_ascii_digit());
        let words = text.split_whitespace().count();

        let hook_strength = round4(
            match segment.kind {
                SegmentKind::Hook => 0.75,
                SegmentKind::Body => 0.35,
                SegmentKind::Ending => 0.25,
            } + if question { 0.1 } else { 0.0 }
                + if digits { 0.05 } else { 0.0 }
                + if words <= 10 { 0.05 } else { 0.0 },
        );
        let ending_strength = round4(
            match segment.kind {
                SegmentKind::Ending => 0.75,
                SegmentKind::Body => 0.35,
                SegmentKind::Hook => 0.25,
            } + if lower.contains("therefore") || lower.contains("so that's") || lower.contains("takeaway") {
                0.1
            } else {
                0.0
            } + if lower.contains("subscribe") || lower.contains("follow") || lower.contains("share") {
                0.05
            } else {
                0.0
            },
        );
        let emotion = if question {
            "curiosity"
        } else if exclamation {
            "excitement"
        } else if lower.contains("problem") || lower.contains("never") {
            "concern"
        } else {
            "neutral"
        };
        let has_pronoun = ["he", "she", "it", "they", "him", "her", "his", "their"]
            .iter()
            .any(|p| lower.split_whitespace().any(|w| w == *p));
        let topic = keywords
            .first()
            .cloned()
            .unwrap_or_else(|| summary.main_topic.clone());

        annotations.push(SegmentAnnotation {
            segment_id: segment.id.clone(),
            story_role: segment.kind,
            topic,
            subtopic: keywords.get(1).cloned().unwrap_or_default(),
            intent: match segment.kind {
                SegmentKind::Hook => "attention".to_string(),
                SegmentKind::Body => "explain".to_string(),
                SegmentKind::Ending => "conclude".to_string(),
            },
            emotion: emotion.to_string(),
            emotion_intensity: round4(if exclamation { 0.8 } else if question { 0.6 } else { 0.3 }),
            importance_score: round4(importance),
            hook_strength,
            ending_strength,
            curiosity_score: round4(if question { 0.85 } else { 0.35 }),
            information_density: round4((keywords.len() as f64 / words.max(1) as f64).min(1.0)),
            standalone_score: round4(if has_pronoun { 0.4 } else { 0.75 }),
            completeness_score: round4(if segment.duration_s() >= MIN_SEGMENT_SECONDS { 0.8 } else { 0.5 }),
            context_dependency: if has_pronoun { "medium" } else { "low" }.to_string(),
            previous_segment_dependency: if has_pronoun { "medium" } else { "low" }.to_string(),
            next_segment_expectation: "none".to_string(),
            topic_transition: if i > 0 && keywords.first() != summary.keywords.first() {
                "shift"
            } else {
                "continue"
            }
            .to_string(),
            key_entities: keywords.iter().take(3).cloned().collect(),
            keywords,
            confidence_score: round4(confidence),
        });
    }
    annotations
}

/// Build the `TopicBlock`-derived boundaries that the deterministic composer
/// consumes (`ProductionPipeline` stage 12-14, ported locally).
#[must_use]
pub fn topic_blocks(segments: &[AtomicSegment], annotations: &[SegmentAnnotation]) -> Vec<Vec<String>> {
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut current_topic = String::new();
    for (segment, annotation) in segments.iter().zip(annotations.iter()) {
        if blocks.is_empty() || annotation.topic != current_topic {
            blocks.push(Vec::new());
            current_topic = annotation.topic.clone();
        }
        if let Some(last) = blocks.last_mut() {
            last.push(segment.id.clone());
        }
    }
    blocks
}

/// Extractive synopsis (`BlockSynopsisGenerator.find_representative_excerpt`).
#[must_use]
pub fn block_synopsis(segments: &[AtomicSegment], ids: &[String]) -> String {
    let selected: Vec<&AtomicSegment> = segments
        .iter()
        .filter(|segment| ids.contains(&segment.id))
        .collect();
    let best = selected
        .iter()
        .max_by(|a, b| a.text.len().cmp(&b.text.len()))
        .map_or("", |s| s.text.as_str());
    let mut terms: HashSet<String> = significant_terms(best).into_iter().collect();
    for segment in &selected {
        for term in significant_terms(&segment.text) {
            terms.insert(term);
        }
    }
    let mut terms: Vec<String> = terms.into_iter().collect();
    terms.sort();
    terms.truncate(4);
    if terms.is_empty() {
        best.to_string()
    } else {
        format!("{}: {}", best, terms.join(", "))
    }
}
