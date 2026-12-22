//! Asset registry — port of `media/storage/*` + `media/kinds.ts`.

use crate::asset_id::AssetId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// TS `kinds.ts` media kinds (N12 acceptance extensions covered).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetKind {
    Video,
    Audio,
    Image,
    Caption,
    Other,
}

impl AssetKind {
    /// Classify a native file by extension, from the canonical registry.
    ///
    /// Delegates to `ner_decoder::formats` so this crate, the import path, the
    /// preview providers and the export runtime all answer from one table. The
    /// hand-written list this replaced knew four video containers, five audio
    /// containers and seven image formats, so `.mxf`, `.ts`, `.wmv`, `.ac3` and
    /// most of the rest of the registry landed in `Other` and behaved as
    /// unimportable media.
    pub fn from_extension(ext: &str) -> Self {
        match ner_decoder::class_for_extension(ext) {
            ner_decoder::MediaClass::Video => Self::Video,
            ner_decoder::MediaClass::Image => Self::Image,
            ner_decoder::MediaClass::Audio => Self::Audio,
            ner_decoder::MediaClass::Text => Self::Caption,
            ner_decoder::MediaClass::Unknown => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetRecord {
    pub id: AssetId,
    pub kind: AssetKind,
    pub path: String,
    pub hash: String,
    #[serde(default)]
    pub duration_ms: Option<f64>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Real frame rate from the probe. Carried so the import path can populate
    /// `MediaAsset.fps` instead of writing `None` and letting the UI invent 30.
    #[serde(default)]
    pub fps: Option<f64>,
    /// Display rotation in degrees, when the probe detected one. `width` /
    /// `height` are already compensated, so this is informational for
    /// diagnostics and future decoder fast paths.
    #[serde(default)]
    pub rotation_deg: Option<f64>,
    /// Variable-frame-rate flag from the probe. Unknown-rate footage must stay
    /// unknown; VFR footage keeps its average rate with this set.
    #[serde(default)]
    pub vfr: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyBinding {
    pub original_id: AssetId,
    pub proxy_path: String,
    pub width: u32,
    pub height: u32,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RelinkError {
    #[error("asset {0} not found")]
    AssetNotFound(String),
    #[error("search directory does not exist: {0}")]
    DirectoryMissing(String),
    #[error("no matching media file found for {0}")]
    NoMatch(String),
    #[error("hash mismatch for {0}")]
    HashMismatch(String),
}

#[derive(Debug, Default)]
#[derive(Clone)]
pub struct AssetRegistry {
    assets: HashMap<String, AssetRecord>,
    proxies: HashMap<String, ProxyBinding>,
}

impl AssetRegistry {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn insert(&mut self, record: AssetRecord) {
        self.assets.insert(record.id.0.clone(), record);
    }
    pub fn get(&self, id: &AssetId) -> Option<&AssetRecord> {
        self.assets.get(&id.0)
    }
    pub fn len(&self) -> usize {
        self.assets.len()
    }
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }

    /// Find all assets sharing a non-empty content hash, deterministically sorted by id.
    pub fn find_by_hash(&self, hash: &str) -> Vec<&AssetRecord> {
        if hash.is_empty() {
            return Vec::new();
        }
        let mut matches: Vec<&AssetRecord> = self
            .assets
            .values()
            .filter(|r| r.hash == hash)
            .collect();
        matches.sort_by(|a, b| a.id.0.cmp(&b.id.0));
        matches
    }

    /// Deterministic search by substring (filename/path) and optional kind.
    pub fn search(&self, query: &str, kind: Option<AssetKind>) -> Vec<&AssetRecord> {
        let q = query.trim().to_lowercase();
        let mut matches: Vec<&AssetRecord> = self
            .assets
            .values()
            .filter(|r| kind.is_none_or(|k| r.kind == k))
            .filter(|r| q.is_empty() || r.path.to_lowercase().contains(&q) || r.id.0.to_lowercase().contains(&q))
            .collect();
        matches.sort_by(|a, b| a.id.0.cmp(&b.id.0));
        matches
    }

    /// Return asset IDs whose backing file does not currently exist on disk.
    pub fn detect_offline(&self) -> Vec<AssetId> {
        let mut offline: Vec<AssetId> = self
            .assets
            .values()
            .filter(|r| !std::path::Path::new(&r.path).exists())
            .map(|r| r.id.clone())
            .collect();
        offline.sort_by(|a, b| a.0.cmp(&b.0));
        offline
    }

    /// Relink an offline asset from `search_dir` by filename, optionally verifying SHA-256 hash.
    /// Never mutates asset identity or hash.
    pub fn relink_from_directory(
        &mut self,
        id: &AssetId,
        search_dir: &std::path::Path,
        verify_hash: bool,
    ) -> Result<std::path::PathBuf, RelinkError> {
        if !search_dir.is_dir() {
            return Err(RelinkError::DirectoryMissing(search_dir.display().to_string()));
        }
        let (expected_name, expected_hash) = {
            let rec = self
                .assets
                .get(&id.0)
                .ok_or_else(|| RelinkError::AssetNotFound(id.0.clone()))?;
            let name = std::path::Path::new(&rec.path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            (name, rec.hash.clone())
        };
        let candidate = search_dir.join(&expected_name);
        if !candidate.is_file() {
            return Err(RelinkError::NoMatch(expected_name));
        }
        if verify_hash && !expected_hash.is_empty() {
            let actual = crate::media_hash::sha256_of_file(&candidate)
                .map_err(|_| RelinkError::HashMismatch(id.0.clone()))?;
            if actual != expected_hash {
                return Err(RelinkError::HashMismatch(id.0.clone()));
            }
        }
        let new_path = candidate.to_string_lossy().into_owned();
        if let Some(rec) = self.assets.get_mut(&id.0) {
            rec.path = new_path;
        }
        Ok(candidate)
    }

    pub fn attach_proxy(&mut self, binding: ProxyBinding) -> Result<(), RelinkError> {
        if !self.assets.contains_key(&binding.original_id.0) {
            return Err(RelinkError::AssetNotFound(binding.original_id.0));
        }
        self.proxies.insert(binding.original_id.0.clone(), binding);
        Ok(())
    }

    pub fn set_proxy_active(&mut self, id: &AssetId, active: bool) -> Result<(), RelinkError> {
        let proxy = self
            .proxies
            .get_mut(&id.0)
            .ok_or_else(|| RelinkError::AssetNotFound(id.0.clone()))?;
        proxy.active = active;
        Ok(())
    }

    /// Returns the proxy path when an active proxy is attached, else the original path.
    pub fn effective_playback_path(&self, id: &AssetId) -> Option<&str> {
        if let Some(proxy) = self.proxies.get(&id.0) {
            if proxy.active {
                return Some(proxy.proxy_path.as_str());
            }
        }
        self.assets.get(&id.0).map(|r| r.path.as_str())
    }

    /// Returns the original path for export, regardless of an active proxy.
    ///
    /// A proxy is a preview optimization only: export always resolves the
    /// intended original (or an explicitly selected source elsewhere).
    pub fn effective_export_path(&self, id: &AssetId) -> Option<&str> {
        self.assets.get(&id.0).map(|r| r.path.as_str())
    }

    /// Return assets not present in `referenced_ids` (safe GC candidates).
    pub fn unreferenced_assets<'a>(
        &'a self,
        referenced_ids: &std::collections::BTreeSet<String>,
    ) -> Vec<&'a AssetRecord> {
        let mut out: Vec<&AssetRecord> = self
            .assets
            .values()
            .filter(|r| !referenced_ids.contains(&r.id.0))
            .collect();
        out.sort_by(|a, b| a.id.0.cmp(&b.id.0));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The registry is the single source of truth, so every extension in it
    /// must map to a kind that can be placed on the timeline. This is the guard
    /// against the class of bug this replaced: a hand-written list that named
    /// four video containers and silently sent everything else to `Other`,
    /// where it behaved as unimportable media.
    #[test]
    fn every_registered_extension_maps_to_a_usable_kind() {
        for ext in ner_decoder::formats::all_extensions() {
            // Project files are in the registry so the open dialog offers them,
            // but they are not media and correctly land in `Other`.
            if ner_decoder::formats::PROJECT_EXTENSIONS.contains(&ext) {
                assert_eq!(AssetKind::from_extension(ext), AssetKind::Other);
                continue;
            }
            assert_ne!(
                AssetKind::from_extension(ext),
                AssetKind::Other,
                "extension {ext} is in the registry and must map to a usable kind"
            );
        }
    }

    /// The product requirement's video and audio lists, verbatim, must all
    /// classify as media rather than as something unplaceable.
    #[test]
    fn the_required_video_and_audio_lists_all_map() {
        let video = [
            "mp4", "mov", "avi", "mkv", "webm", "mpeg", "mpg", "ts", "mts", "m2ts", "mxf", "flv",
            "f4v", "wmv", "asf", "vob", "ogv", "dv", "dif", "3gp", "m4v",
        ];
        for ext in video {
            assert_eq!(
                AssetKind::from_extension(ext),
                AssetKind::Video,
                "{ext} must be video"
            );
        }
        let audio = [
            "mp3", "wav", "aac", "m4a", "flac", "ogg", "opus", "aiff", "aif", "caf", "wma", "ac3",
            "eac3", "pcm", "bwf", "dts", "ape", "au", "amr", "mid", "midi",
        ];
        for ext in audio {
            assert_eq!(
                AssetKind::from_extension(ext),
                AssetKind::Audio,
                "{ext} must be audio"
            );
        }
    }

    #[test]
    fn an_unregistered_name_is_other_not_a_guess() {
        assert_eq!(AssetKind::from_extension("qqq"), AssetKind::Other);
        assert_eq!(AssetKind::from_extension(""), AssetKind::Other);
    }

    #[test]
    fn registry_supports_hash_dedupe_search_relink_proxy_and_gc_discovery() {
        let dir = std::env::temp_dir().join(format!("octavius_b_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("clip.bin");
        std::fs::write(&file, b"hello-octavius-media").unwrap();
        let hash = crate::media_hash::sha256_of_file(&file).unwrap();

        let mut reg = AssetRegistry::new();
        reg.insert(AssetRecord {
            id: AssetId::new("a1"),
            kind: AssetKind::Video,
            path: dir.join("missing/clip.bin").to_string_lossy().into_owned(),
            hash: hash.clone(),
            duration_ms: Some(1000.0),
            width: Some(1920),
            height: Some(1080),
            fps: Some(24.0),
            rotation_deg: None,
            vfr: false,
        });
        reg.insert(AssetRecord {
            id: AssetId::new("a2"),
            kind: AssetKind::Audio,
            path: file.to_string_lossy().into_owned(),
            hash: hash.clone(),
            duration_ms: None,
            width: None,
            height: None,
            fps: None,
            rotation_deg: None,
            vfr: false,
        });

        assert_eq!(reg.find_by_hash(&hash).len(), 2);
        assert_eq!(reg.search("clip", Some(AssetKind::Video)).len(), 1);
        assert_eq!(reg.detect_offline(), vec![AssetId::new("a1")]);

        // Relink with hash verification succeeds and clears offline status.
        let relinked = reg
            .relink_from_directory(&AssetId::new("a1"), &dir, true)
            .expect("relink");
        assert_eq!(relinked, file);
        assert!(reg.detect_offline().is_empty());

        // Proxy attach and toggle preserve original identity.
        reg.attach_proxy(ProxyBinding {
            original_id: AssetId::new("a1"),
            proxy_path: "D:/proxies/a1_720p.mp4".into(),
            width: 1280,
            height: 720,
            active: true,
        })
        .unwrap();
        assert_eq!(
            reg.effective_playback_path(&AssetId::new("a1")),
            Some("D:/proxies/a1_720p.mp4")
        );
        reg.set_proxy_active(&AssetId::new("a1"), false).unwrap();
        assert_eq!(
            reg.effective_playback_path(&AssetId::new("a1")),
            Some(file.to_string_lossy().as_ref())
        );

        // Export never follows the proxy, even while it is active.
        reg.set_proxy_active(&AssetId::new("a1"), true).unwrap();
        assert_eq!(
            reg.effective_playback_path(&AssetId::new("a1")),
            Some("D:/proxies/a1_720p.mp4")
        );
        assert_eq!(
            reg.effective_export_path(&AssetId::new("a1")),
            Some(file.to_string_lossy().as_ref())
        );

        let mut refs = std::collections::BTreeSet::new();
        refs.insert("a1".into());
        let unref = reg.unreferenced_assets(&refs);
        assert_eq!(unref.len(), 1);
        assert_eq!(unref[0].id, AssetId::new("a2"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
