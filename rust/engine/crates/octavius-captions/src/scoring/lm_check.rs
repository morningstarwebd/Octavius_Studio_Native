//! Lightweight text pre-check (source `lm_check.py`).
//! O-04: pyspellchecker is replaced by an embedded common-word dictionary plus
//! edit-distance-1 candidates, fully offline.

const COMMON: &[&str] = &[
    "a", "about", "after", "again", "all", "also", "am", "an", "and", "any", "are", "as",
    "at", "back", "be", "because", "been", "before", "being", "best", "better", "between",
    "big", "business", "but", "by", "can", "check", "come", "could", "day", "did", "do",
    "does", "doing", "done", "down", "each", "end", "enough", "even", "every", "few",
    "first", "for", "from", "get", "give", "go", "good", "great", "had", "has", "have",
    "he", "hello", "help", "her", "here", "hers", "him", "his", "how", "i", "if", "in",
    "into", "is", "it", "its", "just", "know", "last", "learn", "less", "let", "like",
    "line", "little", "look", "make", "many", "may", "me", "might", "more", "most", "much",
    "must", "my", "need", "new", "next", "no", "not", "now", "of", "off", "on", "once",
    "one", "only", "or", "other", "our", "out", "over", "own", "people", "perhaps", "place",
    "please", "point", "problem", "profit", "right", "said", "same", "see", "seem", "she",
    "should", "since", "so", "some", "still", "such", "take", "tell", "than", "that", "the",
    "their", "them", "then", "there", "these", "they", "thing", "think", "this", "those",
    "though", "three", "through", "time", "to", "today", "too", "two", "up", "us", "use",
    "very", "want", "was", "way", "we", "well", "were", "what", "when", "where", "which",
    "while", "who", "why", "will", "with", "word", "work", "world", "would", "you", "your",
    "zero", "loss", "empty", "revenue", "margin", "turnover", "paisa", "hack", "secret",
    "formula", "strategy", "system", "growth", "start", "stop", "watch", "click", "join",
    "download", "apply", "build", "create", "launch", "begin", "urgent", "quick", "fast",
    "limited", "final", "ending", "before", "after", "number", "numbers", "percent",
];

fn distance_one(a: &str, b: &str) -> bool {
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    if ac.len().abs_diff(bc.len()) > 1 { return false; }
    if ac == bc { return true; }
    let (mut i, mut j, mut edits) = (0usize, 0usize, 0usize);
    while i < ac.len() && j < bc.len() {
        if ac[i] == bc[j] { i += 1; j += 1; continue; }
        edits += 1;
        if edits > 1 { return false; }
        if ac.len() > bc.len() { i += 1; }
        else if ac.len() < bc.len() { j += 1; }
        else { i += 1; j += 1; }
    }
    edits + (ac.len() - i) + (bc.len() - j) <= 1
}

fn correction(word: &str) -> &str {
    let lower = word.to_lowercase();
    if COMMON.contains(&lower.as_str()) { return word; }
    if COMMON.iter().any(|c| c.len() > 2 && distance_one(&lower, c)) {
        return COMMON.iter().find(|c| distance_one(&lower, c)).copied().unwrap_or(word);
    }
    word // pyspellchecker returns the input when there are no candidates
}

pub fn lightweight_lm_check(text: &str, lang_hint: Option<&str>) -> f64 {
    if text.trim().is_empty() { return 0.0; }
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() { return 0.0; }
    if lang_hint == Some("english") {
        let correct = words.iter().filter(|w| correction(w) == **w).count();
        return correct as f64 / words.len() as f64;
    }
    if text.replace(' ', "").chars().all(|c| c.is_ascii_digit()) && !text.trim().is_empty() {
        return 0.2;
    }
    let alnum = text.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).count();
    alnum as f64 / text.chars().count() as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t053_lm_empty() { assert_eq!(lightweight_lm_check("", Some("english")), 0.0); }

    #[test]
    fn t054_lm_english_all_correct() {
        assert_eq!(lightweight_lm_check("hello world this is good", Some("english")), 1.0);
    }

    #[test]
    fn t055_lm_english_misspelled() {
        let s = lightweight_lm_check("helo world", Some("english"));
        assert!((0.0..1.0).contains(&s), "score={s}");
    }

    #[test]
    fn t056_lm_non_english_ratio() {
        assert_eq!(lightweight_lm_check("abc!!", Some("hindi")), 3.0 / 5.0);
    }

    #[test]
    fn t057_lm_pure_digits() {
        assert_eq!(lightweight_lm_check("12345", Some("hindi")), 0.2);
    }
}
