//! Domain module: recording.rs — the screen-capture IPC surface.
//!
//! Thin wrappers over `crate::recording`: every command maps one intent to one
//! session call and emits the resulting status event. No capture logic lives
//! here, so the surface stays readable and the state machine stays testable
//! without Tauri.
//!
//! Every lifecycle command answers with a status (or the typed error) so the
//! UI never infers a transition it did not observe. Encoding and finalization
//! block on child processes, so those calls hop to the blocking pool instead
//! of stalling the async runtime.

use crate::recording::{
    self, RecordingCapabilities, RecordingDiagnostics, RecordingError, RecordingResult,
    RecordingSource, RecordingStatus, StartRequest,
};

/// Broadcast a status change to any listening window. A failed emit means no
/// listener is attached, which is not an error: the caller still gets the
/// status as the command's return value.
fn emit_status(app: &tauri::AppHandle, status: &RecordingStatus) {
    use tauri::Emitter;
    let _ = app.emit("octavius://recording-state", status);
}

/// What this build can capture, and why not when it cannot.
#[tauri::command]
pub(crate) fn octavius_recording_capabilities() -> RecordingCapabilities {
    recording::capabilities()
}

/// Displays and windows the picker may offer.
#[tauri::command]
pub(crate) fn octavius_recording_sources() -> Result<Vec<RecordingSource>, RecordingError> {
    recording::list_sources()
}

/// Microphone device names accepted by `octavius_recording_start`.
#[tauri::command]
pub(crate) fn octavius_recording_audio_devices() -> Vec<String> {
    recording::audio_devices()
}

#[tauri::command]
pub(crate) async fn octavius_recording_start(
    app: tauri::AppHandle,
    request: StartRequest,
) -> Result<RecordingStatus, RecordingError> {
    let status = tauri::async_runtime::spawn_blocking(move || recording::start(request))
        .await
        .map_err(|error| RecordingError::capture_failed(format!("start task: {error}")))??;
    emit_status(&app, &status);
    Ok(status)
}

#[tauri::command]
pub(crate) async fn octavius_recording_pause(
    app: tauri::AppHandle,
) -> Result<RecordingStatus, RecordingError> {
    let status = tauri::async_runtime::spawn_blocking(recording::pause)
        .await
        .map_err(|error| RecordingError::capture_failed(format!("pause task: {error}")))??;
    emit_status(&app, &status);
    Ok(status)
}

#[tauri::command]
pub(crate) async fn octavius_recording_resume(
    app: tauri::AppHandle,
) -> Result<RecordingStatus, RecordingError> {
    let status = tauri::async_runtime::spawn_blocking(recording::resume)
        .await
        .map_err(|error| RecordingError::capture_failed(format!("resume task: {error}")))??;
    emit_status(&app, &status);
    Ok(status)
}

#[tauri::command]
pub(crate) async fn octavius_recording_stop(
    app: tauri::AppHandle,
) -> Result<RecordingResult, RecordingError> {
    let result = tauri::async_runtime::spawn_blocking(recording::stop)
        .await
        .map_err(|error| RecordingError::capture_failed(format!("stop task: {error}")))??;
    emit_status(&app, &recording::status());
    Ok(result)
}

#[tauri::command]
pub(crate) async fn octavius_recording_cancel(
    app: tauri::AppHandle,
) -> Result<RecordingStatus, RecordingError> {
    let status = tauri::async_runtime::spawn_blocking(recording::cancel)
        .await
        .map_err(|error| RecordingError::capture_failed(format!("cancel task: {error}")))?;
    emit_status(&app, &status);
    Ok(status)
}

#[tauri::command]
pub(crate) fn octavius_recording_status() -> RecordingStatus {
    recording::status()
}

/// Delete the temporary capture directory after its media has been imported.
/// Returns false for an unknown or already-discarded session.
#[tauri::command]
pub(crate) fn octavius_recording_discard(session_id: String) -> bool {
    recording::discard(&session_id)
}

/// The live or most recent session's diagnostics, including the retained
/// encoder log. Rejected with `invalid-state` before any session has run.
#[tauri::command]
pub(crate) fn octavius_recording_diagnostics() -> Result<RecordingDiagnostics, RecordingError> {
    recording::diagnostics()
}

/// Write the diagnostics report to a user-chosen file. `Ok(None)` means the
/// save dialog was cancelled; the report is never written silently.
#[tauri::command]
pub(crate) fn octavius_recording_save_diagnostics() -> Result<Option<String>, RecordingError> {
    let diagnostics = recording::diagnostics()?;
    let Some(path) = rfd::FileDialog::new()
        .set_title("Save recording diagnostics")
        .set_file_name("octavius-recording-diagnostics.txt")
        .add_filter("Text", &["txt", "log"])
        .save_file()
    else {
        return Ok(None);
    };
    std::fs::write(&path, recording::diagnostics_text(&diagnostics)).map_err(|error| {
        RecordingError::capture_failed(format!("write diagnostics {}: {error}", path.display()))
    })?;
    Ok(Some(path.display().to_string()))
}
