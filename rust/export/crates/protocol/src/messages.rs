use serde::{Deserialize, Serialize};

use crate::snapshot;

/// Color range for export encoding metadata.
/// sRGB/PC content uses Full range (0-255); broadcast/TV uses Limited (16-235).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorRange {
    /// Full range (0-255), typical for PC/sRGB content
    #[default]
    Full,
    /// Limited/MPEG range (16-235), typical for broadcast/TV
    Limited,
}

pub const PROTOCOL_VERSION: &str = "1.0";
pub const SCHEMA_VERSION: u32 = 1;

// ── Client Messages ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello,
    ExportSubmit(Box<ExportSubmit>),
    ExportCancel { job_id: String },
    // ── Connector (standalone link interface, stable public API) ──────
    ConnectorPackageSubmit(Box<ConnectorPackageSubmit>),
    ConnectorBakeSubmit(Box<ConnectorBakeSubmit>),
}

// ── Runtime Status ───────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RuntimeStatus {
    Ready,
    WarmingUp,
    Busy,
    Degraded { reason: String },
    Unavailable { reason: String },
}

// ── Server Messages ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    HelloOk(HelloOk),
    HelloFailed(HelloFailed),
    ExportAccepted(ExportAccepted),
    ExportRejected(ExportRejected),
    ExportProgress(ExportProgress),
    ExportLog(ExportLog),
    ExportCompleted(ExportCompleted),
    ExportFailed(ExportFailed),
    // Connector responses (stable; reuse Export* shapes where possible)
    ConnectorPackageAccepted(ConnectorPackageAccepted),
    ConnectorPackageCompleted(ConnectorPackageCompleted),
    ConnectorBakeAccepted(ConnectorBakeAccepted),
    ConnectorBakeCompleted(ConnectorBakeCompleted),
}

// ── Handshake ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloOk {
    pub session_id: String,
    pub instance_id: String,
    pub runtime_version: String,
    pub protocol_version: String,
    pub capabilities: Vec<String>,
    pub supported_schemas: Vec<u32>,
    pub status: RuntimeStatus,
    /// Build identity (git short hash + "-dirty" when the tree has changes).
    /// Lets the editor UI prove which binary is actually serving exports —
    /// a stale manually-started runtime is invisible otherwise.
    #[serde(default)]
    pub build_id: String,
    /// Unix epoch seconds when this binary was compiled.
    #[serde(default)]
    pub build_timestamp: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloFailed {
    pub reason: String,
    pub message: String,
    pub required_update: bool,
}

// ── Export ───────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportSubmit {
    pub job_id: String,
    pub schema_version: u32,
    pub project_snapshot: snapshot::ExportSnapshot,
    pub export_settings: ExportSettings,
    /// Enable diagnostic mode for this export job
    #[serde(default)]
    pub diagnostic: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub codec: VideoCodec,
    pub container: Container,
    pub quality: Quality,
    /// Missing on older clients → defaults to `Full` (PC/sRGB content).
    #[serde(default)]
    pub color_range: ColorRange,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum VideoCodec {
    H264,
    H265,
    Vp9,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Mp4,
    Webm,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Low,
    Medium,
    High,
    Ultra,
}

// ── Job States ───────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Preparing,
    Decoding,
    Rendering,
    Readback,
    Encoding,
    Muxing,
    Completed,
}

// ── Responses ────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportAccepted {
    pub job_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportRejected {
    pub job_id: String,
    pub reason: String,
    pub message: String,
    pub recoverable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportProgress {
    pub job_id: String,
    pub state: JobState,
    pub percent: f64,
    pub frame_index: u64,
    pub total_frames: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportLog {
    pub job_id: String,
    pub timestamp: String,
    pub frame: Option<u64>,
    pub stage: String,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Debug,
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportCompleted {
    pub job_id: String,
    pub output_path: String,
    pub download_url: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportFailed {
    pub job_id: String,
    pub error_code: String,
    pub message: String,
    pub recoverable: bool,
}

// ── Connector — Package & Bake (standalone link interface) ─────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorPackageSubmit {
    pub job_id: String,
    pub schema_version: u32,
    /// Connector manifest JSON (authoritative, SHA-256 identities)
    pub manifest: serde_json::Value,
    /// FCP7 XML string (project.xml)
    pub xmeml: String,
    /// SRT string (captions.srt), empty when no captions
    #[serde(default)]
    pub srt: String,
    /// Runtime asset IDs to include in media/ (e.g. "runtime://sha256:abc...")
    #[serde(default)]
    pub asset_ids: Vec<String>,
    /// Desired package root name (sanitized project name + id + date)
    #[serde(default)]
    pub package_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorPackageAccepted {
    pub job_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorPackageCompleted {
    pub job_id: String,
    pub output_path: String,
    pub download_url: String,
    pub file_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorBakeSubmit {
    pub job_id: String,
    pub schema_version: u32,
    /// Pruned ExportSnapshot containing only the BakeGroup's clips
    pub snapshot: crate::snapshot::ExportSnapshot,
    pub bake_settings: BakeSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BakeSettings {
    pub bake_id: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// Window in milliseconds [from, to)
    pub window_ms: [u64; 2],
    pub handles: u32,
    pub alpha: bool,
    #[serde(default)]
    pub codec: BakeCodec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BakeCodec {
    #[default]
    ProRes4444,
    PngSequence,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorBakeAccepted {
    pub job_id: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorBakeCompleted {
    pub job_id: String,
    pub bake_id: String,
    pub output_path: String,
    pub download_url: String,
}

// ── Error Classification ─────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("Recoverable: {0}")]
    Recoverable(String),

    #[error("Asset error: {asset} — {reason}")]
    Asset { asset: String, reason: String },

    #[error("Export error: {0}")]
    Export(String),

    #[error("Fatal: {0}")]
    Fatal(String),

    #[error("Cancelled")]
    Cancelled,
}

impl ExportError {
    pub fn is_recoverable(&self) -> bool {
        matches!(self, ExportError::Recoverable(_))
    }
    pub fn is_user_fixable(&self) -> bool {
        matches!(self, ExportError::Asset { .. })
    }
    pub fn should_retry(&self) -> bool {
        matches!(self, ExportError::Export(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_settings_color_range_defaults_to_full() {
        let settings: ExportSettings = serde_json::from_str(
            r#"{"width":1280,"height":720,"fps":30,
                "codec":"h264","container":"mp4","quality":"high"}"#,
        )
        .unwrap();
        assert_eq!(settings.color_range, ColorRange::Full);
    }
}
