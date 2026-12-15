//! Source Monitor wire DTOs (`octavius_source_*` payloads).
//!
//! Split from `commands/source_monitor.rs` (Octavius line limits). Field
//! names serialize camelCase to match the existing preview DTOs.

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceStreamInfoDto {
    pub index: u32,
    pub kind: String,
    pub codec: String,
    pub channels: Option<u32>,
    pub sample_rate: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    #[serde(rename = "default")]
    pub is_default: Option<bool>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceClockSnapshot {
    pub session_id: String,
    pub position_ms: f64,
    pub rate: f64,
    pub playing: bool,
    pub duration_ms: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceOpenResult {
    pub session_id: Option<String>,
    pub asset_id: String,
    /// "online" | "offline" | "audio-only"
    pub availability: String,
    pub duration_ms: f64,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
    pub generation: u64,
    /// Phase 1b: a source audio session was installed for this asset.
    pub audio_available: bool,
    pub streams: Vec<SourceStreamInfoDto>,
    pub position_ms: f64,
    pub error: Option<String>,
}

/// Project a stored probe JSON value into stream DTOs (best effort: missing
/// or malformed fields map to None/"" — patching reads the same probe on
/// the TS side, so disagreement is impossible by construction).
pub(crate) fn probe_streams(probe: Option<&serde_json::Value>) -> Vec<SourceStreamInfoDto> {
    let Some(streams) = probe.and_then(|p| p.get("streams")).and_then(|s| s.as_array())
    else {
        return Vec::new();
    };
    streams
        .iter()
        .map(|s| SourceStreamInfoDto {
            index: s.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            kind: s.get("kind").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            codec: s
                .get("codec")
                .or_else(|| s.get("codecName"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            channels: s.get("channels").and_then(|v| v.as_u64()).map(|v| v as u32),
            sample_rate: s.get("sampleRate").and_then(|v| v.as_u64()).map(|v| v as u32),
            width: s.get("width").and_then(|v| v.as_u64()).map(|v| v as u32),
            height: s.get("height").and_then(|v| v.as_u64()).map(|v| v as u32),
            is_default: s.get("default").and_then(|v| v.as_bool()),
        })
        .collect()
}
