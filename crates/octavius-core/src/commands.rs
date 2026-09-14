//! Editor commands — Rust port of `engine/commands.ts` (~70 variants).
//! Commands are the ONLY way to mutate `EditorProject`. The reducer is pure.

use crate::model::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EditorCommand {
        // Clips — basic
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
    // Clips — NLE trim modes
    RippleTrimClip { clip_id: String, edge: TrimEdge, to_ms: f64 },
    RollTrim { left_clip_id: String, right_clip_id: String, to_ms: f64 },
    SlipClip { clip_id: String, delta_ms: f64 },
    SlideClip { clip_id: String, to_from_ms: f64 },
    RateStretchClip { clip_id: String, new_duration_ms: f64 },
    RippleDeleteClips { clip_ids: Vec<String> },
    RazorSplitAtPlayhead { track_id: String, at_ms: f64 },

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

    // Project/media
    AddUpload { upload: UploadEntry },
    RemoveUpload { upload_id: String },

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
            Self::AddUpload { .. } => "Add upload",
            Self::RemoveUpload { .. } => "Remove upload",
            Self::RippleTrimClip { .. } => "Ripple trim",
            Self::RollTrim { .. } => "Roll trim",
            Self::SlipClip { .. } => "Slip",
            Self::SlideClip { .. } => "Slide",
            Self::RateStretchClip { .. } => "Rate stretch",
            Self::RippleDeleteClips { .. } => "Ripple delete",
            Self::RazorSplitAtPlayhead { .. } => "Razor split",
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
        EditorCommand::AddUpload { upload } => {
            if project.uploads.iter().any(|u| u.asset_id == upload.asset_id && upload.asset_id.is_some()) {
                return Ok(()); // content-addressed dedup
            }
            project.uploads.push(upload.clone());
        }
        EditorCommand::RemoveUpload { upload_id } => {
            project.uploads.retain(|u| &u.id != upload_id);
        }
        EditorCommand::RippleTrimClip { clip_id, edge, to_ms } => {
            let idx = project.clips.iter().position(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            let (track_id, old_from, old_to) = {
                let c = &project.clips[idx];
                (c.track_id.clone(), c.display.from, c.display.to)
            };
            let delta = match edge {
                TrimEdge::Start => *to_ms - old_from,
                TrimEdge::End => *to_ms - old_to,
            };
            // Apply trim to target
            {
                let c = &mut project.clips[idx];
                match edge {
                    TrimEdge::Start => {
                        c.display.from = *to_ms;
                        c.trim.from += delta;
                    }
                    TrimEdge::End => c.display.to = *to_ms,
                }
            }
            // Ripple: shift all clips on same track that start at or after old edge
            for c in project.clips.iter_mut() {
                if c.track_id != track_id || c.id == *clip_id { continue; }
                let should_shift = match edge {
                    TrimEdge::Start => c.display.from >= old_from,
                    TrimEdge::End => c.display.from >= old_to,
                };
                if should_shift {
                    c.display.from += delta;
                    c.display.to += delta;
                }
            }
        }
        EditorCommand::RollTrim { left_clip_id, right_clip_id, to_ms } => {
            let left_idx = project.clips.iter().position(|c| &c.id == left_clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(left_clip_id.clone()))?;
            let right_idx = project.clips.iter().position(|c| &c.id == right_clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(right_clip_id.clone()))?;
            let (left_to, right_from) = (project.clips[left_idx].display.to, project.clips[right_idx].display.from);
            // Roll moves the cut point, adjusting trim on both sides
            let delta_left = *to_ms - left_to;
            let delta_right = *to_ms - right_from;
            project.clips[left_idx].display.to = *to_ms;
            project.clips[right_idx].display.from = *to_ms;
            project.clips[right_idx].trim.from -= delta_right;
        }
        EditorCommand::SlipClip { clip_id, delta_ms } => {
            let c = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            // Slip: move trim window without changing timeline position
            c.trim.from = (c.trim.from + delta_ms).max(0.0);
            c.trim.to += delta_ms;
            if c.trim.to < c.trim.from { c.trim.to = c.trim.from + 100.0; }
        }
        EditorCommand::SlideClip { clip_id, to_from_ms } => {
            let idx = project.clips.iter().position(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            let (track_id, old_from, dur) = {
                let c = &project.clips[idx];
                (c.track_id.clone(), c.display.from, c.display.duration())
            };
            let delta = *to_from_ms - old_from;
            if delta == 0.0 { return Ok(()); }
            // Find neighbors that need to shift to fill gap
            // Simplified: shift clips between old and new position
            let new_to = *to_from_ms + dur;
            for c in project.clips.iter_mut() {
                if c.track_id != track_id || c.id == *clip_id { continue; }
                // If sliding right, clips in (old_from, new_from) shift left
                // If sliding left, clips in (new_to, old_to) shift right
                if delta > 0.0 && c.display.from >= old_from && c.display.to <= *to_from_ms {
                    c.display.from -= dur;
                    c.display.to -= dur;
                } else if delta < 0.0 && c.display.from >= new_to && c.display.from < old_from {
                    c.display.from += dur;
                    c.display.to += dur;
                }
            }
            project.clips[idx].display.from = *to_from_ms;
            project.clips[idx].display.to = new_to;
        }
        EditorCommand::RateStretchClip { clip_id, new_duration_ms } => {
            let c = project.clips.iter_mut().find(|c| &c.id == clip_id)
                .ok_or_else(|| CommandError::ClipNotFound(clip_id.clone()))?;
            if *new_duration_ms <= 0.0 { return Err(CommandError::Invalid("duration must be > 0".into())); }
            let old_dur = c.display.duration();
            c.display.to = c.display.from + new_duration_ms;
            // Store playback rate in details
            let rate = old_dur / new_duration_ms;
            c.details.insert("playbackRate".into(), serde_json::json!(rate));
        }
        EditorCommand::RippleDeleteClips { clip_ids } => {
            // Collect gaps per track, then shift downstream
            let mut gaps: HashMap<String, Vec<(f64, f64)>> = HashMap::new();
            for cid in clip_ids {
                if let Some(c) = project.clips.iter().find(|c| &c.id == cid) {
                    gaps.entry(c.track_id.clone()).or_default().push((c.display.from, c.display.to));
                }
            }
            project.clips.retain(|c| !clip_ids.contains(&c.id));
            project.ui.selected_clip_ids.retain(|id| !clip_ids.contains(id));
            // For each track, compute total gap and shift
            for (track_id, mut ranges) in gaps {
                ranges.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                // Merge overlapping
                let mut merged: Vec<(f64, f64)> = Vec::new();
                for (s, e) in ranges {
                    if let Some(last) = merged.last_mut() {
                        if s <= last.1 { last.1 = last.1.max(e); } else { merged.push((s, e)); }
                    } else { merged.push((s, e)); }
                }
                // Shift clips after gaps leftwards
                let mut shift = 0.0;
                let mut gap_idx = 0;
                // Sort clips on this track by from
                let mut track_clips: Vec<usize> = project.clips.iter().enumerate()
                    .filter(|(_, c)| c.track_id == track_id)
                    .map(|(i, _)| i)
                    .collect();
                track_clips.sort_by(|&a, &b| project.clips[a].display.from.partial_cmp(&project.clips[b].display.from).unwrap());
                for &ci in &track_clips {
                    let from = project.clips[ci].display.from;
                    while gap_idx < merged.len() && from >= merged[gap_idx].1 {
                        shift += merged[gap_idx].1 - merged[gap_idx].0;
                        gap_idx += 1;
                    }
                    if shift > 0.0 {
                        project.clips[ci].display.from -= shift;
                        project.clips[ci].display.to -= shift;
                    }
                }
            }
        }
        EditorCommand::RazorSplitAtPlayhead { track_id, at_ms } => {
            let to_split: Vec<String> = project.clips.iter()
                .filter(|c| &c.track_id == track_id && c.display.from < *at_ms && *at_ms < c.display.to)
                .map(|c| c.id.clone())
                .collect();
            for cid in to_split {
                // Reuse split logic
                let idx = match project.clips.iter().position(|c| &c.id == &cid) { Some(i) => i, None => continue };
                let orig = project.clips[idx].clone();
                let left_dur = *at_ms - orig.display.from;
                project.clips[idx].display.to = *at_ms;
                let mut right = orig.clone();
                right.id = uuid::Uuid::new_v4().to_string();
                right.display.from = *at_ms;
                right.trim.from = orig.trim.from + left_dur;
                project.clips.push(right);
            }
        }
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
