//! Language-aware confidence threshold (source `confidence.py`).
//! B-01/B-02 are preserved by default behind `confidence_language_bug_compat`.

use crate::config::PipelineConfig;
use crate::language::detect_language;
use crate::types::{AdaptiveThresholds, Language};

pub fn determine_confidence_threshold(
    text: &str,
    thresholds: &AdaptiveThresholds,
    cfg: &PipelineConfig,
) -> f64 {
    let lang = detect_language(&text.split_whitespace().map(str::to_string).collect::<Vec<_>>());
    let v = &cfg.values;

    let base = if cfg.is_compat_confidence() {
        // Source compares 'hi'/'bn'/'en' but the detector emits long names,
        // so every language falls into the Hinglish branch (0.72).
        v.confidence_hinglish
    } else {
        match lang {
            Language::Hi | Language::Bn => v.confidence_hindi,
            Language::En => v.confidence_english,
            Language::Hinglish => v.confidence_hinglish,
        }
    };

    let delta = if cfg.is_compat_confidence() {
        0.0 // source reads a missing 'confidence_delta' key
    } else {
        thresholds.confidence - v.confidence_reprocess
    };

    (base + delta).max(0.4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::PipelineConfig as C;

    fn th() -> AdaptiveThresholds { AdaptiveThresholds { dual_score: 0.8, align_avg: 0.65, confidence: 0.5 } }

    #[test]
    fn t064_confidence_compat_all_languages_0_72() {
        for text in ["hello world", "नमस्ते दोस्त", "নমস্কার", "hello नमस्ते"] {
            assert!((determine_confidence_threshold(text, &th(), &C::default()) - 0.72).abs() < 1e-9);
        }
    }

    #[test]
    fn t065_confidence_fixed_english_0_78() {
        let mut c = C::default();
        c.fix_confidence_language_bug = true;
        assert!((determine_confidence_threshold("hello world", &th(), &c) - 0.78).abs() < 1e-9);
    }

    #[test]
    fn t066_confidence_fixed_hindi_0_70() {
        let mut c = C::default();
        c.fix_confidence_language_bug = true;
        assert!((determine_confidence_threshold("नमस्ते दोस्त", &th(), &c) - 0.70).abs() < 1e-9);
        assert!((determine_confidence_threshold("নমস্কার", &th(), &c) - 0.70).abs() < 1e-9);
    }

    #[test]
    fn t067_confidence_floor_0_4() {
        let mut c = C::default();
        c.fix_confidence_language_bug = true;
        let mut t = th();
        t.confidence = 0.0;
        assert!((determine_confidence_threshold("नमस्ते", &t, &c) - 0.4).abs() < 1e-9);
    }
}
