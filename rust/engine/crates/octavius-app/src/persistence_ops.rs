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
use octavius_core::model::Project;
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
}

/// True when `value` looks like the legacy native envelope rather than a bare
/// project. TS projects always carry `clips`/`tracks`/`sequences`; the envelope
/// carries `project` + `schemaVersion` instead.
fn is_legacy_envelope(value: &Value) -> bool {
    value.get("project").is_some() && value.get("clips").is_none()
}

/// Serialize the project to JSON and write it to `path`.
///
/// Writes the **bare `Project`**, byte-shaped like TS `JSON.stringify(project)`
/// (editor.tsx:228).
pub fn save_project_to_file(project: &Project, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("create parent {}", parent.display()))?;
        }
    }
    let json = serde_json::to_string_pretty(project).with_context(|| "serialize project")?;
    fs::write(path, json).with_context(|| format!("write {}", path.display()))?;
    Ok(())
}

/// Load a project from disk, accepting both the TS-shaped bare project and the
/// legacy `{schemaVersion, project}` envelope.
///
/// The returned `ProjectFile` is a *view* over whatever was read: for a bare
/// project the metadata fields are synthesised so existing callers keep
/// working.
pub fn load_project_from_file(path: &Path) -> Result<(Project, ProjectFile)> {
    let raw = fs::read_to_string(path).with_context(|| format!("open {}", path.display()))?;
    let value: Value =
        serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    load_project_from_value(&value).with_context(|| format!("load {}", path.display()))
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
    if is_legacy_envelope(value) {
        let parsed: ProjectFile = serde_json::from_value(value.clone())
            .with_context(|| "parse legacy project envelope")?;
        if parsed.schema_version != SCHEMA_VERSION {
            anyhow::bail!(
                "legacy project schema version {} not supported (expected {})",
                parsed.schema_version,
                SCHEMA_VERSION
            );
        }
        return Ok((parsed.project.clone(), parsed));
    }

    // Bare TS-shaped project.
    let project: Project =
        serde_json::from_value(value.clone()).with_context(|| "parse bare project value")?;
    let meta = ProjectFile {
        schema_version: SCHEMA_VERSION,
        octave_version: None,
        project: project.clone(),
    };
    Ok((project, meta))
}

/// Convenience: like `load_project_from_file` but returns just the project,
/// losing the wrapper metadata. Most callers (e.g. round-trip tests) only
/// care about the deserialized `Project`.
pub fn load_project_only(path: &Path) -> Result<Project> {
    load_project_from_file(path).map(|(p, _)| p)
}

/// Inspect the file's wrapper without deserializing the project. Used by the
/// media-pipeline loader to surface version + path cheaply.
pub fn peek_project_file(path: &Path) -> Result<Value> {
    let raw = fs::read_to_string(path).with_context(|| format!("open {}", path.display()))?;
    serde_json::from_str(&raw).with_context(|| "parse project file")
}

use super::dispatch::Store;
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
                paired_track_id: None,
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
                paired_track_id: None,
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
            paired_track_id: None,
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
}
