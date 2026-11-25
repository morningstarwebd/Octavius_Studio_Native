//! Typed write model for the React Transitions panel and timeline chips.
//!
//! Ground truth: `adopted-transition-panel.tsx:185-318` (apply guards,
//! caller-owned id, toasts), `engine/commands/part_03.ts:68-98`,
//! `timeline.tsx:661-693` (chip geometry and resize),
//! `reducer/transitions.rs:27-129` (authoritative validation).

use octavius_core::commands::EditorCommand;
use octavius_core::model::{Clip, ClipType, Project};
use octavius_core::transitions::default_transition_params;
use serde_json::{Value, json};

pub use crate::ui::transition_types::{Notice, Placement, Tone};

#[derive(Clone, Debug, PartialEq)]
pub struct ApplyPlan {
    pub command: EditorCommand,
    pub transition_id: String,
    pub outgoing_id: String,
    pub incoming_id: Option<String>,
    pub placement: Placement,
    pub duration_ms: f64,
}

pub fn is_visual(clip: &Clip) -> bool {
    matches!(clip.clip_type, ClipType::Video | ClipType::Image)
}

/// React `selectClipAtPlayhead`: last-starting clip containing the playhead.
pub fn clip_at_playhead(project: &Project) -> Option<&Clip> {
    let at = project.ui.playhead_time;
    project
        .clips
        .values()
        .filter(|clip| clip.display.from <= at && at < clip.display.to)
        .max_by(|a, b| {
            a.display
                .from
                .total_cmp(&b.display.from)
                .then_with(|| a.id.cmp(&b.id))
        })
}

/// React `resolveVisualTransitionTarget`: prefer the visual active clip, else
/// the visual clip under the playhead.
pub fn resolve_target(project: &Project) -> Option<&Clip> {
    let active = if project.ui.selection.len() == 1 {
        project.clips.get(&project.ui.selection[0])
    } else {
        None
    };
    active
        .filter(|clip| is_visual(clip))
        .or_else(|| clip_at_playhead(project).filter(|clip| is_visual(clip)))
}

/// Nearest same-track clip whose start is at or after `clip.display.to - 1`.
pub fn next_on_track<'a>(project: &'a Project, clip: &Clip) -> Option<&'a Clip> {
    project
        .clips
        .values()
        .filter(|candidate| {
            candidate.track_id == clip.track_id
                && candidate.id != clip.id
                && candidate.display.from >= clip.display.to - 1.0
        })
        .min_by(|a, b| a.display.from.total_cmp(&b.display.from))
}

fn playback_rate(clip: &Clip) -> f64 {
    clip.details
        .get("playbackRate")
        .and_then(Value::as_f64)
        .unwrap_or(1.0)
        .max(0.0625)
}

/// React `computeAvailableOutgoingHandle` (`transition-overlap.ts:84-102`).
pub fn outgoing_handle(clip: &Clip) -> f64 {
    let rate = playback_rate(clip);
    let visible = clip.trim.from + (clip.display.to - clip.display.from) * rate;
    ((clip.trim.to - visible) / rate).max(0.0)
}

/// React `computeAvailableIncomingHandle` (`transition-overlap.ts:111-125`).
pub fn incoming_handle(clip: &Clip) -> f64 {
    (clip.trim.from / playback_rate(clip)).max(0.0)
}

fn overlap(project: &Project, start: f64, end: f64, outgoing: &Clip, incoming: Option<&Clip>) -> bool {
    project.transitions.values().any(|transition| {
        let shares = transition.outgoing_clip_id == outgoing.id
            || transition.incoming_clip_id.as_deref() == Some(outgoing.id.as_str())
            || incoming.is_some_and(|next| {
                transition.outgoing_clip_id == next.id
                    || transition.incoming_clip_id.as_deref() == Some(next.id.as_str())
            });
        if !shares {
            return false;
        }
        let Some(other_out) = project.clips.get(&transition.outgoing_clip_id) else {
            return false;
        };
        let other_in = transition
            .incoming_clip_id
            .as_deref()
            .and_then(|id| project.clips.get(id));
        let (other_start, other_end) = octavius_core::model::transition_interval_ms(
            transition.placement,
            transition.alignment,
            transition.duration_ms,
            other_out,
            other_in,
        );
        start < other_end && other_start < end
    })
}

/// Caller-owned id. React mints `nanoid()` at the command boundary; the native
/// caller mints a deterministic id from the immutable target tuple so both
/// reducers adopt one id and a later `REMOVE_TRANSITION` can find it.
pub fn mint_id(outgoing: &str, incoming: Option<&str>, kind: &str, placement: Placement) -> String {
    format!(
        "tr-{}-{}-{}-{}",
        outgoing,
        incoming.unwrap_or("edge"),
        kind,
        placement.as_str()
    )
}

fn notice(tone: Tone, title: &str, description: &str) -> Notice {
    Notice {
        tone,
        title: title.to_string(),
        description: description.to_string(),
    }
}

/// React `handleApply`: all pre-dispatch guards, then the typed command.
pub fn plan_apply(
    project: &Project,
    kind: &str,
    duration_ms: f64,
) -> Result<ApplyPlan, Notice> {
    let Some(clip) = resolve_target(project) else {
        return Err(notice(
            Tone::Error,
            "Select a video clip",
            "Video transitions can only be applied to video or image clips.",
        ));
    };
    let outgoing_id = clip.id.clone();
    let incoming = next_on_track(project, clip);
    // React `adopted-transition-panel.tsx:208-212`: a non-visual neighbour is
    // rejected here, not left for the reducer's generic decline.
    if incoming.is_some_and(|next| !is_visual(next)) {
        return Err(notice(
            Tone::Error,
            "Select a video clip",
            "Video transitions can only be applied to video or image clips.",
        ));
    }
    let incoming_id = incoming.map(|c| c.id.clone());
    let placement = if incoming.is_some() {
        Placement::Between
    } else {
        Placement::Out
    };
    if project.transitions.values().any(|t| {
        t.outgoing_clip_id == outgoing_id
            && t.incoming_clip_id == incoming_id
            && t.placement == placement.as_core()
    }) {
        return Err(notice(
            Tone::Info,
            "Transition already exists",
            "A transition is already applied here.",
        ));
    }
    let (start, end) = octavius_core::model::transition_interval_ms(
        placement.as_core(),
        octavius_core::model::TransitionAlignment::Center,
        duration_ms,
        clip,
        incoming,
    );
    if overlap(project, start, end, clip, incoming) {
        return Err(notice(
            Tone::Error,
            "Cannot apply transition",
            "This overlaps with an existing transition on the same clips.",
        ));
    }
    let clip_ms = clip.display.to - clip.display.from;
    let left = outgoing_handle(clip);
    let right = incoming.map(incoming_handle).unwrap_or(0.0);
    let max_duration = match placement {
        Placement::Out => duration_ms.min(clip_ms),
        Placement::Between => {
            let left_handle = if left > 0.0 { left } else { clip_ms };
            let right_handle = if right > 0.0 { right } else { clip_ms };
            duration_ms.min(2.0 * left_handle.min(right_handle))
        }
    };
    if max_duration <= 0.0 {
        return Err(notice(
            Tone::Error,
            "Cannot apply transition",
            "This clip has no available handles.",
        ));
    }
    let id = mint_id(&outgoing_id, incoming_id.as_deref(), kind, placement);
    let command = EditorCommand::ApplyTransition {
        outgoingClipId: outgoing_id.clone(),
        incomingClipId: incoming_id.clone(),
        kind: kind.to_string(),
        durationMs: duration_ms,
        transitionId: Some(id.clone()),
        alignment: None,
        easing: None,
        params: Some(default_transition_params(kind)),
        reverse: None,
        placement: Some(placement.as_core()),
    };
    Ok(ApplyPlan {
        command,
        transition_id: id,
        outgoing_id,
        incoming_id,
        placement,
        duration_ms,
    })
}

pub fn success_notice(name: &str, duration_ms: f64, placement: Placement) -> Notice {
    notice(
        Tone::Success,
        &format!("Applied {name}"),
        &format!(
            "{:.1}s {} transition",
            duration_ms / 1000.0,
            placement.as_toast_str()
        ),
    )
}

pub fn decline_notice() -> Notice {
    notice(
        Tone::Error,
        "Cannot apply transition",
        "The reducer did not store this transition.",
    )
}

pub fn select_command(transition_id: &str) -> EditorCommand {
    EditorCommand::SetSelection {
        clipIds: vec![transition_id.to_string()],
    }
}

pub fn duration_command(transition_id: &str, current: f64, delta: f64) -> EditorCommand {
    EditorCommand::UpdateTransition {
        transitionId: transition_id.to_string(),
        changes: json!({ "durationMs": (current + delta).max(100.0) }),
    }
}

pub fn remove_command(transition_id: &str) -> EditorCommand {
    EditorCommand::RemoveTransition {
        transitionId: transition_id.to_string(),
    }
}

/// React's toolbar iterates the whole selection: every selected transition is
/// removed. Clip ids are returned separately by `selected_clip_ids` so they
/// can be deleted in the same click.
pub fn delete_commands_for_selection(project: &Project, selection: &[String]) -> Vec<EditorCommand> {
    selection
        .iter()
        .filter(|id| project.transitions.contains_key(*id))
        .map(|id| remove_command(id))
        .collect()
}

pub fn selected_clip_ids<'a>(selection: &'a [String], project: &Project) -> Vec<String> {
    selection
        .iter()
        .filter(|id| project.clips.contains_key(*id))
        .cloned()
        .collect()
}

/// React `timeline.tsx:667-669` chip geometry in logical pixels.
pub fn chip_geometry(
    duration_ms: f64,
    alignment: octavius_core::model::TransitionAlignment,
    cut_ms: f64,
    px_per_second: f32,
    track_height: f32,
) -> (f32, f32, f32, f32) {
    let px_per_ms = px_per_second as f64 / 1000.0;
    let width = (duration_ms * px_per_ms).max(8.0) as f32;
    let cut = (cut_ms * px_per_ms) as f32;
    let left = match alignment {
        octavius_core::model::TransitionAlignment::Center => cut - width / 2.0,
        octavius_core::model::TransitionAlignment::Start => cut,
        octavius_core::model::TransitionAlignment::End => cut - width,
    };
    (left, width, track_height * 0.2, track_height * 0.6)
}

#[cfg(test)]
#[path = "transition_patch_tests.rs"]
mod tests;
