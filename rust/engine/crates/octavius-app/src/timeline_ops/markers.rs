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

