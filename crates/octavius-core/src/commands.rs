//! Editor commands — Rust port of `engine/commands.ts` (~70 variants).
//! Commands are the ONLY way to mutate `EditorProject`. The reducer is pure.

use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EditorCommand {
    // Clips
    AddClip { clip: Clip },
    UpdateClip { clip_id: String, patch: ClipPatch },
    DeleteClips { clip_ids: Vec<String> },
    MoveClip { clip_id: String, to_track_id: String, to_from_ms: f64 },
    TrimClip { clip_id: String, edge: TrimEdge, to_ms: f64 },
    SplitClip { clip_id: String, at_ms: f64 },
    CloneClip { clip_id: String },
    LinkClips { clip_ids: Vec<String> },
    UnlinkClips { clip_ids: Vec<String> },
    SetClipLabel { clip_id: String, label: Option<String> },

    // Tracks
    AddTrack { track: Track },
    RemoveTrack { track_id: String },
    UpdateTrack { track_id: String, patch: TrackPatch },
    ReorderTracks { ordered_ids: Vec<String> },

    // Transitions
    ApplyTransition { transition: Transition },
    RemoveTransition { transition_id: String },
    UpdateTransition { transition_id: String, patch: TransitionPatch },

    // Keyframes
    SetKeyframeTrack { clip_id: String, property: String, track: KeyframeTrack },
    RemoveKeyframeTrack { clip_id: String, property: String },
    ClearKeyframesForClip { clip_id: String },

    // Effects
    ApplyEffect { clip_id: String, effect: AppliedEffect },
    UpdateEffect { clip_id: String, effect_id: String, params: HashMap<String, serde_json::Value> },
    RemoveEffect { clip_id: String, effect_id: String },
    ToggleEffect { clip_id: String, effect_id: String, enabled: bool },
    ReorderEffects { clip_id: String, ordered_ids: Vec<String> },

    // UI / Playback
    SetPlayhead { ms: f64 },
    SetZoom { zoom: f64 },
    SetSelection { clip_ids: Vec<String> },
    SetMarkIn { ms: Option<f64> },
    SetMarkOut { ms: Option<f64> },
    ClearMarks,
    SetCanvas { width: u32, height: u32 },
    SetBackground { color: String },

    // Meta
    Undo,
    Redo,
    ClearAll,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipPatch {
    pub display: Option<TimeRange>,
    pub trim: Option<TimeRange>,
    pub transform: Option<Transform>,
    pub details: Option<HashMap<String, serde_json::Value>>,
    pub track_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TrimEdge { Start, End }

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TrackPatch {
    pub name: Option<String>,
    pub muted: Option<bool>,
    pub hidden: Option<bool>,
    pub locked: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TransitionPatch {
    pub duration_ms: Option<f64>,
    pub easing: Option<String>,
    pub alignment: Option<String>,
    pub params: Option<HashMap<String, serde_json::Value>>,
}

#[derive(Debug, Error)]
pub enum CommandError {
    #[error("clip not found: {0}")]
    ClipNotFound(String),
    #[error("track not found: {0}")]
    TrackNotFound(String),
    #[error("transition not found: {0}")]
    TransitionNotFound(String),
    #[error("invalid operation: {0}")]
    Invalid(String),
}

impl EditorCommand {
    pub fn description(&self) -> &str {
        match self {
            Self::AddClip { .. } => "Add clip",
            Self::UpdateClip { .. } => "Update clip",
            Self::DeleteClips { .. } => "Delete clips",
            Self::MoveClip { .. } => "Move clip",
            Self::TrimClip { .. } => "Trim clip",
            Self::SplitClip { .. } => "Split clip",
            Self::CloneClip { .. } => "Duplicate clip",
            Self::LinkClips { .. } => "Link clips",
            Self::UnlinkClips { .. } => "Unlink clips",
            Self::SetClipLabel { .. } => "Set label",
            Self::AddTrack { .. } => "Add track",
            Self::RemoveTrack { .. } => "Remove track",
            Self::UpdateTrack { .. } => "Update track",
            Self::ReorderTracks { .. } => "Reorder tracks",
            Self::ApplyTransition { .. } => "Add transition",
            Self::RemoveTransition { .. } => "Remove transition",
            Self::UpdateTransition { .. } => "Update transition",
            Self::SetKeyframeTrack { .. } => "Set keyframes",
            Self::RemoveKeyframeTrack { .. } => "Remove keyframes",
            Self::ClearKeyframesForClip { .. } => "Clear keyframes",
            Self::ApplyEffect { .. } => "Apply effect",
            Self::UpdateEffect { .. } => "Update effect",
            Self::RemoveEffect { .. } => "Remove effect",
            Self::ToggleEffect { .. } => "Toggle effect",
            Self::ReorderEffects { .. } => "Reorder effects",
            Self::SetPlayhead { .. } => "Seek",
            Self::SetZoom { .. } => "Zoom",
            Self::SetSelection { .. } => "Select",
            Self::SetMarkIn { .. } => "Mark In",
            Self::SetMarkOut { .. } => "Mark Out",
            Self::ClearMarks => "Clear marks",
            Self::SetCanvas { .. } => "Set canvas",
            Self::SetBackground { .. } => "Set background",
            Self::Undo => "Undo",
            Self::Redo => "Redo",
            Self::ClearAll => "Clear all",
        }
    }
}

/// Pure reducer — mutates `project` or returns an error. No I/O.
pub fn reduce(project: &mut EditorProject, cmd: &EditorCommand) -> Result<(), CommandError> {
    match cmd {
        EditorCommand::AddClip { clip } => {
            // Validate track exists
            if !project.tracks.iter().any(|t| t.id == clip.track_id) {
                return Err(CommandError::TrackNotFound(clip.track_id.clone()));
            }
            project.clips.push(clip.clone());
        }
        EditorCommand::UpdateClip { clip_id, patch } => {
            let clip = project.clips.iter_mut().find(|c| c.id == *clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            if let Some(d) = &patch.display { clip.display = d.clone(); }
            if let Some(t) = &patch.trim { clip.trim = t.clone(); }
            if let Some(tr) = &patch.transform { clip.transform = tr.clone(); }
            if let Some(det) = &patch.details {
                for (k, v) in det { clip.details.insert(k.clone(), v.clone()); }
            }
            if let Some(tid) = &patch.track_id { clip.track_id = tid.clone(); }
        }
        EditorCommand::DeleteClips { clip_ids } => {
            project.clips.retain(|c| !clip_ids.contains(&c.id));
            project.ui.selected_clip_ids.retain(|id| !clip_ids.contains(id));
            // Remove transitions that reference deleted clips
            project.transitions.retain(|t| {
                !clip_ids.contains(&t.outgoing_clip_id)
                    && t.incoming_clip_id.as_ref().map_or(true, |id| !clip_ids.contains(id))
            });
        }
        EditorCommand::MoveClip { clip_id, to_track_id, to_from_ms } => {
            if !project.tracks.iter().any(|t| &t.id == to_track_id) {
                return Err(CommandError::TrackNotFound(to_track_id.clone()));
            }
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            let dur = clip.display.duration();
            clip.track_id = to_track_id.clone();
            clip.display.from = *to_from_ms;
            clip.display.to = *to_from_ms + dur;
        }
        EditorCommand::TrimClip { clip_id, edge, to_ms } => {
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            match edge {
                TrimEdge::Start => {
                    let delta = *to_ms - clip.display.from;
                    clip.display.from = *to_ms;
                    clip.trim.from += delta;
                }
                TrimEdge::End => {
                    clip.display.to = *to_ms;
                    // trim.to stays as source duration — display shortening does not extend source
                }
            }
        }
        EditorCommand::SplitClip { clip_id, at_ms } => {
            let idx = project.clips.iter().position(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            let orig = project.clips[idx].clone();
            if *at_ms <= orig.display.from || *at_ms >= orig.display.to {
                return Err(CommandError::Invalid("split point outside clip".to_string()));
            }
            let left_dur = *at_ms - orig.display.from;
            // Left half
            project.clips[idx].display.to = *at_ms;
            // Right half — new clip with shifted trim
            let mut right = orig.clone();
            right.id = uuid::Uuid::new_v4().to_string();
            right.display.from = *at_ms;
            // display.to unchanged (orig end)
            let right_trim_from = orig.trim.from + left_dur;
            right.trim.from = right_trim_from;
            // Partition keyframe tracks at split point (clip-local time)
            let split_local = *at_ms - orig.display.from;
            if let Some(tracks) = project.keyframes_by_clip.get(&orig.id).cloned() {
                let mut left_tracks = std::collections::HashMap::new();
                let mut right_tracks = std::collections::HashMap::new();
                for (prop, mut track) in tracks {
                    let mut left_kfs = Vec::new();
                    let mut right_kfs = Vec::new();
                    for kf in track.keyframes.drain(..) {
                        if kf.time < split_local {
                            left_kfs.push(kf);
                        } else {
                            let mut rkf = kf;
                            rkf.time -= split_local;
                            right_kfs.push(rkf);
                        }
                    }
                    if !left_kfs.is_empty() {
                        left_tracks.insert(prop.clone(), KeyframeTrack { property: track.property.clone(), keyframes: left_kfs, default_value: track.default_value.clone() });
                    }
                    if !right_kfs.is_empty() {
                        right_tracks.insert(prop, KeyframeTrack { property: track.property, keyframes: right_kfs, default_value: track.default_value });
                    }
                }
                if left_tracks.is_empty() {
                    project.keyframes_by_clip.remove(&orig.id);
                } else {
                    project.keyframes_by_clip.insert(orig.id.clone(), left_tracks);
                }
                if !right_tracks.is_empty() {
                    project.keyframes_by_clip.insert(right.id.clone(), right_tracks);
                }
            }
            project.clips.push(right);
        }
        EditorCommand::CloneClip { clip_id } => {
            let orig = project.clips.iter().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?.clone();
            let mut cloned = orig.clone();
            cloned.id = uuid::Uuid::new_v4().to_string();
            // Offset slightly so clone is visible
            let dur = cloned.display.duration();
            cloned.display.from += 100.0;
            cloned.display.to = cloned.display.from + dur;
            // Deep-copy keyframes with fresh ids
            if let Some(tracks) = project.keyframes_by_clip.get(&orig.id).cloned() {
                let mut new_tracks = std::collections::HashMap::new();
                for (prop, mut track) in tracks {
                    for kf in &mut track.keyframes {
                        kf.id = uuid::Uuid::new_v4().to_string();
                    }
                    new_tracks.insert(prop, track);
                }
                project.keyframes_by_clip.insert(cloned.id.clone(), new_tracks);
            }
            project.clips.push(cloned);
        }
        EditorCommand::LinkClips { clip_ids } => {
            let group_id = uuid::Uuid::new_v4().to_string();
            for clip in project.clips.iter_mut().filter(|c| clip_ids.contains(&c.id)) {
                clip.link_group_id = Some(group_id.clone());
            }
        }
        EditorCommand::UnlinkClips { clip_ids } => {
            for clip in project.clips.iter_mut().filter(|c| clip_ids.contains(&c.id)) {
                clip.link_group_id = None;
            }
        }
        EditorCommand::SetClipLabel { clip_id, label } => {
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            clip.label = label.clone();
        }
        EditorCommand::AddTrack { track } => {
            project.tracks.push(track.clone());
            project.tracks.sort_by_key(|t| t.order);
        }
        EditorCommand::RemoveTrack { track_id } => {
            project.tracks.retain(|t| &t.id != track_id);
            project.clips.retain(|c| &c.track_id != track_id);
        }
        EditorCommand::UpdateTrack { track_id, patch } => {
            let track = project.tracks.iter_mut().find(|t| &t.id == track_id)
                .ok_or_else(|| CommandError::TrackNotFound(track_id.clone()))?;
            if let Some(n) = &patch.name { track.name = n.clone(); }
            if let Some(m) = patch.muted { track.muted = m; }
            if let Some(h) = patch.hidden { track.hidden = h; }
            if let Some(l) = patch.locked { track.locked = l; }
        }
        EditorCommand::ReorderTracks { ordered_ids } => {
            for (i, id) in ordered_ids.iter().enumerate() {
                if let Some(t) = project.tracks.iter_mut().find(|t| &t.id == id) {
                    t.order = i as u32;
                }
            }
            project.tracks.sort_by_key(|t| t.order);
        }
        EditorCommand::ApplyTransition { transition } => {
            project.transitions.push(transition.clone());
        }
        EditorCommand::RemoveTransition { transition_id } => {
            project.transitions.retain(|t| &t.id != transition_id);
        }
        EditorCommand::UpdateTransition { transition_id, patch } => {
            let tr = project.transitions.iter_mut().find(|t| &t.id == transition_id)
                .ok_or_else(|| CommandError::TransitionNotFound(transition_id.clone()))?;
            if let Some(d) = patch.duration_ms { tr.duration_ms = d; }
            if let Some(e) = &patch.easing { tr.easing = e.clone(); }
            if let Some(a) = &patch.alignment { tr.alignment = a.clone(); }
            if let Some(p) = &patch.params {
                for (k, v) in p { tr.params.insert(k.clone(), v.clone()); }
            }
        }
        EditorCommand::SetKeyframeTrack { clip_id, property, track } => {
            project.keyframes_by_clip.entry(clip_id.clone()).or_default().insert(property.clone(), track.clone());
        }
        EditorCommand::RemoveKeyframeTrack { clip_id, property } => {
            if let Some(m) = project.keyframes_by_clip.get_mut(clip_id) {
                m.remove(property);
                if m.is_empty() { project.keyframes_by_clip.remove(clip_id); }
            }
        }
        EditorCommand::ClearKeyframesForClip { clip_id } => {
            project.keyframes_by_clip.remove(clip_id);
        }
        EditorCommand::ApplyEffect { clip_id, effect } => {
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            clip.applied_effects.push(effect.clone());
            clip.effect_ids.push(effect.id.clone());
        }
        EditorCommand::UpdateEffect { clip_id, effect_id, params } => {
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            let eff = clip.applied_effects.iter_mut().find(|e| &e.id == effect_id)
                .ok_or_else(|| CommandError::Invalid(format!("effect {effect_id} not found")))?;
            for (k, v) in params { eff.params.insert(k.clone(), v.clone()); }
        }
        EditorCommand::RemoveEffect { clip_id, effect_id } => {
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            clip.applied_effects.retain(|e| &e.id != effect_id);
            clip.effect_ids.retain(|id| id != effect_id);
        }
        EditorCommand::ToggleEffect { clip_id, effect_id, enabled } => {
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            if let Some(e) = clip.applied_effects.iter_mut().find(|e| &e.id == effect_id) {
                e.enabled = *enabled;
            }
        }
        EditorCommand::ReorderEffects { clip_id, ordered_ids } => {
            let clip = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            clip.applied_effects.sort_by_key(|e| ordered_ids.iter().position(|id| id == &e.id).unwrap_or(usize::MAX));
            clip.effect_ids = ordered_ids.clone();
        }
        EditorCommand::SetPlayhead { ms } => { project.ui.playhead_ms = *ms; }
        EditorCommand::SetZoom { zoom } => { project.ui.zoom = (*zoom).clamp(0.1, 20.0); }
        EditorCommand::SetSelection { clip_ids } => { project.ui.selected_clip_ids = clip_ids.clone(); }
        EditorCommand::SetMarkIn { ms } => { project.ui.mark_in = *ms; }
        EditorCommand::SetMarkOut { ms } => { project.ui.mark_out = *ms; }
        EditorCommand::ClearMarks => { project.ui.mark_in = None; project.ui.mark_out = None; }
        EditorCommand::SetCanvas { width, height } => {
            project.meta.width = *width;
            project.meta.height = *height;
        }
        EditorCommand::SetBackground { color } => { project.meta.background = color.clone(); }
        EditorCommand::Undo | EditorCommand::Redo => { /* handled by store */ }
        EditorCommand::ClearAll => {
            project.clips.clear();
            project.transitions.clear();
            project.keyframes_by_clip.clear();
            project.ui.selected_clip_ids.clear();
            project.ui.playhead_ms = 0.0;
        }
    }
    Ok(())
}
