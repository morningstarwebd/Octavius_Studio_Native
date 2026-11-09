//! Centralized SubsystemRegistry and Capability enforcement (§B).

use crate::adapter::error::{AdapterError, RegistryError};
use crate::adapter::traits::{CapabilitySet, CapabilityTier, SubsystemAdapter};
use crate::adapter::types::{
    Change, Dependency, MergeOutcome, RestorePlan, SubsystemId, SubsystemState, Violation,
    ViolationSeverity,
};
use octavius_core::model::Project;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Subsystem coverage status for runtime reporting (§B).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SubsystemCoverageStatus {
    FullySupported,
    PartiallySupported,
    RestoreOnly,
    ReadOnly,
    Unsupported,
}

/// Coverage entry for a single subsystem.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsystemCoverageEntry {
    pub subsystem_id: SubsystemId,
    pub tier: CapabilityTier,
    pub capabilities: CapabilitySet,
    pub schema_paths: Vec<String>,
    pub status: SubsystemCoverageStatus,
}

/// Deterministic coverage report over registered adapters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubsystemCoverageReport {
    pub total_subsystems: usize,
    pub fully_supported: usize,
    pub partially_supported: usize,
    pub restore_only: usize,
    pub read_only: usize,
    pub entries: Vec<SubsystemCoverageEntry>,
}

/// Canonicalizes a property schema path for strict single-ownership validation.
pub fn canonical_schema_path(path: &str) -> String {
    path.trim().trim_end_matches('.').to_string()
}

/// Authoritative subsystem registry with duplicate prevention and capability checking (§B).
#[derive(Default)]
pub struct SubsystemRegistry {
    adapters: BTreeMap<SubsystemId, Arc<dyn SubsystemAdapter>>,
    schema_path_owners: HashMap<String, SubsystemId>,
}

impl SubsystemRegistry {
    pub fn new() -> Self {
        Self {
            adapters: BTreeMap::new(),
            schema_path_owners: HashMap::new(),
        }
    }

    /// Registers a subsystem adapter statically.
    ///
    /// Fails closed if:
    /// - An adapter with the same subsystem ID is already registered.
    /// - Any schema path declared by this adapter is already owned by another adapter.
    ///
    /// Guarantees atomic registration: if any validation fails, no paths or
    /// partial adapter state are recorded.
    pub fn register(&mut self, adapter: Arc<dyn SubsystemAdapter>) -> Result<(), RegistryError> {
        let id = adapter.id();
        if self.adapters.contains_key(&id) {
            return Err(RegistryError::DuplicateAdapter(id));
        }

        // Schema path ownership uniqueness validation (§B) - pre-validate all paths atomically
        for schema in adapter.schema() {
            let canon_path = canonical_schema_path(schema.path);
            if let Some(existing_owner) = self.schema_path_owners.get(&canon_path) {
                return Err(RegistryError::DuplicateSchemaPath {
                    path: canon_path,
                    existing_owner: existing_owner.clone(),
                    new_owner: id,
                });
            }
        }

        // Commit all schema paths and adapter atomically
        for schema in adapter.schema() {
            let canon_path = canonical_schema_path(schema.path);
            self.schema_path_owners.insert(canon_path, id.clone());
        }

        self.adapters.insert(id, adapter);
        Ok(())
    }

    pub fn get(&self, id: &SubsystemId) -> Result<Arc<dyn SubsystemAdapter>, RegistryError> {
        self.adapters
            .get(id)
            .cloned()
            .ok_or_else(|| RegistryError::MissingAdapter(id.clone()))
    }

    pub fn contains(&self, id: &SubsystemId) -> bool {
        self.adapters.contains_key(id)
    }

    pub fn registered_ids(&self) -> Vec<SubsystemId> {
        self.adapters.keys().cloned().collect()
    }

    pub fn adapters(&self) -> &BTreeMap<SubsystemId, Arc<dyn SubsystemAdapter>> {
        &self.adapters
    }

    fn check_capability(
        &self,
        adapter: &Arc<dyn SubsystemAdapter>,
        flag: CapabilitySet,
        cap_name: &'static str,
    ) -> Result<(), AdapterError> {
        if !adapter.capabilities().contains(flag) {
            return Err(AdapterError::UnsupportedCapability {
                subsystem: adapter.id().to_string(),
                capability: cap_name,
            });
        }
        Ok(())
    }

    /// Read normalized subsystem state with capability check.
    pub fn read(&self, id: &SubsystemId, project: &Project) -> Result<SubsystemState, AdapterError> {
        let adapter = self.get_checked(id)?;
        self.check_capability(&adapter, CapabilitySet::READ, "read")?;
        adapter.read(project)
    }

    /// Diff two subsystem states with capability check.
    pub fn diff(
        &self,
        id: &SubsystemId,
        base: &SubsystemState,
        target: &SubsystemState,
    ) -> Result<Vec<Change>, AdapterError> {
        let adapter = self.get_checked(id)?;
        self.check_capability(&adapter, CapabilitySet::DIFF, "diff")?;
        adapter.diff(base, target)
    }

    /// Three-way semantic merge with capability check.
    pub fn merge(
        &self,
        id: &SubsystemId,
        base: &SubsystemState,
        ours: &SubsystemState,
        theirs: &SubsystemState,
    ) -> Result<MergeOutcome, AdapterError> {
        let adapter = self.get_checked(id)?;
        self.check_capability(&adapter, CapabilitySet::MERGE, "merge")?;
        adapter.merge(base, ours, theirs)
    }

    /// Plan dry-run restore with capability check.
    pub fn plan_restore(
        &self,
        id: &SubsystemId,
        project: &Project,
        state: &SubsystemState,
    ) -> Result<RestorePlan, AdapterError> {
        let adapter = self.get_checked(id)?;
        self.check_capability(&adapter, CapabilitySet::RESTORE_PLAN, "restore_plan")?;
        adapter.plan_restore(project, state)
    }

    /// Candidate project mutation with capability check.
    pub fn write(
        &self,
        id: &SubsystemId,
        candidate: &mut Project,
        state: &SubsystemState,
    ) -> Result<(), AdapterError> {
        let adapter = self.get_checked(id)?;
        self.check_capability(&adapter, CapabilitySet::WRITE, "write")?;
        adapter.write(candidate, state)
    }

    /// Subsystem validation with capability check.
    pub fn validate(&self, id: &SubsystemId, project: &Project) -> Result<Vec<Violation>, AdapterError> {
        let adapter = self.get_checked(id)?;
        self.check_capability(&adapter, CapabilitySet::VALIDATE, "validate")?;
        adapter.validate(project)
    }

    /// Subsystem dependencies with capability check.
    pub fn dependencies(
        &self,
        id: &SubsystemId,
        project: &Project,
    ) -> Result<Vec<Dependency>, AdapterError> {
        let adapter = self.get_checked(id)?;
        self.check_capability(&adapter, CapabilitySet::DEPENDENCIES, "dependencies")?;
        adapter.dependencies(project)
    }

    /// Executes the mandatory Candidate-Project Rule (§B lines 3311-3323).
    ///
    /// Never mutates the active project directly. Creates a candidate clone, applies
    /// writes for all specified subsystem states, executes post-write validation across
    /// all registered validating adapters, and returns the verified candidate.
    ///
    /// **Mutation ordering contract (D-boundary):** mutations are applied in
    /// ascending `SubsystemAdapter::write_order` (stable for equal keys), NOT in
    /// caller order, so valid candidate mutations cannot be rejected merely because
    /// the caller supplied them in an unlucky sequence. Validation still decides
    /// success/failure after the writes.
    pub fn write_candidate(
        &self,
        active_project: &Project,
        mutations: &[(SubsystemId, SubsystemState)],
    ) -> Result<Project, AdapterError> {
        // Fail fast on unknown subsystem ids before any write touches the candidate.
        for (id, _) in mutations {
            self.get_checked(id)?;
        }
        let mut ordered: Vec<(u32, usize, &SubsystemId, &SubsystemState)> = mutations
            .iter()
            .enumerate()
            .map(|(idx, (id, state))| {
                let order = self
                    .adapters
                    .get(id)
                    .map(|a| a.write_order())
                    .unwrap_or(100);
                (order, idx, id, state)
            })
            .collect();
        // Stable sort: ascending order, caller order preserved within a tier.
        ordered.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

        let mut candidate = active_project.clone();
        for (_, _, subsystem_id, state) in ordered {
            self.write(subsystem_id, &mut candidate, state)?;
        }

        for v in self.validate_all(&candidate)? {
            if v.severity == ViolationSeverity::Error || v.severity == ViolationSeverity::Fatal {
                return Err(AdapterError::InvariantViolation {
                    subsystem: v.path.split('.').next().unwrap_or("subsystem").to_string(),
                    details: format!("{}: {}", v.code, v.message),
                });
            }
        }

        Ok(candidate)
    }

    /// Validates a project across all registered adapters with the VALIDATE capability.
    pub fn validate_all(&self, project: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        for (_, adapter) in &self.adapters {
            if adapter.capabilities().contains(CapabilitySet::VALIDATE) {
                violations.extend(adapter.validate(project)?);
            }
        }
        Ok(violations)
    }

    /// Generates a deterministic subsystem coverage report (§B).
    pub fn coverage_report(&self) -> SubsystemCoverageReport {
        let mut entries = Vec::new();
        let mut fully_supported = 0;
        let mut partially_supported = 0;
        let mut restore_only = 0;
        let mut read_only = 0;

        for (id, adapter) in &self.adapters {
            let caps = adapter.capabilities();
            let tier = CapabilityTier::from_capabilities(caps);
            let mut schema_paths: Vec<String> = adapter
                .schema()
                .iter()
                .map(|s| s.path.to_string())
                .collect();
            schema_paths.sort();

            let status = match tier {
                CapabilityTier::Full => {
                    fully_supported += 1;
                    SubsystemCoverageStatus::FullySupported
                }
                CapabilityTier::Mergeable => {
                    partially_supported += 1;
                    SubsystemCoverageStatus::PartiallySupported
                }
                CapabilityTier::RestoreOnly => {
                    restore_only += 1;
                    SubsystemCoverageStatus::RestoreOnly
                }
                CapabilityTier::ReadOnly => {
                    read_only += 1;
                    SubsystemCoverageStatus::ReadOnly
                }
                CapabilityTier::Custom => {
                    partially_supported += 1;
                    SubsystemCoverageStatus::PartiallySupported
                }
            };

            entries.push(SubsystemCoverageEntry {
                subsystem_id: id.clone(),
                tier,
                capabilities: caps,
                schema_paths,
                status,
            });
        }

        SubsystemCoverageReport {
            total_subsystems: self.adapters.len(),
            fully_supported,
            partially_supported,
            restore_only,
            read_only,
            entries,
        }
    }

    fn get_checked(&self, id: &SubsystemId) -> Result<Arc<dyn SubsystemAdapter>, AdapterError> {
        self.adapters.get(id).cloned().ok_or_else(|| {
            AdapterError::Internal {
                subsystem: id.to_string(),
                details: "Subsystem adapter not registered in SubsystemRegistry".to_string(),
            }
        })
    }
}
