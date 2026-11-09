//! Fonts SubsystemAdapter (Phase 3, Item 14).
//!
//! Owns `project.fonts` — the custom font registry (`FontData { name,
//! post_script_name, url?, category?, preview? }`). Identity is the canonical
//! face identity `post_script_name`, NOT the family name (a family is not a
//! file and not a face). Output order is canonical — `post_script_name`
//! ascending.
//!
//! `clip.details.fontFamily` and `clip.details.fontUrl` remain TextAdapter-owned;
//! caption font selection remains CaptionAdapter-owned — no duplication.
//!
//! Bundled faces (Inter, JetBrains Mono, and the generated Google-fonts
//! catalog) resolve without any entry here and consume no file handle.
//! `project.fonts` carries custom/editor-resolved faces. The publication gate
//! checks reference shape and closure only — it NEVER fetches a URL.
//! Availability/integrity of referenced resources is verified at
//! render/restore time via the render dependency manifest (Item 5.3).
//!
//! Merge: membership presence keyed on `post_script_name`; per-field presence
//! merge; delete-vs-modify raises entity-level `ModifiedDeleted` (contested
//! entry omitted — publication blocked). Consistent with media/markers.
//!
//! Font bytes are NOT stored in the object snapshot (same architecture as
//! MediaAdapter and Uploads): the registry records identity + location, not
//! bytes. `dependencies()` emits a `Font` dependency per registry entry so the
//! render manifest can consume it.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, DependencyKind, MergeOutcome, RestoreMutation, RestorePlan,
    SubsystemId, SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::fonts_schema::FONTS_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{FontData, Project};
use serde_json::{json, Value};

const FIELDS: [&str; 5] = ["name", "post_script_name", "url", "category", "preview"];

#[derive(Debug, Default, Clone)]
pub struct FontAdapter;

impl FontAdapter {
    pub fn new() -> Self { Self }

    fn to_vec(s: &SubsystemState) -> Vec<FontData> {
        s.payload.get("fonts").and_then(|v| v.as_array()).map(|arr| {
            arr.iter().filter_map(|f| serde_json::from_value::<FontData>(f.clone()).ok()).collect()
        }).unwrap_or_default()
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

impl SubsystemAdapter for FontAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::FONTS) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { FONTS_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut vec = p.fonts.clone();
        vec.sort_by(|a, b| a.post_script_name.cmp(&b.post_script_name));
        Ok(SubsystemState::new(self.id(), json!({ "fonts": vec }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let b = Self::to_vec(base);
        let t = Self::to_vec(target);
        let b_map: std::collections::HashMap<&str, &FontData> = b.iter().map(|f| (f.post_script_name.as_str(), f)).collect();
        let t_map: std::collections::HashMap<&str, &FontData> = t.iter().map(|f| (f.post_script_name.as_str(), f)).collect();
        let mut ids: Vec<&str> = b_map.keys().chain(t_map.keys()).copied().collect();
        ids.sort_unstable();
        ids.dedup();
        let mut changes = Vec::new();
        for id in ids {
            match (b_map.get(id), t_map.get(id)) {
                (None, Some(f)) => changes.push(Change {
                    path: format!("project.fonts.{}", id), entity_id: Some(id.to_string()),
                    kind: ChangeKind::Added, before: None, after: serde_json::to_value(f).ok(),
                }),
                (Some(f), None) => changes.push(Change {
                    path: format!("project.fonts.{}", id), entity_id: Some(id.to_string()),
                    kind: ChangeKind::Deleted, before: serde_json::to_value(f).ok(), after: None,
                }),
                (Some(bb), Some(tt)) => {
                    if bb == tt { continue; }
                    for f in FIELDS.iter() {
                        let bv = field_value(bb, f);
                        let tv = field_value(tt, f);
                        if bv != tv {
                            changes.push(Change { path: format!("font.{}", f), entity_id: Some(id.to_string()), kind: ChangeKind::Modified, before: Some(bv), after: Some(tv) });
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(changes)
    }

    fn merge(&self, _base: &SubsystemState, _ours: &SubsystemState, _theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        // Contract-only. Production merge is the central engine (`merge/fonts.rs`).
        Ok(MergeOutcome::Merged(_ours.clone()))
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let cur_vec = Self::to_vec(&current);
        let tgt_vec = Self::to_vec(s);
        let cur: std::collections::HashMap<&str, &FontData> = cur_vec.iter().map(|f| (f.post_script_name.as_str(), f)).collect();
        let tgt: std::collections::HashMap<&str, &FontData> = tgt_vec.iter().map(|f| (f.post_script_name.as_str(), f)).collect();
        let mut plan = RestorePlan::new(self.id());
        let mut ids: Vec<&str> = cur.keys().chain(tgt.keys()).copied().collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            match (cur.get(id), tgt.get(id)) {
                (None, Some(f)) => plan.mutations.push(RestoreMutation::EntityAdded {
                    entity_type: "font".to_string(), entity_id: id.to_string(),
                    state: serde_json::to_value(f).unwrap_or(Value::Null),
                }),
                (Some(f), None) => plan.mutations.push(RestoreMutation::EntityRemoved {
                    entity_type: "font".to_string(), entity_id: id.to_string(),
                    prior_state: serde_json::to_value(f).unwrap_or(Value::Null),
                }),
                (Some(c), Some(t)) => {
                    if c == t { continue; }
                    plan.mutations.push(RestoreMutation::FieldChanged {
                        entity_type: "font".to_string(), entity_id: id.to_string(),
                        field: "project.fonts".to_string(),
                        before: serde_json::to_value(c).unwrap_or(Value::Null),
                        after: serde_json::to_value(t).unwrap_or(Value::Null),
                    });
                }
                _ => {}
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        let mut vec = Self::to_vec(s);
        vec.sort_by(|a, b| a.post_script_name.cmp(&b.post_script_name));
        candidate.fonts = vec;
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (i, f) in p.fonts.iter().enumerate() {
            let path = format!("project.fonts[{}]", i);
            if f.name.trim().is_empty() {
                violations.push(vcode("FONT_FAMILY_EMPTY", &path, "font family (name) must be non-empty".to_string(), ViolationSeverity::Error));
            }
            if f.post_script_name.trim().is_empty() {
                violations.push(vcode("FONT_FACE_EMPTY", &path, "font post_script_name must be non-empty".to_string(), ViolationSeverity::Error));
            } else if !seen.insert(f.post_script_name.as_str()) {
                violations.push(vcode(
                    "FONT_FACE_DUPLICATE", &path,
                    format!("font face '{}' is registered more than once", f.post_script_name),
                    ViolationSeverity::Error,
                ));
            }
            if let Some(url) = &f.url {
                if url.trim().is_empty() {
                    violations.push(vcode(
                        "FONT_URL_INVALID", &format!("font.{}.url", f.post_script_name),
                        format!("font '{}' has an empty url; remove the field or provide the resource location", f.post_script_name),
                        ViolationSeverity::Error,
                    ));
                }
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        let mut deps = Vec::new();
        for f in &p.fonts {
            deps.push(Dependency {
                id: f.post_script_name.clone(),
                kind: DependencyKind::Font,
                path_or_uri: f.url.clone().unwrap_or_else(|| format!("fonts/{}", f.post_script_name)),
                required: true,
            });
        }
        Ok(deps)
    }
}

fn field_value(f: &FontData, name: &str) -> Value {
    match name {
        "name" => json!(f.name),
        "post_script_name" => json!(f.post_script_name),
        "url" => json!(f.url),
        "category" => json!(f.category),
        "preview" => json!(f.preview),
        _ => Value::Null,
    }
}
