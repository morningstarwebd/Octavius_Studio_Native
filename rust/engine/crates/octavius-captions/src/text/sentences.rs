//! Sentence splitting (source `sentence_splitter.py`).

use regex::Regex;

pub fn split_at_pauses(sentences: Vec<String>, _pauses: &[f64], _min_pause: f64) -> Vec<String> {
    // B-06: source stub returns input unchanged.
    sentences
}

pub fn split_sentences_v2(text: &str, pauses: &[f64], strict: bool, max_words: usize, strict_max_words: usize) -> Vec<String> {
    let limit = if strict { strict_max_words } else { max_words };
    let re = Regex::new(r"[.!?।॥]+").expect("sentence punctuation pattern");
    let raw: Vec<String> = re.split(text)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    let sentences = if pauses.is_empty() { raw } else { split_at_pauses(raw, pauses, 0.4) };

    let mut result = Vec::new();
    for s in sentences {
        let words: Vec<&str> = s.split_whitespace().collect();
        if words.len() <= limit {
            result.push(s);
        } else {
            for chunk in words.chunks(limit) {
                result.push(chunk.join(" "));
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn split(t: &str, strict: bool) -> Vec<String> { split_sentences_v2(t, &[], strict, 10, 8) }

    #[test]
    fn t031_split_punctuation() {
        assert_eq!(split("One. Two! Three?", false), vec!["One", "Two", "Three"]);
    }

    #[test]
    fn t032_split_danda() {
        assert_eq!(split("एक। दो॥ तीन", false), vec!["एक", "दो", "तीन"]);
    }

    #[test]
    fn t033_split_max_words() {
        let text = (1..=15).map(|n| n.to_string()).collect::<Vec<_>>().join(" ");
        let r = split(&text, false);
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].split_whitespace().count(), 5);
    }

    #[test]
    fn t034_split_strict_8() {
        let text = (1..=17).map(|n| n.to_string()).collect::<Vec<_>>().join(" ");
        let r = split(&text, true);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].split_whitespace().count(), 8);
    }

    #[test]
    fn t035_split_empty() {
        assert!(split("", false).is_empty());
    }

    #[test]
    fn t036_split_pauses_stub_noop() {
        let pauses = vec![0.4, 0.9];
        let a = split_sentences_v2("One two.", &[], false, 10, 8);
        let b = split_sentences_v2("One two.", &pauses, false, 10, 8);
        assert_eq!(a, b);
    }
}
