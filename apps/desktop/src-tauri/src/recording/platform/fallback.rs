//! Every platform this build has no capture adapter for.
//!
//! The feature-detect contract from the migration plan: an unsupported
//! platform reports `native_capture: false` with a reason, and every command
//! that would need it returns a typed `unsupported` error. Nothing silently
//! degrades to a different capture path — the browser fallback is a separate,
//! explicit decision that has not been made.

use super::super::types::{RecordingCapabilities, RecordingError, RecordingSource};
use super::Buttons;

pub fn capabilities() -> RecordingCapabilities {
    super::unsupported_capabilities(
        "native screen capture is implemented for Windows only in this build; \
         macOS and Linux adapters are not present, so no capture command will run",
    )
}

pub fn list_sources() -> Result<Vec<RecordingSource>, RecordingError> {
    super::no_sources()
}

pub fn cursor_sample(_rect: super::super::types::CaptureRect) -> Option<(f64, f64)> {
    None
}

pub fn poll_buttons() -> Buttons {
    Buttons::default()
}

pub fn audio_devices() -> Vec<String> {
    Vec::new()
}
