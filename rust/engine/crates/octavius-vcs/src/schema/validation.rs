//! Schema and temporal validation conforming to §5.4, §5.6, §C3, and Invariant I14.

use super::property::{PropertySchema, TemporalKind, TimeDomain};
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};
use thiserror::Error;

#[derive(Error, Debug, PartialEq, Eq)]
pub enum TemporalValidationError {
    #[error("TemporalKindMismatch: property {path} requires kind {expected:?}, but got {actual:?}")]
    KindMismatch {
        path: String,
        expected: TemporalKind,
        actual: TemporalKind,
    },
    #[error("TimeDomainMismatch: property {path} requires domain {expected:?}, but got {actual:?}")]
    DomainMismatch {
        path: String,
        expected: TimeDomain,
        actual: TimeDomain,
    },
    #[error("InvalidDuration: duration cannot be negative: {value}")]
    NegativeDuration { path: String, value: i64 },
}

pub fn validate_temporal_assignment(
    schema: &PropertySchema,
    provided_kind: TemporalKind,
    provided_domain: TimeDomain,
) -> Result<(), TemporalValidationError> {
    if let Some(ref sem) = schema.temporal {
        if sem.kind != provided_kind {
            return Err(TemporalValidationError::KindMismatch {
                path: schema.path.to_string(),
                expected: sem.kind,
                actual: provided_kind,
            });
        }
        if sem.domain != provided_domain {
            return Err(TemporalValidationError::DomainMismatch {
                path: schema.path.to_string(),
                expected: sem.domain,
                actual: provided_domain,
            });
        }
    }
    Ok(())
}

pub fn check_temporal_merge_conflict(
    schema: &PropertySchema,
    entity_type: &str,
    entity_id: &str,
    provided_kind: TemporalKind,
) -> Option<MergeConflict> {
    if let Some(ref sem) = schema.temporal {
        if sem.kind != provided_kind {
            return Some(MergeConflict::new(
                schema.path,
                entity_type,
                entity_id,
                ConflictKind::TemporalKindMismatch,
                ConflictSide::Both,
                1,
                format!(
                    "Cannot coerce {:?} to required temporal kind {:?} on property {}",
                    provided_kind, sem.kind, schema.path
                ),
            ));
        }
    }
    None
}
