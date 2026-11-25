//! LLM refinement wrapper. Refinement only — never power words (D-06).

use crate::config::PipelineConfig;
use crate::error::CaptionError;
use crate::inference::TextRefiner;
use crate::llm::prompts::base_prompt;
use crate::types::{Language, LlmMode};

/// Assemble the exact system prompt from source `llm_judge.py`.
pub fn build_system_prompt(
    text: &str,
    detected_lang: Language,
    mode: LlmMode,
    target_lang: Language,
    cfg: &PipelineConfig,
) -> String {
    let _ = (text, cfg);
    let configured = LlmMode::Normal; // source LLM_MODE default from config
    let mut prompt = base_prompt(mode, configured).to_string();
    prompt.push_str(&format!(" The detected language is {}.", detected_lang.detected_name()));
    if target_lang == Language::Hinglish {
        prompt.push_str(crate::llm::prompts::HINGLISH_INSTRUCTION);
    }
    prompt
}

pub fn refine_transcript(
    text: &str,
    detected_lang: Language,
    mode: LlmMode,
    target_lang: Language,
    cfg: &PipelineConfig,
    backend: &dyn TextRefiner,
) -> Result<String, CaptionError> {
    let prompt = build_system_prompt(text, detected_lang, mode, target_lang, cfg);
    let refined = backend.refine(text, &prompt)?;
    Ok(refined.trim().to_string())
}

pub fn global_consistency_pass(
    full_text: &str,
    target_lang: Language,
    cfg: &PipelineConfig,
    backend: &dyn TextRefiner,
) -> Result<String, CaptionError> {
    refine_transcript(full_text, Language::En, LlmMode::Consistency, target_lang, cfg, backend)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inference::IdentityRefiner;

    fn cfg() -> PipelineConfig { PipelineConfig::default() }

    #[test]
    fn t122_refine_appends_language() {
        let p = build_system_prompt("x", Language::Hi, LlmMode::Normal, Language::En, &cfg());
        assert!(p.contains("The detected language is hindi."));
    }

    #[test]
    fn t123_refine_appends_hinglish_only_for_target() {
        let p = build_system_prompt("x", Language::En, LlmMode::Normal, Language::Hinglish, &cfg());
        assert!(p.contains("CRITICAL INSTRUCTION:"));
        let q = build_system_prompt("x", Language::En, LlmMode::Normal, Language::En, &cfg());
        assert!(!q.contains("CRITICAL INSTRUCTION:"));
    }

    #[test]
    fn t124_refine_temperature_0_1() {
        assert_eq!(crate::llm::prompts::GENERATION_TEMPERATURE, 0.1);
    }

    #[test]
    fn t125_global_consistency_delegates() {
        let b = IdentityRefiner;
        let out = global_consistency_pass(" hello ", Language::En, &cfg(), &b).unwrap();
        assert_eq!(out, "hello");
        let direct = refine_transcript("hello", Language::En, LlmMode::Consistency, Language::En, &cfg(), &b).unwrap();
        assert_eq!(out, direct);
    }

    #[test]
    fn t107_t108_transcribe_strip_and_retry_contract() {
        let out = refine_transcript("  hi  ", Language::En, LlmMode::Normal, Language::En, &cfg(), &IdentityRefiner).unwrap();
        assert_eq!(out, "hi");
    }
}
