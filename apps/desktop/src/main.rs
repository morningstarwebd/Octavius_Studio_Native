//! Octavius Studio Native — Desktop entry point
//!
//! Single integrated Rust binary: no browser, no Next.js, no localhost
//! HTTP/WebSocket for local work. Every edit dispatches through the Rust
//! engine store (`AppState::dispatch` → commands → reducer); the SAME
//! snapshot feeds the native `Player` (real wgpu preview) and the in-process
//! `ExportManager`. Slint owns chrome, dialogs and shortcuts.

use anyhow::Result;
use octavius_app::app_state::{AppState, UiHint};
use octavius_app::export_manager::{
    ExportJob, ExportManager, ExportPreset, ExportProgress, ExportRuntimeConfig,
};
use octavius_core::commands::EditorCommand;
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackType, Transform};
use octavius_media::registry::AssetRegistry;
use slint::{ComponentHandle, Image, Timer, TimerMode};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use tracing_subscriber::EnvFilter;

slint::include_modules!();

/// UI-thread app context: everything Slint callbacks touch.
struct App {
    state: AppState,
    export_cancel: Arc<AtomicBool>,
    export_running: Arc<AtomicBool>,
    export_rx: Mutex<Option<mpsc::Receiver<ExportProgress>>>,
    export_tx: mpsc::Sender<ExportProgress>,
}

fn main() -> Result<()> {
    let filter = EnvFilter::try_from_env("OCTAVIUS_LOG")
        .unwrap_or_else(|_| EnvFilter::new("info,native=info,octavius=info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
    tracing::info!("Octavius Studio Native — startup");

    let mut state = AppState::new()?;
    match state.recover_autosave() {
        Ok(true) => tracing::info!("Recovered autosaved project"),
        Ok(false) => {}
        Err(e) => tracing::warn!("Autosave recovery failed: {e}"),
    }
    if !state.has_project() {
        state.new_project("Untitled Project");
    }

    let (export_tx, export_rx) = mpsc::channel::<ExportProgress>();
    let app = Rc::new(Mutex::new(App {
        state,
        export_cancel: Arc::new(AtomicBool::new(false)),
        export_running: Arc::new(AtomicBool::new(false)),
        export_rx: Mutex::new(Some(export_rx)),
        export_tx,
    }));

    let window = MainWindow::new().expect("Slint window");
    bind_callbacks(&window, &app);
    start_timers(&window, &app);
    sync_all(&window, &app);

    window.run()?;

    // Clean shutdown: final autosave + player stop (Drop handles the rest).
    if let Ok(a) = app.lock() {
        let _ = a.state.autosave();
        a.state.player.shutdown();
    }
    Ok(())
}

// ───────────────────────────── UI sync helpers ─────────────────────────────

fn sync_all(window: &MainWindow, app: &Rc<Mutex<App>>) {
    let Ok(a) = app.lock() else { return };
    sync_props(window, &a.state);
}

fn sync_props(window: &MainWindow, state: &AppState) {
    if let Some(proj) = state.project() {
        window.set_project_name(proj.meta.name.clone().into());
        window.set_has_project(true);
        window.set_track_count(proj.tracks.len() as i32);
        window.set_clip_count(proj.clips.len() as i32);
    } else {
        window.set_has_project(false);
    }
    window.set_playhead_text(
        format_time(state.player.position_ms(), state.player.duration_ms()).into(),
    );
    window.set_is_playing(state.player.is_playing());
}

fn set_status(window: &MainWindow, msg: &str) {
    window.set_status_text(msg.into());
    tracing::info!("[UI] {msg}");
}

/// Dispatch a command and propagate to the preview exactly the way state →
/// evaluation → preview must (single source of truth).
fn dispatch(window: &MainWindow, app: &Rc<Mutex<App>>, cmd: EditorCommand) {
    let mut guard = match app.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    match guard.state.dispatch(cmd) {
        Ok(UiHint::ContentChanged) => {
            set_status(window, "Project updated — preview reloaded");
        }
        Ok(UiHint::PlayheadChanged) => {}
        Ok(_) => {}
        Err(e) => {
            set_status(window, &format!("Command failed: {e}"));
        }
    }
    drop(guard);
    sync_all(window, app);
}

// ───────────────────────────── callbacks ─────────────────────────────

fn bind_callbacks(window: &MainWindow, app: &Rc<Mutex<App>>) {
    // File lifecycle
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_new_project(move || {
            if let (Some(w), Ok(mut a)) = (w.upgrade(), app.lock()) {
                a.state.new_project("Untitled Project");
                set_status(&w, "New project created");
                sync_props(&w, &a.state);
            }
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_open_project(move || {
            let Some(path) = rfd::FileDialog::new()
                .add_filter("Octavius Project", &["octproj"])
                .add_filter("All files", &["*"])
                .pick_file()
            else {
                return;
            };
            if let (Some(w), Ok(mut a)) = (w.upgrade(), app.lock()) {
                match a.state.open_project(&path) {
                    Ok(()) => {
                        set_status(&w, &format!("Opened {}", path.display()));
                        sync_props(&w, &a.state);
                    }
                    Err(e) => set_status(&w, &format!("Open failed: {e}")),
                }
            }
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_save_project(move || {
            if let (Some(w), Ok(mut a)) = (w.upgrade(), app.lock()) {
                let needs_dialog = a.state.current_project_path.is_none();
                let result = if needs_dialog {
                    match pick_save_path() {
                        Some(p) => a.state.save_project_as(&p),
                        None => return,
                    }
                } else {
                    a.state.save_project()
                };
                match result {
                    Ok(()) => set_status(
                        &w,
                        &format!(
                            "Saved {}",
                            a.state.current_project_path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()
                        ),
                    ),
                    Err(e) => set_status(&w, &format!("Save failed: {e}")),
                }
            }
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_save_project_as(move || {
            let Some(path) = pick_save_path() else { return };
            if let (Some(w), Ok(mut a)) = (w.upgrade(), app.lock()) {
                match a.state.save_project_as(&path) {
                    Ok(()) => set_status(&w, &format!("Saved {}", path.display())),
                    Err(e) => set_status(&w, &format!("Save failed: {e}")),
                }
            }
        });
    }

    // Media import → native registry → clips via commands
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_import_media(move || {
            let Some(paths) = rfd::FileDialog::new()
                .add_filter(
                    "Media",
                    &["mp4", "mov", "avi", "mkv", "webm", "m4v",
                       "mp3", "wav", "ogg", "flac", "m4a",
                       "jpg", "jpeg", "png", "gif", "webp", "bmp"],
                )
                .add_filter("All files", &["*"])
                .pick_files()
            else {
                return;
            };
            if let (Some(w), Ok(mut a)) = (w.upgrade(), app.lock()) {
                let n = import_media(&mut a.state, &w, paths);
                if n > 0 {
                    set_status(&w, &format!("Imported {n} clip(s) from native media library"));
                }
                sync_props(&w, &a.state);
            }
        });
    }

    // Export (background thread + progress channel; UI stays responsive)
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_export_project(move || {
            let Some(out) = rfd::FileDialog::new()
                .add_filter("MP4 video", &["mp4"])
                .set_file_name("export.mp4")
                .save_file()
            else {
                return;
            };
            let (Some(win), Ok(a)) = (w.upgrade(), app.lock()) else { return };
            let project = match a.state.project() {
                Some(p) => p,
                None => {
                    set_status(&win, "No project to export");
                    return;
                }
            };
            if a.export_running.load(Ordering::SeqCst) {
                set_status(&win, "An export is already running");
                return;
            }
            a.export_running.store(true, Ordering::SeqCst);
            a.export_cancel.store(false, Ordering::SeqCst);
            win.set_exporting(true);
            win.set_export_progress(0.0);
            set_status(&win, "Export started — in-process native pipeline");

            let cfg = ExportRuntimeConfig {
                assets_dir: a.state.app_data.paths.assets.clone(),
                font_cache_dir: a.state.app_data.paths.fonts.clone(),
            };
            let tx = a.export_tx.clone();
            let cancel = a.export_cancel.clone();
            let running = a.export_running.clone();
            let job = ExportJob {
                id: uuid::Uuid::new_v4().to_string(),
                preset: ExportPreset::h264_1080p(),
                output_path: out.clone(),
                project,
            };
            std::thread::spawn(move || {
                let mgr = ExportManager::with_cancel(cancel.clone());
                let res = mgr.run(job, &cfg, |p| {
                    let _ = tx.send(p.clone());
                });
                running.store(false, Ordering::SeqCst);
                match res {
                    Ok(r) => {
                        tracing::info!("[EXPORT] done → {}", r.output_path.display());
                        let _ = tx.send(ExportProgress {
                            job_id: "final".into(),
                            stage: "completed".into(),
                            percent: 100.0,
                            frame_index: Some(r.frames),
                            total_frames: Some(r.frames),
                            message: format!(
                                "Exported to {} ({} frames, {} backend)",
                                r.output_path.display(),
                                r.frames,
                                r.backend
                            ),
                        });
                    }
                    Err(e) => {
                        let cancelled = cancel.load(Ordering::SeqCst);
                        tracing::error!("[EXPORT] failed: {e}");
                        let _ = tx.send(ExportProgress {
                            job_id: "final".into(),
                            stage: if cancelled { "cancelled".into() } else { "failed".into() },
                            percent: 0.0,
                            frame_index: None,
                            total_frames: None,
                            message: if cancelled {
                                "Export cancelled".into()
                            } else {
                                format!("Export failed: {e}")
                            },
                        });
                    }
                }
            });
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_cancel_export(move || {
            if let (Some(win), Ok(a)) = (w.upgrade(), app.lock()) {
                a.export_cancel.store(true, Ordering::SeqCst);
                set_status(&win, "Cancellation requested…");
            }
        });
    }

    // Transport — all routed through the native player
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_play_pause(move || {
            if let (Some(win), Ok(a)) = (w.upgrade(), app.lock()) {
                a.state.player.toggle();
                win.set_is_playing(a.state.player.is_playing());
            }
        });
    }
    {
        let app = app.clone();
        window.on_seek_begin(move || {
            if let Ok(a) = app.lock() {
                a.state.player.seek_ms(0.0);
                a.state.player.refresh();
            }
        });
    }
    {
        let app = app.clone();
        window.on_seek_end(move || {
            if let Ok(a) = app.lock() {
                let dur = a.state.player.duration_ms();
                a.state.player.seek_ms(dur);
                a.state.player.refresh();
            }
        });
    }
    {
        let app = app.clone();
        window.on_frame_prev(move || {
            if let Ok(a) = app.lock() {
                a.state.player.step_frames(-1);
            }
        });
    }
    {
        let app = app.clone();
        window.on_frame_next(move || {
            if let Ok(a) = app.lock() {
                a.state.player.step_frames(1);
            }
        });
    }

    // Marks (I/O shortcuts)
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_mark_in(move || {
            let Some(win) = w.upgrade() else { return };
            let (ms, out) = match app.lock() {
                Ok(a) => (a.state.player.position_ms(), a.state.project().and_then(|p| p.ui.mark_out)),
                Err(_) => return,
            };
            let out_ms = out.unwrap_or(0.0);
            // dispatch() takes the lock itself — do not hold it here.
            dispatch(&win, &app, EditorCommand::SetMarkIn { ms: Some(ms) });
            if let Ok(a) = app.lock() {
                apply_mark_loop(&a.state, ms, out_ms);
            }
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_mark_out(move || {
            let Some(win) = w.upgrade() else { return };
            let (ms, inn) = match app.lock() {
                Ok(a) => (a.state.player.position_ms(), a.state.project().and_then(|p| p.ui.mark_in)),
                Err(_) => return,
            };
            let in_ms = inn.unwrap_or(0.0);
            dispatch(&win, &app, EditorCommand::SetMarkOut { ms: Some(ms) });
            if let Ok(a) = app.lock() {
                apply_mark_loop(&a.state, in_ms, ms);
            }
        });
    }
}

fn apply_mark_loop(a: &AppState, in_ms: f64, out_ms: f64) {
    let region = if out_ms > in_ms && out_ms > 0.0 {
        Some((in_ms, out_ms))
    } else {
        None
    };
    a.player.set_loop(region);
}

fn pick_save_path() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Octavius Project", &["octproj"])
        .set_file_name("Untitled.octproj")
        .save_file()
}

// ───────────────────────────── media import ─────────────────────────────

/// Import native files: hash → durable library → probe → registry → clips.
/// Everything goes through engine commands (Rule B: the UI mutates nothing
/// directly). Returns the number of clips created.
fn import_media(state: &mut AppState, _window: &MainWindow, paths: Vec<PathBuf>) -> usize {
    let assets_root = state.app_data.paths.assets.clone();
    let mut registry = match AssetRegistry::open(&assets_root) {
        Ok(r) => r,
        Err(e) => {
            tracing::error!("[IMPORT] registry open failed: {e}");
            return 0;
        }
    };
    let mut created = 0usize;
    for path in &paths {
        let entry = match registry.import(path) {
            Ok(e) => e,
            Err(e) => {
                tracing::warn!("[IMPORT] failed for {}: {e}", path.display());
                continue;
            }
        };
        // 1. upload record
        let _ = state.dispatch(EditorCommand::AddUpload {
            upload: octavius_core::model::UploadEntry {
                id: uuid::Uuid::new_v4().to_string(),
                file_name: entry.file_name.clone(),
                file_path: entry.stored_path.clone(),
                asset_id: Some(entry.asset_id.to_string()),
                size: entry.file_size,
            },
        });

        // 2. find or create a fitting track
        let track = match &entry.probe {
            p if p.has_video => ensure_track(state, TrackType::Video, "V"),
            _ => ensure_track(state, TrackType::Audio, "A"),
        };
        let Some(track) = track else { continue };

        // 3. build the clip
        let dur = entry.probe.duration_ms.unwrap_or(5000.0);
        let from = {
            let max_to = state
                .project()
                .map(|p| {
                    p.clips
                        .iter()
                        .filter(|c| c.track_id == track.id)
                        .fold(0.0f64, |m, c| m.max(c.display.to))
                })
                .unwrap_or(0.0);
            max_to
        };
        let clip = Clip {
            id: uuid::Uuid::new_v4().to_string(),
            clip_type: if entry.probe.has_video && !entry.probe.has_audio {
                if matches!(entry.probe.container.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp") {
                    ClipType::Image
                } else {
                    ClipType::Video
                }
            } else if entry.probe.has_video && entry.probe.has_audio {
                ClipType::Video
            } else {
                ClipType::Audio
            },
            track_id: track.id.clone(),
            display: TimeRange { from, to: from + dur },
            trim: TimeRange { from: 0.0, to: dur },
            transform: Transform::default(),
            details: {
                let mut m = HashMap::new();
                m.insert("src".into(), entry.asset_id.as_str().into());
                m.insert("fileName".into(), entry.file_name.as_str().into());
                m.insert("path".into(), entry.stored_path.as_str().into());
                m
            },
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: HashMap::new(),
            link_group_id: None,
            label: None,
            source_fps: entry.probe.fps,
            source_duration: entry.probe.duration_ms,
            is_merged: false,
            merged_clip_data: None,
            is_rotoscope_subject: false,
        };
        match state.dispatch(EditorCommand::AddClip { clip }) {
            Ok(_) => created += 1,
            Err(e) => tracing::warn!("[IMPORT] AddClip failed: {e}"),
        }
    }
    // Reload preview once for the whole batch (position kept).
    state.push_preview(true);
    created
}

fn ensure_track(state: &mut AppState, tt: TrackType, prefix: &str) -> Option<Track> {
    let existing: Option<Track> = state.project().and_then(|p| {
        p.tracks
            .iter()
            .filter(|t| t.track_type == tt)
            .max_by_key(|t| t.order)
            .cloned()
    });
    if let Some(t) = existing {
        return Some(t);
    }
    let count = state
        .project()
        .map(|p| p.tracks.iter().filter(|t| t.track_type == tt).count())
        .unwrap_or(0);
    let track = Track {
        id: uuid::Uuid::new_v4().to_string(),
        track_type: tt,
        order: count as u32,
        name: format!("{prefix}{}", count + 1),
        locked: false,
        muted: false,
        hidden: false,
        paired_track_id: None,
    };
    let _ = state.dispatch(EditorCommand::AddTrack { track: track.clone() });
    Some(track)
}

// ───────────────────────────── timers ─────────────────────────────

fn start_timers(window: &MainWindow, app: &Rc<Mutex<App>>) {
    let timer = Timer::default();
    let w = window.as_weak();
    let app2 = app.clone();
    timer.start(
        TimerMode::Repeated,
        Duration::from_millis(33),
        move || {
            let Some(win) = w.upgrade() else { return };
            let Ok(a) = app2.lock() else { return };

            // 1. Newest preview frame → Slint image (RGBA8).
            if let Some(frame) = a.state.player.recv_frame() {
                let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                    frame.rgba.as_ref(),
                    frame.width,
                    frame.height,
                );
                let img = Image::from_rgba8(buf);
                win.set_preview_frame(img);
                win.set_has_preview(true);
            }

            // 2. Transport readout (audio-master position).
            win.set_playhead_text(
                format_time(a.state.player.position_ms(), a.state.player.duration_ms()).into(),
            );
            win.set_is_playing(a.state.player.is_playing());

            // 3. Export progress from the worker thread.
            if let Ok(guard) = a.export_rx.lock() {
                if let Some(rx) = guard.as_ref() {
                    while let Ok(p) = rx.try_recv() {
                        win.set_export_progress((p.percent / 100.0).clamp(0.0, 1.0));
                        if p.stage == "completed" || p.stage == "failed" || p.stage == "cancelled" {
                            win.set_exporting(false);
                            set_status(&win, &p.message);
                        } else {
                            win.set_status_text(p.message.as_str().into());
                        }
                    }
                }
            }
            drop(a);
        },
    );
    // keep the timer alive
    std::mem::forget(timer);

    // Autosave every 30 s (project only — cheap, atomic).
    let autosave = Timer::default();
    let app3 = app.clone();
    autosave.start(TimerMode::Repeated, Duration::from_secs(30), move || {
        if let Ok(a) = app3.lock() {
            if a.state.has_project() {
                if let Err(e) = a.state.autosave() {
                    tracing::warn!("Autosave failed: {e}");
                }
            }
        }
    });
    std::mem::forget(autosave);
}

fn format_time(ms: f64, total_ms: f64) -> String {
    let cur_s = (ms / 1000.0).max(0.0) as u64;
    let tot_s = (total_ms / 1000.0).max(0.0) as u64;
    format!(
        "{:02}:{:02} / {:02}:{:02}",
        cur_s / 60,
        cur_s % 60,
        tot_s / 60,
        tot_s % 60
    )
}
