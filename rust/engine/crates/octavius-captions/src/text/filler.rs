//! Conversational filler removal (source `preprocessor.py`).

use regex::Regex;

const PATTERNS: [&str; 9] = [
    r"(?i)\bum\b", r"(?i)\buh\b", r"(?i)\ber\b", r"(?i)\bah\b",
    r"(?i)\bআঃ\b", r"(?i)\bউম্ম\b", r"(?i)\bমানে\b",
    r"(?i)\btum\b", r"(?i)\bha\b",
];

pub fn remove_fillers(text: &str) -> String {
    let mut result = text.to_string();
    for p in PATTERNS {
        let re = Regex::new(p).expect("static filler pattern");
        result = re.replace_all(&result, "").into_owned();
    }
    result.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t013_filler_english() {
        assert_eq!(remove_fillers("um hello uh world er"), "hello world");
        assert_eq!(remove_fillers("ah yes"), "yes");
    }

    #[test]
    fn t014_filler_bengali() {
        assert_eq!(remove_fillers("আঃ নমস্কার উম্ম"), "নমস্কার");
        assert_eq!(remove_fillers("মানে কিছু"), "কিছু");
    }

    #[test]
    fn t015_filler_hindi() {
        assert_eq!(remove_fillers("tum jao ha bhi"), "jao bhi");
    }

    #[test]
    fn t016_filler_case_insensitive() {
        assert_eq!(remove_fillers("UM hello"), "hello");
    }

    #[test]
    fn t017_filler_whitespace_collapse() {
        assert_eq!(remove_fillers("hello   world"), "hello world");
    }

    #[test]
    fn t018_filler_word_boundary() {
        assert_eq!(remove_fillers("summary"), "summary");
        assert_eq!(remove_fillers("umbrella"), "umbrella");
    }
}
