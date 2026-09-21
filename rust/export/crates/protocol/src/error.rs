use thiserror::Error;

#[derive(Error, Debug)]
pub enum ProtocolError {
    #[error("Invalid protocol version: expected {expected}, got {got}")]
    VersionMismatch { expected: String, got: String },

    #[error("Unsupported schema version: {0}")]
    SchemaUnsupported(u32),

    #[error("Missing required capability: {0}")]
    MissingCapability(String),

    #[error("Job is busy: active job {0}")]
    JobBusy(String),

    #[error("Invalid message: {0}")]
    InvalidMessage(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
