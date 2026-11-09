//! Render dependency manifest (Phase 4.3).
//!
//! The manifest is a **deterministic description**, not a state artifact: it is
//! a pure function of the project and the render-engine ABI. It is rebuilt on
//! demand rather than persisted, so it cannot drift from project content;
//! `CommitObject.render_manifest_id` remains reserved for stamping if a future
//! milestone requires it.
//!
//! Coverage (only what the native render path demonstrably uses):
//! - `media_asset` — project media registry (`Project.media_assets`); id + content path (`native_path`), optional integrity (`provenance.sha256`).
//! - `upload` — uploaded-file records referenced by media assets / timeline (`Project.uploads`); path from `native_path` | `file_path` | `object_url`.
//! - `font` — custom face registry (`Project.fonts`); url, or `fonts/<face>` when relative.
//! - `mask_segmentation_runtime` — segmentation model `facebook/sam2.1-hiera-tiny` (`rust/export/crates/mask-intel/constants.json`), REQUIRED only for projects that actually use rotoscope/mask state (a clip `is_rotoscope_subject` or any `mask*` details key); otherwise present with `required: false`.
//! - `render_abi` — render snapshot ABI (`export-snapshot:2`, "SNAPSHOT_VERSION" of `ner_protocol::snapshot`).
//!
//! Deliberately NOT manifested (nothing in this codebase implements them):
//! - LUTs — no LUT engine exists anywhere in the render path; grading LUT names are FREE-FORM params ride-along and are not loaded by any renderer. Adding a LUT entry would be invented semantics.
//! - Effect / transition resources — effects and transitions are built-in static families with no external file references.
//!
//! Integrity: entries carry a recorded SHA-256 only when one exists in the model
//! (`provenance.sha256` for media assets). Uploads and fonts carry no hash;
//! `verify_render_manifest` verifies hash-bearing entries byte-identically and
//! reports plain existence for the rest. Missing required resources list is
//! explicit; the function NEVER substitutes defaults.

use crate::canonical::sha256_hex;
use octavius_core::model::Project;
use serde::{Deserialize, Serialize};
use std::io;

pub const MANIFEST_SCHEMA_VERSION: u32 = 1;
pub const EXPORT_SNAPSHOT_ABI: &str = "export-snapshot:2";
/// SAM2 model identity — mirrors `crates/mask-intel/constants.json` (`model: facebook/sam2.1-hiera-tiny`).
pub const MASK_SEGMENTATION_MODEL: &str = "facebook/sam2.1-hiera-tiny";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenderManifestEntry {
    pub id: String,
    pub kind: String,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path_or_uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RenderManifest {
    pub schema_version: u32,
    pub render_abi: String,
    pub application_version: String,
    pub entries: Vec<RenderManifestEntry>,
    pub manifest_sha256: String,
}

fn has_mask_or_rotoscope(p: &Project) -> bool {
    p.clips.values().any(|c| {
        c.is_rotoscope_subject
            || c.details.as_object().map(|d| d.keys().any(|k| k.to_ascii_lowercase().starts_with("mask"))).unwrap_or(false)
            || c.rotoscope_matte_set_id.is_some()
    })
}

/// Builds the manifest for `project` (deterministic; independent of map ordering).
pub fn build_render_manifest(project: &Project, application_version: &str) -> RenderManifest {
    let mut entries: Vec<RenderManifestEntry> = Vec::new();

    for a in &project.media_assets {
        let provenance_sha = a.provenance.as_ref().map(|p| p.sha256.clone());
        entries.push(RenderManifestEntry {
            id: a.id.clone(),
            kind: "media_asset".to_string(),
            required: true,
            path_or_uri: a.native_path.clone().or_else(|| a.source_url.clone()),
            integrity_sha256: provenance_sha,
            provenance: a.provenance.as_ref().map(|p| p.source_url.clone().unwrap_or_default()).filter(|s| !s.is_empty()),
        });
    }
    for u in &project.uploads {
        let loc = u.native_path.clone()
            .filter(|s| !s.is_empty())
            .or_else(|| if u.file_path.is_empty() { None } else { Some(u.file_path.clone()) })
            .or_else(|| if u.object_url.is_empty() { None } else { Some(u.object_url.clone()) });
        entries.push(RenderManifestEntry {
            id: u.id.clone(),
            kind: "upload".to_string(),
            required: true,
            path_or_uri: loc,
            integrity_sha256: None,
            provenance: u.asset_ref.clone(),
        });
    }
    for f in &project.fonts {
        entries.push(RenderManifestEntry {
            id: f.post_script_name.clone(),
            kind: "font".to_string(),
            required: true,
            path_or_uri: Some(f.url.clone().unwrap_or_else(|| format!("fonts/{}", f.post_script_name))),
            integrity_sha256: None,
            provenance: None,
        });
    }
    if has_mask_or_rotoscope(project) {
        entries.push(RenderManifestEntry {
            id: MASK_SEGMENTATION_MODEL.to_string(),
            kind: "mask_segmentation_runtime".to_string(),
            required: true,
            path_or_uri: None,
            integrity_sha256: None,
            provenance: Some("bundled model; loaded by ner-mask-intel at segmentation time".to_string()),
        });
    } else {
        entries.push(RenderManifestEntry {
            id: MASK_SEGMENTATION_MODEL.to_string(),
            kind: "mask_segmentation_runtime".to_string(),
            required: false,
            path_or_uri: None,
            integrity_sha256: None,
            provenance: Some("not required by this project (no rotoscope/mask state)".to_string()),
        });
    }
    entries.push(RenderManifestEntry {
        id: "octavius-native-render".to_string(),
        kind: "render_abi".to_string(),
        required: true,
        path_or_uri: Some(EXPORT_SNAPSHOT_ABI.to_string()),
        integrity_sha256: None,
        provenance: Some(format!("application_version {}", application_version)),
    });

    entries.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.id.cmp(&b.id)));
    // Vec<RenderManifestEntry> serialization is infallible (every field is string/bool/int);
    // expect() documents that invariant rather than silently defaulting.
    let bytes = serde_json::to_vec(&entries).expect("manifest entries serialize infallibly");
    let manifest_sha256 = sha256_hex(&bytes);

    RenderManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        render_abi: EXPORT_SNAPSHOT_ABI.to_string(),
        application_version: application_version.to_string(),
        entries,
        manifest_sha256,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestVerificationReport {
    pub total_entries: usize,
    pub verified: Vec<String>,
    pub missing_required: Vec<String>,
    pub missing_optional: Vec<String>,
    pub integrity_failed: Vec<String>,
    /// URL entries (fonts / remote media registered by URL) are not resolvable
    /// from the filesystem offline and are reported, not checked; a network
    /// verification pass is a product decision (Phase 4.3 note).
    pub skipped_non_file: Vec<String>,
    pub ok: bool,
}

/// Verifies the manifest against a caller-supplied file resolver
/// (`(fs_path) -> Option<Vec<u8>>`). Used by restore/portability flows; never
/// mutates anything. Entries without recorded integrity are reported as
/// existing whenever the resolver yields bytes. URL entries are reported in
/// `skipped_non_file` (not verified, not missing) — offline verification
/// cannot establish URL availability; a network pass is a product decision.
pub fn verify_render_manifest(
    manifest: &RenderManifest,
    resolver: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> ManifestVerificationReport {
    let mut report = ManifestVerificationReport {
        total_entries: manifest.entries.len(),
        verified: Vec::new(),
        missing_required: Vec::new(),
        missing_optional: Vec::new(),
        integrity_failed: Vec::new(),
        skipped_non_file: Vec::new(),
        ok: false,
    };
    for e in &manifest.entries {
        match e.kind.as_str() {
            "render_abi" | "mask_segmentation_runtime" => {
                // ABI/runtime entries are engine-side identities, not files on disk.
                report.verified.push(format!("{}:{} (engine identity)", e.kind, e.id));
            }
            _ => {
                let path = match e.path_or_uri.clone() {
                    Some(p) => p,
                    None => {
                        if e.required { report.missing_required.push(e.id.clone()); } else { report.missing_optional.push(e.id.clone()); }
                        continue;
                    }
                };
                if path.starts_with("http://") || path.starts_with("https://") || path.starts_with("ftp://") {
                    report.skipped_non_file.push(e.id.clone());
                    continue;
                }
                let fs_path = path.strip_prefix("file://").unwrap_or(&path);
                match resolver(fs_path) {
                    None => {
                        if e.required { report.missing_required.push(e.id.clone()); } else { report.missing_optional.push(e.id.clone()); }
                    }
                    Some(bytes) => {
                        if let Some(expect) = &e.integrity_sha256 {
                            let got = sha256_hex(&bytes);
                            if got != *expect {
                                report.integrity_failed.push(format!("{} (expected {}, got {})", e.id, expect, got));
                                continue;
                            }
                        }
                        report.verified.push(e.id.clone());
                    }
                }
            }
        }
    }
    report.verified.sort();
    report.missing_required.sort();
    report.missing_optional.sort();
    report.integrity_failed.sort();
    report.skipped_non_file.sort();
    report.ok = report.missing_required.is_empty() && report.integrity_failed.is_empty();
    report
}

/// Canonical deterministic JSON for the manifest (byte-identical across runs).
pub fn manifest_to_json(manifest: &RenderManifest) -> io::Result<String> {
    serde_json::to_string_pretty(manifest).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
