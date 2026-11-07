//! Granular clip-level semantic diffing (§10.1, §12).

use crate::diff::types::{ChangeType, ClipChangeDetail, ClipDiffItem, SemanticDiffReport};
use octavius_core::model::{Clip, Project};
use std::collections::{HashMap, HashSet};

pub fn diff_clips(base: &Project, target: &Project, report: &mut SemanticDiffReport) {
    let base_clips: &HashMap<String, Clip> = &base.clips;
    let target_clips: &HashMap<String, Clip> = &target.clips;

    let base_clip_ids: HashSet<_> = base_clips.keys().collect();
    let target_clip_ids: HashSet<_> = target_clips.keys().collect();

    let mut clips_added_count = 0u32;
    let mut clips_deleted_count = 0u32;
    let mut clips_modified_count = 0u32;
    let mut effects_changed_count = 0u32;

    // Added clips
    for &id in target_clip_ids.difference(&base_clip_ids) {
        if let Some(clip) = target_clips.get(id) {
            clips_added_count += 1;
            report.clip_diffs.push(ClipDiffItem {
                clip_id: id.clone(),
                clip_name: clip.name.clone(),
                track_id: clip.track_id.clone(),
                change_type: ChangeType::Added,
                changes: vec![],
                before: None,
                after: Some(clip.clone()),
            });
        }
    }

    // Deleted clips
    for &id in base_clip_ids.difference(&target_clip_ids) {
        if let Some(clip) = base_clips.get(id) {
            clips_deleted_count += 1;
            report.clip_diffs.push(ClipDiffItem {
                clip_id: id.clone(),
                clip_name: clip.name.clone(),
                track_id: clip.track_id.clone(),
                change_type: ChangeType::Deleted,
                changes: vec![],
                before: Some(clip.clone()),
                after: None,
            });
        }
    }

    // Modified clips
    for &id in base_clip_ids.intersection(&target_clip_ids) {
        let b = &base_clips[id];
        let t = &target_clips[id];

        let mut clip_changes = Vec::new();

        // Timing & Position
        if (b.display.from - t.display.from).abs() > 0.001 {
            clip_changes.push(ClipChangeDetail::Moved {
                old_start_ms: b.display.from,
                new_start_ms: t.display.from,
                delta_ms: t.display.from - b.display.from,
            });
        }

        if (b.duration_ms() - t.duration_ms()).abs() > 0.001 {
            clip_changes.push(ClipChangeDetail::DurationChanged {
                old_duration_ms: b.duration_ms(),
                new_duration_ms: t.duration_ms(),
            });
        }

        if (b.trim.from - t.trim.from).abs() > 0.001 || (b.trim.to - t.trim.to).abs() > 0.001 {
            clip_changes.push(ClipChangeDetail::Trimmed {
                old_trim: b.trim,
                new_trim: t.trim,
            });
        }

        if b.track_id != t.track_id {
            clip_changes.push(ClipChangeDetail::TrackChanged {
                old_track_id: b.track_id.clone(),
                new_track_id: t.track_id.clone(),
            });
        }

        // Volume
        if (b.volume_percent() - t.volume_percent()).abs() > 0.001 {
            clip_changes.push(ClipChangeDetail::VolumeChanged {
                old_volume: b.volume_percent(),
                new_volume: t.volume_percent(),
            });
        }

        // Transform
        if b.transform != t.transform {
            let mut props = Vec::new();
            if (b.transform.x - t.transform.x).abs() > 0.001 {
                props.push("x".to_string());
            }
            if (b.transform.y - t.transform.y).abs() > 0.001 {
                props.push("y".to_string());
            }
            if (b.transform.scale_x - t.transform.scale_x).abs() > 0.001 {
                props.push("scale_x".to_string());
            }
            if (b.transform.scale_y - t.transform.scale_y).abs() > 0.001 {
                props.push("scale_y".to_string());
            }
            if (b.transform.rotate - t.transform.rotate).abs() > 0.001 {
                props.push("rotate".to_string());
            }
            if (b.transform.opacity - t.transform.opacity).abs() > 0.001 {
                props.push("opacity".to_string());
            }
            if b.transform.flip_x != t.transform.flip_x {
                props.push("flip_x".to_string());
            }
            if b.transform.flip_y != t.transform.flip_y {
                props.push("flip_y".to_string());
            }
            clip_changes.push(ClipChangeDetail::TransformModified { properties: props });
        }

        // Effects
        if b.applied_effects != t.applied_effects {
            effects_changed_count += 1;
            let b_fx_ids: HashSet<_> = b.applied_effects.iter().map(|e| &e.id).collect();
            let t_fx_ids: HashSet<_> = t.applied_effects.iter().map(|e| &e.id).collect();

            let added: Vec<String> = t_fx_ids.difference(&b_fx_ids).map(|s| (*s).clone()).collect();
            let removed: Vec<String> = b_fx_ids.difference(&t_fx_ids).map(|s| (*s).clone()).collect();
            let mut modified = Vec::new();

            for &fx_id in b_fx_ids.intersection(&t_fx_ids) {
                let be = b.applied_effects.iter().find(|e| &e.id == fx_id).unwrap();
                let te = t.applied_effects.iter().find(|e| &e.id == fx_id).unwrap();
                if be != te {
                    modified.push(fx_id.clone());
                }
            }

            clip_changes.push(ClipChangeDetail::EffectsModified {
                added,
                removed,
                modified,
            });
        }

        // Keyframe IDs count
        let b_kf_count = b.keyframe_ids.len() as i64;
        let t_kf_count = t.keyframe_ids.len() as i64;
        if b.keyframe_ids != t.keyframe_ids {
            clip_changes.push(ClipChangeDetail::KeyframesModified {
                count_delta: t_kf_count - b_kf_count,
            });
        }

        // Keyframe Curves (keyframes_by_clip)
        if base.keyframes_by_clip.get(id) != target.keyframes_by_clip.get(id) {
            let mut props = Vec::new();
            if let Some(target_kfs) = target.keyframes_by_clip.get(id).and_then(|v| v.as_object()) {
                for k in target_kfs.keys() {
                    props.push(k.clone());
                }
            }
            clip_changes.push(ClipChangeDetail::KeyframeCurvesModified {
                properties: props,
            });
        }

        // Rotoscope Mask & Matte metadata
        if b.rotoscope_matte_set_id != t.rotoscope_matte_set_id
            || b.rotoscope_matte_version != t.rotoscope_matte_version
            || b.rotoscope_matte_quality != t.rotoscope_matte_quality
        {
            clip_changes.push(ClipChangeDetail::RotoscopeMatteModified {
                old_set: b.rotoscope_matte_set_id.clone(),
                new_set: t.rotoscope_matte_set_id.clone(),
                old_version: b.rotoscope_matte_version,
                new_version: t.rotoscope_matte_version,
                old_quality: b.rotoscope_matte_quality.clone(),
                new_quality: t.rotoscope_matte_quality.clone(),
            });
        }

        // Asset Reference
        if b.asset_id != t.asset_id {
            clip_changes.push(ClipChangeDetail::AssetReferenceChanged {
                old_asset_id: b.asset_id.clone(),
                new_asset_id: t.asset_id.clone(),
            });
        }

        // Link Group
        if b.link_group_id != t.link_group_id {
            clip_changes.push(ClipChangeDetail::LinkGroupChanged {
                old_link_group_id: b.link_group_id.clone(),
                new_link_group_id: t.link_group_id.clone(),
            });
        }

        // Audio Effects in Details
        let b_audio_fx = b.details.get("audioEffects").or_else(|| b.details.get("audio_effects"));
        let t_audio_fx = t.details.get("audioEffects").or_else(|| t.details.get("audio_effects"));
        if b_audio_fx != t_audio_fx {
            clip_changes.push(ClipChangeDetail::AudioEffectsModified {
                added: vec!["audio_effect_filter".to_string()],
                removed: vec![],
                modified: vec![],
            });
        }

        // Details bag
        if b.details != t.details {
            let mut modified_keys = Vec::new();
            if let (Some(bo), Some(to)) = (b.details.as_object(), t.details.as_object()) {
                let all_keys: HashSet<_> = bo.keys().chain(to.keys()).collect();
                for k in all_keys {
                    if bo.get(k) != to.get(k) && k != "volume" && k != "audioEffects" && k != "audio_effects" {
                        modified_keys.push(k.clone());
                    }
                }
            }
            if !modified_keys.is_empty() {
                clip_changes.push(ClipChangeDetail::DetailsModified {
                    keys: modified_keys,
                });
            }
        }

        if !clip_changes.is_empty() {
            clips_modified_count += 1;
            report.clip_diffs.push(ClipDiffItem {
                clip_id: id.clone(),
                clip_name: t.name.clone(),
                track_id: t.track_id.clone(),
                change_type: ChangeType::Modified,
                changes: clip_changes,
                before: Some(b.clone()),
                after: Some(t.clone()),
            });
        }
    }

    report.summary.clips_added = clips_added_count;
    report.summary.clips_removed = clips_deleted_count;
    report.summary.clips_modified = clips_modified_count;
    report.summary.effects_changed = effects_changed_count;
}
