//! Task 5.1 verification: SubsystemAdapter Trait, Capability Composition, and SubsystemRegistry (§B).

use octavius_core::model::{create_empty_project, Project};
use octavius_vcs::adapter::*;
use octavius_vcs::schema::property::{
    IdentityRule, MergePolicy, PropertySchema, SupportLevel, Unit, ValueType,
};
use serde_json::json;
use std::sync::Arc;

static TEST_PROJECT_SCHEMA: [PropertySchema; 1] = [PropertySchema {
    path: "project.name", value_type: ValueType::String, unit: Unit::Unitless,
    temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
    support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
    transient: false, since_schema: 2,
}];

static TEST_READONLY_SCHEMA: [PropertySchema; 1] = [PropertySchema {
    path: "analytics.session_id", value_type: ValueType::String, unit: Unit::Unitless,
    temporal: None, collection_kind: None, merge_policy: MergePolicy::Unsupported,
    support_level: SupportLevel::Opaque, identity: IdentityRule::None,
    transient: true, since_schema: 2,
}];

#[derive(Debug)]
struct MockFullAdapter {
    id: SubsystemId,
}

impl SubsystemAdapter for MockFullAdapter {
    fn id(&self) -> SubsystemId { self.id.clone() }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { &TEST_PROJECT_SCHEMA }
    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        Ok(SubsystemState::new(self.id.clone(), json!({ "name": p.name }), 2))
    }
    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let b = base.payload.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let t = target.payload.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if b != t {
            Ok(vec![Change {
                path: "project.name".to_string(),
                entity_id: None,
                kind: ChangeKind::Modified,
                before: Some(json!(b)),
                after: Some(json!(t)),
            }])
        } else {
            Ok(vec![])
        }
    }
    fn merge(
        &self,
        base: &SubsystemState,
        ours: &SubsystemState,
        theirs: &SubsystemState,
    ) -> Result<MergeOutcome, AdapterError> {
        let (b, o, t) = (base.payload.get("name"), ours.payload.get("name"), theirs.payload.get("name"));
        if o == t || o == b {
            Ok(MergeOutcome::Merged(theirs.clone()))
        } else if t == b {
            Ok(MergeOutcome::Merged(ours.clone()))
        } else {
            Ok(MergeOutcome::Conflicted {
                state: ours.clone(),
                conflicts: vec![octavius_vcs::merge::conflict::MergeConflict::new(
                    "project.name", "project", "root",
                    octavius_vcs::merge::conflict::ConflictKind::ScalarDivergence,
                    octavius_vcs::merge::conflict::ConflictSide::Both, 1, "Conflicting names",
                )],
            })
        }
    }
    fn plan_restore(&self, _p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let mut plan = RestorePlan::new(self.id.clone());
        plan.mutations.push(RestoreMutation::FieldChanged {
            entity_type: "project".to_string(), entity_id: "root".to_string(),
            field: "name".to_string(), before: json!("old"), after: s.payload.clone(),
        });
        Ok(plan)
    }
    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        if let Some(name) = s.payload.get("name").and_then(|v| v.as_str()) {
            if name == "__INVALID__" {
                return Err(AdapterError::InvariantViolation {
                    subsystem: self.id.to_string(),
                    details: "Project name cannot be __INVALID__".to_string(),
                });
            }
            candidate.name = name.to_string();
        }
        Ok(())
    }
    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        if p.name.contains("__REJECT__") {
            Ok(vec![Violation {
                code: "NAME_REJECTED".to_string(),
                path: "project.name".to_string(),
                message: "Project name contains rejected keyword".to_string(),
                severity: ViolationSeverity::Fatal,
            }])
        } else {
            Ok(vec![])
        }
    }
    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        Ok(vec![Dependency {
            id: "dep1".to_string(),
            kind: DependencyKind::MediaAsset,
            path_or_uri: "assets/clip1.mov".to_string(),
            required: true,
        }])
    }
}

#[derive(Debug)]
struct MockReadOnlyAdapter {
    id: SubsystemId,
}

impl SubsystemAdapter for MockReadOnlyAdapter {
    fn id(&self) -> SubsystemId { self.id.clone() }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::READ | CapabilitySet::VALIDATE }
    fn schema(&self) -> &'static [PropertySchema] { &TEST_READONLY_SCHEMA }
    fn read(&self, _p: &Project) -> Result<SubsystemState, AdapterError> {
        Ok(SubsystemState::new(self.id.clone(), json!({ "session": "s1" }), 2))
    }
    fn validate(&self, _p: &Project) -> Result<Vec<Violation>, AdapterError> { Ok(vec![]) }
}

#[test]
fn test_capability_tier_derivation() {
    assert_eq!(CapabilityTier::from_capabilities(CapabilitySet::all()), CapabilityTier::Full);
    assert_eq!(
        CapabilityTier::from_capabilities(
            CapabilitySet::READ | CapabilitySet::DIFF | CapabilitySet::MERGE | CapabilitySet::VALIDATE
        ),
        CapabilityTier::Mergeable
    );
    assert_eq!(
        CapabilityTier::from_capabilities(
            CapabilitySet::READ | CapabilitySet::DIFF | CapabilitySet::RESTORE_PLAN
                | CapabilitySet::WRITE | CapabilitySet::VALIDATE | CapabilitySet::DEPENDENCIES
        ),
        CapabilityTier::RestoreOnly
    );
    assert_eq!(
        CapabilityTier::from_capabilities(CapabilitySet::READ | CapabilitySet::VALIDATE),
        CapabilityTier::ReadOnly
    );
    assert_eq!(CapabilityTier::from_capabilities(CapabilitySet::READ), CapabilityTier::Custom);
}

#[test]
fn test_registry_registration_and_duplicate_rejection() {
    let mut reg = SubsystemRegistry::new();
    let adapter1 = Arc::new(MockFullAdapter { id: SubsystemId::new("project") });
    assert!(reg.register(adapter1.clone()).is_ok());

    let adapter1_dup = Arc::new(MockFullAdapter { id: SubsystemId::new("project") });
    assert_eq!(
        reg.register(adapter1_dup).unwrap_err(),
        RegistryError::DuplicateAdapter(SubsystemId::new("project"))
    );

    let adapter_clash = Arc::new(MockFullAdapter { id: SubsystemId::new("other_project") });
    match reg.register(adapter_clash) {
        Err(RegistryError::DuplicateSchemaPath { path, existing_owner, new_owner }) => {
            assert_eq!(path, "project.name");
            assert_eq!(existing_owner, SubsystemId::new("project"));
            assert_eq!(new_owner, SubsystemId::new("other_project"));
        }
        _ => panic!("Expected DuplicateSchemaPath error"),
    }
}

#[test]
fn test_registry_missing_adapter_and_unsupported_capability() {
    let mut reg = SubsystemRegistry::new();
    let readonly = Arc::new(MockReadOnlyAdapter { id: SubsystemId::new("analytics") });
    reg.register(readonly).unwrap();

    let p = create_empty_project("proj1");
    assert!(reg.read(&SubsystemId::new("analytics"), &p).is_ok());

    let dummy_state = SubsystemState::new(SubsystemId::new("analytics"), json!({}), 2);
    let diff_res = reg.diff(&SubsystemId::new("analytics"), &dummy_state, &dummy_state);
    assert_eq!(
        diff_res.unwrap_err(),
        AdapterError::UnsupportedCapability {
            subsystem: "analytics".to_string(),
            capability: "diff",
        }
    );

    let merge_res = reg.merge(
        &SubsystemId::new("analytics"), &dummy_state, &dummy_state, &dummy_state,
    );
    assert_eq!(
        merge_res.unwrap_err(),
        AdapterError::UnsupportedCapability {
            subsystem: "analytics".to_string(),
            capability: "merge",
        }
    );

    assert_eq!(
        reg.get(&SubsystemId::new("non_existent")).unwrap_err(),
        RegistryError::MissingAdapter(SubsystemId::new("non_existent"))
    );
}

#[test]
fn test_candidate_project_rule_and_rollback_on_failure() {
    let mut reg = SubsystemRegistry::new();
    reg.register(Arc::new(MockFullAdapter { id: SubsystemId::new("project") })).unwrap();

    let mut original = create_empty_project("proj1");
    original.name = "Original Name".to_string();

    // 1. Successful candidate application
    let new_state = SubsystemState::new(
        SubsystemId::new("project"), json!({ "name": "Updated Name" }), 2,
    );
    let candidate = reg.write_candidate(&original, &[(SubsystemId::new("project"), new_state)]).unwrap();
    assert_eq!(candidate.name, "Updated Name");
    assert_eq!(original.name, "Original Name");

    // 2. Adapter failure: candidate rejected, original untouched
    let invalid_state = SubsystemState::new(
        SubsystemId::new("project"), json!({ "name": "__INVALID__" }), 2,
    );
    assert!(reg.write_candidate(&original, &[(SubsystemId::new("project"), invalid_state)]).is_err());
    assert_eq!(original.name, "Original Name");

    // 3. Whole-project validation failure: candidate rejected, original untouched
    let reject_state = SubsystemState::new(
        SubsystemId::new("project"), json!({ "name": "Test__REJECT__Name" }), 2,
    );
    assert!(reg.write_candidate(&original, &[(SubsystemId::new("project"), reject_state)]).is_err());
    assert_eq!(original.name, "Original Name");
}

#[test]
fn test_subsystem_coverage_report() {
    let mut reg = SubsystemRegistry::new();
    reg.register(Arc::new(MockFullAdapter { id: SubsystemId::new("project") })).unwrap();
    reg.register(Arc::new(MockReadOnlyAdapter { id: SubsystemId::new("analytics") })).unwrap();

    let report = reg.coverage_report();
    assert_eq!(report.total_subsystems, 2);
    assert_eq!(report.fully_supported, 1);
    assert_eq!(report.read_only, 1);
    assert_eq!(report.entries.len(), 2);
    assert_eq!(report.entries[0].subsystem_id, SubsystemId::new("analytics"));
    assert_eq!(report.entries[0].tier, CapabilityTier::ReadOnly);
    assert_eq!(report.entries[1].subsystem_id, SubsystemId::new("project"));
    assert_eq!(report.entries[1].tier, CapabilityTier::Full);

    // Registration order independence: [B, A] produces identical deterministic entries
    let mut reg_rev = SubsystemRegistry::new();
    reg_rev.register(Arc::new(MockReadOnlyAdapter { id: SubsystemId::new("analytics") })).unwrap();
    reg_rev.register(Arc::new(MockFullAdapter { id: SubsystemId::new("project") })).unwrap();
    assert_eq!(reg.coverage_report(), reg_rev.coverage_report());
}

static TEST_MULTI_PATH_SCHEMA: [PropertySchema; 2] = [
    PropertySchema {
        path: "unique.path", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
    PropertySchema {
        path: "project.name.", value_type: ValueType::String, unit: Unit::Unitless,
        temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
        transient: false, since_schema: 2,
    },
];

static TEST_UNIQUE_ONLY: [PropertySchema; 1] = [PropertySchema {
    path: "unique.path", value_type: ValueType::String, unit: Unit::Unitless,
    temporal: None, collection_kind: None, merge_policy: MergePolicy::Scalar,
    support_level: SupportLevel::FullySupported, identity: IdentityRule::None,
    transient: false, since_schema: 2,
}];

#[derive(Debug)]
struct MockMultiPathAdapter { id: SubsystemId }
impl SubsystemAdapter for MockMultiPathAdapter {
    fn id(&self) -> SubsystemId { self.id.clone() }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::READ }
    fn schema(&self) -> &'static [PropertySchema] { &TEST_MULTI_PATH_SCHEMA }
    fn read(&self, _: &Project) -> Result<SubsystemState, AdapterError> {
        Ok(SubsystemState::new(self.id.clone(), json!({}), 2))
    }
}

#[derive(Debug)]
struct MockUniqueOnly { id: SubsystemId }
impl SubsystemAdapter for MockUniqueOnly {
    fn id(&self) -> SubsystemId { self.id.clone() }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::READ }
    fn schema(&self) -> &'static [PropertySchema] { &TEST_UNIQUE_ONLY }
    fn read(&self, _: &Project) -> Result<SubsystemState, AdapterError> {
        Ok(SubsystemState::new(self.id.clone(), json!({}), 2))
    }
}

#[test]
fn test_atomic_registration_and_canonical_path() {
    let mut reg = SubsystemRegistry::new();
    reg.register(Arc::new(MockFullAdapter { id: SubsystemId::new("project") })).unwrap();
    // Multi-path adapter has 1 unique path and 1 clashing path ("project.name.")
    let multi = Arc::new(MockMultiPathAdapter { id: SubsystemId::new("multi") });
    assert!(reg.register(multi).is_err());
    // Verify atomicity: "unique.path" was NOT left behind
    assert!(reg.register(Arc::new(MockUniqueOnly { id: SubsystemId::new("unique_sub") })).is_ok());
}
