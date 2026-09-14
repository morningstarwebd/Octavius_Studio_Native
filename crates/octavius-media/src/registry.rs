//! Durable asset registry — SQLite-backed media library.
//! Replaces OPFS / IndexedDB / browser blob-URL addressing.

use crate::asset_id::AssetId;
use crate::probe::MediaProbe;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("asset not found: {0}")]
    NotFound(String),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetEntry {
    pub asset_id: AssetId,
    pub original_path: String,
    pub file_name: String,
    pub file_size: u64,
    pub probe: MediaProbe,
    /// Absolute path to the content-addressed copy in `assets/<hex>`
    pub stored_path: String,
    pub imported_at: String,
    pub thumbnail_path: Option<String>,
    pub waveform_path: Option<String>,
    pub proxy_path: Option<String>,
}

/// Simple JSON-file registry (SQLite upgrade path is a drop-in via feature flag).
/// File: `%LOCALAPPDATA%\OctaviusStudio\assets\registry.json`
pub struct AssetRegistry {
    root: PathBuf,
    entries: HashMap<String, AssetEntry>,
}

impl AssetRegistry {
    pub fn open(root: &Path) -> Result<Self, RegistryError> {
        std::fs::create_dir_all(root)?;
        let registry_path = root.join("registry.json");
        let entries = if registry_path.exists() {
            let data = std::fs::read_to_string(&registry_path)?;
            serde_json::from_str(&data).unwrap_or_default()
        } else {
            HashMap::new()
        };
        Ok(Self {
            root: root.to_path_buf(),
            entries,
        })
    }

    fn registry_path(&self) -> PathBuf {
        self.root.join("registry.json")
    }

    fn persist(&self) -> Result<(), RegistryError> {
        let json = serde_json::to_string_pretty(&self.entries)?;
        let tmp = self.root.join("registry.json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, self.registry_path())?;
        Ok(())
    }

    /// Import a file: hash → copy to `assets/<hex>` (deduped) → probe → registry.
    pub fn import(&mut self, source: &Path) -> Result<AssetEntry, RegistryError> {
        if !source.exists() {
            return Err(RegistryError::NotFound(source.display().to_string()));
        }
        let asset_id = crate::asset_id::compute_sha256(source)
            .map_err(|e| RegistryError::Io(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())))?;

        if let Some(existing) = self.entries.get(asset_id.as_str()) {
            return Ok(existing.clone());
        }

        let hex = asset_id.hex().to_string();
        // Store with the original extension so provider-type detection
        // (image vs video) and the runtime AssetStore extension fallback list
        // work on the durable library — same convention the export runtime
        // uses when probing `<assets_dir>/<hash>.{mp4,…}`.
        let ext = source
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_lowercase())
            .unwrap_or_default();
        let file_name = if ext.is_empty() {
            hex.clone()
        } else {
            format!("{hex}.{ext}")
        };
        let stored_path = self.root.join(&file_name);
        if !stored_path.exists() {
            std::fs::copy(source, &stored_path)?;
        }

        let probe = crate::probe::probe_file(source).unwrap_or_else(|_| crate::probe::MediaProbe {
            path: source.display().to_string(),
            container: "unknown".to_string(),
            duration_ms: None,
            width: None,
            height: None,
            fps: None,
            has_video: false,
            has_audio: false,
            video_codec: None,
            audio_codec: None,
            audio_sample_rate: None,
            audio_channels: None,
        });

        let entry = AssetEntry {
            asset_id: asset_id.clone(),
            original_path: source.display().to_string(),
            file_name: source.file_name().and_then(|n| n.to_str()).unwrap_or("unknown").to_string(),
            file_size: std::fs::metadata(source).map(|m| m.len()).unwrap_or(0),
            probe,
            stored_path: stored_path.display().to_string(),
            imported_at: now_string(),
            thumbnail_path: None,
            waveform_path: None,
            proxy_path: None,
        };

        self.entries.insert(asset_id.as_str().to_string(), entry.clone());
        self.persist()?;
        Ok(entry)
    }

    pub fn get(&self, asset_id: &str) -> Option<&AssetEntry> {
        self.entries.get(asset_id)
    }

    pub fn resolve_path(&self, asset_id: &str) -> Option<PathBuf> {
        self.entries.get(asset_id).map(|e| PathBuf::from(&e.stored_path))
    }

    pub fn all_entries(&self) -> Vec<&AssetEntry> {
        self.entries.values().collect()
    }

    pub fn remove(&mut self, asset_id: &str) -> Result<(), RegistryError> {
        self.entries.remove(asset_id);
        self.persist()?;
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn set_thumbnail(&mut self, asset_id: &str, thumb_path: String) -> Result<(), RegistryError> {
        if let Some(entry) = self.entries.get_mut(asset_id) {
            entry.thumbnail_path = Some(thumb_path);
            self.persist()?;
        }
        Ok(())
    }

    pub fn set_waveform(&mut self, asset_id: &str, waveform_path: String) -> Result<(), RegistryError> {
        if let Some(entry) = self.entries.get_mut(asset_id) {
            entry.waveform_path = Some(waveform_path);
            self.persist()?;
        }
        Ok(())
    }

    pub fn derived_thumb_path(&self, asset_id: &str) -> PathBuf {
        let hex = asset_id.strip_prefix("asset://sha256:").unwrap_or(asset_id);
        self.root.join("thumbs").join(format!("{hex}.png"))
    }

    pub fn derived_waveform_path(&self, asset_id: &str) -> PathBuf {
        let hex = asset_id.strip_prefix("asset://sha256:").unwrap_or(asset_id);
        self.root.join("waveforms").join(format!("{hex}.json"))
    }
}

fn now_string() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}
