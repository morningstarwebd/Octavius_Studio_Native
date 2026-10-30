//! Wire types for the capture surface.
//!
//! These are the only capture values that cross the IPC boundary. They are
//! deliberately free of OS handles and process ids: a session id names the
//! temporary capture directory, and everything else is media-shaped data the
//! web UI can render (sources, cursor telemetry, a typed error). The TS twin
//! is `features/editor/bridge/native-recording-client.ts`; both sides are
//! camelCase because Tauri renames command arguments and serde renames fields.

use serde::{Deserialize, Serialize};

/// Capture cadence used when the caller does not ask for one.
pub const DEFAULT_FPS: f64 = 30.0;
/// Lower bound of the accepted frame rate: below this a screen recording is
/// not usable footage.
pub const MIN_FPS: f64 = 5.0;
/// Upper bound: gdigrab cannot sustain more, and a higher request only burns
/// CPU while duplicating frames.
pub const MAX_FPS: f64 = 120.0;
/// Smallest capturable side, in pixels.
pub const MIN_AREA_SIDE: u32 = 2;
/// `BITMAPINFOHEADER.biWidth` is an `i32`; gdigrab refuses anything larger.
pub const MAX_AREA_SIDE: u32 = 32_767;
/// Telemetry ceiling: ~16 ms sampling for 80 minutes. Past this the sampler
/// stops appending and records a warning instead of growing without bound.
pub const MAX_TELEMETRY_SAMPLES: usize = 300_000;

/// A capture rectangle in virtual-screen physical pixels (top-left origin).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl CaptureRect {
    /// Reject a rect gdigrab cannot open, so the failure names the input
    /// instead of arriving as an opaque encoder error.
    pub fn validate(self) -> Result<Self, RecordingError> {
        if self.width < MIN_AREA_SIDE || self.height < MIN_AREA_SIDE {
            return Err(RecordingError::invalid_input(format!(
                "capture area {}x{} is too small (minimum {MIN_AREA_SIDE})",
                self.width, self.height
            )));
        }
        if self.width > MAX_AREA_SIDE || self.height > MAX_AREA_SIDE {
            return Err(RecordingError::invalid_input(format!(
                "capture area {}x{} exceeds the {MAX_AREA_SIDE}px encoder limit",
                self.width, self.height
            )));
        }
        Ok(self)
    }

    /// Map a virtual-screen point into the captured frame, normalized 0..1.
    /// Points outside the frame clamp to its edge — the cursor renderer must
    /// never place a cursor off-canvas.
    pub fn normalize(self, x: i32, y: i32) -> (f64, f64) {
        let cx = (f64::from(x - self.x) / f64::from(self.width)).clamp(0.0, 1.0);
        let cy = (f64::from(y - self.y) / f64::from(self.height)).clamp(0.0, 1.0);
        (cx, cy)
    }
}

/// Clamp a requested frame rate into the supported band.
pub fn clamp_fps(requested: Option<f64>) -> f64 {
    match requested {
        Some(value) if value.is_finite() && value > 0.0 => value.clamp(MIN_FPS, MAX_FPS),
        _ => DEFAULT_FPS,
    }
}

/// What this build can actually do. The UI renders its source picker and its
/// disabled states from this answer, so "unsupported" is a first-class value
/// rather than a button that fails later.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingCapabilities {
    /// `std::env::consts::OS` — "windows", "macos", "linux".
    pub platform: String,
    /// OS screen capture is compiled in and has a working backend.
    pub native_capture: bool,
    /// Source kinds the picker may offer: "display", "window", "area".
    pub source_kinds: Vec<String>,
    pub pause_resume: bool,
    pub cursor_telemetry: bool,
    /// At least one microphone is present on this machine.
    pub microphone: bool,
    /// System-audio (loopback) capture is available. False on Windows without
    /// a loopback device; never guessed.
    pub system_audio: bool,
    pub audio_device_count: usize,
    /// Why native capture is unavailable, when it is.
    pub reason: Option<String>,
}

impl RecordingCapabilities {
    /// The honest answer for every platform this build has no adapter for.
    pub fn unsupported(platform: &str, reason: &str) -> Self {
        Self {
            platform: platform.to_string(),
            native_capture: false,
            source_kinds: Vec::new(),
            pause_resume: false,
            cursor_telemetry: false,
            microphone: false,
            system_audio: false,
            audio_device_count: 0,
            reason: Some(reason.to_string()),
        }
    }
}

/// One selectable capture source. `id` is opaque to the UI and is validated
/// again at start time (a closed window must fail the start, not the capture).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingSource {
    /// "display:0" or "window:0x1a2b".
    pub id: String,
    /// "display" | "window".
    pub kind: String,
    pub title: String,
    /// Process name for window sources, when it can be resolved.
    pub app_name: Option<String>,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Effective DPI scale (1.0 = 96 dpi), from the OS, not inferred.
    pub scale_factor: f64,
    /// Owning display id for window sources.
    pub display_id: Option<String>,
}

/// A start request from the source picker.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartRequest {
    /// A source id from `octavius_recording_sources`, or "area".
    pub source_id: String,
    /// Required when `source_id` is "area"; ignored otherwise.
    #[serde(default)]
    pub area: Option<CaptureRect>,
    #[serde(default)]
    pub fps: Option<f64>,
    /// dshow device name from `octavius_recording_audio_devices`.
    #[serde(default)]
    pub microphone: Option<String>,
    /// Requested, and refused with a typed error when unavailable — never
    /// silently dropped.
    #[serde(default)]
    pub system_audio: Option<bool>,
}

/// One cursor sample. `interaction` uses the schema's enum strings
/// ("move", "click", "double-click", "right-click", "middle-click").
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CursorSample {
    pub time_ms: f64,
    pub cx: f64,
    pub cy: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interaction: Option<String>,
}

/// The capture lifecycle. Mirrors the TS `RecordingPhase` union exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle,
    Requesting,
    Capturing,
    Paused,
    Stopping,
    Completed,
    Cancelled,
    Failed,
}

impl Phase {
    pub const fn as_str(self) -> &'static str {
        match self {
            Phase::Idle => "idle",
            Phase::Requesting => "requesting",
            Phase::Capturing => "capturing",
            Phase::Paused => "paused",
            Phase::Stopping => "stopping",
            Phase::Completed => "completed",
            Phase::Cancelled => "cancelled",
            Phase::Failed => "failed",
        }
    }

    /// A finished session's directory has already been published or removed;
    /// a new start may replace it.
    pub const fn accepts_new_session(self) -> bool {
        matches!(
            self,
            Phase::Idle | Phase::Completed | Phase::Cancelled | Phase::Failed
        )
    }
}

/// Status snapshot; returned by every lifecycle command so the UI never
/// guesses a transition it did not observe.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingStatus {
    pub session_id: Option<String>,
    pub state: Phase,
    pub elapsed_ms: f64,
    pub output_path: Option<String>,
    pub error: Option<String>,
}

/// One paused span on the capture's wall clock, so the clip can show where the
/// user stopped recording. `start_ms`/`end_ms` are milliseconds since the start
/// of the capture (wall time, not media time — media time stands still inside
/// the span).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PauseInterval {
    pub start_ms: f64,
    pub end_ms: f64,
}

/// The completed capture. `output_path` points at the temporary file; ingest
/// copies it into project storage and then calls `discard`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingResult {
    pub session_id: String,
    pub output_path: String,
    pub duration_ms: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub source_kind: String,
    pub source_id: String,
    pub cursor: Vec<CursorSample>,
    /// Paused spans in capture order (empty when never paused).
    pub pause_intervals: Vec<PauseInterval>,
    /// True when an audio track was captured.
    pub audio: bool,
    pub warnings: Vec<String>,
}

/// A session's diagnostics bundle. The encoder log is copied out of the
/// temporary capture directory before that directory is removed, so a failed
/// take can still be reported after its media has been ingested or discarded.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingDiagnostics {
    /// The live session, or the most recent one.
    pub session_id: Option<String>,
    pub state: String,
    pub error: Option<String>,
    pub output_path: Option<String>,
    /// Where the preserved encoder log lives, when one was written.
    pub log_path: Option<String>,
    /// Tail of the encoder log (empty when no log was written).
    pub log: String,
    pub warnings: Vec<String>,
    pub platform: String,
}

/// A typed failure. `code` is stable (`unsupported`, `invalid-state`,
/// `invalid-input`, `source-unavailable`, `ffmpeg-missing`, `capture-failed`,
/// `finalize-failed`); `message` is for humans.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingError {
    pub code: String,
    pub message: String,
}

impl RecordingError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new("unsupported", message)
    }

    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::new("invalid-state", message)
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new("invalid-input", message)
    }

    pub fn source_unavailable(message: impl Into<String>) -> Self {
        Self::new("source-unavailable", message)
    }

    pub fn ffmpeg_missing(message: impl Into<String>) -> Self {
        Self::new("ffmpeg-missing", message)
    }

    pub fn capture_failed(message: impl Into<String>) -> Self {
        Self::new("capture-failed", message)
    }

    pub fn finalize_failed(message: impl Into<String>) -> Self {
        Self::new("finalize-failed", message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rect_normalizes_to_the_captured_frame_and_clamps() {
        let rect = CaptureRect {
            x: 100,
            y: 50,
            width: 200,
            height: 100,
        };
        assert_eq!(rect.normalize(100, 50), (0.0, 0.0));
        assert_eq!(rect.normalize(200, 100), (0.5, 0.5));
        assert_eq!(rect.normalize(300, 150), (1.0, 1.0));
        // Outside the frame — clamped, never a negative coordinate.
        assert_eq!(rect.normalize(0, 0), (0.0, 0.0));
        assert_eq!(rect.normalize(400, 300), (1.0, 1.0));
    }

    #[test]
    fn degenerate_and_oversized_areas_are_rejected() {
        for (width, height) in [(0, 100), (100, 0), (1, 100), (32_768, 100)] {
            let rect = CaptureRect {
                x: 0,
                y: 0,
                width,
                height,
            };
            assert!(rect.validate().is_err(), "{width}x{height} must be rejected");
        }
        assert!(CaptureRect {
            x: -200,
            y: -200,
            width: 640,
            height: 480
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn fps_falls_back_and_clamps() {
        assert_eq!(clamp_fps(None), DEFAULT_FPS);
        assert_eq!(clamp_fps(Some(f64::NAN)), DEFAULT_FPS);
        assert_eq!(clamp_fps(Some(0.0)), DEFAULT_FPS);
        assert_eq!(clamp_fps(Some(1.0)), MIN_FPS);
        assert_eq!(clamp_fps(Some(60.0)), 60.0);
        assert_eq!(clamp_fps(Some(1000.0)), MAX_FPS);
    }

    #[test]
    fn only_finished_phases_accept_a_new_session() {
        assert!(Phase::Idle.accepts_new_session());
        assert!(Phase::Completed.accepts_new_session());
        assert!(Phase::Cancelled.accepts_new_session());
        assert!(Phase::Failed.accepts_new_session());
        assert!(!Phase::Requesting.accepts_new_session());
        assert!(!Phase::Capturing.accepts_new_session());
        assert!(!Phase::Paused.accepts_new_session());
        assert!(!Phase::Stopping.accepts_new_session());
    }
}
