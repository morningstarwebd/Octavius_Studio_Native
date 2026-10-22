//! Reducer — TS-EXACT port of `engine-core.ts` reducer branches.
//!
//! TS source: `video-editor/src/features/editor/engine/engine-core.ts`
//! reducer switch. Semantics preserved:
//! - Time = `display{from,to}` + `trim{from,to}` (absolute, NOT deltas).
//! - `ADD_CLIP` requires an existing track, appends the clip id, defaults
//!   missing `appliedEffects`, and extends the root sequence duration.
//! - `ADD_TRACK` requires the root sequence and appends the track id.
//! - `REMOVE_TRACK` deletes exactly `track.clipIds` and the root sequence
//!   membership; it does not perform the broader clip/track cleanup used by
//!   `DELETE_CLIP`.
//! - Linking = shared `linkGroupId`; `LINK_CLIPS` requires at least two ids.
//! - `MOVE_CLIP` moves only the named clip and validates compatible target
//!   track groups; it does not shift linked siblings or clamp negatives.
//! - `SPLIT_CLIP` splits the whole linked group at the same point, creates
//!   left/right group ids for multi-clip groups, computes trim linearly,
//!   renames `(1)`/`(2)`, partitions clip-local keyframes, appends halves to
//!   the source track, and selects all halves.
//! - `CLONE_CLIP`/`CLONE_CLIP_TO_NEW_LANE` create type-numbered lanes,
//!   `(copy)` clips, cloned keyframes, and clone selection.
//! - `MERGE_CLIPS` requires two adjacent same-track/same-type clips and
//!   builds the TS compound clip; `CLEAR_ALL` resets the TS project fields.
//! - `APPLY_EFFECT` duplicate ids are no-ops; effect `effectIds` are not
//!   maintained by effect commands.
//! - `APPLY_TRANSITION` validates clips/track/duplicate/overlap, infers
//!   explicit placement, clamps duration, generates id/handles/telemetry.
//! - `REMOVE_TRANSITION` also clears outgoing `details.transition`.
//! - Playhead writes use `clampPlayheadToContent`; zoom/scroll/marks/canvas/
//!   label/layout/grading preserve TS guards, bounds, and null semantics.
//! - `SET_SELECTION`/playhead-only changes never touch history (the store
//!   skips them; see `history.rs` + `is_undoable()`).
//! - Volume/opacity canonical locations (details.volume % / transform.opacity).
//!
//! NOTE: destructured payload bindings keep TS camelCase (`trackId`, `newStart`)
//! for wire parity (non_snake_case allowed at file scope for this reason only).

#![allow(non_snake_case)]

use crate::commands::{EditorCommand, PartialTimeRange, TransformPatch, TrimEdge, TrimRecovery};
use crate::model::{
    Clip, ClipType, CropSize, Position, Project, TimeRange, Track, TrackGroup, TrackType,
    Transition, TransitionAlignment, TransitionEasing, TransitionHandles, TransitionPlacement,
    UploadedFile,
};
use serde_json::{Map, Value};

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
use std::collections::{HashMap, HashSet};

/// TS `clampPlayheadToContent` (engine-core.ts:654) — the single playhead
/// clamp authority. N5 transport reuses this; do not duplicate the rule.
pub fn clamp_playhead_to_content(project: &Project, time_ms: f64) -> f64 {
    let seq_duration = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| s.duration)
        .unwrap_or(10_000.0);
    let mut natural_end: f64 = 0.0;
    let mut has_clips = false;
    for clip in project.clips.values() {
        has_clips = true;
        natural_end = natural_end.max(clip.display.to);
    }
    if !has_clips || natural_end == 0.0 {
        return time_ms.max(0.0);
    }
    time_ms.max(0.0).min(seq_duration.min(natural_end))
}

/// Applies one command. Returns true if state changed.
pub fn reduce(project: &mut Project, cmd: EditorCommand) -> bool {
    match cmd {
        EditorCommand::LoadProject(_) => false, // full replace handled by loader
        EditorCommand::AddTrack { track } => {
            let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) else {
                return false;
            };
            seq.track_ids.push(track.id.clone());
            project.tracks.insert(track.id.clone(), track);
            true
        }
        EditorCommand::RemoveTrack { trackId } => {
            let Some(track) = project.tracks.remove(&trackId) else {
                return false;
            };
            for cid in track.clip_ids {
                project.clips.remove(&cid);
            }
            if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                seq.track_ids.retain(|t| t != &trackId);
            }
            true
        }
        EditorCommand::UpdateTrack {
            trackId,
            locked,
            muted,
            hidden,
            name,
            order,
            pairedTrackId,
        } => {
            if let Some(t) = project.tracks.get_mut(&trackId) {
                if let Some(v) = locked {
                    t.locked = v;
                }
                if let Some(v) = muted {
                    t.muted = v;
                }
                if let Some(v) = hidden {
                    t.hidden = v;
                }
                if let Some(v) = name {
                    t.name = v;
                }
                if let Some(v) = order {
                    t.order = v;
                }
                if let Some(v) = pairedTrackId {
                    t.paired_track_id = Some(v);
                }
                true
            } else {
                false
            }
        }
        EditorCommand::InsertTrackAbove { sourceTrackId } => {
            insert_track_at(project, &sourceTrackId, -1)
        }
        EditorCommand::InsertTrackBelow { sourceTrackId } => {
            insert_track_at(project, &sourceTrackId, 1)
        }
        EditorCommand::CloneClipToNewLane { clipId, position } => {
            clone_clip_to_new_lane(project, &clipId, &position)
        }
        EditorCommand::AddClip { clip, trackId } => {
            let tid = trackId.unwrap_or_else(|| clip.track_id.clone());
            let mut clip = clip;
            if clip.applied_effects.is_empty() && clip.details.get("appliedEffects").is_none() {
                clip.applied_effects = Vec::new();
            }
            clip.track_id = tid.clone();
            let id = clip.id.clone();
            let clip_end = {
                let Some(track) = project.tracks.get_mut(&tid) else {
                    return false;
                };
                track.clip_ids.push(id.clone());
                clip.display.to
            };
            if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                seq.duration = seq.duration.max(clip_end);
            }
            project.clips.insert(id, clip);
            true
        }
        EditorCommand::DeleteClip { clipIds } => delete_clips_linked(project, clipIds),
        EditorCommand::ClearAll => {
            project.clips.clear();
            project.tracks.clear();
            project.sequences.clear();
            project.transitions.clear();
            // §1 #10 unification: TS clears the dead `markers` map while Rust
            // cleared only the live `timeline_markers` array. Clear BOTH so no
            // stale marker survives a clear-all on either side.
            project.timeline_markers.clear();
            project.markers.clear();
            project.ui.selection.clear();
            project.ui.playhead_time = 0.0;
            project.ui.is_playing = false;
            true
        }
        EditorCommand::SplitClip {
            clipId,
            splitTimeMs,
        } => split_clip(project, &clipId, splitTimeMs),
        EditorCommand::CloneClip { clipId } => clone_clip(project, &clipId),
        EditorCommand::LinkClips { clipIds } => {
            if clipIds.len() < 2 {
                return false;
            }
            let group = format!("link-{}", uuid::Uuid::new_v4());
            for id in &clipIds {
                if let Some(c) = project.clips.get_mut(id) {
                    c.link_group_id = Some(group.clone());
                }
            }
            true
        }
        EditorCommand::UnlinkClips { clipIds } => {
            for id in &clipIds {
                if let Some(c) = project.clips.get_mut(id) {
                    c.link_group_id = None;
                }
            }
            true
        }
        EditorCommand::MergeClips { clipIds } => merge_clips(project, clipIds),
        EditorCommand::UnmergeClip { clipId } => unmerge_clip(project, &clipId),
        EditorCommand::MoveClip {
            clipId,
            newStart,
            newTrackId,
        } => move_clip(project, &clipId, newStart, newTrackId.as_deref()),
        EditorCommand::UpdateClip {
            clipId,
            details,
            transform,
            display,
            trim,
            name,
            appliedEffects,
        } => update_clip(
            project,
            &clipId,
            details.as_ref(),
            transform.as_ref(),
            display.as_ref(),
            trim.as_ref(),
            name.as_deref(),
            appliedEffects.as_ref(),
        ),
        // TS TRIM_CLIP: absolute display (+optional trim) replace.
        EditorCommand::TrimClip {
            clipId,
            display,
            trim,
        } => {
            let Some(c) = project.clips.get_mut(&clipId) else {
                return false;
            };
            c.display = display;
            if let Some(t) = trim {
                c.trim = t;
            }
            true
        }
        EditorCommand::TrimClipEdge {
            clipId,
            edge,
            newTrim,
            ripple,
            recovery,
        } => {
            let (next_clips, next_transitions, removed) =
                compute_trim_edge(project, &clipId, edge, newTrim, ripple, recovery);
            if next_clips.is_empty() && removed.is_empty() {
                return false;
            }
            for (id, c) in next_clips {
                project.clips.insert(id, c);
            }
            for (id, t) in next_transitions {
                project.transitions.insert(id, t);
            }
            for id in removed {
                project.transitions.remove(&id);
            }
            true
        }
        EditorCommand::ApplyEffect { clipId, effect } => {
            let Some(c) = project.clips.get_mut(&clipId) else {
                return false;
            };
            if c.applied_effects.iter().any(|e| e.id == effect.id) {
                return false;
            }
            c.applied_effects.push(effect);
            true
        }
        EditorCommand::RemoveEffect { clipId, effectId } => {
            let Some(c) = project.clips.get_mut(&clipId) else {
                return false;
            };
            c.applied_effects.retain(|e| e.id != effectId);
            true
        }
        EditorCommand::UpdateEffect {
            clipId,
            effectId,
            params,
        } => {
            if let Some(c) = project.clips.get_mut(&clipId) {
                if let Some(e) = c.applied_effects.iter_mut().find(|e| e.id == effectId) {
                    e.params = deep_merge_value(&e.params, &params);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        }
        EditorCommand::ToggleEffect {
            clipId,
            effectId,
            enabled,
        } => {
            if let Some(c) = project.clips.get_mut(&clipId) {
                if let Some(e) = c.applied_effects.iter_mut().find(|e| e.id == effectId) {
                    e.enabled = enabled;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        }
        EditorCommand::ApplyTransition {
            outgoingClipId,
            incomingClipId,
            kind,
            durationMs,
            transitionId,
            alignment,
            easing,
            params,
            reverse,
            placement,
        } => apply_transition(
            project,
            &outgoingClipId,
            incomingClipId.as_deref(),
            &kind,
            durationMs,
            transitionId.as_deref(),
            alignment,
            easing,
            params.as_ref(),
            reverse,
            placement,
        ),
        EditorCommand::RemoveTransition { transitionId } => {
            let Some(transition) = project.transitions.remove(&transitionId) else {
                return false;
            };
            if let Some(outgoing) = project.clips.get_mut(&transition.outgoing_clip_id) {
                if outgoing.details.get("transition").is_some() {
                    if !outgoing.details.is_object() {
                        outgoing.details = Value::Object(Map::new());
                    }
                    if let Some(obj) = outgoing.details.as_object_mut() {
                        obj.remove("transition");
                    }
                }
            }
            true
        }
        EditorCommand::UpdateTransition {
            transitionId,
            changes,
        } => {
            let Some(existing) = project.transitions.get(&transitionId).cloned() else {
                return false;
            };
            let merged = shallow_merge_value(
                &serde_json::to_value(&existing).unwrap_or(Value::Null),
                &changes,
            );
            let Ok(mut next) = serde_json::from_value::<Transition>(merged) else {
                return false;
            };
            // TS `UPDATE_TRANSITION` clamp parity (engine-core.ts:2396-2416):
            // a duration change must survive the SAME handle clamp and the
            // SAME minimum as `APPLY_TRANSITION`. Without this, resize/drag/
            // AI paths store `durationMs: 0` (or float dust, or more than the
            // handles allow) verbatim, and the native evaluator then reports
            // an unplayable zero-duration transition with zero handles —
            // present on the timeline, never rendered. TS rejects the whole
            // command in that case; so does this branch.
            if changes.get("durationMs").is_some_and(Value::is_number) {
                let Some(outgoing) = project.clips.get(existing.outgoing_clip_id.as_str()) else {
                    return false;
                };
                let incoming = existing
                    .incoming_clip_id
                    .as_deref()
                    .and_then(|id| project.clips.get(id));
                let left = available_outgoing_handle(outgoing);
                let right = incoming.map(available_incoming_handle).unwrap_or(0.0);
                let clip_duration = outgoing.display.to - outgoing.display.from;
                let requested = changes
                    .get("durationMs")
                    .and_then(Value::as_f64)
                    .unwrap_or(existing.duration_ms);
                // Clamp with the STORED placement (TS uses
                // `existing.placement`) and the RESULTING alignment
                // (`changes.alignment ?? existing.alignment`).
                let effective = clamp_transition_duration(
                    requested,
                    existing.placement,
                    next.alignment,
                    left,
                    right,
                    clip_duration,
                );
                if effective < MIN_TRANSITION_DURATION_MS {
                    return false;
                }
                next.duration_ms = effective;
                next.handles = TransitionHandles {
                    left_available_ms: left,
                    right_available_ms: right,
                    warning: requested > effective,
                };
            }
            if let Some(t) = project.transitions.get_mut(&transitionId) {
                *t = next;
                true
            } else {
                false
            }
        }
        EditorCommand::SetSelection { clipIds } => {
            project.ui.selection = clipIds;
            true
        }
        EditorCommand::SetPlayhead { timeMs } => {
            project.ui.playhead_time = clamp_playhead_to_content(project, timeMs);
            true
        }
        EditorCommand::SetPlaying { playing } => {
            project.ui.is_playing = playing;
            true
        }
        EditorCommand::SetPlaybackRate { rate } => {
            project.ui.playback_rate = rate.max(0.1).min(4.0);
            true
        }
        EditorCommand::SetMarkIn { timeMs } => {
            project.ui.mark_in = timeMs.map(|t| t.max(0.0));
            true
        }
        EditorCommand::SetMarkOut { timeMs } => {
            project.ui.mark_out = timeMs.map(|t| t.max(0.0));
            true
        }
        EditorCommand::ClearMarks => {
            project.ui.mark_in = None;
            project.ui.mark_out = None;
            true
        }
        EditorCommand::SetZoom { zoom } => {
            project.ui.zoom = zoom.max(0.00005);
            true
        }
        EditorCommand::SetScroll { scrollX, scrollY } => {
            if let Some(x) = scrollX {
                project.ui.scroll_x = x;
            }
            if let Some(y) = scrollY {
                project.ui.scroll_y = y;
            }
            true
        }
        EditorCommand::SetTool { tool } => {
            project.ui.active_tool = tool;
            true
        }
        EditorCommand::SetCanvas { width, height } => {
            let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) else {
                return false;
            };
            seq.canvas.width = width;
            seq.canvas.height = height;
            true
        }
        EditorCommand::SetFps { fps } => {
            if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                seq.fps = fps;
            }
            true
        }
        EditorCommand::SetClipLabel { clipId, label } => {
            let Some(c) = project.clips.get_mut(&clipId) else {
                return false;
            };
            c.label = label.filter(|s| !s.is_empty());
            true
        }
        EditorCommand::SetLayout(patch) => {
            apply_layout_patch(project, &patch);
            true
        }
        EditorCommand::SetGlobalGrading { enabled, params } => {
            if let Some(v) = enabled {
                project.global_grading.enabled = v;
            }
            if let Some(p) = params {
                if !p.is_null() {
                    project.global_grading.params =
                        deep_merge_value(&project.global_grading.params, &p);
                }
            }
            true
        }
        EditorCommand::SetRotoscopePanelOpen { open } => {
            project.ui.rotoscope_panel_open = open;
            true
        }
        EditorCommand::SetRotoscopePanelPosition { x, y } => {
            project.ui.rotoscope_panel_position = Some(Position { x, y });
            true
        }
        EditorCommand::SetTextBehindRotoscope { enabled } => {
            project.ui.send_text_behind_rotoscope_subject = enabled;
            true
        }
        EditorCommand::SetClipRotoscopeFlags {
            clipId,
            isRotoscopeSubject,
            rotoscopeSourceTrackId,
            rotoscopeMatteSetId,
            rotoscopeMatteVersion,
            rotoscopeMatteQuality,
        } => {
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            if let Some(v) = isRotoscopeSubject {
                clip.is_rotoscope_subject = v.as_bool().unwrap_or(false);
            }
            if let Some(v) = rotoscopeSourceTrackId {
                clip.rotoscope_source_track_id = v.as_str().map(|s| s.to_string());
            }
            if let Some(v) = rotoscopeMatteSetId {
                clip.rotoscope_matte_set_id = v.as_str().map(|s| s.to_string());
            }
            if let Some(v) = rotoscopeMatteVersion {
                clip.rotoscope_matte_version = v.as_u64();
            }
            if let Some(v) = rotoscopeMatteQuality {
                clip.rotoscope_matte_quality = v.as_str().map(|s| s.to_string());
            }
            true
        }
        EditorCommand::SetAudioGraphPanelOpen { open } => {
            project.ui.audio_graph_panel_open = open;
            true
        }
        EditorCommand::SetAudioGraphPanelPosition { x, y } => {
            project.ui.audio_graph_panel_position = Some(Position { x, y });
            true
        }
        EditorCommand::SetCropTarget { target } => {
            project.ui.crop_target = target;
            true
        }
        EditorCommand::SetCropArea { area } => {
            project.ui.crop_area = area;
            true
        }
        EditorCommand::SetCropSrc { src } => {
            project.ui.crop_src = src;
            true
        }
        EditorCommand::SetCropElement { element } => {
            project.ui.crop_element = element;
            true
        }
        EditorCommand::SetCropState {
            fileLoading,
            step,
            scale,
            size,
        } => {
            if let Some(v) = fileLoading {
                project.ui.crop_file_loading = v;
            }
            if let Some(v) = step {
                project.ui.crop_step = v;
            }
            if let Some(v) = scale {
                project.ui.crop_scale = v;
            }
            if let Some(v) = size {
                project.ui.crop_size = v;
            }
            true
        }
        EditorCommand::ClearCrop => {
            project.ui.crop_target = None;
            project.ui.crop_area = [0.0, 0.0, 0.0, 0.0];
            project.ui.crop_src = String::new();
            project.ui.crop_element = None;
            project.ui.crop_file_loading = false;
            project.ui.crop_step = 0;
            project.ui.crop_scale = 1.0;
            project.ui.crop_size = CropSize {
                width: 0,
                height: 0,
            };
            true
        }
        EditorCommand::SetExportState {
            projectId,
            exporting,
            exportType,
            exportProgress,
            exportOutput,
            displayProgressModal,
            exportStage,
            exportDetail,
            exportElapsedMs,
            exportEstimatedMs,
            exportTotalFrames,
            exportCurrentFrame,
        } => {
            if let Some(v) = projectId {
                project.ui.project_id = v;
            }
            if let Some(v) = exporting {
                project.ui.exporting = v;
            }
            if let Some(v) = exportType {
                project.ui.export_type = v;
            }
            if let Some(v) = exportProgress {
                project.ui.export_progress = v;
            }
            if let Some(v) = exportOutput {
                project.ui.export_output = if v.is_null() { None } else { Some(v) };
            }
            if let Some(v) = displayProgressModal {
                project.ui.display_progress_modal = v;
            }
            if let Some(v) = exportStage {
                project.ui.export_stage = v;
            }
            if let Some(v) = exportDetail {
                project.ui.export_detail = v;
            }
            if let Some(v) = exportElapsedMs {
                project.ui.export_elapsed_ms = v as u64;
            }
            if let Some(v) = exportEstimatedMs {
                project.ui.export_estimated_ms = v as u64;
            }
            if let Some(v) = exportTotalFrames {
                project.ui.export_total_frames = v as u64;
            }
            if let Some(v) = exportCurrentFrame {
                project.ui.export_current_frame = v as u64;
            }
            true
        }
        EditorCommand::SetFolderState {
            valueFolder,
            folderVideos,
        } => {
            if let Some(v) = valueFolder {
                project.ui.value_folder = v;
            }
            if let Some(v) = folderVideos {
                project.ui.folder_videos = v;
            }
            true
        }
        EditorCommand::AddUpload { upload } => {
            project.uploads.insert(0, upload);
            true
        }
        EditorCommand::UpdateUpload { id, patch } => {
            if let Some(u) = project.uploads.iter_mut().find(|u| u.id == id) {
                let merged =
                    shallow_merge_value(&serde_json::to_value(&*u).unwrap_or(Value::Null), &patch);
                if let Ok(next) = serde_json::from_value::<UploadedFile>(merged) {
                    *u = next;
                }
            }
            true
        }
        EditorCommand::RemoveUpload { id } => {
            let before = project.uploads.len();
            project.uploads.retain(|u| u.id != id);
            before != project.uploads.len()
        }
        EditorCommand::ClearUploads => {
            project.uploads.clear();
            project.folders.clear();
            project.media_assets.clear();
            true
        }
        EditorCommand::AddFolder { folder } => {
            project.folders.push(folder);
            true
        }
        EditorCommand::RemoveFolder { id } => {
            project.folders.retain(|f| f.id != id);
            for u in project.uploads.iter_mut() {
                if u.folder_id.as_deref() == Some(id.as_str()) {
                    u.folder_id = None;
                }
            }
            true
        }
        EditorCommand::RenameFolder { id, name } => {
            if let Some(f) = project.folders.iter_mut().find(|f| f.id == id) {
                f.name = name;
            }
            true
        }
        EditorCommand::MoveFileToFolder { fileId, folderId } => {
            if let Some(u) = project.uploads.iter_mut().find(|u| u.id == fileId) {
                u.folder_id = folderId;
            }
            true
        }
        EditorCommand::AddMediaAsset { asset } => {
            // Idempotent by id: the same import arrives twice by design — the
            // native command registers the asset in the authoritative store,
            // then the webview mirrors the identical row back through
            // `octavius_dispatch` so the TS store can show it. Blindly
            // prepending produced two entries per import. Replace-in-place
            // keeps the newest-first ordering for a genuinely new asset while
            // making a re-registration a no-op instead of a duplicate.
            project
                .media_assets
                .retain(|existing| existing.id != asset.id);
            project.media_assets.insert(0, asset);
            true
        }
        EditorCommand::SetUploadModal { show } => {
            project.show_upload_modal = show;
            true
        }
        EditorCommand::SetFonts { fonts } => {
            project.fonts = fonts;
            true
        }
        EditorCommand::SetKeyframeTrack {
            clipId,
            property,
            track,
        } => {
            let clip_entry = project
                .keyframes_by_clip
                .entry(clipId)
                .or_insert(Value::Object(Map::new()));
            if !clip_entry.is_object() {
                *clip_entry = Value::Object(Map::new());
            }
            if let Some(obj) = clip_entry.as_object_mut() {
                obj.insert(property, track);
            }
            true
        }
        EditorCommand::RemoveKeyframeTrack { clipId, property } => {
            if let Some(entry) = project.keyframes_by_clip.get_mut(&clipId) {
                if let Some(obj) = entry.as_object_mut() {
                    obj.remove(&property);
                    return true;
                }
            }
            false
        }
        EditorCommand::ClearKeyframesForClip { clipId } => {
            project.keyframes_by_clip.remove(&clipId).is_some()
        }
        EditorCommand::SetBackground { background } => {
            project.background = background;
            true
        }
        EditorCommand::SetViewTimeline { visible } => {
            project.view_timeline = visible;
            true
        }
        EditorCommand::AddMarker { marker } => {
            project.timeline_markers.push(marker);
            true
        }
        EditorCommand::RemoveMarker { id } => {
            let before = project.timeline_markers.len();
            project.timeline_markers.retain(|m| m.id != id);
            before != project.timeline_markers.len()
        }
        EditorCommand::UpdateMarker { id, updates } => {
            if let Some(m) = project.timeline_markers.iter_mut().find(|m| m.id == id) {
                if let (Some(current), Some(patch)) = (
                    serde_json::to_value(&*m)
                        .ok()
                        .and_then(|v| v.as_object().cloned()),
                    updates.as_object().cloned(),
                ) {
                    let mut next = current;
                    for (k, v) in patch {
                        next.insert(k, v);
                    }
                    if let Ok(updated) = serde_json::from_value(Value::Object(next)) {
                        *m = updated;
                    }
                }
            }
            true
        }
        EditorCommand::MoveMarker { id, timeMs } => {
            if let Some(m) = project.timeline_markers.iter_mut().find(|m| m.id == id) {
                m.time_ms = timeMs;
            }
            true
        }
        EditorCommand::ClearMarkers => {
            project.timeline_markers.clear();
            true
        }
        EditorCommand::ApplySegmentCache {
            clipIds,
            cacheId,
            compositionHash,
        } => {
            for clip_id in clipIds {
                if let Some(c) = project.clips.get_mut(&clip_id) {
                    set_clip_detail(c, "previewCacheId", Value::String(cacheId.clone()));
                    set_clip_detail(c, "segmentHash", Value::String(compositionHash.clone()));
                }
            }
            true
        }
        EditorCommand::InvalidateSegmentCache { clipIds } => {
            for clip_id in clipIds {
                if let Some(c) = project.clips.get_mut(&clip_id) {
                    set_clip_detail(c, "previewCacheId", Value::Null);
                    set_clip_detail(c, "segmentHash", Value::Null);
                }
            }
            true
        }
        EditorCommand::SetGuides {
            visible,
            composition,
            aspectRatio,
            safeZone,
            customOverlay,
        } => {
            let mut next = project.ui.guides.as_object().cloned().unwrap_or_default();
            if let Some(v) = visible {
                next.insert("visible".into(), Value::Bool(v));
            }
            merge_partial_object(&mut next, "composition", composition);
            merge_partial_object(&mut next, "aspectRatio", aspectRatio);
            if let Some(safe) = safeZone {
                let mut current_safe = next
                    .get("safeZone")
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                for (k, v) in safe.as_object().cloned().unwrap_or_default() {
                    if k != "visibleKinds" {
                        current_safe.insert(k, v);
                    } else {
                        let mut kinds = current_safe
                            .get("visibleKinds")
                            .and_then(Value::as_object)
                            .cloned()
                            .unwrap_or_default();
                        for (kk, vv) in v.as_object().cloned().unwrap_or_default() {
                            kinds.insert(kk, vv);
                        }
                        current_safe.insert("visibleKinds".into(), Value::Object(kinds));
                    }
                }
                next.insert("safeZone".into(), Value::Object(current_safe));
            }
            merge_partial_object(&mut next, "customOverlay", customOverlay);
            project.ui.guides = Value::Object(next);
            true
        }
        EditorCommand::RippleDelete {
            regions,
            scope,
            preserveLinkedSync,
        } => crate::ripple_delete::apply_ripple_delete(
            project,
            crate::ripple_delete::RippleOperation {
                regions,
                scope,
                preserve_linked_sync: preserveLinkedSync,
            },
        ),
        // -------------------------------------------------------------------
        // §10.1 MISSING WIRE COMMANDS (2026-09-18)
        // -------------------------------------------------------------------
        //
        // Store-local commands: their buffers live on `Store`, not in project
        // state (TS keeps `clip-clipboard.ts` module-level and the effect
        // clipboard in a hook), so the reducer cannot own them. `Store::dispatch`
        // intercepts these before the history path; the arms exist only so the
        // match stays exhaustive and so a direct `reduce()` call is a safe no-op.
        EditorCommand::CopySelection { .. }
        | EditorCommand::PasteAtPlayhead { .. }
        | EditorCommand::CutSelection { .. }
        | EditorCommand::EffectCopy { .. }
        | EditorCommand::EffectCopyAll { .. }
        | EditorCommand::EffectPaste { .. } => false,
        EditorCommand::KeyframeAdd {
            clipId,
            property,
            timeMs,
            value,
            interpolation,
            keyframeId,
        } => {
            if !project.clips.contains_key(&clipId) {
                return false;
            }
            let track = read_keyframe_track(project, &clipId, &property);
            let mut next = crate::keyframes::add_keyframe(
                track,
                timeMs,
                value,
                interpolation.as_deref().unwrap_or("linear"),
            );
            // Deterministic-id override: TS generates the id internally, but the
            // native editor needs addressable keys for follow-up edits + tests.
            if let Some(id) = keyframeId {
                if let Some(k) = next.keyframes.iter_mut().find(|k| k.time == timeMs) {
                    k.id = id;
                }
            }
            write_keyframe_track(project, &clipId, &property, &next);
            true
        }
        EditorCommand::KeyframeUpdate {
            clipId,
            property,
            keyframeId,
            value,
            interpolation,
        } => {
            if !project.clips.contains_key(&clipId) || (value.is_none() && interpolation.is_none())
            {
                return false;
            }
            let track = read_keyframe_track(project, &clipId, &property);
            if !track.keyframes.iter().any(|k| k.id == keyframeId) {
                return false;
            }
            let mut next = track;
            if let Some(v) = value {
                next = crate::keyframes::update_keyframe_value(next, &keyframeId, v);
            }
            if let Some(i) = interpolation {
                next = crate::keyframes::update_interpolation(next, &keyframeId, &i);
            }
            write_keyframe_track(project, &clipId, &property, &next);
            true
        }
        EditorCommand::KeyframeRemove {
            clipId,
            property,
            keyframeId,
        } => {
            if !project.clips.contains_key(&clipId) {
                return false;
            }
            let track = read_keyframe_track(project, &clipId, &property);
            if !track.keyframes.iter().any(|k| k.id == keyframeId) {
                return false;
            }
            let next = crate::keyframes::remove_keyframe(track, &keyframeId);
            write_keyframe_track(project, &clipId, &property, &next);
            true
        }
        EditorCommand::KeyframeMove {
            clipId,
            property,
            keyframeId,
            timeMs,
        } => {
            if !project.clips.contains_key(&clipId) {
                return false;
            }
            let track = read_keyframe_track(project, &clipId, &property);
            if !track.keyframes.iter().any(|k| k.id == keyframeId) {
                return false;
            }
            let next = crate::keyframes::move_keyframe(track, &keyframeId, timeMs);
            write_keyframe_track(project, &clipId, &property, &next);
            true
        }
        EditorCommand::MaskAdd {
            clipId,
            mask,
            effectId,
        } => {
            let Some((elem_w, elem_h)) = mask_element_size(project, &clipId) else {
                return false;
            };
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            match effectId {
                Some(eid) => match clip.applied_effects.iter_mut().find(|e| e.id == eid) {
                    Some(effect) => crate::masks::mask_bag_add(
                        &mut effect.params,
                        "effectMasks",
                        &mask,
                        elem_w,
                        elem_h,
                    ),
                    None => false,
                },
                None => {
                    if !clip.details.is_object() {
                        clip.details = Value::Object(Map::new());
                    }
                    crate::masks::mask_bag_add(&mut clip.details, "masks", &mask, elem_w, elem_h)
                }
            }
        }
        EditorCommand::MaskUpdate {
            clipId,
            maskId,
            mask,
            effectId,
        } => {
            let Some((elem_w, elem_h)) = mask_element_size(project, &clipId) else {
                return false;
            };
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            match effectId {
                Some(eid) => match clip.applied_effects.iter_mut().find(|e| e.id == eid) {
                    Some(effect) => crate::masks::mask_bag_update(
                        &mut effect.params,
                        "effectMasks",
                        &maskId,
                        &mask,
                        elem_w,
                        elem_h,
                    ),
                    None => false,
                },
                None => {
                    if !clip.details.is_object() {
                        clip.details = Value::Object(Map::new());
                    }
                    crate::masks::mask_bag_update(
                        &mut clip.details,
                        "masks",
                        &maskId,
                        &mask,
                        elem_w,
                        elem_h,
                    )
                }
            }
        }
        EditorCommand::MaskRemove {
            clipId,
            maskId,
            effectId,
        } => {
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            match effectId {
                Some(eid) => match clip.applied_effects.iter_mut().find(|e| e.id == eid) {
                    Some(effect) => {
                        crate::masks::mask_bag_remove(&mut effect.params, "effectMasks", &maskId)
                    }
                    None => false,
                },
                None => crate::masks::mask_bag_remove(&mut clip.details, "masks", &maskId),
            }
        }
        EditorCommand::ShapeAdd { clip, trackId } => {
            // Guard: this path exists precisely so the rectangle tool emits a
            // REAL Shape clip; anything else must go through ADD_CLIP.
            if clip.clip_type != crate::model::ClipType::Shape {
                return false;
            }
            let tid = trackId.clone().unwrap_or_else(|| clip.track_id.clone());
            let Some(track) = project.tracks.get_mut(&tid) else {
                return false;
            };
            let mut shape = clip;
            shape.track_id = tid.clone();
            // Ensure the fields `render_shape` reads are present, so a shape
            // created from a sparse payload still paints.
            if !shape.details.is_object() {
                shape.details = Value::Object(Map::new());
            }
            if let Some(obj) = shape.details.as_object_mut() {
                obj.entry("backgroundColor".to_string())
                    .or_insert_with(|| Value::String("#808080".into()));
                obj.entry("borderRadius".to_string())
                    .or_insert_with(|| Value::from(0.0));
                obj.entry("width".to_string())
                    .or_insert_with(|| Value::from(100.0));
                obj.entry("height".to_string())
                    .or_insert_with(|| Value::from(100.0));
            }
            let id = shape.id.clone();
            project.clips.insert(id.clone(), shape);
            track.clip_ids.push(id);
            true
        }
        EditorCommand::Undo | EditorCommand::Redo => false, // history.rs owns these
    }
}

/// Read the clip-local keyframe track for `property` (`keyframes_by_clip`).
/// Missing / malformed entries yield a fresh track seeded with the property
/// default, so an edit on an un-keyframed property still creates a real track.
fn read_keyframe_track(
    project: &Project,
    clip_id: &str,
    property: &str,
) -> crate::keyframes::KeyframeTrack {
    project
        .keyframes_by_clip
        .get(clip_id)
        .and_then(|entry| entry.get(property))
        .and_then(|v| crate::keyframes::KeyframeTrack::from_json(property, v))
        .unwrap_or_else(|| {
            crate::keyframes::KeyframeTrack::new(
                property,
                crate::keyframes::property_default(property),
            )
        })
}

/// Write a clip-local keyframe track back into `keyframes_by_clip[clip][prop]`.
fn write_keyframe_track(
    project: &mut Project,
    clip_id: &str,
    property: &str,
    track: &crate::keyframes::KeyframeTrack,
) {
    let entry = project
        .keyframes_by_clip
        .entry(clip_id.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    if let Some(obj) = entry.as_object_mut() {
        obj.insert(property.to_string(), track.to_json());
    }
}

/// Element box for mask canonicalization: the clip's own `details.width/height`
/// when it paints a box (shape/text), else the root sequence canvas.
/// Returns `None` when the clip does not exist.
fn mask_element_size(project: &Project, clip_id: &str) -> Option<(f64, f64)> {
    let clip = project.clips.get(clip_id)?;
    let w = clip.details.get("width").and_then(Value::as_f64);
    let h = clip.details.get("height").and_then(Value::as_f64);
    if let (Some(w), Some(h)) = (w, h) {
        if w > 0.0 && h > 0.0 {
            return Some((w, h));
        }
    }
    let canvas = project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| s.canvas)
        .unwrap_or_default();
    Some((canvas.width as f64, canvas.height as f64))
}

/// TS rule: only SET_EXPORT_STATE, SET_SELECTION and SET_PLAYHEAD are explicitly
/// excluded by EngineStore.dispatch before the pre-mutation history push.
/// UNDO/REDO never push because the reducer returns the same state reference.
pub fn is_undoable(cmd: &EditorCommand) -> bool {
    !matches!(
        cmd,
        EditorCommand::SetSelection { .. }
            | EditorCommand::SetPlayhead { .. }
            | EditorCommand::SetExportState { .. }
            | EditorCommand::Undo
            | EditorCommand::Redo
    )
}

fn set_clip_detail(clip: &mut Clip, key: &str, value: Value) {
    if !clip.details.is_object() {
        clip.details = Value::Object(Map::new());
    }
    if let Some(obj) = clip.details.as_object_mut() {
        obj.insert(key.to_string(), value);
    }
}

fn merge_partial_object(target: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    let Some(value) = value else { return };
    let mut current = target
        .get(key)
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (k, v) in value.as_object().cloned().unwrap_or_default() {
        current.insert(k, v);
    }
    target.insert(key.to_string(), Value::Object(current));
}

fn shallow_merge_value(target: &Value, source: &Value) -> Value {
    match (target, source) {
        (Value::Object(t), Value::Object(s)) => {
            let mut out = t.clone();
            for (k, v) in s {
                out.insert(k.clone(), v.clone());
            }
            Value::Object(out)
        }
        (_, v) => v.clone(),
    }
}

fn deep_merge_value(target: &Value, source: &Value) -> Value {
    if source.is_array() {
        return source.clone();
    }
    match (target, source) {
        (Value::Object(t), Value::Object(s)) => {
            let mut out = t.clone();
            for (k, v) in s {
                let merged = match out.get(k) {
                    Some(existing) => deep_merge_value(existing, v),
                    None => v.clone(),
                };
                out.insert(k.clone(), merged);
            }
            Value::Object(out)
        }
        (_, v) => v.clone(),
    }
}

fn delete_clips_linked(project: &mut Project, requested: Vec<String>) -> bool {
    let mut doomed = std::collections::HashSet::new();
    for id in &requested {
        for linked in get_linked_clip_ids(project, id) {
            doomed.insert(linked);
        }
    }
    for id in &doomed {
        project.keyframes_by_clip.remove(id);
        remove_clip_everywhere(project, id);
    }
    project.ui.selection.retain(|id| !doomed.contains(id));
    true
}

fn unmerge_clip(project: &mut Project, clip_id: &str) -> bool {
    let Some(src) = project.clips.get(clip_id).cloned() else {
        return false;
    };
    if !src.is_merged || src.merged_clip_data.is_none() || !src.applied_effects.is_empty() {
        return false;
    }
    let Some(track) = project.tracks.get(&src.track_id).cloned() else {
        return false;
    };
    let children = match src.merged_clip_data {
        Some(children) if !children.is_empty() => children,
        _ => return false,
    };

    let mut new_clip_ids: Vec<String> = track
        .clip_ids
        .iter()
        .filter(|id| id.as_str() != clip_id)
        .cloned()
        .collect();
    let first_child = &children[0];
    let insert_idx = new_clip_ids
        .iter()
        .position(|id| {
            project
                .clips
                .get(id)
                .map(|c| c.display.from > first_child.display.from)
                .unwrap_or(false)
        })
        .unwrap_or(new_clip_ids.len());

    project.clips.remove(clip_id);
    for (offset, child) in children.iter().enumerate() {
        project.clips.insert(child.id.clone(), child.clone());
        new_clip_ids.insert(insert_idx + offset, child.id.clone());
    }
    if let Some(t) = project.tracks.get_mut(&src.track_id) {
        t.clip_ids = new_clip_ids;
    }
    project.ui.selection = children.iter().map(|c| c.id.clone()).collect();
    true
}

const MIN_CLIP_MS: f64 = 100.0;

fn is_synthetic_clip(clip: &Clip) -> bool {
    matches!(clip.clip_type, ClipType::Text | ClipType::Caption)
}

fn hard_bounds_ms(clip: &Clip) -> (f64, f64) {
    if is_synthetic_clip(clip) {
        return (f64::NEG_INFINITY, f64::INFINITY);
    }
    let inferred = (clip.trim.to - clip.trim.from) / 1000.0;
    let source = clip.source_duration.unwrap_or(inferred) * 1000.0;
    let end = source.max(clip.trim.to).max(clip.trim.from + MIN_CLIP_MS);
    (0.0, end)
}

fn soft_bounds_ms(clip: &Clip) -> (f64, f64) {
    if is_synthetic_clip(clip) && clip.insertion_out.is_none() {
        return (
            clip.insertion_in.unwrap_or(f64::NEG_INFINITY),
            f64::INFINITY,
        );
    }
    let hi = clip.insertion_out.unwrap_or_else(|| hard_bounds_ms(clip).1);
    let lo = clip.insertion_in.unwrap_or(0.0);
    (lo, hi)
}

fn clamp_trim_value(trim: TimeRange, lo: f64, hi: f64) -> TimeRange {
    let to = trim.to.max(trim.from + MIN_CLIP_MS).min(hi);
    let from = trim.from.max(lo).min(to - MIN_CLIP_MS);
    TimeRange {
        from,
        to: to.max(from + MIN_CLIP_MS),
    }
}

fn clip_playback_rate(clip: &Clip) -> f64 {
    let raw = clip.details.get("playbackRate").and_then(Value::as_f64);
    let value = match raw {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => 1.0,
    };
    value.max(0.0625)
}

/// PREVIEW_FIX Phase 6 — TS `isVisualTransitionTarget` mirror. Video
/// transitions attach to media-backed visual clips (Video/Image) only.
fn is_visual_transition_target(clip_type: &ClipType) -> bool {
    matches!(clip_type, ClipType::Video | ClipType::Image)
}

fn apply_transition(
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

fn available_outgoing_handle(clip: &Clip) -> f64 {
    let rate = clip_playback_rate(clip);
    let source_visible_end = clip.trim.from + (clip.display.to - clip.display.from) * rate;
    (clip.trim.to - source_visible_end).max(0.0) / rate
}

fn available_incoming_handle(clip: &Clip) -> f64 {
    let rate = clip_playback_rate(clip);
    clip.trim.from.max(0.0) / rate
}

fn effective_transition_sources(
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

fn clamp_transition_duration(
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

fn clone_with_time(clip: &Clip, trim: TimeRange, display: TimeRange) -> Clip {
    Clip {
        trim,
        display,
        ..clip.clone()
    }
}

fn compute_trim_edge(
    project: &Project,
    clip_id: &str,
    edge: TrimEdge,
    new_trim: TimeRange,
    ripple: bool,
    recovery: Option<TrimRecovery>,
) -> (
    HashMap<String, Clip>,
    HashMap<String, Transition>,
    Vec<String>,
) {
    let Some(primary) = project.clips.get(clip_id).cloned() else {
        return (HashMap::new(), HashMap::new(), Vec::new());
    };
    let bounds = match recovery {
        Some(TrimRecovery::Full) => hard_bounds_ms(&primary),
        _ => soft_bounds_ms(&primary),
    };
    let anchor_left = matches!(edge, TrimEdge::Right);
    let mut from;
    let mut to;
    if matches!(edge, TrimEdge::Left) {
        from = clamp_trim_value(
            TimeRange {
                from: new_trim.from,
                to: primary.trim.to,
            },
            bounds.0,
            bounds.1,
        )
        .from;
        to = primary.trim.to;
    } else {
        to = clamp_trim_value(
            TimeRange {
                from: primary.trim.from,
                to: new_trim.to,
            },
            bounds.0,
            bounds.1,
        )
        .to;
        from = primary.trim.from;
    }
    let mut new_duration = (to - from).max(MIN_CLIP_MS);
    let new_display = if anchor_left {
        TimeRange {
            from: primary.display.from,
            to: primary.display.from + new_duration,
        }
    } else {
        let max_window = primary.display.to;
        if new_duration > max_window {
            new_duration = max_window.max(MIN_CLIP_MS);
            let re = clamp_trim_value(
                TimeRange {
                    from: to - new_duration,
                    to,
                },
                bounds.0,
                bounds.1,
            );
            from = re.from;
            to = re.to;
            new_duration = to - from;
        }
        TimeRange {
            from: primary.display.to - new_duration,
            to: primary.display.to,
        }
    };

    let mut updated = HashMap::new();
    updated.insert(
        primary.id.clone(),
        clone_with_time(&primary, TimeRange { from, to }, new_display),
    );
    let delta = new_display.to - primary.display.to;

    if let Some(group) = &primary.link_group_id {
        for (id, other) in &project.clips {
            if id == &primary.id || other.link_group_id.as_deref() != Some(group.as_str()) {
                continue;
            }
            let b = match recovery {
                Some(TrimRecovery::Full) => hard_bounds_ms(other),
                _ => soft_bounds_ms(other),
            };
            let (mut ofrom, mut oto);
            if matches!(edge, TrimEdge::Left) {
                ofrom = clamp_trim_value(
                    TimeRange {
                        from: other.trim.from + delta,
                        to: other.trim.to,
                    },
                    b.0,
                    b.1,
                )
                .from;
                oto = other.trim.to;
            } else {
                oto = clamp_trim_value(
                    TimeRange {
                        from: other.trim.from,
                        to: other.trim.to + delta,
                    },
                    b.0,
                    b.1,
                )
                .to;
                ofrom = other.trim.from;
            }
            let mut owin = (oto - ofrom).max(MIN_CLIP_MS);
            let odisplay = if anchor_left {
                TimeRange {
                    from: other.display.from,
                    to: other.display.from + owin,
                }
            } else {
                let max_w = other.display.to;
                if owin > max_w {
                    owin = max_w.max(MIN_CLIP_MS);
                    let re = clamp_trim_value(
                        TimeRange {
                            from: oto - owin,
                            to: oto,
                        },
                        b.0,
                        b.1,
                    );
                    ofrom = re.from;
                    oto = re.to;
                    owin = oto - ofrom;
                }
                TimeRange {
                    from: other.display.to - owin,
                    to: other.display.to,
                }
            };
            updated.insert(
                id.clone(),
                clone_with_time(
                    other,
                    TimeRange {
                        from: ofrom,
                        to: oto,
                    },
                    odisplay,
                ),
            );
        }
    }

    if ripple && delta != 0.0 {
        let anchor = primary.display.to;
        let snapshot: Vec<(String, Clip)> = project
            .clips
            .iter()
            .map(|(id, c)| (id.clone(), c.clone()))
            .collect();
        for (id, other) in snapshot {
            if updated.contains_key(&id) || other.display.from < anchor {
                continue;
            }
            let duration = other.display.to - other.display.from;
            let display_from = (other.display.from + delta).max(0.0);
            let display_to = display_from + duration;
            updated.insert(
                id,
                clone_with_time(
                    &other,
                    other.trim,
                    TimeRange {
                        from: display_from,
                        to: display_to,
                    },
                ),
            );
        }
    }

    let touched: HashSet<String> = updated.keys().cloned().collect();
    let mut updated_transitions = HashMap::new();
    let mut removed = Vec::new();
    for transition in project.transitions.values() {
        let involves = touched.contains(&transition.outgoing_clip_id)
            || transition
                .incoming_clip_id
                .as_ref()
                .is_some_and(|id| touched.contains(id));
        if !involves {
            continue;
        }
        let outgoing = match updated.get(&transition.outgoing_clip_id) {
            Some(c) => Some(c.clone()),
            None => project.clips.get(&transition.outgoing_clip_id).cloned(),
        };
        let Some(outgoing) = outgoing else { continue };
        let incoming = transition
            .incoming_clip_id
            .as_ref()
            .and_then(|id| match updated.get(id) {
                Some(c) => Some(c.clone()),
                None => project.clips.get(id).cloned(),
            });
        let left = available_outgoing_handle(&outgoing);
        let right = incoming
            .as_ref()
            .map(available_incoming_handle)
            .unwrap_or(0.0);
        let clip_duration = outgoing.display.to - outgoing.display.from;
        let clamped = clamp_transition_duration(
            transition.duration_ms,
            transition.placement,
            transition.alignment,
            left,
            right,
            clip_duration,
        );
        if clamped < MIN_CLIP_MS {
            removed.push(transition.id.clone());
        } else if clamped < transition.duration_ms {
            let mut shrunk = transition.clone();
            shrunk.duration_ms = clamped;
            updated_transitions.insert(shrunk.id.clone(), shrunk);
        }
    }
    (updated, updated_transitions, removed)
}

pub fn get_linked_clip_ids(project: &Project, clip_id: &str) -> Vec<String> {
    let Some(clip) = project.clips.get(clip_id) else {
        return vec![clip_id.to_string()];
    };
    match &clip.link_group_id {
        Some(group) => project
            .clips
            .values()
            .filter(|c| c.link_group_id.as_deref() == Some(group.as_str()))
            .map(|c| c.id.clone())
            .collect(),
        None => vec![clip.id.clone()],
    }
}

fn update_clip(
    project: &mut Project,
    clip_id: &str,
    details: Option<&Value>,
    transform: Option<&TransformPatch>,
    display: Option<&PartialTimeRange>,
    trim: Option<&PartialTimeRange>,
    name: Option<&str>,
    applied_effects: Option<&Vec<crate::model::AppliedEffect>>,
) -> bool {
    let Some(c) = project.clips.get_mut(clip_id) else {
        return false;
    };
    if let Some(v) = name {
        c.name = v.to_string();
    }
    if let Some(v) = applied_effects {
        c.applied_effects = v.clone();
    }
    if let Some(d) = display {
        if let Some(from) = d.from {
            c.display.from = from;
        }
        if let Some(to) = d.to {
            c.display.to = to;
        }
    }
    if let Some(t) = trim {
        if let Some(from) = t.from {
            c.trim.from = from;
        }
        if let Some(to) = t.to {
            c.trim.to = to;
        }
    }
    if let Some(t) = transform {
        if let Some(v) = t.x {
            c.transform.x = v;
        }
        if let Some(v) = t.y {
            c.transform.y = v;
        }
        if let Some(v) = t.scale_x {
            c.transform.scale_x = v;
        }
        if let Some(v) = t.scale_y {
            c.transform.scale_y = v;
        }
        if let Some(v) = t.rotate {
            c.transform.rotate = v;
        }
        if let Some(v) = t.opacity {
            c.transform.opacity = v;
        }
        if let Some(v) = t.flip_x {
            c.transform.flip_x = v;
        }
        if let Some(v) = t.flip_y {
            c.transform.flip_y = v;
        }
        if let Some(v) = t.anchor_x {
            c.transform.anchor_x = v;
        }
        if let Some(v) = t.anchor_y {
            c.transform.anchor_y = v;
        }
    }
    if let Some(d) = details {
        c.details = shallow_merge_value(&c.details, d);
        if let Some(obj) = c.details.as_object_mut() {
            obj.remove("appliedEffects");
        }
    }
    true
}

fn remove_clip_everywhere(project: &mut Project, clip_id: &str) -> bool {
    let removed = project.clips.remove(clip_id).is_some();
    if !removed {
        return false;
    }
    for t in project.tracks.values_mut() {
        t.clip_ids.retain(|id| id != clip_id);
    }
    project.ui.selection.retain(|id| id != clip_id);
    // Transitions touching the clip die with it (TS clip-context-menu/delete).
    let dead: Vec<String> = project
        .transitions
        .values()
        .filter(|tr| {
            tr.outgoing_clip_id == clip_id || tr.incoming_clip_id.as_deref() == Some(clip_id)
        })
        .map(|tr| tr.id.clone())
        .collect();
    for id in dead {
        project.transitions.remove(&id);
    }
    refresh_sequence_duration(project);
    true
}

fn refresh_sequence_duration(project: &mut Project) {
    let max_end = project
        .clips
        .values()
        .map(|c| c.display.to)
        .fold(0.0, f64::max);
    let root = project.root_sequence_id.clone();
    if let Some(seq) = project.sequences.get_mut(&root) {
        seq.duration = max_end;
    }
}

fn apply_layout_patch(project: &mut Project, patch: &serde_json::Value) {
    let ui = &mut project.ui;
    if let Some(s) = patch.get("activeMenuItem").and_then(|v| v.as_str()) {
        ui.active_menu_item = Some(s.to_string());
    }
    for (key, slot) in [
        ("showMenuItem", &mut ui.show_menu_item as *mut bool),
        ("showControlItem", &mut ui.show_control_item as *mut bool),
        ("showToolboxItem", &mut ui.show_toolbox_item as *mut bool),
        ("drawerOpen", &mut ui.drawer_open as *mut bool),
        (
            "controItemDrawerOpen",
            &mut ui.contro_item_drawer_open as *mut bool,
        ),
        ("showVideoScopes", &mut ui.show_video_scopes as *mut bool),
    ] {
        if let Some(v) = patch.get(key).and_then(|v| v.as_bool()) {
            unsafe {
                *slot = v;
            }
        }
    }
    if let Some(s) = patch.get("activeToolboxItem").and_then(|v| v.as_str()) {
        ui.active_toolbox_item = Some(s.to_string());
    }
    if let Some(s) = patch.get("floatingControl").and_then(|v| v.as_str()) {
        ui.floating_control = Some(s.to_string());
    }
    if let Some(v) = patch.get("typeControlItem").and_then(|v| v.as_str()) {
        ui.type_control_item = v.to_string();
    }
    if let Some(v) = patch.get("labelControlItem").and_then(|v| v.as_str()) {
        ui.label_control_item = v.to_string();
    }
    if let Some(v) = patch.get("workspace").and_then(|v| v.as_str()) {
        if v == "edit" || v == "color" {
            ui.workspace = v.to_string();
        }
    }
}

fn clip_required_track_group(clip_type: &ClipType) -> TrackGroup {
    match clip_type {
        ClipType::Audio => TrackGroup::Audio,
        ClipType::Text => TrackGroup::Text,
        ClipType::Caption => TrackGroup::Subtitle,
        _ => TrackGroup::Video,
    }
}

fn validate_clip_move_to_track(clip_type: &ClipType, target_group: &TrackGroup) -> bool {
    &clip_required_track_group(clip_type) == target_group
}

fn track_type_prefix(track_type: &TrackType) -> &'static str {
    match track_type {
        TrackType::Video | TrackType::Overlay => "V",
        TrackType::Text => "T",
        TrackType::Caption => "S",
        _ => "A",
    }
}

fn track_number_suffix(name: &str, prefix: &str) -> i64 {
    name.strip_prefix(prefix)
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<i64>()
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

fn max_track_number(project: &Project, prefix: &str) -> i64 {
    project
        .tracks
        .values()
        .map(|t| track_number_suffix(&t.name, prefix))
        .fold(0, i64::max)
}

fn partition_keyframe_value(source: &Value, local_split: f64) -> (Option<Value>, Option<Value>) {
    let Some(obj) = source.as_object() else {
        return (None, None);
    };
    let mut left = Map::new();
    let mut right = Map::new();
    for (prop, track) in obj {
        let Some(track_obj) = track.as_object() else {
            continue;
        };
        let Some(keyframes) = track_obj.get("keyframes").and_then(Value::as_array) else {
            continue;
        };
        let mut left_kfs = Vec::new();
        let mut right_kfs = Vec::new();
        for k in keyframes {
            let Some(t) = k.get("time").and_then(Value::as_f64) else {
                continue;
            };
            if t <= local_split {
                left_kfs.push(k.clone());
            } else {
                let mut moved = k.clone();
                if let Some(o) = moved.as_object_mut() {
                    o.insert("time".to_string(), Value::from(t - local_split));
                }
                right_kfs.push(moved);
            }
        }
        if !left_kfs.is_empty() {
            let mut next = track_obj.clone();
            next.insert("keyframes".to_string(), Value::Array(left_kfs));
            left.insert(prop.clone(), Value::Object(next));
        }
        if !right_kfs.is_empty() {
            let mut next = track_obj.clone();
            next.insert("keyframes".to_string(), Value::Array(right_kfs));
            right.insert(prop.clone(), Value::Object(next));
        }
    }
    (
        if left.is_empty() {
            None
        } else {
            Some(Value::Object(left))
        },
        if right.is_empty() {
            None
        } else {
            Some(Value::Object(right))
        },
    )
}

fn clone_keyframe_value(source: &Value) -> Option<Value> {
    let obj = source.as_object()?;
    let mut copied = Map::new();
    for (prop, track) in obj {
        let Some(track_obj) = track.as_object() else {
            continue;
        };
        let Some(keyframes) = track_obj.get("keyframes").and_then(Value::as_array) else {
            continue;
        };
        let mut next_kfs = Vec::with_capacity(keyframes.len());
        for k in keyframes {
            let mut next = k.clone();
            if let Some(o) = next.as_object_mut() {
                o.insert(
                    "id".to_string(),
                    Value::String(uuid::Uuid::new_v4().to_string()),
                );
            }
            next_kfs.push(next);
        }
        let mut next_track = track_obj.clone();
        next_track.insert("keyframes".to_string(), Value::Array(next_kfs));
        copied.insert(prop.clone(), Value::Object(next_track));
    }
    if copied.is_empty() {
        None
    } else {
        Some(Value::Object(copied))
    }
}

fn clone_keyframes_for_clip(project: &mut Project, source_id: &str, clone_id: &str) {
    let Some(source) = project.keyframes_by_clip.get(source_id).cloned() else {
        return;
    };
    if let Some(copied) = clone_keyframe_value(&source) {
        project
            .keyframes_by_clip
            .insert(clone_id.to_string(), copied);
    }
}

fn insert_track_at(project: &mut Project, source_track_id: &str, delta: i32) -> bool {
    let src = match project.tracks.get(source_track_id) {
        Some(t) => t.clone(),
        None => return false,
    };
    let root = project.root_sequence_id.clone();
    let Some(seq) = project.sequences.get_mut(&root) else {
        return false;
    };
    let source_index = seq.track_ids.iter().position(|id| id == source_track_id);
    let insert_index = if delta < 0 {
        source_index.unwrap_or_else(|| seq.track_ids.len().saturating_sub(1))
    } else {
        source_index.map(|i| i + 1).unwrap_or(0)
    };
    let new_order = src.order + delta;
    let id = uuid::Uuid::new_v4().to_string();
    let track = Track {
        id: id.clone(),
        track_type: src.track_type.clone(),
        group: src.group.clone(),
        name: format!("{}{}", track_type_prefix(&src.track_type), new_order),
        order: new_order,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: Vec::new(),
        paired_track_id: None,
    };
    if insert_index >= seq.track_ids.len() {
        seq.track_ids.push(id.clone());
    } else {
        seq.track_ids.insert(insert_index, id.clone());
    }
    project.tracks.insert(id, track);
    true
}

fn clone_clip_into_lane(project: &mut Project, clip_id: &str, position: &str) -> bool {
    let src = match project.clips.get(clip_id) {
        Some(c) => c.clone(),
        None => return false,
    };
    let source_track = match project.tracks.get(&src.track_id) {
        Some(t) => t.clone(),
        None => return false,
    };
    let root = project.root_sequence_id.clone();
    let prefix = track_type_prefix(&source_track.track_type);
    let next_number = max_track_number(project, prefix) + 1;
    let Some(seq) = project.sequences.get_mut(&root) else {
        return false;
    };
    let source_index = seq.track_ids.iter().position(|id| id == &source_track.id);
    let above = position == "above";
    let insert_index = if above {
        source_index.unwrap_or_else(|| seq.track_ids.len().saturating_sub(1))
    } else {
        source_index.map(|i| i + 1).unwrap_or(0)
    };
    let new_track_id = uuid::Uuid::new_v4().to_string();
    let mut new_track = Track {
        id: new_track_id.clone(),
        track_type: source_track.track_type.clone(),
        group: source_track.group.clone(),
        name: format!("{}{}", prefix, next_number),
        order: if above {
            source_track.order - 1
        } else {
            source_track.order + 1
        },
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: Vec::new(),
        paired_track_id: None,
    };
    let clone_id = uuid::Uuid::new_v4().to_string();
    let cloned = Clip {
        id: clone_id.clone(),
        name: format!("{} (copy)", src.name),
        track_id: new_track_id.clone(),
        display: TimeRange {
            from: src.display.from,
            to: src.display.to,
        },
        ..src
    };
    new_track.clip_ids.push(clone_id.clone());
    if insert_index >= seq.track_ids.len() {
        seq.track_ids.push(new_track_id.clone());
    } else {
        seq.track_ids.insert(insert_index, new_track_id.clone());
    }
    project.tracks.insert(new_track_id, new_track);
    project.clips.insert(clone_id.clone(), cloned);
    clone_keyframes_for_clip(project, clip_id, &clone_id);
    project.ui.selection = vec![clone_id];
    true
}

fn clone_clip_to_new_lane(project: &mut Project, clip_id: &str, position: &str) -> bool {
    clone_clip_into_lane(project, clip_id, position)
}

fn clone_clip(project: &mut Project, clip_id: &str) -> bool {
    clone_clip_into_lane(project, clip_id, "below")
}

fn split_clip(project: &mut Project, clip_id: &str, split_time_ms: f64) -> bool {
    let src = match project.clips.get(clip_id) {
        Some(c) => c.clone(),
        None => return false,
    };
    if split_time_ms <= src.display.from || split_time_ms >= src.display.to {
        return false;
    }
    let group_ids = get_linked_clip_ids(project, clip_id);
    let mut group_clips = Vec::new();
    for id in group_ids {
        if let Some(c) = project.clips.get(&id) {
            if split_time_ms > c.display.from && split_time_ms < c.display.to {
                group_clips.push(c.clone());
            }
        }
    }
    if group_clips.is_empty() {
        return false;
    }
    let is_multi = group_clips.len() > 1;
    let left_group = is_multi.then(|| uuid::Uuid::new_v4().to_string());
    let right_group = is_multi.then(|| uuid::Uuid::new_v4().to_string());
    let mut selection = Vec::new();
    for c in group_clips {
        let Some(original) = project.clips.remove(&c.id) else {
            continue;
        };
        let delta = split_time_ms - original.display.from;
        let first_id = uuid::Uuid::new_v4().to_string();
        let second_id = uuid::Uuid::new_v4().to_string();
        let first = Clip {
            id: first_id.clone(),
            display: TimeRange {
                from: original.display.from,
                to: split_time_ms,
            },
            trim: TimeRange {
                from: original.trim.from,
                to: original.trim.from + delta,
            },
            name: format!("{} (1)", original.name),
            link_group_id: left_group.clone().or(original.link_group_id.clone()),
            ..original.clone()
        };
        let second = Clip {
            id: second_id.clone(),
            display: TimeRange {
                from: split_time_ms,
                to: original.display.to,
            },
            trim: TimeRange {
                from: original.trim.from + delta,
                to: original.trim.to,
            },
            name: format!("{} (2)", original.name),
            link_group_id: right_group.clone().or(original.link_group_id),
            ..original
        };
        project.clips.insert(first_id.clone(), first);
        project.clips.insert(second_id.clone(), second);
        let source_keyframes = project.keyframes_by_clip.remove(&c.id);
        if let Some(source) = source_keyframes {
            let (left, right) = partition_keyframe_value(&source, delta);
            if let Some(v) = left {
                project.keyframes_by_clip.insert(first_id.clone(), v);
            }
            if let Some(v) = right {
                project.keyframes_by_clip.insert(second_id.clone(), v);
            }
        }
        if let Some(track) = project.tracks.get_mut(&c.track_id) {
            track.clip_ids.retain(|id| id != &c.id);
            track.clip_ids.push(first_id.clone());
            track.clip_ids.push(second_id.clone());
        }
        selection.push(first_id);
        selection.push(second_id);
    }
    project.ui.selection = selection;
    true
}

fn merge_clips(project: &mut Project, clip_ids: Vec<String>) -> bool {
    if clip_ids.len() != 2 {
        return false;
    }
    let (Some(a), Some(b)) = (
        project.clips.get(&clip_ids[0]).cloned(),
        project.clips.get(&clip_ids[1]).cloned(),
    ) else {
        return false;
    };
    if a.track_id != b.track_id || a.clip_type != b.clip_type {
        return false;
    }
    let (first, second) = if a.display.from <= b.display.from {
        (a, b)
    } else {
        (b, a)
    };
    if first.display.to != second.display.from {
        return false;
    }
    if matches!(first.clip_type, ClipType::Video | ClipType::Audio)
        && (!first.applied_effects.is_empty() || !second.applied_effects.is_empty())
    {
        return false;
    }
    let Some(track) = project.tracks.get(&first.track_id).cloned() else {
        return false;
    };
    let mut originals = Vec::new();
    if first.is_merged {
        if let Some(data) = first.merged_clip_data.clone() {
            originals.extend(data);
        } else {
            originals.push(first.clone());
        }
    } else {
        originals.push(first.clone());
    }
    if second.is_merged {
        if let Some(data) = second.merged_clip_data.clone() {
            originals.extend(data);
        } else {
            originals.push(second.clone());
        }
    } else {
        originals.push(second.clone());
    }
    originals.sort_by(|a, b| {
        a.display
            .from
            .partial_cmp(&b.display.from)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let merged_id = uuid::Uuid::new_v4().to_string();
    let merged = Clip {
        id: merged_id.clone(),
        clip_type: first.clip_type.clone(),
        track_id: first.track_id.clone(),
        asset_id: first.asset_id.clone(),
        name: format!("{} + {}", first.name, second.name),
        display: TimeRange {
            from: first.display.from,
            to: second.display.to,
        },
        trim: TimeRange {
            from: first.trim.from,
            to: second.trim.to,
        },
        transform: first.transform.clone(),
        details: first.details.clone(),
        applied_effects: Vec::new(),
        effect_ids: Vec::new(),
        keyframe_ids: Vec::new(),
        metadata: first.metadata.clone(),
        link_group_id: first.link_group_id.clone(),
        is_rotoscope_subject: first.is_rotoscope_subject,
        rotoscope_source_track_id: first.rotoscope_source_track_id.clone(),
        rotoscope_matte_set_id: first.rotoscope_matte_set_id.clone(),
        rotoscope_matte_version: first.rotoscope_matte_version,
        rotoscope_matte_quality: first.rotoscope_matte_quality.clone(),
        label: Some("merged".to_string()),
        is_merged: true,
        merged_clip_data: Some(originals),
        source_fps: first.source_fps,
        source_duration: first.source_duration,
        insertion_in: first.insertion_in,
        insertion_out: first.insertion_out,
    };
    project.clips.remove(&first.id);
    project.clips.remove(&second.id);
    let mut new_clip_ids: Vec<String> = track
        .clip_ids
        .iter()
        .filter(|id| id.as_str() != first.id && id.as_str() != second.id)
        .cloned()
        .collect();
    let insert_idx = new_clip_ids
        .iter()
        .position(|id| {
            project
                .clips
                .get(id)
                .map(|c| c.display.from > merged.display.from)
                .unwrap_or(false)
        })
        .unwrap_or(new_clip_ids.len());
    new_clip_ids.insert(insert_idx, merged_id.clone());
    project.clips.insert(merged_id.clone(), merged);
    if let Some(t) = project.tracks.get_mut(&first.track_id) {
        t.clip_ids = new_clip_ids;
    }
    project.ui.selection = vec![merged_id];
    true
}

/// TS MOVE_CLIP moves only the named clip. Linked siblings are handled by
/// split/delete/trim paths, not by a same-delta move here.
fn move_clip(
    project: &mut Project,
    clip_id: &str,
    new_start: f64,
    new_track_id: Option<&str>,
) -> bool {
    let src = match project.clips.get(clip_id) {
        Some(c) => c.clone(),
        None => return false,
    };
    if let Some(target_id) = new_track_id {
        if target_id != src.track_id {
            if let Some(target) = project.tracks.get(target_id) {
                if !validate_clip_move_to_track(&src.clip_type, &target.group) {
                    return false;
                }
            }
        }
    }
    let duration = src.display.to - src.display.from;
    let next_track_id = new_track_id.unwrap_or(src.track_id.as_str()).to_string();
    if let (Some(target_id), true) = (
        new_track_id,
        target_id_different(&src.track_id, new_track_id),
    ) {
        if let (Some(old), Some(new)) = (
            project.tracks.get(&src.track_id).cloned(),
            project.tracks.get(target_id).cloned(),
        ) {
            if let Some(t) = project.tracks.get_mut(&old.id) {
                t.clip_ids.retain(|id| id != clip_id);
            }
            if let Some(t) = project.tracks.get_mut(&new.id) {
                t.clip_ids.push(clip_id.to_string());
            }
        }
    }
    if let Some(c) = project.clips.get_mut(clip_id) {
        c.display.from = new_start;
        c.display.to = new_start + duration;
        c.track_id = next_track_id;
        true
    } else {
        false
    }
}

fn target_id_different(current: &str, next: Option<&str>) -> bool {
    matches!(next, Some(id) if id != current)
}

/// Creates a text track lane (TS `createTrack("text")` default in toolbars).
pub fn make_text_track(order: i32) -> Track {
    Track {
        id: uuid::Uuid::new_v4().to_string(),
        track_type: TrackType::Text,
        group: TrackGroup::Text,
        name: "T1".to_string(),
        order,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: Vec::new(),
        paired_track_id: None,
    }
}

/// TS add-text/add-caption clip factory (media/editing/timeline toolbars):
/// 5s clip at lane end, Inter 80 white / caption 60 white centered.
pub fn make_text_clip(track_id: &str, start_ms: f64, caption: bool) -> Clip {
    let (name, clip_type, font_size) = if caption {
        ("Caption", ClipType::Caption, 60)
    } else {
        ("Text", ClipType::Text, 80)
    };
    Clip {
        id: uuid::Uuid::new_v4().to_string(),
        clip_type,
        track_id: track_id.to_string(),
        asset_id: None,
        name: name.to_string(),
        display: TimeRange {
            from: start_ms,
            to: start_ms + 5000.0,
        },
        trim: TimeRange {
            from: 0.0,
            to: 5000.0,
        },
        transform: Default::default(),
        details: serde_json::json!({
            "text": if caption { "Caption" } else { "New Text" },
            "fontSize": font_size,
            "color": "#ffffff",
            "fontFamily": "Inter",
            "textAlign": "center",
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

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unused_imports)]
    use crate::model::{create_empty_project, create_empty_project_without_lanes};

    fn track(id: &str, order: i32) -> Track {
        Track {
            id: id.into(),
            track_type: TrackType::Video,
            group: TrackGroup::Video,
            name: id.into(),
            order,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec![],
            paired_track_id: None,
        }
    }

    fn clip(id: &str, from: f64, to: f64) -> Clip {
        Clip {
            id: id.into(),
            clip_type: ClipType::Video,
            track_id: "t1".into(),
            asset_id: None,
            name: id.into(),
            display: TimeRange { from, to },
            trim: TimeRange {
                from: 0.0,
                to: to - from,
            },
            transform: Default::default(),
            details: serde_json::json!({"volume": 100}),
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

    /// N3/N4 acceptance seed: add → move → split → delete (display/trim world).
    #[test]
    fn scripted_edit_sequence_matches_ts_semantics() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 2000.0),
                trackId: Some("t1".into())
            }
        ));
        assert_eq!(p.tracks["t1"].clip_ids, vec!["a"]);
        assert!(reduce(
            &mut p,
            EditorCommand::MoveClip {
                clipId: "a".into(),
                newStart: 500.0,
                newTrackId: None
            }
        ));
        assert_eq!(p.clips["a"].display.from, 500.0);
        assert!(reduce(
            &mut p,
            EditorCommand::SplitClip {
                clipId: "a".into(),
                splitTimeMs: 1000.0
            }
        ));
        assert_eq!(p.clips.len(), 2);
        assert_eq!(p.ui.selection.len(), 2);
        assert!(!p.clips.contains_key("a"));
        let total: f64 = p.clips.values().map(|c| c.duration_ms()).sum();
        assert!((total - 2000.0).abs() < 1e-6);
        let doomed = p.ui.selection.clone();
        assert!(reduce(
            &mut p,
            EditorCommand::DeleteClip { clipIds: doomed }
        ));
        assert!(p.clips.is_empty());
        assert!(p.tracks["t1"].clip_ids.is_empty());
    }

    #[test]
    fn add_clip_extends_root_sequence_duration() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        let root_id = p.root_sequence_id.clone();
        let before = p.sequences[&root_id].duration;

        assert!(reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 2500.0),
                trackId: Some("t1".into()),
            },
        ));

        assert_eq!(p.sequences[&root_id].duration, before.max(2500.0));
    }

    #[test]
    fn split_outside_clip_is_noop_like_ts_guard() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 1000.0),
                trackId: Some("t1".into()),
            },
        );
        assert!(!reduce(
            &mut p,
            EditorCommand::SplitClip {
                clipId: "a".into(),
                splitTimeMs: 5000.0
            }
        ));
    }

    #[test]
    fn move_clip_moves_only_the_named_clip_and_validates_track_group() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: Track {
                    id: "audio1".into(),
                    track_type: TrackType::Audio,
                    group: TrackGroup::Audio,
                    name: "A0".into(),
                    order: 1,
                    locked: false,
                    muted: false,
                    hidden: false,
                    clip_ids: vec![],
                    paired_track_id: None,
                },
            },
        );
        let mut a = clip("a", 0.0, 1000.0);
        a.link_group_id = Some("g".into());
        let mut b = clip("b", 100.0, 1100.0);
        b.link_group_id = Some("g".into());
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: a,
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: b,
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::MoveClip {
                clipId: "a".into(),
                newStart: 250.0,
                newTrackId: None
            }
        ));
        assert_eq!(p.clips["a"].display.from, 250.0);
        assert_eq!(p.clips["b"].display.from, 100.0);
        assert!(!reduce(
            &mut p,
            EditorCommand::MoveClip {
                clipId: "a".into(),
                newStart: 400.0,
                newTrackId: Some("audio1".into()),
            }
        ));
        assert_eq!(p.clips["a"].track_id, "t1");
        assert_eq!(p.clips["a"].display.from, 250.0);
    }

    #[test]
    fn selection_and_playhead_are_not_undoable() {
        assert!(!is_undoable(&EditorCommand::SetSelection {
            clipIds: vec![]
        }));
        assert!(!is_undoable(&EditorCommand::SetPlayhead { timeMs: 0.0 }));
        assert!(is_undoable(&EditorCommand::DeleteClip {
            clipIds: vec!["x".into()]
        }));
    }

    #[test]
    fn remove_track_drops_its_clips() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 500.0),
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::RemoveTrack {
                trackId: "t1".into()
            }
        ));
        assert!(p.clips.is_empty());
    }

    #[test]
    fn delete_clip_command_expands_to_whole_link_group() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        let mut a = clip("a", 0.0, 1000.0);
        a.link_group_id = Some("g".into());
        let mut b = clip("b", 100.0, 1100.0);
        b.link_group_id = Some("g".into());
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: a,
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: b,
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::DeleteClip {
                clipIds: vec!["a".into()]
            }
        ));
        assert!(p.clips.is_empty());
    }

    #[test]
    fn command_state_updates_match_ts_fields_and_defaults() {
        let mut p = create_empty_project("t");
        assert!(reduce(
            &mut p,
            EditorCommand::SetPlaybackRate { rate: 12.0 }
        ));
        assert_eq!(p.ui.playback_rate, 4.0);
        assert!(reduce(
            &mut p,
            EditorCommand::SetScroll {
                scrollX: Some(50.0),
                scrollY: Some(20.0)
            }
        ));
        assert_eq!(p.ui.scroll_x, 50.0);
        assert_eq!(p.ui.scroll_y, 20.0);
        assert!(reduce(&mut p, EditorCommand::ClearMarks));
        assert!(p.ui.mark_in.is_none());
        assert!(p.ui.mark_out.is_none());
        assert!(reduce(
            &mut p,
            EditorCommand::SetViewTimeline { visible: false }
        ));
        assert!(!p.view_timeline);
    }

    #[test]
    fn upload_folder_media_and_font_state_preserve_order_and_relink_rules() {
        let mut p = create_empty_project("t");
        let upload = |id: &str| UploadedFile {
            id: id.into(),
            file_name: format!("{id}.mp4"),
            file_path: format!("C:/{id}.mp4"),
            file_size: 1,
            content_type: "video/mp4".into(),
            upload_type: crate::model::UploadType::Video,
            object_url: format!("file:///{id}.mp4"),
            status: "ready".into(),
            progress: 100.0,
            created_at: 0,
            duration: None,
            width: None,
            height: None,
            fps: None,
            color: None,
            folder_id: Some("old".into()),
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: None,
            source_url: None,
        };
        let folder = |id: &str, name: &str| crate::model::ProjectFolder {
            id: id.into(),
            name: name.into(),
            created_at: 0,
        };

        assert!(reduce(
            &mut p,
            EditorCommand::AddUpload {
                upload: upload("new")
            }
        ));
        assert_eq!(p.uploads[0].id, "new");
        assert!(reduce(
            &mut p,
            EditorCommand::AddUpload {
                upload: upload("older")
            }
        ));
        assert_eq!(p.uploads[0].id, "older");

        assert!(reduce(
            &mut p,
            EditorCommand::AddFolder {
                folder: folder("f1", "Media")
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::RenameFolder {
                id: "f1".into(),
                name: "Renamed".into()
            }
        ));
        assert_eq!(p.folders[0].name, "Renamed");

        assert!(reduce(
            &mut p,
            EditorCommand::MoveFileToFolder {
                fileId: "older".into(),
                folderId: Some("f1".into())
            }
        ));
        assert_eq!(
            p.uploads
                .iter()
                .find(|u| u.id == "older")
                .unwrap()
                .folder_id
                .as_deref(),
            Some("f1")
        );
        assert!(reduce(
            &mut p,
            EditorCommand::RemoveFolder { id: "f1".into() }
        ));
        assert_eq!(
            p.uploads
                .iter()
                .find(|u| u.id == "older")
                .unwrap()
                .folder_id,
            None
        );

        let marker = crate::model::TimelineMarker {
            id: "m1".into(),
            time_ms: 500.0,
            end_time_ms: Some(700.0),
            label: "Start".into(),
            color: crate::model::MarkerColor::Color1,
            marker_type: "marker".into(),
            clip_id: None,
            notes: None,
        };
        assert!(reduce(&mut p, EditorCommand::AddMarker { marker }));
        assert!(reduce(
            &mut p,
            EditorCommand::MoveMarker {
                id: "m1".into(),
                timeMs: 900.0
            }
        ));
        assert_eq!(p.timeline_markers[0].time_ms, 900.0);
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateMarker {
                id: "m1".into(),
                updates: serde_json::json!({"label":"Cue"}),
            }
        ));
        assert_eq!(p.timeline_markers[0].label, "Cue");
        assert!(reduce(
            &mut p,
            EditorCommand::RemoveMarker { id: "m1".into() }
        ));
        assert!(p.timeline_markers.is_empty());

        assert!(reduce(
            &mut p,
            EditorCommand::SetFonts {
                fonts: vec![crate::model::FontData {
                    name: "Inter".into(),
                    post_script_name: "Inter-Regular".into(),
                    url: None,
                    category: None,
                    preview: None,
                }]
            }
        ));
        assert_eq!(p.fonts[0].name, "Inter");
    }

    #[test]
    fn optional_export_and_crop_state_fields_follow_ts_undefined_semantics() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::SetCropTarget {
                target: Some("clip".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::SetCropState {
                fileLoading: Some(false),
                step: Some(2),
                scale: Some(1.5),
                size: None,
            },
        );
        reduce(
            &mut p,
            EditorCommand::SetExportState {
                projectId: Some("p1".into()),
                exporting: Some(true),
                exportType: Some("mp4".into()),
                exportProgress: Some(0.5),
                exportOutput: Some(serde_json::json!({"url":"out.mp4","type":"mp4"})),
                displayProgressModal: Some(true),
                exportStage: Some("encoding".into()),
                exportDetail: Some("frame".into()),
                exportElapsedMs: Some(1000.0),
                exportEstimatedMs: Some(2000.0),
                exportTotalFrames: Some(30.0),
                exportCurrentFrame: Some(10.0),
            },
        );

        reduce(
            &mut p,
            EditorCommand::SetExportState {
                projectId: None,
                exporting: Some(false),
                exportType: None,
                exportProgress: None,
                exportOutput: Some(Value::Null),
                displayProgressModal: None,
                exportStage: None,
                exportDetail: None,
                exportElapsedMs: None,
                exportEstimatedMs: None,
                exportTotalFrames: None,
                exportCurrentFrame: None,
            },
        );
        assert_eq!(p.ui.project_id, "p1");
        assert_eq!(p.ui.export_type, "mp4");
        assert!(!p.ui.exporting);
        assert!(p.ui.export_output.is_none());
        assert_eq!(p.ui.crop_step, 2);
        assert_eq!(p.ui.crop_scale, 1.5);

        reduce(&mut p, EditorCommand::ClearCrop);
        assert!(p.ui.crop_target.is_none());
        assert_eq!(p.ui.crop_area, [0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn keyframe_segment_cache_and_guides_mutate_state_like_ts() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 1000.0),
                trackId: Some("t1".into()),
            },
        );

        assert!(reduce(
            &mut p,
            EditorCommand::SetKeyframeTrack {
                clipId: "a".into(),
                property: "opacity".into(),
                track: serde_json::json!({"keyframes":[{"time":100,"value":0.5}]}),
            }
        ));
        assert_eq!(
            p.keyframes_by_clip["a"]["opacity"]["keyframes"][0]["time"],
            100.0
        );
        assert!(reduce(
            &mut p,
            EditorCommand::RemoveKeyframeTrack {
                clipId: "a".into(),
                property: "opacity".into()
            }
        ));
        assert_eq!(p.keyframes_by_clip["a"], serde_json::json!({}));

        assert!(reduce(
            &mut p,
            EditorCommand::ApplySegmentCache {
                clipIds: vec!["a".into()],
                cacheId: "seg1".into(),
                compositionHash: "h1".into(),
            }
        ));
        assert_eq!(p.clips["a"].details["previewCacheId"], "seg1");
        assert!(reduce(
            &mut p,
            EditorCommand::InvalidateSegmentCache {
                clipIds: vec!["a".into()]
            }
        ));
        assert_eq!(p.clips["a"].details["previewCacheId"], Value::Null);

        p.ui.guides = serde_json::json!({
            "visible": false,
            "composition": {"thirds": false, "golden": false},
            "safeZone": {"enabled": false, "visibleKinds": {"action": true, "title": false}},
        });
        assert!(reduce(
            &mut p,
            EditorCommand::SetGuides {
                visible: Some(true),
                composition: Some(serde_json::json!({"thirds": true})),
                aspectRatio: None,
                safeZone: Some(serde_json::json!({
                    "enabled": true,
                    "visibleKinds": {"title": true, "centerCut": false},
                })),
                customOverlay: None,
            }
        ));
        assert_eq!(p.ui.guides["visible"], true);
        assert_eq!(p.ui.guides["composition"]["thirds"], true);
        assert_eq!(p.ui.guides["composition"]["golden"], false);
        assert_eq!(p.ui.guides["safeZone"]["visibleKinds"]["title"], true);
        assert_eq!(p.ui.guides["safeZone"]["visibleKinds"]["action"], true);
    }

    #[test]
    fn update_effect_params_deep_merge_like_ts() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 1000.0),
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::ApplyEffect {
                clipId: "a".into(),
                effect: crate::model::AppliedEffect {
                    id: "e1".into(),
                    kind: "brightness".into(),
                    params: serde_json::json!({"nested":{"x":1,"y":2}}),
                    enabled: true,
                },
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateEffect {
                clipId: "a".into(),
                effectId: "e1".into(),
                params: serde_json::json!({"nested":{"y":20,"z":30},"keep":true}),
            }
        ));
        let effect = &p.clips["a"].applied_effects[0];
        assert_eq!(effect.params["nested"]["x"], 1);
        assert_eq!(effect.params["nested"]["y"], 20);
        assert_eq!(effect.params["nested"]["z"], 30);
        assert_eq!(effect.params["keep"], true);
    }

    /// Clips `a`/`b` with genuine media handles so a `durationMs` change on
    /// `tr1` goes through the full TS-parity clamp (`left = 2700ms`,
    /// `right = 1500ms` → center max = 3000ms). Stored duration 1000ms.
    fn transition_with_clips_fixture() -> Project {
        let mut p = create_empty_project("t");
        let mut a = clip("a", 0.0, 2000.0);
        a.trim = TimeRange {
            from: 0.0,
            to: 4700.0,
        };
        let mut b = clip("b", 2000.0, 4000.0);
        b.trim = TimeRange {
            from: 1500.0,
            to: 4000.0,
        };
        p.clips.insert("a".into(), a);
        p.clips.insert("b".into(), b);
        p.transitions.insert(
            "tr1".into(),
            crate::model::Transition {
                id: "tr1".into(),
                kind: "crossfade".into(),
                outgoing_clip_id: "a".into(),
                incoming_clip_id: Some("b".into()),
                placement: crate::model::TransitionPlacement::Between,
                duration_ms: 1000.0,
                alignment: crate::model::TransitionAlignment::Center,
                easing: crate::model::TransitionEasing::EaseInOut,
                params: HashMap::new(),
                reverse: false,
                handles: crate::model::TransitionHandles::default(),
            },
        );
        p
    }

    /// TS parity: a dust duration (`durationMs: 0.04`) formats as
    /// `duration_ms=0.00` but would take the nonzero evaluation path — a
    /// zero-width Shortened window that never renders. The TS reducer rejects
    /// the whole command (`return state`, engine-core.ts:2409); the native
    /// authority must refuse it too, leaving the stored duration untouched.
    #[test]
    fn update_transition_rejects_float_dust_duration_like_ts() {
        let mut p = transition_with_clips_fixture();
        assert!(!reduce(
            &mut p,
            EditorCommand::UpdateTransition {
                transitionId: "tr1".into(),
                changes: serde_json::json!({"durationMs":0.04}),
            }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::UpdateTransition {
                transitionId: "tr1".into(),
                changes: serde_json::json!({"durationMs":0.0}),
            }
        ));
        let t = &p.transitions["tr1"];
        assert_eq!(
            t.duration_ms, 1000.0,
            "a rejected dust duration must leave the stored transition unchanged"
        );
    }

    /// A duration larger than the handles allow clamps to 2*min(left,right),
    /// refreshes `handles`, and flags `warning` — exactly like TS
    /// `UPDATE_TRANSITION` (engine-core.ts:2410-2417).
    #[test]
    fn update_transition_clamps_duration_to_handles_and_flags_warning() {
        let mut p = transition_with_clips_fixture();
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateTransition {
                transitionId: "tr1".into(),
                changes: serde_json::json!({"durationMs":5000.0}),
            }
        ));
        let t = &p.transitions["tr1"];
        assert_eq!(t.duration_ms, 3000.0, "center max = 2 * min(2700, 1500)");
        assert!(t.handles.warning, "5000 > 3000 must flag the clamp");
        assert_eq!(t.handles.left_available_ms, 2700.0);
        assert_eq!(t.handles.right_available_ms, 1500.0);
        // A dust request that clamps inside the floor is refused, a real one
        // applies: the floor rejects only unplayable durations.
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateTransition {
                transitionId: "tr1".into(),
                changes: serde_json::json!({"durationMs":500.0}),
            }
        ));
        assert_eq!(p.transitions["tr1"].duration_ms, 500.0);
    }

    /// TS `APPLY_TRANSITION` parity: sub-millisecond dust never stores a
    /// transition (engine-core.ts:2322 `return state`), while a real — even
    /// sub-frame — duration at or above 0.5ms still applies.
    #[test]
    fn apply_transition_rejects_sub_millisecond_dust_like_ts() {
        let mut p = transition_with_clips_fixture();
        p.transitions.clear();
        assert!(!reduce(
            &mut p,
            crate::commands::apply_transition(
                "a",
                Some("b".into()),
                "crossfade",
                0.04,
                HashMap::new(),
                None,
                None,
                None,
                None,
            ),
        ));
        assert!(p.transitions.is_empty(), "dust must never be stored");
        assert!(reduce(
            &mut p,
            crate::commands::apply_transition(
                "a",
                Some("b".into()),
                "crossfade",
                0.6,
                HashMap::new(),
                None,
                None,
                None,
                None,
            ),
        ));
        assert_eq!(p.transitions.len(), 1);
        assert_eq!(
            p.transitions.values().next().unwrap().duration_ms,
            0.6
        );
    }

    #[test]
    fn update_transition_shallow_patch_preserves_untouched_transition_fields() {
        let mut p = transition_with_clips_fixture();
        let t = crate::model::Transition {
            id: "tr1".into(),
            kind: "crossfade".into(),
            outgoing_clip_id: "a".into(),
            incoming_clip_id: Some("b".into()),
            placement: crate::model::TransitionPlacement::Between,
            duration_ms: 1000.0,
            alignment: crate::model::TransitionAlignment::Center,
            easing: crate::model::TransitionEasing::EaseInOut,
            params: [("speed".to_string(), serde_json::json!(1.0))]
                .into_iter()
                .collect(),
            reverse: false,
            handles: crate::model::TransitionHandles::default(),
        };
        p.transitions.insert("tr1".into(), t);
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateTransition {
                transitionId: "tr1".into(),
                changes: serde_json::json!({"durationMs":2500.0,"easing":"ease-in"}),
            }
        ));
        let t = &p.transitions["tr1"];
        assert_eq!(t.duration_ms, 2500.0);
        assert_eq!(t.easing, crate::model::TransitionEasing::EaseIn);
        assert_eq!(t.kind, "crossfade");
        assert_eq!(t.outgoing_clip_id, "a");
    }

    #[test]
    fn unmerge_clip_restores_children_order_and_selection() {
        let mut p = create_empty_project("t");
        let first = clip("first", 0.0, 1000.0);
        let second = clip("second", 1000.0, 2000.0);
        let mut merged = clip("merged", 0.0, 2000.0);
        merged.is_merged = true;
        merged.name = "first + second".into();
        merged.merged_clip_data = Some(vec![first.clone(), second.clone()]);
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: merged,
                trackId: Some("t1".into()),
            },
        );
        assert_eq!(p.tracks["t1"].clip_ids, vec!["merged"]);

        assert!(reduce(
            &mut p,
            EditorCommand::UnmergeClip {
                clipId: "merged".into()
            }
        ));
        assert!(!p.clips.contains_key("merged"));
        assert_eq!(p.clips["first"].id, "first");
        assert_eq!(p.clips["second"].id, "second");
        assert_eq!(p.tracks["t1"].clip_ids, vec!["first", "second"]);
        assert_eq!(p.ui.selection, vec!["first", "second"]);
    }

    fn trim_clip(id: &str, display: (f64, f64), trim: (f64, f64)) -> Clip {
        let mut c = clip(id, display.0, display.1);
        c.trim = TimeRange {
            from: trim.0,
            to: trim.1,
        };
        c.source_duration = Some(60.0);
        c
    }

    #[test]
    fn trim_edge_soft_recovery_clamps_to_insertion_bounds() {
        let mut p = create_empty_project("t");
        let mut a = trim_clip("A", (0.0, 30000.0), (10000.0, 40000.0));
        a.insertion_in = Some(10000.0);
        a.insertion_out = Some(40000.0);
        p.clips.insert("A".into(), a);
        let (clips, transitions, removed) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Right,
            TimeRange {
                from: 10000.0,
                to: 60000.0,
            },
            false,
            Some(TrimRecovery::Soft),
        );
        assert!(transitions.is_empty());
        assert!(removed.is_empty());
        assert_eq!(clips["A"].trim.to, 40000.0);
        assert_eq!(clips["A"].display.to, 30000.0);
    }

    #[test]
    fn trim_edge_full_recovery_reaches_master_source() {
        let mut p = create_empty_project("t");
        let mut a = trim_clip("A", (0.0, 30000.0), (10000.0, 40000.0));
        a.insertion_in = Some(10000.0);
        a.insertion_out = Some(40000.0);
        p.clips.insert("A".into(), a);
        let (clips, _, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Right,
            TimeRange {
                from: 10000.0,
                to: 60000.0,
            },
            false,
            Some(TrimRecovery::Full),
        );
        assert_eq!(clips["A"].trim.to, 60000.0);
        assert_eq!(clips["A"].display.to, 50000.0);
    }

    #[test]
    fn trim_edge_left_ripple_moves_head_and_keeps_downstream_anchored() {
        let mut p = create_empty_project("t");
        p.clips
            .insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
        p.clips.insert(
            "B".into(),
            trim_clip("B", (10000.0, 20000.0), (0.0, 10000.0)),
        );
        let mut cap = trim_clip("Cap", (10000.0, 15000.0), (0.0, 5000.0));
        cap.clip_type = ClipType::Caption;
        p.clips.insert("Cap".into(), cap);
        let (clips, _, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Left,
            TimeRange {
                from: 2000.0,
                to: 10000.0,
            },
            true,
            None,
        );
        assert_eq!(clips["A"].display.from, 2000.0);
        assert_eq!(clips["A"].display.to, 10000.0);
        assert!(!clips.contains_key("B"));
        assert!(!clips.contains_key("Cap"));
    }

    #[test]
    fn trim_edge_right_ripple_shifts_all_downstream_clips_across_tracks() {
        let mut p = create_empty_project("t");
        p.clips
            .insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
        p.clips.insert(
            "B".into(),
            trim_clip("B", (10000.0, 20000.0), (0.0, 10000.0)),
        );
        let mut cap = trim_clip("Cap", (10000.0, 15000.0), (0.0, 5000.0));
        cap.clip_type = ClipType::Caption;
        p.clips.insert("Cap".into(), cap);
        let (clips, _, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Right,
            TimeRange {
                from: 0.0,
                to: 12000.0,
            },
            true,
            None,
        );
        assert_eq!(clips["A"].display.to, 12000.0);
        assert_eq!(clips["B"].display.from, 12000.0);
        assert_eq!(clips["B"].display.to, 22000.0);
        assert_eq!(clips["Cap"].display.from, 12000.0);
        assert_eq!(clips["Cap"].display.to, 17000.0);
    }

    #[test]
    fn trim_edge_syncs_linked_audio_to_same_source_delta() {
        let mut p = create_empty_project("t");
        let mut v = trim_clip("V", (0.0, 10000.0), (0.0, 10000.0));
        v.link_group_id = Some("g1".into());
        let mut a = trim_clip("A", (0.0, 10000.0), (0.0, 10000.0));
        a.link_group_id = Some("g1".into());
        p.clips.insert("V".into(), v);
        p.clips.insert("A".into(), a);
        let (clips, _, _) = compute_trim_edge(
            &p,
            "V",
            TrimEdge::Right,
            TimeRange {
                from: 0.0,
                to: 8000.0,
            },
            false,
            None,
        );
        assert_eq!(clips["V"].trim.to, 8000.0);
        assert_eq!(clips["A"].trim.to, 8000.0);
        assert_eq!(clips["A"].display.to, 8000.0);
    }

    #[test]
    fn trim_edge_shrinks_touching_transition_but_never_grows_it() {
        let mut p = create_empty_project("t");
        p.clips
            .insert("A".into(), trim_clip("A", (0.0, 500.0), (0.0, 12000.0)));
        p.clips
            .insert("B".into(), trim_clip("B", (500.0, 10500.0), (0.0, 10000.0)));
        p.transitions.insert(
            "T1".into(),
            crate::model::Transition {
                id: "T1".into(),
                kind: "fade".into(),
                outgoing_clip_id: "A".into(),
                incoming_clip_id: Some("B".into()),
                placement: crate::model::TransitionPlacement::Between,
                duration_ms: 2000.0,
                alignment: crate::model::TransitionAlignment::Center,
                easing: crate::model::TransitionEasing::Linear,
                params: HashMap::new(),
                reverse: false,
                handles: crate::model::TransitionHandles::default(),
            },
        );
        let (_, transitions, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Right,
            TimeRange {
                from: 0.0,
                to: 500.0,
            },
            false,
            None,
        );
        assert_eq!(transitions["T1"].duration_ms, 1000.0);
    }

    #[test]
    fn trim_edge_left_reveal_never_produces_negative_display() {
        let mut p = create_empty_project("t");
        p.clips
            .insert("A".into(), trim_clip("A", (0.0, 3000.0), (0.0, 12000.0)));
        let (clips, _, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Left,
            TimeRange {
                from: -5000.0,
                to: 12000.0,
            },
            false,
            Some(TrimRecovery::Full),
        );
        assert!(clips["A"].display.from >= 0.0);
        assert!(clips["A"].display.to > clips["A"].display.from);
    }

    #[test]
    fn project_state_exactness_matches_ts_guards_and_clamps() {
        let mut missing_seq = create_empty_project("t");
        missing_seq.sequences.clear();
        assert!(!reduce(
            &mut missing_seq,
            EditorCommand::AddTrack {
                track: track("t1", 0)
            }
        ));
        assert!(!reduce(
            &mut missing_seq,
            EditorCommand::SetCanvas {
                width: 640,
                height: 480
            }
        ));

        let mut p = create_empty_project("t");
        assert!(!reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("orphan", 0.0, 500.0),
                trackId: Some("missing".into())
            }
        ));
        assert!(!p.clips.contains_key("orphan"));

        assert!(reduce(&mut p, EditorCommand::SetZoom { zoom: 0.0 }));
        assert_eq!(p.ui.zoom, 0.00005);
        assert!(reduce(&mut p, EditorCommand::SetZoom { zoom: 100.0 }));
        assert_eq!(p.ui.zoom, 100.0);
        assert!(reduce(
            &mut p,
            EditorCommand::SetScroll {
                scrollX: Some(-12.0),
                scrollY: Some(-8.0)
            }
        ));
        assert_eq!((p.ui.scroll_x, p.ui.scroll_y), (-12.0, -8.0));
        assert!(reduce(
            &mut p,
            EditorCommand::SetMarkIn { timeMs: Some(-5.0) }
        ));
        assert_eq!(p.ui.mark_in, Some(0.0));
        assert!(reduce(&mut p, EditorCommand::SetMarkOut { timeMs: None }));
        assert!(p.ui.mark_out.is_none());

        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 500.0),
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::SetClipLabel {
                clipId: "a".into(),
                label: Some("".into())
            }
        ));
        assert!(p.clips["a"].label.is_none());
        assert!(reduce(
            &mut p,
            EditorCommand::SetClipLabel {
                clipId: "a".into(),
                label: Some("red".into())
            }
        ));
        assert_eq!(p.clips["a"].label.as_deref(), Some("red"));

        assert!(reduce(
            &mut p,
            EditorCommand::SetLayout(serde_json::json!({"activeMenuItem": "media"}))
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetLayout(
                serde_json::json!({"activeMenuItem": null, "drawerOpen": true})
            )
        ));
        assert_eq!(p.ui.active_menu_item.as_deref(), Some("media"));
        assert!(p.ui.drawer_open);

        assert!(reduce(
            &mut p,
            EditorCommand::SetGlobalGrading {
                enabled: Some(true),
                params: Some(serde_json::json!({"kept": 1})),
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetGlobalGrading {
                enabled: None,
                params: Some(Value::Null)
            }
        ));
        assert!(p.global_grading.enabled);
        assert_eq!(p.global_grading.params["kept"], 1);

        let EditorCommand::SetFps { fps } = crate::commands::set_fps(500.0) else {
            panic!("wrong factory")
        };
        assert_eq!(fps, 120.0);
        assert!(reduce(&mut p, EditorCommand::SetFps { fps }));
        assert_eq!(p.sequences[&p.root_sequence_id].fps, 120.0);
    }

    #[test]
    fn split_partitions_keyframes_names_selection_and_track_membership_like_ts() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        let mut a = clip("a", 0.0, 2000.0);
        a.trim = TimeRange {
            from: 0.0,
            to: 2000.0,
        };
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: a,
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::SetKeyframeTrack {
                clipId: "a".into(),
                property: "x".into(),
                track: serde_json::json!({
                    "keyframes": [
                        {"id": "k1", "time": 500.0},
                        {"id": "k2", "time": 1500.0},
                    ]
                }),
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SplitClip {
                clipId: "a".into(),
                splitTimeMs: 1000.0
            }
        ));
        assert!(!p.clips.contains_key("a"));
        assert_eq!(p.ui.selection.len(), 2);
        let first_id = p.ui.selection[0].clone();
        let second_id = p.ui.selection[1].clone();
        assert_eq!(p.clips[&first_id].name, "a (1)");
        assert_eq!(p.clips[&second_id].name, "a (2)");
        assert_eq!(
            (
                p.clips[&first_id].display.from,
                p.clips[&first_id].display.to
            ),
            (0.0, 1000.0)
        );
        assert_eq!(
            (p.clips[&first_id].trim.from, p.clips[&first_id].trim.to),
            (0.0, 1000.0)
        );
        assert_eq!(
            (
                p.clips[&second_id].display.from,
                p.clips[&second_id].display.to
            ),
            (1000.0, 2000.0)
        );
        assert_eq!(
            (p.clips[&second_id].trim.from, p.clips[&second_id].trim.to),
            (1000.0, 2000.0)
        );
        assert_eq!(
            p.tracks["t1"].clip_ids,
            vec![first_id.clone(), second_id.clone()]
        );
        assert_eq!(
            p.keyframes_by_clip[&first_id]["x"]["keyframes"][0]["time"],
            500.0
        );
        assert_eq!(
            p.keyframes_by_clip[&second_id]["x"]["keyframes"][0]["time"],
            500.0
        );
    }

    #[test]
    fn clone_commands_create_numbered_lanes_copies_and_selection_like_ts() {
        let mut p = create_empty_project_without_lanes("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 100.0, 600.0),
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::CloneClip { clipId: "a".into() }
        ));
        let seq = p.sequences[&p.root_sequence_id].clone();
        assert_eq!(seq.track_ids.len(), 2);
        let lane_id = seq.track_ids[1].clone();
        assert_eq!(p.tracks[&lane_id].name, "V1");
        assert_eq!(p.tracks[&lane_id].order, 1);
        assert_eq!(p.ui.selection.len(), 1);
        let clone_id = p.ui.selection[0].clone();
        assert_eq!(p.clips[&clone_id].name, "a (copy)");
        assert_eq!(
            (
                p.clips[&clone_id].display.from,
                p.clips[&clone_id].display.to
            ),
            (100.0, 600.0)
        );
        assert_eq!(p.tracks[&lane_id].clip_ids, vec![clone_id.clone()]);

        assert!(reduce(
            &mut p,
            EditorCommand::CloneClipToNewLane {
                clipId: "a".into(),
                position: "above".into()
            }
        ));
        let seq = p.sequences[&p.root_sequence_id].clone();
        assert_eq!(seq.track_ids.len(), 3);
        let upper_lane = seq.track_ids[0].clone();
        assert_eq!(p.tracks[&upper_lane].name, "V2");
        assert_eq!(p.tracks[&upper_lane].order, -1);
        assert_eq!(p.ui.selection.len(), 1);
        assert_ne!(p.ui.selection[0], clone_id);
    }

    #[test]
    fn merge_clips_builds_compound_clip_and_rejects_gaps_like_ts() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        let mut m1 = clip("m1", 0.0, 1000.0);
        m1.trim = TimeRange {
            from: 0.0,
            to: 1000.0,
        };
        let mut m2 = clip("m2", 1000.0, 2000.0);
        m2.trim = TimeRange {
            from: 1000.0,
            to: 2000.0,
        };
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: m1,
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: m2,
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::MergeClips {
                clipIds: vec!["m1".into(), "m2".into()]
            }
        ));
        assert_eq!(p.ui.selection.len(), 1);
        let merged_id = p.ui.selection[0].clone();
        assert_eq!(p.clips[&merged_id].name, "m1 + m2");
        assert_eq!(
            (
                p.clips[&merged_id].display.from,
                p.clips[&merged_id].display.to
            ),
            (0.0, 2000.0)
        );
        assert_eq!(
            (p.clips[&merged_id].trim.from, p.clips[&merged_id].trim.to),
            (0.0, 2000.0)
        );
        assert_eq!(p.clips[&merged_id].label.as_deref(), Some("merged"));
        assert_eq!(p.tracks["t1"].clip_ids, vec![merged_id]);

        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("n1", 0.0, 500.0),
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("n2", 600.0, 1100.0),
                trackId: Some("t1".into()),
            },
        );
        assert!(!reduce(
            &mut p,
            EditorCommand::MergeClips {
                clipIds: vec!["n1".into(), "n2".into()]
            }
        ));
    }

    #[test]
    /// THE CALLER OWNS THE TRANSITION ID.
    ///
    /// The TS reducer used to mint `nanoid()` and this reducer minted
    /// `uuid::Uuid::new_v4()` for the SAME logical transition. Two ids, one
    /// transition: a `REMOVE_TRANSITION` carrying the TS id found nothing
    /// here, the reducer returned false, the transition SURVIVED in the
    /// native project, and the facade's decline reconcile brought it back in
    /// the UI.
    ///
    /// The id now travels on the wire and both sides adopt it.
    #[test]
    fn the_caller_owns_the_transition_id() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 2000.0),
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("b", 2000.0, 4000.0),
                trackId: Some("t1".into()),
            },
        );

        let id = "ts-minted-transition-id";
        assert!(reduce(
            &mut p,
            crate::commands::apply_transition_with_id(
                "a",
                Some("b".into()),
                "cross-dissolve",
                500.0,
                HashMap::new(),
                None,
                None,
                None,
                None,
                Some(id.into()),
            )
        ));
        assert!(
            p.transitions.contains_key(id),
            "the caller's id must be the id the project stores"
        );
        assert_eq!(
            p.transitions[id].id, id,
            "the transition itself must carry the caller's id"
        );

        // The removal the TS side sends MUST find it - this is the exact
        // call that used to be declined.
        assert!(
            reduce(
                &mut p,
                EditorCommand::RemoveTransition {
                    transitionId: id.into(),
                }
            ),
            "removing by the caller's id must succeed"
        );
        assert!(!p.transitions.contains_key(id));
    }

    /// A caller that does not own an id still works: the reducer mints one.
    #[test]
    fn a_caller_without_an_id_still_gets_a_transition() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 2000.0),
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("b", 2000.0, 4000.0),
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            crate::commands::apply_transition(
                "a",
                Some("b".into()),
                "cross-dissolve",
                500.0,
                HashMap::new(),
                None,
                None,
                None,
                None,
            )
        ));
        assert_eq!(p.transitions.len(), 1, "the reducer minted an id");
    }

    fn apply_transition_validates_duplicates_overlaps_and_clamps_like_ts() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: Track {
                    id: "t2".into(),
                    track_type: TrackType::Video,
                    group: TrackGroup::Video,
                    name: "V9".into(),
                    order: 1,
                    locked: false,
                    muted: false,
                    hidden: false,
                    clip_ids: vec![],
                    paired_track_id: None,
                },
            },
        );
        let mut a = clip("a", 0.0, 2000.0);
        a.trim = TimeRange {
            from: 0.0,
            to: 3000.0,
        };
        let mut b = clip("b", 2000.0, 4000.0);
        b.trim = TimeRange {
            from: 1000.0,
            to: 3000.0,
        };
        let mut c = clip("c", 0.0, 1000.0);
        c.track_id = "t2".into();
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: a,
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: b,
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: c,
                trackId: Some("t2".into()),
            },
        );

        assert!(reduce(
            &mut p,
            crate::commands::apply_transition(
                "a",
                Some("b".into()),
                "crossfade",
                500.0,
                HashMap::new(),
                None,
                None,
                None,
                None,
            )
        ));
        assert_eq!(p.transitions.len(), 1);
        let t = p.transitions.values().next().unwrap();
        assert_eq!(t.placement, crate::model::TransitionPlacement::Between);
        assert_eq!(t.duration_ms, 500.0);
        assert_eq!(
            (t.handles.left_available_ms, t.handles.right_available_ms),
            (1000.0, 1000.0)
        );
        assert!(!t.handles.warning);
        assert!(!reduce(
            &mut p,
            crate::commands::apply_transition(
                "a",
                Some("b".into()),
                "fade",
                200.0,
                HashMap::new(),
                None,
                None,
                None,
                None,
            )
        ));
        assert!(!reduce(
            &mut p,
            crate::commands::apply_transition(
                "a",
                Some("c".into()),
                "crossfade",
                200.0,
                HashMap::new(),
                None,
                None,
                None,
                None,
            )
        ));
        assert!(!reduce(
            &mut p,
            crate::commands::apply_transition(
                "a",
                None,
                "fade",
                1500.0,
                HashMap::new(),
                None,
                None,
                None,
                None,
            )
        ));

        let mut e = clip("e", 0.0, 100.0);
        e.trim = TimeRange {
            from: 0.0,
            to: 1000.0,
        };
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: e,
                trackId: Some("t1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            crate::commands::apply_transition(
                "e",
                None,
                "fade",
                500.0,
                HashMap::new(),
                None,
                None,
                None,
                None,
            )
        ));
        let clamped = p
            .transitions
            .values()
            .find(|t| t.outgoing_clip_id == "e")
            .unwrap();
        assert_eq!(clamped.placement, crate::model::TransitionPlacement::Out);
        assert_eq!(clamped.duration_ms, 100.0);
        assert!(clamped.handles.warning);
    }

    #[test]
    fn command_factories_emit_ts_payload_shapes() {
        let EditorCommand::SetPlayhead { timeMs } = crate::commands::set_playhead(-5.0) else {
            panic!("wrong factory")
        };
        assert_eq!(timeMs, 0.0);
        let EditorCommand::ApplyEffect { effect, .. } =
            crate::commands::apply_effect("a", "blur", serde_json::json!({}), None)
        else {
            panic!("wrong factory")
        };
        assert_eq!((effect.kind.as_str(), effect.enabled), ("blur", true));
        assert!(!effect.id.is_empty());
        let v = serde_json::to_value(crate::commands::apply_transition(
            "a",
            Some("b".into()),
            "crossfade",
            250.0,
            HashMap::new(),
            Some(crate::model::TransitionAlignment::Start),
            None,
            Some(true),
            None,
        ))
        .unwrap();
        assert_eq!(v["type"], "APPLY_TRANSITION");
        assert_eq!(v["payload"]["outgoingClipId"], "a");
        assert_eq!(v["payload"]["alignment"], "start");
        assert_eq!(v["payload"]["reverse"], true);
        let v = serde_json::to_value(crate::commands::set_active_menu_item(None)).unwrap();
        assert_eq!(v["type"], "SET_LAYOUT");
        assert!(v["payload"]["activeMenuItem"].is_null());
    }

    #[test]
    fn simple_state_commands_have_observable_parity_evidence() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        let mut a = clip("a", 0.0, 1000.0);
        a.link_group_id = Some("g".into());
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: a,
                trackId: Some("t1".into()),
            },
        );

        assert!(reduce(
            &mut p,
            EditorCommand::SetSelection {
                clipIds: vec!["a".into()]
            }
        ));
        assert_eq!(p.ui.selection, vec!["a"]);
        assert!(reduce(&mut p, EditorCommand::SetPlaying { playing: true }));
        assert!(p.ui.is_playing);
        assert!(reduce(
            &mut p,
            EditorCommand::SetTool {
                tool: crate::model::ActiveTool::Razor
            }
        ));
        assert_eq!(p.ui.active_tool, crate::model::ActiveTool::Razor);
        assert!(reduce(
            &mut p,
            EditorCommand::SetBackground {
                background: crate::model::Background {
                    bg_type: "color".into(),
                    value: "#112233".into(),
                },
            }
        ));
        assert_eq!(p.background.value, "#112233");
        assert!(reduce(&mut p, EditorCommand::SetUploadModal { show: true }));
        assert!(p.show_upload_modal);
        assert!(reduce(
            &mut p,
            EditorCommand::SetFolderState {
                valueFolder: Some("media".into()),
                folderVideos: Some(vec![serde_json::json!({"id": "v1"})]),
            }
        ));
        assert_eq!(p.ui.value_folder, "media");
        assert_eq!(p.ui.folder_videos.len(), 1);

        assert!(reduce(
            &mut p,
            EditorCommand::SetAudioGraphPanelOpen { open: true }
        ));
        assert!(p.ui.audio_graph_panel_open);
        assert!(reduce(
            &mut p,
            EditorCommand::SetAudioGraphPanelPosition { x: 3.0, y: 4.0 }
        ));
        assert_eq!(
            p.ui.audio_graph_panel_position,
            Some(crate::model::Position { x: 3.0, y: 4.0 })
        );
        assert!(reduce(
            &mut p,
            EditorCommand::SetRotoscopePanelOpen { open: true }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetRotoscopePanelPosition { x: 1.0, y: 2.0 }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetTextBehindRotoscope { enabled: true }
        ));
        assert!(p.ui.rotoscope_panel_open);
        assert!(p.ui.send_text_behind_rotoscope_subject);
        assert!(reduce(
            &mut p,
            EditorCommand::SetClipRotoscopeFlags {
                clipId: "a".into(),
                isRotoscopeSubject: Some(Value::Bool(true)),
                rotoscopeSourceTrackId: Some(Value::Null),
                rotoscopeMatteSetId: None,
                rotoscopeMatteVersion: None,
                rotoscopeMatteQuality: None,
            }
        ));
        assert!(p.clips["a"].is_rotoscope_subject);
        assert!(p.clips["a"].rotoscope_source_track_id.is_none());

        assert!(reduce(
            &mut p,
            EditorCommand::SetCropTarget {
                target: Some("a".into())
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetCropArea {
                area: [1.0, 2.0, 3.0, 4.0]
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetCropSrc { src: "src".into() }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetCropElement {
                element: Some("el".into())
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetCropState {
                fileLoading: Some(true),
                step: None,
                scale: Some(2.0),
                size: None,
            }
        ));
        assert_eq!(p.ui.crop_target.as_deref(), Some("a"));
        assert_eq!(p.ui.crop_area, [1.0, 2.0, 3.0, 4.0]);
        assert!(p.ui.crop_file_loading);
        assert_eq!(p.ui.crop_scale, 2.0);

        assert!(reduce(
            &mut p,
            EditorCommand::SetKeyframeTrack {
                clipId: "a".into(),
                property: "x".into(),
                track: serde_json::json!({"keyframes": []}),
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::ClearKeyframesForClip { clipId: "a".into() }
        ));
        assert!(!p.keyframes_by_clip.contains_key("a"));
        assert!(reduce(
            &mut p,
            EditorCommand::AddMarker {
                marker: crate::model::TimelineMarker {
                    id: "m".into(),
                    time_ms: 10.0,
                    end_time_ms: None,
                    label: "m".into(),
                    color: crate::model::MarkerColor::Color1,
                    marker_type: "sequence".into(),
                    clip_id: None,
                    notes: None,
                },
            }
        ));
        assert!(reduce(&mut p, EditorCommand::ClearMarkers));
        assert!(p.timeline_markers.is_empty());

        assert!(reduce(
            &mut p,
            EditorCommand::ApplyEffect {
                clipId: "a".into(),
                effect: crate::model::AppliedEffect {
                    id: "e".into(),
                    kind: "blur".into(),
                    params: serde_json::json!({}),
                    enabled: false,
                },
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::ToggleEffect {
                clipId: "a".into(),
                effectId: "e".into(),
                enabled: true
            }
        ));
        assert!(p.clips["a"].applied_effects[0].enabled);
        assert!(!reduce(
            &mut p,
            EditorCommand::ToggleEffect {
                clipId: "a".into(),
                effectId: "missing".into(),
                enabled: true
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::RemoveEffect {
                clipId: "a".into(),
                effectId: "e".into()
            }
        ));
        assert!(p.clips["a"].applied_effects.is_empty());
        assert!(reduce(
            &mut p,
            EditorCommand::UnlinkClips {
                clipIds: vec!["a".into()]
            }
        ));
        assert!(p.clips["a"].link_group_id.is_none());
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateTrack {
                trackId: "t1".into(),
                locked: Some(true),
                muted: None,
                hidden: None,
                name: Some("Main".into()),
                order: None,
                pairedTrackId: None,
            }
        ));
        assert!(p.tracks["t1"].locked);
        assert_eq!(p.tracks["t1"].name, "Main");

        p.uploads.push(crate::model::UploadedFile {
            id: "u".into(),
            file_name: "u.mp4".into(),
            file_path: "C:/u.mp4".into(),
            file_size: 1,
            content_type: "video/mp4".into(),
            upload_type: crate::model::UploadType::Video,
            object_url: "file:///u.mp4".into(),
            status: "ready".into(),
            progress: 100.0,
            created_at: 0,
            duration: None,
            width: None,
            height: None,
            fps: None,
            color: None,
            folder_id: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: None,
            source_url: None,
        });
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateUpload {
                id: "u".into(),
                patch: serde_json::json!({"status": "done"}),
            }
        ));
        assert_eq!(p.uploads[0].status, "done");
        assert!(reduce(
            &mut p,
            EditorCommand::RemoveUpload { id: "u".into() }
        ));
        assert!(p.uploads.is_empty());
        p.folders.push(crate::model::ProjectFolder {
            id: "f".into(),
            name: "f".into(),
            created_at: 0,
        });
        p.media_assets.push(crate::model::MediaAsset {
            id: "m".into(),
            name: "m".into(),
            kind: "video".into(),
            duration: None,
            width: None,
            height: None,
            fps: None,
            probe: None,
            persist_status: None,
            asset_ref: None,
            decode_strategy: None,
            native_path: None,
            source_url: None,
            provenance: None,
        });
        assert!(reduce(&mut p, EditorCommand::ClearUploads));
        assert!(p.uploads.is_empty() && p.folders.is_empty() && p.media_assets.is_empty());
    }

    #[test]
    fn remaining_n36_gaps_have_direct_parity_evidence() {
        let mut p = create_empty_project_without_lanes("t");
        assert!(reduce(
            &mut p,
            EditorCommand::AddMediaAsset {
                asset: crate::model::MediaAsset {
                    id: "new".into(),
                    name: "new".into(),
                    kind: "video".into(),
                    duration: None,
                    width: None,
                    height: None,
                    fps: None,
                    probe: None,
                    persist_status: None,
                    asset_ref: None,
                    decode_strategy: None,
                    native_path: None,
                    source_url: None,
                    provenance: None,
                },
            }
        ));
        assert_eq!(p.media_assets[0].id, "new");

        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("src", 5),
            },
        );
        p.tracks.get_mut("src").unwrap().name = "V5".into();
        assert!(reduce(
            &mut p,
            EditorCommand::InsertTrackAbove {
                sourceTrackId: "src".into()
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::InsertTrackBelow {
                sourceTrackId: "src".into()
            }
        ));
        let seq = p.sequences[&p.root_sequence_id].clone();
        assert_eq!(seq.track_ids.len(), 3);
        assert_eq!(p.tracks[&seq.track_ids[0]].name, "V4");
        assert_eq!(p.tracks[&seq.track_ids[2]].name, "V6");
        assert_eq!(seq.track_ids[1], "src");

        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 10),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 1000.0),
                trackId: Some("t1".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("b", 0.0, 1000.0),
                trackId: Some("t1".into()),
            },
        );
        assert!(!reduce(
            &mut p,
            EditorCommand::LinkClips {
                clipIds: vec!["a".into()]
            }
        ));
        assert!(p.clips["a"].link_group_id.is_none());
        assert!(reduce(
            &mut p,
            EditorCommand::LinkClips {
                clipIds: vec!["a".into(), "b".into()]
            }
        ));
        assert_eq!(p.clips["a"].link_group_id, p.clips["b"].link_group_id);

        assert!(reduce(
            &mut p,
            EditorCommand::ApplyEffect {
                clipId: "a".into(),
                effect: crate::model::AppliedEffect {
                    id: "e1".into(),
                    kind: "blur".into(),
                    params: serde_json::json!({"v": 1}),
                    enabled: true,
                },
            }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::ApplyEffect {
                clipId: "a".into(),
                effect: crate::model::AppliedEffect {
                    id: "e1".into(),
                    kind: "blur".into(),
                    params: serde_json::json!({"v": 2}),
                    enabled: true,
                },
            }
        ));
        assert_eq!(p.clips["a"].applied_effects[0].params["v"], 1);

        assert!(reduce(
            &mut p,
            EditorCommand::SetCanvas {
                width: 640,
                height: 480
            }
        ));
        assert_eq!(
            (
                p.sequences[&p.root_sequence_id].canvas.width,
                p.sequences[&p.root_sequence_id].canvas.height
            ),
            (640, 480)
        );
        assert!(reduce(
            &mut p,
            EditorCommand::SetPlayhead { timeMs: 5000.0 }
        ));
        assert_eq!(p.ui.playhead_time, 1000.0);

        let before_duration = p.sequences[&p.root_sequence_id].duration;
        assert!(reduce(
            &mut p,
            EditorCommand::TrimClip {
                clipId: "a".into(),
                display: TimeRange {
                    from: 100.0,
                    to: 900.0
                },
                trim: None,
            }
        ));
        assert_eq!(
            (p.clips["a"].display.from, p.clips["a"].display.to),
            (100.0, 900.0)
        );
        assert!(reduce(
            &mut p,
            EditorCommand::UpdateClip {
                clipId: "a".into(),
                details: Some(serde_json::json!({"note": "x"})),
                transform: None,
                display: None,
                trim: None,
                name: Some("renamed".into()),
                appliedEffects: None,
            }
        ));
        assert_eq!(p.clips["a"].name, "renamed");
        assert_eq!(p.sequences[&p.root_sequence_id].duration, before_duration);

        p.transitions.insert(
            "tr1".into(),
            crate::model::Transition {
                id: "tr1".into(),
                kind: "fade".into(),
                outgoing_clip_id: "a".into(),
                incoming_clip_id: None,
                placement: crate::model::TransitionPlacement::Out,
                duration_ms: 100.0,
                alignment: crate::model::TransitionAlignment::Center,
                easing: crate::model::TransitionEasing::Linear,
                params: HashMap::new(),
                reverse: false,
                handles: crate::model::TransitionHandles::default(),
            },
        );
        p.clips.get_mut("a").unwrap().details =
            serde_json::json!({"volume": 100, "transition": {"id": "tr1"}});
        assert!(reduce(
            &mut p,
            EditorCommand::RemoveTransition {
                transitionId: "tr1".into()
            }
        ));
        assert!(!p.transitions.contains_key("tr1"));
        assert!(p.clips["a"].details.get("transition").is_none());
        assert_eq!(p.clips["a"].details["volume"], 100);

        assert!(reduce(
            &mut p,
            EditorCommand::AddMarker {
                marker: crate::model::TimelineMarker {
                    id: "m".into(),
                    time_ms: 5.0,
                    end_time_ms: None,
                    label: "m".into(),
                    color: crate::model::MarkerColor::Color2,
                    marker_type: "sequence".into(),
                    clip_id: None,
                    notes: None,
                },
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::SetSelection {
                clipIds: vec!["a".into()]
            }
        ));
        assert!(reduce(&mut p, EditorCommand::SetPlaying { playing: true }));
        assert!(reduce(&mut p, EditorCommand::SetPlayhead { timeMs: 10.0 }));
        assert!(reduce(&mut p, EditorCommand::ClearAll));
        assert!(p.clips.is_empty());
        assert!(p.tracks.is_empty());
        assert!(p.sequences.is_empty());
        assert!(p.transitions.is_empty());
        assert!(p.timeline_markers.is_empty());
        assert!(p.ui.selection.is_empty());
        assert_eq!(p.ui.playhead_time, 0.0);
        assert!(!p.ui.is_playing);
    }

    // -----------------------------------------------------------------------
    // §10.1 — new command arms (2026-09-18)
    // -----------------------------------------------------------------------

    fn seeded() -> Project {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack {
                track: track("t1", 0),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 2000.0),
                trackId: Some("t1".into()),
            },
        );
        p
    }

    /// §1 #10: CLEAR_ALL must clear the live marker array AND the dead map.
    #[test]
    fn clear_all_clears_both_marker_stores() {
        let mut p = seeded();
        reduce(
            &mut p,
            EditorCommand::AddMarker {
                marker: crate::model::TimelineMarker {
                    id: "m1".into(),
                    time_ms: 500.0,
                    end_time_ms: None,
                    label: "Cue".into(),
                    color: crate::model::MarkerColor::Color1,
                    marker_type: "sequence".into(),
                    clip_id: None,
                    notes: None,
                },
            },
        );
        p.markers
            .insert("legacy".into(), serde_json::json!({"id": "legacy"}));
        assert_eq!(p.timeline_markers.len(), 1);
        assert_eq!(p.markers.len(), 1);
        assert!(reduce(&mut p, EditorCommand::ClearAll));
        assert!(p.timeline_markers.is_empty(), "live markers cleared");
        assert!(p.markers.is_empty(), "dead markers map cleared");
    }

    #[test]
    fn keyframe_add_replaces_same_time_and_sorts() {
        let mut p = seeded();
        assert!(reduce(
            &mut p,
            EditorCommand::KeyframeAdd {
                clipId: "a".into(),
                property: "opacity".into(),
                timeMs: 500.0,
                value: serde_json::json!(40.0),
                interpolation: None,
                keyframeId: Some("k2".into()),
            }
        ));
        assert!(reduce(
            &mut p,
            EditorCommand::KeyframeAdd {
                clipId: "a".into(),
                property: "opacity".into(),
                timeMs: 100.0,
                value: serde_json::json!(10.0),
                interpolation: None,
                keyframeId: Some("k1".into()),
            }
        ));
        let times: Vec<f64> = p.keyframes_by_clip["a"]["opacity"]["keyframes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["time"].as_f64().unwrap())
            .collect();
        assert_eq!(times, vec![100.0, 500.0], "track stays time-sorted");

        // Same-time add REPLACES (TS add semantics), it does not append.
        assert!(reduce(
            &mut p,
            EditorCommand::KeyframeAdd {
                clipId: "a".into(),
                property: "opacity".into(),
                timeMs: 500.0,
                value: serde_json::json!(90.0),
                interpolation: None,
                keyframeId: Some("k2b".into()),
            }
        ));
        let arr = p.keyframes_by_clip["a"]["opacity"]["keyframes"]
            .as_array()
            .unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[1]["value"].as_f64().unwrap(), 90.0);
    }

    /// GATE 3B.1 (audit N11, BLOCKER) — the clip-local domain of `KEYFRAME_ADD`.
    ///
    /// The command's `timeMs` is **already clip-local**. The frozen UI converts
    /// at its own boundary (`getClipLocalTimeMs` = `max(0, playhead - display.from)`,
    /// `engine/clip-time.ts:39-44`), so the reducer must store the value
    /// **verbatim**.
    ///
    /// This is the half of the contract that catches a *double* conversion. If
    /// anyone "fixes" the audit finding here by subtracting `display.from` again
    /// (`keyframe_ops::add_builtin_keyframe_at_timeline` does exactly that, and
    /// has no production caller), a playhead at 1500 on a clip starting at 1000
    /// would arrive as 500 and be stored as `max(0, 500 - 1000) = 0` — every
    /// keyframe on every offset clip collapsing to time 0, silently.
    #[test]
    fn keyframe_add_stores_the_clip_local_time_verbatim() {
        let mut p = seeded();
        // `seeded()` only has clip "a" at display.from = 0, which cannot expose an
        // offset bug: subtracting 0 is a no-op. Add a clip that starts at 1000.
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("off", 1000.0, 3000.0),
                trackId: Some("t1".into()),
            },
        );

        // Playhead 1500 on a clip starting at 1000 -> the UI sends 500.
        assert!(reduce(
            &mut p,
            EditorCommand::KeyframeAdd {
                clipId: "off".into(),
                property: "opacity".into(),
                timeMs: 500.0,
                value: serde_json::json!(40.0),
                interpolation: None,
                keyframeId: Some("kf".into()),
            }
        ));

        let times: Vec<f64> = p.keyframes_by_clip["off"]["opacity"]["keyframes"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["time"].as_f64().unwrap())
            .collect();
        assert_eq!(
            times,
            vec![500.0],
            "the reducer must store the clip-local value verbatim — re-applying the \
             clip offset here would collapse offset-clip keyframes to 0"
        );
    }

    #[test]
    fn keyframe_commands_guard_missing_clip_and_missing_key() {
        let mut p = seeded();
        assert!(!reduce(
            &mut p,
            EditorCommand::KeyframeAdd {
                clipId: "nope".into(),
                property: "opacity".into(),
                timeMs: 0.0,
                value: serde_json::json!(1.0),
                interpolation: None,
                keyframeId: None,
            }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::KeyframeRemove {
                clipId: "a".into(),
                property: "opacity".into(),
                keyframeId: "missing".into(),
            }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::KeyframeUpdate {
                clipId: "a".into(),
                property: "opacity".into(),
                keyframeId: "missing".into(),
                value: Some(serde_json::json!(1.0)),
                interpolation: None,
            }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::KeyframeMove {
                clipId: "a".into(),
                property: "opacity".into(),
                keyframeId: "missing".into(),
                timeMs: 10.0,
            }
        ));
        // Nothing was created by the rejected edits.
        assert!(p.keyframes_by_clip.is_empty());
    }

    #[test]
    fn keyframe_update_remove_move_round_trip() {
        let mut p = seeded();
        reduce(
            &mut p,
            EditorCommand::KeyframeAdd {
                clipId: "a".into(),
                property: "scale".into(),
                timeMs: 0.0,
                value: serde_json::json!(100.0),
                interpolation: None,
                keyframeId: Some("k1".into()),
            },
        );
        assert!(reduce(
            &mut p,
            EditorCommand::KeyframeUpdate {
                clipId: "a".into(),
                property: "scale".into(),
                keyframeId: "k1".into(),
                value: Some(serde_json::json!(250.0)),
                interpolation: Some("hold".into()),
            }
        ));
        let k = &p.keyframes_by_clip["a"]["scale"]["keyframes"][0];
        assert_eq!(k["value"].as_f64().unwrap(), 250.0);
        assert_eq!(k["interpolation"], "hold");

        assert!(reduce(
            &mut p,
            EditorCommand::KeyframeMove {
                clipId: "a".into(),
                property: "scale".into(),
                keyframeId: "k1".into(),
                timeMs: 800.0,
            }
        ));
        assert_eq!(
            p.keyframes_by_clip["a"]["scale"]["keyframes"][0]["time"]
                .as_f64()
                .unwrap(),
            800.0
        );

        assert!(reduce(
            &mut p,
            EditorCommand::KeyframeRemove {
                clipId: "a".into(),
                property: "scale".into(),
                keyframeId: "k1".into(),
            }
        ));
        assert!(p.keyframes_by_clip["a"]["scale"]["keyframes"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    #[test]
    fn mask_add_update_remove_on_clip_bag() {
        let mut p = seeded();
        let oval = serde_json::json!({
            "id": "m1", "enabled": true, "type": "oval",
            "centerX": 540.0, "centerY": 960.0, "radiusX": 108.0, "radiusY": 192.0
        });
        assert!(reduce(
            &mut p,
            EditorCommand::MaskAdd {
                clipId: "a".into(),
                mask: oval.clone(),
                effectId: None,
            }
        ));
        let arr = p.clips["a"].details["masks"]["masks"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], "m1");
        assert_eq!(arr[0]["type"], "oval");

        // Duplicate id is rejected (guards keep the bag addressable).
        assert!(!reduce(
            &mut p,
            EditorCommand::MaskAdd {
                clipId: "a".into(),
                mask: oval.clone(),
                effectId: None,
            }
        ));

        let mut moved = oval.clone();
        moved["centerX"] = serde_json::json!(270.0);
        assert!(reduce(
            &mut p,
            EditorCommand::MaskUpdate {
                clipId: "a".into(),
                maskId: "m1".into(),
                mask: moved,
                effectId: None,
            }
        ));
        let arr = p.clips["a"].details["masks"]["masks"].as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert!((arr[0]["x"].as_f64().unwrap() - 0.25).abs() < 1e-9);

        assert!(reduce(
            &mut p,
            EditorCommand::MaskRemove {
                clipId: "a".into(),
                maskId: "m1".into(),
                effectId: None,
            }
        ));
        assert!(p.clips["a"].details["masks"]["masks"]
            .as_array()
            .unwrap()
            .is_empty());
    }

    /// `< 3` custom points and a missing effect both reject without mutating.
    #[test]
    fn mask_add_rejects_invalid_geometry_and_missing_effect() {
        let mut p = seeded();
        let bad = serde_json::json!({
            "id": "m1", "enabled": true, "type": "custom",
            "points": [{"x": 0.0, "y": 0.0}, {"x": 1.0, "y": 1.0}]
        });
        assert!(!reduce(
            &mut p,
            EditorCommand::MaskAdd {
                clipId: "a".into(),
                mask: bad,
                effectId: None,
            }
        ));
        assert!(p.clips["a"].details.get("masks").is_none());

        assert!(!reduce(
            &mut p,
            EditorCommand::MaskAdd {
                clipId: "a".into(),
                mask: serde_json::json!({
                    "id": "m2", "enabled": true, "type": "oval",
                    "centerX": 0.0, "centerY": 0.0, "radiusX": 1.0, "radiusY": 1.0
                }),
                effectId: Some("no-such-effect".into()),
            }
        ));
    }

    /// §2 rectangle: SHAPE_ADD only accepts a real Shape and fills the keys
    /// `render_shape` reads.
    #[test]
    fn shape_add_requires_shape_type_and_fills_render_fields() {
        let mut p = seeded();
        let mut shape = clip("s1", 0.0, 5000.0);
        shape.clip_type = ClipType::Shape;
        shape.details = serde_json::json!({});
        assert!(reduce(
            &mut p,
            EditorCommand::ShapeAdd {
                clip: shape,
                trackId: Some("t1".into()),
            }
        ));
        let d = &p.clips["s1"].details;
        assert_eq!(d["backgroundColor"], "#808080");
        assert_eq!(d["borderRadius"].as_f64().unwrap(), 0.0);
        assert_eq!(d["width"].as_f64().unwrap(), 100.0);
        assert_eq!(d["height"].as_f64().unwrap(), 100.0);
        assert!(p.tracks["t1"].clip_ids.contains(&"s1".to_string()));

        // A non-shape payload must not slip through this path.
        let mut text = clip("s2", 0.0, 5000.0);
        text.clip_type = ClipType::Text;
        assert!(!reduce(
            &mut p,
            EditorCommand::ShapeAdd {
                clip: text,
                trackId: Some("t1".into()),
            }
        ));
        assert!(!p.clips.contains_key("s2"));
    }

    /// Store-local clipboard commands are safe no-ops on the reducer path.
    #[test]
    fn store_local_commands_are_reducer_noops() {
        let mut p = seeded();
        let before = p.clone();
        assert!(!reduce(
            &mut p,
            EditorCommand::CopySelection {
                clipIds: vec!["a".into()]
            }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::PasteAtPlayhead { playheadMs: None }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::CutSelection {
                clipIds: vec!["a".into()]
            }
        ));
        assert!(!reduce(
            &mut p,
            EditorCommand::EffectPaste { clipId: "a".into() }
        ));
        assert_eq!(p, before);
    }
}
