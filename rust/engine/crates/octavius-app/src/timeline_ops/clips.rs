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
use super::*;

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

