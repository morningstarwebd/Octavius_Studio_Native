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
}
