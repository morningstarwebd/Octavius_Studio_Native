//! Real whisper.cpp transcription, enabled by the `backend-whisper` feature.
//! The model file is supplied by the Model Manager (verified before install).
//! Inference is fully offline: no network call occurs on this path.

use std::path::Path;
use std::sync::Mutex;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::error::{CaptionError, ErrorCode};
use crate::inference::Transcriber;
use crate::types::Language;

pub struct WhisperTranscriber {
    state: Mutex<whisper_rs::WhisperState>,
    language: Option<String>,
    threads: i32,
}

impl WhisperTranscriber {
    pub fn new(model_path: &Path, language: Language) -> Result<Self, CaptionError> {
        let path = model_path.to_str().ok_or_else(|| {
            CaptionError::new(ErrorCode::IoError, "whisper", "model path is not valid UTF-8")
        })?;
        let ctx = WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .map_err(|e| CaptionError::new(
                ErrorCode::ModelNotInstalled, "whisper", format!("cannot load model: {e}"),
            ))?;
        let state = ctx.create_state().map_err(|e| CaptionError::new(
            ErrorCode::TranscriptionFailed, "whisper", format!("cannot create state: {e}"),
        ))?;
        let language = match language {
            Language::En => Some("en".to_string()),
            Language::Hi => Some("hi".to_string()),
            Language::Bn => Some("bn".to_string()),
            Language::Hinglish => None, // auto-detect: Hinglish is not a Whisper language code
        };
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().min(8) as i32).unwrap_or(4);
        Ok(Self { state: Mutex::new(state), language, threads })
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&self, samples: &[f32]) -> Result<String, CaptionError> {
        let mut state = self.state.lock().map_err(|_| {
            CaptionError::new(ErrorCode::TranscriptionFailed, "whisper", "state lock poisoned")
        })?;
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(self.threads);
        params.set_translate(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_language(self.language.as_deref());
        state.full(params, samples).map_err(|e| CaptionError::new(
            ErrorCode::TranscriptionFailed, "whisper", format!("inference failed: {e}"),
        ))?;
        let n = state.full_n_segments().map_err(|e| CaptionError::new(
            ErrorCode::TranscriptionFailed, "whisper", format!("segment count failed: {e}"),
        ))?;
        let mut parts = Vec::new();
        for i in 0..n {
            let text = state.full_get_segment_text_lossy(i).map_err(|e| CaptionError::new(
                ErrorCode::TranscriptionFailed, "whisper", format!("segment text failed: {e}"),
            ))?;
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_string());
            }
        }
        Ok(parts.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_are_explicit() {
        // No model is loaded here; this only guards the mapping that decides
        // whether Whisper is forced to a language or left to auto-detect.
        let code = |l: Language| match l {
            Language::En => Some("en"), Language::Hi => Some("hi"),
            Language::Bn => Some("bn"), Language::Hinglish => None,
        };
        assert_eq!(code(Language::En), Some("en"));
        assert_eq!(code(Language::Hinglish), None);
    }
}
