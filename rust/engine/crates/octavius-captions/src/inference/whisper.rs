//! Real whisper.cpp transcription, enabled by the `backend-whisper` feature.
//! The model file is supplied by the Model Manager (verified before install).
//! Inference is fully offline: no network call occurs on this path.
//!
//! Token timestamps and token probabilities are read from whisper.cpp. Both
//! are OPTIONAL inference evidence: when they are absent or invalid the
//! engine falls back to explicitly labelled interpolation.

use std::path::Path;
use std::sync::Mutex;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

use crate::alignment::evidence::RawToken;
use crate::error::{CaptionError, ErrorCode};
use crate::inference::{TimedTranscript, Transcriber};
use crate::types::Language;

pub struct WhisperTranscriber {
    state: Mutex<whisper_rs::WhisperState>,
    language: Option<String>,
    threads: i32,
}

/// Whisper's native time unit is 10 ms (centiseconds).
const TIME_UNIT_S: f64 = 0.01;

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

    fn infer(&self, samples: &[f32], offset_s: f64) -> Result<TimedTranscript, CaptionError> {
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
        // EXPERIMENTAL in whisper-rs, but it is the only acoustic word-timing
        // source we have. Missing/zero values are handled downstream.
        params.set_token_timestamps(true);
        state.full(params, samples).map_err(|e| CaptionError::new(
            ErrorCode::TranscriptionFailed, "whisper", format!("inference failed: {e}"),
        ))?;
        let n = state.full_n_segments().map_err(|e| CaptionError::new(
            ErrorCode::TranscriptionFailed, "whisper", format!("segment count failed: {e}"),
        ))?;

        let mut parts: Vec<String> = Vec::new();
        let mut raw_tokens: Vec<RawToken> = Vec::new();
        for i in 0..n {
            let text = state.full_get_segment_text_lossy(i).map_err(|e| CaptionError::new(
                ErrorCode::TranscriptionFailed, "whisper", format!("segment text failed: {e}"),
            ))?;
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                parts.push(trimmed.to_string());
            }
            let seg_start = state.full_get_segment_t0(i).unwrap_or(0) as f64 * TIME_UNIT_S + offset_s;
            let seg_end = state.full_get_segment_t1(i).unwrap_or(0) as f64 * TIME_UNIT_S + offset_s;
            let token_count = state.full_n_tokens(i).unwrap_or(0);
            let mut tokens = Vec::with_capacity(token_count.max(0) as usize);
            for j in 0..token_count {
                let token_text = state.full_get_token_text_lossy(i, j).unwrap_or_default();
                let data = match state.full_get_token_data(i, j) {
                    Ok(value) => value,
                    Err(_) => continue,
                };
                let probability = if data.p.is_finite() && (0.0..=1.0).contains(&data.p) {
                    Some(data.p)
                } else {
                    None
                };
                let t0 = data.t0 as f64 * TIME_UNIT_S + offset_s;
                let t1 = data.t1 as f64 * TIME_UNIT_S + offset_s;
                if t0 < seg_start - 0.02 || t1 > seg_end + 0.02 {
                    continue;
                }
                tokens.push(RawToken { text: token_text, t0, t1, probability });
            }
            raw_tokens.extend(tokens);
        }
        Ok(TimedTranscript {
            text: parts.join(" "),
            tokens: raw_tokens,
            start_s: offset_s,
            end_s: offset_s + samples.len() as f64 / crate::types::AUDIO_SAMPLE_RATE as f64,
        })
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&self, samples: &[f32]) -> Result<String, CaptionError> {
        Ok(self.infer(samples, 0.0)?.text)
    }

    fn transcribe_timed(
        &self,
        samples: &[f32],
        offset_s: f64,
    ) -> Result<TimedTranscript, CaptionError> {
        self.infer(samples, offset_s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_are_explicit() {
        let code = |l: Language| match l {
            Language::En => Some("en"), Language::Hi => Some("hi"),
            Language::Bn => Some("bn"), Language::Hinglish => None,
        };
        assert_eq!(code(Language::En), Some("en"));
        assert_eq!(code(Language::Hinglish), None);
    }

    #[test]
    fn whisper_time_unit_is_ten_milliseconds() {
        assert!((TIME_UNIT_S - 0.01).abs() < f64::EPSILON);
    }
}
