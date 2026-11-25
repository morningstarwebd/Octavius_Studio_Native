//! Model manifest. O-01: URLs are pinned references; SHA-256 values are
//! explicitly marked UNVERIFIED placeholders until release engineering freezes
//! the exact GGUF revisions. The manager fails closed on placeholders.

use serde::{Deserialize, Serialize};

use crate::types::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelRole {
    Transcription,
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
            && self.sha256 != "0".repeat(64)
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
const PLACEHOLDER_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub fn manifest() -> serde_json::Value {
    serde_json::json!({
        "schema_version": SCHEMA_VERSION,
        "profiles": {
            "quality": {
                "display_name": "Quality",
                "engines": [
                    {
                        "role": "transcription", "engine": "whisper.cpp",
                        "model_id": "whisper-large-v3", "quantization": "Q5",
                        "filename": "ggml-large-v3-q5_0.bin", "sha256": PLACEHOLDER_HASH,
                        "url": "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin",
                        "approx_bytes": 1_200_000_000u64, "revision": "main"
                    },
                    {
                        "role": "llm", "engine": "llama.cpp",
                        "model_id": "Qwen3-8B", "quantization": "Q4_K_M",
                        "filename": "Qwen3-8B-Q4_K_M.gguf", "sha256": PLACEHOLDER_HASH,
                        "url": "https://huggingface.co/unsloth/Qwen3-8B-GGUF/resolve/main/Qwen3-8B-Q4_K_M.gguf",
                        "approx_bytes": 5_000_000_000u64, "revision": "main"
                    }
                ],
                "min_ram_gb": 10, "approx_download_bytes": 6_200_000_000u64
            },
            "lite": {
                "display_name": "Lite",
                "engines": [
                    {
                        "role": "transcription", "engine": "whisper.cpp",
                        "model_id": "whisper-large-v3", "quantization": "Q5",
                        "filename": "ggml-large-v3-q5_0.bin", "sha256": PLACEHOLDER_HASH,
                        "url": "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-q5_0.bin",
                        "approx_bytes": 1_200_000_000u64, "revision": "main"
                    },
                    {
                        "role": "llm", "engine": "llama.cpp",
                        "model_id": "Qwen3-1.7B", "quantization": "Q4_K_M",
                        "filename": "Qwen3-1.7B-Q4_K_M.gguf", "sha256": PLACEHOLDER_HASH,
                        "url": "https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/resolve/main/Qwen3-1.7B-Q4_K_M.gguf",
                        "approx_bytes": 1_000_000_000u64, "revision": "main"
                    }
                ],
                "min_ram_gb": 4, "approx_download_bytes": 2_200_000_000u64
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

pub fn entry(profile: Profile, role: ModelRole) -> ModelEntry {
    let v = manifest();
    let key = profile.as_str();
    let entries = v["profiles"][key]["engines"].as_array().expect("manifest engines");
    let found = entries.iter().find(|e| e["role"].as_str() == Some(role.as_str())).expect("role present");
    serde_json::from_value(found.clone()).expect("valid entry")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_has_two_profiles_with_two_engines_each() {
        let v = manifest();
        assert_eq!(v["schema_version"], "1.0.0");
        for p in ["quality", "lite"] {
            assert_eq!(v["profiles"][p]["engines"].as_array().unwrap().len(), 2);
        }
    }

    #[test]
    fn placeholder_hashes_are_never_presented_as_real() {
        assert!(!entry(Profile::Quality, ModelRole::Transcription).has_real_hash());
        assert!(!entry(Profile::Quality, ModelRole::Llm).has_real_hash());
    }
}
