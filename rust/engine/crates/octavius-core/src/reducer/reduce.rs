#![allow(non_snake_case)]

use super::*;
use crate::commands::EditorCommand;
use crate::model::{CropSize, Position, Project, Sequence, Transition, TransitionHandles, UploadedFile};
use serde_json::{Map, Value};

/// A malformed authored track must never be silently replaced by a fresh
/// default on the next keyframe edit. New writes fail closed instead.
fn authored_keyframe_track_is_malformed(
    project: &Project,
    clip_id: &str,
    property: &str,
) -> bool {
    project
        .keyframes_by_clip
        .get(clip_id)
        .and_then(|entry| entry.get(property))
        .is_some_and(|raw| crate::keyframes::KeyframeTrack::from_json(property, raw).is_none())
}

/// Applies one command. Returns true if state changed.
/// Phase 4 D5: after any successful command, grow-only maintenance keeps
/// the persisted root duration >= content end (never shrinks).
pub fn reduce(project: &mut Project, cmd: EditorCommand) -> bool {
    let changed = reduce_inner(project, cmd);
    if changed {
        crate::reducer::helpers::grow_sequence_duration(project);
    }
    changed
}

fn reduce_inner(project: &mut Project, cmd: EditorCommand) -> bool {
    // TL-D4/B9: a locked track is a promise its contents do not move. Reject
    // the whole command BEFORE any mutation; the TS reducer has per-case
    // guards, but this is the authoritative boundary and the facade mirrors
    // commands here even when the TS leg declined.
    if locks::locked_content_target(project, &cmd).is_some() {
        return false;
    }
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
            let doomed: Vec<String> = track.clip_ids.clone();
            for cid in &doomed {
                project.clips.remove(cid);
            }
            crate::reducer::helpers::cascade_keyframes_by_clip_delete(project, doomed.clone());
            crate::reducer::helpers::cascade_transitions_delete(project, doomed);
            if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                seq.track_ids.retain(|t| t != &trackId);
            }
            // TRK-PAIR: clear the surviving partner's back-reference so no
            // stale paired_track_id dangles at a deleted track.
            for other in project.tracks.values_mut() {
                if other.paired_track_id.as_deref() == Some(trackId.as_str()) {
                    other.paired_track_id = None;
                }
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
            solo,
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
                if let Some(v) = solo {
                    t.solo = v;
                }
                true
            } else {
                false
            }
        }
        EditorCommand::SetTrackEffects {
            trackId,
            effects,
        } => {
            if let Some(t) = project.tracks.get_mut(&trackId) {
                t.applied_effects = effects;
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
        EditorCommand::OverwriteClip { clip, trackId } => {
            let tid = trackId.unwrap_or_else(|| clip.track_id.clone());
            let end = clip.display.to;
            match crate::timeline_ops::overwrite_clip(project, &tid, clip) {
                Ok(_) => {
                    if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                        seq.duration = seq.duration.max(end);
                    }
                    true
                }
                Err(_) => false,
            }
        }
        EditorCommand::ResolveOverwrite { clipIds } => {
            // Drop-overwrite after a drag release. The moved clips were
            // already committed by the preceding MOVE_CLIP in the same batch;
            // this only resolves the neighbours now overlapping them.
            match crate::timeline_ops::resolve_overwrite_clips(project, &clipIds) {
                Ok(_) => {
                    let end = project
                        .clips
                        .values()
                        .map(|c| c.display.to)
                        .fold(0.0_f64, f64::max);
                    if let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) {
                        seq.duration = seq.duration.max(end);
                    }
                    true
                }
                Err(_) => false,
            }
        }
        EditorCommand::RollClip {
            leftClipId,
            rightClipId,
            deltaMs,
        } => crate::timeline_ops::roll_edit(project, &leftClipId, &rightClipId, deltaMs).is_ok(),
        EditorCommand::SlipClip {
            clipId,
            deltaMediaMs,
        } => crate::timeline_ops::slip_edit(project, &clipId, deltaMediaMs).is_ok(),
        EditorCommand::SlideClip { clipId, deltaMs } => {
            crate::timeline_ops::slide_edit(project, &clipId, deltaMs).is_ok()
        }
        EditorCommand::DeleteClip { clipIds } => delete_clips_linked(project, clipIds),
        EditorCommand::ClearAll => {
            project.clips.clear();
            project.tracks.clear();
            project.transitions.clear();
            // Clear dependent keyframe tracks too — every clip dies.
            project.keyframes_by_clip.clear();
            // §1 #10 unification: TS clears the dead `markers` map while Rust
            // cleared only the live `timeline_markers` array. Clear BOTH so no
            // stale marker survives a clear-all on either side.
            project.timeline_markers.clear();
            project.markers.clear();
            project.ui.selection.clear();
            project.ui.playhead_time = 0.0;
            project.ui.is_playing = false;
            // The root sequence is structure, not content: emptying
            // `sequences` left `root_sequence_id` dangling, after which
            // ADD_TRACK was declined and SET_CANVAS/SET_FPS could not apply
            // (SET_FPS even reported success while changing nothing). Keep
            // the root sequence (settings survive) with no tracks, exactly
            // like the TS reducer.
            let root = project.root_sequence_id.clone();
            let mut kept = project
                .sequences
                .get(&root)
                .cloned()
                .unwrap_or_else(|| Sequence::empty(root.clone()));
            kept.track_ids.clear();
            project.sequences.clear();
            project.sequences.insert(root, kept);
            true
        }
        EditorCommand::SplitClip {
            clipId,
            splitTimeMs,
            temporaryIds,
        } => split_clip_with_temp_ids(project, &clipId, splitTimeMs, temporaryIds.as_ref()),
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
            assetId,
        } => update_clip(
            project,
            &clipId,
            details.as_ref(),
            transform.as_ref(),
            display.as_ref(),
            trim.as_ref(),
            name.as_deref(),
            appliedEffects.as_ref(),
            assetId.as_deref(),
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
            // A missing instance is a no-op, exactly like TS `REMOVE_EFFECT`
            // (reducer.ts:1387-1389): no new state means no undo entry.
            let before = c.applied_effects.len();
            c.applied_effects.retain(|e| e.id != effectId);
            before != c.applied_effects.len()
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
            // Phase 4 D2: validate before mutation (same limits as
            // `settings_validation`); invalid dims leave state untouched.
            if width == 0
                || height == 0
                || width > crate::settings_validation::MAX_CANVAS_SIDE
                || height > crate::settings_validation::MAX_CANVAS_SIDE
                || (width as u64) * (height as u64)
                    > crate::settings_validation::MAX_CANVAS_PIXELS
            {
                return false;
            }
            let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) else {
                return false;
            };
            seq.canvas.width = width;
            seq.canvas.height = height;
            true
        }
        EditorCommand::SetFps { fps } => {
            // Phase 4 D1/D2/D11: joint boundary — validate, derive the exact
            // rational, write fps+timebase atomically. Invalid input is
            // rejected (state untouched), never clamped.
            if !fps.is_finite()
                || fps <= 0.0
                || fps > crate::settings_validation::MAX_FPS
            {
                return false;
            }
            let rate = crate::time::FrameRate::from_f64(fps);
            let (Ok(num), Ok(den)) = (u32::try_from(rate.num), u32::try_from(rate.den)) else {
                return false;
            };
            let Ok(timebase) = crate::timebase::SequenceTimebase::canonical(num, den) else {
                return false;
            };
            let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) else {
                return false;
            };
            seq.fps = timebase.num as f64 / timebase.den as f64;
            seq.timebase = Some(timebase);
            true
        }
        EditorCommand::SetSequenceSettings {
            width,
            height,
            fps_num,
            fps_den,
            par_num,
            par_den,
        } => {
            // Phase 4 D2/D8: validate first (fail closed), then
            // gcd-canonicalize both rationals before writing.
            if crate::settings_validation::validate_sequence_settings(
                width, height, fps_num, fps_den, par_num, par_den,
            )
            .is_err()
            {
                return false;
            }
            let (Ok(fps_tb), Ok(par_tb)) = (
                crate::timebase::SequenceTimebase::canonical(fps_num, fps_den),
                crate::timebase::SequenceTimebase::canonical(par_num, par_den),
            ) else {
                return false;
            };
            let Some(seq) = project.sequences.get_mut(&project.root_sequence_id) else {
                return false;
            };
            seq.canvas.width = width;
            seq.canvas.height = height;
            seq.fps = fps_tb.num as f64 / fps_tb.den as f64;
            seq.timebase = Some(fps_tb);
            seq.pixel_aspect = Some(crate::model::PixelAspect {
                num: par_tb.num,
                den: par_tb.den,
            });
            true
        }
        EditorCommand::SetProjectName { name } => {
            let name = name.trim();
            if name.is_empty() {
                return false;
            }
            project.name = name.to_string();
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
        EditorCommand::SetProjectMasterVolume { volume } => {
            project.master_volume = volume.clamp(0.0, 4.0) as f32;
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
            let Some(u) = project.uploads.iter_mut().find(|u| u.id == id) else {
                return false;
            };
            let merged =
                shallow_merge_value(&serde_json::to_value(&*u).unwrap_or(Value::Null), &patch);
            // A patch that cannot deserialize or changes no field is not a
            // change: report false so Store::dispatch pushes no undo entry.
            let Ok(next) = serde_json::from_value::<UploadedFile>(merged) else {
                return false;
            };
            if next == *u {
                return false;
            }
            *u = next;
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
            let Some(f) = project.folders.iter_mut().find(|f| f.id == id) else {
                return false;
            };
            if f.name == name {
                return false;
            }
            f.name = name;
            true
        }
        EditorCommand::MoveFileToFolder { fileId, folderId } => {
            if let Some(u) = project.uploads.iter_mut().find(|u| u.id == fileId) {
                u.folder_id = folderId;
            }
            true
        }
        EditorCommand::AddMediaAsset { mut asset } => {
            // Idempotent by id + non-destructive merge (MEDIA-N1): if a partial
            // TS mirror re-registers an existing asset, preserve natively
            // populated fields (`probe`, `native_path`, `source_review`,
            // `content_hash`, `size_bytes`, `storage_mode`) when omitted.
            if let Some(existing) = project.media_assets.iter().find(|e| e.id == asset.id) {
                if asset.probe.is_none() {
                    asset.probe = existing.probe.clone();
                }
                if asset.native_path.is_none() {
                    asset.native_path = existing.native_path.clone();
                }
                if asset.source_review.is_none() {
                    asset.source_review = existing.source_review.clone();
                }
                if asset.content_hash.is_none() {
                    asset.content_hash = existing.content_hash.clone();
                }
                if asset.size_bytes.is_none() {
                    asset.size_bytes = existing.size_bytes;
                }
                if asset.storage_mode.is_none() {
                    asset.storage_mode = existing.storage_mode.clone();
                }
            }
            project
                .media_assets
                .retain(|existing| existing.id != asset.id);
            project.media_assets.insert(0, asset);
            true
        }
        EditorCommand::AttachProxy { assetId, proxy } => {
            let Some(asset) = project.media_assets.iter_mut().find(|a| a.id == assetId) else {
                return false;
            };
            // Replace, never duplicate: one asset carries at most one proxy.
            // An identical re-attach is a no-op so it cannot cost an undo entry.
            if asset.proxy.as_ref() == Some(&proxy) {
                return false;
            }
            asset.proxy = Some(proxy);
            true
        }
        EditorCommand::DetachProxy { assetId } => {
            let Some(asset) = project.media_assets.iter_mut().find(|a| a.id == assetId) else {
                return false;
            };
            asset.proxy.take().is_some()
        }
        EditorCommand::SetProxyActive { assetId, active } => {
            let Some(proxy) = project
                .media_assets
                .iter_mut()
                .find(|a| a.id == assetId)
                .and_then(|a| a.proxy.as_mut())
            else {
                return false;
            };
            if proxy.active == active {
                return false;
            }
            proxy.active = active;
            true
        }
        EditorCommand::UpdateMediaAssetSourceReview {
            assetId,
            sourceReview,
        } => {
            // Whole-object review checkpoint replace (Phase 2). Unknown
            // asset is a no-op (false) — never invent an asset record.
            match project.media_assets.iter_mut().find(|a| a.id == assetId) {
                Some(asset) => {
                    asset.source_review = sourceReview;
                    true
                }
                None => false,
            }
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
            // Never mint keyframe data for a clip that does not exist (the TS
            // mirror enforces the same rule), and never report a no-op write as
            // a change - that would cost an undo entry for nothing.
            if !project.clips.contains_key(&clipId) {
                false
            } else {
                let clip_entry = project
                    .keyframes_by_clip
                    .entry(clipId)
                    .or_insert(Value::Object(Map::new()));
                if !clip_entry.is_object() {
                    *clip_entry = Value::Object(Map::new());
                }
                match clip_entry.as_object_mut() {
                    Some(obj) if obj.get(&property) == Some(&track) => false,
                    Some(obj) => {
                        obj.insert(property, track);
                        true
                    }
                    None => false,
                }
            }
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
        EditorCommand::SetKeyframeTracks { clipId, tracks } => {
            apply_keyframe_track_batch(project, &clipId, &tracks)
        }
        EditorCommand::RemoveKeyframeTracks {
            clipId,
            properties,
        } => remove_keyframe_track_batch(project, &clipId, &properties),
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
            let Some(m) = project.timeline_markers.iter_mut().find(|m| m.id == id) else {
                return false;
            };
            let (Some(current), Some(patch)) = (
                serde_json::to_value(&*m)
                    .ok()
                    .and_then(|v| v.as_object().cloned()),
                updates.as_object().cloned(),
            ) else {
                return false;
            };
            let mut next = current;
            for (k, v) in patch {
                next.insert(k, v);
            }
            let Ok(updated) = serde_json::from_value::<crate::model::TimelineMarker>(Value::Object(next))
            else {
                return false;
            };
            if updated == *m {
                return false;
            }
            *m = updated;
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
        EditorCommand::AddSourceMarker { marker } => {
            project.source_markers.push(marker);
            true
        }
        EditorCommand::RemoveSourceMarker { id } => {
            let before = project.source_markers.len();
            project.source_markers.retain(|m| m.id != id);
            before != project.source_markers.len()
        }
        EditorCommand::UpdateSourceMarker { id, updates } => {
            if let Some(m) = project.source_markers.iter_mut().find(|m| m.id == id) {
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
            if !project.clips.contains_key(&clipId)
                || authored_keyframe_track_is_malformed(project, &clipId, &property)
            {
                return false;
            }
            if let Some(mode) = interpolation.as_deref() {
                if !crate::keyframes::is_known_interpolation(mode) {
                    return false;
                }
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
            if !project.clips.contains_key(&clipId)
                || authored_keyframe_track_is_malformed(project, &clipId, &property)
                || (value.is_none() && interpolation.is_none())
            {
                return false;
            }
            if let Some(mode) = interpolation.as_deref() {
                if !crate::keyframes::is_known_interpolation(mode) {
                    return false;
                }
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
            if !project.clips.contains_key(&clipId)
                || authored_keyframe_track_is_malformed(project, &clipId, &property)
            {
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
            if !project.clips.contains_key(&clipId)
                || authored_keyframe_track_is_malformed(project, &clipId, &property)
            {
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
            // Editing a shared-asset binding edits the asset: every referencing
            // effect sees the same revision (never a silent private fork).
            if let Some(asset_id) =
                crate::mask_assets::bound_asset_id(clip, effectId.as_deref(), &maskId)
            {
                let patch = serde_json::json!({ "mask": mask });
                return crate::mask_assets::update(clip, &asset_id, &patch, elem_w, elem_h);
            }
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
            // Removing a shared binding only unlinks it: the asset and every
            // other effect's binding survive (explicit MASK_ASSET_DELETE owns
            // the reference-confirmation policy).
            if let Some(asset_id) =
                crate::mask_assets::bound_asset_id(clip, effectId.as_deref(), &maskId)
            {
                return crate::mask_assets::unlink(clip, &asset_id, effectId.as_deref());
            }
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
        EditorCommand::MaskAssetCreate {
            clipId,
            asset,
            effectId,
        } => {
            let Some((elem_w, elem_h)) = mask_element_size(project, &clipId) else {
                return false;
            };
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            crate::mask_assets::create(clip, &asset, effectId.as_deref(), elem_w, elem_h)
        }
        EditorCommand::MaskAssetUpdate {
            clipId,
            assetId,
            patch,
        } => {
            let Some((elem_w, elem_h)) = mask_element_size(project, &clipId) else {
                return false;
            };
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            crate::mask_assets::update(clip, &assetId, &patch, elem_w, elem_h)
        }
        EditorCommand::MaskAssetDelete {
            clipId,
            assetId,
            force,
        } => {
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            crate::mask_assets::delete(clip, &assetId, force)
        }
        EditorCommand::MaskAssetDuplicate {
            clipId,
            assetId,
            newAssetId,
            effectId,
        } => {
            let Some((elem_w, elem_h)) = mask_element_size(project, &clipId) else {
                return false;
            };
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            crate::mask_assets::duplicate(
                clip,
                &assetId,
                &newAssetId,
                effectId.as_deref(),
                elem_w,
                elem_h,
            )
        }
        EditorCommand::MaskAssetLink {
            clipId,
            assetId,
            effectId,
        } => {
            let Some((elem_w, elem_h)) = mask_element_size(project, &clipId) else {
                return false;
            };
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            crate::mask_assets::link(clip, &assetId, effectId.as_deref(), elem_w, elem_h)
        }
        EditorCommand::MaskAssetUnlink {
            clipId,
            assetId,
            effectId,
        } => {
            let Some(clip) = project.clips.get_mut(&clipId) else {
                return false;
            };
            crate::mask_assets::unlink(clip, &assetId, effectId.as_deref())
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

#[cfg(test)]
mod clear_all_invariant_tests {
    use super::*;
    use crate::commands::EditorCommand;
    use crate::model::create_empty_project;

    #[test]
    fn clear_all_keeps_the_root_sequence_configurable() {
        let mut project = create_empty_project("clear-all-invariant");
        let root = project.root_sequence_id.clone();

        assert!(reduce(&mut project, EditorCommand::ClearAll));
        let seq = project
            .sequences
            .get(&root)
            .expect("the root sequence must survive ClearAll");
        assert!(seq.track_ids.is_empty());

        // These could not apply after ClearAll emptied `sequences`.
        assert!(reduce(&mut project, EditorCommand::SetFps { fps: 24.0 }));
        assert_eq!(project.sequences[&root].fps, 24.0);
        assert!(reduce(
            &mut project,
            EditorCommand::SetCanvas { width: 640, height: 480 }
        ));
        assert_eq!(project.sequences[&root].canvas.width, 640);
    }

    #[test]
    fn clear_all_recreates_a_missing_root_sequence() {
        let mut project = create_empty_project("clear-all-missing-root");
        let root = project.root_sequence_id.clone();
        project.sequences.clear();

        assert!(reduce(&mut project, EditorCommand::ClearAll));
        assert!(
            project.sequences.contains_key(&root),
            "a valid root sequence must exist after ClearAll"
        );
    }
}
