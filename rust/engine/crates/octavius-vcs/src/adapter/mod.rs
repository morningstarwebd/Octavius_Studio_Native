//! SubsystemAdapter Trait & Capability Composition Architecture (§B).
//!
//! Exposes the authoritative adapter trait, capability flags, tiers,
//! registry, and typed error handling.

pub mod clip;
pub mod error;
pub mod project;
pub mod registry;
pub mod sequence;
pub mod track;
pub mod traits;
pub mod types;

pub use clip::ClipAdapter;
pub use error::{AdapterError, RegistryError};
pub use project::ProjectAdapter;
pub use registry::{
    canonical_schema_path, SubsystemCoverageEntry, SubsystemCoverageReport,
    SubsystemCoverageStatus, SubsystemRegistry,
};
pub use sequence::SequenceAdapter;
pub use track::TrackAdapter;
pub use traits::{CapabilitySet, CapabilityTier, SubsystemAdapter};
pub use types::{
    Change, ChangeKind, Dependency, DependencyKind, MergeOutcome, RestoreMutation, RestorePlan,
    SubsystemId, SubsystemState, Violation, ViolationSeverity,
};

use std::sync::Arc;

/// Creates a default `SubsystemRegistry` pre-populated with the four core slice adapters (§B):
/// `ProjectAdapter`, `SequenceAdapter`, `TrackAdapter`, and `ClipAdapter`.
pub fn create_core_subsystem_registry() -> SubsystemRegistry {
    let mut reg = SubsystemRegistry::new();
    let _ = reg.register(Arc::new(ProjectAdapter::new()));
    let _ = reg.register(Arc::new(SequenceAdapter::new()));
    let _ = reg.register(Arc::new(TrackAdapter::new()));
    let _ = reg.register(Arc::new(ClipAdapter::new()));
    reg
}
