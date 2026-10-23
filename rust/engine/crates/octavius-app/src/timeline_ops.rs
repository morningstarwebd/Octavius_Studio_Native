//! N4 timeline interaction operations — TS-EXACT behavior behind native emitters.
//!
//! TS authorities (`video-editor/src/features/editor/`):
//! - `timeline/timeline.tsx` — click/select/razor/drag/trim/copy/paste/cut/
//!   group/merge menubar paths, empty-click seek+clear, transition bridge
//! - `timeline/selection-manager.ts` — startDrag→select, endDrag→moveClip
//!   commit (`max(0, from + dx/pxPerMs)`), shift-toggle multi-select
//! - `engine/subsystems/snap-engine.ts` — Premiere-style magnetic snap,
//!   collision clamp, hysteresis lock, legacy snap (ported below; the TS
//!   singleton read `engineStore` internally, so state is passed explicitly)
//! - `timeline/clip-clipboard.ts` — deep-copy buffer (lives on [`Store`])
//! - `timeline/new-track-drop-resolver.ts` — lane layout/group math (feeds
//!   the Slint lane projection in `timeline_view`, not this module)
//! - `timeline/markers` (`panels/timeline-markers.tsx`) — add/drag/edit/
//!   delete/next-prev/clear + header `I/O` marks
//! - `hooks/use-shortcuts.ts` + toolbars — Delete, `C` razor/split, `M`,
//!   `+/-` zoom, Shift+Delete ripple
//!
//! TTR status: `tr.cmd --check` was attempted on `new-track-drop-resolver.ts`,
//! `scroll-sync.ts`, `clip-clipboard.ts`, `time-scale.ts` — every file fails
//! with `Unsupported ExportNamedDeclaration` (clip-clipboard additionally with
//! the cross-module import rule). The dialect cannot lower ES module exports
//! at all, so these are minimal semantic ports below, tested against the TS
//! rules they encode. No JSX is translated: behavior only.
//!
//! Every function here ends in [`EditorCommand`]s through [`Store::dispatch`]
//! — emitters never touch the reducer directly and never duplicate it.

use crate::dispatch::Store;
use crate::timeline::TimelineMetrics;
use octavius_core::commands::{
    add_clip, add_marker, add_track, clone_clip, delete_clips, link_clips, move_clip,
    remove_marker, remove_track, remove_transition, ripple_delete, set_mark_in, set_mark_out,
    set_playhead, set_selection, set_tool, set_zoom, split_clip, trim_clip_edge, unlink_clips,
    unmerge_clip, update_marker, update_track, RippleScope, TrimEdge, TrimRecovery,
};
use octavius_core::model::{
    ActiveTool, Clip, ClipType, MarkerColor, TimeRange, TimelineMarker, Track, TrackGroup,
    TrackType,
};
use octavius_core::ripple_delete::{plan_ripple_delete, ripple_plan_has_change, RippleOperation};
use octavius_core::selectors::{
    select_clip_at_playhead, select_fps, select_ordered_tracks, select_track_clips,
};
use octavius_core::time::js_round;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Snap engine port (`engine/subsystems/snap-engine.ts`)
// ---------------------------------------------------------------------------

/// Magnetic pull starts at this pixel distance from a boundary.
pub const MAGNETIC_THRESHOLD_PX: f64 = 20.0;
/// Within this distance, position hard-locks to the boundary.
pub const LOCK_THRESHOLD_PX: f64 = 2.0;
/// While locked, must pull beyond this distance to unlock (hysteresis).
pub const UNLOCK_THRESHOLD_PX: f64 = 6.0;
/// Default snap threshold for non-magnetic snapping (legacy).
pub const SNAP_THRESHOLD_PX: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapPointType {
    ClipStart,
    ClipEnd,
    Playhead,
    Grid,
}

#[derive(Debug, Clone)]
pub struct SnapPoint {
    pub position: f64,
    pub kind: SnapPointType,
    pub clip_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SnapResult {
    pub position: f64,
    pub snapped: bool,
    pub snap_type: Option<SnapPointType>,
}

#[derive(Debug, Clone)]
pub struct MagneticSnapResult {
    pub position: f64,
    pub in_magnetic_zone: bool,
    pub locked: bool,
    pub snap_edge: Option<f64>,
    pub snap_edge_type: Option<TrimEdge>,
    pub boundary_clip_id: Option<String>,
}

/// TS `SnapEngine` singleton, adapted: store state is passed in (clips,
/// playhead, fps) instead of read from `engineStore`.
#[derive(Debug, Clone)]
pub struct SnapEngine {
    pub enabled: bool,
    pub snap_to_grid: bool,
    pub snap_to_playhead: bool,
    pub snap_to_clips: bool,
    locked_edge: Option<f64>,
    locked_clip_id: Option<String>,
    locked_edge_is_start: bool,
    has_lock: bool,
}

impl Default for SnapEngine {
    fn default() -> Self {
        Self {
            enabled: true,
            snap_to_grid: true,
            snap_to_playhead: true,
            snap_to_clips: true,
            locked_edge: None,
            locked_clip_id: None,
            locked_edge_is_start: true,
            has_lock: false,
        }
    }
}

impl SnapEngine {
    pub fn clear_lock(&mut self) {
        self.locked_edge = None;
        self.locked_clip_id = None;
        self.has_lock = false;
    }

    fn same_track<'a>(&self, clips: &'a [Clip], track_id: &str, exclude: &str) -> Vec<&'a Clip> {
        clips
            .iter()
            .filter(|c| c.track_id == track_id && c.id != exclude)
            .collect()
    }

    pub fn get_snap_points(
        &self,
        clips: &[Clip],
        playhead_ms: f64,
        exclude_clip_id: &str,
    ) -> Vec<SnapPoint> {
        let mut points = Vec::new();
        if self.snap_to_playhead {
            points.push(SnapPoint {
                position: playhead_ms,
                kind: SnapPointType::Playhead,
                clip_id: None,
            });
        }
        if self.snap_to_clips {
            for clip in clips {
                if clip.id == exclude_clip_id {
                    continue;
                }
                points.push(SnapPoint {
                    position: clip.display.from,
                    kind: SnapPointType::ClipStart,
                    clip_id: Some(clip.id.clone()),
                });
                points.push(SnapPoint {
                    position: clip.display.to,
                    kind: SnapPointType::ClipEnd,
                    clip_id: Some(clip.id.clone()),
                });
            }
        }
        points
    }

    /// TS `clampToCollision`: push out of same-track overlaps to the nearest
    /// non-overlapping position; floor at 0.
    pub fn clamp_to_collision(
        &self,
        desired_ms: f64,
        clip_duration_ms: f64,
        track_id: &str,
        clips: &[Clip],
        exclude_clip_id: &str,
    ) -> f64 {
        let mut pos = desired_ms;
        for c in self.same_track(clips, track_id, exclude_clip_id) {
            let would_overlap = pos < c.display.to && pos + clip_duration_ms > c.display.from;
            if !would_overlap {
                continue;
            }
            let push_right = c.display.to;
            let push_left = c.display.from - clip_duration_ms;
            if (pos - push_right).abs() <= (pos - push_left).abs() {
                pos = pos.max(push_right);
            } else {
                pos = pos.min(push_left);
            }
        }
        pos.max(0.0)
    }

    /// TS `magneticSnap` steps 1–5: collision clamp is applied as the final
    /// step so the position can never cross a boundary.
    pub fn magnetic_snap(
        &mut self,
        desired_ms: f64,
        clip_duration_ms: f64,
        pixels_per_ms: f64,
        exclude_clip_id: &str,
        track_id: &str,
        clips: &[Clip],
        playhead_ms: f64,
    ) -> MagneticSnapResult {
        let no_snap = MagneticSnapResult {
            position: desired_ms,
            in_magnetic_zone: false,
            locked: false,
            snap_edge: None,
            snap_edge_type: None,
            boundary_clip_id: None,
        };
        if !self.enabled {
            self.clear_lock();
            return no_snap;
        }
        let ppm = pixels_per_ms.max(1e-9);
        let magnetic_ms = MAGNETIC_THRESHOLD_PX / ppm;
        let lock_ms = LOCK_THRESHOLD_PX / ppm;
        let unlock_ms = UNLOCK_THRESHOLD_PX / ppm;

        let my_edges = [
            (desired_ms, TrimEdge::Left),
            (desired_ms + clip_duration_ms, TrimEdge::Right),
        ];
        let mut nearest: Option<(f64, f64, TrimEdge, Option<String>)> = None;
        for clip in self.same_track(clips, track_id, exclude_clip_id) {
            for edge in my_edges {
                for b in [
                    (clip.display.from, Some(clip.id.clone())),
                    (clip.display.to, Some(clip.id.clone())),
                ] {
                    let dist = (edge.0 - b.0).abs();
                    if nearest.as_ref().map_or(true, |n| dist < n.1) {
                        nearest = Some((b.0, dist, edge.1, b.1));
                    }
                }
            }
        }
        if self.snap_to_playhead {
            for edge in my_edges {
                let dist = (edge.0 - playhead_ms).abs();
                if nearest.as_ref().map_or(true, |n| dist < n.1) {
                    nearest = Some((playhead_ms, dist, edge.1, None));
                }
            }
        }

        // Hysteresis maintenance when no boundary is in range.
        let locked_pos = |is_start: bool, dur: f64, edge: f64| {
            if is_start {
                edge
            } else {
                edge - dur
            }
        };
        let in_range = match nearest.as_ref() {
            Some((_, dist, _, _)) => *dist <= magnetic_ms,
            None => false,
        };
        if !in_range {
            if self.has_lock {
                let edge = self.locked_edge.unwrap_or(desired_ms);
                let cur = if self.locked_edge_is_start {
                    desired_ms
                } else {
                    desired_ms + clip_duration_ms
                };
                if (cur - edge).abs() <= unlock_ms {
                    let p = self.clamp_to_collision(
                        locked_pos(self.locked_edge_is_start, clip_duration_ms, edge),
                        clip_duration_ms,
                        track_id,
                        clips,
                        exclude_clip_id,
                    );
                    return MagneticSnapResult {
                        position: p,
                        in_magnetic_zone: true,
                        locked: true,
                        snap_edge: Some(edge),
                        snap_edge_type: Some(if self.locked_edge_is_start {
                            TrimEdge::Left
                        } else {
                            TrimEdge::Right
                        }),
                        boundary_clip_id: self.locked_clip_id.clone(),
                    };
                }
                self.clear_lock();
            }
            let p = self.clamp_to_collision(
                desired_ms,
                clip_duration_ms,
                track_id,
                clips,
                exclude_clip_id,
            );
            return MagneticSnapResult {
                position: p,
                ..no_snap
            };
        }
        let (boundary, nearest_dist, edge_type, clip_id) =
            nearest
                .clone()
                .unwrap_or((desired_ms, f64::INFINITY, TrimEdge::Left, None));

        if self.has_lock {
            let edge = self.locked_edge.unwrap_or(boundary);
            let cur = if self.locked_edge_is_start {
                desired_ms
            } else {
                desired_ms + clip_duration_ms
            };
            if (cur - edge).abs() > unlock_ms {
                self.clear_lock();
            } else {
                let p = self.clamp_to_collision(
                    locked_pos(self.locked_edge_is_start, clip_duration_ms, edge),
                    clip_duration_ms,
                    track_id,
                    clips,
                    exclude_clip_id,
                );
                return MagneticSnapResult {
                    position: p,
                    in_magnetic_zone: true,
                    locked: true,
                    snap_edge: Some(edge),
                    snap_edge_type: Some(if self.locked_edge_is_start {
                        TrimEdge::Left
                    } else {
                        TrimEdge::Right
                    }),
                    boundary_clip_id: self.locked_clip_id.clone(),
                };
            }
        }

        if nearest_dist <= lock_ms {
            self.locked_edge = Some(boundary);
            self.locked_clip_id = clip_id.clone();
            self.locked_edge_is_start = edge_type == TrimEdge::Left;
            self.has_lock = true;
            let locked = locked_pos(self.locked_edge_is_start, clip_duration_ms, boundary);
            let p =
                self.clamp_to_collision(locked, clip_duration_ms, track_id, clips, exclude_clip_id);
            return MagneticSnapResult {
                position: p,
                in_magnetic_zone: true,
                locked: true,
                snap_edge: Some(boundary),
                snap_edge_type: Some(edge_type),
                boundary_clip_id: clip_id,
            };
        }

        // Magnetic pull, quadratic falloff, then collision clamp.
        let dist = nearest_dist;
        let t = (dist / magnetic_ms).min(1.0);
        let force = (1.0 - t) * (1.0 - t);
        let moving_edge = if edge_type == TrimEdge::Left {
            desired_ms
        } else {
            desired_ms + clip_duration_ms
        };
        let pulled_edge = moving_edge + (boundary - moving_edge) * force;
        let pulled = if edge_type == TrimEdge::Left {
            pulled_edge
        } else {
            pulled_edge - clip_duration_ms
        };
        let p = self.clamp_to_collision(pulled, clip_duration_ms, track_id, clips, exclude_clip_id);
        MagneticSnapResult {
            position: p,
            in_magnetic_zone: true,
            locked: false,
            snap_edge: Some(boundary),
            snap_edge_type: Some(edge_type),
            boundary_clip_id: clip_id,
        }
    }

    /// TS legacy `snap`: clip edges/playhead within 8px, else frame grid.
    pub fn snap(
        &self,
        position: f64,
        pixels_per_ms: f64,
        exclude_clip_id: &str,
        clips: &[Clip],
        playhead_ms: f64,
        fps: f64,
    ) -> SnapResult {
        if !self.enabled {
            return SnapResult {
                position,
                snapped: false,
                snap_type: None,
            };
        }
        let threshold = SNAP_THRESHOLD_PX / pixels_per_ms.max(1e-9);
        for point in self.get_snap_points(clips, playhead_ms, exclude_clip_id) {
            if (position - point.position).abs() <= threshold {
                return SnapResult {
                    position: point.position,
                    snapped: true,
                    snap_type: Some(point.kind),
                };
            }
        }
        if self.snap_to_grid {
            let frame_ms = 1000.0 / fps.max(1.0);
            let grid = frame_ms * 5.0;
            let snapped = js_round(position / grid) * grid;
            if (position - snapped).abs() <= threshold {
                return SnapResult {
                    position: snapped,
                    snapped: true,
                    snap_type: Some(SnapPointType::Grid),
                };
            }
        }
        SnapResult {
            position,
            snapped: false,
            snap_type: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Tool ids (`editing-toolbar.tsx` EditorTool; timeline-toolbar cut/slip are
// toolbar-local and NOT engine tools — rejected here, N14)
// ---------------------------------------------------------------------------

/// Parse an editing-rail tool id into the engine tool union.
pub fn parse_tool_id(id: &str) -> Option<ActiveTool> {
    match id {
        "select" => Some(ActiveTool::Select),
        "trackSelect" => Some(ActiveTool::TrackSelect),
        "rippleEdit" => Some(ActiveTool::RippleEdit),
        "razor" => Some(ActiveTool::Razor),
        "pen" => Some(ActiveTool::Pen),
        "rectangle" => Some(ActiveTool::Rectangle),
        "hand" => Some(ActiveTool::Hand),
        "text" => Some(ActiveTool::Text),
        _ => None,
    }
}

/// TS `setTool(tool)`: route an editing-rail change into engine state.
pub fn set_active_tool(store: &mut Store, tool_id: &str) -> bool {
    match parse_tool_id(tool_id) {
        Some(tool) => store.dispatch(set_tool(tool)),
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Selection (`timeline.tsx` handleClipClick + selection-manager selectMultiple)
// ---------------------------------------------------------------------------

/// TS `getLinkedClipIds`: the clip plus every clip sharing its link group.
pub fn linked_clip_ids(store: &Store, clip_id: &str) -> Vec<String> {
    let Some(clip) = store.project.clips.get(clip_id) else {
        return vec![];
    };
    match &clip.link_group_id {
        None => vec![clip_id.to_string()],
        Some(group) => {
            let mut ids: Vec<String> = store
                .project
                .clips
                .values()
                .filter(|c| c.link_group_id.as_deref() == Some(group.as_str()))
                .map(|c| c.id.clone())
                .collect();
            ids.sort();
            ids
        }
    }
}

/// Plain click: select the clip's whole link group (TS handleClipClick).
/// Additive (shift): toggle the group in/out of the selection.
pub fn select_clip(store: &mut Store, clip_id: &str, additive: bool) -> bool {
    if !store.project.clips.contains_key(clip_id) {
        return false;
    }
    let group = linked_clip_ids(store, clip_id);
    if !additive {
        return store.dispatch(set_selection(group));
    }
    let mut sel = store.project.ui.selection.clone();
    if group.iter().all(|id| sel.contains(id)) {
        sel.retain(|id| !group.contains(id));
    } else {
        for id in &group {
            if !sel.contains(id) {
                sel.push(id.clone());
            }
        }
    }
    store.dispatch(set_selection(sel))
}

/// TS `clearSelection()`.
pub fn clear_selection(store: &mut Store) -> bool {
    if store.project.ui.selection.is_empty() {
        return false;
    }
    store.dispatch(set_selection(vec![]))
}

// ---------------------------------------------------------------------------
// Razor / split (`timeline.tsx` razor click + header/doSplit + `C`)
// ---------------------------------------------------------------------------

/// Razor click at `cursor_ms`: frame-snap (`frame = round(ms/1000*fps)`,
/// `cut = frame/fps*1000`) then `SPLIT_CLIP` with the TS strict guard
/// (`from < cut < to`). Returns false when the cut falls on an edge.
pub fn razor_split_at(store: &mut Store, clip_id: &str, cursor_ms: f64) -> bool {
    let Some(clip) = store.project.clips.get(clip_id) else {
        return false;
    };
    let fps = select_fps(&store.project).max(1.0);
    let cut = js_round(cursor_ms / 1000.0 * fps) / fps * 1000.0;
    if !(clip.display.from < cut && cut < clip.display.to) {
        return false;
    }
    store.dispatch(split_clip(clip_id, cut))
}

/// Split button / second-`C` press: prefer `selection[0]`, fall back to the
/// clip under the playhead (`selectClipAtPlayhead`), cut at playhead time.
pub fn split_at_playhead(store: &mut Store) -> bool {
    let target = store
        .project
        .ui
        .selection
        .first()
        .cloned()
        .or_else(|| select_clip_at_playhead(&store.project).map(|c| c.id.clone()));
    let Some(id) = target else {
        return false;
    };
    if !store.project.clips.contains_key(&id) {
        return false;
    }
    let t = store.project.ui.playhead_time;
    store.dispatch(split_clip(&id, t))
}

// ---------------------------------------------------------------------------
// Delete (`header.tsx` / toolbars / Del / clip menu Clear)
// ---------------------------------------------------------------------------

/// Delete the selection: clip ids go through one `DELETE_CLIP`, transition
/// ids each through `REMOVE_TRANSITION` (header/toolbar/menu-bar parity).
pub fn delete_selection(store: &mut Store) -> bool {
    let sel = store.project.ui.selection.clone();
    let clips: Vec<String> = sel
        .iter()
        .filter(|id| store.project.clips.contains_key(id.as_str()))
        .cloned()
        .collect();
    let transitions: Vec<String> = sel
        .iter()
        .filter(|id| store.project.transitions.contains_key(id.as_str()))
        .cloned()
        .collect();
    if clips.is_empty() && transitions.is_empty() {
        return false;
    }
    let mut changed = false;
    if !clips.is_empty() {
        changed |= store.dispatch(delete_clips(clips));
    }
    for id in transitions {
        changed |= store.dispatch(remove_transition(&id));
    }
    changed
}

// ---------------------------------------------------------------------------
// Drag / move commit (`selection-manager.ts` endDrag + `timeline.tsx`
// runDragFlush commit; per-frame live preview is a visual refinement — the
// committed end state is identical and history-clean in one entry per clip)
// ---------------------------------------------------------------------------

/// Commit a drag step from ORIGIN (TS `runDragFlush`: `newStart =
/// max(0, dragStartTime + deltaTime)` — absolute from press origin, so
/// repeated move events are idempotent): magnetic snap when an engine is
/// supplied, then `MOVE_CLIP` for the clip plus every linked sibling shifted
/// by the dragged clip's applied delta (TS linked fan-out). Same-lane steps
/// pass `target_track_id = None`; lane-switch steps pass the detected lane.
/// Returns (changed, snap outcome for the guideline overlay).
pub fn commit_move_full(
    store: &mut Store,
    clip_id: &str,
    origin_from_ms: f64,
    delta_ms: f64,
    target_track_id: Option<String>,
    snap: Option<&mut SnapEngine>,
) -> (bool, Option<MagneticSnapResult>) {
    let Some(clip) = store.project.clips.get(clip_id).cloned() else {
        return (false, None);
    };
    let track_id = target_track_id.unwrap_or(clip.track_id.clone());
    let raw = (origin_from_ms + delta_ms).max(0.0);
    let duration = clip.duration_ms();
    let mut snap_out = None;
    let new_start = match snap {
        None => raw,
        Some(engine) => {
            let metrics = TimelineMetrics::new(store.project.ui.zoom, store.project.ui.scroll_x);
            let clips: Vec<Clip> = store.project.clips.values().cloned().collect();
            let r = engine.magnetic_snap(
                raw,
                duration,
                metrics.px_per_ms(),
                clip_id,
                &track_id,
                &clips,
                store.project.ui.playhead_time,
            );
            let pos = r.position.max(0.0);
            snap_out = Some(MagneticSnapResult { position: pos, ..r });
            pos
        }
    };
    let delta = new_start - clip.display.from;
    // Fan-out over the link group at the same delta (TS linked moveClip).
    let mut ids = linked_clip_ids(store, clip_id);
    ids.sort();
    let mut changed = false;
    for id in ids {
        let from = store
            .project
            .clips
            .get(&id)
            .map(|c| c.display.from)
            .unwrap_or(0.0);
        let same_track = store
            .project
            .clips
            .get(&id)
            .map(|c| c.track_id.clone())
            .unwrap_or_default();
        let cross = if same_track == track_id {
            None
        } else {
            Some(track_id.clone())
        };
        // The dragged clip carries the detected lane; siblings keep theirs
        // unless the whole group moves lanes (TS moves linked along).
        let lane = if id == clip_id { cross } else { None };
        changed |= store.dispatch(move_clip(&id, (from + delta).max(0.0), lane));
    }
    (changed, snap_out)
}

/// Origin-based single-step wrapper (click-commit, tests, callers without a
/// guideline need).
pub fn commit_move(
    store: &mut Store,
    clip_id: &str,
    origin_from_ms: f64,
    delta_ms: f64,
    target_track_id: Option<String>,
    snap: Option<&mut SnapEngine>,
) -> bool {
    commit_move_full(
        store,
        clip_id,
        origin_from_ms,
        delta_ms,
        target_track_id,
        snap,
    )
    .0
}

// ---------------------------------------------------------------------------
// Trim commit (`timeline.tsx` startClipTrimDrag: frame-quantized delta,
// shift = full recovery, rippleEdit tool = ripple)
// ---------------------------------------------------------------------------

/// Commit a trim step from TRIM-space ORIGIN (TS `startClipTrimDrag` holds a
/// fixed `origTrim`; repeated move events recompute off the origin, so they
/// are idempotent): `deltaMs` frame-quantized, right edge extends `to`,
/// left edge advances `from`. Linked companions follow via the reducer.
pub fn commit_trim(
    store: &mut Store,
    clip_id: &str,
    edge: TrimEdge,
    origin_trim: TimeRange,
    raw_delta_ms: f64,
    ripple: bool,
    full_recovery: bool,
) -> bool {
    if !store.project.clips.contains_key(clip_id) {
        return false;
    };
    let fps = select_fps(&store.project).max(1.0);
    let frame_ms = 1000.0 / fps;
    let delta = js_round(raw_delta_ms / frame_ms) * frame_ms;
    let new_trim = match edge {
        TrimEdge::Right => TimeRange {
            from: origin_trim.from,
            to: origin_trim.to + delta,
        },
        TrimEdge::Left => TimeRange {
            from: origin_trim.from + delta,
            to: origin_trim.to,
        },
    };
    let recovery = if full_recovery {
        TrimRecovery::Full
    } else {
        TrimRecovery::Soft
    };
    store.dispatch(trim_clip_edge(
        clip_id,
        edge,
        new_trim,
        Some(ripple),
        Some(recovery),
    ))
}

// ---------------------------------------------------------------------------
// Clipboard (`timeline.tsx` handleCopy/handlePaste/handleCut)
// ---------------------------------------------------------------------------

/// Copy: buffer deep copies of the selected clips (menu-clip fallback omitted
/// — native emitters always pass explicit selection; empty → 0).
///
/// Delegates to [`Store::copy_to_clipboard`] so the command path
/// (`COPY_SELECTION`) and the ops path can never drift.
pub fn copy_selection(store: &mut Store) -> usize {
    store.copy_to_clipboard(&[]);
    store.clipboard.len()
}

/// Paste: `offset = playhead - minFrom`, fresh ids, link groups stripped,
/// same source lanes, then select the new clips (TS handlePaste exactly).
///
/// **ONE history entry** — the fan-out runs inside a store batch. TS writes N
/// entries today; batching is a shared-contract fix (ledger §10.1 + I.6).
pub fn paste_at_playhead(store: &mut Store) -> Vec<String> {
    if !store.paste_from_clipboard(None) {
        return vec![];
    }
    // Newly pasted ids are exactly the selection the paste installed.
    store.project.ui.selection.clone()
}

/// Cut: copy, then delete via the transition-aware path (menu-bar parity:
/// `setClipboard` + `DELETE_CLIP` + `removeTransition`).
pub fn cut_selection(store: &mut Store) -> bool {
    store.cut_to_clipboard(&[])
}

// ---------------------------------------------------------------------------
// Shape tool (`§2 rectangle`) — real `ClipType::Shape`
//
// The TS tool created a text clip flagged as a shape with dead size/colour
// fields, so the native `render_shape` never received `backgroundColor` /
// `borderRadius` / `width` / `height`. Native emits a REAL shape clip through
// `SHAPE_ADD` carrying exactly the keys `clip_eval::shape_style` reads.
// ---------------------------------------------------------------------------

/// Default shape geometry (TS rectangle tool drag-to-size starts here).
pub const DEFAULT_SHAPE_WIDTH: f64 = 100.0;
pub const DEFAULT_SHAPE_HEIGHT: f64 = 100.0;
/// Preview default solid fill (`clip_eval.rs` falls back to `#808080`).
pub const DEFAULT_SHAPE_COLOR: &str = "#808080";
/// TS rectangle tool creates a 5 s clip like the text tool.
pub const DEFAULT_SHAPE_DURATION_MS: f64 = 5000.0;

/// Build a real Shape clip. `x`/`y` are the box top-left in canvas px (the
/// v4 TRANSFORM_CONTRACT semantics `render_shape` reads), `width`/`height` the
/// element box used for `borderRadius` normalization and click-position.
#[allow(clippy::too_many_arguments)]
pub fn make_shape_clip(
    clip_id: &str,
    track_id: &str,
    start_ms: f64,
    duration_ms: f64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    background_color: &str,
    border_radius: f64,
) -> Clip {
    let mut transform = octavius_core::model::Transform::default();
    transform.x = x;
    transform.y = y;
    Clip {
        id: clip_id.to_string(),
        clip_type: ClipType::Shape,
        track_id: track_id.to_string(),
        asset_id: None,
        name: "Shape".to_string(),
        display: TimeRange {
            from: start_ms,
            to: start_ms + duration_ms.max(1.0),
        },
        trim: TimeRange {
            from: 0.0,
            to: duration_ms.max(1.0),
        },
        transform,
        details: serde_json::json!({
            "backgroundColor": background_color,
            "borderRadius": border_radius,
            "width": width,
            "height": height,
        }),
        applied_effects: vec![],
        effect_ids: vec![],
        keyframe_ids: vec![],
        metadata: None,
        link_group_id: None,
        is_rotoscope_subject: false,
        rotoscope_source_track_id: None,
        rotoscope_matte_set_id: None,
        rotoscope_matte_version: None,
        rotoscope_matte_quality: None,
        label: None,
        is_merged: false,
        merged_clip_data: None,
        source_fps: None,
        source_duration: None,
        insertion_in: None,
        insertion_out: None,
    }
}

/// `rectangle` tool: create a real shape at `start_ms` on `track_id`.
/// Returns the new clip id, or `None` when the track does not exist.
#[allow(clippy::too_many_arguments)]
pub fn add_shape_at(
    store: &mut Store,
    track_id: &str,
    start_ms: f64,
    duration_ms: f64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    background_color: &str,
    border_radius: f64,
) -> Option<String> {
    if !store.project.tracks.contains_key(track_id) {
        return None;
    }
    let id = uuid::Uuid::new_v4().to_string();
    let clip = make_shape_clip(
        &id,
        track_id,
        start_ms,
        duration_ms,
        x,
        y,
        width,
        height,
        background_color,
        border_radius,
    );
    store
        .dispatch(octavius_core::commands::EditorCommand::ShapeAdd {
            clip,
            trackId: Some(track_id.to_string()),
        })
        .then_some(id)
}

/// `rectangle` tool with drag-to-size: `drag_end` is the pointer release
/// position, so the box is normalized (negative drags flip to a positive box).
#[allow(clippy::too_many_arguments)]
pub fn add_shape_drag(
    store: &mut Store,
    track_id: &str,
    start_ms: f64,
    drag_start: (f64, f64),
    drag_end: (f64, f64),
) -> Option<String> {
    let x = drag_start.0.min(drag_end.0);
    let y = drag_start.1.min(drag_end.1);
    let w = (drag_end.0 - drag_start.0).abs().max(1.0);
    let h = (drag_end.1 - drag_start.1).abs().max(1.0);
    add_shape_at(
        store,
        track_id,
        start_ms,
        DEFAULT_SHAPE_DURATION_MS,
        x,
        y,
        w,
        h,
        DEFAULT_SHAPE_COLOR,
        0.0,
    )
}

// ---------------------------------------------------------------------------
// Clone / link (`header.tsx` cloneClip, timeline group/ungroup, Ctrl+L)
// ---------------------------------------------------------------------------

pub fn clone_selected(store: &mut Store, clip_id: &str) -> bool {
    if !store.project.clips.contains_key(clip_id) {
        return false;
    }
    store.dispatch(clone_clip(clip_id))
}

pub fn link_selection(store: &mut Store) -> bool {
    let sel = store.project.ui.selection.clone();
    if sel.len() < 2 {
        return false;
    }
    store.dispatch(link_clips(sel))
}

pub fn unlink_selection(store: &mut Store) -> bool {
    let sel = store.project.ui.selection.clone();
    if sel.is_empty() {
        return false;
    }
    store.dispatch(unlink_clips(sel))
}

pub fn unmerge_selected(store: &mut Store, clip_id: &str) -> bool {
    if !store.project.clips.contains_key(clip_id) {
        return false;
    }
    store.dispatch(unmerge_clip(clip_id))
}

// ---------------------------------------------------------------------------
// Markers (`panels/timeline-markers.tsx` + header I/O)
// ---------------------------------------------------------------------------

/// `M`: marker at the playhead (`label "Marker"`, color1, sequence type).
pub fn add_marker_at_playhead(store: &mut Store) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    store.dispatch(add_marker(TimelineMarker {
        id: id.clone(),
        time_ms: store.project.ui.playhead_time,
        end_time_ms: None,
        label: "Marker".to_string(),
        color: MarkerColor::Color1,
        marker_type: "sequence".to_string(),
        clip_id: None,
        notes: None,
    }));
    id
}

/// Next/previous marker seek with the TS ±0.5ms guards.
pub fn marker_seek(store: &mut Store, next: bool) -> bool {
    let t = store.project.ui.playhead_time;
    let mut times: Vec<f64> = store
        .project
        .timeline_markers
        .iter()
        .map(|m| m.time_ms)
        .collect();
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let target = if next {
        times.into_iter().find(|m| *m > t + 0.5)
    } else {
        times.into_iter().rev().find(|m| *m < t - 0.5)
    };
    match target {
        Some(ms) => store.dispatch(set_playhead(ms)),
        None => false,
    }
}

pub fn remove_marker_by_id(store: &mut Store, id: &str) -> bool {
    if !store.project.timeline_markers.iter().any(|m| m.id == id) {
        return false;
    }
    store.dispatch(remove_marker(id))
}

/// Marker pin drag commit (TS pin drag: 3px threshold at the emitter,
/// `max(0, startTime + dx/pxPerMs)`).
pub fn move_marker_to(store: &mut Store, id: &str, time_ms: f64) -> bool {
    if !store.project.timeline_markers.iter().any(|m| m.id == id) {
        return false;
    }
    store.dispatch(update_marker(
        id,
        serde_json::json!({ "timeMs": time_ms.max(0.0) }),
    ))
}

/// Marker pin hit-test for the ruler seek guard (pins capture the pointer
/// in TS, so a grab never seeks): pin within 5px wins.
pub fn marker_pin_at(project: &octavius_core::model::Project, x_px: f64) -> Option<String> {
    let metrics = TimelineMetrics::new(project.ui.zoom, project.ui.scroll_x);
    project
        .timeline_markers
        .iter()
        .map(|m| (&m.id, (metrics.ms_to_screen_x(m.time_ms) - x_px).abs()))
        .filter(|(_, d)| *d <= 5.0)
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(id, _)| id.clone())
}

// ---------------------------------------------------------------------------
// Marks, frame step, select-all (header/menu keyboard paths)
// ---------------------------------------------------------------------------

/// Header `I`: toggle mark-in at the playhead (`|current - ph| < 1` clears).
pub fn toggle_mark_in(store: &mut Store) -> bool {
    let ph = store.project.ui.playhead_time;
    let next = match store.project.ui.mark_in {
        Some(t) if (t - ph).abs() < 1.0 => None,
        _ => Some(ph),
    };
    store.dispatch(set_mark_in(next))
}

/// Header `O`: toggle mark-out at the playhead.
pub fn toggle_mark_out(store: &mut Store) -> bool {
    let ph = store.project.ui.playhead_time;
    let next = match store.project.ui.mark_out {
        Some(t) if (t - ph).abs() < 1.0 => None,
        _ => Some(ph),
    };
    store.dispatch(set_mark_out(next))
}

/// Arrow keys: ∓1 frame at sequence fps, clamped to [markIn ?? 0, markOut].
/// (Player seek/transport is N5; the engine step is N4.)
pub fn step_frames(store: &mut Store, frames: i32) -> bool {
    use octavius_core::commands::set_playhead;
    let fps = select_fps(&store.project).max(1.0);
    let ph = store.project.ui.playhead_time;
    let frame = (ph / 1000.0 * fps).floor() as i32;
    let mut target = (frame + frames) as f64 / fps * 1000.0;
    target = target.max(store.project.ui.mark_in.unwrap_or(0.0));
    if let Some(out) = store.project.ui.mark_out {
        target = target.min(out);
    }
    store.dispatch(set_playhead(target))
}

/// Ctrl+A: select every non-transition clip (TS `type != transition`).
pub fn select_all_clips(store: &mut Store) -> bool {
    let mut ids: Vec<String> = store
        .project
        .clips
        .values()
        .filter(|c| c.clip_type != ClipType::Transition)
        .map(|c| c.id.clone())
        .collect();
    ids.sort();
    store.dispatch(set_selection(ids))
}

// ---------------------------------------------------------------------------
// Zoom (`header.tsx` +/- : out ×0.75, in ×1.5; clamped to the native metrics
// authority range — the TS zoom scale predates the native px-per-ms model)
// ---------------------------------------------------------------------------

pub fn zoom_step(store: &mut Store, zoom_in: bool) -> bool {
    let z = store.project.ui.zoom;
    let next = if zoom_in { z * 1.5 } else { z * 0.75 }.clamp(0.1, 32.0);
    store.dispatch(set_zoom(next))
}

// ---------------------------------------------------------------------------
// Ripple from marks-or-selection (`timeline.tsx` Shift+Delete path)
// ---------------------------------------------------------------------------

/// Regions = marks when both are set, else the selection's clip ranges.
/// Guards on `plan.valid` + change (TS `doRipple` toast path); scope is
/// `all-unlocked` with linked sync preserved. Preview/confirm UI is N4-panel
/// scope; the engine path here is what the preview confirms.
pub fn ripple_from_marks_or_selection(store: &mut Store) -> bool {
    let regions = match (store.project.ui.mark_in, store.project.ui.mark_out) {
        (Some(a), Some(b)) => vec![TimeRange {
            from: a.min(b),
            to: a.max(b),
        }],
        _ => store
            .project
            .ui
            .selection
            .iter()
            .filter_map(|id| store.project.clips.get(id))
            .map(|c| TimeRange {
                from: c.display.from,
                to: c.display.to,
            })
            .collect(),
    };
    if regions.is_empty() {
        return false;
    }
    let op = RippleOperation {
        regions: regions.clone(),
        scope: RippleScope::AllUnlocked,
        preserve_linked_sync: true,
    };
    let plan = plan_ripple_delete(&store.project, &op);
    if !plan.valid || !ripple_plan_has_change(&plan, &store.project) {
        return false;
    }
    store.dispatch(ripple_delete(regions, RippleScope::AllUnlocked, true))
}

// ---------------------------------------------------------------------------
// Lane layout math (`timeline/new-track-drop-resolver.ts` — group order,
// separator, default lane height; feeds the Slint lane projection)
// ---------------------------------------------------------------------------

/// TS `GROUP_ORDER` (selectors.ts:211-216): DOM render order, first = behind.
fn group_rank(g: &TrackGroup) -> u8 {
    match g {
        TrackGroup::Video => 0,
        TrackGroup::Audio => 1,
        TrackGroup::Text => 2,
        TrackGroup::Subtitle => 3,
    }
}

/// Track ids in TS `selectOrderedTracks` order (selectors.ts:218-236).
///
/// Two things matter here and both were previously wrong:
///
/// 1. The **source list is the root sequence's `trackIds` array**, not the
///    track map. TS maps `trackIds → tracks` and filters out missing ones, so
///    a track that is absent from `trackIds` is *never rendered*. Iterating a
///    `HashMap` also made the order non-deterministic for tracks that tie on
///    `(group, order)`.
/// 2. The sort is **stable** (`Array.prototype.sort` is stable; Rust's
///    `sort_by` is a stable merge sort), so ties keep `trackIds` order.
pub fn ordered_track_ids(project: &octavius_core::model::Project) -> Vec<String> {
    let Some(seq) = project.sequences.get(&project.root_sequence_id) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = seq
        .track_ids
        .iter()
        .filter(|id| project.tracks.contains_key(*id))
        .cloned()
        .collect();
    ids.sort_by(|a, b| {
        let ta = &project.tracks[a];
        let tb = &project.tracks[b];
        group_rank(&group_of(ta))
            .cmp(&group_rank(&group_of(tb)))
            .then_with(|| ta.order.cmp(&tb.order))
    });
    ids
}

/// Lane stack in TS **display** order — `getTrackGroups(displayTracks)`
/// (`timeline.tsx:150-176`).
///
/// Groups emit in `subtitle → text → video → audio` order, non-empty only,
/// with `GROUP_SEPARATOR_HEIGHT` between groups. Crucially the visual groups
/// are **reversed** — TS comment verbatim: *"Visual tracks (video/text/subtitle)
/// grow upward: reverse so V2 renders above V1"*. Audio keeps ascending order.
///
/// The previous implementation sorted ascending and never reversed, so V1
/// rendered at the top of the video group instead of the bottom. The
/// authoritative restatement is `new-track-drop-resolver.ts:57-61`:
/// *"video tracks reversed so the highest-order track renders topmost"*.
pub fn ordered_lanes(project: &octavius_core::model::Project) -> Vec<(String, TrackGroup)> {
    let ordered = ordered_track_ids(project);
    let mut out: Vec<(String, TrackGroup)> = Vec::with_capacity(ordered.len());
    for group in [
        TrackGroup::Subtitle,
        TrackGroup::Text,
        TrackGroup::Video,
        TrackGroup::Audio,
    ] {
        let mut ids: Vec<String> = ordered
            .iter()
            .filter(|id| group_of(&project.tracks[*id]) == group)
            .cloned()
            .collect();
        if group != TrackGroup::Audio {
            ids.reverse();
        }
        for id in ids {
            out.push((id, group.clone()));
        }
    }
    out
}

/// Lane group of a track (shared by lane layout + drop validation).
pub fn group_of(track: &Track) -> TrackGroup {
    match track.track_type {
        TrackType::Audio => TrackGroup::Audio,
        TrackType::Caption => TrackGroup::Subtitle,
        TrackType::Text => TrackGroup::Text,
        _ => TrackGroup::Video,
    }
}

/// Y of the top edge of the topmost video lane (TS `getTopVideoLaneTopY`):
/// groups run subtitle → text → video → audio with a separator between
/// non-empty groups; the video origin is returned before any video lane.
pub fn top_video_lane_top_y(
    lanes: &[(String, TrackGroup)],
    lane_h: f64,
    separator_h: f64,
) -> Option<f64> {
    let order = [
        TrackGroup::Subtitle,
        TrackGroup::Text,
        TrackGroup::Video,
        TrackGroup::Audio,
    ];
    let mut y = 0.0;
    let mut started = false;
    for group in order {
        let n = lanes.iter().filter(|(_, g)| *g == group).count();
        if n == 0 {
            continue;
        }
        if group == TrackGroup::Video {
            return Some(y);
        }
        if started {
            y += separator_h;
        }
        y += n as f64 * lane_h;
        started = true;
    }
    None
}

// ---------------------------------------------------------------------------
// Track-select forward (`engine/track-select.ts` — pure; TTR blocked by the
// cross-module import rule, so this is a minimal port over native selectors)
// ---------------------------------------------------------------------------
/// Premiere-style forward selection: boundary = clicked clip's
/// `display.from` (or `origin_ms` for empty clicks, never the playhead);
/// clips at/after the boundary on the anchor track — or every track when
/// `all_tracks` (shift / empty click) — plus linked companions. Selection
/// is UI state: the caller dispatches, never an undo entry by itself.
pub fn track_forward_selection(
    store: &Store,
    anchor_clip_id: Option<&str>,
    origin_ms: f64,
    all_tracks: bool,
) -> Vec<String> {
    let anchor = anchor_clip_id.and_then(|id| store.project.clips.get(id));
    let boundary = anchor.map(|c| c.display.from).unwrap_or(origin_ms);
    let track_ids: Vec<String> = if all_tracks {
        select_ordered_tracks(&store.project)
            .iter()
            .map(|t| t.id.clone())
            .collect()
    } else {
        match anchor {
            Some(c) => vec![c.track_id.clone()],
            None => vec![],
        }
    };
    if track_ids.is_empty() {
        return vec![];
    }
    let mut out = std::collections::BTreeSet::new();
    for track_id in &track_ids {
        for clip in select_track_clips(&store.project, track_id) {
            if clip.display.from >= boundary {
                out.insert(clip.id.clone());
                for linked in linked_clip_ids_for(&store.project, &clip.id) {
                    out.insert(linked);
                }
            }
        }
    }
    out.into_iter().collect()
}

/// Link-group expansion over a borrowed project (track-select fan-out).
fn linked_clip_ids_for(project: &octavius_core::model::Project, clip_id: &str) -> Vec<String> {
    let Some(clip) = project.clips.get(clip_id) else {
        return vec![];
    };
    match &clip.link_group_id {
        None => vec![clip_id.to_string()],
        Some(group) => {
            let mut ids: Vec<String> = project
                .clips
                .values()
                .filter(|c| c.link_group_id.as_deref() == Some(group.as_str()))
                .map(|c| c.id.clone())
                .collect();
            ids.sort();
            ids
        }
    }
}

/// `trackSelect` click: forward-select from the anchor (shift = all tracks).
pub fn select_track_forward(store: &mut Store, clip_id: &str, all_tracks: bool) -> bool {
    if !store.project.clips.contains_key(clip_id) {
        return false;
    }
    let ids = track_forward_selection(store, Some(clip_id), 0.0, all_tracks);
    store.dispatch(set_selection(ids))
}

/// `trackSelect` empty click: forward-select across all tracks from click time.
pub fn select_track_forward_from_time(store: &mut Store, origin_ms: f64) -> bool {
    let ids = track_forward_selection(store, None, origin_ms, true);
    store.dispatch(set_selection(ids))
}

// ---------------------------------------------------------------------------
// Track create/delete + header toggles (`timeline/track-headers.tsx`)
// ---------------------------------------------------------------------------

/// TS `deriveFileTypeGroup` for clips: which lane group a clip belongs to.
pub fn clip_group(clip_type: &ClipType) -> TrackGroup {
    match clip_type {
        ClipType::Audio => TrackGroup::Audio,
        ClipType::Text => TrackGroup::Text,
        ClipType::Caption => TrackGroup::Subtitle,
        _ => TrackGroup::Video,
    }
}

fn track_number(name: &str) -> i32 {
    // TS `/[0-9]+/` first match; no digits → 1.
    let digits: String = name
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<i32>().unwrap_or(1)
}

/// TS quick-add (`handleAddTrack`): `V{max+1}` over digit-bearing video names,
/// order = video lane count. nanoid → uuid is the only adaptation.
pub fn add_video_track(store: &mut Store) -> String {
    let video: Vec<&Track> = store
        .project
        .tracks
        .values()
        .filter(|t| group_of(t) == TrackGroup::Video)
        .collect();
    let max_num = video
        .iter()
        .map(|t| track_number(&t.name))
        .max()
        .unwrap_or(0);
    let id = uuid::Uuid::new_v4().to_string();
    store.dispatch(add_track(Track {
        id: id.clone(),
        track_type: TrackType::Video,
        group: TrackGroup::Video,
        name: format!("V{}", max_num + 1),
        order: video.len() as i32,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: vec![],
        paired_track_id: None,
    }));
    id
}

/// TS `computeNewVideoTrackIdentity` (new-track-drop-resolver): highest
/// `V{n}` + 1 with strict `^V(\d+)$`, order = highest order + 1. Used by the
/// drag-commit new-lane path (unlike quick-add, no renaming is required).
pub fn new_video_track_identity(store: &Store) -> (String, i32) {
    let mut max_num = 0;
    let mut max_order = -1;
    // TS `computeNewVideoTrackIdentity(tracks)` is always called with
    // `selectOrderedTracks` output (timeline.tsx:1262/1575/1887), so the scan
    // must cover exactly the root sequence's members — not the whole map.
    for id in ordered_track_ids(&store.project) {
        let t = &store.project.tracks[&id];
        if group_of(t) != TrackGroup::Video {
            continue;
        }
        if let Some(rest) = t
            .name
            .strip_prefix('V')
            .or_else(|| t.name.strip_prefix('v'))
        {
            if rest.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(n) = rest.parse::<i32>() {
                    max_num = max_num.max(n);
                }
            }
        }
        max_order = max_order.max(t.order);
    }
    (format!("V{}", max_num + 1), max_order + 1)
}

// ---------------------------------------------------------------------------
// External media drop (`store/upload-store.ts` `addFileToTimeline`)
//
// The web UI's media-drop path is a multi-step gesture: optional first-video
// project settings, target resolution (explicit lane → lowest-end lane →
// new lane), gap-fitted placement, clip insertion, sequence-duration
// extension, selection, and a playhead reveal. On the native path that whole
// gesture must be ONE undo entry, so this module owns the sequence and wraps
// it in `begin_batch` / `end_batch` — the same primitive TS uses for
// `addVideoWithAudioExtraction`'s group gesture.
//
// Everything below dispatches through [`Store::dispatch`]; no reducer logic is
// duplicated here (ledger I.1).
// ---------------------------------------------------------------------------

/// File-type → track group, TS `FILE_TYPE_TO_TRACK_GROUP`
/// (`upload-store.ts:110`). Unknown types default to `video`, exactly like
/// the TS `|| "video"` fallback.
pub fn file_type_track_group(file_type: &str) -> TrackGroup {
    match file_type {
        "audio" => TrackGroup::Audio,
        "text" => TrackGroup::Text,
        "caption" => TrackGroup::Subtitle,
        // video / image / adjustment / colormatte / overlay / shape /
        // transition / unknown → video.
        _ => TrackGroup::Video,
    }
}

/// TS `validateFileTypeForTrack` (`upload-store.ts:134`). Returns the
/// user-facing error message, or `None` when the drop is legal.
pub fn validate_file_type_for_track(file_type: &str, track_group: TrackGroup) -> Option<String> {
    let required = file_type_track_group(file_type);
    if required == track_group {
        return None;
    }
    let label = |g: TrackGroup, for_media: bool| match (g, for_media) {
        (TrackGroup::Video, true) => "Video/Image",
        (TrackGroup::Video, false) => "Video",
        (TrackGroup::Audio, _) => "Audio",
        (TrackGroup::Text, true) => "Text",
        (TrackGroup::Text, false) => "Text",
        (TrackGroup::Subtitle, true) => "Caption",
        (TrackGroup::Subtitle, false) => "Subtitle",
    };
    Some(format!(
        "{} clips cannot be moved to {} tracks",
        label(required, true),
        label(track_group, false)
    ))
}

/// `Track.group` with the TS reduction chain
/// (`targetTrack.group || (type === "audio" ? "audio" : type === "caption" ?
/// "subtitle" : type === "text" ? "text" : "video")`) applied.
///
/// `Track.group` carries `#[serde(default)]` in Rust, so a legacy track saved
/// without a `group` key deserializes to `Video` rather than being absent —
/// the TS `||` chain exists to catch exactly that case, and here the same
/// recovery comes from the track's `type` instead.
pub fn track_group_with_fallback(track: &Track) -> TrackGroup {
    match track.track_type {
        TrackType::Audio if track.group == TrackGroup::Video => TrackGroup::Audio,
        TrackType::Text if track.group == TrackGroup::Video => TrackGroup::Text,
        TrackType::Caption if track.group == TrackGroup::Video => TrackGroup::Subtitle,
        _ => track.group.clone(),
    }
}

/// TS `prefix` for auto-created lanes (`upload-store.ts:391`).
fn lane_prefix(group: &TrackGroup) -> &'static str {
    match group {
        TrackGroup::Video => "V",
        TrackGroup::Audio => "A",
        TrackGroup::Text => "T",
        TrackGroup::Subtitle => "S",
    }
}

/// The intent of one external media drop, as the UI understands it at drop
/// time. `target_track_id` is the lane the pointer landed on (or the freshly
/// committed preview lane); `None` means "pick a lane for me".
///
/// Deserialized straight off the IPC boundary (`octavius_drop_media`), so the
/// field names are the camelCase keys the UI sends.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DropIntent {
    /// Drag payload id — becomes the clip's `assetId`, matching TS
    /// `mockUpload.id` reaching `assetId: upload.id`.
    pub asset_id: String,
    /// Display name (`upload.fileName`).
    pub name: String,
    /// Editor file type: `video` / `image` / `audio` / `adjustment` /
    /// `colormatte`. Drives clip type, lane type and validation.
    pub file_type: String,
    /// Playable source (`details.src`).
    pub src: String,
    /// Source duration in ms (TS `durationSec * 1000`).
    pub duration_ms: f64,
    #[serde(default)]
    pub source_in_ms: Option<f64>,
    #[serde(default)]
    pub source_out_ms: Option<f64>,
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub fps: f64,
    /// Resolved drop position; `None` appends to the lane end.
    #[serde(default)]
    pub drop_time_ms: Option<f64>,
    /// Lane the pointer landed on, when any.
    #[serde(default)]
    pub target_track_id: Option<String>,
    /// Colour for a `colormatte` drop (`details.color`).
    #[serde(default)]
    pub color: Option<String>,
}

impl DropIntent {
    /// Clip type derived from `file_type`, TS `upload-store.ts:271`.
    fn clip_type(&self) -> ClipType {
        match self.file_type.as_str() {
            "audio" => ClipType::Audio,
            "image" => ClipType::Image,
            "adjustment" => ClipType::Adjustment,
            "colormatte" => ClipType::ColorMatte,
            _ => ClipType::Video,
        }
    }

    /// Track type for an auto-created lane, TS `upload-store.ts:280`.
    fn track_type(&self) -> TrackType {
        match file_type_track_group(&self.file_type) {
            TrackGroup::Audio => TrackType::Audio,
            TrackGroup::Text => TrackType::Text,
            TrackGroup::Subtitle => TrackType::Caption,
            TrackGroup::Video => TrackType::Video,
        }
    }
}

/// Outcome of one external drop. `error` carries the TS validation message
/// verbatim so the UI's existing `setDropError` path is unchanged.
#[derive(Debug, Clone, PartialEq)]
pub struct DropOutcome {
    pub success: bool,
    pub error: Option<String>,
    pub clip_id: Option<String>,
    pub track_id: Option<String>,
    /// True when this drop materialised a NEW lane (so a caller that had
    /// created a preview lane knows the drop owned it).
    pub created_track: bool,
}

impl DropOutcome {
    fn failed(error: impl Into<String>) -> Self {
        Self {
            success: false,
            error: Some(error.into()),
            clip_id: None,
            track_id: None,
            created_track: false,
        }
    }
}

/// TS `sanitizePositiveFiniteDuration` (`upload-store.ts:152`): non-finite or
/// non-positive → 5 (seconds in TS, so 5000 ms here).
fn sanitize_duration_ms(raw: f64) -> f64 {
    if raw.is_finite() && raw > 0.0 {
        raw
    } else {
        5000.0
    }
}

fn sanitize_source_range(
    total_duration_ms: f64,
    source_in_ms: Option<f64>,
    source_out_ms: Option<f64>,
) -> (f64, f64) {
    let source_in = source_in_ms
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0.0, total_duration_ms))
        .unwrap_or(0.0);
    let source_out = source_out_ms
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(source_in, total_duration_ms))
        .unwrap_or(total_duration_ms);
    if source_in_ms == Some(0.0) && source_out_ms == Some(0.0) {
        return (0.0, total_duration_ms);
    }
    (source_in, source_out)
}

/// TS `upload.width || 1920` style fallback. Rust has no `undefined`, so an
/// omitted IPC field arrives as `0.0` — and `0` is falsy in TS too, so both
/// "absent" and "zero" must take the fallback. A non-finite value takes it as
/// well, matching the JS `||` on `NaN`.
fn sanitize_dimension(raw: f64, fallback: f64) -> f64 {
    if raw.is_finite() && raw > 0.0 {
        raw
    } else {
        fallback
    }
}

/// Largest finite `display.to` on a lane, TS `Math.max(...finiteEnds)`
/// with its `finiteEnds.length > 0 ? … : 0` guard.
fn lane_end_ms(project: &octavius_core::model::Project, track_id: &str) -> Option<f64> {
    let ends: Vec<f64> = project
        .clips
        .values()
        .filter(|c| c.track_id == track_id)
        .map(|c| c.display.to)
        .filter(|v| v.is_finite())
        .collect();
    if ends.is_empty() {
        None
    } else {
        Some(ends.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b)))
    }
}

/// TS gap-fit (`upload-store.ts:325`): the first gap that can host the whole
/// clip at `drop_time_ms`, else after-last / before-first / append fallbacks.
/// Clips arrive start-sorted from [`select_track_clips`].
fn gap_fitted_start(clips: &[&Clip], drop_time_ms: f64, duration_ms: f64) -> f64 {
    for (i, clip) in clips.iter().enumerate() {
        let gap_start = if i == 0 { 0.0 } else { clips[i - 1].display.to };
        let gap_end = clip.display.from;
        if drop_time_ms >= gap_start && drop_time_ms + duration_ms <= gap_end {
            return drop_time_ms;
        }
    }
    match (clips.first(), clips.last()) {
        (Some(first), Some(last)) => {
            if drop_time_ms >= last.display.to {
                drop_time_ms
            } else if drop_time_ms < first.display.from {
                drop_time_ms
            } else {
                last.display.to
            }
        }
        // TS `lastClip` undefined ⇒ `startMs = lastClip ? … : 0`.
        _ => 0.0,
    }
}

/// The lane that should receive a drop with no explicit target:
/// TS "empty lane, else the lane with the lowest end time"
/// (`upload-store.ts:395`). Returns `None` when the group has no lanes yet.
fn best_lane_for_group(
    project: &octavius_core::model::Project,
    group: &TrackGroup,
) -> Option<String> {
    // TS `selectTracksByGroup` order = ordered tracks filtered by group.
    let candidates: Vec<String> = ordered_track_ids(project)
        .into_iter()
        .filter(|id| track_group_with_fallback(&project.tracks[id]) == *group)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    // `bestTrack = existingTracks[0]`, `maxEndMs = 0`; a lane only displaces
    // the incumbent when its end is strictly greater, so an all-empty group
    // keeps the first lane — and an empty incumbent is replaced by the first
    // lane that has any content.
    let mut best = candidates[0].clone();
    let mut max_end = 0.0_f64;
    for id in &candidates {
        match lane_end_ms(project, id) {
            Some(end) if end > max_end => {
                max_end = end;
                best = id.clone();
            }
            None if max_end == 0.0 => {
                best = id.clone();
            }
            _ => {}
        }
    }
    Some(best)
}

/// Build the `Clip` for a drop, mirroring `upload-store.ts:444`.
fn make_drop_clip(
    clip_id: &str,
    track_id: &str,
    intent: &DropIntent,
    start_ms: f64,
    duration_ms: f64,
    source_in_ms: f64,
    source_out_ms: f64,
    source_duration_ms: f64,
) -> Clip {
    let mut details = serde_json::json!({
        "src": intent.src,
        "width": intent.width,
        "height": intent.height,
        "name": intent.name,
        "volume": 100,
        "playbackRate": 1,
    });
    // TS spreads `audioSourceType` only for audio and `color` only for
    // colormatte, so neither key may appear on other clip types.
    if let Some(obj) = details.as_object_mut() {
        if intent.file_type == "audio" {
            obj.insert(
                "audioSourceType".to_string(),
                serde_json::json!("standalone"),
            );
        }
        if intent.file_type == "colormatte" {
            if let Some(color) = &intent.color {
                obj.insert("color".to_string(), serde_json::json!(color));
            }
        }
    }

    let mut metadata = serde_json::json!({
        "duration": source_duration_ms / 1000.0,
        "width": intent.width,
        "height": intent.height,
        "fps": intent.fps,
    });
    // TS `previewUrl` is `undefined` for non-video, and `JSON.stringify`
    // drops it — so the key must be absent, not null.
    if intent.file_type == "video" {
        if let Some(obj) = metadata.as_object_mut() {
            obj.insert("previewUrl".to_string(), serde_json::json!(intent.src));
        }
    }

    Clip {
        id: clip_id.to_string(),
        clip_type: intent.clip_type(),
        track_id: track_id.to_string(),
        asset_id: Some(intent.asset_id.clone()),
        name: intent.name.clone(),
        display: TimeRange {
            from: start_ms,
            to: start_ms + duration_ms,
        },
        trim: TimeRange {
            from: source_in_ms,
            to: source_out_ms,
        },
        transform: octavius_core::model::Transform::default(),
        details,
        applied_effects: vec![],
        effect_ids: vec![],
        keyframe_ids: vec![],
        metadata: Some(metadata),
        link_group_id: None,
        is_rotoscope_subject: false,
        rotoscope_source_track_id: None,
        rotoscope_matte_set_id: None,
        rotoscope_matte_version: None,
        rotoscope_matte_quality: None,
        label: None,
        is_merged: false,
        merged_clip_data: None,
        source_fps: Some(intent.fps),
        source_duration: Some(source_duration_ms / 1000.0),
        insertion_in: Some(source_in_ms),
        insertion_out: Some(source_out_ms),
    }
}

/// Commit one external media drop — the native half of the web UI's
/// `addFileToTimeline` (`store/upload-store.ts:211`).
///
/// The whole gesture lands as ONE undo entry: optional first-video project
/// settings, lane resolution/creation, clip insertion, sequence-duration
/// extension, selection, and the playhead reveal are all reduced inside a
/// single `begin_batch` / `end_batch` pair. A rejected drop (type/lane
/// mismatch, missing lane, non-finite timings) changes nothing and returns
/// the TS message in [`DropOutcome::error`].
///
/// The caller is responsible for the pieces the UI already owns: resolving a
/// playable source, registering the drag payload as an upload, and (for a
/// video drop) the audio-extraction gesture that wraps this call.
pub fn commit_external_drop(store: &mut Store, intent: &DropIntent) -> DropOutcome {
    let source_duration_ms = sanitize_duration_ms(intent.duration_ms);
    let (source_in_ms, source_out_ms) = sanitize_source_range(
        source_duration_ms,
        intent.source_in_ms,
        intent.source_out_ms,
    );
    let duration_ms = source_out_ms - source_in_ms;
    if !duration_ms.is_finite() || duration_ms <= 0.0 {
        return DropOutcome::failed("Invalid source In/Out range — please re-import the media.");
    }

    // ── Target resolution happens BEFORE the batch: a rejection must not
    // create a history entry, and TS returns before any dispatch too. ──
    let group = file_type_track_group(&intent.file_type);

    let explicit_target = match &intent.target_track_id {
        Some(id) => match store.project.tracks.get(id) {
            Some(_) => Some(id.clone()),
            // TS `targetTrack not found` → the drop fails outright.
            None => return DropOutcome::failed("Target track not found"),
        },
        None => None,
    };

    if let Some(id) = &explicit_target {
        let track = &store.project.tracks[id];
        if let Some(error) =
            validate_file_type_for_track(&intent.file_type, track_group_with_fallback(track))
        {
            return DropOutcome::failed(error);
        }
    }

    let target = explicit_target
        .clone()
        .or_else(|| best_lane_for_group(&store.project, &group));

    // ── Placement math (read-only) ──
    let (start_ms, created_track) = match &target {
        Some(id) => {
            let clips = select_track_clips(&store.project, id);
            let start = match intent.drop_time_ms {
                Some(drop) if !clips.is_empty() => gap_fitted_start(&clips, drop, duration_ms),
                Some(drop) => drop,
                None => lane_end_ms(&store.project, id).unwrap_or(0.0),
            };
            (start, false)
        }
        None => (0.0, true),
    };

    if !start_ms.is_finite() {
        return DropOutcome::failed("Invalid clip timing — please re-import the media.");
    }
    let final_from = start_ms;
    let final_to = start_ms + duration_ms;
    if !final_from.is_finite() || !final_to.is_finite() || final_to <= final_from {
        return DropOutcome::failed("Invalid clip timing — please re-import the media.");
    }

    let clip_id = uuid::Uuid::new_v4().to_string();

    // ── The gesture: one undo entry for everything below ──
    store.begin_batch();

    let track_id = match &target {
        Some(id) => id.clone(),
        None => {
            // TS auto-lane naming: `{prefix}{existingInGroup + 1}` with
            // `order = existingInGroup` (`upload-store.ts:414`).
            let existing: Vec<String> = ordered_track_ids(&store.project)
                .into_iter()
                .filter(|id| track_group_with_fallback(&store.project.tracks[id]) == group)
                .collect();
            let name = format!("{}{}", lane_prefix(&group), existing.len() + 1);
            let id = uuid::Uuid::new_v4().to_string();
            store.dispatch(add_track(Track {
                id: id.clone(),
                track_type: intent.track_type(),
                group: group.clone(),
                name,
                order: existing.len() as i32,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec![],
                paired_track_id: None,
            }));
            id
        }
    };

    let clip = make_drop_clip(
        &clip_id,
        &track_id,
        intent,
        final_from,
        duration_ms,
        source_in_ms,
        source_out_ms,
        source_duration_ms,
    );
    store.dispatch(add_clip(clip, Some(track_id.clone())));

    // First video on an empty timeline adopts the project's canvas + fps
    // (TS `upload-store.ts:258`). Checked against the pre-insert count so a
    // clip that was just added cannot make the timeline "non-empty" for its
    // own drop.
    if store.project.clips.len() == 1 && intent.file_type == "video" {
        let width = sanitize_dimension(intent.width, 1920.0);
        let height = sanitize_dimension(intent.height, 1080.0);
        let fps = sanitize_dimension(intent.fps, 30.0);
        if width > 0.0 && height > 0.0 {
            store.dispatch(octavius_core::commands::set_canvas(
                width as u32,
                height as u32,
            ));
        }
        if fps > 0.0 {
            store.dispatch(octavius_core::commands::set_fps(fps));
        }
    }

    // Extend the root sequence when the clip exceeds the current bounds
    // (`upload-store.ts:493`, which passes `skipHistory`).
    //
    // There is no native command for this: `EditorCommand::LoadProject` is a
    // deliberate no-op in the reducer ("full replace handled by loader",
    // reducer.rs:71) and the only writer of `seq.duration` is
    // `refresh_sequence_duration`, which runs on clip DELETE and *clamps* the
    // bound to the max clip end. So a grow-only extension is a store-level
    // post-step, exactly like the loader the TS skipHistory path stands in
    // for — and because the whole drop is inside the open batch, it is still
    // captured by the single undo entry.
    let root_id = store.project.root_sequence_id.clone();
    if let Some(seq) = store.project.sequences.get_mut(&root_id) {
        if final_to > seq.duration {
            seq.duration = final_to;
        }
    }

    // `select_clip` is a gesture helper that itself dispatches, so it must not
    // be wrapped in `dispatch`. The reveal is a plain SET_PLAYHEAD.
    select_clip(store, &clip_id, false);
    store.dispatch(set_playhead(final_from));
    store.end_batch();

    DropOutcome {
        success: true,
        error: None,
        clip_id: Some(clip_id),
        track_id: Some(track_id),
        created_track,
    }
}

/// TS `handleDeleteTracks` single-group core: descending deletes; survivors
/// after each index with parseable `P{n}` names shift to `P{n-1}` + order-1.
/// Clips on removed lanes are lost via the reducer (TS deletes them first).
pub fn delete_tracks(store: &mut Store, track_ids: &[String]) -> bool {
    let mut changed = false;
    // Group survivors by group prefix in order; process per group like TS.
    for (group, prefix) in [
        (TrackGroup::Video, "V"),
        (TrackGroup::Audio, "A"),
        (TrackGroup::Text, "T"),
        (TrackGroup::Subtitle, "S"),
    ] {
        let mut lanes: Vec<(String, i32, String)> = store
            .project
            .tracks
            .values()
            .filter(|t| group_of(t) == group)
            .map(|t| (t.id.clone(), t.order, t.name.clone()))
            .collect();
        lanes.sort_by_key(|(_, order, _)| *order);
        let mut delete_idx: Vec<usize> = track_ids
            .iter()
            .filter_map(|id| lanes.iter().position(|(lid, _, _)| lid == id))
            .collect();
        delete_idx.sort_unstable_by(|a, b| b.cmp(a));
        for idx in delete_idx {
            for j in (idx + 1)..lanes.len() {
                let (ref nid, _, ref nname) = lanes[j];
                if let Some(num) = nname
                    .strip_prefix(prefix)
                    .and_then(|r| r.parse::<i32>().ok())
                {
                    changed |= store.dispatch(update_track(
                        nid,
                        None,
                        None,
                        None,
                        Some(format!("{prefix}{}", num - 1)),
                        Some(j as i32 - 1),
                    ));
                    lanes[j].1 -= 1;
                    lanes[j].2 = format!("{prefix}{}", num - 1);
                }
            }
            let (rid, _, _) = lanes.remove(idx);
            changed |= store.dispatch(remove_track(&rid));
        }
    }
    changed
}

/// Header toggles (TS `toggleLock/toggleMute/toggleHide` — plain negation).
pub fn toggle_track_lock(store: &mut Store, track_id: &str) -> bool {
    let Some(t) = store.project.tracks.get(track_id) else {
        return false;
    };
    let next = !t.locked;
    store.dispatch(update_track(track_id, Some(next), None, None, None, None))
}

pub fn toggle_track_mute(store: &mut Store, track_id: &str) -> bool {
    let Some(t) = store.project.tracks.get(track_id) else {
        return false;
    };
    let next = !t.muted;
    store.dispatch(update_track(track_id, None, Some(next), None, None, None))
}

pub fn toggle_track_hide(store: &mut Store, track_id: &str) -> bool {
    let Some(t) = store.project.tracks.get(track_id) else {
        return false;
    };
    let next = !t.hidden;
    store.dispatch(update_track(track_id, None, None, Some(next), None, None))
}

/// TS `shouldActivateNewTrackPreview` core rule (new-track-drop-resolver):
/// video-group drag + existing video lanes + no real lane under the pointer
/// + pointer above the top video lane's top edge. Returns the ghost lane's
/// top y and the computed `V{n+1}` label for presentation.
pub fn preview_zone(
    store: &Store,
    clip_id: &str,
    hit_track_id: Option<&str>,
    relative_y: f64,
    lane_h: f64,
    separator_h: f64,
) -> Option<(f64, String)> {
    let clip = store.project.clips.get(clip_id)?;
    if clip_group(&clip.clip_type) != TrackGroup::Video {
        return None;
    }
    if hit_track_id.is_some() {
        return None;
    }
    let lanes = ordered_lanes(&store.project);
    if !lanes.iter().any(|(_, g)| *g == TrackGroup::Video) {
        return None;
    }
    let top = top_video_lane_top_y(&lanes, lane_h, separator_h)?;
    if relative_y < top {
        Some((top, new_video_track_identity(store).0))
    } else {
        None
    }
}

/// TS mouseup preview commit (`handleMouseUp`): create the computed video
/// lane and move the dragged clip into it at its current position — inside
/// the caller's still-open batch so create + move share one undo entry.
pub fn commit_preview_lane(store: &mut Store, clip_id: &str) -> bool {
    let Some(clip) = store.project.clips.get(clip_id).cloned() else {
        return false;
    };
    if clip_group(&clip.clip_type) != TrackGroup::Video {
        return false;
    }
    if !store
        .project
        .tracks
        .values()
        .any(|t| group_of(t) == TrackGroup::Video)
    {
        return false;
    }
    let (name, order) = new_video_track_identity(store);
    let id = uuid::Uuid::new_v4().to_string();
    store.dispatch(add_track(Track {
        id: id.clone(),
        track_type: TrackType::Video,
        group: TrackGroup::Video,
        name,
        order,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: vec![],
        paired_track_id: None,
    }));
    let from = store
        .project
        .clips
        .get(clip_id)
        .map(|c| c.display.from)
        .unwrap_or(0.0);
    store.dispatch(move_clip(clip_id, from, Some(id)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::commands::{add_clip, add_track};
    use octavius_core::model::{ClipType, TrackGroup, TrackType};

    fn mk_track(id: &str, order: i32) -> Track {
        Track {
            id: id.to_string(),
            track_type: TrackType::Video,
            group: TrackGroup::Video,
            name: format!("V{id}"),
            order,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec![],
            paired_track_id: None,
        }
    }

    fn mk_clip(id: &str, track: &str, from: f64, to: f64) -> Clip {
        Clip {
            id: id.to_string(),
            clip_type: ClipType::Video,
            track_id: track.to_string(),
            asset_id: None,
            name: id.to_string(),
            display: TimeRange { from, to },
            trim: TimeRange { from, to },
            transform: Default::default(),
            details: serde_json::Value::Null,
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: None,
            link_group_id: None,
            is_rotoscope_subject: false,
            rotoscope_source_track_id: None,
            rotoscope_matte_set_id: None,
            rotoscope_matte_version: None,
            rotoscope_matte_quality: None,
            label: None,
            is_merged: false,
            merged_clip_data: None,
            source_fps: None,
            source_duration: None,
            insertion_in: None,
            insertion_out: None,
        }
    }

    fn seeded() -> Store {
        // Clean slate: the cold-open V1/A1 pair would otherwise duplicate the
        // explicit v1 this fixture declares.
        let mut s = Store::new_without_default_lanes("t");
        s.dispatch(add_track(mk_track("v1", 0)));
        s.dispatch(add_clip(
            mk_clip("a", "v1", 0.0, 1000.0),
            Some("v1".to_string()),
        ));
        s.dispatch(add_clip(
            mk_clip("b", "v1", 2000.0, 3000.0),
            Some("v1".to_string()),
        ));
        s.history = octavius_core::history::History::new();
        s
    }

    // -- move commit: destination-lane single pass (plan V2 Phase 2) --
    //
    // Contract (mirror: TS runDragFlush after the destination-lane fix): a
    // lane-switch step snaps against the DESTINATION lane's neighbors and
    // commits position + lane in one pass — never origin-lane snap followed
    // by a horizontal fix-up flush.
    #[test]
    fn commit_move_full_snaps_on_destination_lane_in_one_pass() {
        // Arrange: m on v1 [1000,2000]; origin neighbor o1 on v1 [2900,3000];
        // destination neighbor d1 on v2 [1400,1455]. Drag m toward 1450 onto v2.
        let mut s = Store::new_without_default_lanes("t");
        s.dispatch(add_track(mk_track("v1", 0)));
        s.dispatch(add_track(mk_track("v2", 1)));
        s.dispatch(add_clip(
            mk_clip("m", "v1", 1000.0, 2000.0),
            Some("v1".to_string()),
        ));
        s.dispatch(add_clip(
            mk_clip("o1", "v1", 2900.0, 3000.0),
            Some("v1".to_string()),
        ));
        s.dispatch(add_clip(
            mk_clip("d1", "v2", 1400.0, 1455.0),
            Some("v2".to_string()),
        ));
        s.project.ui.zoom = 1.0; // ppm 0.1 → magnetic zone 200ms.
        s.history = octavius_core::history::History::new();

        // Act: origin 1000 + delta 450, destination lane v2.
        let mut snap = SnapEngine {
            enabled: true,
            snap_to_grid: false,
            snap_to_playhead: false,
            snap_to_clips: true,
            ..Default::default()
        };
        let (changed, snap_out) = commit_move_full(
            &mut s,
            "m",
            1000.0,
            450.0,
            Some("v2".to_string()),
            Some(&mut snap),
        );

        // Assert: moved, onto v2, start snapped to d1's END (1455, dist 5) —
        // not left at the desired 1450 (origin-lane basis would never see d1)
        // and not pulled to o1's 2900. Collision holds: 1455 does not overlap
        // d1 [1400,1455], so no push-out. One dispatch → one history entry.
        assert!(changed);
        let m = &s.project.clips["m"];
        assert_eq!(m.track_id, "v2");
        assert!((m.display.from - 1455.0).abs() < 1e-9);
        let out = snap_out.expect("snap engine ran");
        assert_eq!(out.boundary_clip_id.as_deref(), Some("d1"));
        assert_eq!(s.history.depth(), 1);
    }

    // -- snap --
    #[test]
    fn snap_collision_pushes_out_of_overlap() {
        let s = seeded();
        let clips: Vec<Clip> = s.project.clips.values().cloned().collect();
        let e = SnapEngine::default();
        // Desired 500 (dur 1000) overlaps a[0,1000] → pushed right to 1000.
        assert_eq!(
            e.clamp_to_collision(500.0, 1000.0, "v1", &clips, "c"),
            1000.0
        );
        // Far away passes through.
        assert_eq!(
            e.clamp_to_collision(5000.0, 1000.0, "v1", &clips, "c"),
            5000.0
        );
    }

    #[test]
    fn snap_magnetic_locks_within_2px() {
        let s = seeded();
        let clips: Vec<Clip> = s.project.clips.values().cloned().collect();
        let mut e = SnapEngine::default();
        // ppm 0.1 → lock zone 20ms, magnetic zone 200ms. Desired 1400
        // (dur 500, end edge 1900) sits 100ms off b.start=2000: the end edge
        // is pulled but not locked, with no collision (lands at 1425).
        let r = e.magnetic_snap(1400.0, 500.0, 0.1, "c", "v1", &clips, 0.0);
        assert!(r.in_magnetic_zone && !r.locked);
        assert!((r.position - 1425.0).abs() < 1e-9);
        assert_eq!(r.snap_edge, Some(2000.0));
        assert_eq!(r.snap_edge_type, Some(TrimEdge::Right));
        // Within 2px on the end edge (1990 vs 2000, 10ms) → hard lock pulls
        // the end to 2000, i.e. start lands on 1500 with no collision.
        let r = e.magnetic_snap(1490.0, 500.0, 0.1, "c", "v1", &clips, 0.0);
        assert!(r.locked && r.position == 1500.0 && r.snap_edge == Some(2000.0));
    }

    #[test]
    fn snap_disabled_passes_through_and_clears_lock() {
        let mut e = SnapEngine::default();
        e.enabled = false;
        let r = e.magnetic_snap(1995.0, 500.0, 0.1, "c", "v1", &[], 0.0);
        assert_eq!(r.position, 1995.0);
        assert!(!r.in_magnetic_zone);
    }

    /// Regression: collision clamp is the FINAL step — a lock target that
    /// overlaps a neighbor loses to the push-out (TS step-5 ordering).
    #[test]
    fn snap_collision_wins_over_lock_target() {
        let mut s = seeded();
        let mut engine = SnapEngine::default();
        // Drag a by +1990: start edge 10ms off b.start locks to 2000, but
        // [2000,3000] overlaps b → pushed right to 3000, not 2000.
        assert!(commit_move(
            &mut s,
            "a",
            0.0,
            1990.0,
            None,
            Some(&mut engine)
        ));
        assert_eq!(s.project.clips["a"].display.from, 3000.0);
    }

    // -- selection --
    #[test]
    fn select_clip_replaces_and_additive_toggles() {
        let mut s = seeded();
        assert!(select_clip(&mut s, "a", false));
        assert_eq!(s.project.ui.selection, vec!["a".to_string()]);
        assert!(select_clip(&mut s, "b", true));
        assert_eq!(s.project.ui.selection.len(), 2);
        assert!(select_clip(&mut s, "a", true));
        assert_eq!(s.project.ui.selection, vec!["b".to_string()]);
        assert!(!select_clip(&mut s, "missing", false));
    }

    #[test]
    fn select_clip_expands_link_group() {
        let mut s = seeded();
        s.dispatch(link_clips(vec!["a".to_string(), "b".to_string()]));
        assert!(select_clip(&mut s, "a", false));
        let mut sel = s.project.ui.selection.clone();
        sel.sort();
        assert_eq!(sel, vec!["a".to_string(), "b".to_string()]);
    }

    // -- razor --
    #[test]
    fn razor_frame_snaps_and_rejects_edges() {
        let mut s = seeded();
        // 30fps → frame 33.33ms; cursor 500 → cut 500.0.
        assert!(razor_split_at(&mut s, "a", 500.0));
        assert_eq!(s.project.clips.len(), 3);
        // Cursor exactly on the edge → guard rejects.
        let mut s2 = seeded();
        assert!(!razor_split_at(&mut s2, "a", 0.0));
        assert!(!razor_split_at(&mut s2, "missing", 500.0));
    }

    // -- delete / split-at-playhead --
    #[test]
    fn delete_selection_removes_clips_and_clears() {
        let mut s = seeded();
        select_clip(&mut s, "a", false);
        assert!(delete_selection(&mut s));
        assert!(!s.project.clips.contains_key("a"));
        assert!(s.project.clips.contains_key("b"));
        assert!(s.history.depth() > 0);
        assert!(s.undo());
        assert!(s.project.clips.contains_key("a"));
    }

    #[test]
    fn delete_empty_selection_is_noop_without_history() {
        let mut s = seeded();
        assert!(!delete_selection(&mut s));
        assert_eq!(s.history.depth(), 0);
    }

    #[test]
    fn split_at_playhead_prefers_selection_then_clip_beneath() {
        let mut s = seeded();
        s.dispatch(set_playhead(2500.0));
        // No selection → clip b under playhead splits into (1)/(2) halves.
        assert!(split_at_playhead(&mut s));
        assert_eq!(s.project.clips.len(), 3);
        // Selection wins: playhead inside selected clip a splits a even
        // though another clip sits under a different playhead position.
        // (Out-of-range selection+playhead is rejected by the reducer guard,
        // matching TS — split_clip(a, 2500) on a=[0,1000] returns false.)
        let mut s2 = seeded();
        select_clip(&mut s2, "a", false);
        s2.dispatch(set_playhead(500.0));
        assert!(split_at_playhead(&mut s2));
        assert_eq!(s2.project.clips.len(), 3);
        let mut s3 = seeded();
        select_clip(&mut s3, "a", false);
        s3.dispatch(set_playhead(2500.0));
        assert!(!split_at_playhead(&mut s3));
        // Empty timeline → false.
        let mut empty = Store::new("e");
        assert!(!split_at_playhead(&mut empty));
    }

    // -- move --
    #[test]
    fn commit_move_snaps_and_supports_undo_redo() {
        let mut s = seeded();
        // Drag a right by 1050ms unsnapped: 0→1050 overlaps nothing (b at 2000).
        let mut no_snap: Option<&mut SnapEngine> = None;
        assert!(commit_move(
            &mut s,
            "a",
            0.0,
            1050.0,
            None,
            no_snap.as_deref_mut()
        ));
        assert_eq!(s.project.clips["a"].display.from, 1050.0);
        assert!(s.undo());
        assert_eq!(s.project.clips["a"].display.from, 0.0);
        assert!(s.redo());
        assert_eq!(s.project.clips["a"].display.from, 1050.0);
    }

    #[test]
    fn commit_move_floors_at_zero_and_fans_out_to_linked() {
        let mut s = seeded();
        s.dispatch(link_clips(vec!["a".to_string(), "b".to_string()]));
        let mut no_snap: Option<&mut SnapEngine> = None;
        // Drag a left past zero: both move by the clamped delta.
        assert!(commit_move(
            &mut s,
            "a",
            0.0,
            -100.0,
            None,
            no_snap.as_deref_mut()
        ));
        assert_eq!(s.project.clips["a"].display.from, 0.0);
        // b shifts by the same applied delta (0 - 0 = 0 → stays).
        assert_eq!(s.project.clips["b"].display.from, 2000.0);
        // Positive drag moves both by the same delta.
        assert!(commit_move(&mut s, "a", 0.0, 100.0, None, None));
        assert_eq!(s.project.clips["a"].display.from, 100.0);
        assert_eq!(s.project.clips["b"].display.from, 2100.0);
    }

    #[test]
    fn commit_move_with_snap_engine_locks_to_boundary() {
        let mut s = seeded();
        let mut engine = SnapEngine::default();
        // Drag a by +990: end edge 1990 sits 10ms off b.start → hard lock
        // pulls the end to 2000, i.e. start lands exactly on 1000.
        assert!(commit_move(
            &mut s,
            "a",
            0.0,
            990.0,
            None,
            Some(&mut engine)
        ));
        assert_eq!(s.project.clips["a"].display.from, 1000.0);
    }

    // -- trim --
    #[test]
    fn commit_trim_quantizes_to_frames() {
        let mut s = seeded();
        // Source headroom beyond trim (source_duration 5000, trim/display
        // [0,1000]) so the soft-recovery clamp permits extending `to`.
        s.project.clips.get_mut("a").unwrap().source_duration = Some(5000.0);
        // 30fps → 33.33ms frames; raw +40ms quantizes to +33.33.
        // Origin-based: repeating the same step is positionally stable, and
        // a batched pair undoes in one step (TS endBatch parity).
        let origin = TimeRange {
            from: 0.0,
            to: 1000.0,
        };
        s.begin_batch();
        assert!(commit_trim(
            &mut s,
            "a",
            TrimEdge::Right,
            origin,
            40.0,
            false,
            false
        ));
        let to = s.project.clips["a"].display.to;
        assert!((to - 1033.3333).abs() < 0.01, "got {to}");
        assert!(commit_trim(
            &mut s,
            "a",
            TrimEdge::Right,
            origin,
            40.0,
            false,
            false
        ));
        let to2 = s.project.clips["a"].display.to;
        assert!((to2 - 1033.3333).abs() < 0.01, "got {to2}");
        s.end_batch();
        assert_eq!(s.history.depth(), 1);
        assert!(s.undo());
        assert_eq!(s.project.clips["a"].display.to, 1000.0);
    }

    // -- clipboard --
    #[test]
    fn copy_paste_offsets_from_playhead_and_strips_links() {
        let mut s = seeded();
        s.dispatch(link_clips(vec!["a".to_string(), "b".to_string()]));
        select_clip(&mut s, "a", false);
        assert_eq!(copy_selection(&mut s), 2);
        s.dispatch(set_playhead(5000.0));
        let ids = paste_at_playhead(&mut s);
        assert_eq!(ids.len(), 2);
        // Playhead clamps to content end (3000): minFrom was 0, so the group
        // lands at 3000 and 5000 with links stripped (TS clamp parity).
        let mut froms: Vec<f64> = ids
            .iter()
            .map(|id| s.project.clips[id].display.from)
            .collect();
        froms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(froms, vec![3000.0, 5000.0]);
        assert!(ids
            .iter()
            .all(|id| s.project.clips[id].link_group_id.is_none()));
        assert_eq!(s.project.ui.selection, ids);
    }

    #[test]
    fn cut_copies_and_deletes_leaving_undo_path() {
        let mut s = seeded();
        select_clip(&mut s, "a", false);
        assert!(cut_selection(&mut s));
        assert!(!s.project.clips.contains_key("a"));
        assert_eq!(s.clipboard.len(), 1);
        assert!(s.undo());
    }

    #[test]
    fn paste_empty_clipboard_is_noop() {
        let mut s = seeded();
        assert!(paste_at_playhead(&mut s).is_empty());
        assert_eq!(s.history.depth(), 0);
    }

    // -- GATE 3A.2: "one paste = ONE history entry" (shared contract) --
    //
    // The web side is pinned by
    // `apps/editor-ui/tests/clipboard-batch-contract.test.ts`. Both sides must
    // write exactly one entry, because the web caps history at 10 (`MAX_HISTORY`)
    // — an unbatched paste of 10+ clips would evict the entire undo stack in a
    // single gesture. Native caps at 120, so the count is a *shared contract*
    // rather than a local detail of either store.

    #[test]
    fn paste_of_n_clips_costs_exactly_one_history_entry() {
        let mut s = seeded();
        select_clip(&mut s, "a", false);
        select_clip(&mut s, "b", true);
        assert_eq!(copy_selection(&mut s), 2);
        // Copy buffers; it does not edit (TS keeps the buffer outside engine state).
        assert_eq!(s.history.depth(), 0, "copy must not enter history");

        s.dispatch(set_playhead(5000.0));
        let ids = paste_at_playhead(&mut s);
        assert_eq!(ids.len(), 2, "precondition: two clips pasted");
        assert_eq!(s.history.depth(), 1, "N clips must cost ONE history entry");

        // ONE undo removes the whole paste and stops there. If the paste had
        // written N entries, this undo would have removed only the last clip and
        // left depth at N-1.
        assert!(s.undo());
        for id in &ids {
            assert!(
                !s.project.clips.contains_key(id),
                "paste did not fully undo: {id}"
            );
        }
        assert_eq!(s.history.depth(), 0, "the paste was more than one entry");
        assert!(
            s.project.clips.contains_key("a"),
            "one undo reached past the paste"
        );
        assert!(
            s.project.clips.contains_key("b"),
            "one undo reached past the paste"
        );

        // Redo restores the whole paste as one step too.
        assert!(s.redo());
        for id in &ids {
            assert!(
                s.project.clips.contains_key(id),
                "redo lost a pasted clip: {id}"
            );
        }
        assert_eq!(s.history.depth(), 1);
    }

    #[test]
    fn paste_larger_than_the_web_history_cap_still_costs_one_entry() {
        // 12 is chosen to sit just past the WEB's cap (10), because that is the
        // boundary where batching stops being cosmetic: unbatched, 12 clips
        // would push 12 entries and evict all prior history. Native's own cap is
        // 120, so this number is about the shared contract, not native's limit.
        let mut s = Store::new_without_default_lanes("t");
        s.dispatch(add_track(mk_track("v1", 0)));
        for i in 0..12 {
            let id = format!("c{i}");
            s.dispatch(add_clip(
                mk_clip(&id, "v1", i as f64 * 1000.0, i as f64 * 1000.0 + 500.0),
                Some("v1".to_string()),
            ));
        }
        s.history = octavius_core::history::History::new();
        s.project.ui.selection = (0..12).map(|i| format!("c{i}")).collect();
        assert_eq!(copy_selection(&mut s), 12);

        let ids = paste_at_playhead(&mut s);
        assert_eq!(ids.len(), 12, "precondition: twelve clips pasted");
        assert_eq!(s.history.depth(), 1, "12 clips must still cost ONE entry");

        assert!(s.undo());
        assert_eq!(s.history.depth(), 0);
        for id in &ids {
            assert!(
                !s.project.clips.contains_key(id),
                "paste did not fully undo: {id}"
            );
        }
        for i in 0..12 {
            assert!(
                s.project.clips.contains_key(&format!("c{i}")),
                "an original clip was lost by the paste/undo round trip"
            );
        }
    }

    #[test]
    fn paste_inside_an_outer_batch_is_absorbed_into_one_entry() {
        // `paste_from_clipboard` opens a batch unconditionally, so calling it
        // from inside another batch must not push a second entry — the depth
        // counter collapses them. This is what makes a future paste-while-
        // dragging path safe by construction rather than by discipline.
        let mut s = seeded();
        select_clip(&mut s, "a", false);
        copy_selection(&mut s);

        s.begin_batch();
        s.dispatch(add_clip(
            mk_clip("outer", "v1", 6000.0, 6500.0),
            Some("v1".to_string()),
        ));
        let ids = paste_at_playhead(&mut s);
        // A SECOND edit after the paste, still inside the outer batch. This is
        // what makes the test sensitive to depth mismanagement rather than just
        // to ordering: if the inner paste had closed the outer batch (underflow),
        // this dispatch would land outside it and push its own entry, leaving
        // depth at 2 instead of 1.
        s.dispatch(add_clip(
            mk_clip("outer2", "v1", 7000.0, 7500.0),
            Some("v1".to_string()),
        ));
        s.end_batch();

        assert_eq!(
            s.history.depth(),
            1,
            "the inner paste must not push its own entry"
        );
        assert!(s.undo());
        assert!(
            !s.project.clips.contains_key("outer"),
            "the outer edit should undo"
        );
        assert!(
            !s.project.clips.contains_key("outer2"),
            "the outer batch closed early"
        );
        for id in &ids {
            assert!(
                !s.project.clips.contains_key(id),
                "the paste should undo together with the outer edit"
            );
        }
        assert!(
            s.project.clips.contains_key("a"),
            "one undo reached past the batch"
        );
    }

    // -- markers / zoom / ripple --
    #[test]
    fn marker_add_and_next_prev_seek() {
        let mut s = seeded();
        s.dispatch(set_playhead(100.0));
        let id = add_marker_at_playhead(&mut s);
        s.dispatch(set_playhead(300.0));
        let id2 = add_marker_at_playhead(&mut s);
        assert!(s.project.timeline_markers.iter().any(|m| m.id == id));
        s.dispatch(set_playhead(0.0));
        assert!(marker_seek(&mut s, true));
        assert_eq!(s.project.ui.playhead_time, 100.0);
        assert!(marker_seek(&mut s, true));
        assert_eq!(s.project.ui.playhead_time, 300.0);
        assert!(!marker_seek(&mut s, true));
        assert!(marker_seek(&mut s, false));
        assert_eq!(s.project.ui.playhead_time, 100.0);
        assert!(remove_marker_by_id(&mut s, &id));
        assert!(remove_marker_by_id(&mut s, &id2));
        assert!(s.project.timeline_markers.is_empty());
    }

    #[test]
    fn zoom_step_multiplies_within_metrics_range() {
        let mut s = seeded();
        let z0 = s.project.ui.zoom;
        assert!(zoom_step(&mut s, true));
        assert!((s.project.ui.zoom - (z0 * 1.5).clamp(0.1, 32.0)).abs() < 1e-9);
        assert!(zoom_step(&mut s, false));
    }

    #[test]
    fn ripple_guards_empty_and_applies_over_marks() {
        let mut empty = Store::new("e");
        assert!(!ripple_from_marks_or_selection(&mut empty));
        // Marks-only region over empty timeline: planner rejects → false.
        let mut s = seeded();
        assert!(!ripple_from_marks_or_selection(&mut s));
    }

    #[test]
    fn tool_ids_parse_and_reject_toolbar_locals() {
        assert_eq!(parse_tool_id("razor"), Some(ActiveTool::Razor));
        assert_eq!(parse_tool_id("hand"), Some(ActiveTool::Hand));
        assert_eq!(parse_tool_id("cut"), None);
        assert_eq!(parse_tool_id("slip"), None);
        let mut s = seeded();
        assert!(set_active_tool(&mut s, "razor"));
        assert_eq!(s.project.ui.active_tool, ActiveTool::Razor);
        assert!(!set_active_tool(&mut s, "cut"));
    }

    #[test]
    fn track_forward_selects_from_boundary_with_linked() {
        let mut s = seeded();
        s.dispatch(link_clips(vec!["a".to_string(), "b".to_string()]));
        // Anchor a (from 0), same track: a + b (linked companion rides along).
        let mut ids = track_forward_selection(&s, Some("a"), 0.0, false);
        ids.sort();
        assert_eq!(ids, vec!["a".to_string(), "b".to_string()]);
        // Anchor b (from 2000): only b + linked a (link pulls a back in).
        let mut ids = track_forward_selection(&s, Some("b"), 0.0, false);
        ids.sort();
        assert_eq!(ids, vec!["a".to_string(), "b".to_string()]);
        // Empty-area origin 1500 all tracks: b qualifies; a rides via link.
        let ids = track_forward_selection(&s, None, 1500.0, true);
        assert!(ids.contains(&"b".to_string()));
        // Origin past everything: empty (never the playhead).
        assert!(track_forward_selection(&s, None, 99999.0, true).is_empty());
        assert!(select_track_forward(&mut s, "a", false));
        assert!(!select_track_forward(&mut s, "missing", false));
    }

    #[test]
    fn add_video_track_numbers_like_header_quick_add() {
        let mut s = Store::new_without_default_lanes("t");
        let v1 = add_video_track(&mut s);
        assert_eq!(s.project.tracks[&v1].name, "V1");
        assert_eq!(s.project.tracks[&v1].order, 0);
        let v2 = add_video_track(&mut s);
        assert_eq!(s.project.tracks[&v2].name, "V2");
        assert_eq!(s.project.tracks[&v2].order, 1);
        let (name, order) = new_video_track_identity(&s);
        assert_eq!((name.as_str(), order), ("V3", 2));
    }

    #[test]
    fn delete_tracks_renumbers_survivors_and_drops_clips() {
        let mut s = Store::new_without_default_lanes("t");
        for (id, order, name) in [("v1", 0, "V1"), ("v2", 1, "V2"), ("v3", 2, "V3")] {
            let mut t = mk_track(id, order);
            t.name = name.to_string();
            s.dispatch(add_track(t));
        }
        s.dispatch(add_clip(
            mk_clip("doomed", "v1", 0.0, 500.0),
            Some("v1".to_string()),
        ));
        assert!(delete_tracks(&mut s, &["v1".to_string()]));
        assert!(!s.project.tracks.contains_key("v1"));
        assert!(!s.project.clips.contains_key("doomed"));
        assert_eq!(s.project.tracks["v2"].name, "V1");
        assert_eq!(s.project.tracks["v2"].order, 0);
        assert_eq!(s.project.tracks["v3"].name, "V2");
        assert_eq!(s.project.tracks["v3"].order, 1);
        assert!(s.undo());
        assert!(s.project.tracks.contains_key("v1"));
        assert!(!delete_tracks(&mut s, &["missing".to_string()]));
    }

    #[test]
    fn track_toggles_flip_single_bits() {
        let mut s = Store::new("t");
        s.dispatch(add_track(mk_track("v1", 0)));
        assert!(toggle_track_lock(&mut s, "v1"));
        assert!(s.project.tracks["v1"].locked);
        assert!(toggle_track_mute(&mut s, "v1"));
        assert!(s.project.tracks["v1"].muted);
        assert!(toggle_track_hide(&mut s, "v1"));
        assert!(s.project.tracks["v1"].hidden);
        assert!(!toggle_track_lock(&mut s, "missing"));
    }

    #[test]
    fn batched_gesture_undoes_in_one_step() {
        let mut s = seeded();
        s.begin_batch();
        let mut no_snap: Option<&mut SnapEngine> = None;
        // Origin-based: two steps from origin 0 land exactly, idempotently.
        assert!(commit_move(
            &mut s,
            "a",
            0.0,
            100.0,
            None,
            no_snap.as_deref_mut()
        ));
        assert_eq!(s.project.clips["a"].display.from, 100.0);
        assert!(commit_move(&mut s, "a", 0.0, 200.0, None, None));
        assert_eq!(s.project.clips["a"].display.from, 200.0);
        // Repeating the same absolute step is a stable no-op positionally.
        assert!(commit_move(&mut s, "a", 0.0, 200.0, None, None));
        assert_eq!(s.project.clips["a"].display.from, 200.0);
        s.end_batch();
        assert_eq!(s.history.depth(), 1);
        assert!(s.undo());
        assert_eq!(s.project.clips["a"].display.from, 0.0);
    }

    #[test]
    fn clear_selection_is_noop_when_empty() {
        let mut s = seeded();
        assert!(!clear_selection(&mut s));
        select_clip(&mut s, "a", false);
        assert!(clear_selection(&mut s));
        assert!(s.project.ui.selection.is_empty());
    }

    #[test]
    fn mark_toggles_set_and_clear_within_1ms() {
        let mut s = seeded();
        s.dispatch(set_playhead(2000.0));
        assert!(toggle_mark_in(&mut s));
        assert_eq!(s.project.ui.mark_in, Some(2000.0));
        // Toggling again at the same playhead clears.
        assert!(toggle_mark_in(&mut s));
        assert_eq!(s.project.ui.mark_in, None);
        s.dispatch(set_playhead(2500.0));
        assert!(toggle_mark_out(&mut s));
        assert_eq!(s.project.ui.mark_out, Some(2500.0));
    }

    #[test]
    fn step_frames_moves_one_frame_and_respects_marks() {
        let mut s = seeded();
        // 30fps: frame 0 → +1 frame = 33.33ms.
        assert!(step_frames(&mut s, 1));
        assert!((s.project.ui.playhead_time - 33.3333).abs() < 0.01);
        assert!(step_frames(&mut s, -1));
        assert!(s.project.ui.playhead_time.abs() < 1e-9);
        // Mark-out clamps the step.
        s.dispatch(set_playhead(0.0));
        s.project.ui.mark_out = Some(10.0);
        assert!(step_frames(&mut s, 5));
        assert_eq!(s.project.ui.playhead_time, 10.0);
    }

    #[test]
    fn select_all_skips_transitions() {
        use octavius_core::model::ClipType;
        let mut s = seeded();
        let mut t = mk_clip("t", "v1", 0.0, 100.0);
        t.clip_type = ClipType::Transition;
        s.dispatch(add_clip(t, Some("v1".to_string())));
        assert!(select_all_clips(&mut s));
        assert!(!s.project.ui.selection.contains(&"t".to_string()));
        assert!(s.project.ui.selection.contains(&"a".to_string()));
    }

    #[test]
    fn marker_pin_hit_test_and_move() {
        let mut s = seeded();
        // Pin zoom to 1 so the geometry math is asserted at a known scale
        // (the product default is TS's 0.1 = 0.01 px/ms; see model::default_zoom).
        s.project.ui.zoom = 1.0;
        s.dispatch(set_playhead(1000.0));
        let id = add_marker_at_playhead(&mut s);
        // Pin at 1000ms → x 100 (zoom 1); 5px window.
        assert_eq!(marker_pin_at(&s.project, 102.0), Some(id.clone()));
        assert_eq!(marker_pin_at(&s.project, 200.0), None);
        assert!(move_marker_to(&mut s, &id, 1500.0));
        assert_eq!(s.project.timeline_markers[0].time_ms, 1500.0);
        assert!(!move_marker_to(&mut s, "missing", 0.0));
    }

    #[test]
    fn preview_zone_rule_matches_ts_precedence() {
        use crate::timeline_view::{GROUP_SEP_H, LANE_H};
        let mut s = seeded();
        let _lanes = ordered_lanes(&s.project);
        // Real lane hit → no preview, even above nothing.
        assert!(preview_zone(&s, "a", Some("v1"), -10.0, LANE_H, GROUP_SEP_H).is_none());
        // No hit + above top video lane (y < 0) → preview with V-label.
        let (top, label) =
            preview_zone(&s, "a", None, -10.0, LANE_H, GROUP_SEP_H).expect("preview");
        assert_eq!(top, 0.0);
        assert!(label.starts_with('V'));
        // Below the top → fallback, no preview.
        assert!(preview_zone(&s, "a", None, 10.0, LANE_H, GROUP_SEP_H).is_none());
        // Non-video clip → never.
        s.project.clips.get_mut("a").unwrap().clip_type = octavius_core::model::ClipType::Audio;
        assert!(preview_zone(&s, "a", None, -10.0, LANE_H, GROUP_SEP_H).is_none());
    }

    #[test]
    fn preview_commit_creates_lane_and_moves_clip() {
        let mut s = seeded();
        assert!(commit_preview_lane(&mut s, "a"));
        assert_eq!(s.project.tracks.len(), 2);
        let track_id = s.project.clips["a"].track_id.clone();
        assert_ne!(track_id, "v1");
        // New lane carries the V-identity naming.
        assert!(s.project.tracks[&track_id].name.starts_with('V'));
        assert!(!commit_preview_lane(&mut s, "missing"));
    }

    // -- shape tool (§2 rectangle → real ClipType::Shape) --
    #[test]
    fn add_shape_at_emits_real_shape_with_render_fields() {
        let mut s = seeded();
        let id = add_shape_at(
            &mut s,
            "v1",
            1000.0,
            DEFAULT_SHAPE_DURATION_MS,
            40.0,
            60.0,
            320.0,
            180.0,
            "#ff0000",
            12.0,
        )
        .expect("shape created");
        let clip = &s.project.clips[&id];
        assert_eq!(clip.clip_type, ClipType::Shape);
        assert_eq!(clip.display.from, 1000.0);
        assert_eq!(clip.display.to, 6000.0);
        assert_eq!(clip.details["backgroundColor"], "#ff0000");
        assert_eq!(clip.details["borderRadius"].as_f64().unwrap(), 12.0);
        assert_eq!(clip.transform.x, 40.0);
        assert_eq!(clip.transform.y, 60.0);
        assert!(s.project.tracks["v1"].clip_ids.contains(&id));
        // Creating a shape is one undoable gesture.
        assert!(s.undo());
        assert!(!s.project.clips.contains_key(&id));
    }

    #[test]
    fn add_shape_at_guards_missing_track() {
        let mut s = seeded();
        assert!(add_shape_at(
            &mut s,
            "nope",
            0.0,
            5000.0,
            0.0,
            0.0,
            100.0,
            100.0,
            DEFAULT_SHAPE_COLOR,
            0.0
        )
        .is_none());
    }

    /// Drag-to-size normalizes a negative drag into a positive box.
    #[test]
    fn add_shape_drag_normalizes_negative_drag() {
        let mut s = seeded();
        let id = add_shape_drag(&mut s, "v1", 0.0, (400.0, 300.0), (100.0, 50.0))
            .expect("shape created");
        let clip = &s.project.clips[&id];
        assert_eq!(clip.transform.x, 100.0);
        assert_eq!(clip.transform.y, 50.0);
        assert_eq!(clip.details["width"].as_f64().unwrap(), 300.0);
        assert_eq!(clip.details["height"].as_f64().unwrap(), 250.0);
    }

    /// Track-select forward: boundary is the clicked clip's `display.from`,
    /// never the playhead; linked companions travel with the selection.
    #[test]
    fn track_forward_selection_uses_clip_start_as_boundary() {
        let mut s = seeded();
        s.dispatch(set_playhead(9000.0)); // must NOT influence the boundary
        let ids = track_forward_selection(&s, Some("b"), 0.0, false);
        assert_eq!(ids, vec!["b".to_string()]);
        // Empty-area click uses the click time across every track.
        let ids = track_forward_selection(&s, None, 1500.0, true);
        assert_eq!(ids, vec!["b".to_string()]);
    }

    #[test]
    fn track_forward_selection_includes_linked_companions() {
        let mut s = seeded();
        s.dispatch(link_clips(vec!["a".to_string(), "b".to_string()]));
        let ids = track_forward_selection(&s, Some("a"), 0.0, false);
        assert_eq!(ids, vec!["a".to_string(), "b".to_string()]);
    }

    // -----------------------------------------------------------------------
    // Fix 1 — external media drop (`commit_external_drop`)
    //
    // Authority: `store/upload-store.ts` `addFileToTimeline` (211-525). Each
    // test names the TS line range it pins so the port stays checkable.
    // -----------------------------------------------------------------------

    fn drop_intent(file_type: &str, duration_ms: f64) -> DropIntent {
        DropIntent {
            asset_id: "asset-1".to_string(),
            name: "clip.mp4".to_string(),
            file_type: file_type.to_string(),
            src: "asset://clip.mp4".to_string(),
            duration_ms,
            source_in_ms: None,
            source_out_ms: None,
            width: 1920.0,
            height: 1080.0,
            fps: 30.0,
            drop_time_ms: None,
            target_track_id: None,
            color: None,
        }
    }

    /// `seeded()` lanes hold a[0,1000] and b[2000,3000]; a 1000 ms drop at the
    /// default position appends to the lane end because `dropTimeMs` is unset.
    #[test]
    fn drop_without_target_appends_to_the_lowest_end_lane() {
        let mut s = seeded();
        let before = s.history.depth();
        let out = commit_external_drop(&mut s, &drop_intent("video", 1000.0));
        assert!(out.success, "{:?}", out.error);
        assert!(!out.created_track);
        assert_eq!(out.track_id.as_deref(), Some("v1"));
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        // Lane end = b.display.to = 3000.
        assert_eq!(clip.display.from, 3000.0);
        assert_eq!(clip.display.to, 4000.0);
        assert_eq!(clip.trim.to, 1000.0);
        assert_eq!(clip.track_id, "v1");
        assert_eq!(clip.asset_id.as_deref(), Some("asset-1"));
        // TS `selectClip(clipId)` at the end of the pipeline.
        assert_eq!(s.project.ui.selection, vec![out.clip_id.clone().unwrap()]);
        // The reveal: TS seeks to `finalFrom`.
        assert_eq!(s.project.ui.playhead_time, 3000.0);
        // ONE undo entry for the whole gesture.
        assert_eq!(s.history.depth(), before + 1);
    }

    #[test]
    fn drop_uses_source_in_out_for_trim_and_duration() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 5000.0);
        intent.source_in_ms = Some(500.0);
        intent.source_out_ms = Some(1500.0);
        intent.drop_time_ms = Some(1000.0);
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        assert_eq!(
            clip.display,
            TimeRange {
                from: 1000.0,
                to: 2000.0
            }
        );
        assert_eq!(
            clip.trim,
            TimeRange {
                from: 500.0,
                to: 1500.0
            }
        );
        assert_eq!(clip.source_duration, Some(5.0));
        assert_eq!(clip.insertion_in, Some(500.0));
        assert_eq!(clip.insertion_out, Some(1500.0));
    }

    #[test]
    fn zero_source_range_uses_full_source() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 5000.0);
        intent.source_in_ms = Some(0.0);
        intent.source_out_ms = Some(0.0);
        intent.drop_time_ms = Some(1000.0);

        let out = commit_external_drop(&mut s, &intent);

        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        assert_eq!(
            clip.trim,
            TimeRange {
                from: 0.0,
                to: 5000.0
            }
        );
        assert_eq!(
            clip.display,
            TimeRange {
                from: 3000.0,
                to: 8000.0
            }
        );
    }

    /// Native-preview fixation: the drop intent's `src` is the boundary where
    /// a Rust-resolvable reference is lost or kept. `commit_external_drop`
    /// must preserve it verbatim into `details.src` (and video `previewUrl`)
    /// — never rewrite, guess, or drop it — so the renderer can either
    /// resolve it (`octavius_media::resolve_media_source`) or report it in
    /// `skipped_sources` honestly. A fabricated src here is how a black
    /// frame becomes indistinguishable from a real one.
    #[test]
    fn drop_preserves_src_verbatim_for_renderer_attribution() {
        for src in [
            "http://asset.localhost/D%3A%5Cmedia%5Cclip.mp4",
            "asset://localhost/home/user/clip.mp4",
            "blob:http://localhost/abc-def",
        ] {
            let mut s = seeded();
            let mut intent = drop_intent("video", 1000.0);
            intent.src = src.to_string();
            let out = commit_external_drop(&mut s, &intent);
            assert!(out.success, "{src}: {:?}", out.error);
            let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
            assert_eq!(
                clip.details.get("src").and_then(|v| v.as_str()),
                Some(src),
                "details.src must carry the intent src verbatim"
            );
            assert_eq!(
                clip.metadata
                    .as_ref()
                    .and_then(|m| m.get("previewUrl"))
                    .and_then(|v| v.as_str()),
                Some(src),
                "video previewUrl must carry the intent src verbatim"
            );
        }
    }

    /// TS `upload-store.ts:325` — a drop inside a gap that can host the clip
    /// lands exactly at the drop position. The 1000 ms gap before `b` is
    /// [1000, 2000), so a 500 ms clip at 1200 fits.
    #[test]
    fn drop_into_a_gap_lands_at_the_drop_position() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 500.0);
        intent.drop_time_ms = Some(1200.0);
        intent.target_track_id = Some("v1".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        assert_eq!(clip.display.from, 1200.0);
        assert_eq!(clip.display.to, 1700.0);
    }

    /// The gap-fit scan is start-sorted and walks the list first: a clip too
    /// long for the first gap must NOT be pushed into it. At 1200 the 1000 ms
    /// clip would end at 2200 and overlap `b`, so the before-all-clips branch
    /// wins because 1200 < a.display.from is false… it is, so the fallback is
    /// "after last clip".
    #[test]
    fn drop_too_long_for_the_gap_falls_back_after_the_last_clip() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 1000.0);
        intent.drop_time_ms = Some(1200.0);
        intent.target_track_id = Some("v1".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        // 1200 >= last.to (3000)? No. 1200 < first.from (0)? No. → after last.
        assert_eq!(clip.display.from, 3000.0);
    }

    /// The before-all-clips branch requires the drop to land strictly BEFORE
    /// the first clip's start (`upload-store.ts:346`). With `a` starting at 0
    /// no drop time can satisfy that, so a short drop on this fixture appends
    /// after the last clip instead — the TS `else` arm is what actually runs.
    #[test]
    fn drop_before_the_first_clip_needs_a_nonzero_lane_start() {
        let mut s = seeded();
        // A lane that starts at 1000 makes the before-all branch reachable.
        s.dispatch(move_clip("a", 1000.0, None));
        let mut intent = drop_intent("video", 400.0);
        intent.drop_time_ms = Some(50.0);
        intent.target_track_id = Some("v1".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        // 50 < first.from (1000) → keep the drop position.
        assert_eq!(clip.display.from, 50.0);
    }

    /// Negative control for the branch above: with the lane starting at 0 the
    /// same drop can never take the before-all branch, so it appends.
    #[test]
    fn drop_before_a_zero_started_lane_appends_instead() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 400.0);
        intent.drop_time_ms = Some(50.0);
        intent.target_track_id = Some("v1".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        assert_eq!(clip.display.from, 3000.0);
    }

    /// A drop past the lane end appends there.
    #[test]
    fn drop_past_the_lane_end_stays_at_the_drop_position() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 1000.0);
        intent.drop_time_ms = Some(9000.0);
        intent.target_track_id = Some("v1".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        assert_eq!(
            s.project.clips[out.clip_id.as_deref().unwrap()]
                .display
                .from,
            9000.0
        );
    }

    /// A drop with a target but no drop time appends after the lane end.
    #[test]
    fn drop_with_target_but_no_time_appends_to_that_lane() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 1000.0);
        intent.target_track_id = Some("v1".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        assert_eq!(
            s.project.clips[out.clip_id.as_deref().unwrap()]
                .display
                .from,
            3000.0
        );
    }

    /// No lane in the group → one is created as `V{n}` with `order = count`,
    /// mirroring `upload-store.ts:414`.
    #[test]
    fn drop_without_any_lane_creates_a_named_lane() {
        let mut s = Store::new_without_default_lanes("t");
        let out = commit_external_drop(&mut s, &drop_intent("video", 2000.0));
        assert!(out.success, "{:?}", out.error);
        assert!(out.created_track);
        let track = &s.project.tracks[out.track_id.as_deref().unwrap()];
        assert_eq!(track.name, "V1");
        assert_eq!(track.order, 0);
        assert_eq!(track.track_type, TrackType::Video);
        assert_eq!(track.group, TrackGroup::Video);
        assert!(
            s.project.clips[out.clip_id.as_deref().unwrap()]
                .display
                .from
                == 0.0
        );
    }

    /// An audio drop into an empty timeline creates `A1`, not `V1` — the
    /// prefix follows the group (`upload-store.ts:391`).
    #[test]
    fn audio_drop_creates_a_prefixed_audio_lane() {
        let mut s = Store::new_without_default_lanes("t");
        let out = commit_external_drop(&mut s, &drop_intent("audio", 2000.0));
        assert!(out.success, "{:?}", out.error);
        let track = &s.project.tracks[out.track_id.as_deref().unwrap()];
        assert_eq!(track.name, "A1");
        assert_eq!(track.track_type, TrackType::Audio);
        assert_eq!(track.group, TrackGroup::Audio);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        assert_eq!(clip.clip_type, ClipType::Audio);
        assert_eq!(clip.details["audioSourceType"], "standalone");
    }

    /// Type/lane mismatch is refused with the TS message and changes nothing
    /// (`validateFileTypeForTrack`, `upload-store.ts:134`).
    #[test]
    fn audio_drop_on_a_video_lane_is_refused_and_touches_nothing() {
        let mut s = seeded();
        let before = s.project.clone();
        let before_history = s.history.depth();
        let mut intent = drop_intent("audio", 1000.0);
        intent.target_track_id = Some("v1".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(!out.success);
        assert_eq!(
            out.error.as_deref(),
            Some("Audio clips cannot be moved to Video tracks")
        );
        assert_eq!(s.project, before, "a refused drop must not mutate state");
        assert_eq!(
            s.history.depth(),
            before_history,
            "and must not add history"
        );
    }

    /// An unknown target lane fails with the TS message rather than creating
    /// a lane (`upload-store.ts:318`).
    #[test]
    fn drop_on_a_missing_lane_is_refused() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 1000.0);
        intent.target_track_id = Some("nope".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(!out.success);
        assert_eq!(out.error.as_deref(), Some("Target track not found"));
    }

    /// A non-finite duration is sanitized to the TS 5 s default
    /// (`sanitizePositiveFiniteDuration`).
    #[test]
    fn non_finite_duration_falls_back_to_the_ts_default() {
        let mut s = seeded();
        let out = commit_external_drop(&mut s, &drop_intent("video", f64::NAN));
        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        assert_eq!(clip.display.to - clip.display.from, 5000.0);
    }

    /// First video on an empty timeline adopts the project canvas + fps
    /// (`upload-store.ts:258`).
    #[test]
    fn first_video_adopts_project_canvas_and_fps() {
        let mut s = Store::new_without_default_lanes("t");
        let mut intent = drop_intent("video", 1000.0);
        intent.width = 1280.0;
        intent.height = 720.0;
        intent.fps = 24.0;
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let seq = &s.project.sequences[&s.project.root_sequence_id];
        assert_eq!(seq.canvas.width, 1280);
        assert_eq!(seq.canvas.height, 720);
        assert_eq!(seq.fps, 24.0);
    }

    /// A later video must NOT re-adopt settings — only the first one does.
    #[test]
    fn second_video_does_not_change_project_settings() {
        let mut s = seeded();
        let mut intent = drop_intent("video", 1000.0);
        intent.width = 640.0;
        intent.height = 480.0;
        intent.fps = 12.0;
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let seq = &s.project.sequences[&s.project.root_sequence_id];
        assert_ne!(seq.canvas.width, 640);
        assert_ne!(seq.fps, 12.0);
    }

    /// The root sequence extends to cover the new clip
    /// (`upload-store.ts:495`). The cold-open sequence is 10 s, so this drop
    /// must land past that to move the bound at all — a 20 s clip appended at
    /// 3000 ends at 23 000.
    #[test]
    fn drop_extends_the_root_sequence_duration() {
        let mut s = seeded();
        let original = s.project.sequences[&s.project.root_sequence_id].duration;
        assert_eq!(original, 10_000.0, "cold-open bound this test relies on");
        let out = commit_external_drop(&mut s, &drop_intent("video", 20_000.0));
        assert!(out.success, "{:?}", out.error);
        assert_eq!(
            s.project.sequences[&s.project.root_sequence_id].duration,
            23_000.0
        );
    }

    /// A drop that ends inside the existing bounds must not touch the
    /// sequence duration — the TS `newEndMs > currentSeq.duration` guard.
    #[test]
    fn drop_inside_existing_bounds_leaves_the_sequence_duration_alone() {
        let mut s = seeded();
        let before = s.project.sequences[&s.project.root_sequence_id].duration;
        assert_eq!(before, 10_000.0);
        // Appended at 3000 and ending at 4000 — well inside the 10 s bound.
        let out = commit_external_drop(&mut s, &drop_intent("video", 1000.0));
        assert!(out.success, "{:?}", out.error);
        assert_eq!(
            s.project.sequences[&s.project.root_sequence_id].duration,
            before
        );
    }

    /// The whole gesture is ONE undo entry: undo removes the new lane AND the
    /// clip it was created for.
    #[test]
    fn drop_that_creates_a_lane_undoes_as_one_entry() {
        let mut s = Store::new_without_default_lanes("t");
        let out = commit_external_drop(&mut s, &drop_intent("video", 1000.0));
        assert!(out.success, "{:?}", out.error);
        let track_id = out.track_id.clone().unwrap();
        let clip_id = out.clip_id.clone().unwrap();
        assert!(s.project.tracks.contains_key(&track_id));
        assert!(s.project.clips.contains_key(&clip_id));
        assert_eq!(s.history.depth(), 1);
        assert!(s.undo());
        assert!(
            !s.project.tracks.contains_key(&track_id),
            "lane restored away"
        );
        assert!(
            !s.project.clips.contains_key(&clip_id),
            "clip restored away"
        );
    }

    /// Deriving the clip's type from the file type matches TS
    /// (`upload-store.ts:271`).
    #[test]
    fn clip_type_follows_the_file_type() {
        for (file_type, expected) in [
            ("video", ClipType::Video),
            ("image", ClipType::Image),
            ("audio", ClipType::Audio),
            ("adjustment", ClipType::Adjustment),
            ("colormatte", ClipType::ColorMatte),
        ] {
            let mut s = Store::new_without_default_lanes("t");
            let out = commit_external_drop(&mut s, &drop_intent(file_type, 1000.0));
            assert!(out.success, "{file_type}: {:?}", out.error);
            assert_eq!(
                s.project.clips[out.clip_id.as_deref().unwrap()].clip_type,
                expected,
                "file type {file_type}"
            );
        }
    }

    /// A `colormatte` drop carries its colour; other types must not get one.
    #[test]
    fn colormatte_drop_carries_its_colour_only() {
        let mut s = Store::new_without_default_lanes("t");
        let mut intent = drop_intent("colormatte", 1000.0);
        intent.color = Some("#ff00ff".to_string());
        let out = commit_external_drop(&mut s, &intent);
        assert!(out.success, "{:?}", out.error);
        let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
        assert_eq!(clip.details["color"], "#ff00ff");

        let mut s2 = Store::new_without_default_lanes("t");
        let out2 = commit_external_drop(&mut s2, &drop_intent("video", 1000.0));
        assert!(out2.success, "{:?}", out2.error);
        let clip2 = &s2.project.clips[out2.clip_id.as_deref().unwrap()];
        assert!(
            clip2.details.get("color").is_none(),
            "video carries no colour"
        );
        assert!(
            clip2.details.get("audioSourceType").is_none(),
            "video carries no audio source type"
        );
        assert!(clip2.details.get("previewUrl").is_none());
        // `metadata.previewUrl` IS present for video (TS `previewUrl: …`).
        assert_eq!(
            clip2.metadata.as_ref().unwrap()["previewUrl"],
            "asset://clip.mp4"
        );
    }

    /// Negative control: the drop must be the ONLY writer. Re-running the same
    /// intent on a fresh store must produce the same layout, proving the
    /// placement math is not reading incidental state.
    #[test]
    fn placement_is_deterministic_across_runs() {
        let mut layouts = Vec::new();
        for _ in 0..2 {
            let mut s = seeded();
            let mut intent = drop_intent("video", 700.0);
            intent.drop_time_ms = Some(1100.0);
            intent.target_track_id = Some("v1".to_string());
            let out = commit_external_drop(&mut s, &intent);
            assert!(out.success, "{:?}", out.error);
            let clip = &s.project.clips[out.clip_id.as_deref().unwrap()];
            layouts.push((clip.display.from, clip.display.to));
        }
        assert_eq!(layouts[0], layouts[1]);
        assert_eq!(layouts[0], (1100.0, 1800.0));
    }
}
