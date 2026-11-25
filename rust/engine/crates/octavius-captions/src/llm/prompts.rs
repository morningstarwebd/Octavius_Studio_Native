//! Byte-exact prompt constants from source `llm_judge.py`.

pub const PROMPT_NORMAL: &str = "You are a helpful AI that strictly fixes grammar, spelling, and translation errors in a raw transcription chunk. DO NOT rewrite completely. Fix broken Hinglish.";

pub const PROMPT_CRITICAL: &str = "You are an expert caption reviewer. Fix all grammar strictly without changing word count significantly.";

pub const PROMPT_CONSISTENCY: &str = "You are a text consistency checker. DO NOT rewrite or rephrase any sentence. DO NOT add or remove any words. ONLY ensure consistent spelling of proper nouns, names, and technical terms across all sentences. Return the text exactly as given, with only spelling consistency fixes applied.";

pub const HINGLISH_INSTRUCTION: &str = "
CRITICAL INSTRUCTION: The user wants \"Hinglish\" output. This means:
- The LANGUAGE is Hindi/Hinglish (spoken Hindi)  
- But it must be written in ROMAN/ENGLISH SCRIPT (Latin alphabet), NOT Devanagari
- Convert ALL Hindi/Devanagari text to Romanized Hindi
- Example: \"मैं आज क्या कर रहा हूं\" → \"main aaj kya kar raha hoon\"
- Example: \"यह बहुत अच्छा है\" → \"yeh bahut accha hai\"
- Keep English words as-is, only transliterate Hindi words to Roman script
- Use common Hinglish spelling conventions (e.g. \"kya\", \"hai\", \"nahi\", \"accha\")
- DO NOT use Devanagari script at all in your output
";

pub const GENERATION_TEMPERATURE: f64 = 0.1;

/// Source quirk: `PROMPTS.get(LLM_MODE if mode != "consistency" else mode, ...)`
/// means a 'critical' call still selects the configured normal mode.
pub fn base_prompt(mode: crate::types::LlmMode, configured_mode: crate::types::LlmMode) -> &'static str {
    match mode {
        crate::types::LlmMode::Consistency => PROMPT_CONSISTENCY,
        _ => match configured_mode {
            crate::types::LlmMode::Critical => PROMPT_CRITICAL,
            _ => PROMPT_NORMAL,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::LlmMode;

    #[test]
    fn t118_prompt_normal_exact() {
        assert_eq!(PROMPT_NORMAL, "You are a helpful AI that strictly fixes grammar, spelling, and translation errors in a raw transcription chunk. DO NOT rewrite completely. Fix broken Hinglish.");
    }

    #[test]
    fn t119_prompt_critical_exact() {
        assert_eq!(PROMPT_CRITICAL, "You are an expert caption reviewer. Fix all grammar strictly without changing word count significantly.");
    }

    #[test]
    fn t120_prompt_consistency_exact() {
        assert!(PROMPT_CONSISTENCY.starts_with("You are a text consistency checker."));
        assert!(PROMPT_CONSISTENCY.ends_with("with only spelling consistency fixes applied."));
    }

    #[test]
    fn t121_hinglish_instruction_exact() {
        assert!(HINGLISH_INSTRUCTION.contains("CRITICAL INSTRUCTION: The user wants \"Hinglish\" output."));
        assert!(HINGLISH_INSTRUCTION.contains("→ \"main aaj kya kar raha hoon\""));
        assert!(HINGLISH_INSTRUCTION.contains("DO NOT use Devanagari script at all in your output"));
    }

    #[test]
    fn source_mode_quirk_is_preserved() {
        assert_eq!(base_prompt(LlmMode::Critical, LlmMode::Normal), PROMPT_NORMAL);
        assert_eq!(base_prompt(LlmMode::Consistency, LlmMode::Normal), PROMPT_CONSISTENCY);
    }
}
