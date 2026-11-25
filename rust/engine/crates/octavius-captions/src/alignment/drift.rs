//! Minimum word-gap clamp (source `drift_clamp.py`).

use crate::types::Word;

pub fn clamp_alignment_drift(words: &[Word], min_gap: f64) -> Vec<Word> {
    if words.is_empty() { return Vec::new(); }
    let mut out = vec![words[0].clone()];
    for current in words.iter().skip(1) {
        let mut w = current.clone();
        let prev_end = out[out.len() - 1].end;
        if w.start < prev_end + min_gap {
            w.start = prev_end + min_gap;
            if w.start >= w.end {
                // Source uses a literal 0.1 s extension; preserved.
                w.end = w.start + 0.1;
            }
        }
        out.push(w);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(word: &str, start: f64, end: f64) -> Word { Word::new(word, start, end, 0.9) }

    #[test]
    fn t043_drift_no_change() {
        let input = vec![w("a", 0.0, 1.0), w("b", 1.1, 2.0)];
        assert_eq!(clamp_alignment_drift(&input, 0.02), input);
    }

    #[test]
    fn t044_drift_overlap_shift() {
        let input = vec![w("a", 0.0, 1.0), w("b", 0.5, 1.5)];
        let out = clamp_alignment_drift(&input, 0.02);
        assert!((out[1].start - 1.02).abs() < 1e-9);
    }

    #[test]
    fn t045_drift_end_pushed() {
        let input = vec![w("a", 0.0, 1.0), w("b", 0.5, 1.01)];
        let out = clamp_alignment_drift(&input, 0.02);
        assert!((out[1].end - 1.12).abs() < 1e-9);
    }

    #[test]
    fn t046_drift_first_unchanged() {
        let input = vec![w("a", 0.0, 0.5), w("b", 0.51, 1.0)];
        let out = clamp_alignment_drift(&input, 0.02);
        assert_eq!(out[0], input[0]);
    }

    #[test]
    fn t047_drift_empty() {
        assert!(clamp_alignment_drift(&[], 0.02).is_empty());
    }
}
