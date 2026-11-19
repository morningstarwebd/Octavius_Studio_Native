//! Screen-recording capture backend (migration plan Phase 4).
//!
//! The native replacement for Electron's capture IPC: source enumeration, a
//! serialized session state machine, ffmpeg-driven encoding to a temporary
//! MP4, cursor telemetry sampled against the captured frame, and pause/resume
//! by segmenting. The result is an ordinary media file — ingestion into
//! project storage and the timeline happens on the TypeScript side through the
//! existing media commands, so this module owns no project state.
//!
//! Licensing: authored from the migration plan's behaviour contract, not
//! copied from the reference implementation.

pub mod ffmpeg;
mod frame;
mod motion_bridge;
mod platform;
pub mod session;
pub mod types;

#[cfg(test)]
mod tests;

pub use session::{
    audio_devices, cancel, capabilities, diagnostics, diagnostics_text, discard, list_sources,
    pause, resume, start, status, stop,
};
pub use types::{
    CaptureRect, CursorSample, Phase, RecordingCapabilities, RecordingDiagnostics, RecordingError,
    RecordingResult, RecordingSource, RecordingStatus, StartRequest,
};
