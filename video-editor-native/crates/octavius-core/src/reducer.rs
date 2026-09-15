//! Reducer — TS-EXACT port of `engine-core.ts` reducer branches.
//!
//! TS source: `video-editor/src/features/editor/engine/engine-core.ts`
//! reducer switch. Semantics preserved:
//! - Time = `display{from,to}` + `trim{from,to}` (absolute, NOT deltas).
//! - `ADD_CLIP` registers id in track `clipIds` + sequence duration update.
//! - `REMOVE_TRACK` drops its clips; `DELETE_*` prune track `clipIds` +
//!   selection + transitions touching the clip.
//! - Linking = shared `linkGroupId`; `MOVE_CLIP` shifts same-group siblings
//!   by the same delta (media-toolbar/linked-group behavior).
//! - `SPLIT_CLIP` no-ops outside (from,to); halves share trim proportionally.
//! - `SET_SELECTION`/playhead-only changes never touch history (the store
//!   skips them; see `history.rs` + `is_undoable()`).
//! - Volume/opacity canonical locations (details.volume % / transform.opacity).
//!
//! NOTE: destructured payload bindings keep TS camelCase (`trackId`, `newStart`)
//! for wire parity (non_snake_case allowed at file scope for this reason only).

#![allow(non_snake_case)]

use crate::commands::{
    EditorCommand, PartialTimeRange, TransformPatch, TrimEdge, TrimRecovery,
};
use crate::model::{
    Clip, ClipType, CropSize, Position, Project, TimeRange, Track, TrackGroup, TrackType,
    Transition, TransitionAlignment, TransitionPlacement, UploadedFile,
};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

/// Applies one command. Returns true if state changed.
pub fn reduce(project: &mut Project, cmd: EditorCommand) -> bool {
    match cmd {
        EditorCommand::LoadProject(_) => false, // full replace handled by loader
        EditorCommand::AddTrack(track) => {
            if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                if !seq.track_ids.contains(&track.id) {
                    seq.track_ids.push(track.id.clone());
                }
            }
            project.tracks.insert(track.id.clone(), track);
            true
        }
        EditorCommand::RemoveTrack { trackId } => {
            let removed = project.tracks.remove(&trackId);
            if removed.is_none() {
                return false;
            }
            let doomed: Vec<String> = project
                .clips
                .values()
                .filter(|c| c.track_id == trackId)
                .map(|c| c.id.clone())
                .collect();
            for id in doomed {
                remove_clip_everywhere(project, &id);
            }
            for seq in project.sequences.values_mut() {
                seq.track_ids.retain(|t| t != &trackId);
            }
            true
        }
        EditorCommand::UpdateTrack { trackId, locked, muted, hidden, name, order, pairedTrackId } => {
            if let Some(t) = project.tracks.get_mut(&trackId) {
                if let Some(v) = locked { t.locked = v; }
                if let Some(v) = muted { t.muted = v; }
                if let Some(v) = hidden { t.hidden = v; }
                if let Some(v) = name { t.name = v; }
                if let Some(v) = order { t.order = v; }
                if let Some(v) = pairedTrackId { t.paired_track_id = Some(v); }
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
            if let Some(t) = project.tracks.get_mut(&tid) {
                if !t.clip_ids.contains(&clip.id) {
                    t.clip_ids.push(clip.id.clone());
                }
            }
            let mut clip = clip;
            clip.track_id = tid;
            project.clips.insert(clip.id.clone(), clip);
            refresh_sequence_duration(project);
            true
        }
        EditorCommand::DeleteClip { clipIds } => delete_clips_linked(project, clipIds),
        EditorCommand::ClearAll => {
            let had = !project.clips.is_empty();
            let ids: Vec<String> = project.clips.keys().cloned().collect();
            for id in ids {
                remove_clip_everywhere(project, &id);
            }
            project.ui.selection.clear();
            had
        }
        EditorCommand::SplitClip { clipId, splitTimeMs } => split_clip(project, &clipId, splitTimeMs),
        EditorCommand::CloneClip { clipId } => clone_clip(project, &clipId),
        EditorCommand::LinkClips { clipIds } => {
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
        EditorCommand::MergeClips { .. } => false, // N4: merge math from mappers.ts
        EditorCommand::UnmergeClip { clipId } => unmerge_clip(project, &clipId),
        EditorCommand::MoveClip { clipId, newStart, newTrackId } => {
            move_clip(project, &clipId, newStart, newTrackId.as_deref())
        }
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
        EditorCommand::TrimClip { clipId, display, trim } => {
            if let Some(c) = project.clips.get_mut(&clipId) {
                c.display = display;
                if let Some(t) = trim {
                    c.trim = t;
                }
                refresh_sequence_duration(project);
                true
            } else {
                false
            }
        }
        EditorCommand::TrimClipEdge { clipId, edge, newTrim, ripple, recovery } => {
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
            if let Some(c) = project.clips.get_mut(&clipId) {
                if let Some(e) = c.applied_effects.iter_mut().find(|e| e.id == effect.id) {
                    *e = effect;
                } else {
                    c.applied_effects.push(effect.clone());
                    if !c.effect_ids.contains(&effect.id) {
                        c.effect_ids.push(effect.id);
                    }
                }
                true
            } else {
                false
            }
        }
        EditorCommand::RemoveEffect { clipId, effectId } => {
            if let Some(c) = project.clips.get_mut(&clipId) {
                let n = c.applied_effects.len();
                c.applied_effects.retain(|e| e.id != effectId);
                c.effect_ids.retain(|id| id != &effectId);
                n != c.applied_effects.len()
            } else {
                false
            }
        }
        EditorCommand::UpdateEffect { clipId, effectId, params } => {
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
        EditorCommand::ToggleEffect { clipId, effectId, enabled } => {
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
        // Transitions are top-level records (TS `state.transitions`).
        EditorCommand::ApplyTransition { transition } => {
            project.transitions.insert(transition.id.clone(), transition);
            true
        }
        EditorCommand::RemoveTransition { transitionId } => {
            project.transitions.remove(&transitionId).is_some()
        }
        EditorCommand::UpdateTransition { transitionId, changes } => {
            if let Some(t) = project.transitions.get_mut(&transitionId) {
                let merged = shallow_merge_value(&serde_json::to_value(&*t).unwrap_or(Value::Null), &changes);
                if let Ok(next) = serde_json::from_value(merged) {
                    *t = next;
                    true
                } else {
                    false
                }
            } else {
                false
            }
        }
        EditorCommand::SetSelection { clipIds } => {
            project.ui.selection = clipIds;
            true
        }
        EditorCommand::SetPlayhead { timeMs } => {
            project.ui.playhead_time = timeMs.max(0.0);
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
            project.ui.mark_in = timeMs;
            true
        }
        EditorCommand::SetMarkOut { timeMs } => {
            project.ui.mark_out = timeMs;
            true
        }
        EditorCommand::ClearMarks => {
            project.ui.mark_in = None;
            project.ui.mark_out = None;
            true
        }
        EditorCommand::SetZoom { zoom } => {
            project.ui.zoom = zoom.clamp(0.1, 32.0);
            true
        }
        EditorCommand::SetScroll { scrollX, scrollY } => {
            if let Some(x) = scrollX {
                project.ui.scroll_x = x.max(0.0);
            }
            if let Some(y) = scrollY {
                project.ui.scroll_y = y.max(0.0);
            }
            true
        }
        EditorCommand::SetTool { tool } => {
            project.ui.active_tool = tool;
            true
        }
        EditorCommand::SetCanvas { width, height } => {
            if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                seq.canvas.width = width;
                seq.canvas.height = height;
            }
            true
        }
        EditorCommand::SetFps { fps } => {
            if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                seq.fps = fps;
            }
            true
        }
        EditorCommand::SetClipLabel { clipId, label } => {
            if let Some(c) = project.clips.get_mut(&clipId) {
                c.label = label;
                true
            } else {
                false
            }
        }
        EditorCommand::SetLayout(patch) => {
            apply_layout_patch(project, &patch);
            true
        }
        EditorCommand::SetGlobalGrading { enabled, params } => {
            if let Some(v) = enabled { project.global_grading.enabled = v; }
            if let Some(p) = params { project.global_grading.params = deep_merge_value(&project.global_grading.params, &p); }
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
            let Some(clip) = project.clips.get_mut(&clipId) else { return false };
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
        EditorCommand::SetCropState { fileLoading, step, scale, size } => {
            if let Some(v) = fileLoading { project.ui.crop_file_loading = v; }
            if let Some(v) = step { project.ui.crop_step = v; }
            if let Some(v) = scale { project.ui.crop_scale = v; }
            if let Some(v) = size { project.ui.crop_size = v; }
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
            project.ui.crop_size = CropSize { width: 0, height: 0 };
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
            if let Some(v) = projectId { project.ui.project_id = v; }
            if let Some(v) = exporting { project.ui.exporting = v; }
            if let Some(v) = exportType { project.ui.export_type = v; }
            if let Some(v) = exportProgress { project.ui.export_progress = v; }
            if let Some(v) = exportOutput {
                project.ui.export_output = if v.is_null() { None } else { Some(v) };
            }
            if let Some(v) = displayProgressModal { project.ui.display_progress_modal = v; }
            if let Some(v) = exportStage { project.ui.export_stage = v; }
            if let Some(v) = exportDetail { project.ui.export_detail = v; }
            if let Some(v) = exportElapsedMs { project.ui.export_elapsed_ms = v as u64; }
            if let Some(v) = exportEstimatedMs { project.ui.export_estimated_ms = v as u64; }
            if let Some(v) = exportTotalFrames { project.ui.export_total_frames = v as u64; }
            if let Some(v) = exportCurrentFrame { project.ui.export_current_frame = v as u64; }
            true
        }
        EditorCommand::SetFolderState { valueFolder, folderVideos } => {
            if let Some(v) = valueFolder { project.ui.value_folder = v; }
            if let Some(v) = folderVideos { project.ui.folder_videos = v; }
            true
        }
        EditorCommand::AddUpload { upload } => {
            project.uploads.insert(0, upload);
            true
        }
        EditorCommand::UpdateUpload { id, patch } => {
            if let Some(u) = project.uploads.iter_mut().find(|u| u.id == id) {
                let merged = shallow_merge_value(&serde_json::to_value(&*u).unwrap_or(Value::Null), &patch);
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
        EditorCommand::SetKeyframeTrack { clipId, property, track } => {
            let clip_entry = project.keyframes_by_clip.entry(clipId).or_insert(Value::Object(Map::new()));
            if !clip_entry.is_object() { *clip_entry = Value::Object(Map::new()); }
            if let Some(obj) = clip_entry.as_object_mut() { obj.insert(property, track); }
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
                    serde_json::to_value(&*m).ok().and_then(|v| v.as_object().cloned()),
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
        EditorCommand::ApplySegmentCache { clipIds, cacheId, compositionHash } => {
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
        EditorCommand::SetGuides { visible, composition, aspectRatio, safeZone, customOverlay } => {
            let mut next = project.ui.guides.as_object().cloned().unwrap_or_default();
            if let Some(v) = visible { next.insert("visible".into(), Value::Bool(v)); }
            merge_partial_object(&mut next, "composition", composition);
            merge_partial_object(&mut next, "aspectRatio", aspectRatio);
            if let Some(safe) = safeZone {
                let mut current_safe = next.get("safeZone").and_then(Value::as_object).cloned().unwrap_or_default();
                for (k, v) in safe.as_object().cloned().unwrap_or_default() {
                    if k != "visibleKinds" {
                        current_safe.insert(k, v);
                    } else {
                        let mut kinds = current_safe.get("visibleKinds").and_then(Value::as_object).cloned().unwrap_or_default();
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
        EditorCommand::RippleDelete { regions, scope, preserveLinkedSync } => {
            crate::ripple_delete::apply_ripple_delete(
                project,
                crate::ripple_delete::RippleOperation {
                    regions,
                    scope,
                    preserve_linked_sync: preserveLinkedSync,
                },
            )
        }
        EditorCommand::Undo | EditorCommand::Redo => false, // history.rs owns these
    }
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
    let mut current = target.get(key).and_then(Value::as_object).cloned().unwrap_or_default();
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

    let mut new_clip_ids: Vec<String> =
        track.clip_ids.iter().filter(|id| id.as_str() != clip_id).cloned().collect();
    let first_child = &children[0];
    let insert_idx = new_clip_ids
        .iter()
        .position(|id| project.clips.get(id).map(|c| c.display.from > first_child.display.from).unwrap_or(false))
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
        return (clip.insertion_in.unwrap_or(f64::NEG_INFINITY), f64::INFINITY);
    }
    let hi = clip.insertion_out.unwrap_or_else(|| hard_bounds_ms(clip).1);
    let lo = clip.insertion_in.unwrap_or(0.0);
    (lo, hi)
}

fn clamp_trim_value(trim: TimeRange, lo: f64, hi: f64) -> TimeRange {
    let to = trim.to.max(trim.from + MIN_CLIP_MS).min(hi);
    let from = trim.from.max(lo).min(to - MIN_CLIP_MS);
    TimeRange { from, to: to.max(from + MIN_CLIP_MS) }
}

fn clip_playback_rate(clip: &Clip) -> f64 {
    let raw = clip.details.get("playbackRate").and_then(Value::as_f64);
    let value = match raw {
        Some(v) if v != 0.0 && !v.is_nan() => v,
        _ => 1.0,
    };
    value.max(0.0625)
}

fn available_outgoing_handle(clip: &Clip) -> f64 {
    let rate = clip_playback_rate(clip);
    let source_visible_end =
        clip.trim.from + (clip.display.to - clip.display.from) * rate;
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
    if matches!(placement, TransitionPlacement::In | TransitionPlacement::Out) {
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
    if matches!(placement, TransitionPlacement::In | TransitionPlacement::Out) {
        if clip_duration <= 0.0 {
            return 0.0;
        }
        return requested.min(clip_duration).max(0.0);
    }
    let (left, right) = effective_transition_sources(placement, alignment, left, right, clip_duration);
    match alignment {
        TransitionAlignment::Center => requested.min(2.0 * left.min(right)).max(0.0),
        TransitionAlignment::Start => requested.min(right).max(0.0),
        TransitionAlignment::End => requested.min(left).max(0.0),
    }
}

fn clone_with_time(clip: &Clip, trim: TimeRange, display: TimeRange) -> Clip {
    Clip { trim, display, ..clip.clone() }
}

fn compute_trim_edge(
    project: &Project,
    clip_id: &str,
    edge: TrimEdge,
    new_trim: TimeRange,
    ripple: bool,
    recovery: Option<TrimRecovery>,
) -> (HashMap<String, Clip>, HashMap<String, Transition>, Vec<String>) {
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
        from = clamp_trim_value(TimeRange { from: new_trim.from, to: primary.trim.to }, bounds.0, bounds.1).from;
        to = primary.trim.to;
    } else {
        to = clamp_trim_value(TimeRange { from: primary.trim.from, to: new_trim.to }, bounds.0, bounds.1).to;
        from = primary.trim.from;
    }
    let mut new_duration = (to - from).max(MIN_CLIP_MS);
    let new_display = if anchor_left {
        TimeRange { from: primary.display.from, to: primary.display.from + new_duration }
    } else {
        let max_window = primary.display.to;
        if new_duration > max_window {
            new_duration = max_window.max(MIN_CLIP_MS);
            let re = clamp_trim_value(TimeRange { from: to - new_duration, to }, bounds.0, bounds.1);
            from = re.from;
            to = re.to;
            new_duration = to - from;
        }
        TimeRange { from: primary.display.to - new_duration, to: primary.display.to }
    };

    let mut updated = HashMap::new();
    updated.insert(primary.id.clone(), clone_with_time(&primary, TimeRange { from, to }, new_display));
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
                ofrom = clamp_trim_value(TimeRange { from: other.trim.from + delta, to: other.trim.to }, b.0, b.1).from;
                oto = other.trim.to;
            } else {
                oto = clamp_trim_value(TimeRange { from: other.trim.from, to: other.trim.to + delta }, b.0, b.1).to;
                ofrom = other.trim.from;
            }
            let mut owin = (oto - ofrom).max(MIN_CLIP_MS);
            let odisplay = if anchor_left {
                TimeRange { from: other.display.from, to: other.display.from + owin }
            } else {
                let max_w = other.display.to;
                if owin > max_w {
                    owin = max_w.max(MIN_CLIP_MS);
                    let re = clamp_trim_value(TimeRange { from: oto - owin, to: oto }, b.0, b.1);
                    ofrom = re.from;
                    oto = re.to;
                    owin = oto - ofrom;
                }
                TimeRange { from: other.display.to - owin, to: other.display.to }
            };
            updated.insert(id.clone(), clone_with_time(other, TimeRange { from: ofrom, to: oto }, odisplay));
        }
    }

    if ripple && delta != 0.0 {
        let anchor = primary.display.to;
        let snapshot: Vec<(String, Clip)> = project.clips.iter().map(|(id,c)| (id.clone(), c.clone())).collect();
        for (id, other) in snapshot {
            if updated.contains_key(&id) || other.display.from < anchor {
                continue;
            }
            let duration = other.display.to - other.display.from;
            let display_from = (other.display.from + delta).max(0.0);
            let display_to = display_from + duration;
            updated.insert(id, clone_with_time(&other, other.trim, TimeRange { from: display_from, to: display_to }));
        }
    }

    let touched: HashSet<String> = updated.keys().cloned().collect();
    let mut updated_transitions = HashMap::new();
    let mut removed = Vec::new();
    for transition in project.transitions.values() {
        let involves = touched.contains(&transition.outgoing_clip_id)
            || transition.incoming_clip_id.as_ref().is_some_and(|id| touched.contains(id));
        if !involves {
            continue;
        }
        let outgoing = match updated.get(&transition.outgoing_clip_id) {
            Some(c) => Some(c.clone()),
            None => project.clips.get(&transition.outgoing_clip_id).cloned(),
        };
        let Some(outgoing) = outgoing else { continue };
        let incoming = transition.incoming_clip_id.as_ref().and_then(|id| {
            match updated.get(id) {
                Some(c) => Some(c.clone()),
                None => project.clips.get(id).cloned(),
            }
        });
        let left = available_outgoing_handle(&outgoing);
        let right = incoming.as_ref().map(available_incoming_handle).unwrap_or(0.0);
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

fn get_linked_clip_ids(project: &Project, clip_id: &str) -> Vec<String> {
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
    if let Some(v) = name { c.name = v.to_string(); }
    if let Some(v) = applied_effects { c.applied_effects = v.clone(); }
    if let Some(d) = display {
        if let Some(from) = d.from { c.display.from = from; }
        if let Some(to) = d.to { c.display.to = to; }
    }
    if let Some(t) = trim {
        if let Some(from) = t.from { c.trim.from = from; }
        if let Some(to) = t.to { c.trim.to = to; }
    }
    if let Some(t) = transform {
        if let Some(v) = t.x { c.transform.x = v; }
        if let Some(v) = t.y { c.transform.y = v; }
        if let Some(v) = t.scale_x { c.transform.scale_x = v; }
        if let Some(v) = t.scale_y { c.transform.scale_y = v; }
        if let Some(v) = t.rotate { c.transform.rotate = v; }
        if let Some(v) = t.opacity { c.transform.opacity = v; }
        if let Some(v) = t.flip_x { c.transform.flip_x = v; }
        if let Some(v) = t.flip_y { c.transform.flip_y = v; }
        if let Some(v) = t.anchor_x { c.transform.anchor_x = v; }
        if let Some(v) = t.anchor_y { c.transform.anchor_y = v; }
    }
    if let Some(d) = details {
        c.details = shallow_merge_value(&c.details, d);
        if let Some(obj) = c.details.as_object_mut() {
            obj.remove("appliedEffects");
        }
    }
    refresh_sequence_duration(project);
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
        .filter(|tr| tr.outgoing_clip_id == clip_id || tr.incoming_clip_id.as_deref() == Some(clip_id))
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
    if let Some(v) = patch.get("activeMenuItem") {
        ui.active_menu_item = v.as_str().map(|s| s.to_string());
    }
    for (key, slot) in [
        ("showMenuItem", &mut ui.show_menu_item as *mut bool),
        ("showControlItem", &mut ui.show_control_item as *mut bool),
        ("showToolboxItem", &mut ui.show_toolbox_item as *mut bool),
        ("drawerOpen", &mut ui.drawer_open as *mut bool),
        ("controItemDrawerOpen", &mut ui.contro_item_drawer_open as *mut bool),
        ("showVideoScopes", &mut ui.show_video_scopes as *mut bool),
    ] {
        if let Some(v) = patch.get(key).and_then(|v| v.as_bool()) {
            unsafe { *slot = v; }
        }
    }
    if let Some(v) = patch.get("activeToolboxItem") {
        ui.active_toolbox_item = v.as_str().map(|s| s.to_string());
    }
    if let Some(v) = patch.get("floatingControl") {
        ui.floating_control = v.as_str().map(|s| s.to_string());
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

fn insert_track_at(project: &mut Project, source_track_id: &str, delta: i32) -> bool {
    let src = match project.tracks.get(source_track_id) {
        Some(t) => t.clone(),
        None => return false,
    };
    let id = uuid::Uuid::new_v4().to_string();
    let track = Track {
        id: id.clone(),
        track_type: src.track_type.clone(),
        group: src.group.clone(),
        name: format!("{} (copy)", src.name),
        order: src.order + delta,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: Vec::new(),
        paired_track_id: None,
    };
    if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
        seq.track_ids.push(id.clone());
    }
    project.tracks.insert(id, track);
    true
}

fn clone_clip_to_new_lane(project: &mut Project, clip_id: &str, position: &str) -> bool {
    let src = match project.clips.get(clip_id) {
        Some(c) => c.clone(),
        None => return false,
    };
    let _ = position;
    let mut copy = src;
    copy.id = uuid::Uuid::new_v4().to_string();
    copy.link_group_id = None;
    let tid = copy.track_id.clone();
    if let Some(t) = project.tracks.get_mut(&tid) {
        t.clip_ids.push(copy.id.clone());
    }
    project.clips.insert(copy.id.clone(), copy);
    refresh_sequence_duration(project);
    true
}

fn clone_clip(project: &mut Project, clip_id: &str) -> bool {
    let src = match project.clips.get(clip_id) {
        Some(c) => c.clone(),
        None => return false,
    };
    let mut copy = src;
    copy.id = uuid::Uuid::new_v4().to_string();
    let dur = copy.duration_ms();
    copy.display.from += dur;
    copy.display.to += dur;
    copy.link_group_id = None;
    let tid = copy.track_id.clone();
    if let Some(t) = project.tracks.get_mut(&tid) {
        t.clip_ids.push(copy.id.clone());
    }
    project.clips.insert(copy.id.clone(), copy);
    refresh_sequence_duration(project);
    true
}

/// TS SPLIT_CLIP: left keeps [from,split), right [split,to); trim splits
/// proportionally; right offset shifts; guard no-ops outside the clip.
fn split_clip(project: &mut Project, clip_id: &str, split_time_ms: f64) -> bool {
    let src = match project.clips.get(clip_id) {
        Some(c) => c.clone(),
        None => return false,
    };
    if split_time_ms <= src.display.from || split_time_ms >= src.display.to {
        return false;
    }
    let frac = (split_time_ms - src.display.from) / src.duration_ms();
    let trim_mid = src.trim.from + (src.trim.to - src.trim.from) * frac;
    let mut left = src.clone();
    left.display.to = split_time_ms;
    left.trim.to = trim_mid;
    let mut right = src;
    right.id = uuid::Uuid::new_v4().to_string();
    right.display.from = split_time_ms;
    right.trim.from = trim_mid;
    right.link_group_id = None;
    let tid = right.track_id.clone();
    if let Some(t) = project.tracks.get_mut(&tid) {
        t.clip_ids.push(right.id.clone());
    }
    project.clips.insert(left.id.clone(), left);
    project.clips.insert(right.id.clone(), right);
    refresh_sequence_duration(project);
    true
}

/// TS MOVE_CLIP: linked siblings (same linkGroupId) shift by the same delta.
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
    let delta = new_start - src.display.from;
    let dur = src.duration_ms();
    let group = src.link_group_id.clone();
    // Primary.
    if let Some(c) = project.clips.get_mut(clip_id) {
        let ns = new_start.max(0.0);
        c.display.from = ns;
        c.display.to = ns + dur;
        if let Some(t) = new_track_id {
            // Re-home clipIds membership.
            for tr in project.tracks.values_mut() {
                tr.clip_ids.retain(|id| id != clip_id);
            }
            if let Some(tr) = project.tracks.get_mut(t) {
                tr.clip_ids.push(clip_id.to_string());
            }
            c.track_id = t.to_string();
        }
    }
    // Siblings share the delta (TS linked-group move).
    if let Some(g) = group {
        let ids: Vec<String> = project
            .clips
            .values()
            .filter(|c| c.link_group_id.as_deref() == Some(g.as_str()) && c.id != clip_id)
            .map(|c| c.id.clone())
            .collect();
        for id in ids {
            if let Some(c) = project.clips.get_mut(&id) {
                let d = c.duration_ms();
                let ns = (c.display.from + delta).max(0.0);
                c.display.from = ns;
                c.display.to = ns + d;
            }
        }
    }
    refresh_sequence_duration(project);
    true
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
        display: TimeRange { from: start_ms, to: start_ms + 5000.0 },
        trim: TimeRange { from: 0.0, to: 5000.0 },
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
    use crate::model::create_empty_project;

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
            trim: TimeRange { from: 0.0, to: to - from },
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
        reduce(&mut p, EditorCommand::AddTrack(track("t1", 0)));
        assert!(reduce(&mut p, EditorCommand::AddClip { clip: clip("a", 0.0, 2000.0), trackId: Some("t1".into()) }));
        assert_eq!(p.tracks["t1"].clip_ids, vec!["a"]);
        assert!(reduce(&mut p, EditorCommand::MoveClip { clipId: "a".into(), newStart: 500.0, newTrackId: None }));
        assert_eq!(p.clips["a"].display.from, 500.0);
        assert!(reduce(&mut p, EditorCommand::SplitClip { clipId: "a".into(), splitTimeMs: 1000.0 }));
        assert_eq!(p.clips.len(), 2);
        let total: f64 = p.clips.values().map(|c| c.duration_ms()).sum();
        assert!((total - 2000.0).abs() < 1e-6);
        assert!(reduce(&mut p, EditorCommand::DeleteClip { clipIds: vec!["a".into()] }));
        assert_eq!(p.clips.len(), 1);
        assert!(p.tracks["t1"].clip_ids.iter().all(|id| id != "a"));
    }

    #[test]
    fn split_outside_clip_is_noop_like_ts_guard() {
        let mut p = create_empty_project("t");
        reduce(&mut p, EditorCommand::AddClip { clip: clip("a", 0.0, 1000.0), trackId: None });
        assert!(!reduce(&mut p, EditorCommand::SplitClip { clipId: "a".into(), splitTimeMs: 5000.0 }));
    }

    #[test]
    fn link_group_moves_by_same_delta() {
        let mut p = create_empty_project("t");
        let mut a = clip("a", 0.0, 1000.0);
        a.link_group_id = Some("g".into());
        let mut b = clip("b", 100.0, 1100.0);
        b.link_group_id = Some("g".into());
        reduce(&mut p, EditorCommand::AddClip { clip: a, trackId: None });
        reduce(&mut p, EditorCommand::AddClip { clip: b, trackId: None });
        reduce(&mut p, EditorCommand::MoveClip { clipId: "a".into(), newStart: 250.0, newTrackId: None });
        assert_eq!(p.clips["b"].display.from, 350.0);
    }

    #[test]
    fn selection_and_playhead_are_not_undoable() {
        assert!(!is_undoable(&EditorCommand::SetSelection { clipIds: vec![] }));
        assert!(!is_undoable(&EditorCommand::SetPlayhead { timeMs: 0.0 }));
        assert!(is_undoable(&EditorCommand::DeleteClip { clipIds: vec!["x".into()] }));
    }

    #[test]
    fn remove_track_drops_its_clips() {
        let mut p = create_empty_project("t");
        reduce(&mut p, EditorCommand::AddTrack(track("t1", 0)));
        reduce(&mut p, EditorCommand::AddClip { clip: clip("a", 0.0, 500.0), trackId: Some("t1".into()) });
        assert!(reduce(&mut p, EditorCommand::RemoveTrack { trackId: "t1".into() }));
        assert!(p.clips.is_empty());
    }

    #[test]
    fn delete_clip_command_expands_to_whole_link_group() {
        let mut p = create_empty_project("t");
        let mut a = clip("a", 0.0, 1000.0);
        a.link_group_id = Some("g".into());
        let mut b = clip("b", 100.0, 1100.0);
        b.link_group_id = Some("g".into());
        reduce(&mut p, EditorCommand::AddClip { clip: a, trackId: None });
        reduce(&mut p, EditorCommand::AddClip { clip: b, trackId: None });
        assert!(reduce(&mut p, EditorCommand::DeleteClip { clipIds: vec!["a".into()] }));
        assert!(p.clips.is_empty());
    }

    #[test]
    fn command_state_updates_match_ts_fields_and_defaults() {
        let mut p = create_empty_project("t");
        assert!(reduce(&mut p, EditorCommand::SetPlaybackRate { rate: 12.0 }));
        assert_eq!(p.ui.playback_rate, 4.0);
        assert!(reduce(&mut p, EditorCommand::SetScroll { scrollX: Some(50.0), scrollY: Some(20.0) }));
        assert_eq!(p.ui.scroll_x, 50.0);
        assert_eq!(p.ui.scroll_y, 20.0);
        assert!(reduce(&mut p, EditorCommand::ClearMarks));
        assert!(p.ui.mark_in.is_none());
        assert!(p.ui.mark_out.is_none());
        assert!(reduce(&mut p, EditorCommand::SetViewTimeline { visible: false }));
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

        assert!(reduce(&mut p, EditorCommand::AddUpload { upload: upload("new") }));
        assert_eq!(p.uploads[0].id, "new");
        assert!(reduce(&mut p, EditorCommand::AddUpload { upload: upload("older") }));
        assert_eq!(p.uploads[0].id, "older");

        assert!(reduce(&mut p, EditorCommand::AddFolder { folder: folder("f1", "Media") }));
        assert!(reduce(&mut p, EditorCommand::RenameFolder { id: "f1".into(), name: "Renamed".into() }));
        assert_eq!(p.folders[0].name, "Renamed");

        assert!(reduce(&mut p, EditorCommand::MoveFileToFolder { fileId: "older".into(), folderId: Some("f1".into()) }));
        assert_eq!(p.uploads.iter().find(|u| u.id == "older").unwrap().folder_id.as_deref(), Some("f1"));
        assert!(reduce(&mut p, EditorCommand::RemoveFolder { id: "f1".into() }));
        assert_eq!(p.uploads.iter().find(|u| u.id == "older").unwrap().folder_id, None);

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
        assert!(reduce(&mut p, EditorCommand::MoveMarker { id: "m1".into(), timeMs: 900.0 }));
        assert_eq!(p.timeline_markers[0].time_ms, 900.0);
        assert!(reduce(&mut p, EditorCommand::UpdateMarker {
            id: "m1".into(),
            updates: serde_json::json!({"label":"Cue"}),
        }));
        assert_eq!(p.timeline_markers[0].label, "Cue");
        assert!(reduce(&mut p, EditorCommand::RemoveMarker { id: "m1".into() }));
        assert!(p.timeline_markers.is_empty());

        assert!(reduce(&mut p, EditorCommand::SetFonts { fonts: vec![crate::model::FontData {
            name: "Inter".into(),
            post_script_name: "Inter-Regular".into(),
            url: None,
            category: None,
            preview: None,
        }] }));
        assert_eq!(p.fonts[0].name, "Inter");
    }

    #[test]
    fn optional_export_and_crop_state_fields_follow_ts_undefined_semantics() {
        let mut p = create_empty_project("t");
        reduce(&mut p, EditorCommand::SetCropTarget { target: Some("clip".into()) });
        reduce(&mut p, EditorCommand::SetCropState { fileLoading: Some(false), step: Some(2), scale: Some(1.5), size: None });
        reduce(&mut p, EditorCommand::SetExportState {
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
        });

        reduce(&mut p, EditorCommand::SetExportState {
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
        });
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
        reduce(&mut p, EditorCommand::AddTrack(track("t1", 0)));
        reduce(&mut p, EditorCommand::AddClip { clip: clip("a", 0.0, 1000.0), trackId: Some("t1".into()) });

        assert!(reduce(&mut p, EditorCommand::SetKeyframeTrack {
            clipId: "a".into(),
            property: "opacity".into(),
            track: serde_json::json!({"keyframes":[{"time":100,"value":0.5}]}),
        }));
        assert_eq!(p.keyframes_by_clip["a"]["opacity"]["keyframes"][0]["time"], 100.0);
        assert!(reduce(&mut p, EditorCommand::RemoveKeyframeTrack { clipId: "a".into(), property: "opacity".into() }));
        assert_eq!(p.keyframes_by_clip["a"], serde_json::json!({}));

        assert!(reduce(&mut p, EditorCommand::ApplySegmentCache {
            clipIds: vec!["a".into()],
            cacheId: "seg1".into(),
            compositionHash: "h1".into(),
        }));
        assert_eq!(p.clips["a"].details["previewCacheId"], "seg1");
        assert!(reduce(&mut p, EditorCommand::InvalidateSegmentCache { clipIds: vec!["a".into()] }));
        assert_eq!(p.clips["a"].details["previewCacheId"], Value::Null);

        p.ui.guides = serde_json::json!({
            "visible": false,
            "composition": {"thirds": false, "golden": false},
            "safeZone": {"enabled": false, "visibleKinds": {"action": true, "title": false}},
        });
        assert!(reduce(&mut p, EditorCommand::SetGuides {
            visible: Some(true),
            composition: Some(serde_json::json!({"thirds": true})),
            aspectRatio: None,
            safeZone: Some(serde_json::json!({
                "enabled": true,
                "visibleKinds": {"title": true, "centerCut": false},
            })),
            customOverlay: None,
        }));
        assert_eq!(p.ui.guides["visible"], true);
        assert_eq!(p.ui.guides["composition"]["thirds"], true);
        assert_eq!(p.ui.guides["composition"]["golden"], false);
        assert_eq!(p.ui.guides["safeZone"]["visibleKinds"]["title"], true);
        assert_eq!(p.ui.guides["safeZone"]["visibleKinds"]["action"], true);
    }

    #[test]
    fn update_effect_params_deep_merge_like_ts() {
        let mut p = create_empty_project("t");
        reduce(&mut p, EditorCommand::AddTrack(track("t1", 0)));
        reduce(&mut p, EditorCommand::AddClip { clip: clip("a", 0.0, 1000.0), trackId: Some("t1".into()) });
        reduce(&mut p, EditorCommand::ApplyEffect {
            clipId: "a".into(),
            effect: crate::model::AppliedEffect {
                id: "e1".into(),
                kind: "brightness".into(),
                params: serde_json::json!({"nested":{"x":1,"y":2}}),
                enabled: true,
            },
        });
        assert!(reduce(&mut p, EditorCommand::UpdateEffect {
            clipId: "a".into(),
            effectId: "e1".into(),
            params: serde_json::json!({"nested":{"y":20,"z":30},"keep":true}),
        }));
        let effect = &p.clips["a"].applied_effects[0];
        assert_eq!(effect.params["nested"]["x"], 1);
        assert_eq!(effect.params["nested"]["y"], 20);
        assert_eq!(effect.params["nested"]["z"], 30);
        assert_eq!(effect.params["keep"], true);
    }

    #[test]
    fn update_transition_shallow_patch_preserves_untouched_transition_fields() {
        let mut p = create_empty_project("t");
        let t = crate::model::Transition {
            id: "tr1".into(),
            kind: "crossfade".into(),
            outgoing_clip_id: "a".into(),
            incoming_clip_id: Some("b".into()),
            placement: crate::model::TransitionPlacement::Between,
            duration_ms: 1000.0,
            alignment: crate::model::TransitionAlignment::Center,
            easing: crate::model::TransitionEasing::EaseInOut,
            params: [("speed".to_string(), 1.0)].into_iter().collect(),
            reverse: false,
            handles: crate::model::TransitionHandles::default(),
        };
        p.transitions.insert("tr1".into(), t);
        assert!(reduce(&mut p, EditorCommand::UpdateTransition {
            transitionId: "tr1".into(),
            changes: serde_json::json!({"durationMs":2500.0,"easing":"ease-in"}),
        }));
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
        reduce(&mut p, EditorCommand::AddTrack(track("t1", 0)));
        reduce(&mut p, EditorCommand::AddClip { clip: merged, trackId: Some("t1".into()) });
        assert_eq!(p.tracks["t1"].clip_ids, vec!["merged"]);

        assert!(reduce(&mut p, EditorCommand::UnmergeClip { clipId: "merged".into() }));
        assert!(!p.clips.contains_key("merged"));
        assert_eq!(p.clips["first"].id, "first");
        assert_eq!(p.clips["second"].id, "second");
        assert_eq!(p.tracks["t1"].clip_ids, vec!["first", "second"]);
        assert_eq!(p.ui.selection, vec!["first", "second"]);
    }

    fn trim_clip(id: &str, display: (f64, f64), trim: (f64, f64)) -> Clip {
        let mut c = clip(id, display.0, display.1);
        c.trim = TimeRange { from: trim.0, to: trim.1 };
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
            TimeRange { from: 10000.0, to: 60000.0 },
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
            TimeRange { from: 10000.0, to: 60000.0 },
            false,
            Some(TrimRecovery::Full),
        );
        assert_eq!(clips["A"].trim.to, 60000.0);
        assert_eq!(clips["A"].display.to, 50000.0);
    }

    #[test]
    fn trim_edge_left_ripple_moves_head_and_keeps_downstream_anchored() {
        let mut p = create_empty_project("t");
        p.clips.insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
        p.clips.insert("B".into(), trim_clip("B", (10000.0, 20000.0), (0.0, 10000.0)));
        let mut cap = trim_clip("Cap", (10000.0, 15000.0), (0.0, 5000.0));
        cap.clip_type = ClipType::Caption;
        p.clips.insert("Cap".into(), cap);
        let (clips, _, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Left,
            TimeRange { from: 2000.0, to: 10000.0 },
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
        p.clips.insert("A".into(), trim_clip("A", (0.0, 10000.0), (0.0, 10000.0)));
        p.clips.insert("B".into(), trim_clip("B", (10000.0, 20000.0), (0.0, 10000.0)));
        let mut cap = trim_clip("Cap", (10000.0, 15000.0), (0.0, 5000.0));
        cap.clip_type = ClipType::Caption;
        p.clips.insert("Cap".into(), cap);
        let (clips, _, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Right,
            TimeRange { from: 0.0, to: 12000.0 },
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
            TimeRange { from: 0.0, to: 8000.0 },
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
        p.clips.insert("A".into(), trim_clip("A", (0.0, 500.0), (0.0, 12000.0)));
        p.clips.insert("B".into(), trim_clip("B", (500.0, 10500.0), (0.0, 10000.0)));
        p.transitions.insert("T1".into(), crate::model::Transition {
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
        });
        let (_, transitions, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Right,
            TimeRange { from: 0.0, to: 500.0 },
            false,
            None,
        );
        assert_eq!(transitions["T1"].duration_ms, 1000.0);
    }

    #[test]
    fn trim_edge_left_reveal_never_produces_negative_display() {
        let mut p = create_empty_project("t");
        p.clips.insert("A".into(), trim_clip("A", (0.0, 3000.0), (0.0, 12000.0)));
        let (clips, _, _) = compute_trim_edge(
            &p,
            "A",
            TrimEdge::Left,
            TimeRange { from: -5000.0, to: 12000.0 },
            false,
            Some(TrimRecovery::Full),
        );
        assert!(clips["A"].display.from >= 0.0);
        assert!(clips["A"].display.to > clips["A"].display.from);
    }
}
