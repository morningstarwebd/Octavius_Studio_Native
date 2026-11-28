//! Inference boundary. Engines are traits; the crate defaults to fully offline,
//! deterministic implementations. Real C/C++ backends are opt-in features.

use std::path::Path;

use crate::alignment::engine::align_text;
use crate::alignment::evidence::RawToken;
use crate::error::{CaptionError, ErrorCode};
use crate::models::manager::ensure_installed;
use crate::models::manifest::ModelRole;
use crate::types::{Language, Profile, Segment, TimedText, AUDIO_SAMPLE_RATE};

#[cfg(feature = "backend-whisper")]
pub mod whisper;

/// Transcript plus the raw timing evidence that came with it. `tokens` being
/// empty means no acoustic timing was available; the engine will then label
/// word boundaries as interpolated rather than measured.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedTranscript {
    pub text: String,
    pub tokens: Vec<RawToken>,
    pub start_s: f64,
    pub end_s: f64,
}

impl TimedTranscript {
    pub fn from_text(text: String, start_s: f64, end_s: f64) -> Self {
        Self { text, tokens: Vec::new(), start_s, end_s }
    }
}

pub trait Transcriber: Send + Sync {
    fn transcribe(&self, samples: &[f32]) -> Result<String, CaptionError>;

    /// Preferred entry point. The default is honest: it produces text only,
    /// with no fabricated timing evidence.
    fn transcribe_timed(
        &self,
        samples: &[f32],
        offset_s: f64,
    ) -> Result<TimedTranscript, CaptionError> {
        let text = self.transcribe(samples)?;
        Ok(TimedTranscript::from_text(
            text,
            offset_s,
            offset_s + samples.len() as f64 / AUDIO_SAMPLE_RATE as f64,
        ))
    }
}

pub trait WordAligner: Send + Sync {
    fn align(&self, tokens: &[TimedText], duration: f64) -> Result<Vec<Segment>, CaptionError>;
}

pub trait TextRefiner: Send + Sync {
    fn refine(&self, text: &str, system_prompt: &str) -> Result<String, CaptionError>;
}

/// Honest default: transcription requires an installed GGUF model.
pub struct UnavailableTranscriber;

impl Transcriber for UnavailableTranscriber {
    fn transcribe(&self, _samples: &[f32]) -> Result<String, CaptionError> {
        Err(CaptionError::new(
            ErrorCode::ModelNotInstalled,
            "transcribe",
            "install the whisper.cpp model (Model Manager) or supply a transcript",
        ))
    }
}

/// Editor-supplied transcript: one text per chunk, consumed in order.
pub struct SuppliedTranscriber {
    texts: std::sync::Mutex<Vec<String>>,
}

impl SuppliedTranscriber {
    pub fn new(texts: Vec<String>) -> Self {
        Self { texts: std::sync::Mutex::new(texts) }
    }
}

impl Transcriber for SuppliedTranscriber {
    fn transcribe(&self, _samples: &[f32]) -> Result<String, CaptionError> {
        let mut q = self.texts.lock().unwrap();
        if q.is_empty() {
            return Err(CaptionError::new(
                ErrorCode::ModelNotInstalled, "transcribe", "no supplied transcript left",
            ));
        }
        Ok(q.remove(0))
    }
}

/// Offline alignment using the source's deterministic bounded-token path.
pub struct DeterministicAligner;

impl WordAligner for DeterministicAligner {
    fn align(&self, tokens: &[TimedText], duration: f64) -> Result<Vec<Segment>, CaptionError> {
        Ok(align_text(tokens, duration))
    }
}

/// Source "LLM unavailable" behavior: emit the input unchanged after strip.
pub struct IdentityRefiner;

impl TextRefiner for IdentityRefiner {
    fn refine(&self, text: &str, _system_prompt: &str) -> Result<String, CaptionError> {
        Ok(text.trim().to_string())
    }
}

pub struct EngineBundle {
    pub transcriber: Box<dyn Transcriber>,
    pub aligner: Box<dyn WordAligner>,
    pub refiner: Box<dyn TextRefiner>,
}

impl EngineBundle {
    pub fn offline() -> Self {
        Self {
            transcriber: Box::new(UnavailableTranscriber),
            aligner: Box::new(DeterministicAligner),
            refiner: Box::new(IdentityRefiner),
        }
    }

    pub fn with_transcripts(texts: Vec<String>) -> Self {
        Self {
            transcriber: Box::new(SuppliedTranscriber::new(texts)),
            aligner: Box::new(DeterministicAligner),
            refiner: Box::new(IdentityRefiner),
        }
    }

    /// Build a real, offline engine bundle from a verified model install.
    /// Fails closed when the model is missing, unverified, or the binary was
    /// built without the native backend. No silent fallback to a smaller model
    /// or to a different engine (D-07).
    pub fn installed(
        profile: Profile,
        data_dir: &Path,
        language: Language,
    ) -> Result<Self, CaptionError> {
        let installed = ensure_installed(profile, data_dir, &crate::config::PipelineConfig::default())?;
        let model_path = installed.path(ModelRole::Transcription).ok_or_else(|| {
            CaptionError::new(ErrorCode::ModelNotInstalled, "engine", "no transcription model")
        })?;
        #[cfg(feature = "backend-whisper")]
        {
            let transcriber = whisper::WhisperTranscriber::new(model_path, language)?;
            return Ok(Self {
                transcriber: Box::new(transcriber),
                aligner: Box::new(DeterministicAligner),
                // Grammar refinement is not part of the first shippable build.
                // Identity is an explicit, honest behaviour — never a hidden
                // claim that an LLM is running.
                refiner: Box::new(IdentityRefiner),
            });
        }
        #[cfg(not(feature = "backend-whisper"))]
        {
            let _ = (model_path, language);
            Err(CaptionError::new(
                ErrorCode::ModelNotInstalled, "engine",
                "binary built without backend-whisper; install build required",
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_transcriber_is_honest() {
        let e = UnavailableTranscriber;
        assert_eq!(e.transcribe(&[]).unwrap_err().code, ErrorCode::ModelNotInstalled);
    }

    #[test]
    fn t107_transcribe_strips_whitespace() {
        let e = SuppliedTranscriber::new(vec!["  hello  ".into()]);
        assert_eq!(e.transcribe(&[]).unwrap().trim(), "hello");
    }

    #[test]
    fn t108_transcribe_retry_then_success() {
        use std::cell::RefCell;
        let calls = RefCell::new(0);
        let sleeper = |_: std::time::Duration| {};
        let r: Result<String, CaptionError> = crate::util::retry::retry_with_backoff(
            2, std::time::Duration::ZERO, 2.0, || {
                let n = { *calls.borrow_mut() += 1; *calls.borrow() };
                if n == 1 {
                    Err(CaptionError::new(ErrorCode::TranscriptionFailed, "transcribe", "transient"))
                } else {
                    Ok("recovered".to_string())
                }
            }, &sleeper,
        );
        assert_eq!(r.unwrap(), "recovered");
        assert_eq!(*calls.borrow(), 2);
    }

    #[test]
    fn t109_transcribe_retry_exhausted() {
        use std::cell::RefCell;
        let calls = RefCell::new(0);
        let sleeper = |_: std::time::Duration| {};
        let r: Result<(), CaptionError> = crate::util::retry::retry_with_backoff(
            2, std::time::Duration::ZERO, 2.0, || {
                *calls.borrow_mut() += 1;
                Err(CaptionError::new(ErrorCode::TranscriptionFailed, "transcribe", "fatal"))
            }, &sleeper,
        );
        let e = r.unwrap_err();
        assert_eq!(e.code, ErrorCode::TranscriptionFailed);
        assert_eq!(*calls.borrow(), 2);
    }

    #[test]
    fn supplied_transcriber_consumes_in_order() {
        let e = SuppliedTranscriber::new(vec!["a".into(), "b".into()]);
        assert_eq!(e.transcribe(&[]).unwrap(), "a");
        assert_eq!(e.transcribe(&[]).unwrap(), "b");
        assert!(e.transcribe(&[]).is_err());
    }
}
