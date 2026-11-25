//! Text normalization for scoring (source `normalizer.py`).

use regex::Regex;

const NUMERALS: [(&str, &str); 10] = [
    ("0", "zero"), ("1", "one"), ("2", "two"), ("3", "three"), ("4", "four"),
    ("5", "five"), ("6", "six"), ("7", "seven"), ("8", "eight"), ("9", "nine"),
];

pub fn normalize_numerals(text: &str) -> String {
    let re = Regex::new(r"(?u)\b(\d)\b").expect("digit pattern");
    re.replace_all(text, |caps: &regex::Captures| -> String {
        let d = caps[1].to_string();
        NUMERALS.iter().find(|(k, _)| *k == d)
            .map(|(_, v)| (*v).to_string())
            .unwrap_or(d)
    }).into_owned()
}

pub fn normalize_text(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let lower = text.to_lowercase();
    let re = Regex::new(r"[^\w\s]").expect("punctuation pattern");
    let stripped = re.replace_all(&lower, " ");
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn normalize_for_scoring(text: &str) -> String {
    normalize_text(&normalize_numerals(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t019_normalize_single_digit() {
        assert_eq!(normalize_numerals("I have 4"), "I have four");
    }

    #[test]
    fn t020_normalize_multi_digit_unchanged() {
        assert_eq!(normalize_numerals("42"), "42");
    }

    #[test]
    fn t021_normalize_punctuation() {
        assert_eq!(normalize_text("Hello, WORLD!"), "hello world");
    }

    #[test]
    fn t022_normalize_unicode_word_chars() {
        assert_eq!(normalize_text("नमस्ते दोस्त"), "नमस्ते दोस्त");
    }

    #[test]
    fn t023_normalize_empty() {
        assert_eq!(normalize_text(""), "");
    }
}
