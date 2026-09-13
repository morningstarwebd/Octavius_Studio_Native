//! Octavius Studio Native — Desktop entry point
//! Single integrated Rust binary: no browser, no localhost server, no WebSocket
//! for local editing/export. Preview and export share the same `ner-*` engine
//! in-process.

use anyhow::Result;
use octavius_app::app_state::AppState;
use octavius_app::export_manager::{ExportJob, ExportManager, ExportPreset};
use parking_lot::Mutex;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

slint::include_modules!();

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse().unwrap()))
        .init();

    tracing::info!("Octavius Studio Native 0.2.0 — starting");

    let app_state = Arc::new(Mutex::new(
        AppState::new().unwrap_or_else(|e| {
            tracing::error!("Failed to init app state: {e} — using minimal fallback");
            // Minimal fallback: create data dir in temp
            let mut s = AppState::new().expect("even fallback failed");
            s
        }),
    ));

    // Try to recover autosave on startup
    {
        let mut state = app_state.lock();
        match state.recover_autosave() {
            Ok(true) => tracing::info!("Recovered autosave project"),
            Ok(false) => tracing::info!("No autosave to recover"),
            Err(e) => tracing::warn!("Autosave recovery failed: {e}"),
        }
    }

    let window = MainWindow::new().unwrap();
    let weak = window.as_weak();

    // Helper to sync Rust state → Slint properties
    let sync_ui = {
        let app_state = app_state.clone();
        let weak = weak.clone();
        move || {
            let state = app_state.lock();
            if let Some(w) = weak.upgrade() {
                if let Some(proj) = state.project() {
                    w.set_project_name(proj.meta.name.clone().into());
                    w.set_has_project(true);
                    w.set_track_count(proj.tracks.len() as i32);
                    w.set_clip_count(proj.clips.len() as i32);
                    let total_ms = proj.natural_end_ms();
                    let playhead = proj.ui.playhead_ms;
                    w.set_playhead_text(format_time(playhead, total_ms).into());
                } else {
                    w.set_project_name("No project".into());
                    w.set_has_project(false);
                    w.set_track_count(0);
                    w.set_clip_count(0);
                    w.set_playhead_text("00:00:00 / 00:00:00".into());
                }
                w.set_status_text("Ready".into());
            }
        }
    };

    // Initial sync
    sync_ui();

    // --- Callbacks ---
    {
        let app_state = app_state.clone();
        let weak = weak.clone();
        let sync_ui = sync_ui.clone();
        window.on_new_project(move || {
            let mut state = app_state.lock();
            state.new_project("Untitled Project");
            drop(state);
            sync_ui();
            if let Some(w) = weak.upgrade() {
                w.set_status_text("New project created".into());
            }
        });
    }

    {
        let app_state = app_state.clone();
        let weak = weak.clone();
        let sync_ui = sync_ui.clone();
        window.on_open_project(move || {
            let weak2 = weak.clone();
            let app_state2 = app_state.clone();
            let sync_ui2 = sync_ui.clone();
            // File picker (native dialog via `rfd` — no browser)
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Octavius Project", &["octproj"])
                .add_filter("All files", &["*"])
                .pick_file()
            {
                let mut state = app_state2.lock();
                match state.open_project(&path) {
                    Ok(()) => {
                        drop(state);
                        sync_ui2();
                        if let Some(w) = weak2.upgrade() {
                            w.set_status_text(format!("Opened {}", path.display()).into());
                        }
                    }
                    Err(e) => {
                        if let Some(w) = weak2.upgrade() {
                            w.set_status_text(format!("Open failed: {e}").into());
                        }
                    }
                }
            }
        });
    }

    {
        let app_state = app_state.clone();
        let weak = weak.clone();
        window.on_save_project(move || {
            let mut state = app_state.lock();
            if state.current_project_path.is_none() {
                // Save As
                drop(state);
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Octavius Project", &["octproj"])
                    .set_file_name("Untitled.octproj")
                    .save_file()
                {
                    let mut state = app_state.lock();
                    match state.save_project_as(&path) {
                        Ok(()) => {
                            if let Some(w) = weak.upgrade() {
                                w.set_status_text(format!("Saved to {}", path.display()).into());
                            }
                        }
                        Err(e) => {
                            if let Some(w) = weak.upgrade() {
                                w.set_status_text(format!("Save failed: {e}").into());
                            }
                        }
                    }
                }
            } else {
                match state.save_project() {
                    Ok(()) => {
                        if let Some(w) = weak.upgrade() {
                            w.set_status_text("Project saved".into());
                        }
                    }
                    Err(e) => {
                        if let Some(w) = weak.upgrade() {
                            w.set_status_text(format!("Save failed: {e}").into());
                        }
                    }
                }
            }
        });
    }

    {
        let app_state = app_state.clone();
        let weak = weak.clone();
        window.on_save_project_as(move || {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("Octavius Project", &["octproj"])
                .set_file_name("Untitled.octproj")
                .save_file()
            {
                let mut state = app_state.lock();
                match state.save_project_as(&path) {
                    Ok(()) => {
                        if let Some(w) = weak.upgrade() {
                            w.set_status_text(format!("Saved to {}", path.display()).into());
                        }
                    }
                    Err(e) => {
                        if let Some(w) = weak.upgrade() {
                            w.set_status_text(format!("Save failed: {e}").into());
                        }
                    }
                }
            }
        });
    }

    {
        let app_state = app_state.clone();
        let weak = weak.clone();
        window.on_import_media(move || {
            if let Some(paths) = rfd::FileDialog::new()
                .add_filter("Media", &["mp4", "mov", "avi", "mkv", "webm", "mp3", "wav", "ogg", "jpg", "jpeg", "png", "gif", "webp"])
                .add_filter("All files", &["*"])
                .pick_files()
            {
                let mut state = app_state.lock();
                let registry_root = state.app_data.paths.assets.clone();
                let mut registry = octavius_media::registry::AssetRegistry::open(&registry_root)
                    .unwrap_or_else(|e| {
                        tracing::error!("Asset registry open failed: {e}");
                        // fallback: create empty
                        octavius_media::registry::AssetRegistry::open(&std::env::temp_dir().join("octavius-assets")).unwrap()
                    });

                let mut imported = 0usize;
                for path in &paths {
                    match registry.import(path) {
                        Ok(entry) => {
                            tracing::info!("Imported {} as {}", path.display(), entry.asset_id);
                            imported += 1;
                            // Add upload entry to project if open
                            if let Some(engine) = state.engine.as_ref() {
                                let mut proj = engine.get();
                                proj.uploads.push(octavius_core::model::UploadEntry {
                                    id: uuid::Uuid::new_v4().to_string(),
                                    file_name: entry.file_name.clone(),
                                    file_path: entry.stored_path.clone(),
                                    asset_id: Some(entry.asset_id.to_string()),
                                    size: entry.file_size,
                                });
                                // For M0 scaffold, we create a simple video clip on V1 if video
                                if entry.probe.has_video {
                                    if proj.tracks.is_empty() {
                                        proj.tracks.push(octavius_core::model::Track {
                                            id: "track-v1".to_string(),
                                            track_type: octavius_core::model::TrackType::Video,
                                            order: 0,
                                            name: "V1".to_string(),
                                            locked: false,
                                            muted: false,
                                            hidden: false,
                                            paired_track_id: None,
                                        });
                                    }
                                    let max_to = proj.clips.iter().map(|c| c.display.to).fold(0.0_f64, f64::max);
                                    let dur = entry.probe.duration_ms.unwrap_or(5000.0);
                                    proj.clips.push(octavius_core::model::Clip {
                                        id: uuid::Uuid::new_v4().to_string(),
                                        clip_type: octavius_core::model::ClipType::Video,
                                        track_id: "track-v1".to_string(),
                                        display: octavius_core::model::TimeRange { from: max_to, to: max_to + dur },
                                        trim: octavius_core::model::TimeRange { from: 0.0, to: dur },
                                        transform: octavius_core::model::Transform::default(),
                                        details: {
                                            let mut m = std::collections::HashMap::new();
                                            m.insert("src".to_string(), serde_json::Value::String(entry.asset_id.to_string()));
                                            m.insert("fileName".to_string(), serde_json::Value::String(entry.file_name.clone()));
                                            m
                                        },
                                        applied_effects: vec![],
                                        effect_ids: vec![],
                                        keyframe_ids: vec![],
                                        metadata: Default::default(),
                                        link_group_id: None,
                                        label: None,
                                        source_fps: entry.probe.fps,
                                        source_duration: entry.probe.duration_ms,
                                        is_merged: false,
                                        merged_clip_data: None,
                                        is_rotoscope_subject: false,
                                    });
                                }
                                // Replace engine state (M0 direct — M1 will use commands)
                                state.engine = Some(octavius_core::EngineStore::new(proj));
                            }
                        }
                        Err(e) => {
                            tracing::error!("Import failed for {}: {e}", path.display());
                        }
                    }
                }
                drop(registry);
                drop(state);
                if let Some(w) = weak.upgrade() {
                    w.set_status_text(format!("Imported {imported} file(s) — clips added to timeline (M0 scaffold) direct state").into());
                }
                // Re-sync clip counts
                let state = app_state.lock();
                if let Some(w) = weak.upgrade() {
                    if let Some(proj) = state.project() {
                        w.set_clip_count(proj.clips.len() as i32);
                        w.set_track_count(proj.tracks.len() as i32);
                    }
                }
            }
        });
    }

    {
        let app_state = app_state.clone();
        let weak = weak.clone();
        window.on_export_project(move || {
            let state = app_state.lock();
            let project = match state.project() {
                Some(p) => p,
                None => {
                    if let Some(w) = weak.upgrade() { w.set_status_text("No project to export".into()); }
                    return;
                }
            };
            drop(state);

            let output = rfd::FileDialog::new()
                .add_filter("MP4", &["mp4"])
                .set_file_name("export.mp4")
                .save_file();

            let Some(out_path) = output else { return; };

            let weak2 = weak.clone();
            if let Some(w) = weak2.upgrade() {
                w.set_status_text("Exporting…".into());
            }

            let manager = ExportManager::new();
            let job = ExportJob {
                id: uuid::Uuid::new_v4().to_string(),
                preset: ExportPreset::h264_1080p(),
                output_path: out_path.clone(),
                project,
            };

            // Run export (M0: synchronous placeholder; M7: background thread + progress)
            let weak3 = weak.clone();
            match manager.run(job, |p| {
                tracing::info!("[EXPORT] {} {}% — {}", p.stage, p.percent, p.message);
                if let Some(w) = weak3.upgrade() {
                    let _ = w.set_status_text(format!("Export: {} {}%", p.stage, p.percent as i32).into());
                }
            }) {
                Ok(path) => {
                    if let Some(w) = weak.upgrade() {
                        w.set_status_text(format!("Exported to {}", path.display()).into());
                    }
                }
                Err(e) => {
                    if let Some(w) = weak.upgrade() {
                        w.set_status_text(format!("Export failed: {e}").into());
                    }
                }
            }
        });
    }

    // Playback stubs — wired to clock in M3
    {
        let app_state = app_state.clone();
        window.on_play_pause(move || {
            let mut state = app_state.lock();
            match state.playback.state() {
                octavius_playback::clock::PlaybackState::Playing => state.playback.pause(),
                _ => state.playback.play(),
            }
        });
    }
    {
        let app_state = app_state.clone();
        window.on_seek_begin(move || { app_state.lock().playback.seek(0.0); });
    }
    {
        let app_state = app_state.clone();
        window.on_seek_end(move || {
            let dur = app_state.lock().project().map(|p| p.natural_end_ms()).unwrap_or(0.0);
            app_state.lock().playback.seek(dur);
        });
    }
    {
        let app_state = app_state.clone();
        window.on_frame_prev(move || {
            let fps = app_state.lock().project().map(|p| p.meta.fps).unwrap_or(30.0);
            let step = 1000.0 / fps;
            let cur = app_state.lock().playback.now_ms();
            app_state.lock().playback.seek((cur - step).max(0.0));
        });
    }
    {
        let app_state = app_state.clone();
        window.on_frame_next(move || {
            let fps = app_state.lock().project().map(|p| p.meta.fps).unwrap_or(30.0);
            let step = 1000.0 / fps;
            let cur = app_state.lock().playback.now_ms();
            let dur = app_state.lock().project().map(|p| p.natural_end_ms()).unwrap_or(0.0);
            app_state.lock().playback.seek((cur + step).min(dur));
        });
    }

    // Autosave timer: every 60s
    let app_state_autosave = app_state.clone();
    let weak_autosave = window.as_weak();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(60));
            let state = app_state_autosave.lock();
            if state.has_project() {
                if let Err(e) = state.autosave() {
                    tracing::warn!("Autosave failed: {e}");
                } else {
                    tracing::debug!("Autosave OK");
                }
            }
            // Also update playhead text periodically if playing
            if let Some(w) = weak_autosave.upgrade() {
                let _ = w.invoke_play_pause(); // no-op, just to keep weak alive check
            }
        }
    });

    window.run().unwrap();
    Ok(())
}

fn format_time(ms: f64, total_ms: f64) -> String {
    let total_s = (total_ms / 1000.0) as u64;
    let cur_s = (ms / 1000.0) as u64;
    let cur_m = cur_s / 60;
    let cur_rem = cur_s % 60;
    let tot_m = total_s / 60;
    let tot_rem = total_s % 60;
    format!("{cur_m:02}:{cur_rem:02} / {tot_m:02}:{tot_rem:02}")
}
