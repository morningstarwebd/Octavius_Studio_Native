//! Library (folders + uploads) SubsystemAdapter (Phase 3, Item 15).
//!
//! Owns `project.folders` and `project.uploads` — the custom-library records
//! for the editor's media browser (TS `ProjectFolder`, `UploadedFile`).
//! Identity: folder/upload `id`. Output order: `id` ascending (canonical).
//!
//! Uploaded file BYTES ARE NOT stored in commit snapshots. The record is the
//! VCS authority over identity, location (`file_path` / `object_url` /
//! `native_path` / `source_url`) and provenance — byte-level archive of custom
//! uploads is a product decision handled at restore/render time (Item 5.3
//! render dependency manifest consumes `dependencies()`).
//!
//! `asset_ref` references a `Project.media_assets` id (MediaAdapter-owned).
//! That relationship is recorded as a dependency; it is never duplicated as
//! ownership here. Fonts resolve via the FontAdapter registry.
//!
//! Deletion NEVER silently reparents or cascades: deleting a folder that
//! still contains uploads fails publication (relationships arm: upload →
//! folder closure fires first; adapter-level LIBRARY_FOLDER_REFERENCE_DANGLING
//! is defense in depth). Same fail-closed semantics as clip→marker.
//!
//! Merge: membership presence keyed on `id`, per-field presence merge;
//! delete-vs-modify raises entity-level `ModifiedDeleted`, contested entity
//! omitted → publication blocked.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, DependencyKind, MergeOutcome, RestoreMutation, RestorePlan,
    SubsystemId, SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::library_schema::LIBRARY_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{Project, ProjectFolder, UploadedFile};
use serde_json::{json, Value};

const UPLOAD_FIELDS: [&str; 21] = [
    "file_name", "file_path", "file_size", "content_type", "type",
    "object_url", "status", "progress", "created_at", "duration",
    "width", "height", "fps", "color", "folder_id",
    "probe", "persist_status", "asset_ref", "decode_strategy", "native_path", "source_url",
];

#[derive(Debug, Default, Clone)]
pub struct LibraryAdapter;

impl LibraryAdapter {
    pub fn new() -> Self { Self }

    fn folders(s: &SubsystemState) -> Vec<ProjectFolder> {
        s.payload.get("folders").and_then(|v| v.as_array()).map(|arr| {
            arr.iter().filter_map(|f| serde_json::from_value::<ProjectFolder>(f.clone()).ok()).collect()
        }).unwrap_or_default()
    }

    fn uploads(s: &SubsystemState) -> Vec<UploadedFile> {
        s.payload.get("uploads").and_then(|v| v.as_array()).map(|arr| {
            arr.iter().filter_map(|u| serde_json::from_value::<UploadedFile>(u.clone()).ok()).collect()
        }).unwrap_or_default()
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

impl SubsystemAdapter for LibraryAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::LIBRARY) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { LIBRARY_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut folders = p.folders.clone();
        folders.sort_by(|a, b| a.id.cmp(&b.id));
        let mut uploads = p.uploads.clone();
        uploads.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(SubsystemState::new(self.id(), json!({ "folders": folders, "uploads": uploads }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let mut changes = Vec::new();
        let (b_folders, t_folders) = (Self::folders(base), Self::folders(target));
        let b_fmap: std::collections::HashMap<&str, &ProjectFolder> = b_folders.iter().map(|f| (f.id.as_str(), f)).collect();
        let t_fmap: std::collections::HashMap<&str, &ProjectFolder> = t_folders.iter().map(|f| (f.id.as_str(), f)).collect();
        let (b_uploads, t_uploads) = (Self::uploads(base), Self::uploads(target));

        let mut folder_ids: Vec<&str> = b_fmap.keys().chain(t_fmap.keys()).copied().collect();
        folder_ids.sort_unstable();
        folder_ids.dedup();
        for id in folder_ids {
            match (b_fmap.get(id), t_fmap.get(id)) {
                (None, Some(f)) => changes.push(Change { path: format!("project.folders.{}", id), entity_id: Some(id.into()), kind: ChangeKind::Added, before: None, after: serde_json::to_value(f).ok() }),
                (Some(f), None) => changes.push(Change { path: format!("project.folders.{}", id), entity_id: Some(id.into()), kind: ChangeKind::Deleted, before: serde_json::to_value(f).ok(), after: None }),
                (Some(bb), Some(tt)) => {
                    if bb == tt { continue; }
                    if bb.name != tt.name { changes.push(Change { path: "folder.name".into(), entity_id: Some(id.into()), kind: ChangeKind::Modified, before: Some(json!(bb.name)), after: Some(json!(tt.name)) }); }
                    if bb.created_at != tt.created_at { changes.push(Change { path: "folder.created_at".into(), entity_id: Some(id.into()), kind: ChangeKind::Modified, before: Some(json!(bb.created_at)), after: Some(json!(tt.created_at)) }); }
                }
                _ => {}
            }
        }

        let b_umap: std::collections::HashMap<&str, &UploadedFile> = b_uploads.iter().map(|u| (u.id.as_str(), u)).collect();
        let t_umap: std::collections::HashMap<&str, &UploadedFile> = t_uploads.iter().map(|u| (u.id.as_str(), u)).collect();
        let mut upload_ids: Vec<&str> = b_umap.keys().chain(t_umap.keys()).copied().collect();
        upload_ids.sort_unstable();
        upload_ids.dedup();
        for id in upload_ids {
            match (b_umap.get(id), t_umap.get(id)) {
                (None, Some(u)) => changes.push(Change { path: format!("project.uploads.{}", id), entity_id: Some(id.into()), kind: ChangeKind::Added, before: None, after: serde_json::to_value(u).ok() }),
                (Some(u), None) => changes.push(Change { path: format!("project.uploads.{}", id), entity_id: Some(id.into()), kind: ChangeKind::Deleted, before: serde_json::to_value(u).ok(), after: None }),
                (Some(bb), Some(tt)) => {
                    if bb == tt { continue; }
                    for f in UPLOAD_FIELDS.iter() {
                        let bv = upload_field_value(bb, f);
                        let tv = upload_field_value(tt, f);
                        if bv != tv {
                            changes.push(Change { path: format!("upload.{}", f), entity_id: Some(id.into()), kind: ChangeKind::Modified, before: Some(bv), after: Some(tv) });
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(changes)
    }

    fn merge(&self, _base: &SubsystemState, _ours: &SubsystemState, _theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        // Contract-only. Production merge is the central engine (`merge/library.rs`).
        Ok(MergeOutcome::Merged(_ours.clone()))
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let cur_folders = Self::folders(&current);
        let tgt_folders = Self::folders(s);
        let cur_uploads = Self::uploads(&current);
        let tgt_uploads = Self::uploads(s);
        let mut plan = RestorePlan::new(self.id());
        for (kind, cur_ids, tgt_ids) in [
            ("folder", cur_folders.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), tgt_folders.iter().map(|f| f.id.as_str()).collect::<Vec<_>>()),
            ("upload", cur_uploads.iter().map(|u| u.id.as_str()).collect::<Vec<_>>(), tgt_uploads.iter().map(|u| u.id.as_str()).collect::<Vec<_>>()),
        ] {
            let mut ids: Vec<&str> = cur_ids.iter().chain(tgt_ids.iter()).copied().collect();
            ids.sort_unstable();
            ids.dedup();
            for id in ids {
                let in_cur = cur_ids.contains(&id);
                let in_tgt = tgt_ids.contains(&id);
                match (in_cur, in_tgt) {
                    (false, true) => {
                        let state = if kind == "folder" {
                            serde_json::to_value(tgt_folders.iter().find(|f| f.id == id)).unwrap_or(Value::Null)
                        } else {
                            serde_json::to_value(tgt_uploads.iter().find(|u| u.id == id)).unwrap_or(Value::Null)
                        };
                        plan.mutations.push(RestoreMutation::EntityAdded { entity_type: kind.to_string(), entity_id: id.to_string(), state });
                    }
                    (true, false) => {
                        let prior = if kind == "folder" {
                            serde_json::to_value(cur_folders.iter().find(|f| f.id == id)).unwrap_or(Value::Null)
                        } else {
                            serde_json::to_value(cur_uploads.iter().find(|u| u.id == id)).unwrap_or(Value::Null)
                        };
                        plan.mutations.push(RestoreMutation::EntityRemoved { entity_type: kind.to_string(), entity_id: id.to_string(), prior_state: prior });
                    }
                    (true, true) => {
                        let (before, after) = if kind == "folder" {
                            (serde_json::to_value(cur_folders.iter().find(|f| f.id == id)).unwrap_or(Value::Null),
                             serde_json::to_value(tgt_folders.iter().find(|f| f.id == id)).unwrap_or(Value::Null))
                        } else {
                            (serde_json::to_value(cur_uploads.iter().find(|u| u.id == id)).unwrap_or(Value::Null),
                             serde_json::to_value(tgt_uploads.iter().find(|u| u.id == id)).unwrap_or(Value::Null))
                        };
                        if before != after {
                            plan.mutations.push(RestoreMutation::FieldChanged {
                                entity_type: kind.to_string(), entity_id: id.to_string(),
                                field: if kind == "folder" { "project.folders".to_string() } else { "project.uploads".to_string() },
                                before, after,
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(plan)
    }

    fn write(&self, candidate: &mut Project, s: &SubsystemState) -> Result<(), AdapterError> {
        let mut folders = Self::folders(s);
        folders.sort_by(|a, b| a.id.cmp(&b.id));
        let mut uploads = Self::uploads(s);
        uploads.sort_by(|a, b| a.id.cmp(&b.id));
        candidate.folders = folders;
        candidate.uploads = uploads;
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        let mut folder_ids = std::collections::HashSet::new();
        for (i, f) in p.folders.iter().enumerate() {
            let path = format!("project.folders[{}]", i);
            if f.id.trim().is_empty() {
                violations.push(vcode("LIBRARY_FOLDER_ID_EMPTY", &path, "folder id must be non-empty".to_string(), ViolationSeverity::Error));
            } else if !folder_ids.insert(f.id.as_str()) {
                violations.push(vcode("LIBRARY_FOLDER_DUPLICATE", &path, format!("folder id '{}' is duplicated", f.id), ViolationSeverity::Error));
            }
            if f.name.trim().is_empty() {
                violations.push(vcode("LIBRARY_FOLDER_NAME_EMPTY", &path, format!("folder '{}' name must be non-empty", f.id), ViolationSeverity::Error));
            }
        }
        let mut upload_ids = std::collections::HashSet::new();
        for (i, u) in p.uploads.iter().enumerate() {
            let path = format!("project.uploads[{}]", i);
            if u.id.trim().is_empty() {
                violations.push(vcode("LIBRARY_UPLOAD_ID_EMPTY", &path, "upload id must be non-empty".to_string(), ViolationSeverity::Error));
            } else if !upload_ids.insert(u.id.as_str()) {
                violations.push(vcode("LIBRARY_UPLOAD_DUPLICATE", &path, format!("upload id '{}' is duplicated", u.id), ViolationSeverity::Error));
            }
            if !u.progress.is_finite() || u.progress < 0.0 {
                violations.push(vcode("LIBRARY_UPLOAD_PROGRESS_INVALID", &path, format!("upload '{}' progress must be finite and >= 0, got {}", u.id, u.progress), ViolationSeverity::Error));
            }
            if let Some(ref folder_id) = u.folder_id {
                if !p.folders.iter().any(|f| &f.id == folder_id) {
                    violations.push(vcode(
                        "LIBRARY_FOLDER_REFERENCE_DANGLING", &format!("upload.{}.folder_id", u.id),
                        format!("upload '{}' references folder '{}' which does not exist; publication blocked", u.id, folder_id),
                        ViolationSeverity::Error,
                    ));
                }
            }
            if let Some(ref asset_ref) = u.asset_ref {
                if !p.media_assets.iter().any(|a| &a.id == asset_ref) {
                    violations.push(vcode(
                        "LIBRARY_ASSET_REFERENCE_DANGLING", &format!("upload.{}.asset_ref", u.id),
                        format!("upload '{}' references media asset '{}' which does not exist; publication blocked", u.id, asset_ref),
                        ViolationSeverity::Error,
                    ));
                }
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, p: &Project) -> Result<Vec<Dependency>, AdapterError> {
        let mut deps = Vec::new();
        for u in &p.uploads {
            let loc = u.native_path.clone()
                .or_else(|| if u.file_path.is_empty() { None } else { Some(u.file_path.clone()) })
                .or_else(|| if u.object_url.is_empty() { None } else { Some(u.object_url.clone()) })
                .unwrap_or_else(|| format!("uploads/{}", u.id));
            deps.push(Dependency {
                id: u.id.clone(),
                kind: DependencyKind::Custom("upload".to_string()),
                path_or_uri: loc.clone(),
                required: true,
            });
            if let Some(asset_ref) = &u.asset_ref {
                deps.push(Dependency {
                    id: asset_ref.clone(),
                    kind: DependencyKind::MediaAsset,
                    path_or_uri: format!("assets/{}", asset_ref),
                    required: true,
                });
            }
        }
        Ok(deps)
    }
}

fn upload_field_value(u: &UploadedFile, f: &str) -> Value {
    match f {
        "file_name" => json!(u.file_name),
        "file_path" => json!(u.file_path),
        "file_size" => json!(u.file_size),
        "content_type" => json!(u.content_type),
        "type" => json!(u.upload_type),
        "object_url" => json!(u.object_url),
        "status" => json!(u.status),
        "progress" => json!(u.progress),
        "created_at" => json!(u.created_at),
        "duration" => json!(u.duration),
        "width" => json!(u.width),
        "height" => json!(u.height),
        "fps" => json!(u.fps),
        "color" => json!(u.color),
        "folder_id" => json!(u.folder_id),
        "probe" => json!(u.probe),
        "persist_status" => json!(u.persist_status),
        "asset_ref" => json!(u.asset_ref),
        "decode_strategy" => json!(u.decode_strategy),
        "native_path" => json!(u.native_path),
        "source_url" => json!(u.source_url),
        _ => Value::Null,
    }
}
