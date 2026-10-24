use super::types::MIN_CLIP_MS;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::model::{
    transition_interval_ms, Clip, TimeRange, Transition, TransitionAlignment, TransitionPlacement,
};
use super::intervals::displacement_at;

pub fn plan_transitions(
    transitions: &HashMap<String, Transition>,
    clips: &HashMap<String, Clip>,
    updated_clips: &HashMap<String, Clip>,
    deleted_clip_ids: &HashSet<String>,
    new_clips_map: &HashMap<String, Clip>,
    intervals: &[TimeRange],
) -> (Vec<String>, BTreeMap<String, Transition>) {
    let _ = new_clips_map;
    let mut entries: Vec<&Transition> = transitions.values().collect();
    entries.sort_by(|a, b| a.id.cmp(&b.id));
    let mut removed_ids = Vec::new();
    let mut updated = BTreeMap::new();

    let post_clip = |id: &str| -> Option<Clip> {
        if deleted_clip_ids.contains(id) {
            return None;
        }
        if let Some(clip) = updated_clips.get(id) {
            return Some(clip.clone());
        }
        clips.get(id).cloned()
    };

    for tr in entries {
        if deleted_clip_ids.contains(&tr.outgoing_clip_id)
            || tr
                .incoming_clip_id
                .as_ref()
                .is_some_and(|id| deleted_clip_ids.contains(id))
        {
            removed_ids.push(tr.id.clone());
            continue;
        }

        let Some(outgoing_original) = clips.get(&tr.outgoing_clip_id) else {
            removed_ids.push(tr.id.clone());
            continue;
        };
        let incoming_original = tr.incoming_clip_id.as_ref().and_then(|id| clips.get(id));
        let (start, end) = transition_interval_ms(
            tr.placement,
            tr.alignment,
            tr.duration_ms,
            outgoing_original,
            incoming_original,
        );
        if intervals.iter().any(|r| start >= r.from && end <= r.to) {
            removed_ids.push(tr.id.clone());
            continue;
        }

        let outgoing_post = post_clip(&tr.outgoing_clip_id);
        let incoming_post = tr.incoming_clip_id.as_ref().and_then(|id| post_clip(id));
        let outgoing_is_split_original = deleted_clip_ids.contains(&tr.outgoing_clip_id)
            && !updated_clips.contains_key(&tr.outgoing_clip_id);
        let incoming_is_split_original = tr
            .incoming_clip_id
            .as_ref()
            .is_some_and(|id| deleted_clip_ids.contains(id) && !updated_clips.contains_key(id));
        if outgoing_is_split_original || incoming_is_split_original {
            removed_ids.push(tr.id.clone());
            continue;
        }

        let involves_modified = updated_clips.contains_key(&tr.outgoing_clip_id)
            || tr
                .incoming_clip_id
                .as_ref()
                .is_some_and(|id| updated_clips.contains_key(id));
        if !involves_modified {
            continue;
        }
        let Some(outgoing_post) = outgoing_post else {
            removed_ids.push(tr.id.clone());
            continue;
        };
        let left = compute_available_outgoing_handle(&outgoing_post);
        let right = incoming_post
            .as_ref()
            .map(compute_available_incoming_handle)
            .unwrap_or(0.0);
        let clip_duration = outgoing_post.display.to - outgoing_post.display.from;
        let clamped = clamp_transition_duration(
            tr.duration_ms,
            tr.placement,
            tr.alignment,
            left,
            right,
            clip_duration,
        );
        if clamped < MIN_CLIP_MS {
            removed_ids.push(tr.id.clone());
        } else if clamped < tr.duration_ms {
            updated.insert(
                tr.id.clone(),
                Transition {
                    duration_ms: clamped,
                    ..tr.clone()
                },
            );
        }
    }
    (removed_ids, updated)
}

pub fn compute_available_outgoing_handle(clip: &Clip) -> f64 {
    let rate = transition_playback_rate(clip);
    let source_visible_end = clip.trim.from + (clip.display.to - clip.display.from) * rate;
    ((clip.trim.to - source_visible_end) / rate).max(0.0)
}

pub fn compute_available_incoming_handle(clip: &Clip) -> f64 {
    let rate = transition_playback_rate(clip);
    (clip.trim.from / rate).max(0.0)
}

pub fn transition_playback_rate(clip: &Clip) -> f64 {
    let raw = clip.details.get("playbackRate").and_then(Value::as_f64);
    let rate = match raw {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => 1.0,
    };
    rate.max(0.0625)
}

pub fn ripple_playback_rate(clip: &Clip) -> f64 {
    let raw = clip.details.get("playbackRate").and_then(Value::as_f64);
    match raw {
        Some(v) if v.is_finite() && v > 0.0 => v.max(0.1).min(4.0),
        _ => 1.0,
    }
}

pub fn effective_transition_sources(
    placement: TransitionPlacement,
    alignment: TransitionAlignment,
    left: f64,
    right: f64,
    clip_duration: f64,
) -> (f64, f64) {
    if matches!(
        placement,
        TransitionPlacement::In | TransitionPlacement::Out
    ) {
        return (clip_duration, clip_duration);
    }
    match alignment {
        TransitionAlignment::Center => (
            if left > 0.0 { left } else { clip_duration },
            if right > 0.0 { right } else { clip_duration },
        ),
        TransitionAlignment::Start => (f64::INFINITY, right),
        TransitionAlignment::End => (left, f64::INFINITY),
    }
}

pub fn clamp_transition_duration(
    requested: f64,
    placement: TransitionPlacement,
    alignment: TransitionAlignment,
    left: f64,
    right: f64,
    clip_duration: f64,
) -> f64 {
    if matches!(
        placement,
        TransitionPlacement::In | TransitionPlacement::Out
    ) {
        if clip_duration <= 0.0 {
            return 0.0;
        }
        return requested.min(clip_duration).max(0.0);
    }
    let (left, right) =
        effective_transition_sources(placement, alignment, left, right, clip_duration);
    match alignment {
        TransitionAlignment::Center => requested.min(2.0 * left.min(right)).max(0.0),
        TransitionAlignment::Start => requested.min(right).max(0.0),
        TransitionAlignment::End => requested.min(left).max(0.0),
    }
}

