//! Ranking stage implementations ported from `backend/ranking/*.py`.
//! Split out of `ranking.rs` to keep each module within the 320-line limit.

use crate::config::*;
use crate::embed::{cosine, embed_corpus};
use crate::ranking::Ranked;
use crate::types::round4;
use crate::word_lists::{PRONOUNS, STOP_WORDS};

fn word_set(text: &str) -> std::collections::HashSet<String> {
    text.to_lowercase().split_whitespace().map(str::to_string).collect()
}

pub(crate) fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.5;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

pub(crate) fn narrative(candidates: &mut [Ranked]) {
    let hooks = embed_corpus(
        &candidates.iter().map(|c| c.clip.hook_text.clone()).collect::<Vec<_>>(),
    );
    let bodies = embed_corpus(
        &candidates.iter().map(|c| c.clip.body_text.clone()).collect::<Vec<_>>(),
    );
    let endings = embed_corpus(
        &candidates.iter().map(|c| c.clip.ending_text.clone()).collect::<Vec<_>>(),
    );

    for (i, c) in candidates.iter_mut().enumerate() {
        let mut score: f64 = 0.0;
        let mut signals = Vec::new();
        let hook_body_sim = cosine(&hooks[i], &bodies[i]);
        let body_ending_sim = cosine(&bodies[i], &endings[i]);

        let mut semantic: f64 = if hook_body_sim > 0.4 {
            0.35
        } else if hook_body_sim > 0.2 {
            0.20
        } else {
            0.05
        };
        semantic += if body_ending_sim > 0.3 {
            0.25
        } else if body_ending_sim > 0.15 {
            0.15
        } else {
            0.05
        };
        let hook_magnitude = hooks[i].iter().map(|v| v * v).sum::<f64>().sqrt();
        let body_magnitude = bodies[i].iter().map(|v| v * v).sum::<f64>().sqrt();
        semantic += if body_magnitude > hook_magnitude * 0.8 {
            0.15
        } else {
            0.05
        };
        score += semantic.min(0.6);
        signals.push(if hook_body_sim > 0.3 { 0.9 } else { 0.6 });

        let hook_words = word_set(&c.clip.hook_text);
        let body_words = word_set(&c.clip.body_text);
        let overlap = hook_words.intersection(&body_words).count();
        let body_ratio = overlap as f64 / hook_words.len().max(1) as f64;
        if body_ratio > 0.3 && hook_body_sim > 0.3 {
            score += 0.15;
        } else if body_ratio > 0.1 {
            score += 0.08;
        }
        signals.push((0.5 + body_ratio).min(0.8));

        let lower_hook = c.clip.hook_text.to_lowercase();
        let has_question = c.clip.hook_text.contains('?');
        let has_claim = ["secret", "truth", "fact", "proof", "reason", "why"]
            .iter()
            .any(|w| lower_hook.contains(w));
        if has_question || has_claim {
            score += 0.15;
            signals.push(0.85);
        } else {
            score += 0.05;
            signals.push(0.5);
        }

        let lower_ending = c.clip.ending_text.to_lowercase();
        let new_topic = ["but", "however", "also", "another", "speaking of"]
            .iter()
            .any(|w| lower_ending.starts_with(w));
        if !new_topic {
            score += 0.10;
            signals.push(0.8);
        } else {
            score += 0.02;
            signals.push(0.45);
        }

        c.narrative_score = round4(score.min(1.0));
        c.narrative_confidence = round4(mean(&signals));
    }
    for c in candidates.iter_mut() {
        if c.narrative_score < NARRATIVE_PENALTY_THRESHOLD {
            c.raw_score *= NARRATIVE_PENALTY_FACTOR;
        }
    }
}

pub(crate) fn context(candidates: &mut [Ranked]) {
    for c in candidates.iter_mut() {
        let mut score: f64 = 0.0;
        let avg_gap = ((c.clip.body_start - c.clip.hook_end) + (c.clip.ending_start - c.clip.body_end)) / 2.0;
        score += if avg_gap < 2.0 {
            0.4
        } else if avg_gap < 5.0 {
            0.3
        } else if avg_gap < 10.0 {
            0.2
        } else {
            0.1
        };
        let hook_words = word_set(&c.clip.hook_text);
        let body_words = word_set(&c.clip.body_text);
        let hook_pronouns: Vec<&String> = hook_words.iter().filter(|w| PRONOUNS.contains(&w.as_str())).collect();
        let body_pronouns: Vec<&String> = body_words.iter().filter(|w| PRONOUNS.contains(&w.as_str())).collect();
        if !hook_pronouns.is_empty()
            && !body_pronouns.is_empty()
            && !hook_pronouns.iter().any(|p| body_pronouns.contains(p))
        {
            score += 0.0;
        } else {
            score += 0.3;
        }
        let hook_nouns = hook_words.iter().filter(|w| !STOP_WORDS.contains(&w.as_str()));
        let body_nouns: std::collections::HashSet<&String> = body_words
            .iter()
            .filter(|w| !STOP_WORDS.contains(&w.as_str()))
            .collect();
        if hook_nouns.into_iter().any(|w| body_nouns.contains(w)) {
            score += 0.3;
        } else {
            score += 0.1;
        }
        c.context_score = round4(score.min(1.0));
        c.context_confidence = 0.75;
    }
    for c in candidates.iter_mut() {
        if c.context_score < CONTEXT_PENALTY_THRESHOLD {
            c.raw_score *= CONTEXT_PENALTY_FACTOR;
        }
    }
}

pub(crate) fn hook_quality(candidates: &mut [Ranked]) {
    for c in candidates.iter_mut() {
        let mut score: f64 = 0.0;
        let mut signals = Vec::new();
        let duration = c.clip.hook_end - c.clip.hook_start;
        if (HOOK_IDEAL_MIN..=HOOK_IDEAL_MAX).contains(&duration) {
            score += 0.25;
            signals.push(0.9);
        } else if (HOOK_ACCEPTABLE_MIN..=HOOK_ACCEPTABLE_MAX).contains(&duration) {
            score += 0.15;
            signals.push(0.7);
        } else {
            score += 0.05;
            signals.push(0.4);
        }
        if c.clip.hook_text.contains('?') {
            score += 0.25;
            signals.push(0.95);
        }
        let lower = c.clip.hook_text.to_lowercase();
        if word_set(&c.clip.hook_text).contains("you") {
            score += 0.15;
            signals.push(0.85);
        }
        if ["secret", "truth", "why", "how", "never", "always", "actually"]
            .iter()
            .any(|w| lower.contains(w))
        {
            score += 0.2;
            signals.push(0.8);
        }
        let word_count = c.clip.hook_text.split_whitespace().count();
        if word_count <= 10 {
            score += 0.15;
            signals.push(0.9);
        } else if word_count <= 15 {
            score += 0.1;
            signals.push(0.75);
        } else {
            score += 0.05;
            signals.push(0.5);
        }
        c.hook_quality_score = round4(score.min(1.0));
        c.hook_quality_confidence = round4(mean(&signals));
    }
}

pub(crate) fn density(candidates: &mut [Ranked]) {
    for c in candidates.iter_mut() {
        let all = format!("{} {} {}", c.clip.hook_text, c.clip.body_text, c.clip.ending_text);
        let words = all.split_whitespace().count();
        let wps = words as f64 / c.duration.max(0.1);
        let mut score: f64 = if (DENSITY_IDEAL_MIN..=DENSITY_IDEAL_MAX).contains(&wps) {
            0.9
        } else if (DENSITY_ACCEPTABLE_MIN..=DENSITY_ACCEPTABLE_MAX).contains(&wps) {
            0.7
        } else if (1.0..=5.0).contains(&wps) {
            0.5
        } else {
            0.3
        };
        if all.chars().any(|ch| ch.is_ascii_digit()) {
            score += 0.1;
        }
        if all
            .split_whitespace()
            .any(|w| w.len() > 2 && w.chars().next().is_some_and(char::is_uppercase))
        {
            score += 0.05;
        }
        c.density_score = round4(score.min(1.0));
        c.density_confidence = 0.8;
    }
}

pub(crate) fn retention(candidates: &mut [Ranked]) {
    for c in candidates.iter_mut() {
        let mut score: f64 = 0.0;
        let mut signals = Vec::new();
        if (RETENTION_IDEAL_MIN..=RETENTION_IDEAL_MAX).contains(&c.duration) {
            score += 0.3;
            signals.push(0.85);
        } else if (RETENTION_ACCEPTABLE_MIN..=RETENTION_ACCEPTABLE_MAX).contains(&c.duration) {
            score += 0.2;
            signals.push(0.7);
        } else if (15.0..=90.0).contains(&c.duration) {
            score += 0.1;
            signals.push(0.5);
        } else {
            signals.push(0.3);
        }
        let ending_lower = c.clip.ending_text.to_lowercase();
        let ending_words: Vec<&str> = ending_lower.split_whitespace().collect();
        let has_cta = ending_words
            .iter()
            .any(|w| ["subscribe", "follow", "like", "comment", "share"].contains(w));
        let has_summary = ending_words
            .iter()
            .any(|w| ["so", "therefore", "that's", "basically"].contains(w));
        if has_cta || has_summary {
            score += 0.25;
            signals.push(0.8);
        } else {
            score += 0.1;
            signals.push(0.5);
        }
        score += c.clip.flow_score * 0.25;
        signals.push(0.7);
        let gap = c.clip.body_start - c.clip.hook_end;
        if gap < 1.0 {
            score += 0.2;
            signals.push(0.9);
        } else if gap < 3.0 {
            score += 0.15;
            signals.push(0.75);
        } else {
            score += 0.05;
            signals.push(0.4);
        }
        c.retention_score = round4(score.min(1.0));
        c.retention_confidence = round4(mean(&signals));
    }
}

pub(crate) fn novelty(candidates: &mut [Ranked]) {
    if candidates.is_empty() {
        return;
    }
    candidates.sort_by(|a, b| b.raw_score.total_cmp(&a.raw_score));
    let texts: Vec<String> = candidates
        .iter()
        .map(|c| format!("{} {} {}", c.clip.hook_text, c.clip.body_text, c.clip.ending_text))
        .collect();
    let embeddings = embed_corpus(&texts);
    let mut seen: Vec<&[f64]> = Vec::new();
    for i in 0..candidates.len() {
        let emb = &embeddings[i];
        let mut max_similarity = 0.0f64;
        let mut is_semantic_dup = false;
        for previous in &seen {
            let sim = cosine(emb, previous);
            max_similarity = max_similarity.max(sim);
            if sim >= SEMANTIC_SIMILARITY_THRESHOLD {
                is_semantic_dup = true;
                break;
            }
        }
        if is_semantic_dup {
            candidates[i].novelty_score = (1.0 - max_similarity).max(0.1);
            candidates[i].novelty_confidence = 0.92;
        } else {
            let timestamp_dup = candidates[..i].iter().any(|previous| {
                (candidates[i].clip.hook_start - previous.clip.hook_start).abs() < NOVELTY_HOOK_THRESHOLD
                    && (candidates[i].clip.body_start - previous.clip.body_start).abs() < NOVELTY_BODY_THRESHOLD
            });
            if timestamp_dup {
                candidates[i].novelty_score = 0.25;
                candidates[i].novelty_confidence = 0.95;
            } else {
                candidates[i].novelty_score = 0.9;
                candidates[i].novelty_confidence = 0.88;
                seen.push(emb);
            }
        }
    }
}
