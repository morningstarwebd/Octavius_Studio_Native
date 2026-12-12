//! Octavius persistence format, schema management, and atomic persistence.
//!
//! Enforces the compatibility guarantee:
//! - Primary `.octavius` project files are encoded in bare Project JSON.
//! - The decoder transparently accepts bare Project JSON, legacy envelopes,
//!   and versioned format envelopes.
//! - Newer schema files are safely rejected (`FormatError::TooNew`) rather than
//!   partially parsed or corrupted.

pub mod atomic;
pub mod autosave;
pub mod recovery;

pub use atomic::{atomic_write, cleanup_stale_temp_files, temp_path};
pub use autosave::{
    auto_save_dir, auto_save_name, civil, display_time, file_stem, list_auto_saves, rotate,
    timestamp, write_auto_save, AUTO_SAVE_DIR,
};
pub use recovery::{
    discard_candidate, recovery_root, scan_recovery_candidates, RecoveryCandidate, RecoverySession,
    SessionLock, SessionMeta, LOCK_FILE, SESSION_META_FILE, SNAPSHOT_FILE,
};

use octavius_core::model::Project;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const FORMAT_PROJECT: &str = "octavius.project";
pub const FORMAT_SNAPSHOT: &str = "octavius.snapshot";
pub const FORMAT_COMMIT: &str = "octavius.commit";
pub const FORMAT_RECOVERY: &str = "octavius.recovery";

pub const CURRENT_SCHEMA_VERSION: u32 = 1;
pub const OLDEST_SUPPORTED_SCHEMA: u32 = 1;

/// Type definition for single-step schema migration functions.
pub type MigrationFn = fn(Value) -> Result<Value, String>;

/// Migration registry: `MIGRATIONS[i]` migrates from schema `i + 1` to `i + 2`.
pub const MIGRATIONS: &[MigrationFn] = &[];

#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error(
        "Project was created by a newer version of Octavius (schema version {found}, this version supports up to {supported}). Please update Octavius to open it."
    )]
    TooNew { found: u32, supported: u32 },

    #[error("Project schema v{found} is too old (oldest supported: v{oldest})")]
    TooOld { found: u32, oldest: u32 },

    #[error("Project schema version {found} is invalid (maximum supported: {supported}).")]
    InvalidSchemaVersion { found: u64, supported: u32 },

    #[error("File could not be parsed or is damaged: {0}")]
    Corrupt(String),

    #[error("Migration from schema v{from} failed: {reason}")]
    Migration { from: u32, reason: String },

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

/// Result of loading a project file.
#[derive(Debug, Clone)]
pub struct LoadedProject {
    pub project: Project,
    pub schema_version: u32,
    pub format: Option<String>,
    pub generator: Option<String>,
}

#[derive(Serialize)]
struct EnvelopeOut<'a> {
    format: &'a str,
    schema_version: u32,
    generator: String,
    project: &'a Project,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct EnvelopeIn {
    #[serde(default)]
    format: Option<String>,
    #[serde(default)]
    schema_version: Option<u32>,
    #[serde(default)]
    generator: Option<String>,
    project: Project,
}

#[derive(Deserialize)]
struct LegacyEnvelope {
    #[serde(rename = "schemaVersion")]
    schema_version: u32,
    #[serde(default)]
    octave_version: Option<String>,
    project: Project,
}

/// Writer identity string.
pub fn generator_string() -> String {
    format!("Octavius {}", env!("CARGO_PKG_VERSION"))
}

/// Encodes the main `.octavius` project file in its established bare Project JSON format.
/// Preserves full compatibility with TypeScript editors and existing readers.
pub fn encode_project_file(project: &Project) -> Result<Vec<u8>, FormatError> {
    let bytes = serde_json::to_vec_pretty(project)?;
    Ok(bytes)
}

/// Encodes an enveloped project payload (used for internal snapshots or recovery journals).
pub fn encode_enveloped(
    project: &Project,
    format_id: &str,
    schema_version: u32,
    pretty: bool,
) -> Result<Vec<u8>, FormatError> {
    let env = EnvelopeOut {
        format: format_id,
        schema_version,
        generator: generator_string(),
        project,
    };
    let bytes = if pretty {
        serde_json::to_vec_pretty(&env)?
    } else {
        serde_json::to_vec(&env)?
    };
    Ok(bytes)
}

/// Decodes a project payload from bytes, transparently accepting:
/// 1. Versioned envelopes (`format: "octavius.*"`)
/// 2. Legacy envelope (`schemaVersion: 1`, `project: {...}`)
/// 3. Bare TS-compatible Project JSON
pub fn decode(bytes: &[u8]) -> Result<LoadedProject, FormatError> {
    let mut raw_val: Value = serde_json::from_slice(bytes)
        .map_err(|e| FormatError::Corrupt(format!("Invalid JSON syntax: {e}")))?;

    // Case 1: Versioned envelope with format and schema_version
    if let (Some(format_val), Some(schema_val)) = (raw_val.get("format"), raw_val.get("schema_version")) {
        if let (Some(format_str), Some(found_version)) = (format_val.as_str(), schema_val.as_u64()) {
            let found = match u32::try_from(found_version) {
                Ok(version) => version,
                Err(_) => {
                    return Err(FormatError::InvalidSchemaVersion {
                        found: found_version,
                        supported: CURRENT_SCHEMA_VERSION,
                    });
                }
            };
            if found > CURRENT_SCHEMA_VERSION {
                return Err(FormatError::TooNew {
                    found,
                    supported: CURRENT_SCHEMA_VERSION,
                });
            }
            if found < OLDEST_SUPPORTED_SCHEMA {
                return Err(FormatError::TooOld {
                    found,
                    oldest: OLDEST_SUPPORTED_SCHEMA,
                });
            }

            // Run migrations if found < current
            let mut migrated_doc = raw_val.clone();
            for ver in found..CURRENT_SCHEMA_VERSION {
                let idx = (ver - 1) as usize;
                if let Some(migration) = MIGRATIONS.get(idx) {
                    migrated_doc = migration(migrated_doc)
                        .map_err(|reason| FormatError::Migration { from: ver, reason })?;
                }
            }

            let env: EnvelopeIn = serde_json::from_value(migrated_doc)
                .map_err(|e| FormatError::Corrupt(format!("Envelope deserialization error: {e}")))?;

            let mut project = env.project;
            normalize_duration_on_load(&mut project);
            return Ok(LoadedProject {
                project,
                schema_version: CURRENT_SCHEMA_VERSION,
                format: Some(format_str.to_string()),
                generator: env.generator,
            });
        }
    }

    // Case 2: Legacy envelope (`schemaVersion` + `project` without `format`)
    if raw_val.get("schemaVersion").is_some() && raw_val.get("project").is_some() && raw_val.get("clips").is_none() {
        let legacy: LegacyEnvelope = serde_json::from_value(raw_val)
            .map_err(|e| FormatError::Corrupt(format!("Legacy envelope error: {e}")))?;
        if legacy.schema_version > CURRENT_SCHEMA_VERSION {
            return Err(FormatError::TooNew {
                found: legacy.schema_version,
                supported: CURRENT_SCHEMA_VERSION,
            });
        }
        let mut project = legacy.project;
        normalize_duration_on_load(&mut project);
        return Ok(LoadedProject {
            project,
            schema_version: legacy.schema_version,
            format: Some("legacy.octavius".to_string()),
            generator: legacy.octave_version,
        });
    }

    // Case 3: Bare Project JSON
    migrate_legacy_transition_placement(&mut raw_val);
    let mut project: Project = serde_json::from_value(raw_val)
        .map_err(|e| FormatError::Corrupt(format!("Bare project parse failed: {e}")))?;
    normalize_duration_on_load(&mut project);

    Ok(LoadedProject {
        project,
        schema_version: CURRENT_SCHEMA_VERSION,
        format: None,
        generator: None,
    })
}

/// Phase 4 D5 load normalization (explicit, documented): the persisted
/// root duration is grow-only declared length. Legacy files may carry a
/// stored value below their content end (delete-shrink era) — raise it to
/// the ceiled content end on load. Never shrinks; empty timelines keep
/// their stored value. Applied only at file decode, never to VCS snapshot
/// bytes (historical snapshots stay byte-identical).
fn normalize_duration_on_load(project: &mut Project) {
    let content_end = octavius_core::selectors::content_end_ms(project);
    let root_id = project.root_sequence_id.clone();
    if let Some(seq) = project.sequences.get_mut(&root_id) {
        if content_end > seq.duration {
            seq.duration = content_end;
        }
    }
}

/// Older projects were written before `Transition.placement` became mandatory.
/// Derive the value from the same rule the reducer uses: a transition with an
/// incoming clip is BETWEEN, otherwise OUT. This keeps old projects readable
/// without guessing a disruptive default (the enum's `Default` is IN).
fn migrate_legacy_transition_placement(value: &mut Value) {
    let Some(transitions) = value
        .get_mut("transitions")
        .and_then(|v| v.as_object_mut())
    else {
        return;
    };
    for transition in transitions.values_mut() {
        let Some(obj) = transition.as_object_mut() else {
            continue;
        };
        if obj.contains_key("placement") {
            continue;
        }
        let has_incoming = obj
            .get("incomingClipId")
            .and_then(|v| v.as_str())
            .map(|id| !id.is_empty())
            .unwrap_or(false);
        let placement = if has_incoming { "BETWEEN" } else { "OUT" };
        obj.insert("placement".to_string(), Value::String(placement.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;

    #[test]
    fn bare_project_round_trip() {
        let proj = create_test_project("Roundtrip Test");
        let bytes = encode_project_file(&proj).expect("encode");
        let loaded = decode(&bytes).expect("decode");

        assert_eq!(loaded.project.name, "Roundtrip Test");
        assert_eq!(loaded.project.tracks.len(), proj.tracks.len());
        assert_eq!(loaded.project.clips.len(), proj.clips.len());
        assert_eq!(loaded.project.transitions.len(), proj.transitions.len());
        assert_eq!(loaded.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn legacy_transition_without_placement_loads_and_keeps_semantics() {
        let proj = create_test_project("Legacy Placement Test");
        let mut raw = serde_json::to_value(&proj).expect("serialize");
        let transitions = raw
            .get_mut("transitions")
            .and_then(|v| v.as_object_mut())
            .expect("transitions");
        let first = transitions.values_mut().next().expect("one transition");
        first.as_object_mut().expect("object").remove("placement");

        let loaded = decode(&serde_json::to_vec(&raw).expect("bytes")).expect("decode legacy transition");
        let transition = loaded.project.transitions.values().next().expect("transition");
        assert_eq!(
            transition.placement,
            octavius_core::model::TransitionPlacement::Between
        );
    }

    #[test]
    fn enveloped_project_round_trip() {
        let proj = create_test_project("Enveloped Test");
        let bytes = encode_enveloped(&proj, FORMAT_PROJECT, CURRENT_SCHEMA_VERSION, false).expect("encode");
        let loaded = decode(&bytes).expect("decode");

        assert_eq!(loaded.project.name, "Enveloped Test");
        assert_eq!(loaded.format, Some(FORMAT_PROJECT.to_string()));
    }

    /// Phase 4 D5: decode-time normalization raises a stored root duration
    /// that is below the (ceiled, root-track-scoped) content end — the
    /// delete-shrink-era legacy shape — and never shrinks a stored value
    /// that already covers content.
    #[test]
    fn decode_normalizes_duration_up_to_content_end_d5() {
        // `create_test_project` content end is 12000 (clip2 display.to),
        // stored default is 10000.
        let mut proj = create_test_project("D5 Normalize Test");
        let root_id = proj.root_sequence_id.clone();
        proj.sequences.get_mut(&root_id).unwrap().duration = 2_000.0;
        let bytes = encode_project_file(&proj).expect("encode");
        let loaded = decode(&bytes).expect("decode");
        assert_eq!(
            loaded.project.sequences[&root_id].duration, 12_000.0,
            "stored below content end must be raised on load"
        );

        let mut proj = create_test_project("D5 Preserve Test");
        let root_id = proj.root_sequence_id.clone();
        proj.sequences.get_mut(&root_id).unwrap().duration = 42_000.0;
        let bytes = encode_project_file(&proj).expect("encode");
        let loaded = decode(&bytes).expect("decode");
        assert_eq!(
            loaded.project.sequences[&root_id].duration, 42_000.0,
            "stored above content end must be preserved verbatim"
        );
    }

    #[test]
    fn legacy_envelope_backward_compatibility() {
        let proj = create_test_project("Legacy Envelope Test");
        let legacy_json = serde_json::json!({
            "schemaVersion": 1,
            "octave_version": "0.0.9",
            "project": proj
        });
        let bytes = serde_json::to_vec(&legacy_json).unwrap();
        let loaded = decode(&bytes).expect("decode legacy");

        assert_eq!(loaded.project.name, "Legacy Envelope Test");
        assert_eq!(loaded.schema_version, 1);
    }

    #[test]
    fn newer_schema_is_safely_refused() {
        let proj = create_test_project("Future Project");
        let future_json = serde_json::json!({
            "format": FORMAT_PROJECT,
            "schema_version": 999,
            "generator": "Octavius 99.0",
            "project": proj
        });
        let bytes = serde_json::to_vec(&future_json).unwrap();
        let err = decode(&bytes).unwrap_err();

        match err {
            FormatError::TooNew { found, supported } => {
                assert_eq!(found, 999);
                assert_eq!(supported, CURRENT_SCHEMA_VERSION);
            }
            other => panic!("Expected TooNew error, got {other:?}"),
        }
    }

    /// Regression: a schema version above u32::MAX used to wrap to a small
    /// number (`found_version as u32`) and be accepted as a current file.
    #[test]
    fn overflowing_schema_version_is_safely_refused() {
        for bad in [1u64 << 32, u64::MAX] {
            let proj = create_test_project("Overflow Schema");
            let future_json = serde_json::json!({
                "format": FORMAT_PROJECT,
                "schema_version": bad,
                "generator": "Octavius 99.0",
                "project": proj
            });
            let bytes = serde_json::to_vec(&future_json).expect("bytes");
            let err = decode(&bytes).expect_err("overflowing schema must be rejected");
            match err {
                FormatError::InvalidSchemaVersion { found, supported } => {
                    assert_eq!(found, bad);
                    assert_eq!(supported, CURRENT_SCHEMA_VERSION);
                }
                other => panic!("Expected InvalidSchemaVersion for {bad}, got {other:?}"),
            }
        }
    }
}

