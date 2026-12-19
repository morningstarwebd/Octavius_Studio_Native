use serde::{Deserialize, Serialize};

use crate::rendering_profile::RenderingProfile;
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
    Hello {
        /// Optional shared secret. Backward compatible: an older client that
        /// sends `{"type":"hello"}` is deserialized with `token: None`.
        #[serde(default)]
        token: Option<String>,
    },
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
    /// Legacy integer frame rate, kept for older clients. NOT authoritative
    /// when `fps_num`/`fps_den` are set: 23.976 fps must travel as
    /// 24000/1001, never rounded to 24 (EA-02).
    pub fps: u32,
    /// Exact rational frame-rate numerator. `0` (or a zero denominator)
    /// means "unset — derive from the legacy integer `fps`".
    #[serde(default)]
    pub fps_num: u32,
    /// Exact rational frame-rate denominator. See `fps_num`.
    #[serde(default)]
    pub fps_den: u32,
    pub codec: VideoCodec,
    pub container: Container,
    pub quality: Quality,
    /// Missing on older clients -> defaults to `Full` (PC/sRGB content).
    #[serde(default)]
    pub color_range: ColorRange,
    /// Audio codec. `None` on older clients, which means "let the container
    /// choose" — that keeps every pre-existing client on the behaviour it had
    /// rather than silently changing its audio.
    #[serde(default)]
    pub audio: AudioCodec,
    /// Authoritative rendering profile for this export. Missing on older
    /// clients -> `Rgba8Fast`, the historical RGBA8 behaviour.
    #[serde(default)]
    pub rendering_profile: RenderingProfile,
}

/// The format an older client gets when it says nothing.
///
/// Every field has a documented default, so this is "the behaviour that used to
/// be hardcoded": H.264 in MP4 with AAC at high quality. Call sites constructing
/// an `ExportSettings` should use `..Default::default()` rather than naming
/// every field, so that adding a format option later does not break them.
impl Default for ExportSettings {
    fn default() -> Self {
        ExportSettings {
            width: 0,
            height: 0,
            fps: 30,
            fps_num: 30,
            fps_den: 1,
            codec: VideoCodec::H264,
            container: Container::Mp4,
            quality: Quality::High,
            color_range: ColorRange::Full,
            audio: AudioCodec::Unknown,
            rendering_profile: RenderingProfile::Rgba8Fast,
        }
    }
}

/// Greatest common divisor (Euclid), for canonicalizing frame rates.
pub fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let t = b;
        b = a % b;
        a = t;
    }
    if a == 0 { 1 } else { a }
}

/// Canonical `(num, den)` for a rational frame rate: reduced to lowest
/// terms, both positive. Invalid input falls back to the legacy 30/1.
pub fn canonical_frame_rate(num: u32, den: u32) -> (u32, u32) {
    if num == 0 || den == 0 {
        return (30, 1);
    }
    let g = gcd_u32(num, den);
    (num / g, den / g)
}

/// Exact rational frame rate for a floating-point FPS value (EA-02).
///
/// Standard broadcast rates snap to their exact rationals (23.976 → 24000/1001,
/// 29.97 → 30000/1001, 59.94 → 60000/1001); anything else becomes a
/// gcd-reduced millihertz rational (e.g. 25.5 → 51/2). The float is only an
/// input convenience at legacy boundaries — downstream timing uses the
/// returned pair. Non-finite/non-positive input falls back to the unified
/// 30/1 (Phase 4 D7: one invalid-rate fallback across export derivations;
/// mirrors `canonical_frame_rate`).
pub fn rational_from_f64(fps: f64) -> (u32, u32) {
    if !fps.is_finite() || fps <= 0.0 {
        return (30, 1);
    }
    const PRESETS: [(f64, u32, u32); 12] = [
        (24.0, 24, 1),
        (25.0, 25, 1),
        (25.5, 51, 2),
        (30.0, 30, 1),
        (48.0, 48, 1),
        (50.0, 50, 1),
        (60.0, 60, 1),
        (120.0, 120, 1),
        (23.976, 24000, 1001),
        (29.97, 30000, 1001),
        (59.94, 60000, 1001),
        (23.98, 24000, 1001),
    ];
    for &(preset_fps, num, den) in &PRESETS {
        if (preset_fps - fps).abs() < 0.0005 || ((num as f64 / den as f64) - fps).abs() < 1e-6 {
            return (num, den);
        }
    }
    let scaled = (fps * 1000.0).round();
    if !(scaled >= 1.0 && scaled <= u32::MAX as f64) {
        return (30, 1);
    }
    canonical_frame_rate(scaled as u32, 1000)
}

impl ExportSettings {
    /// The authoritative exact frame rate `(num, den)`, canonicalized.
    /// Uses the rational pair when set; otherwise the legacy integer `fps`
    /// as `(fps, 1)` — so pre-EA-02 clients keep their exact behaviour.
    pub fn frame_rate_rational(&self) -> (u32, u32) {
        if self.fps_num > 0 && self.fps_den > 0 {
            canonical_frame_rate(self.fps_num, self.fps_den)
        } else {
            (self.fps.max(1), 1)
        }
    }
}

/// Video codec to encode with.
///
/// Every variant here is real and every one has an ffmpeg encoder, but they are
/// NOT interchangeable: a codec only fits certain containers (ProRes only fits
/// MOV, DNx only fits MOV/MXF, VP9 only fits WebM/Matroska) and each implies a
/// pixel format. [`crate::messages`] deliberately does not encode those rules —
/// see `ner_muxer::profiles`, which owns the matching table and validates a
/// pairing before any process is spawned.
///
/// `Unknown` is the "older client" fallback: a client that does not know a codec
/// sends a name this enum does not have, and the whole request is refused rather
/// than silently downgraded to H.264.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoCodec {
    // ── Distribution / web ──
    H264,
    H265,
    Av1,
    Vp9,
    Vp8,

    // ── Apple ProRes (MOV only; 4444 and RAW carry alpha) ──
    Prores422,
    Prores422Lt,
    Prores422Hq,
    Prores4444,
    Prores4444Xq,
    ProresRaw,

    // ── Avid DNx (MOV and MXF only) ──
    DnxHd,
    DnxHr,
    DnxHrLb,

    // ── Broadcast / legacy ──
    Mpeg2,
    Mpeg4,
    Jpeg2000,
    Cineform,
    Huffyuv,
    Utvideo,
    Uncompressed,

    // ── Image-sequence outputs: one picture per frame, not a stream ──
    Png,
    Exr,
    Dpx,
    Jpeg,
    Targa,

    /// A codec this build does not know. Refused, never guessed.
    #[serde(other)]
    Unknown,
}

impl Default for VideoCodec {
    fn default() -> Self {
        VideoCodec::H264
    }
}

/// Output container.
///
/// The `*Sequence` variants are not containers at all: they produce a directory
/// of numbered image files, which is how professional NLEs exchange intermediate
/// and lossless work. They carry no audio, which is why they are modelled here
/// rather than as a separate output kind — the user picks them from the same
/// place, and the distinction is enforced in `ner_muxer::profiles`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Container {
    Mp4,
    Mov,
    Mxf,
    Mkv,
    Avi,
    Webm,
    Flv,
    MpegTs,
    Ogg,
    Mpeg2,

    PngSequence,
    ExrSequence,
    DpxSequence,
    JpegSequence,
    TargaSequence,

    /// A container this build does not know. Refused, never guessed.
    #[serde(other)]
    Unknown,
}

impl Default for Container {
    fn default() -> Self {
        Container::Mp4
    }
}

impl Container {
    /// Whether this output is a directory of pictures rather than one file.
    ///
    /// Image sequences carry no audio and have no fast-start/metadata story, so
    /// every audio and colour-metadata decision in `profiles` keys off this.
    pub fn is_sequence(self) -> bool {
        matches!(
            self,
            Container::PngSequence
                | Container::ExrSequence
                | Container::DpxSequence
                | Container::JpegSequence
                | Container::TargaSequence
        )
    }
}

/// Audio codec to encode with.
///
/// The container usually decides this — WebM will not take AAC, MP4 will not
/// take Opus — so `profiles` supplies a default per container and only lets the
/// caller override with a legal pairing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCodec {
    /// Explicitly no audio track. Distinct from "not specified".
    None,
    Aac,
    Mp3,
    /// Linear PCM. `pcm_s16le` at 16-bit, `pcm_s24le` at 24-bit.
    Pcm,
    Flac,
    Opus,
    Vorbis,
    Ac3,
    Eac3,
    Alac,

    /// An audio codec this build does not know. Refused, never guessed.
    #[serde(other)]
    Unknown,
}

impl Default for AudioCodec {
    fn default() -> Self {
        // Resolved against the chosen container by `profiles`.
        AudioCodec::Aac
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Legacy integer fps; see `ExportSettings.fps` (EA-02).
    pub fps: u32,
    /// Exact rational rate numerator; 0 = unset, derive from `fps`.
    #[serde(default)]
    pub fps_num: u32,
    /// Exact rational rate denominator; 0 = unset, derive from `fps`.
    #[serde(default)]
    pub fps_den: u32,
    /// Window in milliseconds [from, to)
    pub window_ms: [u64; 2],
    pub handles: u32,
    pub alpha: bool,
    #[serde(default)]
    pub codec: BakeCodec,
    /// Working precision for this bake. Older clients omit it and keep the
    /// historical RGBA8 fast profile.
    #[serde(default)]
    pub rendering_profile: RenderingProfile,
}

impl BakeSettings {
    /// Authoritative exact frame rate `(num, den)` (EA-02), canonicalized;
    /// falls back to the legacy integer `fps` as `(fps, 1)`.
    pub fn frame_rate_rational(&self) -> (u32, u32) {
        if self.fps_num > 0 && self.fps_den > 0 {
            canonical_frame_rate(self.fps_num, self.fps_den)
        } else {
            (self.fps.max(1), 1)
        }
    }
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

    #[test]
    fn rational_from_f64_snaps_standard_rates_exactly_ea02() {
        assert_eq!(rational_from_f64(24000.0 / 1001.0), (24000, 1001));
        assert_eq!(rational_from_f64(30000.0 / 1001.0), (30000, 1001));
        assert_eq!(rational_from_f64(60000.0 / 1001.0), (60000, 1001));
        assert_eq!(rational_from_f64(23.976), (24000, 1001));
        assert_eq!(rational_from_f64(29.97), (30000, 1001));
        assert_eq!(rational_from_f64(59.94), (60000, 1001));
        assert_eq!(rational_from_f64(24.0), (24, 1));
        assert_eq!(rational_from_f64(30.0), (30, 1));
        assert_eq!(rational_from_f64(25.5), (51, 2));
    }

    #[test]
    fn rational_from_f64_invalid_falls_back_to_30_unified_d7() {
        // Phase 4 D7: one invalid-rate fallback across export derivations.
        assert_eq!(rational_from_f64(0.0), (30, 1));
        assert_eq!(rational_from_f64(-5.0), (30, 1));
        assert_eq!(rational_from_f64(f64::NAN), (30, 1));
        assert_eq!(rational_from_f64(f64::INFINITY), (30, 1));
    }

    #[test]
    fn rational_pair_wins_over_legacy_integer_fps_ea02() {
        let mut settings = ExportSettings::default();
        settings.fps = 24; // legacy rounded value a pre-EA-02 client would send
        settings.fps_num = 24000;
        settings.fps_den = 1001;
        assert_eq!(settings.frame_rate_rational(), (24000, 1001));
        // Unset pair derives from the integer (existing clients unchanged).
        let legacy = ExportSettings { fps_num: 0, fps_den: 0, ..ExportSettings::default() };
        assert_eq!(legacy.frame_rate_rational(), (30, 1));
        // Non-canonical pairs reduce.
        let unreduced = ExportSettings { fps: 30, fps_num: 30000, fps_den: 1000, ..ExportSettings::default() };
        assert_eq!(unreduced.frame_rate_rational(), (30, 1));
    }
}
