//! Conflict resolution typing and validation conforming to §9.5 and §I3.

use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use super::conflict::{ConflictKind, MergeConflict};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Resolution {
    KeepOurs,
    KeepTheirs,
    TakeValue(Value),
    Order(Vec<String>),
    AcceptDeletion,
    Resurrect(Value),
}

#[derive(Error, Debug, PartialEq, Eq)]
pub enum ResolutionError {
    #[error("Conflict {0} is unresolved")]
    UnresolvedConflict(String),
    #[error("Unknown resolution provided for non-existent conflict {0}")]
    UnknownConflict(String),
    #[error("Resolution {0:?} is illegal for conflict kind {1:?}")]
    IllegalResolution(String, ConflictKind),
    #[error("No path-aware resolution arm exists for conflict {0:?} at path {1:?}; merge was NOT published")]
    UnsupportedResolutionScope(String, String),
    #[error("Order resolution for conflict {0} must permute cycle_ids and deferred_ids exactly: expected {1:?}, got {2:?}")]
    InvalidOrderPermutation(String, Vec<String>, Vec<String>),
    #[error("Duplicate resolution provided for conflict {0}")]
    DuplicateResolution(String),
}

pub fn is_legal_resolution(kind: ConflictKind, res: &Resolution) -> bool {
    match (kind, res) {
        (ConflictKind::ScalarDivergence, Resolution::KeepOurs) => true,
        (ConflictKind::ScalarDivergence, Resolution::KeepTheirs) => true,
        (ConflictKind::ScalarDivergence, Resolution::TakeValue(_)) => true,

        (ConflictKind::ModifiedDeleted, Resolution::KeepOurs) => true,
        (ConflictKind::ModifiedDeleted, Resolution::KeepTheirs) => true,
        (ConflictKind::ModifiedDeleted, Resolution::AcceptDeletion) => true,
        (ConflictKind::ModifiedDeleted, Resolution::Resurrect(_)) => true,

        (ConflictKind::OrderConflict, Resolution::Order(_)) => true,
        (ConflictKind::OrderAmbiguous, Resolution::Order(_)) => true,

        (ConflictKind::DanglingReference, Resolution::AcceptDeletion) => true,
        (ConflictKind::DanglingReference, Resolution::KeepOurs) => true,
        (ConflictKind::DanglingReference, Resolution::KeepTheirs) => true,

        (ConflictKind::UnsupportedSubsystem, Resolution::KeepOurs) => true,
        (ConflictKind::UnsupportedSubsystem, Resolution::KeepTheirs) => true,

        (ConflictKind::TemporalKindMismatch, Resolution::TakeValue(_)) => true,
        (ConflictKind::TemporalKindMismatch, Resolution::KeepOurs) => true,
        (ConflictKind::TemporalKindMismatch, Resolution::KeepTheirs) => true,

        _ => false,
    }
}

pub fn validate_resolution_completeness(
    conflicts: &[MergeConflict],
    resolutions: &HashMap<String, Resolution>,
) -> Result<(), ResolutionError> {
    let mut resolved_ids = HashSet::new();

    for conflict in conflicts {
        let res = match resolutions.get(&conflict.id) {
            Some(r) => r,
            None => return Err(ResolutionError::UnresolvedConflict(conflict.id.clone())),
        };

        if !is_legal_resolution(conflict.kind, res) {
            return Err(ResolutionError::IllegalResolution(
                conflict.id.clone(),
                conflict.kind,
            ));
        }

        if conflict.kind == ConflictKind::OrderConflict {
            if let Resolution::Order(actual) = res {
                let mut expected = conflict.cycle_ids.clone();
                expected.extend(conflict.deferred_ids.clone());
                expected.sort();

                let mut actual_sorted = actual.clone();
                actual_sorted.sort();

                if expected != actual_sorted {
                    return Err(ResolutionError::InvalidOrderPermutation(
                        conflict.id.clone(),
                        expected,
                        actual.clone(),
                    ));
                }
            }
        }

        if !resolved_ids.insert(&conflict.id) {
            return Err(ResolutionError::DuplicateResolution(conflict.id.clone()));
        }
    }

    for res_id in resolutions.keys() {
        if !conflicts.iter().any(|c| &c.id == res_id) {
            return Err(ResolutionError::UnknownConflict(res_id.clone()));
        }
    }

    Ok(())
}
