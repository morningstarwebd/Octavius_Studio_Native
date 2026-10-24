use std::collections::HashMap;

use ner_snapshot::{Clip, KeyframeTrack, ProjectState};

use crate::types::*;
use super::transform::get_keyframe_value;

/// Clip duration in ms, the donor `env.clip_seconds()` equivalent
/// (`vfx/mod.rs:439-449`). Uses display span (inclusive of transitions)
/// with the trim span as a fallback.
pub fn clip_duration_ms(clip: &Clip) -> f64 {
    let display = clip.display.to - clip.display.from;
    if display > 1e-9 {
        return display;
    }
    (clip.trim.to - clip.trim.from).max(0.0)
}

/// Evaluate a shape clip's canonical style — a faithful port of the preview's
/// `player/items/shape.tsx` semantics: a solid rectangle filling the element
/// with `backgroundColor` (preview default `#808080`) and a `borderRadius`
/// percentage applied to `min(details.width, details.height)`.
pub fn evaluate_shape(project: &ProjectState, clip: &Clip) -> Option<ShapeStyle> {
    let details = &clip.details;

    let color_str = details
        .get("backgroundColor")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| details.get("shapeFill").and_then(|v| v.as_str()))
        .unwrap_or("#808080");

    let fill = parse_hex_color(color_str).unwrap_or([0x80, 0x80, 0x80, 255]);

    // Preview: `min(details.width || 600, details.height || 120) * (borderRadius / 100)`.
    let radius_pct = details
        .get("borderRadius")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);
    let rect_w = details
        .get("width")
        .and_then(|v| v.as_f64())
        .unwrap_or(600.0);
    let rect_h = details
        .get("height")
        .and_then(|v| v.as_f64())
        .unwrap_or(120.0);
    let radius_px = rect_w.min(rect_h) * (radius_pct / 100.0);

    // Store as a fraction of half the smaller canvas dimension so the renderer
    // can re-derive the pixel radius on the actual rect.
    let min_canvas = (project.width as f64).min(project.height as f64);
    let border_radius_norm = if min_canvas > 0.0 {
        ((2.0 * radius_px) / min_canvas).clamp(0.0, 1.0)
    } else {
        0.0
    };

    Some(ShapeStyle {
        fill,
        border_radius_norm,
    })
}

pub fn evaluate_crop(
    _project: &ProjectState,
    clip: &Clip,
    _ctx: &FrameContext,
    keyframe_data: Option<&HashMap<String, KeyframeTrack>>,
    frame_idx: u64,
    is_representative: bool,
    clip_time_ms: f64,
) -> Option<Crop> {
    let has_crop = clip.details.contains_key("cropTop")
        || clip.details.contains_key("cropRight")
        || clip.details.contains_key("cropBottom")
        || clip.details.contains_key("cropLeft");

    if !has_crop {
        return None;
    }

    let top = get_keyframe_value(
        keyframe_data,
        "cropTop",
        clip_time_ms,
        clip.details
            .get("cropTop")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );
    let right = get_keyframe_value(
        keyframe_data,
        "cropRight",
        clip_time_ms,
        clip.details
            .get("cropRight")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );
    let bottom = get_keyframe_value(
        keyframe_data,
        "cropBottom",
        clip_time_ms,
        clip.details
            .get("cropBottom")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );
    let left = get_keyframe_value(
        keyframe_data,
        "cropLeft",
        clip_time_ms,
        clip.details
            .get("cropLeft")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        &clip.id,
        frame_idx,
        is_representative,
    );

    Some(Crop {
        top,
        right,
        bottom,
        left,
    })
}
