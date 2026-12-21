//! One typed IPC error envelope for native commands (Volume D / Appendix A APP-01).

use octavius_app::dispatch_fenced::StoreError;
use octavius_core::temporal::TemporalError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandErrorCode {
    InvalidInput,
    StateDiverged,
    BatchInProgress,
    BatchPoisoned,
    ApprovalError,
    IdReused,
    NotFound,
    Cancelled,
    Timeout,
    Internal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandErrorEnvelope {
    pub code: CommandErrorCode,
    pub message: String,
    pub retryable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

impl CommandErrorEnvelope {
    pub fn new(code: CommandErrorCode, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code,
            message: message.into(),
            retryable,
            details: None,
        }
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }
}

impl From<StoreError> for CommandErrorEnvelope {
    fn from(err: StoreError) -> Self {
        match &err {
            StoreError::StateDiverged { expected, actual } => Self::new(
                CommandErrorCode::StateDiverged,
                err.to_string(),
                true,
            )
            .with_details(serde_json::json!({
                "expected": expected,
                "actual": actual,
            })),
            StoreError::BatchInProgress => {
                Self::new(CommandErrorCode::BatchInProgress, err.to_string(), true)
            }
            StoreError::BatchPoisoned => {
                Self::new(CommandErrorCode::BatchPoisoned, err.to_string(), false)
            }
            StoreError::ApprovalNotFound(_) | StoreError::ApprovalMismatch => {
                Self::new(CommandErrorCode::ApprovalError, err.to_string(), false)
            }
            StoreError::IdReused => Self::new(CommandErrorCode::IdReused, err.to_string(), false),
        }
    }
}

impl From<TemporalError> for CommandErrorEnvelope {
    fn from(err: TemporalError) -> Self {
        Self::new(CommandErrorCode::InvalidInput, err.to_string(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_app::dispatch_fenced::RevisionFence;
    use uuid::Uuid;

    #[test]
    fn store_error_maps_to_typed_retryable_envelope() {
        let fence = RevisionFence {
            epoch: Uuid::nil(),
            revision: 3,
        };
        let actual = RevisionFence {
            epoch: Uuid::nil(),
            revision: 4,
        };
        let env = CommandErrorEnvelope::from(StoreError::StateDiverged {
            expected: fence,
            actual,
        });
        assert_eq!(env.code, CommandErrorCode::StateDiverged);
        assert!(env.retryable);
        let json = serde_json::to_value(&env).unwrap();
        assert_eq!(json["code"], "stateDiverged");
        assert_eq!(json["details"]["actual"]["revision"], 4);
    }
}
