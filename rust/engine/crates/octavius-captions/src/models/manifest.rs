//! Model manifest. O-01 RESOLVED: SHA-256 values are the real digest of the
//! downloaded GGUF bytes for the exact revisions referenced below (verified
//! against downloaded files 2026-11-29). Pin the file's own SHA-256 — i.e.
//! HuggingFace's `X-Linked-ETag` / LFS OID — NOT the CDN `ETag` returned after
//! the `resolve/` redirect: those are different values, and pinning the latter
//! makes every verified download fail with `MODEL_CHECKSUM_MISMATCH`.
//! The manager verifies before publish and never accepts an unverified file.
//!
//! Profiles differ by TRANSCRIPTION model size (the capability tier the user
//! actually chooses on a low-RAM machine). LLM refinement is deliberately not
//! part of the shippable pipeline; see DECISIONS.md in the repo root.

use serde::{Deserialize, Serialize};

use crate::error::{CaptionError, ErrorCode};
use crate::types::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelRole {
    Transcription,
    /// Reserved for a future grammar-refinement engine. Not in the manifest.
    Llm,
}

impl ModelRole {
    pub fn as_str(self) -> &'static str {
        match self { ModelRole::Transcription => "transcription", ModelRole::Llm => "llm" }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "transcription" => Some(ModelRole::Transcription),
            "llm" => Some(ModelRole::Llm),
            _ => None,
        }
    }

    pub fn both() -> [Self; 2] { [ModelRole::Transcription, ModelRole::Llm] }
}

/// Roles that are actually installed for a profile. Never advertise a role
/// that has no engine behind it (repo §7 capability rule).
pub fn roles(profile: Profile) -> [ModelRole; 1] {
    let _ = profile;
    [ModelRole::Transcription]
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModelEntry {
    pub role: ModelRole,
    pub engine: String,
    pub model_id: String,
    pub quantization: String,
    pub filename: String,
    pub sha256: String,
    pub url: String,
    pub approx_bytes: u64,
    pub revision: String,
}

impl ModelEntry {
    pub fn has_real_hash(&self) -> bool {
        self.sha256.len() == 64
            && self.sha256.chars().all(|c| c.is_ascii_hexdigit())
            && !self.sha256.chars().all(|c| c == '0')
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub display_name: String,
    pub engines: Vec<ModelEntry>,
    pub min_ram_gb: u32,
    pub approx_download_bytes: u64,
}

pub const SCHEMA_VERSION: &str = "1.0.0";

pub fn manifest() -> serde_json::Value {
    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "profiles": {
            "quality": {
                "display_name": "Quality",
                "engines": [
                    {
                        "role": "transcription", "engine": "whisper.cpp",
                        "model_id": "whisper-large-v3", "quantization": "Q5_0",
                        "filename": "ggml-large-v3-q5_0.bin",
                        "sha256": "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1",
                        "url": "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin",
                        "approx_bytes": 1_081_140_203u64, "revision": "main"
                    }
                ],
                "min_ram_gb": 4, "approx_download_bytes": 1_081_140_203u64
            },
            "lite": {
                "display_name": "Lite",
                "engines": [
                    {
                        "role": "transcription", "engine": "whisper.cpp",
                        "model_id": "whisper-small", "quantization": "Q5_1",
                        "filename": "ggml-small-q5_1.bin",
                        "sha256": "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb",
                        "url": "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin",
                        "approx_bytes": 190_085_487u64, "revision": "main"
                    }
                ],
                "min_ram_gb": 2, "approx_download_bytes": 190_085_487u64
            }
        },
        "states": [
            { "state": "NotInstalled", "transitions": ["Downloading", "ImportingLocal"] },
            { "state": "Downloading", "transitions": ["Verifying", "Failed"] },
            { "state": "ImportingLocal", "transitions": ["Verifying", "Failed"] },
            { "state": "Verifying", "transitions": ["Installed", "Failed"] },
            { "state": "Installed", "transitions": ["Loaded", "Failed"] },
            { "state": "Loaded", "transitions": ["Installed"] },
            { "state": "Failed", "transitions": ["NotInstalled", "Downloading", "ImportingLocal"] }
        ]
    })
}

/// Non-panicking manifest lookup for values that may originate at a trust
/// boundary. A reserved/absent role is a typed error, never a process panic.
pub fn try_entry(profile: Profile, role: ModelRole) -> Result<ModelEntry, CaptionError> {
    let v = manifest();
    let key = profile.as_str();
    let entries = v["profiles"][key]["engines"].as_array().ok_or_else(|| {
        CaptionError::new(ErrorCode::ModelNotInstalled, "models", "manifest profile entry missing")
    })?;
    let found = entries
        .iter()
        .find(|e| e["role"].as_str() == Some(role.as_str()))
        .ok_or_else(|| {
            CaptionError::new(
                ErrorCode::ModelNotInstalled,
                "models",
                format!("manifest has no {} engine for {}", role.as_str(), key),
            )
        })?;
    serde_json::from_value(found.clone()).map_err(|e| {
        CaptionError::new(ErrorCode::ModelNotInstalled, "models", e.to_string())
    })
}

/// Internal helper for roles known to be present in the manifest.
pub fn entry(profile: Profile, role: ModelRole) -> ModelEntry {
    try_entry(profile, role).expect("valid manifest entry")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_has_two_profiles_with_one_transcription_engine_each() {
        let v = manifest();
        assert_eq!(v["schema_version"], "1.0.0");
        for p in ["quality", "lite"] {
            assert_eq!(v["profiles"][p]["engines"].as_array().unwrap().len(), 1);
            assert!(v["profiles"][p]["min_ram_gb"].as_u64().unwrap() >= 2);
        }
    }

    #[test]
    fn pinned_hashes_are_real() {
        for p in [Profile::Quality, Profile::Lite] {
            let m = entry(p, ModelRole::Transcription);
            assert!(m.has_real_hash(), "{} hash must be a pinned LFS OID", p.as_str());
            assert!(m.url.starts_with("https://huggingface.co/"));
            assert!(m.approx_bytes > 0);
        }
    }

    #[test]
    fn profiles_are_genuinely_different_capability_tiers() {
        let q = entry(Profile::Quality, ModelRole::Transcription);
        let l = entry(Profile::Lite, ModelRole::Transcription);
        assert!(q.approx_bytes > l.approx_bytes);
        assert_ne!(q.filename, l.filename);
        assert_ne!(q.sha256, l.sha256);
    }
}
