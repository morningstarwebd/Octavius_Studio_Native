//! The capture session state machine.
//!
//! One process-wide runtime owns at most one session. Every public entry point
//! takes the same lock, so `start`/`pause`/`resume`/`stop`/`cancel` are
//! serialized: a double-clicked Stop returns the already-finished result, a
//! Pause while paused is a no-op, and Cancel is safe from any phase.
//!
//! Time is measured by one [`CaptureClock`] on a monotonic `Instant`, with
//! paused spans subtracted. The cursor sampler reads that same clock, so
//! telemetry timestamps, segment boundaries and the final duration are all on
//! the media's own timeline — never the caller's wall clock.
//!
//! The session's owned state (clock, encoder child, sampler thread) lives in
//! [`capture`]; this module owns the lifecycle and the public commands.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use parking_lot::Mutex;

use super::types::{
    Phase, RecordingCapabilities, RecordingDiagnostics, RecordingError, RecordingResult,
    RecordingSource, RecordingStatus, StartRequest,
};

mod capture;

use capture::{build_session, Session};
pub use capture::{classify_buttons, CaptureClock};

// ─── Public surface ─────────────────────────────────────────────────────────

pub fn capabilities() -> RecordingCapabilities {
    super::platform::capabilities()
}

pub fn list_sources() -> Result<Vec<RecordingSource>, RecordingError> {
    super::platform::list_sources()
}

pub fn audio_devices() -> Vec<String> {
    super::platform::audio_devices()
}

pub fn start(request: StartRequest) -> Result<RecordingStatus, RecordingError> {
    let mut runtime = runtime().lock();
    if !runtime.phase.accepts_new_session() {
        return Err(RecordingError::invalid_state(format!(
            "cannot start a recording while the previous session is {}",
            runtime.phase.as_str()
        )));
    }
    clear_previous_session(&mut runtime);
    runtime.error = None;
    runtime.phase = transition(runtime.phase, SessionEvent::Begin)?;

    match build_session(&request) {
        Ok(session) => {
            let status = RecordingStatus {
                session_id: Some(session.id.clone()),
                state: Phase::Capturing,
                elapsed_ms: 0.0,
                output_path: None,
                error: None,
            };
            runtime.phase = transition(runtime.phase, SessionEvent::Started)?;
            runtime.session = Some(session);
            Ok(status)
        }
        Err(error) => {
            runtime.phase = transition(runtime.phase, SessionEvent::Fail)?;
            runtime.error = Some(error.message.clone());
            runtime.last_session_id = None;
            runtime.last_warnings.clear();
            runtime.last_log = None;
            Err(error)
        }
    }
}

pub fn pause() -> Result<RecordingStatus, RecordingError> {
    let mut runtime = runtime().lock();
    if runtime.phase == Phase::Paused {
        return Ok(status_of(&runtime));
    }
    if runtime.phase != Phase::Capturing {
        return Err(not_capturing(runtime.phase, "pause"));
    }
    let result = match runtime.session.as_mut() {
        Some(session) => session.finish_current(),
        None => Err(RecordingError::invalid_state("no capture session is running")),
    };
    if let Err(error) = result {
        return Err(fail(&mut runtime, error));
    }
    runtime.phase = transition(runtime.phase, SessionEvent::Pause)?;
    if let Some(session) = runtime.session.as_ref() {
        session.clock.pause();
    }
    Ok(status_of(&runtime))
}

pub fn resume() -> Result<RecordingStatus, RecordingError> {
    let mut runtime = runtime().lock();
    if runtime.phase == Phase::Capturing {
        return Ok(status_of(&runtime));
    }
    if runtime.phase != Phase::Paused {
        return Err(not_capturing(runtime.phase, "resume"));
    }
    let result = match runtime.session.as_mut() {
        Some(session) => session.spawn_segment(),
        None => Err(RecordingError::invalid_state("no capture session is paused")),
    };
    if let Err(error) = result {
        return Err(fail(&mut runtime, error));
    }
    runtime.phase = transition(runtime.phase, SessionEvent::Resume)?;
    if let Some(session) = runtime.session.as_ref() {
        session.clock.resume();
    }
    Ok(status_of(&runtime))
}

pub fn stop() -> Result<RecordingResult, RecordingError> {
    let mut runtime = runtime().lock();
    if runtime.phase == Phase::Completed {
        if let Some(result) = runtime.last_result.clone() {
            return Ok(result);
        }
    }
    if runtime.phase != Phase::Capturing && runtime.phase != Phase::Paused {
        return Err(not_capturing(runtime.phase, "stop"));
    }
    let Some(mut session) = runtime.session.take() else {
        return Err(RecordingError::invalid_state("no capture session is running"));
    };
    runtime.phase = match transition(runtime.phase, SessionEvent::Stop) {
        Ok(phase) => phase,
        Err(error) => {
            runtime.session = Some(session);
            return Err(error);
        }
    };

    session.stop_sampler();
    let finalized = session.finalize();
    match finalized {
        Ok((output_path, duration_ms)) => {
            let result = RecordingResult {
                session_id: session.id.clone(),
                output_path: output_path.display().to_string(),
                duration_ms,
                width: session.source.rect.width,
                height: session.source.rect.height,
                fps: session.fps,
                source_kind: session.source.kind.clone(),
                source_id: session.source.id.clone(),
                cursor: session.telemetry.lock().clone(),
                pause_intervals: session.clock.intervals(),
                audio: session.audio_device.is_some(),
                warnings: session.warnings.lock().clone(),
            };
            // Publish the diagnostics before ingest may `discard` the capture
            // directory; the copy outlives the media it describes.
            runtime.last_session_id = Some(result.session_id.clone());
            runtime.last_warnings = result.warnings.clone();
            runtime.last_log = session.preserve_log();
            runtime.phase = transition(runtime.phase, SessionEvent::Complete)?;
            runtime.last_result = Some(result.clone());
            Ok(result)
        }
        Err(error) => {
            runtime.last_session_id = Some(session.id.clone());
            runtime.last_warnings = session.warnings.lock().clone();
            runtime.last_log = session.preserve_log();
            session.abort();
            Err(fail(&mut runtime, error))
        }
    }
}

/// Idempotent. Always answers with a status; a cancel from idle is a no-op.
pub fn cancel() -> RecordingStatus {
    let mut runtime = runtime().lock();
    if let Some(mut session) = runtime.session.take() {
        runtime.last_session_id = Some(session.id.clone());
        runtime.last_warnings = session.warnings.lock().clone();
        runtime.last_log = session.preserve_log();
        session.abort();
    }
    runtime.error = None;
    if runtime.phase != Phase::Idle {
        runtime.phase = Phase::Cancelled;
    }
    status_of(&runtime)
}

pub fn status() -> RecordingStatus {
    status_of(&runtime().lock())
}

/// The live or most recent session's diagnostics, including the retained
/// encoder log. Typed as an error when no session has run yet, so the UI can
/// disable an action that would produce an empty report.
pub fn diagnostics() -> Result<RecordingDiagnostics, RecordingError> {
    let runtime = runtime().lock();
    let live = runtime.session.as_ref();
    let session_id = live
        .map(|session| session.id.clone())
        .or_else(|| runtime.last_session_id.clone());
    if session_id.is_none() && runtime.error.is_none() {
        return Err(RecordingError::invalid_state(
            "no recording session has run since the app started",
        ));
    }
    let warnings = match live {
        Some(session) => session.warnings.lock().clone(),
        None => runtime.last_warnings.clone(),
    };
    // A preserved copy survives ingest's `discard`; a live session's log has
    // not been copied yet.
    let log_path = runtime
        .last_log
        .clone()
        .or_else(|| live.map(|session| session.log_path().to_path_buf()));
    let log = log_path
        .as_deref()
        .and_then(super::ffmpeg::log_tail)
        .unwrap_or_default();
    Ok(RecordingDiagnostics {
        session_id,
        state: runtime.phase.as_str().to_string(),
        error: runtime.error.clone(),
        output_path: runtime
            .last_result
            .as_ref()
            .map(|result| result.output_path.clone()),
        log_path: log_path.map(|path| path.display().to_string()),
        log,
        warnings,
        platform: super::platform::capabilities().platform,
    })
}

/// The report written by the save-diagnostics command. Plain text on purpose:
/// it can be attached to a bug report without a reader.
pub fn diagnostics_text(diagnostics: &RecordingDiagnostics) -> String {
    let mut out = String::new();
    out.push_str("Octavius screen-recording diagnostics\n");
    out.push_str(&format!("platform: {}\n", diagnostics.platform));
    out.push_str(&format!(
        "session: {}\n",
        diagnostics.session_id.as_deref().unwrap_or("none")
    ));
    out.push_str(&format!("state: {}\n", diagnostics.state));
    out.push_str(&format!(
        "error: {}\n",
        diagnostics.error.as_deref().unwrap_or("none")
    ));
    out.push_str(&format!(
        "output: {}\n",
        diagnostics.output_path.as_deref().unwrap_or("none")
    ));
    out.push_str(&format!(
        "log: {}\n",
        diagnostics.log_path.as_deref().unwrap_or("none")
    ));
    out.push_str("\nwarnings:\n");
    if diagnostics.warnings.is_empty() {
        out.push_str("  none\n");
    } else {
        for warning in &diagnostics.warnings {
            out.push_str(&format!("  - {warning}\n"));
        }
    }
    out.push_str("\nffmpeg log:\n");
    if diagnostics.log.trim().is_empty() {
        out.push_str("  (empty)\n");
    } else {
        out.push_str(&diagnostics.log);
        if !diagnostics.log.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// Delete a finished session's temporary directory once its media has been
/// imported. Only the most recent session can be discarded, and only if its
/// directory is inside the capture root — this can never delete anything else.
pub fn discard(session_id: &str) -> bool {
    let mut runtime = runtime().lock();
    if runtime.last_result.as_ref().map(|r| r.session_id.as_str()) != Some(session_id) {
        return false;
    }
    let Some(result) = runtime.last_result.take() else {
        return false;
    };
    let Some(dir) = Path::new(&result.output_path).parent() else {
        return false;
    };
    if !is_owned_dir(dir) {
        return false;
    }
    let _ = std::fs::remove_dir_all(dir);
    true
}

// ─── State machine ──────────────────────────────────────────────────────────

/// Inputs that move the lifecycle. `Begin`/`Started` cover the picker→encoder
/// handoff, so `requesting` is observable (the source is being re-validated
/// and ffmpeg spawned) rather than a transient skipped by the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    Begin,
    Started,
    Pause,
    Resume,
    Stop,
    Complete,
    Fail,
    Cancel,
}

/// The one transition table. Anything not listed is illegal.
pub fn next_phase(phase: Phase, event: SessionEvent) -> Option<Phase> {
    use Phase::*;
    use SessionEvent::*;
    match (phase, event) {
        (Idle, Begin) => Some(Requesting),
        (Requesting, Started) => Some(Capturing),
        (Requesting, Fail) => Some(Failed),
        (Requesting, Cancel) => Some(Cancelled),
        (Capturing, Pause) => Some(Paused),
        (Capturing, Stop) => Some(Stopping),
        (Paused, Resume) => Some(Capturing),
        (Paused, Stop) => Some(Stopping),
        (Stopping, Complete) => Some(Completed),
        (Stopping, Cancel) => Some(Cancelled),
        (Capturing, Fail) | (Paused, Fail) | (Stopping, Fail) => Some(Failed),
        (Idle, Cancel) => Some(Idle),
        (Completed, Cancel) | (Cancelled, Cancel) | (Failed, Cancel) => Some(Cancelled),
        _ => None,
    }
}

fn transition(phase: Phase, event: SessionEvent) -> Result<Phase, RecordingError> {
    next_phase(phase, event).ok_or_else(|| {
        RecordingError::invalid_state(format!(
            "cannot apply {event:?} while the recording is {}",
            phase.as_str()
        ))
    })
}

fn not_capturing(phase: Phase, action: &str) -> RecordingError {
    RecordingError::invalid_state(format!(
        "cannot {action} while the recording is {}",
        phase.as_str()
    ))
}

/// Mark the runtime failed, release the session, and hand the error back so
/// callers can `return Err(fail(..))` without losing the specific message.
fn fail(runtime: &mut Runtime, error: RecordingError) -> RecordingError {
    runtime.phase = Phase::Failed;
    runtime.error = Some(error.message.clone());
    if let Some(mut session) = runtime.session.take() {
        session.abort();
    }
    error
}

// ─── Runtime ────────────────────────────────────────────────────────────────

struct Runtime {
    phase: Phase,
    session: Option<Session>,
    error: Option<String>,
    last_result: Option<RecordingResult>,
    /// The most recent session's id/warnings, kept after `last_result` is
    /// cleared by `discard`, so diagnostics can still describe it.
    last_session_id: Option<String>,
    last_warnings: Vec<String>,
    /// The encoder log copy that outlives the capture directory.
    last_log: Option<PathBuf>,
}

fn runtime() -> &'static Mutex<Runtime> {
    static RUNTIME: OnceLock<Mutex<Runtime>> = OnceLock::new();
    RUNTIME.get_or_init(|| {
        Mutex::new(Runtime {
            phase: Phase::Idle,
            session: None,
            error: None,
            last_result: None,
            last_session_id: None,
            last_warnings: Vec::new(),
            last_log: None,
        })
    })
}

fn status_of(runtime: &Runtime) -> RecordingStatus {
    RecordingStatus {
        session_id: runtime.session.as_ref().map(|session| session.id.clone()),
        state: runtime.phase,
        elapsed_ms: runtime
            .session
            .as_ref()
            .map(|session| session.clock.elapsed().as_secs_f64() * 1000.0)
            .unwrap_or(0.0),
        output_path: runtime
            .last_result
            .as_ref()
            .map(|result| result.output_path.clone()),
        error: runtime.error.clone(),
    }
}

/// Remove a finished session's temporary files when a new recording starts.
/// The UI discards explicitly after ingest; this only collects leftovers from
/// a session the UI abandoned.
fn clear_previous_session(runtime: &mut Runtime) {
    if let Some(mut session) = runtime.session.take() {
        session.abort();
    }
    if let Some(previous) = runtime.last_result.take() {
        if let Some(dir) = Path::new(&previous.output_path).parent() {
            if is_owned_dir(dir) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
    runtime.last_session_id = None;
    runtime.last_warnings.clear();
    runtime.last_log = None;
    // Only the most recent report is kept; a new take starts a new one.
    let _ = std::fs::remove_dir_all(diagnostics_root());
}

/// The capture root: `<os temp>/octavius-recordings`.
fn capture_root() -> PathBuf {
    std::env::temp_dir().join("octavius-recordings")
}

/// Encoder-log copies live beside (not inside) the session directories, so
/// removing a session's media never removes its diagnostics.
fn diagnostics_root() -> PathBuf {
    capture_root().join("diagnostics")
}

fn diagnostics_log_path(session_id: &str) -> PathBuf {
    diagnostics_root().join(format!("{session_id}.log"))
}

fn is_owned_dir(dir: &Path) -> bool {
    let root = capture_root();
    dir.starts_with(&root) && dir != root
}
