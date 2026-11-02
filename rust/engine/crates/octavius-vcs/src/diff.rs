//! Semantic timeline and project diff engine for Octavius VCS.
//!
//! Provides granular detection of project modifications:
//! - Added, deleted, moved, trimmed, and modified clips
//! - Transform, volume, effect parameters, and keyframe modifications
//! - Keyframes and animation curves across clip properties
//! - Captions, subtitles, and subtitle styling
//! - Added, deleted, and modified tracks and transitions
//! - Rotoscope mask and matte metadata
//! - Entity dependencies (assets, link groups, clip-transition links)
//! - Markers, media assets, and project settings
//! - Human-readable diff summaries and structured UI reports

use crate::objects::DiffSummary;
use octavius_core::model::{Clip, Project, TimeRange, Track};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Specific clip change classification.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", content = "detail")]
pub enum ClipChangeDetail {
    Moved {
        old_start_ms: f64,
        new_start_ms: f64,
        delta_ms: f64,
    },
    Trimmed {
        old_trim: TimeRange,
        new_trim: TimeRange,
    },
    DurationChanged {
        old_duration_ms: f64,
        new_duration_ms: f64,
    },
    TrackChanged {
        old_track_id: String,
        new_track_id: String,
    },
    VolumeChanged {
        old_volume: f64,
        new_volume: f64,
    },
    TransformModified {
        properties: Vec<String>,
    },
    EffectsModified {
        added: Vec<String>,
        removed: Vec<String>,
        modified: Vec<String>,
    },
    KeyframesModified {
        count_delta: i64,
    },
    DetailsModified {
        keys: Vec<String>,
    },
    RotoscopeMatteModified {
        old_set: Option<String>,
        new_set: Option<String>,
        old_version: Option<u64>,
        new_version: Option<u64>,
        old_quality: Option<String>,
        new_quality: Option<String>,
    },
    AssetReferenceChanged {
        old_asset_id: Option<String>,
        new_asset_id: Option<String>,
    },
    LinkGroupChanged {
        old_link_group_id: Option<String>,
        new_link_group_id: Option<String>,
    },
    AudioEffectsModified {
        added: Vec<String>,
        removed: Vec<String>,
        modified: Vec<String>,
    },
    KeyframeCurvesModified {
        properties: Vec<String>,
    },
}

/// Granular clip diff entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClipDiffItem {
    pub clip_id: String,
    pub clip_name: String,
    pub track_id: String,
    pub change_type: ChangeType,
    pub changes: Vec<ClipChangeDetail>,
    pub before: Option<Clip>,
    pub after: Option<Clip>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChangeType {
    Added,
    Deleted,
    Modified,
}

/// Track modification entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrackDiffItem {
    pub track_id: String,
    pub track_name: String,
    pub change_type: ChangeType,
    pub modified_properties: Vec<String>,
}

/// Transition modification entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TransitionDiffItem {
    pub transition_id: String,
    pub transition_kind: String,
    pub change_type: ChangeType,
    pub incoming_clip_id: Option<String>,
    pub outgoing_clip_id: Option<String>,
}

/// Marker modification entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MarkerDiffItem {
    pub marker_id: String,
    pub label: String,
    pub change_type: ChangeType,
    pub time_ms: f64,
}

/// Granular caption diff entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CaptionDiffItem {
    pub caption_id: String,
    pub change_type: ChangeType,
    pub text_before: Option<String>,
    pub text_after: Option<String>,
    pub time_before: Option<(f64, f64)>,
    pub time_after: Option<(f64, f64)>,
}

/// Granular keyframe animation curve diff entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct KeyframeDiffItem {
    pub clip_id: String,
    pub property: String,
    pub change_type: ChangeType,
    pub keyframes_before_count: usize,
    pub keyframes_after_count: usize,
    pub summary: String,
}

/// Entity dependency tracking entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DependencyDiffItem {
    pub source_entity: String,
    pub target_entity: String,
    pub relationship: String,
    pub status: String,
}

/// Comprehensive semantic diff report between two versions/projects.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SemanticDiffReport {
    pub summary: DiffSummary,
    pub clip_diffs: Vec<ClipDiffItem>,
    pub track_diffs: Vec<TrackDiffItem>,
    pub transition_diffs: Vec<TransitionDiffItem>,
    pub marker_diffs: Vec<MarkerDiffItem>,
    pub caption_diffs: Vec<CaptionDiffItem>,
    pub keyframe_diffs: Vec<KeyframeDiffItem>,
    pub dependency_diffs: Vec<DependencyDiffItem>,
    pub project_name_changed: Option<(String, String)>,
    pub media_assets_added: Vec<String>,
    pub media_assets_removed: Vec<String>,
    pub grading_modified: bool,
    pub raw_json_differences: Option<Vec<String>>,
}

fn extract_caption_time(val: &serde_json::Value) -> Option<(f64, f64)> {
    let from = val.get("from").or_else(|| val.get("startTime")).and_then(|v| v.as_f64())?;
    let to = val.get("to").or_else(|| val.get("endTime")).and_then(|v| v.as_f64())?;
    Some((from, to))
}

/// Computes the semantic diff between `base` and `target` projects.
pub fn diff_projects(base: &Project, target: &Project) -> SemanticDiffReport {
    let mut report = SemanticDiffReport::default();

    // 1. Clips Diff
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

            let added: Vec<String> = t_fx_ids
                .difference(&b_fx_ids)
                .map(|s| (*s).clone())
                .collect();
            let removed: Vec<String> = b_fx_ids
                .difference(&t_fx_ids)
                .map(|s| (*s).clone())
                .collect();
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

        // Keyframe Curves (`keyframes_by_clip`)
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

    // 2. Tracks Diff
    let base_tracks: &HashMap<String, Track> = &base.tracks;
    let target_tracks: &HashMap<String, Track> = &target.tracks;

    let base_track_ids: HashSet<_> = base_tracks.keys().collect();
    let target_track_ids: HashSet<_> = target_tracks.keys().collect();
    let mut tracks_changed_count = 0u32;

    for &id in target_track_ids.difference(&base_track_ids) {
        tracks_changed_count += 1;
        report.track_diffs.push(TrackDiffItem {
            track_id: id.clone(),
            track_name: target_tracks[id].name.clone(),
            change_type: ChangeType::Added,
            modified_properties: vec![],
        });
    }

    for &id in base_track_ids.difference(&target_track_ids) {
        tracks_changed_count += 1;
        report.track_diffs.push(TrackDiffItem {
            track_id: id.clone(),
            track_name: base_tracks[id].name.clone(),
            change_type: ChangeType::Deleted,
            modified_properties: vec![],
        });
    }

    for &id in base_track_ids.intersection(&target_track_ids) {
        let bt = &base_tracks[id];
        let tt = &target_tracks[id];
        let mut props = Vec::new();
        if bt.name != tt.name {
            props.push("name".to_string());
        }
        if bt.order != tt.order {
            props.push("order".to_string());
        }
        if bt.muted != tt.muted {
            props.push("muted".to_string());
        }
        if bt.locked != tt.locked {
            props.push("locked".to_string());
        }
        if bt.hidden != tt.hidden {
            props.push("hidden".to_string());
        }
        if !props.is_empty() {
            tracks_changed_count += 1;
            report.track_diffs.push(TrackDiffItem {
                track_id: id.clone(),
                track_name: tt.name.clone(),
                change_type: ChangeType::Modified,
                modified_properties: props,
            });
        }
    }

    // 3. Transitions Diff
    let base_transitions = &base.transitions;
    let target_transitions = &target.transitions;
    let base_t_ids: HashSet<_> = base_transitions.keys().collect();
    let target_t_ids: HashSet<_> = target_transitions.keys().collect();
    let mut transitions_changed_count = 0u32;

    for &id in target_t_ids.difference(&base_t_ids) {
        transitions_changed_count += 1;
        let t = &target_transitions[id];
        report.transition_diffs.push(TransitionDiffItem {
            transition_id: id.clone(),
            transition_kind: t.kind.clone(),
            change_type: ChangeType::Added,
            incoming_clip_id: t.incoming_clip_id.clone(),
            outgoing_clip_id: Some(t.outgoing_clip_id.clone()),
        });
    }

    for &id in base_t_ids.difference(&target_t_ids) {
        transitions_changed_count += 1;
        let t = &base_transitions[id];
        report.transition_diffs.push(TransitionDiffItem {
            transition_id: id.clone(),
            transition_kind: t.kind.clone(),
            change_type: ChangeType::Deleted,
            incoming_clip_id: t.incoming_clip_id.clone(),
            outgoing_clip_id: Some(t.outgoing_clip_id.clone()),
        });
    }

    for &id in base_t_ids.intersection(&target_t_ids) {
        let bt = &base_transitions[id];
        let tt = &target_transitions[id];
        if bt != tt {
            transitions_changed_count += 1;
            report.transition_diffs.push(TransitionDiffItem {
                transition_id: id.clone(),
                transition_kind: tt.kind.clone(),
                change_type: ChangeType::Modified,
                incoming_clip_id: tt.incoming_clip_id.clone(),
                outgoing_clip_id: Some(tt.outgoing_clip_id.clone()),
            });
        }
    }

    // 4. Captions Diff
    let base_captions = &base.captions;
    let target_captions = &target.captions;
    let base_c_ids: HashSet<_> = base_captions.keys().collect();
    let target_c_ids: HashSet<_> = target_captions.keys().collect();
    let mut captions_changed_count = 0u32;

    for &id in target_c_ids.difference(&base_c_ids) {
        captions_changed_count += 1;
        let c = &target_captions[id];
        let text = c.get("text").or_else(|| c.get("content")).and_then(|v| v.as_str()).map(|s| s.to_string());
        report.caption_diffs.push(CaptionDiffItem {
            caption_id: id.clone(),
            change_type: ChangeType::Added,
            text_before: None,
            text_after: text,
            time_before: None,
            time_after: extract_caption_time(c),
        });
    }

    for &id in base_c_ids.difference(&target_c_ids) {
        captions_changed_count += 1;
        let c = &base_captions[id];
        let text = c.get("text").or_else(|| c.get("content")).and_then(|v| v.as_str()).map(|s| s.to_string());
        report.caption_diffs.push(CaptionDiffItem {
            caption_id: id.clone(),
            change_type: ChangeType::Deleted,
            text_before: text,
            text_after: None,
            time_before: extract_caption_time(c),
            time_after: None,
        });
    }

    for &id in base_c_ids.intersection(&target_c_ids) {
        let bc = &base_captions[id];
        let tc = &target_captions[id];
        if bc != tc {
            captions_changed_count += 1;
            let text_b = bc.get("text").or_else(|| bc.get("content")).and_then(|v| v.as_str()).map(|s| s.to_string());
            let text_t = tc.get("text").or_else(|| tc.get("content")).and_then(|v| v.as_str()).map(|s| s.to_string());
            report.caption_diffs.push(CaptionDiffItem {
                caption_id: id.clone(),
                change_type: ChangeType::Modified,
                text_before: text_b,
                text_after: text_t,
                time_before: extract_caption_time(bc),
                time_after: extract_caption_time(tc),
            });
        }
    }

    // 5. Keyframes by Clip Diff
    let base_kf_map = &base.keyframes_by_clip;
    let target_kf_map = &target.keyframes_by_clip;
    let all_kf_clip_ids: HashSet<_> = base_kf_map.keys().chain(target_kf_map.keys()).collect();
    let mut keyframes_changed_count = 0u32;

    for &clip_id in &all_kf_clip_ids {
        let b_opt = base_kf_map.get(clip_id);
        let t_opt = target_kf_map.get(clip_id);

        if b_opt != t_opt {
            let b_props = b_opt.and_then(|v| v.as_object());
            let t_props = t_opt.and_then(|v| v.as_object());

            let mut prop_keys: HashSet<String> = HashSet::new();
            if let Some(m) = b_props {
                prop_keys.extend(m.keys().cloned());
            }
            if let Some(m) = t_props {
                prop_keys.extend(m.keys().cloned());
            }

            for prop in prop_keys {
                let bp = b_props.and_then(|m| m.get(&prop));
                let tp = t_props.and_then(|m| m.get(&prop));

                if bp != tp {
                    keyframes_changed_count += 1;
                    let b_count = bp.and_then(|v| v.get("keyframes")).and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
                    let t_count = tp.and_then(|v| v.get("keyframes")).and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);

                    let ctype = match (bp.is_some(), tp.is_some()) {
                        (false, true) => ChangeType::Added,
                        (true, false) => ChangeType::Deleted,
                        _ => ChangeType::Modified,
                    };

                    report.keyframe_diffs.push(KeyframeDiffItem {
                        clip_id: clip_id.clone(),
                        property: prop.clone(),
                        change_type: ctype,
                        keyframes_before_count: b_count,
                        keyframes_after_count: t_count,
                        summary: format!("Property '{prop}' keyframes: {b_count} -> {t_count}"),
                    });
                }
            }
        }
    }

    // 6. Entity Dependencies
    let target_media_set: HashSet<_> = target.media_assets.iter().map(|a| &a.id).collect();
    for clip in target.clips.values() {
        if let Some(ref aid) = clip.asset_id {
            let is_resolved = target_media_set.contains(aid) || target.assets.contains_key(aid);
            report.dependency_diffs.push(DependencyDiffItem {
                source_entity: format!("clip:{}", clip.id),
                target_entity: format!("asset:{aid}"),
                relationship: "media_source".to_string(),
                status: if is_resolved { "resolved".to_string() } else { "broken_missing_target".to_string() },
            });
        }
        if let Some(ref lid) = clip.link_group_id {
            report.dependency_diffs.push(DependencyDiffItem {
                source_entity: format!("clip:{}", clip.id),
                target_entity: format!("link_group:{lid}"),
                relationship: "link_group".to_string(),
                status: "resolved".to_string(),
            });
        }
    }
    for trans in target.transitions.values() {
        let in_ok = trans.incoming_clip_id.as_ref().map(|id| target.clips.contains_key(id)).unwrap_or(true);
        let out_ok = target.clips.contains_key(&trans.outgoing_clip_id);
        report.dependency_diffs.push(DependencyDiffItem {
            source_entity: format!("transition:{}", trans.id),
            target_entity: format!("clips:{:?}->{}", trans.incoming_clip_id, trans.outgoing_clip_id),
            relationship: "transition_clips".to_string(),
            status: if in_ok && out_ok { "resolved".to_string() } else { "broken_missing_target".to_string() },
        });
    }

    // 7. Markers Diff
    let base_markers: HashMap<_, _> = base
        .timeline_markers
        .iter()
        .map(|m| (&m.id, m))
        .collect();
    let target_markers: HashMap<_, _> = target
        .timeline_markers
        .iter()
        .map(|m| (&m.id, m))
        .collect();

    for (id, m) in &target_markers {
        if !base_markers.contains_key(id) {
            report.marker_diffs.push(MarkerDiffItem {
                marker_id: (*id).clone(),
                label: m.label.clone(),
                change_type: ChangeType::Added,
                time_ms: m.time_ms,
            });
        }
    }
    for (id, m) in &base_markers {
        if !target_markers.contains_key(id) {
            report.marker_diffs.push(MarkerDiffItem {
                marker_id: (*id).clone(),
                label: m.label.clone(),
                change_type: ChangeType::Deleted,
                time_ms: m.time_ms,
            });
        }
    }
    for (id, tm) in &target_markers {
        if let Some(bm) = base_markers.get(id) {
            if bm != tm {
                report.marker_diffs.push(MarkerDiffItem {
                    marker_id: (*id).clone(),
                    label: tm.label.clone(),
                    change_type: ChangeType::Modified,
                    time_ms: tm.time_ms,
                });
            }
        }
    }

    // 8. Project Metadata & Grading
    if base.name != target.name {
        report.project_name_changed = Some((base.name.clone(), target.name.clone()));
    }
    if base.global_grading != target.global_grading {
        report.grading_modified = true;
    }

    // 9. Media Assets
    let base_media: HashSet<_> = base.media_assets.iter().map(|a| &a.id).collect();
    let target_media: HashSet<_> = target.media_assets.iter().map(|a| &a.id).collect();
    for &id in target_media.difference(&base_media) {
        report.media_assets_added.push(id.clone());
    }
    for &id in base_media.difference(&target_media) {
        report.media_assets_removed.push(id.clone());
    }

    let mut descriptions = Vec::new();
    if clips_added_count > 0 {
        descriptions.push(format!("{clips_added_count} clip(s) added"));
    }
    if clips_deleted_count > 0 {
        descriptions.push(format!("{clips_deleted_count} clip(s) removed"));
    }
    if clips_modified_count > 0 {
        descriptions.push(format!("{clips_modified_count} clip(s) modified"));
    }
    if tracks_changed_count > 0 {
        descriptions.push(format!("{tracks_changed_count} track(s) changed"));
    }
    if effects_changed_count > 0 {
        descriptions.push(format!("{effects_changed_count} effect(s) changed"));
    }
    if transitions_changed_count > 0 {
        descriptions.push(format!("{transitions_changed_count} transition(s) changed"));
    }
    if captions_changed_count > 0 {
        descriptions.push(format!("{captions_changed_count} caption(s) changed"));
    }
    if keyframes_changed_count > 0 {
        descriptions.push(format!("{keyframes_changed_count} keyframe curve(s) changed"));
    }

    report.summary = DiffSummary {
        clips_added: clips_added_count,
        clips_removed: clips_deleted_count,
        clips_modified: clips_modified_count,
        tracks_changed: tracks_changed_count,
        transitions_changed: transitions_changed_count,
        effects_changed: effects_changed_count,
        captions_changed: captions_changed_count,
        keyframes_changed: keyframes_changed_count,
        descriptions,
    };

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;
    use octavius_core::model::{Clip, ClipType, TimeRange, Transform};

    #[test]
    fn diff_identical_projects_produces_empty_summary() {
        let p1 = create_test_project("diff_test");
        let p2 = p1.clone();

        let report = diff_projects(&p1, &p2);
        assert_eq!(report.summary.clips_added, 0);
        assert_eq!(report.summary.clips_removed, 0);
        assert_eq!(report.summary.clips_modified, 0);
        assert_eq!(report.summary.tracks_changed, 0);
        assert_eq!(report.summary.effects_changed, 0);
        assert_eq!(report.summary.transitions_changed, 0);
        assert_eq!(report.summary.captions_changed, 0);
        assert_eq!(report.summary.keyframes_changed, 0);
        assert!(report.clip_diffs.is_empty());
        assert!(report.caption_diffs.is_empty());
        assert!(report.keyframe_diffs.is_empty());
    }

    #[test]
    fn diff_detects_clip_add_move_and_delete() {
        let p1 = create_test_project("diff_test");
        let mut p2 = p1.clone();

        // 1. Move a clip
        if let Some(c) = p2.clips.get_mut("clip-video-interview-1") {
            c.display.from += 1000.0;
        }

        // 2. Add a new clip
        let new_c = Clip {
            id: "clip_diff_new".to_string(),
            clip_type: ClipType::Video,
            track_id: "track-video-v1".to_string(),
            asset_id: None,
            name: "New Cut".to_string(),
            display: TimeRange {
                from: 20000.0,
                to: 25000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 5000.0,
            },
            transform: Transform::default(),
            details: serde_json::json!({}),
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
        };
        p2.clips.insert("clip_diff_new".to_string(), new_c);

        let report = diff_projects(&p1, &p2);
        assert_eq!(report.summary.clips_added, 1);
        assert_eq!(report.summary.clips_modified, 1);
    }

    #[test]
    fn diff_detects_keyframes_captions_rotoscope_and_dependencies() {
        let p1 = create_test_project("diff_advanced");
        let mut p2 = p1.clone();

        // 1. Add keyframes
        p2.keyframes_by_clip.insert(
            "clip-video-interview-1".to_string(),
            serde_json::json!({
                "opacity": {
                    "keyframes": [
                        { "time": 0.0, "value": 0.0 },
                        { "time": 1000.0, "value": 1.0 }
                    ]
                }
            }),
        );

        // 2. Add caption
        p2.captions.insert(
            "caption_1".to_string(),
            serde_json::json!({
                "text": "Hello world caption",
                "from": 500.0,
                "to": 2500.0
            }),
        );

        // 3. Rotoscope modification
        if let Some(c) = p2.clips.get_mut("clip-video-interview-1") {
            c.rotoscope_matte_set_id = Some("matte-set-alpha".to_string());
            c.rotoscope_matte_version = Some(2);
            c.asset_id = Some("missing-asset-999".to_string());
        }

        let report = diff_projects(&p1, &p2);
        assert!(report.summary.keyframes_changed > 0);
        assert_eq!(report.summary.captions_changed, 1);
        assert_eq!(report.caption_diffs.len(), 1);
        assert_eq!(report.caption_diffs[0].caption_id, "caption_1");
        assert_eq!(report.caption_diffs[0].change_type, ChangeType::Added);
        assert_eq!(report.caption_diffs[0].text_after.as_deref(), Some("Hello world caption"));

        assert_eq!(report.keyframe_diffs.len(), 2);
        let added_kf = report.keyframe_diffs.iter().find(|k| k.property == "opacity").unwrap();
        assert_eq!(added_kf.clip_id, "clip-video-interview-1");
        assert_eq!(added_kf.change_type, ChangeType::Added);
        assert_eq!(added_kf.keyframes_after_count, 2);

        let deleted_kf = report.keyframe_diffs.iter().find(|k| k.property == "transform.opacity").unwrap();
        assert_eq!(deleted_kf.clip_id, "clip-video-interview-1");
        assert_eq!(deleted_kf.change_type, ChangeType::Deleted);

        // Check broken dependency detected
        let broken = report
            .dependency_diffs
            .iter()
            .find(|d| d.target_entity == "asset:missing-asset-999");
        assert!(broken.is_some());
        assert_eq!(broken.unwrap().status, "broken_missing_target");
    }
}
