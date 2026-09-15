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
    /// TS `detect/extension.ts` mapping (native FS version).
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "mp4" | "webm" | "mov" | "mkv" => Self::Video,
            "mp3" | "wav" | "ogg" | "flac" | "m4a" => Self::Audio,
            "jpg" | "jpeg" | "png" | "svg" | "gif" | "webp" | "bmp" => Self::Image,
            "srt" | "vtt" | "ass" => Self::Caption,
            _ => Self::Other,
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
}

#[derive(Debug, Default)]
pub struct AssetRegistry {
    assets: HashMap<String, AssetRecord>,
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
}

#[cfg(test)]
mod tests {
    use super::*;
    /// N12 acceptance seed: import→probe→timeline drop for all TS extensions.
    #[test]
    fn kind_mapping_covers_ts_detect_extension() {
        for ext in [
            "mp4", "webm", "mp3", "wav", "ogg", "jpg", "png", "svg", "gif", "webp",
        ] {
            assert_ne!(
                AssetKind::from_extension(ext),
                AssetKind::Other,
                "extension {ext} must map (TS detect/extension.ts)"
            );
        }
    }
}
