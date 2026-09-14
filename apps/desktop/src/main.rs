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
use octavius_app::inspectors as insp_regs;
use octavius_app::timeline::{self as tl, Timeline as TlModel, Modifiers as TlMods};
use octavius_core::commands::EditorCommand;
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackType, Transform};
use octavius_media::registry::AssetRegistry;
use octavius_media::thumbnail as media_thumb;
use slint::{ComponentHandle, Image, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::Cell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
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
    timeline: TlModel,
    timeline_dirty: Cell<bool>,
    timeline_sig: Cell<u64>,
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
    let fps = state.project().map(|p| p.meta.fps).unwrap_or(30.0);
    let app = Rc::new(Mutex::new(App {
        state,
        export_cancel: Arc::new(AtomicBool::new(false)),
        export_running: Arc::new(AtomicBool::new(false)),
        export_rx: Mutex::new(Some(export_rx)),
        export_tx,
        timeline: TlModel::new(fps),
        timeline_dirty: Cell::new(true),
        timeline_sig: Cell::new(0),
    }));

    let window = MainWindow::new().expect("Slint window");
    bind_callbacks(&window, &app);
    bind_timeline_callbacks(&window, &app);
    bind_inspector_callbacks(&window, &app);
    bind_menu_callbacks(&window, &app);
    bind_command_callbacks(&window, &app);
    start_timers(&window, &app);
    sync_all(&window, &app);
    if let Ok(g) = app.lock() {
        sync_timeline(&window, &g, true);
        sync_inspectors(&window, &g);
        sync_menus(&window, &g);
        sync_assets(&window, &g);
    }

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

fn timeline_signature(a: &App, project: &octavius_core::model::EditorProject) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    project.clips.len().hash(&mut h);
    for c in &project.clips {
        c.id.hash(&mut h);
        (c.display.from as i64).hash(&mut h);
        (c.display.to as i64).hash(&mut h);
        (c.trim.from as i64).hash(&mut h);
        c.track_id.hash(&mut h);
    }
    for t in &project.tracks {
        t.id.hash(&mut h);
        t.name.hash(&mut h);
        t.muted.hash(&mut h);
        t.hidden.hash(&mut h);
        t.locked.hash(&mut h);
    }
    for id in &project.ui.selected_clip_ids {
        id.hash(&mut h);
    }
    if let Some(m) = project.ui.mark_in {
        (m as i64).hash(&mut h);
    }
    if let Some(m) = project.ui.mark_out {
        (m as i64).hash(&mut h);
    }
    (project.ui.playhead_ms as i64).hash(&mut h);
    ((a.timeline.metrics.zoom * 1000.0) as i64).hash(&mut h);
    (a.timeline.metrics.scroll_x as i64).hash(&mut h);
    (a.timeline.metrics.scroll_y as i64).hash(&mut h);
    a.timeline.tool.hash(&mut h);
    a.timeline.snap_enabled.hash(&mut h);
    if let Some(d) = &a.timeline.drag {
        d.clip_id.hash(&mut h);
        (d.current_from_ms as i64).hash(&mut h);
        (d.current_to_ms as i64).hash(&mut h);
    }
    a.timeline.drag.as_ref().map(|_| 1u8).unwrap_or(0).hash(&mut h);
    h.finish()
}

fn sync_timeline(window: &MainWindow, a: &App, force: bool) {
    let Some(project) = a.state.project() else {
        window.set_tl_duration_ms(0.0);
        a.timeline_sig.set(0);
        return;
    };
    let pos_ms = a.state.player.position_ms();
    let ph = a.timeline.metrics.ms_to_screen_x(pos_ms);
    window.set_tl_playhead_x(ph.max(0.0) as f32);
    window.set_tl_duration_ms(project.natural_end_ms() as f32);
    window.set_tl_has_mark_in(project.ui.mark_in.is_some());
    window.set_tl_has_mark_out(project.ui.mark_out.is_some());
    if let Some(mi) = project.ui.mark_in {
        window.set_tl_mark_in_x(a.timeline.metrics.ms_to_screen_x(mi).max(0.0) as f32);
    }
    if let Some(mo) = project.ui.mark_out {
        window.set_tl_mark_out_x(a.timeline.metrics.ms_to_screen_x(mo).max(0.0) as f32);
    }
    let sig = timeline_signature(a, &project);
    let sig_changed = sig != a.timeline_sig.get();
    let rebuild = force || a.timeline_dirty.get() || sig_changed;
    if !rebuild {
        return;
    }
    a.timeline_sig.set(sig);
    a.timeline_dirty.set(false);
    let view = a.timeline.view(&project);
    window.set_tl_duration_ms(view.duration_ms as f32);
    let tracks: Vec<TrackRow> = view
        .tracks
        .iter()
        .map(|t| TrackRow {
            id: SharedString::from(t.id.clone()),
            name: SharedString::from(t.name.clone()),
            kind: SharedString::from(t.kind.clone()),
            top: t.top,
            height: t.height,
            muted: t.muted,
            hidden: t.hidden,
            locked: t.locked,
            selected: t.selected,
        })
        .collect();
    let assets_dir = a.state.app_data.paths.assets.clone();
    let clips: Vec<ClipRect> = view
        .clips
        .iter()
        .map(|c| {
            // Lookup actual clip to resolve asset_id for thumbnail/waveform.
            let (thumb_img, has_thumb, peaks) = project
                .clips
                .iter()
                .find(|cl| cl.id == c.id)
                .and_then(|cl| cl.details.get("src").and_then(|v| v.as_str()))
                .map(|src| {
                    let hex = src.strip_prefix("asset://sha256:").unwrap_or(src);
                    let thumb_path = assets_dir.join("thumbs").join(format!("{hex}.png"));
                    let wf_path = assets_dir.join("waveforms").join(format!("{hex}.json"));
                    let has_thumb = thumb_path.exists();
                    let img = if has_thumb {
                        Image::load_from_path(&thumb_path).unwrap_or_default()
                    } else {
                        Image::default()
                    };
                    let peaks: Vec<f32> = std::fs::read_to_string(&wf_path)
                        .ok()
                        .and_then(|s| serde_json::from_str::<media_thumb::WaveformPeaks>(&s).ok())
                        .map(|wp| wp.peaks)
                        .unwrap_or_default();
                    (img, has_thumb, peaks)
                })
                .unwrap_or_else(|| (Image::default(), false, Vec::new()));
            let has_waveform_peaks = !peaks.is_empty();
            ClipRect {
                id: SharedString::from(c.id.clone()),
                track_id: SharedString::from(c.track_id.clone()),
                kind: SharedString::from(c.kind.clone()),
                x: c.x,
                width: c.width,
                top: c.top,
                height: c.height,
                label: SharedString::from(c.label.clone()),
                selected: c.selected,
                linked: c.linked,
                has_effects: c.has_effects,
                has_keyframes: c.has_keyframes,
                transition_in: c.transition_in,
                transition_out: c.transition_out,
                is_proxy: c.is_proxy,
                color: SharedString::from(c.color.clone()),
                duration_s: c.duration_s,
                source_name: SharedString::from(c.source_name.clone()),
                has_media: c.has_media,
                has_waveform: has_waveform_peaks || c.has_waveform,
                has_thumbnail: has_thumb,
                thumbnail: thumb_img,
                waveform: ModelRc::from(Rc::new(VecModel::from(peaks))),
            }
        })
        .collect();
    let ticks: Vec<RulerTick> = view
        .ticks
        .iter()
        .map(|t| RulerTick {
            x: t.x,
            label: SharedString::from(t.label.clone()),
            major: t.major,
        })
        .collect();
    let guides: Vec<SnapGuide> = view
        .guides
        .iter()
        .map(|g| SnapGuide { x: g.x })
        .collect();
    window.set_tl_tracks(ModelRc::from(Rc::new(VecModel::from(tracks))));
    window.set_tl_clips(ModelRc::from(Rc::new(VecModel::from(clips))));
    window.set_tl_ticks(ModelRc::from(Rc::new(VecModel::from(ticks))));
    window.set_tl_guides(ModelRc::from(Rc::new(VecModel::from(guides))));
    window.set_tl_tool(a.timeline.tool.clone().into());
    window.set_tl_snapping(a.timeline.snap_enabled);
}

fn apply_interaction(window: &MainWindow, app: &Rc<Mutex<App>>, ev: tl::InteractionEvent) {
    let Ok(mut guard) = app.lock() else {
        return;
    };
    match ev {
        tl::InteractionEvent::Noop | tl::InteractionEvent::Transient => {
            guard.timeline_dirty.set(true);
        }
        tl::InteractionEvent::Command(cmd) => {
            let _ = guard.state.dispatch(cmd);
            guard.timeline_dirty.set(true);
        }
        tl::InteractionEvent::CommandAndTrack(cmd, _track_id) => {
            let _ = guard.state.dispatch(cmd);
            guard.timeline_dirty.set(true);
        }
    }
    drop(guard);
    let Ok(guard) = app.lock() else {
        return;
    };
    if guard.timeline_dirty.get() {
        sync_timeline(window, &guard, true);
    }
}

fn bind_timeline_callbacks(window: &MainWindow, app: &Rc<Mutex<App>>) {
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_pointer_down(move |x, y, s, c, a| {
            let Some(win) = w.upgrade() else {
                return;
            };
            let mods = TlMods { shift: s, control: c, alt: a, meta: false };
            let Ok(mut guard) = app.lock() else {
                return;
            };
            let Some(project) = guard.state.project() else {
                return;
            };
            let ev = guard.timeline.press(&project, x as f32, y as f32, mods);
            drop(guard);
            apply_interaction(&win, &app, ev);
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_pointer_move(move |x, y| {
            let Some(win) = w.upgrade() else {
                return;
            };
            let Ok(mut guard) = app.lock() else {
                return;
            };
            if guard.timeline.drag.is_none() {
                return;
            }
            let Some(project) = guard.state.project() else {
                return;
            };
            let ev = guard.timeline.move_drag(&project, x as f32, y as f32);
            drop(guard);
            apply_interaction(&win, &app, ev);
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_pointer_up(move |_x, _y| {
            let Some(win) = w.upgrade() else {
                return;
            };
            let Ok(mut guard) = app.lock() else {
                return;
            };
            let Some(project) = guard.state.project() else {
                return;
            };
            let cmds = guard.timeline.release(&project);
            drop(guard);
            if !cmds.is_empty() {
                let mut any = false;
                for cmd in cmds {
                    let Ok(mut g) = app.lock() else {
                        continue;
                    };
                    let _ = g.state.dispatch(cmd);
                    any = true;
                }
                let Ok(g) = app.lock() else {
                    return;
                };
                if any {
                    g.timeline_dirty.set(true);
                    sync_timeline(&win, &g, true);
                    set_status(&win, "Timeline edited");
                }
            }
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_zoom(move |f| {
            let Some(win) = w.upgrade() else {
                return;
            };
            let Ok(mut guard) = app.lock() else {
                return;
            };
            let factor = if f >= 0 { 1.25 } else { 1.0 / 1.25 };
            let Some(project) = guard.state.project() else {
                return;
            };
            guard.timeline.zoom_to(&project, factor, 400.0);
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_header_action(move |id, action| {
            let Some(win) = w.upgrade() else {
                return;
            };
            let id_s: String = id.to_string();
            let action_s: String = action.to_string();
            let Ok(guard) = app.lock() else {
                return;
            };
            let Some(project) = guard.state.project() else {
                return;
            };
            let Some(track) = project.tracks.iter().find(|t| t.id == id_s) else {
                return;
            };
            let patch = match action_s.as_str() {
                "mute" => octavius_core::commands::TrackPatch { muted: Some(!track.muted), ..Default::default() },
                "hide" => octavius_core::commands::TrackPatch { hidden: Some(!track.hidden), ..Default::default() },
                "lock" => octavius_core::commands::TrackPatch { locked: Some(!track.locked), ..Default::default() },
                _ => return,
            };
            let cmd = EditorCommand::UpdateTrack { track_id: id_s, patch };
            drop(guard);
            apply_interaction(&win, &app, tl::InteractionEvent::Command(cmd));
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_add_track(move |kind| {
            let Some(win) = w.upgrade() else {
                return;
            };
            let kind_s: String = kind.to_string();
            let Ok(mut guard) = app.lock() else {
                return;
            };
            let Some(project) = guard.state.project() else {
                return;
            };
            let tt = if kind_s == "audio" { TrackType::Audio } else { TrackType::Video };
            let count = project.tracks.iter().filter(|t| t.track_type == tt).count();
            let prefix = if tt == TrackType::Audio { "A" } else { "V" };
            let track = Track {
                id: uuid::Uuid::new_v4().to_string(),
                track_type: tt,
                order: project.tracks.len() as u32,
                name: format!("{prefix}{}", count + 1),
                locked: false,
                muted: false,
                hidden: false,
                paired_track_id: None,
            };
            let _ = guard.state.dispatch(EditorCommand::AddTrack { track });
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
        });
    }
    {
        let w = window.as_weak();
        let app2 = app.clone();
        window.on_tl_tool_changed(move |tool| {
            let Some(win) = w.upgrade() else {
                return;
            };
            let t: String = tool.to_string();
            let Ok(mut guard) = app2.lock() else {
                return;
            };
            guard.timeline.tool = t.clone();
            drop(guard);
            win.set_tl_tool(t.into());
        });
    }
    {
        window.on_tl_snapping_changed({
            let app = app.clone();
            move |on| {
                if let Ok(mut g) = app.lock() {
                    g.timeline.snap_enabled = on;
                    g.timeline_dirty.set(true);
                }
            }
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_scroll(move |dx, dy| {
            let Some(win) = w.upgrade() else { return };
            let Ok(mut guard) = app.lock() else { return };
            let Some(project) = guard.state.project() else { return };
            // dx/dy from wheel: positive means scroll down/right. Invert for content pan.
            guard.timeline.metrics.scroll_x = (guard.timeline.metrics.scroll_x - dx as f64).max(0.0);
            guard.timeline.metrics.scroll_y = (guard.timeline.metrics.scroll_y - dy as f64).max(0.0);
            let max_x = (guard.timeline.metrics.content_width(&project) - 800.0).max(0.0);
            let max_y = (guard.timeline.metrics.content_height(&project) as f64 - 200.0).max(0.0);
            guard.timeline.metrics.scroll_x = guard.timeline.metrics.scroll_x.min(max_x);
            guard.timeline.metrics.scroll_y = guard.timeline.metrics.scroll_y.min(max_y);
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tl_context_action(move |action, clip_id| {
            let Some(win) = w.upgrade() else { return };
            let action_s: String = action.to_string();
            let clip_s: String = clip_id.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(project) = guard.state.project() else { return };
            // Resolve target clip(s): context clip if provided, else selection
            let mut target_ids = if !clip_s.is_empty() {
                vec![clip_s]
            } else if !project.ui.selected_clip_ids.is_empty() {
                project.ui.selected_clip_ids.clone()
            } else {
                return;
            };
            // Expand to linked groups
            let mut expanded = Vec::new();
            for id in &target_ids {
                let g = tl::linked_for(&project, id);
                for gid in g { if !expanded.contains(&gid) { expanded.push(gid); } }
            }
            target_ids = expanded;
            let cmd = match action_s.as_str() {
                "delete" | "cut" => Some(EditorCommand::DeleteClips { clip_ids: target_ids }),
                "duplicate" => {
                    if let Some(id) = target_ids.first() {
                        Some(EditorCommand::CloneClip { clip_id: id.clone() })
                    } else { None }
                }
                "split" => {
                    let ms = guard.state.player.position_ms();
                    if let Some(id) = target_ids.first() {
                        Some(EditorCommand::SplitClip { clip_id: id.clone(), at_ms: ms })
                    } else { None }
                }
                _ => None,
            };
            if let Some(c) = cmd {
                let _ = guard.state.dispatch(c);
                guard.timeline_dirty.set(true);
                sync_timeline(&win, &guard, true);
                sync_inspectors(&win, &guard);
                sync_props(&win, &guard.state);
                guard.state.push_preview(false);
                set_status(&win, &format!("Context: {action_s}"));
            }
        });
    }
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
    guard.timeline_dirty.set(true);
    drop(guard);
    sync_all(window, app);
    if let Ok(g) = app.lock() {
        sync_timeline(window, &g, true);
        sync_inspectors(window, &g);
    }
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
                a.timeline_dirty.set(true);
                sync_props(&w, &a.state);
                sync_timeline(&w, &a, true);
                sync_inspectors(&w, &a);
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

fn sync_inspectors(window: &MainWindow, a: &App) {
    let Some(project) = a.state.project() else {
        window.set_insp_selected_clip_id("".into());
        window.set_insp_selected_clip_label("".into());
        window.set_insp_is_text_clip(false);
        window.set_insp_audio_view(AudioView { volume: 1.0, pan: 0.0, muted: false, has_audio: false });
        window.set_insp_transform(TransformView { x: 0.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, rotation: 0.0, opacity: 1.0 });
        window.set_insp_effects(ModelRc::from(Rc::new(VecModel::from(Vec::<EffectRow>::new()))));
        window.set_insp_params(ModelRc::from(Rc::new(VecModel::from(Vec::<EffectParam>::new()))));
        return;
    };
    let sel_id = project.ui.selected_clip_ids.first().cloned().unwrap_or_default();
    let clip_opt = project.clips.iter().find(|c| c.id == sel_id);
    window.set_insp_selected_clip_id(sel_id.clone().into());
    if let Some(clip) = clip_opt {
        window.set_insp_selected_clip_label(clip_label_simple(clip).into());
        // Transform
        window.set_insp_transform(TransformView {
            x: clip.transform.x as f32,
            y: clip.transform.y as f32,
            scale_x: clip.transform.scale_x as f32,
            scale_y: clip.transform.scale_y as f32,
            rotation: clip.transform.rotate as f32,
            opacity: clip.transform.opacity as f32,
        });
        // Effects
        let rows: Vec<EffectRow> = clip.applied_effects.iter().map(|e| {
            let def = insp_regs::effect_registry_map().get(&e.kind).cloned();
            EffectRow {
                id: SharedString::from(e.id.clone()),
                kind: SharedString::from(e.kind.clone()),
                name: SharedString::from(def.map(|d| d.name).unwrap_or_else(|| e.kind.clone())),
                enabled: e.enabled,
            }
        }).collect();
        // Params: expand each effect's controls with current values
        let mut params: Vec<EffectParam> = Vec::new();
        for eff in &clip.applied_effects {
            let controls = insp_regs::controls_for_effect(&eff.kind);
            for ctrl in controls {
                let val = eff.params.get(&ctrl.key).cloned().unwrap_or_else(|| ctrl.default.clone());
                let (val_str, val_num) = match &val {
                    serde_json::Value::Number(n) => (n.to_string().into(), n.as_f64().unwrap_or(0.0) as f32),
                    serde_json::Value::Bool(b) => (b.to_string().into(), if *b {1.0} else {0.0}),
                    serde_json::Value::String(s) => (SharedString::from(s.clone()), 0.0),
                    _ => (SharedString::from(val.to_string()), 0.0),
                };
                let has_kf = project
                    .keyframes_by_clip
                    .get(&clip.id)
                    .and_then(|m| m.get(&format!("effect.{}.{}", eff.id, ctrl.key)))
                    .is_some();
                let ct_str = match ctrl.control_type {
                    insp_regs::ControlType::Slider => "slider",
                    insp_regs::ControlType::Color => "color",
                    insp_regs::ControlType::Toggle => "toggle",
                    insp_regs::ControlType::Select => "select",
                    insp_regs::ControlType::Angle => "angle",
                };
                params.push(EffectParam {
                    effect_id: SharedString::from(eff.id.clone()),
                    kind: SharedString::from(eff.kind.clone()),
                    key: SharedString::from(ctrl.key.clone()),
                    label: SharedString::from(ctrl.label.clone()),
                    value: val_str,
                    value_num: val_num,
                    control_type: SharedString::from(ct_str),
                    min: ctrl.min.unwrap_or(0.0) as f32,
                    max: ctrl.max.unwrap_or(100.0) as f32,
                    animatable: ctrl.animatable,
                    has_keyframe: has_kf,
                });
            }
        }
        window.set_insp_effects(ModelRc::from(Rc::new(VecModel::from(rows))));
        window.set_insp_params(ModelRc::from(Rc::new(VecModel::from(params))));
        // Text view
        let is_text = matches!(clip.clip_type, ClipType::Text | ClipType::Caption);
        window.set_insp_is_text_clip(is_text);
        if is_text {
            let tv = TextView {
                text: SharedString::from(clip.details.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string()),
                font_family: SharedString::from(clip.details.get("fontFamily").and_then(|v| v.as_str()).unwrap_or("Inter").to_string()),
                font_size: clip.details.get("fontSize").and_then(|v| v.as_f64()).unwrap_or(48.0) as f32,
                align: SharedString::from(clip.details.get("textAlign").and_then(|v| v.as_str()).unwrap_or("center").to_string()),
                color: SharedString::from(clip.details.get("color").and_then(|v| v.as_str()).unwrap_or("#FFFFFF").to_string()),
                stroke_width: clip.details.get("strokeWidth").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                stroke_color: SharedString::from(clip.details.get("strokeColor").and_then(|v| v.as_str()).unwrap_or("#000000").to_string()),
                has_shadow: clip.details.contains_key("shadow"),
                has_gradient: clip.details.contains_key("textGradient"),
            };
            window.set_insp_text_view(tv);
        } else {
            window.set_insp_text_view(TextView { text: "".into(), font_family: "".into(), font_size: 48.0, align: "center".into(), color: "#FFFFFF".into(), stroke_width: 0.0, stroke_color: "#000000".into(), has_shadow: false, has_gradient: false });
        }
        // Audio view
        let is_audio = matches!(clip.clip_type, ClipType::Audio | ClipType::Video);
        let vol = clip.details.get("volume").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
        let pan = clip.details.get("pan").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        window.set_insp_audio_view(AudioView { volume: vol, pan, muted: clip.details.get("muted").and_then(|v| v.as_bool()).unwrap_or(false), has_audio: is_audio });
    } else {
        window.set_insp_selected_clip_label("".into());
        window.set_insp_is_text_clip(false);
        window.set_insp_transform(TransformView { x: 0.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, rotation: 0.0, opacity: 1.0 });
        window.set_insp_effects(ModelRc::from(Rc::new(VecModel::from(Vec::<EffectRow>::new()))));
        window.set_insp_params(ModelRc::from(Rc::new(VecModel::from(Vec::<EffectParam>::new()))));
        window.set_insp_text_view(TextView { text: "".into(), font_family: "".into(), font_size: 48.0, align: "center".into(), color: "#FFFFFF".into(), stroke_width: 0.0, stroke_color: "#000000".into(), has_shadow: false, has_gradient: false });
        window.set_insp_audio_view(AudioView { volume: 1.0, pan: 0.0, muted: false, has_audio: false });
    }
    // available effects for add dropdown
    let avail: Vec<SharedString> = insp_regs::builtin_effects().iter().map(|e| SharedString::from(e.kind.clone())).collect();
    window.set_insp_available_effects(ModelRc::from(Rc::new(VecModel::from(avail))));
}

fn clip_label_simple(c: &Clip) -> String {
    if let Some(l) = &c.label { if !l.is_empty() { return l.clone(); } }
    if let Some(v) = c.details.get("name").and_then(|v| v.as_str()) { if !v.is_empty() { return v.to_string(); } }
    if let Some(v) = c.details.get("fileName").and_then(|v| v.as_str()) { if !v.is_empty() { return v.to_string(); } }
    c.id.chars().take(8).collect()
}

fn bind_inspector_callbacks(window: &MainWindow, app: &Rc<Mutex<App>>) {
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_update_transform(move |field, value| {
            let Some(win) = w.upgrade() else { return };
            let field_s: String = field.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(project) = guard.state.project() else { return };
            let Some(clip_id) = project.ui.selected_clip_ids.first().cloned() else { return };
            let Some(clip) = project.clips.iter().find(|c| c.id == clip_id).cloned() else { return };
            let mut tr = clip.transform.clone();
            match field_s.as_str() {
                "opacity" => tr.opacity = value as f64,
                "scale_x" => tr.scale_x = value as f64,
                "scale_y" => tr.scale_y = value as f64,
                "rotation" => tr.rotate = value as f64,
                "x" => tr.x = value as f64,
                "y" => tr.y = value as f64,
                _ => return,
            }
            let patch = octavius_core::commands::ClipPatch { display: None, trim: None, transform: Some(tr), details: None, track_id: None };
            let _ = guard.state.dispatch(EditorCommand::UpdateClip { clip_id: clip.id.clone(), patch });
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
            sync_inspectors(&win, &guard);
            sync_props(&win, &guard.state);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_add_effect(move |kind| {
            let Some(win) = w.upgrade() else { return };
            let kind_s: String = kind.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            let def = insp_regs::effect_registry_map().get(&kind_s).cloned();
            let Some(d) = def else { return };
            let params: HashMap<String, serde_json::Value> = d.controls.iter().map(|c| (c.key.clone(), c.default.clone())).collect();
            let eff = octavius_core::model::AppliedEffect { id: uuid::Uuid::new_v4().to_string(), kind: kind_s, params, enabled: true };
            let _ = guard.state.dispatch(EditorCommand::ApplyEffect { clip_id, effect: eff });
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
            sync_inspectors(&win, &guard);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_remove_effect(move |id| {
            let Some(win) = w.upgrade() else { return };
            let id_s: String = id.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            let _ = guard.state.dispatch(EditorCommand::RemoveEffect { clip_id, effect_id: id_s });
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
            sync_inspectors(&win, &guard);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_toggle_effect(move |id, en| {
            let Some(win) = w.upgrade() else { return };
            let id_s: String = id.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            let _ = guard.state.dispatch(EditorCommand::ToggleEffect { clip_id, effect_id: id_s, enabled: en });
            sync_inspectors(&win, &guard);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_update_effect_param(move |eid, key, value| {
            let Some(win) = w.upgrade() else { return };
            let eid_s: String = eid.to_string(); let key_s: String = key.to_string(); let val_s: String = value.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            // Try parse as number, else string/bool
            let json_val = if let Ok(n) = val_s.parse::<f64>() { serde_json::json!(n) }
                else if val_s == "true" || val_s == "false" { serde_json::json!(val_s == "true") }
                else { serde_json::json!(val_s) };
            let mut params = HashMap::new();
            params.insert(key_s, json_val);
            let _ = guard.state.dispatch(EditorCommand::UpdateEffect { clip_id, effect_id: eid_s, params });
            sync_inspectors(&win, &guard);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_add_keyframe(move |eid, key| {
            let Some(win) = w.upgrade() else { return };
            let eid_s: String = eid.to_string(); let key_s: String = key.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(project) = guard.state.project() else { return };
            let Some(clip_id) = project.ui.selected_clip_ids.first().cloned() else { return };
            let ms = guard.state.player.position_ms();
            // Use current param value as keyframe value
            let clip = match project.clips.iter().find(|c| c.id == clip_id) { Some(c) => c, None => return };
            let cur_val = clip.applied_effects.iter().find(|e| e.id == eid_s).and_then(|e| e.params.get(&key_s)).cloned().unwrap_or(serde_json::json!(0.0));
            let prop = format!("effect.{}.{}", eid_s, key_s);
            let local_t = ms - clip.display.from;
            let kf = octavius_core::model::Keyframe { id: uuid::Uuid::new_v4().to_string(), time: local_t.max(0.0), value: cur_val, interpolation: "linear".into(), handles: None };
            let existing = project.keyframes_by_clip.get(&clip_id).and_then(|m| m.get(&prop)).cloned();
            let mut kfs = existing.map(|t| t.keyframes.clone()).unwrap_or_default();
            kfs.push(kf);
            kfs.sort_by(|a,b| a.time.partial_cmp(&b.time).unwrap());
            let track = octavius_core::model::KeyframeTrack { property: prop.clone(), keyframes: kfs, default_value: serde_json::json!(0.0) };
            let _ = guard.state.dispatch(EditorCommand::SetKeyframeTrack { clip_id: clip_id.clone(), property: prop, track });
            sync_inspectors(&win, &guard);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_update_text(move |field, value| {
            let Some(win) = w.upgrade() else { return };
            let f: String = field.to_string(); let v: String = value.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            let mut details = HashMap::new();
            details.insert(f, serde_json::Value::String(v));
            let patch = octavius_core::commands::ClipPatch { display: None, trim: None, transform: None, details: Some(details), track_id: None };
            let _ = guard.state.dispatch(EditorCommand::UpdateClip { clip_id, patch });
            sync_inspectors(&win, &guard);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_update_text_num(move |field, value| {
            let Some(win) = w.upgrade() else { return };
            let f: String = field.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            let mut details = HashMap::new();
            details.insert(f, serde_json::json!(value as f64));
            let patch = octavius_core::commands::ClipPatch { display: None, trim: None, transform: None, details: Some(details), track_id: None };
            let _ = guard.state.dispatch(EditorCommand::UpdateClip { clip_id, patch });
            sync_inspectors(&win, &guard);
            guard.state.push_preview(false);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_update_audio(move |field, value| {
            let Some(win) = w.upgrade() else { return };
            let f: String = field.to_string();
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            let mut details = HashMap::new();
            details.insert(f, serde_json::json!(value as f64));
            let patch = octavius_core::commands::ClipPatch { display: None, trim: None, transform: None, details: Some(details), track_id: None };
            let _ = guard.state.dispatch(EditorCommand::UpdateClip { clip_id, patch });
            sync_inspectors(&win, &guard);
        });
    }
    {
        let app = app.clone(); let w = window.as_weak();
        window.on_insp_toggle_mute(move |muted| {
            let Some(win) = w.upgrade() else { return };
            let Ok(mut guard) = app.lock() else { return };
            let Some(clip_id) = guard.state.project().and_then(|p| p.ui.selected_clip_ids.first().cloned()) else { return };
            let mut details = HashMap::new();
            details.insert("muted".into(), serde_json::json!(muted));
            let patch = octavius_core::commands::ClipPatch { display: None, trim: None, transform: None, details: Some(details), track_id: None };
            let _ = guard.state.dispatch(EditorCommand::UpdateClip { clip_id, patch });
            sync_inspectors(&win, &guard);
        });
    }
}

fn sync_menus(window: &MainWindow, a: &App) {
    let can_undo = a.state.engine.as_ref().map(|e| e.can_undo()).unwrap_or(false);
    let can_redo = a.state.engine.as_ref().map(|e| e.can_redo()).unwrap_or(false);
    let has_project = a.state.has_project();
    let has_selection = a.state.project().map(|p| !p.ui.selected_clip_ids.is_empty()).unwrap_or(false);
    let mk_item = |label: &str, shortcut: &str, enabled: bool| MenuItem {
        label: SharedString::from(label),
        shortcut: SharedString::from(shortcut),
        enabled,
        checked: false,
        has_submenu: false,
    };
    let file_items = vec![
        mk_item("New Project", "Ctrl+N", true),
        mk_item("Open Project", "Ctrl+O", true),
        mk_item("Save", "Ctrl+S", has_project),
        mk_item("Save As...", "", has_project),
        mk_item("Import Media", "Ctrl+I", has_project),
        mk_item("Export Media", "Ctrl+E", has_project),
        mk_item("Exit", "", true),
    ];
    let edit_items = vec![
        MenuItem { label: "Undo".into(), shortcut: "Ctrl+Z".into(), enabled: can_undo, checked: false, has_submenu: false },
        MenuItem { label: "Redo".into(), shortcut: "Ctrl+Y".into(), enabled: can_redo, checked: false, has_submenu: false },
        mk_item("Cut", "Ctrl+X", has_selection),
        mk_item("Copy", "Ctrl+C", has_selection),
        mk_item("Paste", "Ctrl+V", true),
        mk_item("Delete", "Del", has_selection),
        mk_item("Select All", "Ctrl+A", has_project),
    ];
    let clip_items = vec![
        mk_item("Enable", "", has_selection),
        mk_item("Label", "", has_selection),
        mk_item("Rotoscope", "", has_selection),
    ];
    let sequence_items = vec![mk_item("Add Tracks", "", has_project), mk_item("Delete Tracks", "", has_project)];
    let view_items = vec![mk_item("Zoom In", "Ctrl++", has_project), mk_item("Zoom Out", "Ctrl+-", has_project), mk_item("Full Screen", "F11", true)];
    let window_items = vec![mk_item("Project Panel", "", true), mk_item("Preview", "", true), mk_item("Timeline", "", true)];
    let help_items = vec![mk_item("Keyboard Shortcuts", "Ctrl+Alt+K", true), mk_item("About", "", true)];
    let menus = vec![
        Menu { label: "File".into(), items: ModelRc::from(Rc::new(VecModel::from(file_items))) },
        Menu { label: "Edit".into(), items: ModelRc::from(Rc::new(VecModel::from(edit_items))) },
        Menu { label: "Clip".into(), items: ModelRc::from(Rc::new(VecModel::from(clip_items))) },
        Menu { label: "Sequence".into(), items: ModelRc::from(Rc::new(VecModel::from(sequence_items))) },
        Menu { label: "View".into(), items: ModelRc::from(Rc::new(VecModel::from(view_items))) },
        Menu { label: "Window".into(), items: ModelRc::from(Rc::new(VecModel::from(window_items))) },
        Menu { label: "Help".into(), items: ModelRc::from(Rc::new(VecModel::from(help_items))) },
    ];
    window.set_menus(ModelRc::from(Rc::new(VecModel::from(menus))));
}

fn sync_assets(window: &MainWindow, a: &App) {
    let assets_dir = a.state.app_data.paths.assets.clone();
    let Ok(reg) = AssetRegistry::open(&assets_dir) else {
        window.set_asset_names(ModelRc::from(Rc::new(VecModel::from(Vec::<SharedString>::new()))));
        return;
    };
    let query = window.get_search_query().to_string().to_lowercase();
    let mut names: Vec<SharedString> = reg
        .all_entries()
        .iter()
        .filter(|e| {
            if query.is_empty() { return true; }
            e.file_name.to_lowercase().contains(&query)
        })
        .map(|e| SharedString::from(e.file_name.clone()))
        .collect();
    names.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    // Cap to 100 for UI performance
    names.truncate(100);
    window.set_asset_names(ModelRc::from(Rc::new(VecModel::from(names))));
}

fn bind_menu_callbacks(window: &MainWindow, app: &Rc<Mutex<App>>) {
    // Search
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_search_changed(move |_q| {
            let Some(win) = w.upgrade() else { return };
            let Ok(g) = app.lock() else { return };
            sync_assets(&win, &g);
        });
    }
    let app2 = app.clone();
    let w = window.as_weak();
    window.on_menu_action(move |menu, item| {
        let Some(win) = w.upgrade() else { return };
        let m: String = menu.to_string();
        let it: String = item.to_string();
        match (m.as_str(), it.as_str()) {
            ("File", "New Project") => { if let Some(w2) = w.upgrade() { w2.invoke_new_project(); } },
            ("File", "Open Project") => { if let Some(w2) = w.upgrade() { w2.invoke_open_project(); } },
            ("File", "Save") => { if let Some(w2) = w.upgrade() { w2.invoke_save_project(); } },
            ("File", "Import Media") => { if let Some(w2) = w.upgrade() { w2.invoke_import_media(); } },
            ("File", "Export Media") => { if let Some(w2) = w.upgrade() { w2.invoke_export_project(); } },
            ("Edit", "Undo") => { if let Some(w2) = w.upgrade() { w2.invoke_undo(); } },
            ("Edit", "Redo") => { if let Some(w2) = w.upgrade() { w2.invoke_redo(); } },
            ("Edit", "Delete") => { if let Some(w2) = w.upgrade() { w2.invoke_delete_selection(); } },
            _ => { set_status(&win, &format!("{m} > {it} (not yet implemented)")); }
        }
        let Ok(g) = app2.lock() else { return };
        sync_menus(&win, &g);
    });
}

fn bind_command_callbacks(window: &MainWindow, app: &Rc<Mutex<App>>) {
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_delete_selection(move || {
            let Some(win) = w.upgrade() else { return };
            let Ok(guard) = app.lock() else { return };
            let Some(project) = guard.state.project() else { return };
            if project.ui.selected_clip_ids.is_empty() { return; }
            let cmd = EditorCommand::DeleteClips { clip_ids: project.ui.selected_clip_ids.clone() };
            drop(guard);
            apply_interaction(&win, &app, tl::InteractionEvent::Command(cmd));
            set_status(&win, "Deleted selection");
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_undo(move || {
            let Some(win) = w.upgrade() else { return };
            let Ok(guard) = app.lock() else { return };
            if let Some(e) = &guard.state.engine { e.undo(); }
            guard.state.push_preview(true);
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
            sync_props(&win, &guard.state);
            set_status(&win, "Undo");
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_redo(move || {
            let Some(win) = w.upgrade() else { return };
            let Ok(guard) = app.lock() else { return };
            if let Some(e) = &guard.state.engine { e.redo(); }
            guard.state.push_preview(true);
            guard.timeline_dirty.set(true);
            sync_timeline(&win, &guard, true);
            sync_props(&win, &guard.state);
            set_status(&win, "Redo");
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_toggle_snap(move || {
            let Some(win) = w.upgrade() else { return };
            let Ok(mut guard) = app.lock() else { return };
            guard.timeline.snap_enabled = !guard.timeline.snap_enabled;
            let on = guard.timeline.snap_enabled;
            guard.timeline_dirty.set(true);
            drop(guard);
            win.set_tl_snapping(on);
            set_status(&win, if on { "Snap on" } else { "Snap off" });
        });
    }
    {
        let app = app.clone();
        let w = window.as_weak();
        window.on_tool_changed(move |tool| {
            let Some(win) = w.upgrade() else { return };
            let t: String = tool.to_string();
            let Ok(mut guard) = app.lock() else { return };
            guard.timeline.tool = t.clone();
            drop(guard);
            win.set_tl_tool(t.into());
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
        // Background thumbnail/waveform (non-blocking, cached).
        {
            let assets_dir_bg = assets_root.clone();
            let asset_id_str = entry.asset_id.as_str().to_string();
            let stored_path_bg = PathBuf::from(entry.stored_path.clone());
            let has_video_bg = entry.probe.has_video;
            let has_audio_bg = entry.probe.has_audio;
            let duration_bg = entry.probe.duration_ms;
            std::thread::spawn(move || {
                if has_video_bg {
                    let thumb_path = {
                        let hex = asset_id_str.strip_prefix("asset://sha256:").unwrap_or(&asset_id_str);
                        assets_dir_bg.join("thumbs").join(format!("{hex}.png"))
                    };
                    if !thumb_path.exists() {
                        if let Some(thumb) = media_thumb::generate_thumbnail(&stored_path_bg, 500.0, 160) {
                            let _ = std::fs::create_dir_all(thumb_path.parent().unwrap());
                            if let Some(img) = image::ImageBuffer::<image::Rgba<u8>, Vec<u8>>::from_raw(thumb.width, thumb.height, thumb.rgba) {
                                let _ = image::DynamicImage::ImageRgba8(img).save(&thumb_path);
                                if let Ok(mut reg) = AssetRegistry::open(&assets_dir_bg) {
                                    let _ = reg.set_thumbnail(&asset_id_str, thumb_path.display().to_string());
                                }
                            }
                        }
                    }
                }
                if has_audio_bg {
                    let wf_path = {
                        let hex = asset_id_str.strip_prefix("asset://sha256:").unwrap_or(&asset_id_str);
                        assets_dir_bg.join("waveforms").join(format!("{hex}.json"))
                    };
                    if !wf_path.exists() {
                        if let Some(peaks) = media_thumb::generate_waveform(&stored_path_bg, 120, duration_bg) {
                            let _ = std::fs::create_dir_all(wf_path.parent().unwrap());
                            let _ = std::fs::write(&wf_path, serde_json::to_string(&peaks).unwrap_or_default());
                            if let Ok(mut reg) = AssetRegistry::open(&assets_dir_bg) {
                                let _ = reg.set_waveform(&asset_id_str, wf_path.display().to_string());
                            }
                        }
                    }
                }
            });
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

            // 2b. Timeline + inspectors: refresh playhead/marks; rebuild models when dirty.
            {
                let force = a.timeline_dirty.get();
                sync_timeline(&win, &a, force);
                // Inspector reflects selected clip; out-of-band changes (undo/redo)
                // are already handled via dispatch() -> sync_inspectors, but timer
                // catches import and any missed path via signature.
                let _ = &force;
                sync_inspectors(&win, &a);
            }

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
