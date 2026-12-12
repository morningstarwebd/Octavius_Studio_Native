use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

use super::intervals::{displacement_at, find_containing_interval};
use super::types::*;
use crate::model::{Clip, Project, TimeRange};

pub fn compute_playhead_to(playhead_time: f64, intervals: &[TimeRange]) -> f64 {
    if intervals.is_empty() {
        return playhead_time;
    }
    if let Some(inside) = find_containing_interval(playhead_time, intervals) {
        let disp = displacement_at(inside.from, intervals);
        return (inside.from - disp).max(0.0);
    }
    (playhead_time - displacement_at(playhead_time, intervals)).max(0.0)
}

pub fn compute_selection_to_from_plan(
    selection: &[String],
    deletes: &HashSet<String>,
    split_new_ids_by_original: &BTreeMap<String, Vec<String>>,
    project: &Project,
) -> Vec<String> {
    if selection.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    for id in selection {
        if deletes.contains(id) {
            if let Some(ids) = split_new_ids_by_original.get(id) {
                result.extend(ids.iter().cloned());
            }
        } else if !deletes.contains(id) && project.clips.contains_key(id) {
            result.push(id.clone());
        }
    }
    result
}

pub fn compute_marker_deltas(
    markers: &[crate::model::TimelineMarker],
    intervals: &[TimeRange],
) -> Vec<MarkerDelta> {
    let mut deltas = Vec::new();
    for marker in markers {
        let new_time = if let Some(inside) = find_containing_interval(marker.time_ms, intervals) {
            let disp = displacement_at(inside.from, intervals);
            (inside.from - disp).max(0.0)
        } else {
            (marker.time_ms - displacement_at(marker.time_ms, intervals)).max(0.0)
        };
        let mut new_end = None;
        if let Some(end) = marker.end_time_ms {
            new_end = Some(
                if let Some(inside) = find_containing_interval(end, intervals) {
                    let disp = displacement_at(inside.from, intervals);
                    (inside.from - disp).max(new_time)
                } else {
                    (end - displacement_at(end, intervals)).max(new_time)
                },
            );
            if new_end.is_some_and(|v| v <= new_time) {
                new_end = None;
            }
        }
        if new_time != marker.time_ms || new_end != marker.end_time_ms {
            deltas.push(MarkerDelta {
                marker_id: marker.id.clone(),
                new_time_ms: new_time,
                new_end_time_ms: new_end,
            });
        }
    }
    deltas
}

pub fn region_key(regions: &[TimeRange]) -> String {
    regions
        .iter()
        .map(|r| format!("{}-{}", r.from, r.to))
        .collect::<Vec<_>>()
        .join(",")
}

pub fn re_link_split_groups(
    original_to_new: &BTreeMap<String, (Option<String>, Vec<String>)>,
) -> BTreeMap<String, Option<String>> {
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    let mut unlinked = Vec::new();
    for (orig, (link_group_id, _)) in original_to_new {
        match link_group_id {
            Some(group) => groups.entry(group.clone()).or_default().push(orig.clone()),
            None => unlinked.push(orig.clone()),
        }
    }

    let mut result = BTreeMap::new();
    for orig in unlinked {
        let (_, new_ids) = &original_to_new[&orig];
        for id in new_ids {
            result.insert(id.clone(), None);
        }
    }

    let mut sorted_groups: Vec<(&String, &Vec<String>)> = groups.iter().collect();
    sorted_groups.sort_by(|a, b| a.0.cmp(b.0));
    for (_group_id, orig_ids) in sorted_groups {
        let counts: Vec<usize> = orig_ids
            .iter()
            .map(|id| original_to_new[id].1.len())
            .collect();
        let first_count = counts[0];
        let all_same = counts.iter().all(|c| *c == first_count);
        if !all_same || first_count <= 1 {
            for orig in orig_ids {
                let (_, new_ids) = &original_to_new[orig];
                for id in new_ids {
                    result.insert(id.clone(), None);
                }
            }
            continue;
        }
        for idx in 0..first_count {
            let group = nanoid();
            for orig in orig_ids {
                let new_id = &original_to_new[orig].1[idx];
                result.insert(new_id.clone(), Some(group.clone()));
            }
        }
    }
    result
}

pub fn partition_keyframe_tracks(
    source: &Map<String, Value>,
    offset: f64,
    duration: f64,
) -> Map<String, Value> {
    let mut result = Map::new();
    for (property, track) in source {
        let Some(track_obj) = track.as_object() else {
            continue;
        };
        let Some(keyframes) = track_obj.get("keyframes").and_then(Value::as_array) else {
            continue;
        };
        let mut kept = Vec::new();
        for kf in keyframes {
            let Some(raw_time) = kf.get("time").and_then(Value::as_f64) else {
                continue;
            };
            if raw_time >= offset && raw_time < offset + duration + 0.001 {
                if let Some(obj) = kf.as_object() {
                    let mut shifted = obj.clone();
                    shifted.insert("time".into(), Value::from(raw_time - offset));
                    kept.push(Value::Object(shifted));
                }
            }
        }
        if kept.is_empty() {
            continue;
        }
        let mut next_track = track_obj.clone();
        next_track.insert("keyframes".into(), Value::Array(kept));
        result.insert(property.clone(), Value::Object(next_track));
    }
    result
}

pub fn clamp_playhead_to_content(
    state: &Project,
    clips: &HashMap<String, Clip>,
    time_ms: f64,
) -> f64 {
    // Phase 4 D5: bound is the effective duration max(stored, contentEnd)
    // over the candidate (post-ripple) clips on root-sequence tracks,
    // mirroring `reducer::helpers::clamp_playhead_to_content`.
    let root_tracks: std::collections::HashSet<&str> = state
        .sequences
        .get(&state.root_sequence_id)
        .map(|s| s.track_ids.iter().map(|t| t.as_str()).collect())
        .unwrap_or_default();
    let max_end = clips
        .values()
        .filter(|c| root_tracks.contains(c.track_id.as_str()))
        .map(|c| c.display.to)
        .fold(0.0, f64::max);
    let content_end = if max_end > 0.0 { max_end.ceil() } else { 0.0 };
    if content_end == 0.0 {
        return time_ms.max(0.0);
    }
    let stored = state
        .sequences
        .get(&state.root_sequence_id)
        .map(|s| s.duration)
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(0.0);
    time_ms.max(0.0).min(stored.max(content_end))
}

pub fn nanoid() -> String {
    uuid::Uuid::new_v4()
        .simple()
        .to_string()
        .chars()
        .take(21)
        .collect()
}
