//! Unicode-block language detection (source `lang_detector.py`).

use crate::types::Language;

pub fn is_english(token: &str) -> bool {
    token.chars().all(|c| (c as u32) < 128)
}

pub fn is_hindi(token: &str) -> bool {
    token.chars().any(|c| (0x0900..=0x097F).contains(&(c as u32)))
}

pub fn is_bengali(token: &str) -> bool {
    token.chars().any(|c| (0x0980..=0x09FF).contains(&(c as u32)))
}

pub fn detect_language(tokens: &[String]) -> Language {
    if tokens.is_empty() {
        return Language::En;
    }
    let en = tokens.iter().filter(|t| is_english(t)).count();
    let hi = tokens.iter().filter(|t| is_hindi(t)).count();
    let bn = tokens.iter().filter(|t| is_bengali(t)).count();
    let len = tokens.len();

    if en > 0 && hi > 0 && (en as f64 / len as f64) > 0.1 && (hi as f64 / len as f64) > 0.1 {
        return Language::Hinglish;
    }

    // Source tie order: english > hindi > bengali (list order of `max`).
    let counts = [
        (Language::En, en),
        (Language::Hi, hi),
        (Language::Bn, bn),
    ];
    let mut best = counts[0];
    for c in counts.iter().skip(1) {
        if c.1 > best.1 { best = *c; }
    }
    best.0
}

pub fn detect_language_majority(chunks_tokens: &[Vec<String>]) -> Language {
    if chunks_tokens.is_empty() { return Language::En; }
    let mut order: Vec<Language> = Vec::new();
    let mut counts: Vec<(Language, usize)> = Vec::new();
    for tokens in chunks_tokens.iter().filter(|t| !t.is_empty()) {
        let lang = detect_language(tokens);
        if let Some(e) = counts.iter_mut().find(|e| e.0 == lang) {
            e.1 += 1;
        } else {
            order.push(lang);
            counts.push((lang, 1));
        }
    }
    if order.is_empty() { return Language::En; }
    let mut best = (order[0], counts[0].1);
    for (lang, n) in &counts {
        if *n > best.1 { best = (*lang, *n); }
    }
    best.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

    #[test]
    fn t006_lang_ascii() {
        assert!(is_english("hello"));
        assert_eq!(detect_language(&ts(&["hello", "world"])), Language::En);
        assert!(is_english(""));
    }

    #[test]
    fn t007_lang_devanagari() {
        assert!(is_hindi("नमस्ते"));
        assert_eq!(detect_language(&ts(&["नमस्ते", "दोस्त"])), Language::Hi);
    }

    #[test]
    fn t008_lang_bengali() {
        assert!(is_bengali("নমস্কার"));
        assert_eq!(detect_language(&ts(&["নমস্কার"])), Language::Bn);
    }

    #[test]
    fn t009_lang_hinglish_ratio() {
        assert_eq!(detect_language(&ts(&["hello", "नमस्ते"])), Language::Hinglish);
    }

    #[test]
    fn t010_lang_tie_priority() {
        assert_eq!(detect_language(&ts(&["ब", "ব"])), Language::Hi);
        assert_eq!(detect_language(&ts(&["a", "ব"])), Language::En);
    }

    #[test]
    fn t011_lang_empty() {
        assert_eq!(detect_language(&[]), Language::En);
    }

    #[test]
    fn t012_lang_majority() {
        assert_eq!(detect_language_majority(&[]), Language::En);
        let data = vec![ts(&["a", "ब"]), ts(&["a", "ब"]), ts(&["নমস্কার"])];
        assert_eq!(detect_language_majority(&data), Language::Hinglish);
    }

    #[test]
    fn t153_parity_language_detection() {
        assert_eq!(detect_language(&ts(&["margin", "क्या", "hai"])), Language::Hinglish);
    }
}
