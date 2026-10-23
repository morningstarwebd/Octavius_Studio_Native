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

