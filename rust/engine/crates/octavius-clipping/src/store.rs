//! Durable app-data store for generated clip sets.
//!
//! Results survive restarts and project switches, and are removed only by an
//! explicit user delete. Writes are atomic (write → fsync → rename) and
//! persisted data is treated as adversarial: schema, ids and paths are
//! validated on load before anything reaches the editor.

use std::path::{Path, PathBuf};

use crate::types::{ClipSet, ClippingError, Result};

/// Atomic JSON store rooted at an app-data directory.
#[derive(Clone, Debug)]
pub struct ClipSetStore {
    root: PathBuf,
}

impl ClipSetStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Reject path traversal and non-filename ids before any filesystem call.
    fn validate_key(key: &str) -> Result<()> {
        if key.is_empty()
            || key.len() > 128
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            || key == "."
            || key == ".."
        {
            return Err(ClippingError::InvalidInput(format!(
                "invalid clip set key: {key}"
            )));
        }
        Ok(())
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn path_for(&self, key: &str) -> PathBuf {
        self.root.join(format!("{key}.json"))
    }

    /// Distinguish "never saved" from "persisted but unreadable/corrupt".
    pub fn exists(&self, key: &str) -> Result<bool> {
        Self::validate_key(key)?;
        Ok(self.path_for(key).is_file())
    }

    /// Rendered file names are data from disk and must never contain path
    /// separators or `..` — otherwise a corrupted set can import an arbitrary
    /// file into the project.
    fn validate_output_name(name: &str) -> Result<()> {
        if name.is_empty()
            || name.len() > 128
            || !name.ends_with(".mp4")
            || !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
            || name.contains("..")
        {
            return Err(ClippingError::Persistence(format!(
                "unsafe rendered file name in clip set: {name}"
            )));
        }
        Ok(())
    }

    /// Write a clip set atomically. The active on-disk set is untouched if
    /// serialization or fsync fails.
    pub fn save(&self, set: &ClipSet) -> Result<()> {
        Self::validate_key(&set.clip_id)?;
        if set.schema_version != ClipSet::SCHEMA_VERSION {
            return Err(ClippingError::Persistence(format!(
                "unsupported clip set schema: {}",
                set.schema_version
            )));
        }
        for name in &set.render_outputs {
            Self::validate_output_name(name)?;
        }
        std::fs::create_dir_all(&self.root).map_err(|e| ClippingError::Persistence(e.to_string()))?;
        let bytes = serde_json::to_vec_pretty(set)
            .map_err(|e| ClippingError::Persistence(e.to_string()))?;
        let target = self.path_for(&set.clip_id);
        let tmp = self.root.join(format!("{}.tmp", set.clip_id));
        {
            use std::io::Write;
            let mut file = std::fs::File::create(&tmp)
                .map_err(|e| ClippingError::Persistence(e.to_string()))?;
            file.write_all(&bytes)
                .map_err(|e| ClippingError::Persistence(e.to_string()))?;
            file.sync_all()
                .map_err(|e| ClippingError::Persistence(e.to_string()))?;
        }
        std::fs::rename(&tmp, &target)
            .map_err(|e| ClippingError::Persistence(e.to_string()))?;
        Ok(())
    }

    /// Load and validate a clip set. A corrupt file is a typed error, never a
    /// silently defaulted empty result.
    pub fn load(&self, key: &str) -> Result<ClipSet> {
        Self::validate_key(key)?;
        let bytes = std::fs::read(self.path_for(key))
            .map_err(|e| ClippingError::Persistence(e.to_string()))?;
        let set: ClipSet = serde_json::from_slice(&bytes)
            .map_err(|e| ClippingError::Persistence(e.to_string()))?;
        if set.schema_version != ClipSet::SCHEMA_VERSION {
            return Err(ClippingError::Persistence(format!(
                "unsupported clip set schema: {}",
                set.schema_version
            )));
        }
        if set.clip_id != key {
            return Err(ClippingError::Persistence(
                "clip set id does not match its file name".to_string(),
            ));
        }
        if set.render_outputs.len() != set.candidates.len() {
            return Err(ClippingError::Persistence(
                "clip set output list is out of sync with candidates".to_string(),
            ));
        }
        for name in &set.render_outputs {
            Self::validate_output_name(name)?;
        }
        Ok(set)
    }

    /// Delete a set record plus its rendered files. Missing files are fine;
    /// a failure to delete an existing file is surfaced, not swallowed.
    pub fn delete(&self, key: &str) -> Result<()> {
        Self::validate_key(key)?;
        let set = self.load(key)?;
        for name in &set.render_outputs {
            if name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
            {
                let path = self.root.join(key).join(name);
                if path.exists() {
                    std::fs::remove_file(&path)
                        .map_err(|e| ClippingError::Persistence(e.to_string()))?;
                }
            }
        }
        let dir = self.root.join(key);
        if dir.is_dir() {
            std::fs::remove_dir_all(&dir)
                .map_err(|e| ClippingError::Persistence(e.to_string()))?;
        }
        std::fs::remove_file(self.path_for(key))
            .map_err(|e| ClippingError::Persistence(e.to_string()))?;
        Ok(())
    }

    /// List all persisted clip set ids, deterministically ordered.
    #[must_use]
    pub fn list(&self) -> Vec<String> {
        let mut ids = Vec::new();
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return ids;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if Self::validate_key(stem).is_ok() {
                        ids.push(stem.to_string());
                    }
                }
            }
        }
        ids.sort();
        ids
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::SemanticSummary;

    fn set(id: &str) -> ClipSet {
        ClipSet {
            schema_version: ClipSet::SCHEMA_VERSION,
            clip_id: id.to_string(),
            asset_fingerprint: "abc".to_string(),
            source_name: "video.mp4".to_string(),
            candidates: Vec::new(),
            ranking_evidence: Vec::new(),
            eliminations: Vec::new(),
            render_outputs: Vec::new(),
            summary: SemanticSummary::default(),
            stories: Vec::new(),
            created_at: "0".to_string(),
            updated_at: "0".to_string(),
        }
    }

    #[test]
    fn save_load_roundtrip_is_exact() {
        let dir = std::env::temp_dir().join(format!("octavius-clipping-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = ClipSetStore::new(dir.clone());
        store.save(&set("clip_1")).unwrap();
        assert_eq!(store.load("clip_1").unwrap(), set("clip_1"));
        assert_eq!(store.list(), vec!["clip_1".to_string()]);
        store.delete("clip_1").unwrap();
        assert!(store.load("clip_1").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn traversal_keys_are_rejected() {
        let store = ClipSetStore::new(std::env::temp_dir());
        assert!(store.load("..\\outside").is_err());
        assert!(store.save(&set("../escape")).is_err());
    }

    #[test]
    fn adversarial_render_output_names_are_rejected() {
        let dir = std::env::temp_dir().join(format!("octavius-clipping-adv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = ClipSetStore::new(dir.clone());
        let mut bad = set("clip_1");
        bad.render_outputs = vec!["../../outside.mp4".to_string()];
        assert!(store.save(&bad).is_err());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("clip_1.json"),
            serde_json::to_vec(&bad).unwrap(),
        )
        .unwrap();
        assert!(store.load("clip_1").is_err());
        assert!(store.exists("clip_1").unwrap());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_persisted_data_is_rejected() {
        let dir = std::env::temp_dir().join(format!("octavius-clipping-corrupt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = ClipSetStore::new(dir.clone());
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("clip_1.json");
        std::fs::write(path, b"{ not json").unwrap();
        assert!(store.load("clip_1").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
