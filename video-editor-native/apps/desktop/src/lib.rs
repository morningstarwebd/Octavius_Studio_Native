//! octavius-desktop library surface: generated Slint shell plus the Rust
//! window/state authority shared by the executable and headless tests.

use octavius_app::app_state::{AppState, EDITING_RAIL_W_PX, HANDLE_PX};
use octavius_app::dispatch::Store;
use octavius_app::shell_bindings::{apply_toggle, bind_shell, compute_layout};
use octavius_app::timeline::TimelineMetrics;
use octavius_app::timeline_ops::{
    add_marker_at_playhead, add_video_track, clear_selection, commit_move_full,
    commit_preview_lane, commit_trim, copy_selection, cut_selection, delete_selection,
    delete_tracks, group_of, marker_pin_at, marker_seek, move_marker_to, paste_at_playhead,
    preview_zone, razor_split_at, select_all_clips, select_clip, select_track_forward,
    select_track_forward_from_time, set_active_tool, split_at_playhead, step_frames,
    toggle_mark_in, toggle_mark_out, toggle_track_hide, toggle_track_lock, toggle_track_mute,
    zoom_step, MagneticSnapResult, SnapEngine,
};
use octavius_app::timeline_view::{
    clip_kind, lane_at_y, project_markers, project_ruler, project_timeline, tool_id, GROUP_SEP_H,
    LABEL_W, LANE_H,
};
use octavius_core::commands::{move_clip, set_playhead, set_scroll, TrimEdge};
use octavius_core::model::{ActiveTool, Project, TimeRange, TrackGroup};

slint::include_modules!();

/// Initial client box (TS viewport on a typical dev display; captures
/// override via OCTAVIUS_W/H env for exact logical px).
pub const INITIAL_W: f64 = 1600.0;
pub const INITIAL_H: f64 = 900.0;

/// Pushes all shell state + absolute geometry onto the Slint window.
pub fn apply_state(
    window: &MainWindow,
    app: &AppState,
    project: &Project,
    can_undo: bool,
    can_redo: bool,
) {
    let (cw, ch) = content_size(window);
    let has_clip = !project.clips.is_empty();
    let b = bind_shell(app, &project.name, &app.workspace, "select", has_clip);
    let px = compute_layout(cw, ch, app);
    let p = &app.panels;
    window.set_project_name(b.project_name.clone().into());
    window.set_source_monitor(p.source_monitor);
    window.set_project_panel(p.project_panel);
    window.set_effect_controls(p.effect_controls);
    window.set_preview(p.preview);
    window.set_keyframe_panel(p.keyframe_panel);
    window.set_timeline(p.timeline);
    window.set_video_scopes(p.video_scopes);
    window.set_rotoscope_panel(p.rotoscope_panel);
    window.set_ai_chat(p.ai_chat);
    window.set_workspace(b.workspace.clone().into());
    window.set_right_tab(b.right_tab.clone().into());
    window.set_has_clip_selected(has_clip);
    window.set_compact(b.compact);
    window.set_notice_kind(b.notice_kind.clone().into());
    window.set_notice_title(b.notice_title.clone().into());
    window.set_drag_name(b.drag_name.clone().into());
    window.set_drag_type(b.drag_type.clone().into());
    window.set_drag_over_timeline(b.drag_over_timeline);
    window.set_can_undo(can_undo);
    window.set_can_redo(can_redo);
    window.set_playhead_ms(project.ui.playhead_time as f32);
    window.set_navbar_h(px.navbar_h as f32);
    window.set_content_y(px.content_y as f32);
    window.set_region_h(px.region_h as f32);
    window.set_left_x(px.left_x as f32);
    window.set_left_w(px.left_w as f32);
    window.set_center_x(px.center_x as f32);
    window.set_center_w(px.center_w as f32);
    window.set_right_x(px.right_x as f32);
    window.set_right_w(px.right_w as f32);
    window.set_ai_x(px.ai_x as f32);
    window.set_ai_w(px.ai_w as f32);
    window.set_top_h(px.top_h as f32);
    window.set_timeline_y(px.timeline_y as f32);
    window.set_timeline_h(px.timeline_h as f32);
    window.set_source_h(px.source_h as f32);
    window.set_project_y(px.project_y as f32);
    window.set_project_h(px.project_h as f32);
    window.set_preview_w(px.preview_w as f32);
    window.set_side_x(px.side_x as f32);
    window.set_side_w(px.side_w as f32);
}

/// Client box in Slint logical px (physical / scale). OCTAVIUS_W/H override
/// for exact captures.
pub fn content_size(window: &MainWindow) -> (f64, f64) {
    if let (Ok(w), Ok(h)) = (std::env::var("OCTAVIUS_W"), std::env::var("OCTAVIUS_H")) {
        if let (Ok(w), Ok(h)) = (w.parse::<f64>(), h.parse::<f64>()) {
            return (w, h);
        }
    }
    let phys = window.window().size();
    let scale = window.window().scale_factor() as f64;
    if scale > 0.0 && phys.width > 0 && phys.height > 0 {
        return (phys.width as f64 / scale, phys.height as f64 / scale);
    }
    (INITIAL_W, INITIAL_H)
}

/// Pin the platform viewport in logical px. Winit's physical interpretation is
/// DPI-hostile on Windows 125% captures; Slint logical geometry is authoritative.
pub fn pin_window(window: &MainWindow) {
    let (w, h) = match (std::env::var("OCTAVIUS_W"), std::env::var("OCTAVIUS_H")) {
        (Ok(w), Ok(h)) if w.parse::<f64>().is_ok() && h.parse::<f64>().is_ok() => {
            (w.parse::<f64>().unwrap(), h.parse::<f64>().unwrap())
        }
        _ => (INITIAL_W, INITIAL_H),
    };
    window
        .window()
        .set_size(slint::LogicalSize::new(w as f32, h as f32));
}

// ---------------------------------------------------------------------------
// N4 timeline controller: the single Slint→Store wiring authority.
// Every callback maps a native timeline event to TS-derived ops
// (timeline_ops) → Store.dispatch → reducer; the binder re-projects via
// [`refresh`] afterwards. No second command architecture.
// ---------------------------------------------------------------------------

/// Press state for the live drag gesture (TS dragStart refs + batch).
#[derive(Debug, Clone)]
struct DragState {
    clip_id: String,
    start_x: f64,
    origin_from: f64,
    /// A move event landed since press (TS `dragPointerRef != null` gate —
    /// a pure click flushes nothing, so clicks burn no history).
    moved: bool,
}

/// Press state for an edge-trim gesture (TS origTrim + batch).
#[derive(Debug, Clone)]
struct TrimState {
    clip_id: String,
    edge: TrimEdge,
    start_x: f64,
    origin_trim: TimeRange,
}

/// Virtual new-track ghost lane (presentation-only until release commits).
#[derive(Debug, Clone, Default)]
pub struct PreviewLane {
    pub y: f64,
    pub label: String,
}

/// Native timeline interaction state: engine store + snap hysteresis +
/// gesture sessions + overlay feedback. Every mutator ends in Store dispatch.
pub struct TimelineController {
    pub store: Store,
    snap: SnapEngine,
    drag: Option<DragState>,
    trim: Option<TrimState>,
    marker_drag: Option<(String, f64, f64)>,
    pan_last_x: Option<f64>,
    scrubbing: bool,
    pub drop_error: Option<String>,
    snap_guide_ms: Option<f64>,
    preview_lane: Option<PreviewLane>,
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

fn group_name(group: &TrackGroup) -> &'static str {
    match group {
        TrackGroup::Video => "Video",
        TrackGroup::Audio => "Audio",
        TrackGroup::Text => "Text",
        TrackGroup::Subtitle => "Subtitle",
    }
}

impl TimelineController {
    pub fn new(name: &str) -> Self {
        Self {
            store: Store::new(name),
            snap: SnapEngine::default(),
            drag: None,
            trim: None,
            marker_drag: None,
            pan_last_x: None,
            scrubbing: false,
            drop_error: None,
            snap_guide_ms: None,
            preview_lane: None,
        }
    }

    fn metrics(&self) -> TimelineMetrics {
        TimelineMetrics::new(self.store.project.ui.zoom, self.store.project.ui.scroll_x)
    }

    fn drag_tool_active(&self) -> bool {
        matches!(
            self.store.project.ui.active_tool,
            ActiveTool::Select | ActiveTool::RippleEdit
        )
    }

    /// Ruler scrub (lanes-local px). TS ruler never touches selection;
    /// a marker-pin grab captures the pointer instead (never seeks).
    pub fn on_ruler_seek(&mut self, x_px: f64) -> bool {
        if marker_pin_at(&self.store.project, x_px).is_some() {
            return false;
        }
        let ms = self.metrics().screen_x_to_ms(x_px);
        self.store.dispatch(set_playhead(ms))
    }

    /// Ruler press: begin scrub-scrub only on empty ruler (TS pointer
    /// capture; a pin grab never starts a scrub).
    pub fn on_ruler_press(&mut self, x_px: f64) -> bool {
        if marker_pin_at(&self.store.project, x_px).is_some() {
            self.scrubbing = false;
            return false;
        }
        self.scrubbing = true;
        self.on_ruler_seek(x_px)
    }

    /// Ruler move: scrub while the press started on empty ruler.
    pub fn on_ruler_move(&mut self, x_px: f64) -> bool {
        if !self.scrubbing {
            return false;
        }
        self.on_ruler_seek(x_px)
    }

    pub fn on_ruler_release(&mut self) -> bool {
        let was = self.scrubbing;
        self.scrubbing = false;
        was
    }

    /// Clip click: select / trackSelect-forward; razor clicks arrive via
    /// `on_razor_cut`; pen/rectangle/hand/text do nothing on clips in TS.
    pub fn on_clip_clicked(&mut self, id: &str) -> bool {
        match self.store.project.ui.active_tool {
            ActiveTool::Select | ActiveTool::RippleEdit => select_clip(&mut self.store, id, false),
            ActiveTool::TrackSelect => select_track_forward(&mut self.store, id, false),
            _ => false,
        }
    }

    /// Razor click at lanes-local x: px → cursor ms → frame snap → SPLIT.
    pub fn on_razor_cut(&mut self, id: &str, x_px: f64) -> bool {
        let ms = self.metrics().screen_x_to_ms(x_px);
        razor_split_at(&mut self.store, id, ms)
    }

    /// Press (select/rippleEdit only, like TS `handleClipMouseDown`):
    /// immediate select + open the gesture batch + record origin. A stale
    /// open gesture (lost release) is closed first so batches never nest
    /// across gestures.
    pub fn on_press_at(&mut self, id: &str, x_px: f64) -> bool {
        if !self.drag_tool_active() {
            return false;
        }
        let Some(clip) = self.store.project.clips.get(id).cloned() else {
            return false;
        };
        if self.drag.is_some() {
            self.drag = None;
            self.store.end_batch();
            self.snap.clear_lock();
            self.snap_guide_ms = None;
            self.preview_lane = None;
        }
        let changed = select_clip(&mut self.store, id, false);
        self.store.begin_batch();
        self.drag = Some(DragState {
            clip_id: id.to_string(),
            start_x: x_px,
            origin_from: clip.display.from,
            moved: false,
        });
        changed
    }

    /// Pointer move: live lane-switch + snapped time move, dispatched for
    /// real each event (TS `runDragFlush`); the open batch keeps one undo.
    pub fn on_drag_move(&mut self, id: &str, x_px: f64, y_px: f64) -> bool {
        if !self.drag_tool_active() {
            return false;
        }
        let mut st = match self.drag.clone() {
            Some(d) if d.clip_id == id => d,
            _ => return false,
        };
        st.moved = true;
        self.drag = Some(st.clone());
        let ppm = self.metrics().px_per_ms().max(1e-9);
        let delta_ms = (x_px - st.start_x) / ppm;
        let lane = lane_at_y(&self.store.project, y_px);
        let Some(clip) = self.store.project.clips.get(id).cloned() else {
            return false;
        };
        // New-track preview zone: horizontal follows, lane switch deferred
        // to the release commit (TS `previewActiveNow` branch).
        if let Some((top, label)) =
            preview_zone(&self.store, id, lane.as_deref(), y_px, LANE_H, GROUP_SEP_H)
        {
            self.preview_lane = Some(PreviewLane { y: top, label });
            self.drop_error = None;
            let (_, snap_r) = commit_move_full(
                &mut self.store,
                id,
                st.origin_from,
                delta_ms,
                None,
                Some(&mut self.snap),
            );
            self.note_snap(&snap_r);
            return true;
        }
        self.preview_lane = None;
        // Lane switch first (position-preserving, group-validated by the
        // reducer; invalid targets raise the TS drop error and keep time
        // moving on the current lane).
        if let Some(tid) = lane {
            if tid != clip.track_id {
                let from = clip.display.from;
                if self.store.dispatch(move_clip(id, from, Some(tid.clone()))) {
                    self.drop_error = None;
                } else if let Some(target) = self.store.project.tracks.get(&tid) {
                    self.drop_error = Some(format!(
                        "{} clips cannot be moved to {} tracks",
                        capitalize(clip_kind(&clip.clip_type)),
                        group_name(&group_of(target))
                    ));
                }
            } else {
                self.drop_error = None;
            }
        }
        let (changed, snap_r) = commit_move_full(
            &mut self.store,
            id,
            st.origin_from,
            delta_ms,
            None,
            Some(&mut self.snap),
        );
        self.note_snap(&snap_r);
        changed
    }

    fn note_snap(&mut self, snap_r: &Option<MagneticSnapResult>) {
        self.snap_guide_ms = snap_r.as_ref().and_then(|r| {
            if r.in_magnetic_zone {
                r.snap_edge
            } else {
                None
            }
        });
    }

    /// Release: flush the final position (only when a move landed — a pure
    /// click dispatches nothing, TS `dragPointerRef` gate), commit a pending
    /// preview lane inside the still-open batch, then close it (TS
    /// `handleMouseUp` — create + move collapse into one undo entry).
    pub fn on_release(&mut self, id: &str, x_px: f64, y_px: f64) -> bool {
        let moved = self.drag.as_ref().map(|d| d.moved).unwrap_or(false);
        if self.drag.as_ref().map(|d| d.clip_id.as_str()) != Some(id) {
            return false;
        }
        let previewed = self.preview_lane.is_some();
        if previewed {
            self.on_drag_move(id, x_px, y_px);
            commit_preview_lane(&mut self.store, id);
        } else if moved {
            self.on_drag_move(id, x_px, y_px);
        }
        self.drag = None;
        self.store.end_batch();
        self.snap.clear_lock();
        self.snap_guide_ms = None;
        self.preview_lane = None;
        true
    }

    /// Drag cancel (Esc): abort the batch and roll back to press state —
    /// the TS `cancelBatch(restore)` mechanism the timeline never wires.
    pub fn on_cancel_drag(&mut self) -> bool {
        if self.drag.is_none() {
            return false;
        }
        self.drag = None;
        self.store.cancel_batch(true);
        self.snap.clear_lock();
        self.snap_guide_ms = None;
        self.preview_lane = None;
        self.drop_error = None;
        true
    }

    /// Trim press: open the batch and record the trim origin (TS
    /// `startClipTrimDrag`; handles only exist for select/rippleEdit).
    pub fn on_trim_press(&mut self, id: &str, edge: &str, x_px: f64) -> bool {
        if !self.drag_tool_active() {
            return false;
        }
        let edge = match edge {
            "left" => TrimEdge::Left,
            "right" => TrimEdge::Right,
            _ => return false,
        };
        let Some(clip) = self.store.project.clips.get(id).cloned() else {
            return false;
        };
        self.store.begin_batch();
        self.trim = Some(TrimState {
            clip_id: id.to_string(),
            edge,
            start_x: x_px,
            origin_trim: clip.trim,
        });
        true
    }

    /// Trim move: frame-quantized dispatch off the fixed origin; shift =
    /// full recovery, rippleEdit tool = ripple (TS `onMove` exactly).
    pub fn on_trim_move(&mut self, id: &str, x_px: f64, shift: bool) -> bool {
        let Some(ts) = self.trim.clone() else {
            return false;
        };
        if ts.clip_id != id {
            return false;
        }
        let ppm = self.metrics().px_per_ms().max(1e-9);
        let ripple = self.store.project.ui.active_tool == ActiveTool::RippleEdit;
        commit_trim(
            &mut self.store,
            id,
            ts.edge,
            ts.origin_trim,
            (x_px - ts.start_x) / ppm,
            ripple,
            shift,
        )
    }

    /// Trim release: close the batch (TS `onUp` → `endBatch("Trim clip")`).
    pub fn on_trim_release(&mut self) -> bool {
        if self.trim.is_none() {
            return false;
        }
        self.trim = None;
        self.store.end_batch();
        true
    }

    /// Hand-tool pan press.
    pub fn on_pan_press(&mut self, x_px: f64) -> bool {
        if self.store.project.ui.active_tool != ActiveTool::Hand {
            return false;
        }
        self.pan_last_x = Some(x_px);
        true
    }

    /// Hand-tool pan move (TS `runPanFlush`: `setScroll(max(0, current-dx))`).
    pub fn on_pan_move(&mut self, x_px: f64) -> bool {
        let Some(last) = self.pan_last_x else {
            return false;
        };
        let dx = x_px - last;
        self.pan_last_x = Some(x_px);
        if dx == 0.0 {
            return false;
        }
        let current = self.store.project.ui.scroll_x;
        self.store
            .dispatch(set_scroll(Some((current - dx).max(0.0)), None))
    }

    pub fn on_pan_release(&mut self) -> bool {
        self.pan_last_x.take().is_some()
    }

    /// Empty-lane click at lanes-local x (TS handleTimelineClick + tool
    /// routing; hand owns press/move pan so clicks ignore it; text creation
    /// is N8 — playhead only until then).
    pub fn on_empty(&mut self, x_px: f64) -> bool {
        use octavius_core::model::ActiveTool::*;
        let ms = self.metrics().screen_x_to_ms(x_px);
        match self.store.project.ui.active_tool {
            Hand => false,
            TrackSelect => select_track_forward_from_time(&mut self.store, ms.max(0.0)),
            Pen | Rectangle | Text => self.store.dispatch(set_playhead(ms)),
            _ => {
                let seeked = self.store.dispatch(set_playhead(ms));
                seeked | clear_selection(&mut self.store)
            }
        }
    }

    pub fn on_tool(&mut self, id: &str) -> bool {
        set_active_tool(&mut self.store, id)
    }

    pub fn on_delete(&mut self) -> bool {
        delete_selection(&mut self.store)
    }

    pub fn on_split(&mut self) -> bool {
        split_at_playhead(&mut self.store)
    }

    pub fn on_marker(&mut self) -> bool {
        add_marker_at_playhead(&mut self.store);
        true
    }

    pub fn on_marker_seek(&mut self, next: bool) -> bool {
        marker_seek(&mut self.store, next)
    }

    pub fn on_zoom(&mut self, zoom_in: bool) -> bool {
        zoom_step(&mut self.store, zoom_in)
    }

    /// Marker pin press/move/release (TS pin drag: 3px threshold,
    /// `max(0, …)` clamp, unbatched like the source).
    pub fn on_marker_press(&mut self, id: &str, x_px: f64) -> bool {
        let Some(m) = self
            .store
            .project
            .timeline_markers
            .iter()
            .find(|m| m.id == id)
        else {
            return false;
        };
        self.marker_drag = Some((id.to_string(), x_px, m.time_ms));
        true
    }

    pub fn on_marker_move(&mut self, id: &str, x_px: f64) -> bool {
        let Some((did, start_x, orig)) = self.marker_drag.clone() else {
            return false;
        };
        if did != id {
            return false;
        }
        if (x_px - start_x).abs() < 3.0 {
            return false;
        }
        let ppm = self.metrics().px_per_ms().max(1e-9);
        move_marker_to(&mut self.store, id, orig + (x_px - start_x) / ppm)
    }

    pub fn on_marker_release(&mut self) -> bool {
        self.marker_drag.take().is_some()
    }

    /// Ctrl+A / Ctrl+C / Ctrl+V / Ctrl+X (menu-bar parity).
    pub fn on_select_all(&mut self) -> bool {
        select_all_clips(&mut self.store)
    }

    pub fn on_copy(&mut self) -> bool {
        copy_selection(&mut self.store) > 0
    }

    pub fn on_paste(&mut self) -> bool {
        !paste_at_playhead(&mut self.store).is_empty()
    }

    pub fn on_cut(&mut self) -> bool {
        cut_selection(&mut self.store)
    }

    /// Header I/O (+ Shift+P clear): playhead-anchored II/O marks.
    pub fn on_mark_in(&mut self) -> bool {
        toggle_mark_in(&mut self.store)
    }

    pub fn on_mark_out(&mut self) -> bool {
        toggle_mark_out(&mut self.store)
    }

    pub fn on_clear_marks(&mut self) -> bool {
        use octavius_core::commands::clear_marks;
        self.store.dispatch(clear_marks())
    }

    /// Arrow keys: ∓1 frame.
    pub fn on_step_frames(&mut self, frames: i32) -> bool {
        step_frames(&mut self.store, frames)
    }

    /// Track-header controls (TS `toggleLock/toggleMute/toggleHide`,
    /// quick-add, modal delete core).
    pub fn on_toggle_lock(&mut self, track_id: &str) -> bool {
        toggle_track_lock(&mut self.store, track_id)
    }

    pub fn on_toggle_mute(&mut self, track_id: &str) -> bool {
        toggle_track_mute(&mut self.store, track_id)
    }

    pub fn on_toggle_hide(&mut self, track_id: &str) -> bool {
        toggle_track_hide(&mut self.store, track_id)
    }

    pub fn on_add_track(&mut self) -> bool {
        add_video_track(&mut self.store);
        true
    }

    pub fn on_delete_track(&mut self, track_id: &str) -> bool {
        delete_tracks(&mut self.store, &[track_id.to_string()])
    }

    pub fn undo(&mut self) -> bool {
        self.store.undo()
    }

    pub fn redo(&mut self) -> bool {
        self.store.redo()
    }
}

/// Project engine timeline state onto the Slint timeline: clip blocks, lane
/// rows (+group for control gating), playhead line, active tool, ruler
/// ticks over the Rust-owned lanes window, snap guideline, preview ghost,
/// drop-error notice. Called after every engine mutation.
pub fn apply_timeline(window: &MainWindow, ctl: &TimelineController, lanes_w_px: f64) {
    let project = &ctl.store.project;
    let (rows, blocks, playhead_x) = project_timeline(project);
    let slint_rows: Vec<LaneRow> = rows
        .iter()
        .map(|r| LaneRow {
            id: r.id.clone().into(),
            y: r.y as f32,
            h: r.h as f32,
            label: r.label.clone().into(),
            group: r.group.clone().into(),
        })
        .collect();
    let slint_blocks: Vec<ClipBlock> = blocks
        .iter()
        .map(|b| ClipBlock {
            id: b.id.clone().into(),
            x: b.x as f32,
            y: b.y as f32,
            w: b.w as f32,
            h: b.h as f32,
            selected: b.selected,
            label: b.label.clone().into(),
            kind: b.kind.clone().into(),
        })
        .collect();
    let metrics = TimelineMetrics::new(project.ui.zoom, project.ui.scroll_x);
    let ticks: Vec<RulerTick> = project_ruler(project, lanes_w_px)
        .iter()
        .map(|t| RulerTick {
            x: t.x as f32,
            label: t.label.clone().into(),
        })
        .collect();
    let pins: Vec<MarkerPin> = project_markers(project)
        .iter()
        .map(|m| MarkerPin {
            id: m.id.clone().into(),
            x: m.x as f32,
        })
        .collect();
    window.set_lane_rows(slint::ModelRc::new(slint::VecModel::from(slint_rows)));
    window.set_clip_blocks(slint::ModelRc::new(slint::VecModel::from(slint_blocks)));
    window.set_ruler_ticks(slint::ModelRc::new(slint::VecModel::from(ticks)));
    window.set_marker_pins(slint::ModelRc::new(slint::VecModel::from(pins)));
    window.set_playhead_x(playhead_x as f32);
    window.set_active_tool(tool_id(&project.ui.active_tool).into());
    match ctl.snap_guide_ms {
        Some(edge) => {
            window.set_snap_guide_x(metrics.ms_to_screen_x(edge) as f32);
            window.set_snap_guide_visible(true);
        }
        None => window.set_snap_guide_visible(false),
    }
    match &ctl.preview_lane {
        Some(p) => {
            window.set_preview_lane_visible(true);
            window.set_preview_lane_y(p.y as f32);
            window.set_preview_lane_label(p.label.clone().into());
        }
        None => window.set_preview_lane_visible(false),
    }
    match &ctl.drop_error {
        Some(msg) => {
            window.set_notice_kind("error".into());
            window.set_notice_title(msg.clone().into());
        }
        None => {
            window.set_notice_kind("".into());
            window.set_notice_title("".into());
        }
    }
}

/// Rust-owned lanes width: center column minus rail, handle, and the N4
/// track-header column (layout math, never Slint).
pub fn lanes_width_px(window: &MainWindow, app: &AppState) -> f64 {
    let (cw, ch) = content_size(window);
    let layout = compute_layout(cw, ch, app);
    (layout.center_w - EDITING_RAIL_W_PX - HANDLE_PX - LABEL_W).max(0.0)
}

/// Full shell refresh: geometry + bindings (existing) then timeline
/// projection (N4). One call per event keeps projection in sync.
pub fn refresh(window: &MainWindow, app: &AppState, ctl: &TimelineController) {
    apply_state(
        window,
        app,
        &ctl.store.project,
        ctl.store.can_undo(),
        ctl.store.can_redo(),
    );
    apply_timeline(window, ctl, lanes_width_px(window, app));
}

type CtlRef = std::rc::Rc<std::cell::RefCell<TimelineController>>;
type AppRef = std::rc::Rc<std::cell::RefCell<AppState>>;

fn wires(
    window: &MainWindow,
    app: &AppRef,
    ctl: &CtlRef,
) -> (slint::Weak<MainWindow>, AppRef, CtlRef) {
    (window.as_weak(), app.clone(), ctl.clone())
}

/// Connect every shell + timeline callback to one controller + app state.
/// `main.rs` and the headless wiring test share this — a single wiring
/// authority. Undo/redo call the store directly (TS `engineStore.undo()` /
/// `redo()`), never dispatched as commands; panel toggles are view state.
pub fn bind_timeline(window: &MainWindow, app: &AppRef, ctl: &CtlRef) {
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_toggle_panel(move |id| {
            apply_toggle(&mut a.borrow_mut(), &id);
            if let Some(w) = weak.upgrade() {
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_undo(move || {
            if let Some(w) = weak.upgrade() {
                if c.borrow_mut().undo() {
                    refresh(&w, &a.borrow(), &c.borrow());
                }
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_redo(move || {
            if let Some(w) = weak.upgrade() {
                if c.borrow_mut().redo() {
                    refresh(&w, &a.borrow(), &c.borrow());
                }
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_delete_selection(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_delete();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_split_at_playhead(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_split();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_add_marker(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_marker();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_zoom_in(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_zoom(true);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_zoom_out(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_zoom(false);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_tool_changed(move |id| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_tool(&id);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clip_clicked(move |id| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_clip_clicked(&id);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_razor_cut(move |id, x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_razor_cut(&id, x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clip_pressed(move |id, x, _y| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_press_at(&id, x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clip_released(move |id, x, y| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_release(&id, x as f64, y as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_empty_clicked(move |x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_empty(x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_seek(move |x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_ruler_seek(x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_ruler_pressed(move |x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_ruler_press(x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_ruler_moved(move |x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_ruler_move(x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_ruler_released(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_ruler_release();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clip_moved(move |id, x, y| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_drag_move(&id, x as f64, y as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clip_cancelled(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_cancel_drag();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_trim_pressed(move |id, edge, x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_trim_press(&id, &edge, x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_trim_moved(move |id, x, shift| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_trim_move(&id, x as f64, shift);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_trim_released(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_trim_release();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_empty_pressed(move |x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_pan_press(x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_empty_moved(move |x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_pan_move(x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_empty_released(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_pan_release();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_lane_lock(move |id| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_toggle_lock(&id);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_lane_mute(move |id| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_toggle_mute(&id);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_lane_hide(move |id| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_toggle_hide(&id);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_add_track(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_add_track();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_delete_track(move |id| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_delete_track(&id);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_marker_pressed(move |id, x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_marker_press(&id, x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_marker_moved(move |id, x| {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_marker_move(&id, x as f64);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_marker_released(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_marker_release();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_select_all(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_select_all();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clipboard_copy(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_copy();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clipboard_paste(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_paste();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clipboard_cut(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_cut();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_mark_in(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_mark_in();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_mark_out(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_mark_out();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_clear_marks(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_clear_marks();
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
    {
        let (weak, a, c) = wires(window, app, ctl);
        window.on_marker_next(move || {
            if let Some(w) = weak.upgrade() {
                c.borrow_mut().on_marker_seek(true);
                refresh(&w, &a.borrow(), &c.borrow());
            }
        });
    }
}
