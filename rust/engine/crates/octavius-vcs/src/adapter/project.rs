//! Project SubsystemAdapter conforming to Appendix B and §5.4.
//!
//! Owns project-level configuration, metadata, and root sequence pointer:
//! `project.id`, `project.name`, `project.version`, `project.root_sequence_id`,
//! `project.background`, `project.view_timeline`.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::merge::conflict::{ConflictKind, ConflictSide, MergeConflict};
use crate::schema::property::{
    IdentityRule, MergePolicy, PropertySchema, SupportLevel, Unit, ValueType,
};
use octavius_core::model::{Background, Project};
use serde_json::json;

pub static PROJECT_SCHEMA: &[PropertySchema] = &[
    PropertySchema {
        path: "project.id",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::EntityId,
        transient: false,
        since_schema: 1,
    },
    PropertySchema {
        path: "project.name",
        value_type: ValueType::String,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 1,
    },
    PropertySchema {
        path: "project.version",
        value_type: ValueType::Integer,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 1,
    },
    PropertySchema {
        path: "project.root_sequence_id",
        value_type: ValueType::Reference,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Reference,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 1,
    },
    PropertySchema {
        path: "project.background",
        value_type: ValueType::Color,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 1,
    },
    PropertySchema {
        path: "project.view_timeline",
        value_type: ValueType::Bool,
        unit: Unit::Unitless,
        temporal: None,
        collection_kind: None,
        merge_policy: MergePolicy::Scalar,
        support_level: SupportLevel::FullySupported,
        identity: IdentityRule::None,
        transient: false,
        since_schema: 1,
    },
];

#[derive(Debug, Default, Clone)]
pub struct ProjectAdapter;

impl ProjectAdapter {
    pub fn new() -> Self {
        Self
    }
}

impl SubsystemAdapter for ProjectAdapter {
    /// Project writes establish root configuration before any entity-dependent adapter runs.
    fn write_order(&self) -> u32 { 0 }

    fn id(&self) -> SubsystemId {
        SubsystemId::new(SubsystemId::PROJECT)
    }

    fn capabilities(&self) -> CapabilitySet {
        CapabilitySet::all()
    }

    fn schema(&self) -> &'static [PropertySchema] {
        PROJECT_SCHEMA
    }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let payload = json!({
            "id": p.id,
            "name": p.name,
            "version": p.version,
            "root_sequence_id": p.root_sequence_id,
            "background": {
                "type": p.background.bg_type,
                "value": p.background.value,
            },
            "view_timeline": p.view_timeline,
        });
        Ok(SubsystemState::new(self.id(), payload, 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let mut changes = Vec::new();
        let props = ["name", "version", "root_sequence_id", "background", "view_timeline"];
        for prop in props {
            let b = base.payload.get(prop);
            let t = target.payload.get(prop);
            if b != t {
                changes.push(Change {
                    path: format!("project.{}", prop),
                    entity_id: None,
                    kind: ChangeKind::Modified,
                    before: b.cloned(),
                    after: t.cloned(),
                });
            }
        }
        Ok(changes)
    }

    fn merge(
        &self,
        base: &SubsystemState,
        ours: &SubsystemState,
        theirs: &SubsystemState,
    ) -> Result<MergeOutcome, AdapterError> {
        let mut merged_payload = ours.payload.clone();
        let mut conflicts = Vec::new();
        let props = ["name", "version", "root_sequence_id", "background", "view_timeline"];

        for prop in props {
            let b = base.payload.get(prop);
            let o = ours.payload.get(prop);
            let t = theirs.payload.get(prop);

            if o == t || o == b {
                if let Some(tv) = t {
                    merged_payload[prop] = tv.clone();
                }
            } else if t == b {
                if let Some(ov) = o {
                    merged_payload[prop] = ov.clone();
                }
            } else {
                conflicts.push(MergeConflict::new(
                    format!("project.{}", prop),
                    "project",
                    "root",
                    ConflictKind::ScalarDivergence,
                    ConflictSide::Both,
                    1,
                    format!("Divergent values for project property '{}'", prop),
                ));
            }
        }

        let state = SubsystemState::new(self.id(), merged_payload, 2);
        if conflicts.is_empty() {
            Ok(MergeOutcome::Merged(state))
        } else {
            Ok(MergeOutcome::Conflicted { state, conflicts })
        }
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let mut plan = RestorePlan::new(self.id());
        let current = self.read(p)?;
        let props = ["name", "version", "root_sequence_id", "background", "view_timeline"];
        for prop in props {
            let cur_val = current.payload.get(prop);
            let target_val = s.payload.get(prop);
            if cur_val != target_val {
                if let (Some(cur), Some(tgt)) = (cur_val, target_val) {
                    plan.mutations.push(RestoreMutation::FieldChanged {
                        entity_type: "project".to_string(),
                        entity_id: "root".to_string(),
                        field: prop.to_string(),
                        before: cur.clone(),
                        after: tgt.clone(),
                    });
                }
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        if let Some(id_str) = s.payload.get("id").and_then(|v| v.as_str()) {
            candidate.id = id_str.to_string();
        }
        if let Some(name_str) = s.payload.get("name").and_then(|v| v.as_str()) {
            candidate.name = name_str.to_string();
        }
        if let Some(ver) = s.payload.get("version").and_then(|v| v.as_u64()) {
            candidate.version = ver as u32;
        }
        if let Some(root_seq) = s.payload.get("root_sequence_id").and_then(|v| v.as_str()) {
            candidate.root_sequence_id = root_seq.to_string();
        }
        if let Some(bg_obj) = s.payload.get("background") {
            if let (Some(bg_type), Some(val)) = (
                bg_obj.get("type").and_then(|v| v.as_str()),
                bg_obj.get("value").and_then(|v| v.as_str()),
            ) {
                candidate.background = Background {
                    bg_type: bg_type.to_string(),
                    value: val.to_string(),
                };
            }
        }
        if let Some(vt) = s.payload.get("view_timeline").and_then(|v| v.as_bool()) {
            candidate.view_timeline = vt;
        }
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        if p.id.trim().is_empty() {
            violations.push(Violation {
                code: "EMPTY_PROJECT_ID".to_string(),
                path: "project.id".to_string(),
                message: "Project ID cannot be empty".to_string(),
                severity: ViolationSeverity::Fatal,
            });
        }
        if p.name.trim().is_empty() {
            violations.push(Violation {
                code: "EMPTY_PROJECT_NAME".to_string(),
                path: "project.name".to_string(),
                message: "Project name cannot be empty".to_string(),
                severity: ViolationSeverity::Error,
            });
        }
        if !p.sequences.is_empty() && !p.sequences.contains_key(&p.root_sequence_id) {
            violations.push(Violation {
                code: "DANGLING_ROOT_SEQUENCE".to_string(),
                path: "project.root_sequence_id".to_string(),
                message: format!("Root sequence '{}' does not exist in sequences", p.root_sequence_id),
                severity: ViolationSeverity::Fatal,
            });
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        Ok(Vec::new())
    }
}
