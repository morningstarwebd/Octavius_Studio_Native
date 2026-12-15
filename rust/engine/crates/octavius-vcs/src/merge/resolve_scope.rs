//! Path-aware conflict-resolution application (Phase 3 remediation, F-1).
//!
//! Applies the user's chosen side to conflicts at project-scoped and
//! collection-scoped paths. Extracted from `merge::mod` so the merge engine
//! entry stays line-compliant. Callers: `merge::resolve_merge_conflicts`.
//!
//! Arms implemented here (one per conflicting value shape the merge engine
//! emits):
//!  - flat project keyed maps (`project.captions.*`, `project.effects.*`,
//!    `project.keyframes.*`, `project.transitions.*`) → insert/remove the key;
//!  - whole-value project bags (`project.assets/markers/background`) and
//!    root scalars (`project.name`, `project.root_sequence_id`);
//!  - `project.fonts` and `project.folders`/`project.uploads` are typed-merged
//!    since Items 14–15; those conflicts resolve at the `font`/`folder`/`upload`
//!    entity arms (whole-entity + one flat scalar arm each);
//!  - `project.global_grading.enabled|params` and nested params sub-keys
//!    (dotted path with literal-remainder fallback — see `json_path`);
//!  - sequences (`sequence`, `sequence.name|duration`, the atomic rate pair
//!    `sequence.fps`/`sequence.timebase`, `sequence.canvas`,
//!    `sequence.background`, `sequence.pixel_aspect`);
//!  - media assets and timeline markers (Vec-backed into `Vec<T>`);
//!  - UI work-area marks (`ui.markIn` / `ui.markOut`).
//!
//! Anything else → `Unsupported` so the caller publishes nothing.
//! Track/clip-typed conflicts return `NotProjectScope` for the Phase 2 arms.

use super::conflict::MergeConflict;
use super::json_path;
use octavius_core::model::{FontData, MediaAsset, Project, ProjectFolder, TimelineMarker, UploadedFile};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ScopeOutcome {
    /// The chosen side was applied to the merged candidate.
    Applied,
    /// No correct application exists — caller must not publish.
    Unsupported,
}

/// Insert (or remove) a keyed value from the chosen side of a flat project
/// map merge. Whole-value divergence at that key — never any other data.
fn set_flat_map_entry(
    target: &mut std::collections::HashMap<String, serde_json::Value>,
    side: &std::collections::HashMap<String, serde_json::Value>,
    key: &str,
) {
    match side.get(key) {
        Some(v) => { target.insert(key.to_string(), v.clone()); }
        None => { target.remove(key); }
    }
}

/// Replace (or remove) a Vec entity by id from the chosen side. Used for
/// media assets and timeline markers, which are `Vec`s keyed by `id`.
fn vec_replace_or_remove<T, F: Fn(&T) -> &str>(vec: &mut Vec<T>, target_id: &str, side_item: Option<T>, id_of: F) {
    match side_item {
        Some(item) => {
            if let Some(pos) = vec.iter().position(|e| id_of(e) == target_id) {
                vec[pos] = item;
            } else {
                vec.push(item);
            }
        }
        None => vec.retain(|e| id_of(e) != target_id),
    }
}

pub(super) fn apply_project_scope_resolution(
    resolved: &mut Project,
    side: &Project,
    conflict: &MergeConflict,
) -> ScopeOutcome {
    let path = conflict.path.as_str();
    let ety = conflict.entity_type.as_str();

    // --- flat project keyed maps (HashMap<String, Value>) ---
    if ety == "project" {
        if let Some(key) = path.strip_prefix("project.captions.") {
            set_flat_map_entry(&mut resolved.captions, &side.captions, key);
            return ScopeOutcome::Applied;
        }
        if let Some(key) = path.strip_prefix("project.effects.") {
            set_flat_map_entry(&mut resolved.effects, &side.effects, key);
            return ScopeOutcome::Applied;
        }
        if let Some(key) = path.strip_prefix("project.keyframes.") {
            set_flat_map_entry(&mut resolved.keyframes, &side.keyframes, key);
            return ScopeOutcome::Applied;
        }
        if let Some(key) = path.strip_prefix("project.transitions.") {
            match side.transitions.get(key) {
                Some(t) => { resolved.transitions.insert(key.to_string(), t.clone()); }
                None => { resolved.transitions.remove(key); }
            }
            return ScopeOutcome::Applied;
        }

        // --- whole-value project bags & root scalars ---
        match path {
            "project.name" => { resolved.name = side.name.clone(); return ScopeOutcome::Applied; }
            "project.root_sequence_id" => { resolved.root_sequence_id = side.root_sequence_id.clone(); return ScopeOutcome::Applied; }
            "project.assets" => { resolved.assets = side.assets.clone(); return ScopeOutcome::Applied; }
            "project.markers" => { resolved.markers = side.markers.clone(); return ScopeOutcome::Applied; }
            "project.background" => { resolved.background = side.background.clone(); return ScopeOutcome::Applied; }
            _ => {}
        }

        // --- project.global_grading ---
        if path == "project.global_grading.enabled" {
            resolved.global_grading.enabled = side.global_grading.enabled;
            return ScopeOutcome::Applied;
        }
        // Whole-params divergence (e.g. type mismatch at the bag root).
        if path == "project.global_grading.params" {
            resolved.global_grading.params = side.global_grading.params.clone();
            return ScopeOutcome::Applied;
        }
        if let Some(raw) = path.strip_prefix("project.global_grading.params.") {
            let mut target = resolved.global_grading.params.clone();
            match json_path::resolve_keys_in(&side.global_grading.params, raw) {
                Some(keys) => {
                    let seg_refs: Vec<&str> = keys.iter().map(String::as_str).collect();
                    let value = json_path::get_within(&side.global_grading.params, &seg_refs).cloned();
                    match value {
                        Some(v) => { if !json_path::set_within(&mut target, &keys, v) { return ScopeOutcome::Unsupported; } }
                        None => return ScopeOutcome::Unsupported,
                    }
                }
                None => {
                    // The chosen side does not hold this path — it deleted it.
                    if let Some(keys) = json_path::resolve_keys_in(&target, raw) {
                        json_path::delete_within(&mut target, &keys);
                    }
                }
            }
            resolved.global_grading.params = target;
            return ScopeOutcome::Applied;
        }
        return ScopeOutcome::Unsupported;
    }

    // --- sequences ---
    if ety == "sequence" {
        if path == "sequence" {
            match side.sequences.get(&conflict.entity_id).cloned() {
                Some(s) => { resolved.sequences.insert(conflict.entity_id.clone(), s); }
                None => { resolved.sequences.remove(&conflict.entity_id); }
            }
            return ScopeOutcome::Applied;
        }
        let Some(target) = resolved.sequences.get_mut(&conflict.entity_id) else { return ScopeOutcome::Unsupported; };
        let side_seq = side.sequences.get(&conflict.entity_id);
        match path {
            "sequence.name" => match side_seq { Some(s) => target.name = s.name.clone(), None => return ScopeOutcome::Unsupported },
            "sequence.duration" => match side_seq { Some(s) => target.duration = s.duration, None => return ScopeOutcome::Unsupported },
            // Batch 5 (D4): fps and timebase are one atomic rate. Resolving
            // EITHER path applies the chosen side's WHOLE pair, so a mixed
            // fps/timebase resolution can never Frankenstein a rate neither
            // side wrote — the last-applied pair wins wholesale.
            "sequence.fps" | "sequence.timebase" => match side_seq {
                Some(s) => { target.fps = s.fps; target.timebase = s.timebase; }
                None => return ScopeOutcome::Unsupported,
            },
            "sequence.canvas" => match side_seq { Some(s) => target.canvas = s.canvas, None => return ScopeOutcome::Unsupported },
            "sequence.background" => match side_seq { Some(s) => target.background = s.background.clone(), None => return ScopeOutcome::Unsupported },
            "sequence.pixel_aspect" => match side_seq { Some(s) => target.pixel_aspect = s.pixel_aspect, None => return ScopeOutcome::Unsupported },
            _ => return ScopeOutcome::Unsupported,
        }
        return ScopeOutcome::Applied;
    }

    // --- library (Vec-backed; identity = id) ---
    if ety == "folder" {
        if path == "folder" {
            let side_item = side.folders.iter().find(|f| f.id == conflict.entity_id).cloned();
            vec_replace_or_remove(&mut resolved.folders, &conflict.entity_id, side_item, |f: &ProjectFolder| f.id.as_str());
            return ScopeOutcome::Applied;
        }
        if path == "folder.name" {
            match (resolved.folders.iter().position(|f| f.id == conflict.entity_id), side.folders.iter().find(|f| f.id == conflict.entity_id)) {
                (None, _) => return ScopeOutcome::Unsupported,
                (_, None) => return ScopeOutcome::Unsupported,
                (Some(i), Some(s)) => resolved.folders[i].name = s.name.clone(),
            }
            return ScopeOutcome::Applied;
        }
        return ScopeOutcome::Unsupported;
    }
    if ety == "upload" {
        if path == "upload" {
            let side_item = side.uploads.iter().find(|u| u.id == conflict.entity_id).cloned();
            vec_replace_or_remove(&mut resolved.uploads, &conflict.entity_id, side_item, |u: &UploadedFile| u.id.as_str());
            return ScopeOutcome::Applied;
        }
        if path == "upload.file_name" {
            match (resolved.uploads.iter().position(|u| u.id == conflict.entity_id), side.uploads.iter().find(|u| u.id == conflict.entity_id)) {
                (None, _) => return ScopeOutcome::Unsupported,
                (_, None) => return ScopeOutcome::Unsupported,
                (Some(i), Some(s)) => resolved.uploads[i].file_name = s.file_name.clone(),
            }
            return ScopeOutcome::Applied;
        }
        return ScopeOutcome::Unsupported;
    }

    // --- font registry (Vec-backed; identity = post_script_name) ---
    if ety == "font" {
        if path == "font" {
            let side_item = side.fonts.iter().find(|f| f.post_script_name == conflict.entity_id).cloned();
            vec_replace_or_remove(&mut resolved.fonts, &conflict.entity_id, side_item, |f: &FontData| f.post_script_name.as_str());
            return ScopeOutcome::Applied;
        }
        if path == "font.name" {
            match (resolved.fonts.iter().position(|f| f.post_script_name == conflict.entity_id), side.fonts.iter().find(|f| f.post_script_name == conflict.entity_id)) {
                (None, _) => return ScopeOutcome::Unsupported,
                (_, None) => return ScopeOutcome::Unsupported,
                (Some(i), Some(s)) => resolved.fonts[i].name = s.name.clone(),
            }
            return ScopeOutcome::Applied;
        }
        return ScopeOutcome::Unsupported;
    }
    // --- media assets / timeline markers (Vec-backed) ---
    if ety == "media_asset" {
        if path == "media_asset" {
            let side_item = side.media_assets.iter().find(|m| m.id == conflict.entity_id).cloned();
            vec_replace_or_remove(&mut resolved.media_assets, &conflict.entity_id, side_item, |m: &MediaAsset| m.id.as_str());
            return ScopeOutcome::Applied;
        }
        if path == "media_asset.name" {
            match (resolved.media_assets.iter().position(|m| m.id == conflict.entity_id), side.media_assets.iter().find(|m| m.id == conflict.entity_id)) {
                (None, _) => return ScopeOutcome::Unsupported,
                (_, None) => return ScopeOutcome::Unsupported,
                (Some(i), Some(s)) => resolved.media_assets[i].name = s.name.clone(),
            }
            return ScopeOutcome::Applied;
        }
        return ScopeOutcome::Unsupported;
    }
    if ety == "timeline_marker" {
        if path == "timeline_marker" {
            let side_item = side.timeline_markers.iter().find(|m| m.id == conflict.entity_id).cloned();
            vec_replace_or_remove(&mut resolved.timeline_markers, &conflict.entity_id, side_item, |m: &TimelineMarker| m.id.as_str());
            return ScopeOutcome::Applied;
        }
        if path == "timeline_marker.label" || path == "timeline_marker.time_ms" {
            match (resolved.timeline_markers.iter().position(|m| m.id == conflict.entity_id), side.timeline_markers.iter().find(|m| m.id == conflict.entity_id)) {
                (None, _) => return ScopeOutcome::Unsupported,
                (_, None) => return ScopeOutcome::Unsupported,
                (Some(i), Some(s)) => {
                    if path.ends_with(".label") {
                        resolved.timeline_markers[i].label = s.label.clone();
                    } else {
                        resolved.timeline_markers[i].time_ms = s.time_ms;
                    }
                }
            }
            return ScopeOutcome::Applied;
        }
        return ScopeOutcome::Unsupported;
    }

    // --- UI work-area marks ---
    if ety == "ui" {
        match path {
            "ui.markIn" => { resolved.ui.mark_in = side.ui.mark_in; return ScopeOutcome::Applied; }
            "ui.markOut" => { resolved.ui.mark_out = side.ui.mark_out; return ScopeOutcome::Applied; }
            _ => return ScopeOutcome::Unsupported,
        }
    }

    // Item 16 scalar paths fail closed: a whole-entity "apply chosen side"
    // would overwrite merge-derived state elsewhere on the same entity
    // (e.g. merged transform / applied_effects stack on the same clip).
    // The safe contract is refusal — publication never happens — which the
    // resolution invariant (apply correctly or publish nothing) requires.
    if ety == "track" {
        if matches!(
            path,
            "track.hidden" | "track.paired_track_id" | "track.track_type" | "track.group"
        ) {
            return ScopeOutcome::Unsupported;
        }
        if path == "track" {
            match side.tracks.get(&conflict.entity_id).cloned() {
                Some(t) => { resolved.tracks.insert(conflict.entity_id.clone(), t); }
                None => { resolved.tracks.remove(&conflict.entity_id); }
            }
            return ScopeOutcome::Applied;
        }
        let Some(target) = resolved.tracks.get_mut(&conflict.entity_id) else {
            return ScopeOutcome::Unsupported;
        };
        let Some(s) = side.tracks.get(&conflict.entity_id) else {
            return ScopeOutcome::Unsupported;
        };
        match path {
            "track.name" => { target.name = s.name.clone(); ScopeOutcome::Applied }
            "track.order" => { target.order = s.order; ScopeOutcome::Applied }
            "track.locked" => { target.locked = s.locked; ScopeOutcome::Applied }
            "track.muted" => { target.muted = s.muted; ScopeOutcome::Applied }
            _ => ScopeOutcome::Unsupported,
        }
    } else if ety == "clip" {
        if matches!(
            path,
            "clip.clip_type" | "clip.keyframe_ids" | "clip.metadata"
            | "clip.is_merged" | "clip.merged_clip_data"
            | "clip.source_fps" | "clip.source_duration"
            | "clip.insertion_in" | "clip.insertion_out"
        ) {
            return ScopeOutcome::Unsupported;
        }
        if path == "clip" {
            match side.clips.get(&conflict.entity_id).cloned() {
                Some(c) => { resolved.clips.insert(conflict.entity_id.clone(), c); }
                None => { resolved.clips.remove(&conflict.entity_id); }
            }
            return ScopeOutcome::Applied;
        }
        let Some(target) = resolved.clips.get_mut(&conflict.entity_id) else {
            return ScopeOutcome::Unsupported;
        };
        let Some(s) = side.clips.get(&conflict.entity_id) else {
            return ScopeOutcome::Unsupported;
        };
        match path {
            "clip.name" => { target.name = s.name.clone(); ScopeOutcome::Applied }
            "clip.asset_id" => { target.asset_id = s.asset_id.clone(); ScopeOutcome::Applied }
            "clip.label" => { target.label = s.label.clone(); ScopeOutcome::Applied }
            "clip.link_group_id" => { target.link_group_id = s.link_group_id.clone(); ScopeOutcome::Applied }
            "clip.track_id" => { target.track_id = s.track_id.clone(); ScopeOutcome::Applied }
            "clip.display" => { target.display = s.display.clone(); ScopeOutcome::Applied }
            "clip.display.from" => { target.display.from = s.display.from; ScopeOutcome::Applied }
            "clip.display.to" => { target.display.to = s.display.to; ScopeOutcome::Applied }
            "clip.trim" => { target.trim = s.trim.clone(); ScopeOutcome::Applied }
            "clip.trim.from" => { target.trim.from = s.trim.from; ScopeOutcome::Applied }
            "clip.trim.to" => { target.trim.to = s.trim.to; ScopeOutcome::Applied }
            "clip.transform.position.x" => { target.transform.x = s.transform.x; ScopeOutcome::Applied }
            "clip.transform.position.y" => { target.transform.y = s.transform.y; ScopeOutcome::Applied }
            "clip.transform.scale.x" => { target.transform.scale_x = s.transform.scale_x; ScopeOutcome::Applied }
            "clip.transform.scale.y" => { target.transform.scale_y = s.transform.scale_y; ScopeOutcome::Applied }
            "clip.transform.rotation" => { target.transform.rotate = s.transform.rotate; ScopeOutcome::Applied }
            "clip.transform.opacity" => { target.transform.opacity = s.transform.opacity; ScopeOutcome::Applied }
            "clip.transform.flip_x" => { target.transform.flip_x = s.transform.flip_x; ScopeOutcome::Applied }
            "clip.transform.flip_y" => { target.transform.flip_y = s.transform.flip_y; ScopeOutcome::Applied }
            "clip.transform.anchor_x" => { target.transform.anchor_x = s.transform.anchor_x; ScopeOutcome::Applied }
            "clip.transform.anchor_y" => { target.transform.anchor_y = s.transform.anchor_y; ScopeOutcome::Applied }
            "clip.is_rotoscope_subject" => { target.is_rotoscope_subject = s.is_rotoscope_subject; ScopeOutcome::Applied }
            "clip.rotoscope_source_track_id" => { target.rotoscope_source_track_id = s.rotoscope_source_track_id.clone(); ScopeOutcome::Applied }
            "clip.rotoscope_matte_set_id" => { target.rotoscope_matte_set_id = s.rotoscope_matte_set_id.clone(); ScopeOutcome::Applied }
            "clip.rotoscope_matte_version" => { target.rotoscope_matte_version = s.rotoscope_matte_version; ScopeOutcome::Applied }
            "clip.rotoscope_matte_quality" => { target.rotoscope_matte_quality = s.rotoscope_matte_quality.clone(); ScopeOutcome::Applied }
            _ => ScopeOutcome::Unsupported,
        }
    } else {
        ScopeOutcome::Unsupported
    }
}
