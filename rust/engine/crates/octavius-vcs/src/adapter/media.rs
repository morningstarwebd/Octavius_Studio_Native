//! Media SubsystemAdapter (Phase 3, Item 12).
//!
//! Owns `project.media_assets` (the project's media registry): membership,
//! ingested metadata and content references. Completion is decided by tests
//! and audit, not declaration.
//!
//! `clip.asset_id` is ClipAdapter-owned and never read or written here beyond
//! VALIDATION: a clip referencing an absent asset record fails the
//! publication gate (`MEDIA_REFERENCE_DANGLING`), so deleting an asset while
//! clips reference it is impossible — deletion never silently orphans clips.
//!
//! Not in the project model, therefore NOT owned: proxies (no proxy field
//! exists), relink operations (`asset_ref`/`native_path` edits ARE the
//! relink metadata), media hash verification (preserved, never verified),
//! `Project.uploads` (`UploadedFile`, Item 15 Library). Missing/offline
//! resources are represented by the model as-is: `persist_status`
//! (`pending|persisted|failed|skipped`) and `asset_ref`/`provenance.sha256`
//! identity. This adapter validates those fields, never invents them.
//!
//! Merge semantics (`merge/media.rs`): membership by id with presence
//! semantics; per-field scalar presence merge; `probe`/`provenance` presence
//! merge; deterministic id-ordered output.

use crate::adapter::error::AdapterError;
use crate::adapter::traits::{CapabilitySet, SubsystemAdapter};
use crate::adapter::types::{
    Change, ChangeKind, Dependency, MergeOutcome, RestoreMutation, RestorePlan, SubsystemId,
    SubsystemState, Violation, ViolationSeverity,
};
use crate::schema::media_schema::MEDIA_SCHEMA;
use crate::schema::property::PropertySchema;
use octavius_core::model::{MediaAsset, Project};
use serde_json::{json, Value};

const SCALAR_FIELDS: [&str; 14] = ["name", "kind", "duration", "width", "height", "fps", "persist_status", "asset_ref", "decode_strategy", "native_path", "source_url", "storage_mode", "content_hash", "size_bytes"];

#[derive(Debug, Default, Clone)]
pub struct MediaAdapter;

impl MediaAdapter {
    pub fn new() -> Self { Self }

    fn to_vec(s: &SubsystemState) -> Vec<MediaAsset> {
        s.payload.get("media_assets").and_then(|v| v.as_array()).map(|arr| {
            arr.iter().filter_map(|a| serde_json::from_value::<MediaAsset>(a.clone()).ok()).collect()
        }).unwrap_or_default()
    }
}

fn vcode(code: &str, path: &str, message: String, severity: ViolationSeverity) -> Violation {
    Violation { code: code.to_string(), path: path.to_string(), message, severity }
}

impl SubsystemAdapter for MediaAdapter {
    fn id(&self) -> SubsystemId { SubsystemId::new(SubsystemId::MEDIA) }
    fn capabilities(&self) -> CapabilitySet { CapabilitySet::all() }
    fn schema(&self) -> &'static [PropertySchema] { MEDIA_SCHEMA }
    fn write_order(&self) -> u32 { 10 }

    fn read(&self, p: &Project) -> Result<SubsystemState, AdapterError> {
        let mut vec = p.media_assets.clone();
        vec.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(SubsystemState::new(self.id(), json!({ "media_assets": vec }), 2))
    }

    fn diff(&self, base: &SubsystemState, target: &SubsystemState) -> Result<Vec<Change>, AdapterError> {
        let b_vec = Self::to_vec(base);
        let t_vec = Self::to_vec(target);
        let b: std::collections::HashMap<&str, &MediaAsset> = b_vec.iter().map(|a| (a.id.as_str(), a)).collect();
        let t: std::collections::HashMap<&str, &MediaAsset> = t_vec.iter().map(|a| (a.id.as_str(), a)).collect();
        let mut changes = Vec::new();
        let mut ids: Vec<&str> = b.keys().chain(t.keys()).copied().collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            match (b.get(id), t.get(id)) {
                (None, Some(a)) => changes.push(Change {
                    path: format!("project.media_assets.{}", id), entity_id: Some(id.to_string()),
                    kind: ChangeKind::Added, before: None, after: serde_json::to_value(a).ok(),
                }),
                (Some(a), None) => changes.push(Change {
                    path: format!("project.media_assets.{}", id), entity_id: Some(id.to_string()),
                    kind: ChangeKind::Deleted, before: serde_json::to_value(a).ok(), after: None,
                }),
                (Some(bb), Some(tt)) => {
                    if bb == tt { continue; }
                    for f in SCALAR_FIELDS.iter() {
                        let bv = scalar_field(bb, f);
                        let tv = scalar_field(tt, f);
                        if bv != tv {
                            changes.push(Change { path: format!("media_asset.{}", f), entity_id: Some(id.to_string()), kind: ChangeKind::Modified, before: Some(bv), after: Some(tv) });
                        }
                    }
                    if bb.probe != tt.probe {
                        changes.push(Change { path: "media_asset.probe".to_string(), entity_id: Some(id.to_string()), kind: ChangeKind::Modified, before: bb.probe.clone(), after: tt.probe.clone() });
                    }
                    if bb.provenance != tt.provenance {
                        changes.push(Change { path: "media_asset.provenance".to_string(), entity_id: Some(id.to_string()), kind: ChangeKind::Modified, before: serde_json::to_value(&bb.provenance).ok(), after: serde_json::to_value(&tt.provenance).ok() });
                    }
                    if bb.source_review != tt.source_review {
                        changes.push(Change { path: "media_asset.source_review".to_string(), entity_id: Some(id.to_string()), kind: ChangeKind::Modified, before: serde_json::to_value(&bb.source_review).ok(), after: serde_json::to_value(&tt.source_review).ok() });
                    }
                }
                _ => {}
            }
        }
        Ok(changes)
    }

    fn merge(&self, _base: &SubsystemState, _ours: &SubsystemState, _theirs: &SubsystemState) -> Result<MergeOutcome, AdapterError> {
        // Contract-only. Production merge is the central engine's authority
        // (`merge/media.rs`). F-4: see PHASE_3_ITEMS_9_10_11_ACCEPTANCE_RECORD.md.
        Ok(MergeOutcome::Merged(_ours.clone()))
    }

    fn plan_restore(&self, p: &Project, s: &SubsystemState) -> Result<RestorePlan, AdapterError> {
        let current = self.read(p)?;
        let cur_vec = Self::to_vec(&current);
        let tgt_vec = Self::to_vec(s);
        let cur: std::collections::HashMap<&str, &MediaAsset> = cur_vec.iter().map(|a| (a.id.as_str(), a)).collect();
        let tgt: std::collections::HashMap<&str, &MediaAsset> = tgt_vec.iter().map(|a| (a.id.as_str(), a)).collect();
        let mut plan = RestorePlan::new(self.id());
        let mut ids: Vec<&str> = cur.keys().chain(tgt.keys()).copied().collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            match (cur.get(id), tgt.get(id)) {
                (None, Some(a)) => plan.mutations.push(RestoreMutation::EntityAdded {
                    entity_type: "media_asset".to_string(), entity_id: id.to_string(),
                    state: serde_json::to_value(a).unwrap_or(Value::Null),
                }),
                (Some(a), None) => plan.mutations.push(RestoreMutation::EntityRemoved {
                    entity_type: "media_asset".to_string(), entity_id: id.to_string(),
                    prior_state: serde_json::to_value(a).unwrap_or(Value::Null),
                }),
                (Some(c), Some(t)) => {
                    if c == t { continue; }
                    plan.mutations.push(RestoreMutation::FieldChanged {
                        entity_type: "media_asset".to_string(), entity_id: id.to_string(),
                        field: "project.media_assets".to_string(),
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
        vec.sort_by(|a, b| a.id.cmp(&b.id));
        candidate.media_assets = vec;
        Ok(())
    }

    fn validate(&self, p: &Project) -> Result<Vec<Violation>, AdapterError> {
        let mut violations = Vec::new();
        let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for (i, asset) in p.media_assets.iter().enumerate() {
            let path = format!("project.media_assets[{}]", i);
            if asset.id.trim().is_empty() {
                violations.push(vcode("MEDIA_ID_EMPTY", &path, "media asset id must be non-empty".to_string(), ViolationSeverity::Error));
            }
            if !seen.insert(asset.id.as_str()) {
                violations.push(vcode("MEDIA_ID_DUPLICATE", &path, format!("media asset id '{}' is duplicated", asset.id), ViolationSeverity::Error));
            }
            if !matches!(asset.kind.as_str(), "video" | "image" | "audio") {
                violations.push(vcode("MEDIA_KIND_INVALID", &path, format!("media asset '{}' kind must be video|image|audio, got '{}'", asset.id, asset.kind), ViolationSeverity::Error));
            }
            if let Some(d) = asset.duration {
                if !d.is_finite() || d < 0.0 {
                    violations.push(vcode("MEDIA_DURATION_INVALID", &path, format!("media asset '{}' duration must be finite and >= 0, got {}", asset.id, d), ViolationSeverity::Error));
                }
            }
            if matches!(asset.width, Some(0)) {
                violations.push(vcode("MEDIA_DIMENSIONS_INVALID", &path, format!("media asset '{}' width must be >= 1", asset.id), ViolationSeverity::Error));
            }
            if matches!(asset.height, Some(0)) {
                violations.push(vcode("MEDIA_DIMENSIONS_INVALID", &path, format!("media asset '{}' height must be >= 1", asset.id), ViolationSeverity::Error));
            }
            if let Some(f) = asset.fps {
                if !f.is_finite() || f <= 0.0 {
                    violations.push(vcode("MEDIA_FPS_INVALID", &path, format!("media asset '{}' fps must be finite and > 0, got {}", asset.id, f), ViolationSeverity::Error));
                }
            }
            if let Some(s) = &asset.persist_status {
                if !matches!(s.as_str(), "pending" | "persisted" | "failed" | "skipped") {
                    violations.push(vcode("MEDIA_PERSIST_STATUS_INVALID", &path, format!("media asset '{}' persist_status must be pending|persisted|failed|skipped, got '{}'", asset.id, s), ViolationSeverity::Error));
                }
            }
            if let Some(s) = &asset.decode_strategy {
                if !matches!(s.as_str(), "browser" | "native" | "transcode" | "unsupported") {
                    violations.push(vcode("MEDIA_DECODE_STRATEGY_INVALID", &path, format!("media asset '{}' decode_strategy must be browser|native|transcode|unsupported, got '{}'", asset.id, s), ViolationSeverity::Error));
                }
            }
            if let Some(hash) = &asset.content_hash {
                // Format gate only. Managed-without-hash is NOT an error here:
                // legacy managed assets legitimately have no historical hash,
                // and the invariant is enforced at new import commit
                // boundaries (media_ops::commit_import), never by re-hashing
                // or blocking publication of existing projects.
                if hash.len() != 64 || !hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                    violations.push(vcode("MEDIA_CONTENT_HASH_INVALID", &path, format!("media asset '{}' content_hash must be 64 lowercase hex characters, got '{}'", asset.id, hash), ViolationSeverity::Error));
                }
            }
            if let Some(prov) = &asset.provenance {
                let sha = prov.sha256.as_str();
                if sha.len() != 64 || !sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
                    violations.push(vcode("MEDIA_PROVENANCE_SHA256_INVALID", &path, format!("media asset '{}' provenance.sha256 must be 64 lowercase hex characters, got '{}'", asset.id, sha), ViolationSeverity::Error));
                }
            }
        }
        // Clip reference integrity: deleting/renaming an asset while clips
        // reference it must never silently orphan those clips.
        let media_ids: std::collections::HashSet<&str> = p.media_assets.iter().map(|a| a.id.as_str()).collect();
        let mut clip_ids: Vec<&String> = p.clips.keys().collect();
        clip_ids.sort_unstable();
        for clip_id in clip_ids {
            let clip = &p.clips[clip_id];
            if let Some(asset_ref) = &clip.asset_id {
                if !media_ids.contains(asset_ref.as_str()) {
                    violations.push(vcode(
                        "MEDIA_REFERENCE_DANGLING", &format!("clip.{}.asset_id", clip_id),
                        format!("clip '{}' references media asset '{}' which does not exist in project.media_assets; publication blocked", clip_id, asset_ref),
                        ViolationSeverity::Error,
                    ));
                }
            }
        }
        Ok(violations)
    }

    fn dependencies(&self, _p: &Project) -> Result<Vec<Dependency>, AdapterError> { Ok(Vec::new()) }
}

fn scalar_field(a: &MediaAsset, f: &str) -> Value {
    match f {
        "name" => json!(a.name),
        "kind" => json!(a.kind),
        "persist_status" => json!(a.persist_status),
        "asset_ref" => json!(a.asset_ref),
        "decode_strategy" => json!(a.decode_strategy),
        "native_path" => json!(a.native_path),
        "source_url" => json!(a.source_url),
        // F3 step 2: StorageMode serializes as its persisted string
        // ("managed"/"linked"/future-verbatim) via the model's impls.
        "storage_mode" => serde_json::to_value(&a.storage_mode).unwrap_or(Value::Null),
        "content_hash" => json!(a.content_hash),
        "size_bytes" => json!(a.size_bytes),
        "fps" => json!(a.fps),
        "duration" => json!(a.duration),
        "width" => json!(a.width),
        "height" => json!(a.height),
        _ => Value::Null,
    }
}
