//! Deterministic power-word selection (source `power_detector.py` heuristic path).
//! No LLM, no sleep, no network. `Word.is_power` is owned here exclusively.

use crate::config::{PipelineConfig, PowerWordRules};
use crate::types::{Intensity, Segment};

fn trimmed(word: &str) -> String {
    word.trim().to_lowercase()
}

fn comparable(word: &str) -> String {
    trimmed(word).trim_end_matches(|c| ",.!?;:".contains(c)).to_string()
}

/// Source `_heuristic_pick`: skip fillers, sort by comparable length desc with a
/// stable index tie-break; when all words are fillers pick the longest raw word.
pub fn heuristic_pick(words: &[String], max_count: usize) -> Vec<usize> {
    let fillers = PowerWordRules::get().fillers();
    let mut candidates: Vec<(usize, usize)> = words.iter().enumerate()
        .map(|(i, w)| (i, comparable(w)))
        .filter(|(_, c)| !c.is_empty() && !fillers.contains(c.as_str()))
        .map(|(i, c)| (i, c.chars().count()))
        .collect();
    candidates.sort_by(|a, b| b.1.cmp(&a.1)); // stable: equal lengths keep index order
    if !candidates.is_empty() {
        return candidates.into_iter().take(max_count.max(1)).map(|(i, _)| i).collect();
    }
    if !words.is_empty() {
        let mut best = 0usize;
        let mut best_len = words[0].trim().chars().count();
        for (i, w) in words.iter().enumerate().skip(1) {
            let len = w.trim().chars().count();
            if len > best_len { best = i; best_len = len; }
        }
        return vec![best];
    }
    vec![0]
}

fn effective_max(word_count: usize, divisor: usize, cfg: &PipelineConfig) -> usize {
    if word_count >= cfg.values.short_segment_threshold {
        (word_count / divisor).max(1)
    } else {
        1
    }
}

/// Source `_final_guarantee`: every non-empty segment gets at least one power word.
pub fn final_guarantee(segments: &mut [Segment], intensity: Intensity, cfg: &PipelineConfig) {
    final_guarantee_divisor(segments, intensity.divisor(), cfg);
}

/// Divisor-taking variant used by the source test suite (which passed an int,
/// making `dict.get(int, 3)` fall back to 3). Kept for exact test parity.
pub fn final_guarantee_divisor(segments: &mut [Segment], divisor: usize, cfg: &PipelineConfig) {
    for seg in segments.iter_mut() {
        if seg.words.is_empty() { continue; }
        if seg.words.iter().any(|w| w.is_power) { continue; }
        let texts: Vec<String> = seg.words.iter().map(|w| w.word.trim().to_string()).collect();
        if !texts.iter().any(|t| !t.is_empty()) { continue; }
        let max = effective_max(texts.len(), divisor, cfg);
        for i in heuristic_pick(&texts, max) {
            if i < seg.words.len() { seg.words[i].is_power = true; }
        }
    }
}

/// Full deterministic detection. Replaces the source's per-segment LLM path.
pub fn detect_power_words(segments: &mut [Segment], intensity: Intensity, cfg: &PipelineConfig) {
    let intensity = if cfg.values.default_intensity.is_empty() { Intensity::Medium } else { intensity };
    let divisor = intensity.divisor();
    let fillers = PowerWordRules::get().fillers();

    for seg in segments.iter_mut() {
        for w in seg.words.iter_mut() { w.is_power = false; }
        if seg.words.is_empty() { continue; }
        let texts: Vec<String> = seg.words.iter().map(|w| w.word.trim().to_string()).collect();
        let max = effective_max(texts.len(), divisor, cfg);
        if !texts.iter().any(|t| !t.is_empty()) { continue; }

        let picks = if cfg.enable_priority_ranking {
            let rules = PowerWordRules::get();
            let mut ranked: Vec<(usize, i32, usize)> = texts.iter().enumerate()
                .filter_map(|(i, t)| {
                    let c = comparable(t);
                    if c.is_empty() || fillers.contains(c.as_str()) { return None; }
                    let weight = rules.categories.iter()
                        .find(|(_, langs)| langs.values().any(|list| list.contains(&c)))
                        .and_then(|(cat, _)| rules.priority_weights.get(cat).copied())
                        .unwrap_or_else(|| *rules.priority_weights.get("other").unwrap_or(&1));
                    Some((i, weight, c.chars().count()))
                })
                .collect();
            ranked.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
            ranked.into_iter().take(max).map(|(i, _, _)| i).collect::<Vec<_>>()
        } else {
            heuristic_pick(&texts, max)
        };

        for i in picks {
            if i < seg.words.len() { seg.words[i].is_power = true; }
        }
    }
    final_guarantee_divisor(segments, divisor, cfg);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Word;

    fn cfg() -> PipelineConfig { PipelineConfig::default() }
    fn seg(words: &[&str]) -> Segment {
        Segment {
            text: words.join(" "), start: 0.0, end: words.len() as f64 * 0.5,
            words: words.iter().enumerate()
                .map(|(i, w)| Word::new(*w, i as f64 * 0.5, (i + 1) as f64 * 0.5, 0.9))
                .collect(),
        }
    }
    fn pick(words: &[&str], max: usize) -> Vec<usize> {
        heuristic_pick(&words.iter().map(|s| s.to_string()).collect::<Vec<_>>(), max)
    }

    #[test]
    fn t078_fillers_english() {
        let f = PowerWordRules::get().fillers();
        for w in ["the", "a", "an", "is", "are", "was", "in", "on", "at"] { assert!(f.contains(w)); }
    }

    #[test]
    fn t079_fillers_hindi() {
        let f = PowerWordRules::get().fillers();
        for w in ["hai", "hain", "tha", "ka", "ki", "ke", "ko", "aur", "bhi", "main", "kya"] { assert!(f.contains(w)); }
    }

    #[test]
    fn t080_power_words_not_in_fillers() {
        let f = PowerWordRules::get().fillers();
        for w in ["margin", "revenue", "khaali", "nahi", "paisa", "karo", "dekh", "lekin", "par", "aaj", "chaar"] {
            assert!(!f.contains(w), "{w} should not be a filler");
        }
    }

    #[test]
    fn t084_heuristic_picks_non_filler() { assert_eq!(pick(&["the", "margin", "is", "good"], 1), vec![1]); }

    #[test]
    fn t085_heuristic_picks_longest() { assert_eq!(pick(&["margin", "revenue", "is"], 1), vec![1]); }

    #[test]
    fn t086_heuristic_multiple() { assert_eq!(pick(&["margin", "revenue", "profit", "is"], 2).len(), 2); }

    #[test]
    fn t087_heuristic_all_filler() { assert_eq!(pick(&["the", "a", "is", "basically"], 1), vec![3]); }

    #[test]
    fn t088_heuristic_empty() { assert_eq!(pick(&[], 1), vec![0]); }

    #[test]
    fn t089_final_guarantee_adds() {
        let mut s = vec![seg(&["hello", "world"])];
        final_guarantee_divisor(&mut s, 3, &cfg());
        assert!(s[0].words.iter().any(|w| w.is_power));
    }

    #[test]
    fn t090_final_guarantee_skips_existing() {
        let mut s = vec![seg(&["hello", "world"])];
        s[0].words[0].is_power = true;
        final_guarantee_divisor(&mut s, 3, &cfg());
        assert!(s[0].words[0].is_power);
        assert!(!s[0].words[1].is_power);
    }

    #[test]
    fn t091_final_guarantee_empty() {
        let mut s = vec![seg(&[])];
        final_guarantee_divisor(&mut s, 3, &cfg());
        assert!(s[0].words.is_empty());
    }

    #[test]
    fn t092_t151_power_golden_13_lines() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../../docs/20_SUBSYSTEM_SPECS/CAPTION_ENGINE_OFFLINE_PORT/02_DATASETS/parity-golden-fixtures.json"
        )).unwrap();
        let cases = fixture["fixtures"]["power_golden_13_lines"]["cases"].as_array().unwrap();
        for case in cases {
            let words: Vec<String> = case["words"].as_array().unwrap().iter()
                .map(|v| v.as_str().unwrap().to_string()).collect();
            let expected: Vec<usize> = case["expected_indices"].as_array().unwrap().iter()
                .map(|v| v.as_u64().unwrap() as usize).collect();
            assert_eq!(heuristic_pick(&words, 1), expected, "words={words:?}");
            let mut s = vec![Segment {
                text: words.join(" "), start: 0.0, end: 1.0,
                words: words.iter().map(|w| Word::new(w.clone(), 0.0, 0.5, 0.9)).collect(),
            }];
            detect_power_words(&mut s, Intensity::Medium, &cfg());
            assert!(s[0].words.iter().any(|w| w.is_power), "no power for {words:?}");
        }
    }

    #[test]
    fn t093_is_power_flag_present() {
        let mut s = vec![seg(&["the", "margin", "is", "good"])];
        detect_power_words(&mut s, Intensity::Medium, &cfg());
        for w in &s[0].words {
            let v = serde_json::to_value(w).unwrap();
            assert!(v.get("is_power").unwrap().as_bool().is_some());
        }
    }

    #[test]
    fn t094_detect_empty_segment() {
        let mut s = vec![seg(&[])];
        detect_power_words(&mut s, Intensity::Medium, &cfg());
        assert!(s[0].words.is_empty());
    }

    #[test]
    fn t095_detect_invalid_intensity() {
        assert_eq!(Intensity::parse_or_default("invalid"), Intensity::Medium);
        let mut s = vec![seg(&["margin", "revenue", "profit", "hai"])];
        detect_power_words(&mut s, Intensity::parse_or_default("invalid"), &cfg());
        assert!(s[0].words.iter().any(|w| w.is_power));
    }

    #[test]
    fn t096_detect_medium_max_2() {
        let mut s = vec![seg(&["margin", "revenue", "profit", "paisa"])];
        detect_power_words(&mut s, Intensity::Medium, &cfg());
        let n = s[0].words.iter().filter(|w| w.is_power).count();
        assert!((1..=2).contains(&n), "count={n}");
    }

    #[test]
    fn t097_detect_deterministic_twice() {
        let mut a = vec![seg(&["margin", "revenue", "profit", "paisa", "hai"])];
        let mut b = a.clone();
        detect_power_words(&mut a, Intensity::Medium, &cfg());
        detect_power_words(&mut b, Intensity::Medium, &cfg());
        assert_eq!(a, b);
    }
}
