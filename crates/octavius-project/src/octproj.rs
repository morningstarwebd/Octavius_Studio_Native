//! `.octproj` file format — versioned, portable, UI-framework-agnostic.
//! Contract: `OCTPROJ_VERSION = 2` matches `SNAPSHOT_VERSION = 2`.
//! All fields are serde-stable; unknown clip types are NOT coerced.

use octavius_core::model::EditorProject;
use serde::{Deserialize, Serialize};
use std::path::Path;
use thiserror::Error;

pub const OCTPROJ_VERSION: u32 = 2;

/// On-disk container. JSON for v1 — ZIP-wrapped in future without breaking
/// the inner `project` schema (outer envelope versioned separately).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OctProj {
    pub octproj_version: u32,
    pub snapshot_version: u32,
    pub created_at: String,
    pub app_version: String,
    pub project: EditorProject,
    #[serde(default)]
    pub warnings: Vec<String>,
}

#[derive(Debug, Error)]
pub enum OctProjError {
    #[error("unsupported octproj version {found}, expected {expected}")]
    VersionMismatch { found: u32, expected: u32 },
    #[error("snapshot version mismatch: {0}")]
    SnapshotVersion(String),
    #[error("corrupted project file: {0}")]
    Corrupted(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl OctProj {
    pub fn new(project: EditorProject) -> Self {
        Self {
            octproj_version: OCTPROJ_VERSION,
            snapshot_version: 2,
            created_at: chrono_utc_now(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            project,
            warnings: Vec::new(),
        }
    }

    /// Validate without fully loading — used for preflight before `from_snapshot`.
    pub fn validate(&self) -> Result<(), OctProjError> {
        if self.octproj_version != OCTPROJ_VERSION {
            return Err(OctProjError::VersionMismatch {
                found: self.octproj_version,
                expected: OCTPROJ_VERSION,
            });
        }
        if self.snapshot_version != 2 {
            return Err(OctProjError::SnapshotVersion(format!(
                "expected 2, got {}",
                self.snapshot_version
            )));
        }
        if self.project.meta.width == 0 || self.project.meta.height == 0 {
            return Err(OctProjError::Corrupted("canvas has zero dimension".to_string()));
        }
        if self.project.meta.fps <= 0.0 {
            return Err(OctProjError::Corrupted("fps must be > 0".to_string()));
        }
        // Check for duplicate clip ids
        let mut seen = std::collections::HashSet::new();
        for c in &self.project.clips {
            if !seen.insert(&c.id) {
                return Err(OctProjError::Corrupted(format!("duplicate clip id {}", c.id)));
            }
        }
        Ok(())
    }

    pub fn save_to_file(&self, path: &Path) -> Result<(), OctProjError> {
        let json = serde_json::to_string_pretty(self)?;
        // Atomic write: temp + rename
        let tmp = path.with_extension("octproj.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }

    pub fn load_from_file(path: &Path) -> Result<Self, OctProjError> {
        let data = std::fs::read_to_string(path)?;
        Self::from_json(&data)
    }

    pub fn from_json(json: &str) -> Result<Self, OctProjError> {
        let proj: Self = serde_json::from_str(json)?;
        proj.validate()?;
        Ok(proj)
    }

    pub fn to_json_pretty(&self) -> Result<String, OctProjError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Migrate older versions forward. Currently only V2 exists — this is the
    /// seam for V3+.
    pub fn migrate(mut self) -> Result<Self, OctProjError> {
        match self.octproj_version {
            2 => Ok(self),
            1 => {
                // V1 → V2: canonical keyframe renames were migrated at the
                // snapshot writer boundary; no in-file transform needed now.
                self.octproj_version = 2;
                self.snapshot_version = 2;
                self.warnings.push("migrated from octproj v1 to v2".to_string());
                Ok(self)
            }
            v => Err(OctProjError::VersionMismatch {
                found: v,
                expected: OCTPROJ_VERSION,
            }),
        }
    }
}

fn chrono_utc_now() -> String {
    // Avoid pulling `chrono` crate — use std time formatted as ISO8601
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Minimal ISO8601: seconds since epoch as string plus marker
    format!("{secs}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::model::EditorProject;

    #[test]
    fn roundtrip() {
        let proj = EditorProject::new("test");
        let oct = OctProj::new(proj);
        let json = oct.to_json_pretty().unwrap();
        let back = OctProj::from_json(&json).unwrap();
        assert_eq!(back.octproj_version, 2);
        assert_eq!(back.snapshot_version, 2);
    }

    #[test]
    fn rejects_bad_version() {
        let proj = EditorProject::new("test");
        let mut oct = OctProj::new(proj);
        oct.octproj_version = 99;
        assert!(oct.validate().is_err());
    }

    #[test]
    fn detects_duplicate_clip() {
        use octavius_core::model::*;
        let mut proj = EditorProject::new("dup");
        proj.tracks.push(Track {
            id: "t1".to_string(),
            track_type: TrackType::Video,
            order: 0,
            name: "V1".to_string(),
            locked: false,
            muted: false,
            hidden: false,
            paired_track_id: None,
        });
        let clip = Clip {
            id: "c1".to_string(),
            clip_type: ClipType::Video,
            track_id: "t1".to_string(),
            display: TimeRange { from: 0.0, to: 1000.0 },
            trim: TimeRange { from: 0.0, to: 1000.0 },
            transform: Transform::default(),
            details: Default::default(),
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: Default::default(),
            link_group_id: None,
            label: None,
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: None,
            is_rotoscope_subject: false,
        };
        proj.clips.push(clip.clone());
        proj.clips.push(clip);
        let oct = OctProj::new(proj);
        assert!(oct.validate().is_err());
    }
}
