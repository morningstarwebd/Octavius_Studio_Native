//! Hallucination guards (source `hallucination_guard.py`).
//! B-03: `repeat_ngram_check` is ported but intentionally not called by
//! `check_hallucination`, matching source behavior.

pub fn word_count_diff_check(raw_text: &str, refined_text: &str) -> bool {
    let raw = raw_text.split_whitespace().count();
    let refined = refined_text.split_whitespace().count();
    if raw == 0 && refined > 0 { return false; }
    if raw == 0 { return true; }
    let diff = (raw as f64 - refined as f64).abs() / raw as f64;
    diff <= 0.40
}

pub fn repeat_ngram_check(text: &str, n: usize, max_repeats: usize) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < n * max_repeats { return true; }
    for i in 0..words.len().saturating_sub(n) {
        let ngram = words[i..i + n].join(" ");
        if text.matches(&ngram).count() > max_repeats { return false; }
    }
    true
}

pub fn check_hallucination(raw_text: &str, final_text: &str) -> bool {
    word_count_diff_check(raw_text, final_text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t024_halluc_raw_empty_refined_nonempty() {
        assert!(!word_count_diff_check("", "hello world"));
    }

    #[test]
    fn t025_halluc_both_empty() {
        assert!(word_count_diff_check("", ""));
    }

    #[test]
    fn t026_halluc_ratio_pass() {
        assert!(word_count_diff_check("a b c d e", "a b c d"));
    }

    #[test]
    fn t027_halluc_ratio_fail() {
        assert!(!word_count_diff_check("a b c", "a b c d e f"));
    }

    #[test]
    fn t028_halluc_repeat_short() {
        assert!(repeat_ngram_check("one two three", 3, 3));
    }

    #[test]
    fn t029_halluc_repeat_detected() {
        assert!(!repeat_ngram_check(
            "one two three one two three one two three one two three", 3, 3
        ));
    }

    #[test]
    fn t030_halluc_repeat_none() {
        assert!(repeat_ngram_check("alpha beta gamma delta epsilon zeta eta theta", 3, 3));
    }
}
