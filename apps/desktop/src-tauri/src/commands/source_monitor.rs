//! Source Monitor session commands (`octavius_source_open` … `step_frame`).
//!
//! Stream-surface commands (status/attach/detach/ack/fetched) live in
//! `commands/source_stream.rs`; DTOs in `commands/source_monitor_dto.rs`;
//! audio audition helpers in `commands/source_audio.rs`. Source commands
//! NEVER touch the Program transport, playhead, or program audio session
//! beyond the single-owner pause on source play (Phase 1b exclusivity).

use std::sync::Arc;
use std::time::Duration;

use tauri::{command, AppHandle, Manager};

use crate::commands::source_audio::{
    audio_only_snapshot, core_for, dispose_source_audio, install_source_audio,
    pause_program_audio, resolve_source_path, snapshot_of, source_audio_pause,
    source_audio_play, source_audio_playhead, source_audio_seek,
};
use crate::commands::source_monitor_dto::{
    probe_streams, SourceClockSnapshot, SourceOpenResult,
};
use crate::source_monitor::{spawn_pump, SourceClock, SourceCore, SourceSessionHandle};
use crate::AppState;

/// Open (or replace) the active source session for one project asset.
/// Previous video session stays intact if the provider fails to open; a
/// missing/unresolvable file yields an explicit offline result.
#[command]
pub async fn octavius_source_open(
    app: AppHandle,
    asset_id: String,
    restore_position_ms: Option<f64>,
) -> Result<SourceOpenResult, String> {
    let (kind, native_hint, asset_ref, duration_s, asset_fps, asset_w, asset_h, streams) = {
        let state = app.state::<AppState>();
        let project = state.store.lock().project.clone();
        let asset = project
            .media_assets
            .iter()
            .find(|a| a.id == asset_id)
            .ok_or_else(|| format!("unknown media asset: {asset_id}"))?;
        (
            asset.kind.clone(),
            asset.native_path.clone().unwrap_or_default(),
            asset.asset_ref.clone().unwrap_or_default(),
            asset.duration.unwrap_or(0.0),
            asset.fps.unwrap_or(0.0),
            asset.width.unwrap_or(0),
            asset.height.unwrap_or(0),
            probe_streams(asset.probe.as_ref()),
        )
    };

    let resolved_path = {
        let state = app.state::<AppState>();
        resolve_source_path(&state, &asset_id, &asset_ref, &native_hint)?
    };
    let path = match resolved_path {
        Some(p) if p.exists() => p,
        other => {
            let state = app.state::<AppState>();
            let generation = {
                let mut guard = state.source_monitor.lock();
                let _ = guard.take_current();
                guard.bump_generation()
            };
            dispose_source_audio(&state);
            let message = match &other {
                Some(p) => format!("media file not found: {}", p.display()),
                None => "no native file resolvable for this asset".to_string(),
            };
            return Ok(SourceOpenResult {
                session_id: None,
                asset_id,
                availability: "offline".to_string(),
                duration_ms: duration_s * 1000.0,
                fps: asset_fps,
                width: asset_w,
                height: asset_h,
                generation,
                audio_available: false,
                streams,
                position_ms: 0.0,
                error: Some(message),
            });
        }
    };

    // Audio-only assets: audition session only, no video core (Phase 1b).
    if kind == "audio" {
        let state = app.state::<AppState>();
        {
            let mut guard = state.source_monitor.lock();
            let _ = guard.take_current();
            guard.bump_generation();
        }
        dispose_source_audio(&state);
        let install_app = app.clone();
        let install_path = path.clone();
        let install_fps = asset_fps;
        let installed = tauri::async_runtime::spawn_blocking(move || {
            let st = install_app.state::<AppState>();
            let dir = st.sync_project_assets()?;
            install_source_audio(&st, &install_path, duration_s * 1000.0, install_fps, 0, 0, &dir)
        })
        .await
        .map_err(|e| e.to_string())?;
        let (session_id, duration_out, audio_available) = match installed {
            Ok(d) => {
                let mut guard = state.source_monitor.lock();
                let id = guard.next_session_id();
                guard.audio_session_id = Some(id.clone());
                guard.audio_duration_ms = d;
                guard.audio_fps = if asset_fps > 0.0 { asset_fps } else { 25.0 };
                (Some(id), d, true)
            }
            Err(e) => {
                tracing::warn!(target: "source_monitor", "source audio install failed: {e}");
                (None, duration_s * 1000.0, false)
            }
        };
        let generation = state.source_monitor.lock().generation();
        return Ok(SourceOpenResult {
            session_id,
            asset_id,
            availability: "audio-only".to_string(),
            duration_ms: duration_out,
            fps: asset_fps,
            width: 0,
            height: 0,
            generation,
            audio_available,
            streams,
            position_ms: 0.0,
            error: None,
        });
    }

    let open_app = app.clone();
    let clip_key = format!("source:{asset_id}");
    let provider_path = path.clone();
    let opened = tauri::async_runtime::spawn_blocking(move || {
        let state = open_app.state::<AppState>();
        crate::media_providers::open_provider_with_timeout(
            &provider_path,
            Duration::from_secs(30),
            &clip_key,
            state.media.decode_config(),
        )
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())??;
    let (provider_w, provider_h) = opened.dimensions();
    let provider_duration = opened.duration_ms();
    let provider_fps = opened.fps();

    let duration_ms = if provider_duration > 0.0 { provider_duration } else { duration_s * 1000.0 };
    let fps = if provider_fps > 0.0 { provider_fps } else if asset_fps > 0.0 { asset_fps } else { 25.0 };
    let width = if provider_w > 0 { provider_w } else { asset_w };
    let height = if provider_h > 0 { provider_h } else { asset_h };
    let position_ms = restore_position_ms.unwrap_or(0.0).clamp(0.0, duration_ms.max(0.0));

    let state = app.state::<AppState>();
    let (session_id, core, generation) = {
        let mut guard = state.source_monitor.lock();
        let _ = guard.take_current();
        let generation = guard.bump_generation();
        let session_id = guard.next_session_id();
        let core = Arc::new(SourceCore {
            provider: opened,
            clock: std::sync::Mutex::new(SourceClock::new(position_ms)),
            stop: std::sync::atomic::AtomicBool::new(false),
            generation,
            duration_ms,
            fps,
            request: std::sync::Mutex::new(None),
            next_request: std::sync::atomic::AtomicU64::new(0),
        });
        let pump = spawn_pump(Arc::clone(&core), Arc::clone(&state.source_frame_stream));
        guard.current = Some(SourceSessionHandle {
            session_id: session_id.clone(),
            asset_id: asset_id.clone(),
            core: Arc::clone(&core),
            pump,
        });
        (session_id, core, generation)
    };
    // First still at the restored position (best effort).
    let stream = Arc::clone(&state.source_frame_stream);
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let _ = core.send_at(&stream, position_ms);
    })
    .await;

    // Best-effort source audio (Phase 1b): failure leaves video silent,
    // never fails the open.
    let audio_available = {
        let audio_app = app.clone();
        let audio_path = path.clone();
        let audio_session_id = session_id.clone();
        let result = tauri::async_runtime::spawn_blocking(move || {
            let st = audio_app.state::<AppState>();
            let dir = st.sync_project_assets()?;
            install_source_audio(&st, &audio_path, duration_ms, fps, width, height, &dir)
        })
        .await;
        match result {
            Ok(Ok(_)) => {
                state.source_monitor.lock().audio_session_id = Some(audio_session_id);
                true
            }
            Ok(Err(e)) => {
                tracing::warn!(target: "source_monitor", "source audio install failed: {e}");
                false
            }
            Err(e) => {
                tracing::warn!(target: "source_monitor", "source audio install task failed: {e}");
                false
            }
        }
    };

    Ok(SourceOpenResult {
        session_id: Some(session_id),
        asset_id,
        availability: "online".to_string(),
        duration_ms,
        fps,
        width,
        height,
        generation,
        audio_available,
        streams,
        position_ms,
        error: None,
    })
}

#[command]
pub fn octavius_source_close(app: AppHandle, session_id: String) -> Result<(), String> {
    let state = app.state::<AppState>();
    let is_audio_only = {
        let guard = state.source_monitor.lock();
        guard.current.is_none() && guard.audio_session_id.as_deref() == Some(session_id.as_str())
    };
    if is_audio_only {
        dispose_source_audio(&state);
        state.source_monitor.lock().audio_session_id = None;
        return Ok(());
    }
    {
        let mut guard = state.source_monitor.lock();
        if guard.current.as_ref().map(|h| h.session_id.as_str()) == Some(session_id.as_str()) {
            let _ = guard.take_current();
        }
    }
    dispose_source_audio(&state);
    let mut guard = state.source_monitor.lock();
    if guard.audio_session_id.as_deref() == Some(session_id.as_str()) {
        guard.audio_session_id = None;
    }
    Ok(())
}

#[command]
pub fn octavius_source_play(
    app: AppHandle,
    session_id: String,
    rate: Option<f64>,
) -> Result<SourceClockSnapshot, String> {
    let state = app.state::<AppState>();
    let rate = match rate {
        Some(r) if r != 0.0 => r,
        _ => 1.0,
    };
    if let Some(mut snap) = audio_only_snapshot(&state, &session_id) {
        pause_program_audio(&state);
        if rate < 0.0 {
            source_audio_pause(&state);
            snap.playing = false;
        } else {
            source_audio_play(
                &state,
                source_audio_playhead(&state).unwrap_or(snap.position_ms),
                rate,
            );
            snap.playing = true;
            snap.rate = rate;
        }
        return Ok(snap);
    }
    let core = core_for(&state, &session_id)?;
    let (position_ms, rate) = {
        let mut clock = core.clock.lock().map_err(|e| e.to_string())?;
        clock.rate = rate;
        if clock.rate > 0.0 && clock.position_ms >= core.duration_ms {
            clock.position_ms = 0.0;
        }
        clock.playing = true;
        (clock.position_ms, clock.rate)
    };
    if rate < 0.0 {
        source_audio_pause(&state);
    } else {
        pause_program_audio(&state);
        source_audio_play(&state, position_ms, rate);
    }
    Ok(snapshot_of(&session_id, &core))
}

#[command]
pub fn octavius_source_pause(
    app: AppHandle,
    session_id: String,
) -> Result<SourceClockSnapshot, String> {
    let state = app.state::<AppState>();
    if let Some(mut snap) = audio_only_snapshot(&state, &session_id) {
        source_audio_pause(&state);
        snap.playing = false;
        snap.position_ms = source_audio_playhead(&state).unwrap_or(snap.position_ms);
        return Ok(snap);
    }
    let core = core_for(&state, &session_id)?;
    {
        let mut clock = core.clock.lock().map_err(|e| e.to_string())?;
        clock.playing = false;
    }
    source_audio_pause(&state);
    Ok(snapshot_of(&session_id, &core))
}

#[command]
pub async fn octavius_source_seek(
    app: AppHandle,
    session_id: String,
    position_ms: f64,
) -> Result<SourceClockSnapshot, String> {
    let state = app.state::<AppState>();
    if let Some(mut snap) = audio_only_snapshot(&state, &session_id) {
        let clamped = position_ms.clamp(0.0, snap.duration_ms.max(0.0));
        source_audio_seek(&state, clamped);
        snap.position_ms = clamped;
        return Ok(snap);
    }
    let core = core_for(&state, &session_id)?;
    let clamped = {
        let mut clock = core.clock.lock().map_err(|e| e.to_string())?;
        clock.seek(position_ms, core.duration_ms);
        clock.position_ms
    };
    let stream = Arc::clone(&state.source_frame_stream);
    let target = Arc::clone(&core);
    let request_id = core.accept_request(clamped);
    tauri::async_runtime::spawn_blocking(move || {
        target.send_requested_at(&stream, request_id, clamped);
    });
    source_audio_seek(&state, clamped);
    Ok(snapshot_of(&session_id, &core))
}

#[command]
pub async fn octavius_source_step_frame(
    app: AppHandle,
    session_id: String,
    frames: i64,
) -> Result<SourceClockSnapshot, String> {
    let state = app.state::<AppState>();
    if let Some(mut snap) = audio_only_snapshot(&state, &session_id) {
        source_audio_pause(&state);
        let fps = {
            let guard = state.source_monitor.lock();
            if guard.audio_fps > 0.0 { guard.audio_fps } else { 25.0 }
        };
        let step_ms = frames as f64 * 1000.0 / fps;
        let clamped = (snap.position_ms + step_ms).clamp(0.0, snap.duration_ms.max(0.0));
        source_audio_seek(&state, clamped);
        snap.position_ms = clamped;
        snap.playing = false;
        return Ok(snap);
    }
    let core = core_for(&state, &session_id)?;
    let clamped = {
        let mut clock = core.clock.lock().map_err(|e| e.to_string())?;
        clock.playing = false;
        clock.step_frames(frames, core.fps, core.duration_ms);
        clock.position_ms
    };
    let stream = Arc::clone(&state.source_frame_stream);
    let target = Arc::clone(&core);
    let request_id = core.accept_request(clamped);
    tauri::async_runtime::spawn_blocking(move || {
        target.send_requested_at(&stream, request_id, clamped);
    });
    source_audio_pause(&state);
    source_audio_seek(&state, clamped);
    Ok(snapshot_of(&session_id, &core))
}
