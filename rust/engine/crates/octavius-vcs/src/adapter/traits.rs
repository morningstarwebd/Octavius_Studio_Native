//! Core SubsystemAdapter trait and Capability composition model (§B).

use crate::adapter::error::AdapterError;
use crate::adapter::types::{
    Change, Dependency, MergeOutcome, RestorePlan, SubsystemId, SubsystemState, Violation,
};
use crate::schema::property::PropertySchema;
use bitflags::bitflags;
use octavius_core::model::Project;
use serde::{Deserialize, Serialize};

bitflags! {
    /// Explicit capabilities supported by an adapter (§B).
    ///
    /// Capabilities are declared explicitly, never inferred from method bodies.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
    pub struct CapabilitySet: u32 {
        const READ         = 1 << 0;
        const DIFF         = 1 << 1;
        const MERGE        = 1 << 2;
        const RESTORE_PLAN = 1 << 3;
        const WRITE        = 1 << 4;
        const VALIDATE     = 1 << 5;
        const DEPENDENCIES = 1 << 6;
    }
}

/// Architectural tier derived as a pure function of `CapabilitySet` (§B).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CapabilityTier {
    /// All 7 capabilities: READ | DIFF | MERGE | RESTORE_PLAN | WRITE | VALIDATE | DEPENDENCIES.
    Full,
    /// Read/merge without candidate write path: READ | DIFF | MERGE | VALIDATE.
    Mergeable,
    /// Write-capable but non-mergeable: READ | DIFF | RESTORE_PLAN | WRITE | VALIDATE | DEPENDENCIES.
    RestoreOnly,
    /// Read and validate only: READ | VALIDATE.
    ReadOnly,
    /// Custom explicit composition.
    Custom,
}

impl CapabilityTier {
    /// Derives the architectural tier from an explicit `CapabilitySet`.
    pub fn from_capabilities(caps: CapabilitySet) -> Self {
        if caps == CapabilitySet::all() {
            CapabilityTier::Full
        } else if caps
            == (CapabilitySet::READ
                | CapabilitySet::DIFF
                | CapabilitySet::MERGE
                | CapabilitySet::VALIDATE)
        {
            CapabilityTier::Mergeable
        } else if caps
            == (CapabilitySet::READ
                | CapabilitySet::DIFF
                | CapabilitySet::RESTORE_PLAN
                | CapabilitySet::WRITE
                | CapabilitySet::VALIDATE
                | CapabilitySet::DEPENDENCIES)
        {
            CapabilityTier::RestoreOnly
        } else if caps == (CapabilitySet::READ | CapabilitySet::VALIDATE) {
            CapabilityTier::ReadOnly
        } else {
            CapabilityTier::Custom
        }
    }

    /// Canonical capability set for this tier.
    pub fn expected_capabilities(&self) -> CapabilitySet {
        match self {
            CapabilityTier::Full => CapabilitySet::all(),
            CapabilityTier::Mergeable => {
                CapabilitySet::READ
                    | CapabilitySet::DIFF
                    | CapabilitySet::MERGE
                    | CapabilitySet::VALIDATE
            }
            CapabilityTier::RestoreOnly => {
                CapabilitySet::READ
                    | CapabilitySet::DIFF
                    | CapabilitySet::RESTORE_PLAN
                    | CapabilitySet::WRITE
                    | CapabilitySet::VALIDATE
                    | CapabilitySet::DEPENDENCIES
            }
            CapabilityTier::ReadOnly => CapabilitySet::READ | CapabilitySet::VALIDATE,
            CapabilityTier::Custom => CapabilitySet::empty(),
        }
    }
}

/// Authoritative subsystem adapter contract conforming to Appendix B.
///
/// Adapters expose discrete subsystem state, diffing, three-way merging,
/// restore planning, candidate project materialization, validation,
/// and external dependencies.
pub trait SubsystemAdapter: Send + Sync + std::fmt::Debug {
    /// Unique identifier for this subsystem.
    fn id(&self) -> SubsystemId;

    /// Deterministic ordering key for candidate mutation writes (D-boundary contract).
    ///
    /// `SubsystemRegistry::write_candidate` applies mutations in ascending
    /// `write_order`; equal keys keep their caller order (stable sort). Adapters
    /// whose `write` requires entities materialized by another adapter MUST declare
    /// a higher order than that adapter — e.g. `ClipAdapter` (0) creates clips, so
    /// `ClipTransformAdapter` declares 10.
    ///
    /// This contract exists so a caller can supply valid mutations in any order
    /// without accidental failures; it does not relax validation. Default: 100.
    fn write_order(&self) -> u32 {
        100
    }

    /// Explicit runtime capability declaration.
    fn capabilities(&self) -> CapabilitySet;

    /// Owned property schemas registered by this adapter.
    fn schema(&self) -> &'static [PropertySchema];

    /// Extract normalized subsystem state from a project.
    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError>;

    /// Compute fine-grained semantic changes between two subsystem states.
    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let _ = (base, target);
        Err(AdapterError::UnsupportedCapability {
            subsystem: self.id().to_string(),
            capability: "diff",
        })
    }

    /// Perform a three-way semantic merge across base, ours, and theirs.
    fn merge(
        &self,
        base: &SubsystemState,
        ours: &SubsystemState,
        theirs: &SubsystemState,
    ) -> Result<MergeOutcome, AdapterError> {
        let _ = (base, ours, theirs);
        Err(AdapterError::UnsupportedCapability {
            subsystem: self.id().to_string(),
            capability: "merge",
        })
    }

    /// Computes intended mutations without applying them (dry-run).
    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let _ = (p, s);
        Err(AdapterError::UnsupportedCapability {
            subsystem: self.id().to_string(),
            capability: "restore_plan",
        })
    }

    /// Materialises normalized state into a candidate project.
    ///
    /// # Safety and Invariant Rule (§B)
    /// Never mutates the active project directly. Must only mutate `candidate`.
    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        let _ = (candidate, s);
        Err(AdapterError::UnsupportedCapability {
            subsystem: self.id().to_string(),
            capability: "write",
        })
    }

    /// Validate structural and domain invariants of the subsystem.
    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let _ = p;
        Err(AdapterError::UnsupportedCapability {
            subsystem: self.id().to_string(),
            capability: "validate",
        })
    }

    /// Surface external dependencies required by this subsystem.
    fn dependencies(&self, p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        let _ = p;
        Err(AdapterError::UnsupportedCapability {
            subsystem: self.id().to_string(),
            capability: "dependencies",
        })
    }
}
