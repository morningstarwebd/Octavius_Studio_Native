//! octavius-tauri-shell — additive bridge only.
//!
//! RULE: the React UI in `../editor-ui` is loaded EXACTLY as-is
//! (devUrl → Next dev server). Nothing here changes visuals or behavior.
//! These `octavius_*` commands delegate to the EXISTING engine crates
//! (`../../rust/engine/crates/*` + `native-export-runtime/crates/*`).
//! The web UI does NOT call them yet — that wiring happens only after the
//! side-by-side diff report (playback / timeline / transitions).
//!
//! PHASE 1 (2026-09-17): the shell is now a STATEFUL host. It owns one managed
//! [`AppState`] holding the real `octavius-app::Store` (project + undo history
//! + clipboard). Every editing command — new / save / load / probe / import /
//! dispatch / undo / redo / read-state — operates on that one authoritative
//! native project. This is the single structural prerequisite the audit names
//! for the whole native editing path (dispatch, undo/redo, selectors,
//! persistence, and the future transport/cache/asset-list commands all need
//! this to exist first). It turns the engine from "a library the shell links"
//! into "a library the shell uses" (plan: operationalize the engine).

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tauri::State;

// Engine crates — reused as-is, never forked.
use octavius_app::dispatch::Store;
use octavius_app::export_manager::{ExportJob, ExportManager};
use octavius_app::media_ops::{import_media_file, kind_for_extension, media_rows};
use octavius_app::persistence_ops;
use octavius_core::commands::EditorCommand;
use octavius_core::selectors::{select_duration, select_fps};
use octavius_playback::audio_sink::{AudioSink, PreviewAudioSink};
use octavius_playback::export_chain::ExportConfig;
use octavius_playback::frame_cache::{FrameCache, FrameKey, RgbaFrame};
use octavius_playback::{clamp_playback_rate, PlaybackEngine, TransportState};

// Tauri traits for the native playback clock thread (AppHandle::state / emit).
use tauri::Emitter;
use tauri::Manager;

// Scene evaluation (Phase 7) — reused as-is. `EvaluatedFrame` is not
// serde-serializable, so the bridge projects it into a JSON-safe view.
use base64::Engine as _;
use ner_evaluation::types::EvaluatedFrame;
use octavius_playback::scene::evaluate_scene;

// ---------------------------------------------------------------------------
// Managed application state — the native editing host.
// ---------------------------------------------------------------------------

/// The one authoritative native project lives here.
///
/// `octavius-app::Store` already implements TS-exact dispatch (history-excluded
/// commands reduce directly; mutating commands snapshot + push; batches
/// collapse; undo/redo), so the shell does NOT invent a second state system —
/// it manages the existing one. `parking_lot::Mutex` gives `Send + Sync` for
/// Tauri's `State`, with poisoning-free interior mutability.
pub struct AppState {
    pub store: Mutex<Store>,
    /// Native playback transport clock. The authoritative playhead truth still
    /// lives in the `Store` (via `SET_PLAYHEAD`); this engine is the per-frame
    /// authority during playback and mirrors into the store after every tick /
    /// seek / scrub (engine.rs doc: "the desktop layer mirrors it into the
    /// Store via SET_PLAYHEAD"). Two independent locks, never held together.
    pub playback: Mutex<PlaybackEngine>,
    /// Preview-render configuration for the native render loop (Phase 9). Off by
    /// default so the (already-verified) transport behavior is unchanged until
    /// the UI opts in; when enabled, the render loop streams frames at the
    /// configured size while playing.
    pub preview: Mutex<PreviewConfig>,
    /// Native audio sink (Phase 10). Real cpal device when `audio-device` is
    /// compiled in; `NullSink` otherwise. Driven by the transport so audio
    /// follows the native video clock.
    pub audio: Mutex<PreviewAudioSink>,
    /// Phase 11: rasterized preview-frame cache. The render loop serves from
    /// here on a hit and stores on a miss, so scrub/loop replay skips the
    /// expensive `render_monitor` pass.
    pub frame_cache: Mutex<FrameCache>,
    /// Phase 12/13: the native export queue. Engine-owned job state
    /// (`octavius_app::export_manager`) plus the per-job render params the
    /// engine type deliberately doesn't carry.
    pub export: Mutex<ExportQueue>,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            store: Mutex::new(Store::new("Untitled video")),
            playback: Mutex::new(PlaybackEngine::new()),
            preview: Mutex::new(PreviewConfig::default()),
            audio: Mutex::new(PreviewAudioSink::new()),
            frame_cache: Mutex::new(FrameCache::default()),
            export: Mutex::new(ExportQueue::default()),
        }
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Types (JSON over the Tauri IPC boundary)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Versions {
    pub shell: String,
    pub protocol: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeResult {
    pub path: String,
    /// Unified with the import taxonomy (`media_ops::kind_for_extension`):
    /// "video" | "image" | "audio". Closes divergence #3 (the media registry
    /// used to report its own `Video/Audio/...` enum, disagreeing with import).
    pub kind: String,
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// Real probe values that both Rust layers used to DISCARD (divergence #4).
    /// Surfaced so a future media-panel command is truthful.
    pub fps: Option<f64>,
    pub sample_rate: Option<u32>,
    pub channels: Option<u16>,
    pub hash: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStatus {
    pub connection: String,
    pub compatibility: String,
    pub runtime_version: String,
    pub protocol_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectIo {
    pub path: String,
    pub bytes: usize,
}

/// Result of importing one file (mirrors `media_ops::ImportedAsset`, made
/// serializable for the IPC boundary).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportResult {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub duration_ms: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// One row for the Project panel's media list (mirrors `media_ops::MediaRow`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaRowView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub duration: String,
    pub dimensions: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoRedoState {
    pub can_undo: bool,
    pub can_redo: bool,
}

/// Serializable mirror of `octavius_playback::TransportState` for the IPC
/// boundary. The React UI reads this to drive its transport UI (play/pause
/// indicator, playhead position, rate, loop marks) without recomputing the
/// clock itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaybackTransport {
    pub playing: bool,
    pub playhead_ms: f64,
    pub playback_rate: f64,
    pub loop_enabled: bool,
    pub loop_in_ms: f64,
    pub loop_out_ms: f64,
}

impl From<TransportState> for PlaybackTransport {
    fn from(t: TransportState) -> Self {
        Self {
            playing: t.playing,
            playhead_ms: t.playhead_ms,
            playback_rate: t.playback_rate,
            loop_enabled: t.loop_enabled,
            loop_in_ms: t.loop_in_ms,
            loop_out_ms: t.loop_out_ms,
        }
    }
}

/// Preview-render configuration surfaced to the UI (Phase 9). The native render
/// loop streams frames only while this is enabled AND the transport is playing.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PreviewConfig {
    pub enabled: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for PreviewConfig {
    fn default() -> Self {
        // Modest preview size; the renderer scales the full canvas down, so this
        // stays cheap enough to stream continuously without a GPU guarantee.
        Self {
            enabled: false,
            width: 640,
            height: 360,
        }
    }
}

/// One streamed preview frame: the transport at the moment of render plus the
/// PNG (base64) of the rendered program-monitor frame. The UI paints this
/// directly as `data:image/png;base64,…`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviewFrame {
    pub transport: PlaybackTransport,
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

/// Liveness check. No engine involvement.
#[tauri::command]
fn octavius_ping() -> String {
    "octavius-ok".to_string()
}

/// Versions so the manual test can confirm which engine is wired.
#[tauri::command]
fn octavius_versions() -> Versions {
    Versions {
        shell: env!("CARGO_PKG_VERSION").to_string(),
        protocol: ner_protocol::PROTOCOL_VERSION.to_string(),
    }
}

/// Reset the managed store to a fresh empty project (the same constructor the
/// Slint shell used) and return the serialized project so the UI can hydrate.
/// The project now persists in [`AppState`] — save/load/dispatch build on it.
#[tauri::command]
fn octavius_new_project(state: State<AppState>, name: Option<String>) -> Result<serde_json::Value, String> {
    {
        let mut store = state.store.lock();
        *store = Store::new(name.unwrap_or_else(|| "Untitled video".to_string()).as_str());
    }
    // Phase 11: a different project invalidates every cached frame.
    state.frame_cache.lock().clear();
    let store = state.store.lock();
    serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))
}

/// Native file probe via the EXISTING `octavius-media` pipeline (ffprobe
/// resolver + SHA-256 hashing). Stateless by design — probing never mutates
/// the project, so it does not need [`AppState`]. Browser `probeMetaData`
/// equivalent. Now reports fps/sample_rate/channels and a unified kind.
#[tauri::command]
fn octavius_probe_media(path: String) -> ProbeResult {
    let p = PathBuf::from(&path);
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let kind = kind_for_extension(&ext).to_string();
    let hash = octavius_media::media_hash::sha256_of_file(&p).ok();
    match octavius_media::media_probe::probe_file(&p) {
        Ok(m) => ProbeResult {
            path,
            kind,
            duration_ms: m.duration_ms,
            width: m.width,
            height: m.height,
            fps: m.fps,
            sample_rate: m.sample_rate,
            channels: m.channels,
            hash,
            error: None,
        },
        Err(e) => ProbeResult {
            path,
            kind,
            duration_ms: None,
            width: None,
            height: None,
            fps: None,
            sample_rate: None,
            channels: None,
            hash,
            error: Some(format!("{e:#}")),
        },
    }
}

/// Native open-file dialog (replaces `<input type=file>` only when the UI
/// opts in — NOT wired yet, so current web behavior is unchanged).
#[tauri::command]
fn octavius_pick_media() -> Option<String> {
    rfd::FileDialog::new()
        .add_filter(
            "Media",
            &[
                "mp4", "webm", "mov", "mkv", "mp3", "wav", "ogg", "jpg", "jpeg", "png", "svg",
                "gif", "webp",
            ],
        )
        .pick_file()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Save the AUTHORITATIVE native project (from [`AppState`]) to disk via the
/// existing `persistence_ops` writer (bare TS-shaped `Project` JSON). The raw
/// client-supplied string is no longer trusted — the store is the source of
/// truth (plan §N12: native FS is the project store).
#[tauri::command]
fn octavius_project_save(state: State<AppState>, path: String) -> Result<ProjectIo, String> {
    let store = state.store.lock();
    persistence_ops::save_project_to_file(&store.project, Path::new(&path))
        .map_err(|e| format!("{e:#}"))?;
    let bytes = serde_json::to_string(&store.project)
        .map(|s| s.len())
        .unwrap_or(0);
    Ok(ProjectIo { path, bytes })
}

/// Load a project from disk (bare project OR legacy envelope) into the
/// managed store and return the deserialized project so the UI can hydrate.
/// Validation lives in `persistence_ops`; this is transport + state swap.
#[tauri::command]
fn octavius_project_load(state: State<AppState>, path: String) -> Result<serde_json::Value, String> {
    let (project, _meta) =
        persistence_ops::load_project_from_file(Path::new(&path)).map_err(|e| format!("{e:#}"))?;
    {
        let mut store = state.store.lock();
        store.project = project;
    }
    // Phase 11: a different project invalidates every cached frame.
    state.frame_cache.lock().clear();
    let store = state.store.lock();
    serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))
}

/// Import a media file into the project's media library through the EXISTING
/// `media_ops::import_media_file` — real ffprobe, SHA-256, transactional
/// `ADD_MEDIA_ASSET` so it participates in undo/redo. The asset is addressed by
/// stable id + filesystem path (plan §N12: native replaces object URLs).
#[tauri::command]
fn octavius_import_media(state: State<AppState>, path: String) -> Result<ImportResult, String> {
    let mut store = state.store.lock();
    let imported =
        import_media_file(&mut store, Path::new(&path)).map_err(|e| format!("{e:#}"))?;
    Ok(ImportResult {
        id: imported.id,
        name: imported.name,
        kind: imported.kind,
        duration_ms: imported.duration_ms,
        width: imported.width,
        height: imported.height,
    })
}

/// Extract a single-frame thumbnail PNG for an already-imported asset.
/// Looks the asset up by id in the managed store (native_path), seeks, dumps
/// via `media_thumb` (ffmpeg resolver now canonical — divergence #5 closed).
#[tauri::command]
fn octavius_extract_thumbnail(
    state: State<AppState>,
    asset_id: String,
    time_ms: f64,
    out_dir: String,
) -> Result<String, String> {
    let store = state.store.lock();
    let asset = store
        .project
        .media_assets
        .iter()
        .find(|a| a.id == asset_id)
        .ok_or_else(|| format!("asset '{asset_id}' not found"))?;
    let src = asset
        .native_path
        .as_ref()
        .ok_or_else(|| format!("asset '{asset_id}' has no native path"))?;
    let out_png = Path::new(&out_dir).join(format!("{asset_id}_{time_ms:.0}.png"));
    octavius_media::media_thumb::extract_thumbnail(Path::new(src), time_ms, &out_png)
        .map_err(|e| format!("{e:#}"))?;
    Ok(out_png.to_string_lossy().into_owned())
}

/// Dispatch one editor command (wire-compatible `{type, payload}` object) into
/// the managed store. This is the controlled native API over the existing
/// ~75-variant `EditorCommand` union + reducer (plan Step 4). React sends the
/// SAME action objects it would dispatch to its own store; the native store is
/// the authoritative editor state for the desktop path.
#[tauri::command]
fn octavius_dispatch(state: State<AppState>, command: serde_json::Value) -> Result<bool, String> {
    let cmd: EditorCommand =
        serde_json::from_value(command).map_err(|e| format!("invalid command: {e:#}"))?;
    // Phase 11: transport mirrors don't change content, so they must NOT
    // invalidate the frame cache — the playback clock dispatches SetPlayhead
    // every ~16 ms and would otherwise flush the cache continuously.
    let is_transport_mirror = matches!(
        cmd,
        EditorCommand::SetPlayhead { .. }
            | EditorCommand::SetPlaying { .. }
            | EditorCommand::SetPlaybackRate { .. }
    );
    let applied = state.store.lock().dispatch(cmd);
    if applied && !is_transport_mirror {
        // A content edit can change any frame, so drop all coverage.
        state.frame_cache.lock().clear();
    }
    Ok(applied)
}

/// Undo the last undoable gesture on the managed store.
#[tauri::command]
fn octavius_undo(state: State<AppState>) -> bool {
    let ok = state.store.lock().undo();
    if ok {
        // Phase 11: restored content invalidates every cached frame.
        state.frame_cache.lock().clear();
    }
    ok
}

/// Redo the last undone gesture on the managed store.
#[tauri::command]
fn octavius_redo(state: State<AppState>) -> bool {
    let ok = state.store.lock().redo();
    if ok {
        // Phase 11: restored content invalidates every cached frame.
        state.frame_cache.lock().clear();
    }
    ok
}

/// Current undo/redo availability (drives the UI's disabled-state, like TS
/// `canUndo`/`canRedo`).
#[tauri::command]
fn octavius_undo_redo_state(state: State<AppState>) -> UndoRedoState {
    let store = state.store.lock();
    UndoRedoState {
        can_undo: store.can_undo(),
        can_redo: store.can_redo(),
    }
}

/// Return the entire current project (for UI hydration / diff / persistence UI).
#[tauri::command]
fn octavius_get_project(state: State<AppState>) -> Result<serde_json::Value, String> {
    let store = state.store.lock();
    serde_json::to_value(&store.project).map_err(|e| format!("{e:#}"))
}

/// Return the project's media library as panel rows, newest first.
#[tauri::command]
fn octavius_get_media(state: State<AppState>) -> Vec<MediaRowView> {
    let store = state.store.lock();
    media_rows(&store)
        .into_iter()
        .map(|r| MediaRowView {
            id: r.id,
            name: r.name,
            kind: r.kind,
            duration: r.duration,
            dimensions: r.dimensions,
            path: r.path,
        })
        .collect()
}

/// Runtime status shaped like `use-native-runtime.ts` `RuntimeState` so a
/// future one-line UI opt-in can reuse it. Currently informational: connected +
/// protocol "1.0" (same compat rule as the web detector).
#[tauri::command]
fn octavius_runtime_status() -> RuntimeStatus {
    RuntimeStatus {
        connection: "connected".to_string(),
        compatibility: if ner_protocol::PROTOCOL_VERSION == "1.0" {
            "compatible".to_string()
        } else {
            "incompatible".to_string()
        },
        runtime_version: env!("CARGO_PKG_VERSION").to_string(),
        protocol_version: ner_protocol::PROTOCOL_VERSION.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Native playback — Phase 6.
//
// Wires the EXISTING `octavius_playback::PlaybackEngine` into the stateful
// host. The engine is the per-frame transport clock; every command mirrors the
// resulting transport into the authoritative `Store` via the existing
// `SET_PLAYHEAD` / `SET_PLAYING` / `SET_PLAYBACK_RATE` commands (history-
// excluded), so the editor state stays in exactly one place. The web UI is not
// touched — this is capability wired underneath it (plan §N6).
//
// Locking: `playback` and `store` are independent `parking_lot::Mutex`s. No
// command or the clock thread ever holds both at once (acquire → compute →
// release), so there is no deadlock path.
// ---------------------------------------------------------------------------

/// Content duration (ms) — the playback upper bound.
fn content_upper_ms(state: &AppState) -> f64 {
    select_duration(&state.store.lock().project)
}

/// Root sequence fps — the frame-step denominator.
fn content_fps(state: &AppState) -> f64 {
    select_fps(&state.store.lock().project)
}

/// Play. Restarts from 0 when parked at/past the end (TS play-after-end).
#[tauri::command]
fn octavius_playback_play(state: State<AppState>) -> PlaybackTransport {
    let upper = content_upper_ms(state.inner());
    let t = {
        let mut pb = state.playback.lock();
        pb.play(upper);
        pb.transport
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlaying { playing: true });
        s.dispatch(EditorCommand::SetPlayhead {
            timeMs: t.playhead_ms,
        });
    }
    // Phase 10: start native audio from the new playhead.
    {
        let mut a = state.audio.lock();
        a.seek(t.playhead_ms);
        a.play();
    }
    PlaybackTransport::from(t)
}

/// Pause (transport truth).
#[tauri::command]
fn octavius_playback_pause(state: State<AppState>) -> PlaybackTransport {
    let t = {
        let mut pb = state.playback.lock();
        pb.pause();
        pb.transport
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlaying { playing: false });
    }
    // Phase 10: pause native audio alongside the transport.
    state.audio.lock().pause();
    PlaybackTransport::from(t)
}

/// Stop: pause + return playhead to 0.
#[tauri::command]
fn octavius_playback_stop(state: State<AppState>) -> PlaybackTransport {
    let t = {
        let mut pb = state.playback.lock();
        pb.stop();
        pb.transport
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlaying { playing: false });
        s.dispatch(EditorCommand::SetPlayhead { timeMs: 0.0 });
    }
    // Phase 10: rewind native audio to the top with the transport.
    {
        let mut a = state.audio.lock();
        a.pause();
        a.seek(0.0);
    }
    PlaybackTransport::from(t)
}

/// Seek to an absolute time (ms). Clamps into content and pauses (TS SEEK).
#[tauri::command]
fn octavius_playback_seek(state: State<AppState>, time_ms: f64) -> PlaybackTransport {
    let upper = content_upper_ms(state.inner());
    let t = {
        let mut pb = state.playback.lock();
        pb.seek(time_ms, upper);
        pb.transport
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlayhead {
            timeMs: t.playhead_ms,
        });
    }
    // Phase 10: scrub native audio to the same absolute playhead.
    state.audio.lock().seek(t.playhead_ms);
    PlaybackTransport::from(t)
}

/// Frame step: ±1 frame (±1000/fps). A seek, so it pauses.
#[tauri::command]
fn octavius_playback_step_frame(state: State<AppState>, direction: i32) -> PlaybackTransport {
    let upper = content_upper_ms(state.inner());
    let fps = content_fps(state.inner());
    let t = {
        let mut pb = state.playback.lock();
        pb.step_frame(direction, fps, upper);
        pb.transport
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlayhead {
            timeMs: t.playhead_ms,
        });
    }
    PlaybackTransport::from(t)
}

/// Set playback rate (clamped to [0.1, 4] like the SET_PLAYBACK_RATE reducer).
#[tauri::command]
fn octavius_playback_set_rate(state: State<AppState>, rate: f64) -> PlaybackTransport {
    let t = {
        let mut pb = state.playback.lock();
        pb.transport.playback_rate = clamp_playback_rate(rate);
        pb.transport
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlaybackRate { rate });
    }
    PlaybackTransport::from(t)
}

/// Configure mark-in/out loop. Transport-local — there is no Store command for
/// loop, so it is intentionally not mirrored into the project.
#[tauri::command]
fn octavius_playback_set_loop(
    state: State<AppState>,
    enabled: bool,
    in_ms: f64,
    out_ms: f64,
) -> PlaybackTransport {
    let t = {
        let mut pb = state.playback.lock();
        pb.transport.loop_enabled = enabled;
        pb.transport.loop_in_ms = in_ms.max(0.0);
        pb.transport.loop_out_ms = out_ms.max(0.0);
        pb.transport
    };
    PlaybackTransport::from(t)
}

/// Read the current transport (UI hydration / polling fallback).
#[tauri::command]
fn octavius_playback_get_transport(state: State<AppState>) -> PlaybackTransport {
    PlaybackTransport::from(state.playback.lock().transport)
}

/// Manual clock tick the UI can drive from its own rAF (alternative to the
/// native clock thread). Advances and pauses at content end, mirrors to store.
#[tauri::command]
fn octavius_playback_tick(state: State<AppState>, dt_ms: f64) -> PlaybackTransport {
    let upper = content_upper_ms(state.inner());
    let (playing, t) = {
        let mut pb = state.playback.lock();
        let playing = pb.tick(dt_ms, upper);
        (playing, pb.transport)
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlayhead {
            timeMs: t.playhead_ms,
        });
        s.dispatch(EditorCommand::SetPlaying { playing });
    }
    PlaybackTransport::from(t)
}

/// Push an externally-asserted store truth (e.g. the UI set playhead/rate
/// directly) into the native clock so the two cannot diverge.
#[tauri::command]
fn octavius_playback_sync_from_store(
    state: State<AppState>,
    playhead_ms: f64,
    playing: bool,
    rate: f64,
) -> PlaybackTransport {
    let t = {
        let mut pb = state.playback.lock();
        pb.sync_from_store(playhead_ms, playing, rate);
        pb.transport
    };
    {
        let mut s = state.store.lock();
        s.dispatch(EditorCommand::SetPlayhead { timeMs: playhead_ms });
        s.dispatch(EditorCommand::SetPlaying { playing });
        s.dispatch(EditorCommand::SetPlaybackRate { rate });
    }
    PlaybackTransport::from(t)
}

// ---------------------------------------------------------------------------
// Native scene evaluation — Phase 7.
//
// `octavius_playback::scene::evaluate_scene` returns an `EvaluatedFrame` whose
// fields are NOT serde-serializable (it owns `FrameContext`, a `TextMeasurer`
// trait object, large f32 arrays, …). The bridge projects it into a focused,
// JSON-safe view carrying exactly the semantics the UI needs to verify per the
// plan: which clips are active at a time, their transform / opacity / effects /
// transition / typography / media state. Evaluated natively — no React change.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedSceneView {
    pub time_ms: f64,
    pub frame_index: u64,
    pub background_color: Option<[u8; 4]>,
    pub clips: Vec<EvaluatedClipView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedClipView {
    pub clip_id: String,
    pub clip_type: String,
    pub visible: bool,
    pub z_index: i32,
    pub transform: EvaluatedTransformView,
    pub compositing: EvaluatedCompositingView,
    pub effects: Vec<EvaluatedEffectView>,
    pub transition: EvaluatedTransitionView,
    pub typography: Option<EvaluatedTypographyView>,
    pub media: Option<MediaRefView>,
    pub track_type: String,
    pub track_order: u32,
    pub is_adjustment: bool,
    pub is_colormatte: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedTransformView {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub rotate: f64,
    pub anchor_x: f64,
    pub anchor_y: f64,
    pub width: f64,
    pub height: f64,
    pub flip_x: bool,
    pub flip_y: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedCompositingView {
    pub opacity: f64,
    pub blend_mode: String,
    pub blend_mode_param: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedEffectView {
    pub effect_id: String,
    pub kind: String,
    pub order: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedTransitionView {
    pub kind: Option<String>,
    pub pair_clip_id: Option<String>,
    pub progress: f64,
    pub is_incoming: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvaluatedTypographyView {
    pub font_family: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaRefView {
    pub src: String,
    pub local_time_ms: f64,
    pub width: f64,
    pub height: f64,
}

fn evaluated_frame_to_view(frame: &EvaluatedFrame) -> EvaluatedSceneView {
    let clips = frame
        .clips
        .iter()
        .map(|clip| {
            let typography = clip.typography.as_ref().map(|t| EvaluatedTypographyView {
                font_family: t.font_family.clone(),
                text: t
                    .words
                    .iter()
                    .map(|w| w.text.as_str())
                    .collect::<Vec<_>>()
                    .join(" "),
            });
            let media = clip.media.as_ref().map(|m| MediaRefView {
                src: m.src.clone(),
                local_time_ms: m.local_time_ms,
                width: m.width,
                height: m.height,
            });
            EvaluatedClipView {
                clip_id: clip.clip_id.clone(),
                clip_type: format!("{:?}", clip.clip_type),
                visible: clip.visible,
                z_index: clip.z_index,
                transform: EvaluatedTransformView {
                    x: clip.transform.x,
                    y: clip.transform.y,
                    scale_x: clip.transform.scale_x,
                    scale_y: clip.transform.scale_y,
                    rotate: clip.transform.rotate,
                    anchor_x: clip.transform.anchor_x,
                    anchor_y: clip.transform.anchor_y,
                    width: clip.transform.width,
                    height: clip.transform.height,
                    flip_x: clip.transform.flip_x,
                    flip_y: clip.transform.flip_y,
                },
                compositing: EvaluatedCompositingView {
                    opacity: clip.compositing.opacity,
                    blend_mode: format!("{:?}", clip.compositing.blend_mode),
                    blend_mode_param: clip.compositing.blend_mode_param,
                },
                effects: clip
                    .effects
                    .iter()
                    .map(|e| EvaluatedEffectView {
                        effect_id: e.effect_id.clone(),
                        kind: e.kind.clone(),
                        order: e.order,
                    })
                    .collect(),
                transition: EvaluatedTransitionView {
                    kind: clip.transition_kind.clone(),
                    pair_clip_id: clip.transition_pair_clip_id.clone(),
                    progress: clip.transition_progress,
                    is_incoming: clip.transition_is_incoming,
                },
                typography,
                media,
                track_type: clip.track_type.clone(),
                track_order: clip.track_order,
                is_adjustment: clip.is_adjustment,
                is_colormatte: clip.is_colormatte,
            }
        })
        .collect();
    EvaluatedSceneView {
        time_ms: frame.time_ms,
        frame_index: frame.frame_index,
        background_color: frame.background_color,
        clips,
    }
}

/// Evaluate the scene at `time_ms` against the authoritative project and return
/// a JSON-safe view. The Rust pipeline (`project → ProjectState →
/// ner-evaluation → EvaluatedFrame`) already applies N6 effects and N7
/// transitions, so the view reflects the full chain state at that instant.
#[tauri::command]
fn octavius_evaluate_scene(state: State<AppState>, time_ms: f64) -> EvaluatedSceneView {
    let frame = {
        let s = state.store.lock();
        evaluate_scene(&s.project, time_ms)
    };
    evaluated_frame_to_view(&frame)
}

/// Evaluate at the current store playhead (mirrors the native transport clock).
#[tauri::command]
fn octavius_evaluate_scene_at_playhead(state: State<AppState>) -> EvaluatedSceneView {
    let frame = {
        let s = state.store.lock();
        evaluate_scene(&s.project, s.project.ui.playhead_time)
    };
    evaluated_frame_to_view(&frame)
}

// ---------------------------------------------------------------------------
// Native rendering — Phase 8.
//
// `octavius_playback::scene::render_monitor` evaluates + rasterizes the program
// frame through `ner-renderer` (CPU fallback + native GPU path), returning a
// raw `RenderedFrame { width, height, rgba: Vec<u8> }`. The bridge PNG-encodes
// it and ships it as base64 so the UI can display it directly as
// `data:image/png;base64,…`. No React change — this is the native renderer
// executing existing semantics underneath the editor.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderedFrameView {
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
}

/// Encode raw RGBA8 pixels as a PNG (used for IPC transport).
fn encode_rgba_to_png(rgba: &[u8], w: u32, h: u32) -> anyhow::Result<Vec<u8>> {
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(rgba)?;
    }
    Ok(buf)
}

/// Render the program-monitor frame at `time_ms` to a PNG (base64) for the UI.
/// Width/height of 0 default to the sequence canvas. The native renderer (CPU +
/// GPU) executes the full evaluated scene — effects, transitions, text,
/// transforms, opacity — so this proves the renderer runs existing semantics.
#[tauri::command]
fn octavius_render_frame(
    state: State<AppState>,
    time_ms: f64,
    width: u32,
    height: u32,
) -> Result<RenderedFrameView, String> {
    let rendered = {
        let s = state.store.lock();
        octavius_playback::scene::render_monitor(&s.project, time_ms, width, height)
            .map_err(|e| format!("{e:#}"))?
    };
    let png = encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height)
        .map_err(|e| format!("{e:#}"))?;
    Ok(RenderedFrameView {
        width: rendered.width,
        height: rendered.height,
        png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
    })
}

/// Configure the native render-preview loop (Phase 9). When `enabled`, the
/// render loop streams frames at `width`×`height` while the transport is
/// playing. Scrub/seek frames are requested on demand via `octavius_render_frame`.
#[tauri::command]
fn octavius_preview_config(
    state: State<AppState>,
    enabled: bool,
    width: u32,
    height: u32,
) -> PreviewConfig {
    let mut p = state.preview.lock();
    p.enabled = enabled;
    p.width = width.max(1);
    p.height = height.max(1);
    *p
}

/// Read the current preview configuration.
#[tauri::command]
fn octavius_preview_get_config(state: State<AppState>) -> PreviewConfig {
    *state.preview.lock()
}

// ---------------------------------------------------------------------------
// Native audio sink — Phase 10.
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
/// The native editor addresses media by absolute `native_path`, and
/// `Path::join` with an absolute path ignores its base, so absolute `src`
/// values resolve regardless of this argument. Best-effort: on any error the
/// sink stays silent and playback continues without audio.
#[tauri::command]
fn octavius_audio_load(state: State<AppState>, assets_dir: String) -> Result<(), String> {
    let project = {
        let s = state.store.lock();
        s.project.clone()
    };
    let dir = if assets_dir.is_empty() {
        std::env::current_dir().unwrap_or_default()
    } else {
        PathBuf::from(&assets_dir)
    };
    state
        .audio
        .lock()
        .load(&project, &dir)
        .map_err(|e| format!("{e:#}"))
}

/// Start (or resume) native audio from the sink's current read position.
#[tauri::command]
fn octavius_audio_play(state: State<AppState>) {
    state.audio.lock().play();
}

/// Pause native audio (the device keeps running and emits silence).
#[tauri::command]
fn octavius_audio_pause(state: State<AppState>) {
    state.audio.lock().pause();
}

/// Seek the native audio sink to an absolute playhead (ms).
#[tauri::command]
fn octavius_audio_seek(state: State<AppState>, time_ms: f64) {
    state.audio.lock().seek(time_ms);
}

/// Set native audio output volume (0..1; clamped up to 4× inside the sink).
#[tauri::command]
fn octavius_audio_set_volume(state: State<AppState>, volume_0_1: f32) {
    state.audio.lock().set_volume(volume_0_1);
}

/// Current audio playhead in ms (the sink's device-derived clock).
#[tauri::command]
fn octavius_audio_playhead(state: State<AppState>) -> f64 {
    state.audio.lock().current_playhead_ms()
}

/// Whether a real PCM buffer is loaded (so the UI can show an audio meter).
#[tauri::command]
fn octavius_audio_is_active(state: State<AppState>) -> bool {
    state.audio.lock().is_active()
}

// ---------------------------------------------------------------------------
// Frame cache — Phase 11.
//
// Rasterized preview frames, keyed by quantized frame index + render size. The
// render loop serves from here on a hit (skipping `render_monitor`) and stores
// on a miss. Invalidated on any content edit (see `octavius_dispatch`) and on
// project swap / undo / redo.
// ---------------------------------------------------------------------------

/// Cache usage snapshot (UI cache-bar / memory readout).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheStats {
    pub frames: usize,
    pub capacity: usize,
    pub bytes: usize,
    pub revision: u64,
}

fn cache_stats_of(cache: &FrameCache) -> CacheStats {
    CacheStats {
        frames: cache.len(),
        capacity: cache.capacity(),
        bytes: cache.byte_len(),
        revision: cache.revision(),
    }
}

/// Current frame-cache usage.
#[tauri::command]
fn octavius_cache_stats(state: State<AppState>) -> CacheStats {
    cache_stats_of(&state.frame_cache.lock())
}

/// Drop every cached frame (project swap / undo / redo / revision bump).
#[tauri::command]
fn octavius_cache_clear(state: State<AppState>) {
    state.frame_cache.lock().clear();
}

/// Resize the cache; shrinking evicts the oldest frames immediately.
#[tauri::command]
fn octavius_cache_set_capacity(state: State<AppState>, capacity: usize) -> CacheStats {
    state.frame_cache.lock().set_capacity(capacity);
    cache_stats_of(&state.frame_cache.lock())
}

/// Invalidate cached coverage at/after `from_ms` — the TS edit-invalidation
/// rule ("any clip edit drops baked/cached coverage at/after the edit time").
#[tauri::command]
fn octavius_cache_invalidate(state: State<AppState>, from_ms: f64) {
    let fps = select_fps(&state.store.lock().project);
    state.frame_cache.lock().invalidate_from_ms(from_ms, fps);
}

/// Cache tier at a time — `"baked" | "cached" | "uncached"` (N4 cache-bar colors).
#[tauri::command]
fn octavius_cache_tier(state: State<AppState>, time_ms: f64) -> String {
    match state.frame_cache.lock().tier_at(time_ms) {
        octavius_playback::frame_cache::CacheTier::Baked => "baked".to_string(),
        octavius_playback::frame_cache::CacheTier::Cached => "cached".to_string(),
        octavius_playback::frame_cache::CacheTier::Uncached => "uncached".to_string(),
    }
}

// ---------------------------------------------------------------------------
// Direct native export — Phase 12, with the Phase 13 JobManager queue.
//
// Renders the project straight from the engine (`Project → render_monitor →
// ner-encoder → ner-muxer`) into an MP4, bypassing the web export path
// entirely. Export is long-running, so it runs on a background worker and
// reports `octavius://export-progress` / `octavius://export-done`; the UI never
// blocks.
//
// The queue itself is NOT new: `octavius_app::export_manager` already owns the
// `ExportJob`/`ExportStatus` wire shape the render-queue panel renders
// (cycle-21 N13). Phase 13 only adds the queue *behaviour* there
// (submit/start/progress/cancel/finish), so the shell holds the engine's
// `ExportManager` rather than inventing a second job type.
// ---------------------------------------------------------------------------

/// Shell-side execution parameters for one queued job. `ExportJob` stays the
/// UI's row shape (name/status/progress/range); how and where to render is not
/// the panel's business, so it lives here, keyed by job id.
#[derive(Debug, Clone)]
struct ExportRequest {
    output_path: String,
    asset_dir: PathBuf,
    fps: u32,
    width: u32,
    height: u32,
}

/// The export queue: engine-owned job state + shell-owned render params, under
/// one lock so they can never drift apart.
#[derive(Debug, Default)]
pub struct ExportQueue {
    pub manager: ExportManager,
    pub requests: HashMap<String, ExportRequest>,
}

/// Emitted on `octavius://export-progress` as frames are encoded.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportProgress {
    pub job_id: String,
    pub name: String,
    pub progress_0_1: f64,
}

/// Emitted on `octavius://export-done` when a job finishes, fails, or is
/// cancelled.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportDone {
    pub job_id: String,
    pub name: String,
    pub ok: bool,
    pub cancelled: bool,
    pub output: String,
    pub error: Option<String>,
}

/// Queue a native export. Returns the job id immediately; progress arrives on
/// `octavius://export-progress` and the outcome on `octavius://export-done`.
/// Unlike Phase 12 this never rejects a second export — it queues it behind the
/// running one. `width`/`height` of 0 use the project canvas; `asset_dir` is
/// where the audio mixer resolves clip `src` (empty = cwd).
#[tauri::command]
fn octavius_export_start(
    app: tauri::AppHandle,
    state: State<AppState>,
    output_path: String,
    asset_dir: String,
    fps: u32,
    width: u32,
    height: u32,
) -> Result<String, String> {
    let name = Path::new(&output_path)
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "export.mp4".to_string());

    let request = ExportRequest {
        output_path: output_path.clone(),
        asset_dir: if asset_dir.is_empty() {
            std::env::current_dir().unwrap_or_default()
        } else {
            PathBuf::from(&asset_dir)
        },
        fps: fps.max(1),
        width,
        height,
    };

    // Submit under one lock, and learn whether a worker is already draining.
    let job_id = {
        let mut q = state.export.lock();
        let id = q.manager.submit(&name);
        q.manager.set_output(&id, &output_path);
        q.requests.insert(id.clone(), request);
        id
    };
    let needs_worker = !state.export.lock().manager.has_running();

    // One worker at a time drains the FIFO (ExportManager::start_next is
    // single-flight, so even a stray second worker can't run two renders).
    if needs_worker {
        spawn_export_worker(app);
    }
    Ok(job_id)
}

/// Drain the export queue. Claims jobs one at a time; exits when the queue is
/// empty, so a worker thread is only alive while there is work to do.
fn spawn_export_worker(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        // Claim the next job and take its render params under one lock.
        let next = {
            let st = app.state::<AppState>();
            let mut q = st.export.lock();
            match q.manager.start_next() {
                Some(id) => {
                    let job = q.manager.get(&id).cloned();
                    let req = q.requests.get(&id).cloned();
                    // The project is snapshotted now, not at submit time: a job
                    // must export what the user sees when it STARTS.
                    let project = st.store.lock().project.clone();
                    job.zip(req).map(|(job, req)| (job, req, project))
                }
                None => None,
            }
        };
        let Some((job, req, project)) = next else { break };

        let output = job.output.clone().unwrap_or_else(|| req.output_path.clone());
        let cfg = ExportConfig {
            output: PathBuf::from(&output),
            fps: req.fps,
            width: if req.width > 0 { Some(req.width) } else { None },
            height: if req.height > 0 { Some(req.height) } else { None },
        };
        let job_id = job.id.clone();
        let job_name = job.name.clone();

        let progress_app = app.clone();
        let cancel_id = job_id.clone();
        let summary = octavius_playback::export_chain::export_project_to_mp4_with_progress(
            &project,
            &req.asset_dir,
            cfg,
            &mut |done, total| {
                let st = progress_app.state::<AppState>();
                let mut q = st.export.lock();
                q.manager.set_progress(&cancel_id, done, total);
                let progress = q.manager.get(&cancel_id).map(|j| j.progress_0_1).unwrap_or(0.0);
                // False => abort. We can't kill the render mid-frame, so this
                // cooperative check between frames is the honest stopping point.
                let keep_going = !q.manager.is_cancel_requested(&cancel_id);
                drop(q);
                let _ = progress_app.emit(
                    "octavius://export-progress",
                    ExportProgress {
                        job_id: cancel_id.clone(),
                        name: job_name.clone(),
                        progress_0_1: progress,
                    },
                );
                keep_going
            },
        );

        // Settle the job and emit exactly one terminal event.
        let st = app.state::<AppState>();
        let mut q = st.export.lock();
        let cancelled = q.manager.is_cancel_requested(&job_id);
        q.requests.remove(&job_id);
        let done = match summary {
            Ok(s) => {
                let path = s.output.to_string_lossy().to_string();
                q.manager.finish(&job_id, &path);
                ExportDone {
                    output: path,
                    ok: true,
                    cancelled: false,
                    error: None,
                    job_id: job_id.clone(),
                    name: job_name.clone(),
                }
            }
            Err(err) => {
                let msg = format!("{err:#}");
                if cancelled {
                    q.manager.cancel(&job_id);
                } else {
                    q.manager.fail(&job_id, &msg);
                }
                ExportDone {
                    output: output.clone(),
                    ok: false,
                    cancelled,
                    error: Some(msg),
                    job_id: job_id.clone(),
                    name: job_name.clone(),
                }
            }
        };
        drop(q);
        let _ = app.emit("octavius://export-done", done);
    });
}

/// Ask a queued or running export to stop. A queued job never starts; a running
/// one stops at the next frame boundary.
#[tauri::command]
fn octavius_export_cancel(state: State<AppState>, job_id: String) -> bool {
    state.export.lock().manager.request_cancel(&job_id)
}

/// All export jobs, oldest first (render-queue panel rows).
#[tauri::command]
fn octavius_export_status(state: State<AppState>) -> Vec<ExportJob> {
    state.export.lock().manager.jobs().to_vec()
}

/// Drop finished/failed/cancelled rows from the queue panel.
#[tauri::command]
fn octavius_export_clear(state: State<AppState>) {
    state.export.lock().manager.clear_finished();
}

/// Native playback clock: a background thread ticks the engine every ~16ms and
/// emits `octavius://playback-tick` with the current transport. This makes the
/// Rust `PlaybackEngine` the real clock regardless of the web UI's own rAF — the
/// desktop editor has a native transport, not just a passthrough. The thread
/// only does work while `playing` is true, so it is idle otherwise.
fn spawn_playback_clock(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut last = std::time::Instant::now();
        loop {
            std::thread::sleep(std::time::Duration::from_millis(16));
            let now = std::time::Instant::now();
            let dt = now.duration_since(last).as_secs_f64() * 1000.0;
            last = now;

            let state = app.state::<AppState>();
            if !state.playback.lock().transport.playing {
                continue;
            }
            let upper = content_upper_ms(state.inner());
            let (playing, t) = {
                let mut pb = state.playback.lock();
                let playing = pb.tick(dt, upper);
                (playing, pb.transport)
            };
            {
                let mut s = state.store.lock();
                s.dispatch(EditorCommand::SetPlayhead {
                    timeMs: t.playhead_ms,
                });
                s.dispatch(EditorCommand::SetPlaying { playing });
            }
            // Phase 10: keep the native audio sink locked to the video clock.
            // If the sink's device playhead has drifted from the engine
            // playhead (scrub, loop wrap, device jitter), re-seek it. Steady
            // real-time advance keeps drift below the threshold, so this is a
            // correction rather than a per-tick reset (no audio stutter).
            {
                let mut a = state.audio.lock();
                if a.is_active() {
                    let drift = (t.playhead_ms - a.current_playhead_ms()).abs();
                    if drift > 50.0 {
                        a.seek(t.playhead_ms);
                    }
                }
            }
            let _ = app.emit("octavius://playback-tick", PlaybackTransport::from(t));
        }
    });
}

/// Native render-preview loop (Phase 9) — the boundary where the desktop stops
/// being "just a React app in Tauri" and gains a real native editing/rendering
/// backend. A best-effort ~30fps thread reads the mirrored store playhead while
/// the transport is playing, renders the program-monitor frame through the
/// native pipeline (`render_monitor`: evaluate → rasterize, CPU + native GPU),
/// and emits `octavius://preview-frame` with the PNG + transport. Scrub/seek
/// frames are requested on demand by the UI via `octavius_render_frame`; this
/// loop only streams while `preview.enabled` AND `playing`, so it is idle
/// otherwise and never blocks the lightweight transport clock.
fn spawn_render_loop(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(33));
            let state = app.state::<AppState>();
            let cfg = *state.preview.lock();
            if !cfg.enabled {
                continue;
            }
            let playing = state.playback.lock().transport.playing;
            if !playing {
                continue;
            }
            // Clone the project (release the store lock) so the (potentially
            // heavy) render does not block dispatch/undo on the main path.
            let (project, time_ms) = {
                let s = state.store.lock();
                (s.project.clone(), s.project.ui.playhead_time)
            };
            let fps = select_fps(&project);
            // Phase 11: video is discrete, so cache/serve by frame index —
            // that is what makes the cache hit at all during scrub/loop replay.
            let key = FrameKey::at_time(time_ms, fps, cfg.width, cfg.height);

            // Cache hit: skip the expensive `render_monitor` pass entirely.
            let hit = { state.frame_cache.lock().get(key).cloned() };
            if let Some(frame) = hit {
                if let Ok(png) = encode_rgba_to_png(&frame.rgba, frame.width, frame.height) {
                    let payload = PreviewFrame {
                        transport: PlaybackTransport::from(state.playback.lock().transport),
                        width: frame.width,
                        height: frame.height,
                        png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
                    };
                    let _ = app.emit("octavius://preview-frame", payload);
                }
                continue;
            }

            match octavius_playback::scene::render_monitor(&project, time_ms, cfg.width, cfg.height)
            {
                Ok(rendered) => {
                    // Store before encoding; the cache takes its own copy.
                    {
                        let mut cache = state.frame_cache.lock();
                        cache.insert(
                            key,
                            RgbaFrame::new(
                                rendered.width,
                                rendered.height,
                                rendered.rgba.clone(),
                            ),
                            fps,
                        );
                    }
                    if let Ok(png) =
                        encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height)
                    {
                        let payload = PreviewFrame {
                            transport: PlaybackTransport::from(state.playback.lock().transport),
                            width: rendered.width,
                            height: rendered.height,
                            png_base64: base64::engine::general_purpose::STANDARD.encode(&png),
                        };
                        let _ = app.emit("octavius://preview-frame", payload);
                    }
                }
                Err(_) => {}
            }
        }
    });
}

/// Tauri entry point shared with `main.rs`.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(AppState::new())
        .setup(|app| {
            spawn_playback_clock(app.handle().clone());
            spawn_render_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            octavius_ping,
            octavius_versions,
            octavius_new_project,
            octavius_probe_media,
            octavius_pick_media,
            octavius_project_save,
            octavius_project_load,
            octavius_import_media,
            octavius_extract_thumbnail,
            octavius_dispatch,
            octavius_undo,
            octavius_redo,
            octavius_undo_redo_state,
            octavius_get_project,
            octavius_get_media,
            octavius_runtime_status,
            octavius_playback_play,
            octavius_playback_pause,
            octavius_playback_stop,
            octavius_playback_seek,
            octavius_playback_step_frame,
            octavius_playback_set_rate,
            octavius_playback_set_loop,
            octavius_playback_get_transport,
            octavius_playback_tick,
            octavius_playback_sync_from_store,
            octavius_evaluate_scene,
            octavius_evaluate_scene_at_playhead,
            octavius_render_frame,
            octavius_preview_config,
            octavius_preview_get_config,
            octavius_audio_load,
            octavius_audio_play,
            octavius_audio_pause,
            octavius_audio_seek,
            octavius_audio_set_volume,
            octavius_audio_playhead,
            octavius_audio_is_active,
            octavius_cache_stats,
            octavius_cache_clear,
            octavius_cache_set_capacity,
            octavius_cache_invalidate,
            octavius_cache_tier,
            octavius_export_start,
            octavius_export_status,
            octavius_export_cancel,
            octavius_export_clear,
        ])
        .run(tauri::generate_context!())
        .expect("octavius tauri shell failed to run");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_is_stable() {
        assert_eq!(octavius_ping(), "octavius-ok");
    }

    #[test]
    fn versions_match_protocol_1_0() {
        assert_eq!(octavius_versions().protocol, "1.0");
    }

    #[test]
    fn new_project_serializes_from_engine() {
        // `octavius_new_project` now needs managed state, so assert the engine
        // contract it relies on directly: the empty project is a bare TS-shaped
        // `Project` with the expected top-level keys.
        let p = octavius_core::create_empty_project("x");
        let v = serde_json::to_value(&p).unwrap();
        assert!(v.get("clips").is_some());
        assert!(v.get("tracks").is_some());
        assert!(v.get("sequences").is_some());
    }

    #[test]
    fn probe_missing_file_reports_error_without_panic() {
        let r = octavius_probe_media("Z:/definitely/not/here/clip.mp4".to_string());
        assert!(r.error.is_some());
    }

    #[test]
    fn app_state_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<AppState>();
    }

    #[test]
    fn audio_sink_starts_inactive_and_survives_transport_calls() {
        // Phase 10: the managed audio sink must be inert until a project's PCM
        // is loaded, and must never panic or open a device in that state (the
        // `play()` path returns early on an empty buffer).
        let app = AppState::new();
        assert!(
            !app.audio.lock().is_active(),
            "no PCM loaded => sink inactive"
        );
        {
            let mut a = app.audio.lock();
            a.seek(1234.0);
            a.set_volume(0.5);
            a.play();
            a.pause();
        }
        assert!(!app.audio.lock().is_active(), "still inactive after calls");
    }

    #[test]
    fn frame_cache_starts_empty_and_round_trips_a_frame() {
        // Phase 11: the managed cache must start empty at the default capacity
        // and actually retain a stored frame (the render loop depends on this).
        let app = AppState::new();
        {
            let c = app.frame_cache.lock();
            assert!(c.is_empty());
            assert_eq!(60, c.capacity());
        }
        let key = FrameKey::new(0, 64, 64);
        let bytes = 64 * 64 * 4;
        app.frame_cache
            .lock()
            .insert(key, RgbaFrame::new(64, 64, vec![1u8; bytes]), 30.0);

        let c = app.frame_cache.lock();
        assert_eq!(1, c.len());
        assert!(c.contains(key));
        assert_eq!(bytes, c.byte_len());
        // A cached frame's span reads as "cached" (yellow), not baked (green).
        assert_eq!(
            octavius_playback::frame_cache::CacheTier::Cached,
            c.tier_at(10.0)
        );
        assert_eq!(
            octavius_playback::frame_cache::CacheTier::Uncached,
            c.tier_at(10_000.0)
        );
    }

    #[test]
    fn export_queue_starts_empty_and_round_trips_a_job() {
        // Phase 13: the render-queue panel binds to `octavius_export_status`,
        // which returns engine `ExportJob`s. Assert the shell's queue starts
        // empty and can hold a submitted job with its render params attached.
        let app = AppState::new();
        assert!(app.export.lock().manager.jobs().is_empty());
        assert!(!app.export.lock().manager.has_running());

        let id = {
            let mut q = app.export.lock();
            let id = q.manager.submit("out.mp4");
            q.manager.set_output(&id, "/tmp/out.mp4");
            q.requests.insert(
                id.clone(),
                ExportRequest {
                    output_path: "/tmp/out.mp4".to_string(),
                    asset_dir: PathBuf::from("/tmp"),
                    fps: 30,
                    width: 0,
                    height: 0,
                },
            );
            id
        };

        let q = app.export.lock();
        assert_eq!(1, q.manager.len());
        let job = q.manager.get(&id).expect("job exists");
        assert_eq!(Some("/tmp/out.mp4".to_string()), job.output);
        assert_eq!(1, q.requests.len(), "params travel with the job");
    }

    #[test]
    fn queued_exports_run_one_at_a_time_and_can_be_cancelled() {
        // The shell spawns one worker; `start_next` must refuse to start a
        // second render while the first is running, and a queued job that the
        // user cancels must never run.
        let app = AppState::new();
        let mut q = app.export.lock();
        let a = q.manager.submit("a.mp4");
        let b = q.manager.submit("b.mp4");

        assert_eq!(Some(a.clone()), q.manager.start_next());
        assert_eq!(None, q.manager.start_next(), "single-flight: one render");

        assert!(q.manager.request_cancel(&b), "queued job can be cancelled");
        q.manager.finish(&a, "/out/a.mp4");
        assert_eq!(
            None,
            q.manager.start_next(),
            "the cancelled job must not run"
        );
    }

    #[test]
    fn export_events_carry_job_identity_and_outcome() {
        // The emit payloads are the only channel the UI gets during a
        // background export — assert their wire shape (a rename here silently
        // breaks the queue panel).
        let p = serde_json::to_value(ExportProgress {
            job_id: "j1".to_string(),
            name: "out.mp4".to_string(),
            progress_0_1: 0.5,
        })
        .unwrap();
        assert_eq!("j1", p["job_id"]);
        assert_eq!(0.5, p["progress_0_1"]);

        let d = serde_json::to_value(ExportDone {
            job_id: "j1".to_string(),
            name: "out.mp4".to_string(),
            ok: false,
            cancelled: true,
            output: "/out/x.mp4".to_string(),
            error: Some("export cancelled".to_string()),
        })
        .unwrap();
        assert_eq!(true, d["cancelled"]);
        assert_eq!(false, d["ok"]);
        assert_eq!("export cancelled", d["error"]);
    }

    #[test]
    fn playback_clock_mirrors_into_store_on_tick() {
        // Exercises the exact mirror path the playback commands use, without a
        // Tauri runtime: drive the engine, mirror into the store, assert the
        // authoritative playhead advanced.
        let app = AppState::new();
        {
            let mut pb = app.playback.lock();
            pb.play(1000.0);
        }
        {
            let mut s = app.store.lock();
            s.dispatch(EditorCommand::SetPlaying { playing: true });
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: app.playback.lock().transport.playhead_ms,
            });
        }
        let before = app.store.lock().project.ui.playhead_time;
        {
            let mut pb = app.playback.lock();
            pb.tick(500.0, 1000.0);
        }
        {
            let mut s = app.store.lock();
            s.dispatch(EditorCommand::SetPlayhead {
                timeMs: app.playback.lock().transport.playhead_ms,
            });
        }
        let after = app.store.lock().project.ui.playhead_time;
        assert!(after > before, "playhead must advance on tick");
        assert!(
            (after - 500.0).abs() < 1e-6,
            "playhead ~= 500ms after one 500ms tick, got {after}"
        );
    }

    #[test]
    fn scene_evaluation_runs_on_empty_project() {
        // Bridges the Phase 7 evaluation path without a Tauri runtime: evaluate
        // the default empty project at t=0 and confirm the native
        // `evaluate_scene` pipeline returns a well-formed frame (no clips,
        // defined background) rather than panicking. Uses the same calls the
        // commands make.
        let app = AppState::new();
        let frame = {
            let s = app.store.lock();
            evaluate_scene(&s.project, 0.0)
        };
        let view = evaluated_frame_to_view(&frame);
        assert_eq!(view.time_ms, 0.0);
        assert!(view.clips.is_empty(), "empty project has no active clips");
        assert!(
            view.background_color.is_some(),
            "scene must carry a background color"
        );
    }

    #[test]
    fn render_frame_produces_rgba_of_expected_size() {
        // Bridges the Phase 8 render path without a Tauri runtime: render the
        // empty project at t=0 and confirm the native renderer produces an
        // RGBA buffer of exactly width*height*4 and that it encodes to a valid
        // PNG. Real scene/effect/transition rendering is covered by the
        // octavius-playback renderer tests; this proves the shell bridge drives
        // the existing pipeline.
        let app = AppState::new();
        let rendered = {
            let s = app.store.lock();
            octavius_playback::scene::render_monitor(&s.project, 0.0, 64, 64).unwrap()
        };
        assert_eq!(rendered.width, 64);
        assert_eq!(rendered.height, 64);
        assert_eq!(rendered.rgba.len(), (64 * 64 * 4) as usize);
        let png = encode_rgba_to_png(&rendered.rgba, rendered.width, rendered.height).unwrap();
        assert!(png.len() > 8 && &png[1..4] == b"PNG", "encoded bytes must be a PNG");
    }

    #[test]
    fn preview_config_defaults_and_updates() {
        // The render loop is gated by `preview.enabled` (off by default) so the
        // verified transport behavior is unchanged until the UI opts in.
        let app = AppState::new();
        assert!(!app.preview.lock().enabled);
        assert_eq!(app.preview.lock().width, 640);
        let mut p = app.preview.lock();
        p.enabled = true;
        p.width = 800;
        p.height = 450;
        drop(p);
        assert!(app.preview.lock().enabled);
        assert_eq!(app.preview.lock().width, 800);
    }
}
