//! Domain module: audio.rs

use crate::*;
use super::super::*;

// ---------------------------------------------------------------------------
// Native audio sink ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â Phase 10.
//
// The device sink (`CpalSink`, behind the `audio-device` feature) renders the
// whole project's mixed PCM once via `ner_audio::AudioMixer` and streams it
// through cpal in real time. Device ownership + wall-clock A/V sync are the
// deferred manual verification gate (real hardware); all headless-relevant
// logic (render length, seek math, volume scaling, end-of-buffer silence) is
// unit-tested in the crate. These commands are the UI seam; the sink is a
// `NullSink` (silent) when the feature is off, so the build stays headless-safe.
// ---------------------------------------------------------------------------

/// Render + load the current project's mixed audio into the sink.
///
/// `assets_dir` is the base the mixer resolves clip `src` filenames against.
///
/// SOURCE RESOLUTION: the mixer joins `src` against `assets_dir`
/// (`Path::join`), which only works for a plain path. A clip whose `src` is a
/// Tauri asset-protocol URL ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â what the shell writes so the webview can load it
/// ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â would silently fail to resolve and the clip would play silent. So every
/// `src` is first put through the SAME resolver the preview providers use
/// (`octavius_media::resolve_media_source`) and rewritten to an absolute path.
/// One interpretation of `details.src` for both consumers, which is the only
/// way "renders but is silent" cannot happen.
///
/// Best-effort: on any error the sink stays silent and playback continues
/// without audio.
// THE MIX RENDER MUST NOT RUN ON THE TAURI MAIN THREAD.
//
// A SYNC `#[tauri::command]` runs ON THE MAIN THREAD (an `async fn` command is
// spawned onto the async runtime instead — `tauri::ipc` calls
// `crate::async_runtime::spawn` for it). That matters here because:
//
//   1. `load()` renders the WHOLE PROJECT's audio into one PCM buffer before
//      any sample can be played. For the captured 18.22 s project that is
//      1 748 944 samples and ~2.6 s of CPU.
//   2. The preview delivers pixels through `with_webview`, which (wry 0.55.1,
//      `dispatch_handler`) POSTS a message to the HOST WINDOW and runs the
//      closure on that window's thread — the Tauri main thread. If the main
//      thread is busy, the closure never runs, the sink's 100 ms
//      `SHARED_POST_TIMEOUT` expires, and the frame falls back to PNG.
//   3. So a synchronous audio load STARVES THE PRESENTATION PATH: the
//      captured session shows exactly that — "shared-buffer post failed; using
//      PNG fallback ... error=shared presentation post timed out" landing
//      INSIDE the audio-load window (play armed 17:07:59.010, mix completed
//      17:08:01.625, post timed out 17:07:59.887).
//
// The fix is to take the render off the main thread. The wire shape is
// unchanged (same command name, same argument), so the TS contract tests and
// the bridge-wiring gate are unaffected.
#[tauri::command]
pub(crate) async fn octavius_audio_load(state: State<'_, AppState>, assets_dir: String) -> Result<(), String> {
    // Phase 0: the live caller
    // passes "" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and "" now means the active project's asset directory, not
    // the process working directory. Audio and preview resolve against the
    // same base, which is the only way "renders but is silent" stays closed.
    let dir = if assets_dir.is_empty() {
        state.sync_project_assets()?
    } else {
        PathBuf::from(&assets_dir)
    };
    let mut project = {
        let s = state.store.lock();
        s.project.clone()
    };
    // Resolve every clip's media to a REAL FILE through the shared native
    // resolver, and record what happened per clip.
    //
    // The bug this closes: the shell writes a Tauri asset-protocol URL into
    // `details.src` so the *webview* can load it. A browser URL is not something
    // a native mixer can open, and when the asset protocol refuses the request
    // (403 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â scope or token) the URL decodes to nothing at all. The old code
    // left the URL in place, the mixer joined it against the assets dir, opened
    // nothing, and produced a zero-length PCM buffer ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â silence, with no error
    // anywhere. `resolve_clip_media` prefers the clip's own `nativePath`, then
    // the src round trip, then the stored file NAME inside the assets dir, so a
    // native reader never depends on the browser's asset authorization.
    // Pass 1 (immutable): resolve every media clip's media to a REAL FILE,
    // PROJECT-SCOPED. The resolution needs `&project`; the rewrite below
    // needs `&mut project`, so the two cannot be the same pass.
    //
    // `resolve_clip_media` resolves by PATH: it prefers the clip's own
    // `nativePath` and accepts any absolute path. A clip whose stored path
    // points into ANOTHER project's assets directory was therefore opened by
    // the mixer while the preview and the waveform refused it — the same
    // clip, two truths, and the audio that played was not the audio on
    // screen.
    //
    // `resolve_clip_asset_in_project` resolves by ASSET IDENTITY when the
    // clip has one (the record must be registered in THIS project) and
    // otherwise requires the path to be CONTAINED in this project's assets
    // directory.
    let mut resolved_sources: Vec<(String, Result<PathBuf, String>)> = Vec::new();
    for clip in project.clips.values() {
        // Only media clips carry a file reference; text/shape clips do not
        // and must not be reported as failures.
        let is_media = matches!(
            clip.clip_type,
            ClipType::Video | ClipType::Audio | ClipType::Image
        );
        if !is_media {
            continue;
        }
        let outcome = media_providers::resolve_clip_asset_in_project(&project, clip, &dir)
            .map_err(|e| e.to_string());
        resolved_sources.push((clip.id.clone(), outcome));
    }

    // Pass 2 (mutable): apply the resolved paths and record what happened.
    let mut report: Vec<AudioSourceReport> = Vec::new();
    for (clip_id, outcome) in resolved_sources {
        let Some(clip) = project.clips.get_mut(&clip_id) else {
            continue;
        };
        match outcome {
            Ok(path) => {
                let rewritten = path.to_string_lossy().into_owned();
                if let Some(obj) = clip.details.as_object_mut() {
                    obj.insert(
                        "src".to_string(),
                        serde_json::Value::String(rewritten.clone()),
                    );
                }
                report.push(AudioSourceReport {
                    clip_id,
                    resolved: true,
                    via: "project-scoped".to_string(),
                    reference: String::new(),
                    path: Some(rewritten),
                    reason: None,
                });
            }
            Err(reason) => {
                // A refused source is REPORTED, never substituted: the mixer
                // must not silently play a different file.
                report.push(AudioSourceReport {
                    clip_id,
                    resolved: false,
                    via: "refused".to_string(),
                    reference: String::new(),
                    path: None,
                    reason: Some(reason),
                });
            }
        }
    }
    // Publish the report BEFORE loading, so a mixer failure and a resolution
    // failure are distinguishable from one another at the call site.
    *state.audio_sources.lock() = report;
    state
        .audio
        .lock()
        .load(&project, &dir)
        .map_err(|e| format!("{e:#}"))
}

/// Per-clip media resolution outcome from the last `octavius_audio_load`.
///
/// Diagnostic only, and deliberately a separate command: the 403 that made audio
/// silent was visible in the *browser* network log while the native side
/// reported nothing at all. This is the native-side answer to "what src arrived,
/// what did Rust resolve it to, and why not" ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the trace the fix depends on.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSourceReport {
    clip_id: String,
    /// Whether a real file was found.
    resolved: bool,
    /// Which input produced the answer: `nativePath`, `src` or `assets-dir-name`.
    via: String,
    /// The reference as it arrived on the clip.
    reference: String,
    /// The real file the mixer will open, when one was found.
    path: Option<String>,
    /// Why no file was found.
    reason: Option<String>,
}

/// Read the last audio media-resolution report.
#[tauri::command]
pub(crate) fn octavius_audio_diagnose(state: State<'_, AppState>) -> Vec<AudioSourceReport> {
    state.audio_sources.lock().clone()
}

/// Audio bytes for one native-stored clip, for the timeline waveform.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaveformBytesView {
    pub base64: String,
    pub mime_type: String,
    pub size_bytes: u64,
}

/// Upper bound for one waveform read: a timeline WAV is seconds long.
/// Anything bigger is a caller bug, not audio ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â and a whole film must never
/// cross IPC as one payload.
pub const WAVEFORM_BYTES_MAX: u64 = 32 * 1024 * 1024;

fn waveform_mime(path: &std::path::Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    match ext.as_deref() {
        Some("wav") => "audio/wav",
        Some("mp3") => "audio/mpeg",
        Some("ogg" | "oga") => "audio/ogg",
        Some("flac") => "audio/flac",
        Some("m4a") => "audio/mp4",
        Some("webm") => "audio/webm",
        _ => "application/octet-stream",
    }
}

/// Base64 audio bytes for the timeline waveform of a native-stored clip.
///
/// The webview cannot fetch an `asset.localhost` URL the asset protocol
/// refuses (403 ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â scope/token), which left extracted companions with an empty
/// waveform even though the WAV on disk is valid. This command reads the same
/// project storage the mixer resolves (`nativePath` contained to the active
/// assets dir ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â never a browser URL, never an arbitrary path) and hands the
/// bytes to the UI, which decodes them into `AudioData` exactly as before.
/// A missing waveform therefore still means missing audio, not a 403.
///
/// PROJECT SCOPE: a stored `nativePath` that points into ANOTHER project's
/// assets dir is REFUSED (a typed error naming the clip, the asset and the
/// project), never quietly replaced by the same file name inside this
/// project's dir. The timeline and the mixer must agree about which file a
/// clip means, and a substitution is how they stopped agreeing.
#[tauri::command]
pub(crate) fn octavius_audio_waveform_bytes(
    state: State<'_, AppState>,
    native_path: String,
) -> Result<WaveformBytesView, String> {
    // Same base the mixer resolves against: one interpretation of storage.
    let dir = state.sync_project_assets()?;
    // PROJECT SCOPE: the stored `nativePath` must name a file in THIS
    // project's assets dir.
    //
    // The old behaviour silently substituted "the same file NAME inside the
    // CURRENT assets dir" when the stored path pointed into another project.
    // That substitution is the defect this removes: it made a waveform show
    // (or omit) audio for a file the mixer is not playing, so the timeline and
    // the mixer disagreed about the same clip. A path that belongs to another
    // project is now REFUSED with a typed error that names the clip, the asset
    // and the project — loud, and never a substitution.
    let project = {
        let store = state.store.lock();
        store.project.clone()
    };
    let path = media_providers::resolve_waveform_asset_path(&project, &native_path, &dir)
        .map_err(|error| error.to_string())?;
    let size_bytes = std::fs::metadata(&path)
        .map_err(|e| format!("cannot stat the stored waveform: {e}"))?
        .len();
    if size_bytes > WAVEFORM_BYTES_MAX {
        return Err(format!(
            "refusing to ship {size_bytes} bytes over IPC (cap {WAVEFORM_BYTES_MAX})"
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("cannot read the stored waveform: {e}"))?;
    Ok(WaveformBytesView {
        base64: base64::engine::general_purpose::STANDARD.encode(&bytes),
        mime_type: waveform_mime(&path).to_string(),
        size_bytes: bytes.len() as u64,
    })
}

/// Start (or resume) native audio from the sink's current read position.
///
/// Logs the transport state at receipt: the UI's play leg is deferred behind
/// a buffer load, so a play that arrives while the transport is NOT playing
/// is the stale-play signature (a pause landed mid-load and must win — the
/// TS driver drops it, and this line is the receipt that proves it arrived).
// Async for the same reason as `octavius_audio_load`: these take the SAME
// `state.audio` mutex that the load holds for the whole mix render. Left
// synchronous, a `play`/`pause`/`seek` that lands while a load is in flight
// blocks the TAURI MAIN THREAD for the rest of that render — which is exactly
// the window in which the presentation path must not be starved.
#[tauri::command]
pub(crate) async fn octavius_audio_play(state: State<'_, AppState>) -> Result<(), String> {
    let transport_playing = state.playback.lock().transport.playing;
    state.audio.lock().play();
    tracing::info!(
        target: "native_preview",
        transport_playing = transport_playing,
        audio_playing = state.audio.lock().is_playing(),
        "[NATIVE-PREVIEW][AUDIO] play received",
    );
    Ok(())
}

/// Pause native audio (the device keeps running and emits silence).
#[tauri::command]
pub(crate) async fn octavius_audio_pause(state: State<'_, AppState>) -> Result<(), String> {
    state.audio.lock().pause();
    tracing::info!(
        target: "native_preview",
        audio_parked = !state.audio.lock().is_playing(),
        "[NATIVE-PREVIEW][AUDIO] pause received",
    );
    Ok(())
}

/// Seek the native audio sink to an absolute playhead (ms).
#[tauri::command]
pub(crate) async fn octavius_audio_seek(state: State<'_, AppState>, time_ms: f64) -> Result<(), String> {
    state.audio.lock().seek(time_ms);
    Ok(())
}

/// Set native audio output volume (0..1; clamped up to 4ÃƒÆ’Ã†â€™ÃƒÂ¢Ã¢â€šÂ¬Ã¢â‚¬Â inside the sink).
#[tauri::command]
pub(crate) async fn octavius_audio_set_volume(
    state: State<'_, AppState>,
    volume_0_1: f32,
) -> Result<(), String> {
    state.audio.lock().set_volume(volume_0_1);
    Ok(())
}

/// Transport-gain fade ramps (ms, negatives clamped to 0 inside the sink).
/// Linear in/out applied per frame on pull ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â the native side of the TS
/// `audio-renderer` `linearRamp` preview fades. Rack DSP stays parked.
#[tauri::command]
pub(crate) async fn octavius_audio_set_fade(
    state: State<'_, AppState>,
    fade_in_ms: f64,
    fade_out_ms: f64,
) -> Result<(), String> {
    state.audio.lock().set_fade(fade_in_ms, fade_out_ms);
    Ok(())
}

/// Current audio playhead in ms (the sink's device-derived clock).
///
/// Async for the same mutex reason as the other audio commands: this reads
/// `state.audio`, which a mix render holds for its whole duration. It is
/// called at most once per play gesture, so the thread hop costs nothing.
#[tauri::command]
pub(crate) async fn octavius_audio_playhead(state: State<'_, AppState>) -> Result<f64, String> {
    Ok(state.audio.lock().current_playhead_ms())
}

/// Whether a real PCM buffer is loaded (so the UI can show an audio meter).
#[tauri::command]
pub(crate) async fn octavius_audio_is_active(state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.audio.lock().is_active())
}

