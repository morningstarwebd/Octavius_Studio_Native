//! Domain error taxonomy. Fail closed; no partial result is ever published.

use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ErrorCode {
    #[error("MODEL_NOT_INSTALLED")]
    ModelNotInstalled,
    #[error("MODEL_CHECKSUM_MISMATCH")]
    ModelChecksumMismatch,
    #[error("INVALID_AUDIO")]
    InvalidAudio,
    #[error("TRANSCRIPTION_FAILED")]
    TranscriptionFailed,
    #[error("ALIGNMENT_FAILED")]
    AlignmentFailed,
    #[error("LLM_FAILED")]
    LlmFailed,
    #[error("CANCELLED")]
    Cancelled,
    #[error("INVALID_OPTIONS")]
    InvalidOptions,
    #[error("IO_ERROR")]
    IoError,
}

impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::ModelNotInstalled => "MODEL_NOT_INSTALLED",
            ErrorCode::ModelChecksumMismatch => "MODEL_CHECKSUM_MISMATCH",
            ErrorCode::InvalidAudio => "INVALID_AUDIO",
            ErrorCode::TranscriptionFailed => "TRANSCRIPTION_FAILED",
            ErrorCode::AlignmentFailed => "ALIGNMENT_FAILED",
            ErrorCode::LlmFailed => "LLM_FAILED",
            ErrorCode::Cancelled => "CANCELLED",
            ErrorCode::InvalidOptions => "INVALID_OPTIONS",
            ErrorCode::IoError => "IO_ERROR",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("{code}: {message} (stage: {stage})")]
pub struct CaptionError {
    pub code: ErrorCode,
    pub message: String,
    pub stage: String,
    pub cause: Option<String>,
}

impl CaptionError {
    pub fn new(code: ErrorCode, stage: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code, stage: stage.into(), message: message.into(), cause: None }
    }

    pub fn with_source(mut self, source: impl Into<String>) -> Self {
        self.cause = Some(source.into());
        self
    }

    pub fn recoverable(&self) -> bool {
        matches!(
            self.code,
            ErrorCode::LlmFailed | ErrorCode::TranscriptionFailed | ErrorCode::Cancelled
        )
    }

    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "code": self.code.as_str(),
            "message": self.message,
            "stage": self.stage,
            "recoverable": self.recoverable(),
        })
    }
}

impl From<std::io::Error> for CaptionError {
    fn from(e: std::io::Error) -> Self {
        CaptionError::new(ErrorCode::IoError, "io", e.to_string())
    }
}

impl From<serde_json::Error> for CaptionError {
    fn from(e: serde_json::Error) -> Self {
        CaptionError::new(ErrorCode::IoError, "json", e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_the_nine_contract_values() {
        let all = [
            ErrorCode::ModelNotInstalled, ErrorCode::ModelChecksumMismatch,
            ErrorCode::InvalidAudio, ErrorCode::TranscriptionFailed,
            ErrorCode::AlignmentFailed, ErrorCode::LlmFailed, ErrorCode::Cancelled,
            ErrorCode::InvalidOptions, ErrorCode::IoError,
        ];
        assert_eq!(all.len(), 9);
        for c in all {
            assert_eq!(c.as_str().len() > 0, true);
        }
    }

    #[test]
    fn error_json_has_contract_shape() {
        let e = CaptionError::new(ErrorCode::InvalidAudio, "decode", "bad header");
        let v = e.json();
        assert_eq!(v["code"], "INVALID_AUDIO");
        assert_eq!(v["stage"], "decode");
        assert_eq!(v["recoverable"], false);
    }
}
