//! Strongly-typed error hierarchies for adapters and subsystem registry (§B).

use crate::adapter::types::SubsystemId;
use thiserror::Error;

/// Strongly-typed error variants for adapter operations (§B).
///
/// Under the VCS Production Architecture, adapter errors are never collapsed
/// into empty states or silent defaults.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum AdapterError {
    #[error("Malformed project structure in subsystem '{subsystem}': {details}")]
    MalformedProject { subsystem: String, details: String },

    #[error("Unsupported schema version {found} in subsystem '{subsystem}'; max supported is {supported}")]
    UnsupportedSchema {
        subsystem: String,
        found: u32,
        supported: u32,
    },

    #[error("Invalid reference in subsystem '{subsystem}': {details}")]
    InvalidReference { subsystem: String, details: String },

    #[error("Unknown timebase for sequence '{sequence_id}': {details}")]
    UnknownTimebase {
        sequence_id: String,
        details: String,
    },

    #[error("Temporal overflow in subsystem '{subsystem}': {details}")]
    TemporalOverflow { subsystem: String, details: String },

    #[error("Inexact conversion between time domains: {details}")]
    InexactConversion { details: String },

    #[error("Invariant violation in subsystem '{subsystem}': {details}")]
    InvariantViolation { subsystem: String, details: String },

    #[error("Unsupported capability '{capability}' for subsystem '{subsystem}'")]
    UnsupportedCapability {
        subsystem: String,
        capability: &'static str,
    },

    #[error("Semantic conflict in subsystem '{subsystem}': {details}")]
    SubsystemConflict { subsystem: String, details: String },

    #[error("Internal adapter error in subsystem '{subsystem}': {details}")]
    Internal { subsystem: String, details: String },
}

/// Errors occurring during registry lookup, validation, and capability checks.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    #[error("Duplicate adapter registration for subsystem '{0}'")]
    DuplicateAdapter(SubsystemId),

    #[error("No adapter registered for subsystem '{0}'")]
    MissingAdapter(SubsystemId),

    #[error("Schema path '{path}' already owned by subsystem '{existing_owner}', cannot be registered by '{new_owner}'")]
    DuplicateSchemaPath {
        path: String,
        existing_owner: SubsystemId,
        new_owner: SubsystemId,
    },

    #[error("Subsystem '{subsystem}' does not support required capability '{capability}'")]
    UnsupportedCapability {
        subsystem: SubsystemId,
        capability: &'static str,
    },
}
