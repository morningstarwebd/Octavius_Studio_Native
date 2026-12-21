//! N12 persistence: save/load a `Project` to disk via `serde_json`.
//!
//! Source authority (frozen):
//! - `engine/engine-core.ts` — the `Project` shape the native model mirrors
//!   one-for-one (camelCase field alias is set on each model field).
//! - `editor.tsx:215-236` — the actual persistence contract:
//!   ```ts
//!   const PROJECT_STORAGE_KEY = "acs_project_v1";
//!   function saveProjectToStorage(project: Project): void {
//!     localStorage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project));
//!   }
//!   ```
//!   i.e. the frozen editor persists the **bare `Project` object** — there is
//!   no wrapper envelope. The native file format therefore also writes the
//!   bare project so a project saved by either editor is readable by the other
//!   (an explicit campaign goal: "scripted edits → TS-identical project JSON").
//!
//! NOTE: an earlier revision of this module wrapped the project in an invented
//! `{schemaVersion, project}` envelope and cited `engine/persistence/*` — a
//! directory that does not exist in the frozen repo. That envelope broke JSON
//! interchange; it is still *accepted* on load for backwards compatibility but
//! is no longer written.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use octavius_core::model::{ClipType, MediaAsset, Project, StorageMode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// TS `PROJECT_STORAGE_KEY` (editor.tsx:217). Native files use the same logical
/// key so tooling can map storage↔file without translation.
pub const PROJECT_STORAGE_KEY: &str = "acs_project_v1";

/// Legacy envelope schema version. Retained ONLY so files written by the
/// previous native revision still load. New saves are bare projects.
pub const SCHEMA_VERSION: u32 = 1;

/// Legacy wrapper. Accepted on load, never produced by `save_project_to_file`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    #[serde(rename = "schemaVersion")]
    pub schema_version: u32,
    #[serde(default)]
    pub octave_version: Option<String>,
    pub project: Project,
    /// Batch 4 (D6/D10): decode-time sequence-settings repairs applied
    /// while loading this project (empty for valid files). Surfaced to
    /// the UI as a load notice via the Tauri load/hydrate envelope;
    /// never persisted into the project file itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub load_repairs: Vec<octavius_format::LoadRepair>,
}


/// Serialize the project to JSON and write it to `path` using atomic durability.
///
/// Writes the **bare `Project`**, byte-shaped like TS `JSON.stringify(project)`
/// (editor.tsx:228), guaranteeing full compatibility with TypeScript readers.
pub fn save_project_to_file(project: &Project, path: &Path) -> Result<()> {
    save_project_atomic(project, path).map(|_| ())
}

/// Atomically persists the project and returns the written payload bytes.
pub fn save_project_atomic(project: &Project, path: &Path) -> Result<Vec<u8>> {
    // A track reference to a clip that does not exist is garbage, not user
    // data: there is no clip behind it to lose. Such references reach the
    // store via wholesale hydrates of TS-shaped projects (the TS reducer's
    // DELETE_CLIP cleans up, but caption/text track churn in long-lived
    // projects has produced orphans). Writing them verbatim produces a file
    // the loader's relationship-closure validation then REJECTS — an
    // unopenable save. Prune at the writer so every saved file is loadable;
    // the loader stays strict.
    let mut candidate = project.clone();
    prune_dangling_clip_refs(&mut candidate);
    synthesize_missing_media_assets(&mut candidate);
    let bytes = octavius_format::encode_project_file(&candidate)
        .context("serialize bare project JSON")?;
    octavius_format::atomic_write(path, &bytes)
        .with_context(|| format!("atomic write {}", path.display()))?;
    Ok(bytes)
}

/// Drop track `clip_ids` entries that name clips absent from `project.clips`.
fn prune_dangling_clip_refs(project: &mut Project) {
    let clips = &project.clips;
    for track in project.tracks.values_mut() {
        track.clip_ids.retain(|cid| clips.contains_key(cid));
    }
}

/// Rebuild registry entries for clip->asset references whose `MediaAsset`
/// record was deleted while clips kept pointing at it (the TS editor's
/// upload deletion orphans clips: their `details` still carry name/path).
/// The loader's publication gate rejects dangling references outright, so a
/// verbatim save produces an unopenable file. Synthesizing from the
/// referencing clip's own details preserves the link with data already in
/// the project — nothing is invented about the media itself (duration/
/// provenance/hash stay `None`). Only video/audio/image clips synthesize;
/// other kinds keep dangling and fail load loudly (fail-closed).
fn synthesize_missing_media_assets(project: &mut Project) {
    use std::collections::HashSet;
    let known: HashSet<&str> = project.media_assets.iter().map(|a| a.id.as_str()).collect();
    let mut missing: Vec<String> = project
        .clips
        .values()
        .filter_map(|c| c.asset_id.as_deref())
        .filter(|id| !known.contains(id))
        .map(str::to_string)
        .collect();
    missing.sort();
    missing.dedup();
    let mut synthesized = Vec::new();
    for asset_id in missing {
        let Some(clip) = project
            .clips
            .values()
            .filter(|c| c.asset_id.as_deref() == Some(asset_id.as_str()))
            .min_by_key(|c| c.id.clone())
        else {
            continue;
        };
        let kind = match clip.clip_type {
            ClipType::Video => "video",
            ClipType::Audio => "audio",
            ClipType::Image => "image",
            _ => continue,
        };
        let d = &clip.details;
        let name = d
            .get("name")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| clip.name.clone());
        let native_path = d.get("nativePath").and_then(|v| v.as_str()).map(str::to_string);
        let source_url = d.get("src").and_then(|v| v.as_str()).map(str::to_string);
        let width = d.get("width").and_then(|v| v.as_u64()).map(|n| n as u32);
        let height = d.get("height").and_then(|v| v.as_u64()).map(|n| n as u32);
        synthesized.push(MediaAsset {
            id: asset_id,
            name,
            kind: kind.to_string(),
            duration: None,
            width,
            height,
            fps: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path,
            source_url,
            provenance: None,
            storage_mode: None,
            content_hash: None,
            size_bytes: None,
            source_review: None,
        });
    }
    project.media_assets.extend(synthesized);
}

/// Load a project from disk, accepting both the TS-shaped bare project and the
/// legacy `{schemaVersion, project}` envelope.
///
/// The returned `ProjectFile` is a *view* over whatever was read: for a bare
/// project the metadata fields are synthesised so existing callers keep
/// working.
pub fn load_project_from_file(path: &Path) -> Result<(Project, ProjectFile)> {
    let raw = fs::read(path).with_context(|| format!("open {}", path.display()))?;
    let loaded = octavius_format::decode(&raw)
        .with_context(|| format!("decode project file {}", path.display()))?;
    let meta = ProjectFile {
        schema_version: loaded.schema_version,
        octave_version: loaded.generator,
        project: loaded.project.clone(),
        load_repairs: loaded.repairs.clone(),
    };
    Ok((loaded.project, meta))
}

/// Load a project from an already-deserialized JSON value (in-memory hydrate).
///
/// Same acceptance rules as [`load_project_from_file`]: a bare TS-shaped
/// project or the legacy envelope. Rejects LOUDLY on shape mismatch — a
/// hydrate that silently kept the old project while the UI showed the new one
/// is exactly the "native preview is black after reload" divergence: the
/// shell boots with an empty store while the webview restores localStorage.
///
/// The boot path (`octavius_project_hydrate`) is the primary caller: the
/// editor restores `acs_project_v1` locally and pushes the identical object
/// here so both stores start from the same project.
pub fn load_project_from_value(value: &Value) -> Result<(Project, ProjectFile)> {
    let raw = serde_json::to_vec(value).context("serialize value to JSON bytes")?;
    let loaded = octavius_format::decode(&raw).context("decode project value")?;
    let meta = ProjectFile {
        schema_version: loaded.schema_version,
        octave_version: loaded.generator,
        project: loaded.project.clone(),
        load_repairs: loaded.repairs.clone(),
    };
    Ok((loaded.project, meta))
}

/// Convenience: like `load_project_from_file` but returns just the project,
/// losing the wrapper metadata. Most callers (e.g. round-trip tests) only
/// care about the deserialized `Project`.
pub fn load_project_only(path: &Path) -> Result<Project> {
    load_project_from_file(path).map(|(p, _)| p)
}

/// Lexically normalize a stored path for containment comparisons that must
/// also work when the file is MISSING (canonicalize fails then): unify
/// separators, resolve `.`/`..` lexically, case-fold on Windows. This is a
/// comparison form only — never returned as a path to open.
fn normalize_lexical(raw: &str) -> String {
    let unified = raw.replace('\\', "/");
    let prefix = if unified.starts_with("//") {
        "//"
    } else if unified.starts_with('/') {
        "/"
    } else {
        ""
    };
    let mut parts: Vec<&str> = Vec::new();
    for seg in unified.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                // Never pop a drive-letter component (`C:`).
                let bare_drive = parts.last().is_some_and(|p| p.len() == 2 && p.ends_with(':'));
                if !parts.is_empty() && !bare_drive {
                    parts.pop();
                }
            }
            other => parts.push(other),
        }
    }
    let joined = format!("{prefix}{}", parts.join("/"));
    if cfg!(windows) {
        joined.to_lowercase()
    } else {
        joined
    }
}

fn lexical_inside(child_norm: &str, parent_norm: &str) -> bool {
    let parent = parent_norm.trim_end_matches('/');
    child_norm == parent || child_norm.starts_with(&format!("{parent}/"))
}

/// True when `raw_path` names a file inside `own_assets_dir`. Existing files
/// are compared canonicalized (symlink/junction-safe); missing files fall
/// back to lexical containment — a deleted managed file must still classify
/// as managed, which `canonicalize()` alone cannot express.
fn inside_own_assets(raw_path: &str, own_assets_dir: &Path) -> bool {
    let candidate = Path::new(raw_path);
    if candidate.exists() {
        if let (Ok(canon_target), Ok(canon_own)) =
            (candidate.canonicalize(), own_assets_dir.canonicalize())
        {
            return lexical_inside(
                &normalize_lexical(&canon_target.to_string_lossy()),
                &normalize_lexical(&canon_own.to_string_lossy()),
            );
        }
    }
    lexical_inside(
        &normalize_lexical(raw_path),
        &normalize_lexical(&own_assets_dir.to_string_lossy()),
    )
}

/// F3 step 2 legacy materialization (rules B1-B6): assign a persisted
/// `storage_mode` to assets that predate the field (`storage_mode == None`),
/// from path location AND historical import semantics. Runs at project
/// load/hydrate, before asset-protocol authorization. Never uses current
/// file size as a requirement, never hashes, and leaves ambiguous assets
/// unresolved (`None`) — uncertainty never becomes permission. Idempotent:
/// explicit modes are untouched and unresolved assets re-derive identically
/// on every load. Returns how many assets were materialized.
pub fn materialize_legacy_storage_modes(
    project: &mut Project,
    own_assets_dir: &Path,
    assets_base: &Path,
) -> usize {
    let base_norm = normalize_lexical(&assets_base.to_string_lossy());
    let mut materialized = 0usize;
    for asset in &mut project.media_assets {
        if asset.storage_mode.is_some() {
            continue;
        }
        // B1: no usable absolute path -> unresolved.
        let Some(raw) = asset
            .native_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty() && Path::new(p).is_absolute())
        else {
            continue;
        };
        let mode = if inside_own_assets(raw, own_assets_dir) {
            // B2: this project's storage (existing or deleted managed file).
            StorageMode::Managed
        } else if lexical_inside(&normalize_lexical(raw), &base_norm) {
            // B5: another project's assets dir -> drift, unresolved.
            continue;
        } else if asset.kind == "video"
            && Path::new(raw)
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| {
                    octavius_media::class_for_extension(ext) == octavius_media::MediaClass::Video
                })
        {
            // B3: external registered video. The only historical producer of
            // such paths is the linked-video import; managed/blob imports are
            // always copied inside. Size at import is irrelevant now.
            StorageMode::Linked
        } else {
            // B4/B6: external non-video or anything ambiguous -> unresolved.
            continue;
        };
        if asset.size_bytes.is_none() {
            if let Ok(meta) = fs::metadata(raw) {
                if meta.is_file() {
                    asset.size_bytes = Some(meta.len());
                }
            }
        }
        asset.storage_mode = Some(mode);
        materialized += 1;
    }
    materialized
}

/// Inspect the file's wrapper without deserializing the project. Used by the
/// media-pipeline loader to surface version + path cheaply.
pub fn peek_project_file(path: &Path) -> Result<Value> {
    let raw = fs::read_to_string(path).with_context(|| format!("open {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| "parse project file")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatch::Store as _StoreAlias;
    use octavius_core::commands::{add_clip, add_track};
    use octavius_core::model::{
        create_empty_project, ClipType, TimeRange, TrackGroup, TrackType, Transform,
    };
    use serde_json::json;

    #[test]
    fn round_trip_through_json_preserves_project() {
        let mut project = create_empty_project("n12-roundtrip");
        project.tracks.insert(
            "v1".into(),
            octavius_core::model::Track {
                id: "v1".into(),
                track_type: TrackType::Video,
                group: TrackGroup::Video,
                name: "V1".into(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["c1".into()],
                paired_track_id: None, format: None,
            solo: false,
            applied_effects: vec![],
            },
        );
        project.tracks.insert(
            "a1".into(),
            octavius_core::model::Track {
                id: "a1".into(),
                track_type: TrackType::Audio,
                group: TrackGroup::Audio,
                name: "A1".into(),
                order: 1,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec![],
                paired_track_id: None, format: None,
            solo: false,
            applied_effects: vec![],
            },
        );
        let mut store = _StoreAlias::new("test");
        // `create_empty_project` now cold-opens with the TS V1/A1 pair (uuid
        // ids); clear it so this test's explicit v1/a1 tracks are the only ones.
        store.project.tracks.clear();
        for seq in store.project.sequences.values_mut() {
            seq.track_ids.clear();
        }
        store.dispatch(add_track(project.tracks["v1"].clone()));
        store.dispatch(add_track(project.tracks["a1"].clone()));
        store.dispatch(add_clip(
            octavius_core::model::Clip {
                id: "c1".into(),
                clip_type: ClipType::ColorMatte,
                track_id: "v1".into(),
                asset_id: None,
                name: "c1".into(),
                display: TimeRange {
                    from: 0.0,
                    to: 1500.0,
                },
                trim: TimeRange {
                    from: 0.0,
                    to: 1500.0,
                },
                transform: Transform::default(),
                details: json!({"color": "#aabbcc", "cropTop": 25.0}),
                applied_effects: vec![],
                effect_ids: vec![],
                keyframe_ids: vec![],
                metadata: None,
                link_group_id: None,
                is_rotoscope_subject: false,
                rotoscope_source_track_id: None,
                rotoscope_matte_set_id: None,
                rotoscope_matte_version: None,
                rotoscope_matte_quality: None,
                label: None,
                is_merged: false,
                merged_clip_data: None,
                source_fps: None,
                source_duration: None,
                insertion_in: None,
                insertion_out: None,
            },
            None,
        ));

        let dir = std::env::temp_dir().join("octavius-n12-persistence");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("project.json");
        save_project_to_file(&store.project, &path).expect("save");
        let loaded = load_project_only(&path).expect("load");

        // Project round-trip: same tracks + clip + canonicalize-on-load.
        assert_eq!(2, loaded.tracks.len());
        assert!(loaded.tracks.contains_key("v1"));
        assert!(loaded.tracks.contains_key("a1"));
        let clip = loaded.clips.get("c1").expect("c1");
        assert_eq!(clip.details["color"], json!("#aabbcc"));
        // Crop canonicalization lives in scene `canonical_details` — at the
        // persistence boundary the legacy percent form passes through
        // unchanged (the snapshot boundary does the /100 conversion).
        assert_eq!(clip.details["cropTop"], json!(25.0));
    }

    #[test]
    fn missing_file_returns_useful_error() {
        let res = load_project_only(&Path::new("does-not-exist.json"));
        let err = format!("{:?}", res.unwrap_err());
        assert!(err.contains("open") || err.contains("does-not-exist"));
    }

    #[test]
    fn schema_mismatch_rejects_load() {
        // Save a valid file via the writer, then bump the schema_version
        // in-place so the parser succeeds on `Project` but our schema check
        // rejects the file.
        let dir = std::env::temp_dir().join("octavius-n12-schema");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("bad.json");
        let mut write_store = _StoreAlias::new("schema-mismatch");
        write_store.dispatch(add_track(octavius_core::model::Track {
            id: "v1".into(),
            track_type: TrackType::Video,
            group: TrackGroup::Video,
            name: "V1".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec![],
            paired_track_id: None, format: None,
        solo: false,
        applied_effects: vec![],
        }));
        // Legacy envelope with an unsupported version must still be rejected.
        let envelope = serde_json::json!({
            "schemaVersion": 999,
            "project": write_store.project,
        });
        std::fs::write(&path, serde_json::to_string_pretty(&envelope).unwrap()).unwrap();

        let res = load_project_only(&path);
        let err = format!("{:?}", res.unwrap_err());
        assert!(
            err.contains("schema version 999") || err.contains("Schema version 999"),
            "expected a schema-version-999 error, got {err}"
        );
    }

    /// The saved file must be the BARE project, exactly like TS
    /// `localStorage.setItem(PROJECT_STORAGE_KEY, JSON.stringify(project))`
    /// (editor.tsx:228) — no `schemaVersion`, no `project` wrapper.
    #[test]
    fn saved_file_is_a_bare_ts_shaped_project() {
        let store = _StoreAlias::new("n12-bare");
        let dir = std::env::temp_dir().join("octavius-n12-bare");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("project.json");
        save_project_to_file(&store.project, &path).expect("save");

        let raw = std::fs::read_to_string(&path).unwrap();
        let value: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let obj = value.as_object().expect("project must be a JSON object");

        // Top level must be the project itself.
        assert!(
            obj.contains_key("clips"),
            "bare project must expose `clips`"
        );
        assert!(
            obj.contains_key("tracks"),
            "bare project must expose `tracks`"
        );
        assert!(
            obj.contains_key("sequences"),
            "bare project must expose `sequences`"
        );
        assert!(obj.contains_key("rootSequenceId"));
        // ...and must NOT be wrapped.
        assert!(
            !obj.contains_key("schemaVersion"),
            "bare project must not carry a schemaVersion envelope key"
        );
        assert!(
            !obj.contains_key("project"),
            "bare project must not be nested under `project`"
        );
    }

    /// In-memory hydrate accepts the same bare TS-shaped value the file loader
    /// does — this is the boot contract: the editor restores `acs_project_v1`
    /// from localStorage and pushes the identical object here so the native
    /// store starts from the same project instead of an empty one (which is
    /// exactly the "native preview is black after reload" divergence).
    #[test]
    fn value_hydrate_accepts_a_bare_ts_shaped_project() {
        let store = _StoreAlias::new("hydrate-bare");
        let value = serde_json::to_value(&store.project).expect("serialize");
        let (loaded, _meta) = load_project_from_value(&value).expect("hydrate");
        assert_eq!(loaded.name, store.project.name);
        assert_eq!(loaded.tracks.len(), store.project.tracks.len());
        assert_eq!(loaded.clips.len(), store.project.clips.len());
    }

    /// The legacy envelope is accepted in-memory too, matching the file path.
    #[test]
    fn value_hydrate_accepts_the_legacy_envelope() {
        let store = _StoreAlias::new("hydrate-legacy");
        let envelope = serde_json::json!({
            "schemaVersion": SCHEMA_VERSION,
            "project": store.project,
        });
        let (loaded, _) = load_project_from_value(&envelope).expect("hydrate");
        assert_eq!(loaded.name, store.project.name);
    }

    /// A shape mismatch must FAIL LOUDLY: a hydrate that silently kept the old
    /// (empty) project while the UI showed clips would reproduce the black
    /// preview with no diagnostic anywhere.
    #[test]
    fn value_hydrate_rejects_garbage_loudly() {
        for bad in [
            serde_json::json!({}),
            serde_json::json!({"clips": [], "tracks": []}),
            serde_json::json!("not a project"),
            serde_json::json!({"schemaVersion": 999, "project": {}}),
        ] {
            let res = load_project_from_value(&bad);
            assert!(res.is_err(), "must reject {bad}");
        }
    }

    /// Files written by the previous native revision (envelope) must still load.
    #[test]
    fn legacy_envelope_still_loads() {
        let store = _StoreAlias::new("n12-legacy");
        let dir = std::env::temp_dir().join("octavius-n12-legacy");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("project.json");

        let envelope = serde_json::json!({
            "schemaVersion": SCHEMA_VERSION,
            "octaveVersion": "0.1.0",
            "project": store.project,
        });
        std::fs::write(&path, serde_json::to_string_pretty(&envelope).unwrap()).unwrap();

        let loaded = load_project_only(&path).expect("legacy envelope must load");
        assert_eq!(loaded.name, store.project.name);
        assert_eq!(loaded.tracks.len(), store.project.tracks.len());
    }

    #[test]
    fn round_trip_preserves_audio_effects_with_full_parameters_and_bypass() {
        use octavius_core::model::AppliedEffect;

        let mut store = _StoreAlias::new("audio-fx-persistence");
        store.dispatch(add_track(octavius_core::model::Track {
            id: "a1".into(),
            track_type: TrackType::Audio,
            group: TrackGroup::Audio,
            name: "A1".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec![],
            paired_track_id: None, format: None,
        solo: false,
        applied_effects: vec![],
        }));

        let effects = vec![
            AppliedEffect {
                id: "mb1".into(),
                kind: "multiband-compressor".into(),
                params: json!({
                    "crossoverLowHz": 150.0,
                    "crossoverMidLowHz": 1200.0,
                    "crossoverHighHz": 6000.0,
                    "threshold1Db": -18.0,
                    "ratio1": 3.5,
                    "gain1Db": 1.5,
                    "bypass1": false,
                    "solo1": false,
                    "threshold2Db": -15.0,
                    "ratio2": 2.5,
                    "gain2Db": 0.0,
                    "bypass2": false,
                    "solo2": false,
                    "threshold3Db": -20.0,
                    "ratio3": 4.0,
                    "gain3Db": -1.0,
                    "bypass3": false,
                    "solo3": false,
                    "threshold4Db": -24.0,
                    "ratio4": 5.0,
                    "gain4Db": 2.0,
                    "bypass4": false,
                    "solo4": false,
                    "outputGainDb": 1.0,
                    "mix": 90.0,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "sc1".into(),
                kind: "scientific-filter".into(),
                params: json!({
                    "family": "chebyshev1",
                    "mode": "lowpass",
                    "order": 6,
                    "cutoffHz": 3200.0,
                    "rippleDb": 1.5,
                    "gainDb": -0.5,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "sf1".into(),
                kind: "standalone-filter".into(),
                params: json!({
                    "mode": "2",
                    "cutoffHz": 1400.0,
                    "q": 3.2,
                    "slopeDb": "24",
                    "gainDb": 2.0,
                    "mix": 100.0,
                }),
                enabled: false, // Bypassed effect
            },
            AppliedEffect {
                id: "dr1".into(),
                kind: "dereverb".into(),
                params: json!({
                    "decayMs": 1800.0,
                    "suppressionDb": 14.5,
                    "profile": "hall",
                    "dryWet": 85.0,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "fft1".into(),
                kind: "fft-filter".into(),
                params: json!({
                    "lowGainDb": 2.5,
                    "midGainDb": -3.0,
                    "highGainDb": 1.5,
                    "mix": 80.0,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "dc1".into(),
                kind: "de-click".into(),
                params: json!({
                    "threshold": 0.75,
                    "sensitivity": 65.0,
                    "maxBurstMs": 4.0,
                }),
                enabled: true,
            },
            AppliedEffect {
                id: "geq1".into(),
                kind: "graphic-eq".into(),
                params: json!({
                    "b0": 3.0,
                    "b1": -2.0,
                    "b17": 4.5,
                    "b30": 1.0,
                    "masterGainDb": -1.5,
                }),
                enabled: true,
            },
        ];

        store.dispatch(add_clip(
            octavius_core::model::Clip {
                id: "ac1".into(),
                clip_type: ClipType::Audio,
                track_id: "a1".into(),
                asset_id: Some("asset-audio-1".into()),
                name: "Dialogue.wav".into(),
                display: TimeRange { from: 0.0, to: 10000.0 },
                trim: TimeRange { from: 0.0, to: 10000.0 },
                transform: Transform::default(),
                details: json!({"volume": 100.0}),
                applied_effects: effects.clone(),
                effect_ids: effects.iter().map(|e| e.id.clone()).collect(),
                keyframe_ids: vec![],
                metadata: None,
                link_group_id: None,
                is_rotoscope_subject: false,
                rotoscope_source_track_id: None,
                rotoscope_matte_set_id: None,
                rotoscope_matte_version: None,
                rotoscope_matte_quality: None,
                label: None,
                is_merged: false,
                merged_clip_data: None,
                source_fps: None,
                source_duration: Some(10000.0),
                insertion_in: None,
                insertion_out: None,
            },
            None,
        ));

        let dir = std::env::temp_dir().join("octavius-audio-fx-persistence");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("audio_effects_project.json");

        // 1. Save project to disk
        save_project_to_file(&store.project, &path).expect("save audio effects project");

        // 2. Load project from disk
        let loaded = load_project_only(&path).expect("load audio effects project");
        let clip = loaded.clips.get("ac1").expect("ac1 must exist in loaded project");

        // 3. Verify exact count, ordering, IDs, kinds, enabled/bypass flags
        assert_eq!(clip.applied_effects.len(), effects.len(), "All effects must survive save/load");
        for (i, expected) in effects.iter().enumerate() {
            let actual = &clip.applied_effects[i];
            assert_eq!(actual.id, expected.id, "Effect index {i} id mismatch");
            assert_eq!(actual.kind, expected.kind, "Effect index {i} kind mismatch");
            assert_eq!(actual.enabled, expected.enabled, "Effect index {i} enabled state must match");

            // Compare parameters
            let exp_obj = expected.params.as_object().unwrap();
            let act_obj = actual.params.as_object().expect("params must be object");
            for (key, exp_val) in exp_obj {
                let act_val = act_obj.get(key).unwrap_or_else(|| panic!("Missing param {key} in effect {i}"));
                assert_eq!(act_val, exp_val, "Param {key} in effect {i} ({}) must match", expected.kind);
            }
        }

        // 4. Verify effect_ids matches applied_effects order
        assert_eq!(clip.effect_ids, clip.applied_effects.iter().map(|e| e.id.clone()).collect::<Vec<_>>());
    }

    // ── F3 step 2 legacy materialization (B1-B6) ───────────────────────

    fn f3_asset(
        project: &mut octavius_core::model::Project,
        id: &str,
        kind: &str,
        native_path: Option<String>,
        mode: Option<octavius_core::model::StorageMode>,
    ) {
        project.media_assets.push(octavius_core::model::MediaAsset {
            id: id.into(),
            name: format!("{id}.bin"),
            kind: kind.into(),
            duration: None,
            width: None,
            height: None,
            fps: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path,
            source_url: None,
            provenance: None,
            storage_mode: mode,
            content_hash: None,
            size_bytes: None,
            source_review: None,
        });
    }

    /// T5b (unit half): a legacy project (no storageMode) whose external
    /// video is SMALL must materialize as Linked by historical semantics —
    /// current size is never consulted. Missing managed files classify
    /// Managed; external non-video and other-project paths stay unresolved.
    #[test]
    fn legacy_materialization_classifies_b1_to_b6() {
        use octavius_core::model::StorageMode;

        let root = std::env::temp_dir().join(format!("octavius-f3-mat-{}", std::process::id()));
        let base = root.join("projects");
        let own_dir = base.join("project-proj1").join("assets");
        let other_dir = base.join("project-other").join("assets");
        let external_dir = root.join("footage");
        for d in [&own_dir, &other_dir, &external_dir] {
            fs::create_dir_all(d).unwrap();
        }
        // Existing managed file, missing managed file, existing small
        // external video (300 bytes — far below any threshold), missing
        // external video, external audio, other-project file.
        fs::write(own_dir.join("managed.mp4"), b"managed-bytes").unwrap();
        fs::write(external_dir.join("small.mp4"), b"tiny").unwrap();
        fs::write(external_dir.join("song.wav"), b"wav").unwrap();
        fs::write(other_dir.join("foreign.mp4"), b"foreign").unwrap();

        let mut project = octavius_core::model::create_empty_project("mat");
        project.id = "proj1".into();
        let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
        f3_asset(&mut project, "managed-present", "video", Some(s(&own_dir.join("managed.mp4"))), None);
        f3_asset(&mut project, "managed-missing", "video", Some(s(&own_dir.join("gone.mp4"))), None);
        f3_asset(&mut project, "linked-small", "video", Some(s(&external_dir.join("small.mp4"))), None);
        f3_asset(&mut project, "linked-missing", "video", Some(s(&external_dir.join("gone.mp4"))), None);
        f3_asset(&mut project, "external-audio", "audio", Some(s(&external_dir.join("song.wav"))), None);
        f3_asset(&mut project, "foreign", "video", Some(s(&other_dir.join("foreign.mp4"))), None);
        f3_asset(&mut project, "no-path", "video", None, None);
        f3_asset(&mut project, "relative", "video", Some("assets/rel.mp4".into()), None);
        f3_asset(
            &mut project,
            "explicit",
            "video",
            Some(s(&external_dir.join("small.mp4"))),
            Some(StorageMode::Managed),
        );

        let n = super::materialize_legacy_storage_modes(&mut project, &own_dir, &base);
        let mode = |id: &str| {
            project
                .media_assets
                .iter()
                .find(|a| a.id == id)
                .unwrap()
                .storage_mode
                .clone()
        };
        assert_eq!(mode("managed-present"), Some(StorageMode::Managed));
        assert_eq!(mode("managed-missing"), Some(StorageMode::Managed), "B2: deleted managed file");
        assert_eq!(mode("linked-small"), Some(StorageMode::Linked), "B3/T5b: size must not matter");
        assert_eq!(mode("linked-missing"), Some(StorageMode::Linked));
        assert_eq!(mode("external-audio"), None, "B4: no historical linked audio path");
        assert_eq!(mode("foreign"), None, "B5: other project");
        assert_eq!(mode("no-path"), None, "B1");
        assert_eq!(mode("relative"), None, "B1");
        assert_eq!(mode("explicit"), Some(StorageMode::Managed), "explicit modes untouched");
        assert_eq!(n, 4, "managed-present, managed-missing, linked-small, linked-missing");

        // Recorded size filled only where the file exists; hash never invented.
        let by_id = |id: &str| project.media_assets.iter().find(|a| a.id == id).unwrap();
        assert_eq!(by_id("managed-present").size_bytes, Some(13));
        assert_eq!(by_id("managed-missing").size_bytes, None);
        assert_eq!(by_id("linked-small").content_hash, None);

        // Idempotent: a second pass materializes nothing new.
        assert_eq!(super::materialize_legacy_storage_modes(&mut project, &own_dir, &base), 0);
        let _ = fs::remove_dir_all(&root);
    }

    /// F3 closure Q2: the FILE load route (`load_project_from_file`, the exact
    /// call `octavius_project_load` makes) + materialization, independent of
    /// hydrate. A legacy bare-JSON file on disk (external video, no
    /// storageMode) loads, materializes Linked, saves explicit, and reloads
    /// stable. The dialog/token wrapper itself cannot be driven headlessly
    /// (documented harness limit); everything below it is exercised for real.
    #[test]
    fn legacy_file_load_materializes_and_persists_linked() {
        use octavius_core::model::StorageMode;

        let root = std::env::temp_dir().join(format!("octavius-f3-load-{}", std::process::id()));
        let base = root.join("projects");
        let external = root.join("footage").join("legacy-small.mp4");
        fs::create_dir_all(external.parent().unwrap()).unwrap();
        fs::write(&external, b"legacy-bytes").unwrap();

        let mut project = octavius_core::model::create_empty_project("loadtest");
        project.id = "proj-load".into();
        f3_asset(
            &mut project,
            "legacy-on-disk",
            "video",
            Some(external.to_string_lossy().into_owned()),
            None,
        );
        // Write the legacy form: no storage keys at all, as pre-F3 builds did.
        let mut raw = serde_json::to_value(&project).unwrap();
        for key in ["storageMode", "contentHash", "sizeBytes"] {
            raw["mediaAssets"][0].as_object_mut().unwrap().remove(key);
        }
        let file = root.join("legacy.octavius");
        fs::write(&file, serde_json::to_string_pretty(&raw).unwrap()).unwrap();

        let (mut loaded, _meta) = super::load_project_from_file(&file).expect("legacy file loads");
        assert_eq!(loaded.media_assets[0].storage_mode, None);
        let own_dir =
            crate::asset_store::project_assets_dir(&base, &loaded.id, &loaded.name).unwrap();
        let n = super::materialize_legacy_storage_modes(&mut loaded, &own_dir, &base);
        assert_eq!(n, 1);
        assert_eq!(loaded.media_assets[0].storage_mode, Some(StorageMode::Linked));
        assert_eq!(loaded.media_assets[0].size_bytes, Some(12));

        super::save_project_to_file(&loaded, &file).expect("save materialized");
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("\"storageMode\": \"linked\""), "saved file must persist the mode:\n{text}");

        let (reloaded, _) = super::load_project_from_file(&file).expect("reload");
        assert_eq!(
            reloaded.media_assets[0].storage_mode,
            Some(StorageMode::Linked),
            "explicit mode survives save/reopen"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn save_prunes_dangling_clip_refs_so_file_loads() {
        // Regression (dialog Save/Open qualification): a project whose track
        // references a nonexistent clip saved verbatim produced a file the
        // loader's closure validation rejected. The writer now prunes refs
        // to absent clips (no clip data behind them) so saves stay loadable.
        let root = std::env::temp_dir().join(format!("octavius-prune-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let file = root.join("pruned.octavius");

        let mut project = create_empty_project("prune-test");
        project.tracks.insert(
            "s1".into(),
            octavius_core::model::Track {
                id: "s1".into(),
                track_type: TrackType::Caption,
                group: TrackGroup::Subtitle,
                name: "S1".into(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec!["ghost-clip".into()],
                paired_track_id: None,
                format: None,
                solo: false,
                applied_effects: vec![],
            },
        );

        super::save_project_to_file(&project, &file).expect("save");
        let (reloaded, _) = super::load_project_from_file(&file).expect("pruned file must load");
        assert!(
            reloaded.tracks["s1"].clip_ids.is_empty(),
            "dangling reference pruned at save: {:?}",
            reloaded.tracks["s1"].clip_ids
        );
        assert!(
            project.tracks["s1"].clip_ids.len() == 1,
            "in-memory project untouched by the writer prune"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn save_synthesizes_missing_media_assets_from_clip_details() {
        // A clip whose asset registry record was deleted (TS upload deletion
        // orphans clips) must still save into a loadable file: the writer
        // rebuilds the registry entry from the clip's own details.
        let root = std::env::temp_dir().join(format!("octavius-synth-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let file = root.join("synth.octavius");

        let mut store = _StoreAlias::new("synth-test");
        store.project.tracks.clear();
        for seq in store.project.sequences.values_mut() {
            seq.track_ids.clear();
        }
        store.dispatch(add_track(octavius_core::model::Track {
            id: "v1".into(),
            track_type: TrackType::Video,
            group: TrackGroup::Video,
            name: "V1".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec![],
            paired_track_id: None,
            format: None,
            solo: false,
            applied_effects: vec![],
        }));
        let clip: octavius_core::model::Clip = serde_json::from_value(json!({
            "id": "cv",
            "type": "video",
            "trackId": "v1",
            "assetId": "ghost-asset",
            "name": "ghost.mp4",
            "display": {"from": 0.0, "to": 2000.0},
            "trim": {"from": 0.0, "to": 2000.0},
            "details": {
                "name": "ghost.mp4",
                "nativePath": "C:\\media\\ghost.mp4",
                "src": "http://asset.localhost/ghost.mp4",
                "width": 320,
                "height": 240
            }
        }))
        .expect("clip json");
        store.dispatch(add_clip(clip, None));
        assert!(store.project.media_assets.is_empty(), "precondition: registry empty");

        super::save_project_to_file(&store.project, &file).expect("save");
        let (reloaded, _) = super::load_project_from_file(&file).expect("synthesized file must load");
        assert_eq!(reloaded.media_assets.len(), 1);
        let asset = &reloaded.media_assets[0];
        assert_eq!(asset.id, "ghost-asset");
        assert_eq!(asset.kind, "video");
        assert_eq!(asset.name, "ghost.mp4");
        assert_eq!(asset.native_path.as_deref(), Some("C:\\media\\ghost.mp4"));
        assert_eq!(asset.width, Some(320));
        assert_eq!(asset.height, Some(240));
        assert!(
            store.project.media_assets.is_empty(),
            "in-memory project untouched by writer synthesis"
        );
        let _ = fs::remove_dir_all(&root);
    }
}
