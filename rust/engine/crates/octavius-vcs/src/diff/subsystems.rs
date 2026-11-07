//! Subsystem semantic diffing: Tracks, Transitions, Captions, Keyframes, Markers, Dependencies (§10.1, §12).

use crate::diff::types::{
    extract_caption_time, CaptionDiffItem, ChangeType, DependencyDiffItem, KeyframeDiffItem,
    MarkerDiffItem, SemanticDiffReport, TrackDiffItem, TransitionDiffItem,
};
use octavius_core::model::{Project, Track};
use std::collections::{HashMap, HashSet};

pub fn diff_subsystems(base: &Project, target: &Project, report: &mut SemanticDiffReport) {
    // 1. Tracks Diff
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
        if bt.name != tt.name { props.push("name".to_string()); }
        if bt.order != tt.order { props.push("order".to_string()); }
        if bt.muted != tt.muted { props.push("muted".to_string()); }
        if bt.locked != tt.locked { props.push("locked".to_string()); }
        if bt.hidden != tt.hidden { props.push("hidden".to_string()); }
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

    // 2. Transitions Diff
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

    // 3. Captions Diff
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

    // 4. Keyframes by Clip Diff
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
            if let Some(m) = b_props { prop_keys.extend(m.keys().cloned()); }
            if let Some(m) = t_props { prop_keys.extend(m.keys().cloned()); }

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

    // 5. Entity Dependencies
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

    // 6. Markers Diff
    let base_markers: HashMap<_, _> = base.timeline_markers.iter().map(|m| (&m.id, m)).collect();
    let target_markers: HashMap<_, _> = target.timeline_markers.iter().map(|m| (&m.id, m)).collect();
    for (id, m) in &target_markers {
        if !base_markers.contains_key(id) {
            report.marker_diffs.push(MarkerDiffItem { marker_id: (*id).clone(), label: m.label.clone(), change_type: ChangeType::Added, time_ms: m.time_ms });
        }
    }
    for (id, m) in &base_markers {
        if !target_markers.contains_key(id) {
            report.marker_diffs.push(MarkerDiffItem { marker_id: (*id).clone(), label: m.label.clone(), change_type: ChangeType::Deleted, time_ms: m.time_ms });
        }
    }
    for (id, tm) in &target_markers {
        if let Some(bm) = base_markers.get(id) {
            if bm != tm {
                report.marker_diffs.push(MarkerDiffItem { marker_id: (*id).clone(), label: tm.label.clone(), change_type: ChangeType::Modified, time_ms: tm.time_ms });
            }
        }
    }

    // 7. Project Metadata, Grading, and Media Assets
    if base.name != target.name { report.project_name_changed = Some((base.name.clone(), target.name.clone())); }
    if base.global_grading != target.global_grading { report.grading_modified = true; }
    let base_media: HashSet<_> = base.media_assets.iter().map(|a| &a.id).collect();
    let target_media: HashSet<_> = target.media_assets.iter().map(|a| &a.id).collect();
    for &id in target_media.difference(&base_media) { report.media_assets_added.push(id.clone()); }
    for &id in base_media.difference(&target_media) { report.media_assets_removed.push(id.clone()); }

    report.summary.tracks_changed = tracks_changed_count;
    report.summary.transitions_changed = transitions_changed_count;
    report.summary.captions_changed = captions_changed_count;
    report.summary.keyframes_changed = keyframes_changed_count;
}
