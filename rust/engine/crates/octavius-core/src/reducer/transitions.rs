#![allow(non_snake_case)]

use super::*;
use crate::commands::{EditorCommand, PartialTimeRange, TransformPatch, TrimEdge, TrimRecovery};
use crate::model::{
    Clip, ClipType, CropSize, Position, Project, TimeRange, Track, TrackGroup, TrackType,
    Transition, TransitionAlignment, TransitionEasing, TransitionHandles, TransitionPlacement,
    UploadedFile,
};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

/// TS `MIN_TRANSITION_DURATION_MS` (`transition-overlap.ts:175`). Sub-
/// millisecond durations are float dust from drag/resize math — one 60 fps
/// frame is 16.7 ms, so nothing below 0.5 ms can play as a transition. The
/// evaluator already refuses them (`transition_eval::MIN_TRANSITION_DURATION_MS`),
/// so storing one yields an unplayable zero-width window reported as a
/// zero-duration transition with zero handles. Apply-side keep-in-sync with
/// the TS reducer, which rejects the whole command (`return state`) at both
/// `APPLY_TRANSITION` (engine-core.ts:2322) and `UPDATE_TRANSITION`
/// (engine-core.ts:2409).
pub const MIN_TRANSITION_DURATION_MS: f64 = 0.5;

/// PREVIEW_FIX Phase 6 — TS `isVisualTransitionTarget` mirror. Video
/// transitions attach to media-backed visual clips (Video/Image) only.
pub(crate) fn is_visual_transition_target(clip_type: &ClipType) -> bool {
    matches!(clip_type, ClipType::Video | ClipType::Image)
}

pub(crate) fn apply_transition(
    project: &mut Project,
    outgoing_clip_id: &str,
    incoming_clip_id: Option<&str>,
    kind: &str,
    duration_ms: f64,
    transition_id: Option<&str>,
    alignment: Option<TransitionAlignment>,
    easing: Option<TransitionEasing>,
    params: Option<&HashMap<String, serde_json::Value>>,
    reverse: Option<bool>,
    placement: Option<TransitionPlacement>,
) -> bool {
    let incoming_clip_id = incoming_clip_id.filter(|s| !s.is_empty());
    let Some(outgoing) = project.clips.get(outgoing_clip_id).cloned() else {
        return false;
    };
    let incoming = incoming_clip_id.and_then(|id| project.clips.get(id).cloned());
    // PREVIEW_FIX Phase 6 — video transitions attach to visual clips only
    // (Video/Image). Panel validation alone is insufficient because commands
    // can arrive from other entry points; malformed saved projects must not
    // route audio clip IDs into visual transition evaluation either.
    if !is_visual_transition_target(&outgoing.clip_type) {
        return false;
    }
    if incoming_clip_id.is_some()
        && incoming
            .as_ref()
            .is_none_or(|next| !is_visual_transition_target(&next.clip_type))
    {
        return false;
    }
    if let (Some(_), Some(next)) = (incoming_clip_id, incoming.as_ref()) {
        if outgoing.track_id != next.track_id {
            return false;
        }
    }
    let effective_placement = placement.unwrap_or_else(|| {
        if incoming_clip_id.is_some() {
            TransitionPlacement::Between
        } else {
            TransitionPlacement::Out
        }
    });
    if project.transitions.values().any(|t| {
        t.outgoing_clip_id == outgoing_clip_id
            && t.incoming_clip_id.as_deref() == incoming_clip_id
            && t.placement == effective_placement
    }) {
        return false;
    }
    let align = alignment.unwrap_or(TransitionAlignment::Center);
    let new_interval = crate::model::transition_interval_ms(
        effective_placement,
        align,
        duration_ms,
        &outgoing,
        incoming.as_ref(),
    );
    for t in project.transitions.values() {
        let shares = t.outgoing_clip_id == outgoing_clip_id
            || t.incoming_clip_id.as_deref() == Some(outgoing_clip_id)
            || incoming_clip_id.is_some_and(|id| {
                t.outgoing_clip_id == id || t.incoming_clip_id.as_deref() == Some(id)
            });
        if !shares {
            continue;
        }
        let Some(other_outgoing) = project.clips.get(&t.outgoing_clip_id).cloned() else {
            continue;
        };
        let other_incoming = t
            .incoming_clip_id
            .as_deref()
            .and_then(|id| project.clips.get(id).cloned());
        let (start, end) = crate::model::transition_interval_ms(
            t.placement,
            t.alignment,
            t.duration_ms,
            &other_outgoing,
            other_incoming.as_ref(),
        );
        if new_interval.0 < end && start < new_interval.1 {
            return false;
        }
    }
    let left = available_outgoing_handle(&outgoing);
    let right = incoming
        .as_ref()
        .map(available_incoming_handle)
        .unwrap_or(0.0);
    let clip_duration = outgoing.display.to - outgoing.display.from;
    let effective = clamp_transition_duration(
        duration_ms,
        effective_placement,
        align,
        left,
        right,
        clip_duration,
    );
    if effective < MIN_TRANSITION_DURATION_MS {
        return false;
    }
    // The CALLER owns the transition id.
    //
    // TS used to mint `nanoid()` and Rust `uuid::Uuid::new_v4()` for the SAME
    // logical transition, so a `REMOVE_TRANSITION` carrying the TS id found
    // nothing here: the reducer returned false, the transition survived in
    // the native project, and the facade's decline reconcile resurrected it
    // in the UI. Adopting the caller's id makes both stores agree.
    //
    // A caller that does not care (an old client, a scripted edit) still
    // works: Rust mints one.
    let id = transition_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    project.transitions.insert(
        id.clone(),
        Transition {
            id,
            kind: kind.to_string(),
            outgoing_clip_id: outgoing_clip_id.to_string(),
            incoming_clip_id: incoming_clip_id.map(|s| s.to_string()),
            placement: effective_placement,
            duration_ms: effective,
            alignment: align,
            easing: easing.unwrap_or(TransitionEasing::EaseInOut),
            params: params.cloned().unwrap_or_default(),
            reverse: reverse.unwrap_or(false),
            handles: TransitionHandles {
                left_available_ms: left,
                right_available_ms: right,
                warning: duration_ms > effective,
            },
        },
    );
    true
}

pub(crate) fn available_outgoing_handle(clip: &Clip) -> f64 {
    let rate = clip_playback_rate(clip);
    let source_visible_end = clip.trim.from + (clip.display.to - clip.display.from) * rate;
    (clip.trim.to - source_visible_end).max(0.0) / rate
}

pub(crate) fn available_incoming_handle(clip: &Clip) -> f64 {
    let rate = clip_playback_rate(clip);
    clip.trim.from.max(0.0) / rate
}

pub(crate) fn effective_transition_sources(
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

pub(crate) fn clamp_transition_duration(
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
