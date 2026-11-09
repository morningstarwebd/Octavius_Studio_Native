#![allow(non_snake_case)]

use crate::model::Project;
use serde_json::{Map, Value};

/// Merge two adjacent clip-local keyframe bags (`keyframes_by_clip[clip]`)
/// into one for a compound clip. The second bag's keyframe times shift by
/// `shift_ms` (its local origin moved with the merge); keyframe lists are
/// unioned and sorted by time (stable). Property bag metadata (defaults,
/// notes…) comes from the first bag when present, otherwise the second.
/// Returns `None` when both inputs are empty.
pub(crate) fn merge_keyframe_values(
    a: Option<Value>,
    b: Option<Value>,
    shift_ms: f64,
) -> Option<Value> {
    let a_obj = a
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let mut b_obj = b.and_then(|v| v.as_object().cloned()).unwrap_or_default();
    if a_obj.is_empty() && b_obj.is_empty() {
        return None;
    }
    for (_, track) in b_obj.iter_mut() {
        let Some(track_obj) = track.as_object_mut() else {
            continue;
        };
        let Some(kfs) = track_obj.get_mut("keyframes").and_then(Value::as_array_mut) else {
            continue;
        };
        for k in kfs {
            if let Some(t) = k.get("time").and_then(Value::as_f64) {
                if let Some(o) = k.as_object_mut() {
                    o.insert("time".to_string(), Value::from(t + shift_ms));
                }
            }
        }
    }
    let mut order: Vec<String> = a_obj.keys().cloned().collect();
    order.extend(b_obj.keys().filter(|k| !a_obj.contains_key(*k)).cloned());
    let mut out = Map::new();
    for prop in order {
        let av = a_obj.get(&prop).cloned();
        let bv = b_obj.get(&prop).cloned();
        match (av, bv) {
            (Some(mut at), Some(bt)) => {
                let a_kfs = at
                    .get("keyframes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let b_kfs = bt
                    .get("keyframes")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let mut all: Vec<Value> = a_kfs;
                all.extend(b_kfs);
                all.sort_by(|x, y| {
                    let tx = x.get("time").and_then(Value::as_f64).unwrap_or(0.0);
                    let ty = y.get("time").and_then(Value::as_f64).unwrap_or(0.0);
                    tx.partial_cmp(&ty).unwrap_or(std::cmp::Ordering::Equal)
                });
                if let Some(obj) = at.as_object_mut() {
                    obj.insert("keyframes".to_string(), Value::Array(all));
                }
                out.insert(prop, at);
            }
            (Some(at), None) => {
                out.insert(prop, at);
            }
            (None, Some(bt)) => {
                out.insert(prop, bt);
            }
            (None, None) => {}
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(Value::Object(out))
    }
}

/// Partition a compound clip's keyframe bag (`keyframes_by_clip[merged]`)
/// across the children the merged clip is being split/restored back into.
/// Children must be in display order; the merged bag's time base equals the
/// first child's local origin. Assignment to children is left-biased (a
/// keyframe exactly on a boundary lands in the earlier child, consistent with
/// `partition_keyframe_value`). Returns `(child_id, bag)` pairs; children
/// receiving no keyframes are omitted.
pub(crate) fn partition_keyframe_values_multi(
    source: Option<&Value>,
    children: &[crate::model::Clip],
) -> Vec<(String, Value)> {
    let Some(obj) = source.and_then(|v| v.as_object()) else {
        return Vec::new();
    };
    if children.is_empty() {
        return Vec::new();
    }
    let mut offsets = Vec::with_capacity(children.len());
    let mut acc = 0.0;
    for c in children {
        offsets.push(acc);
        acc += c.display.to - c.display.from;
    }
    let mut bags: Vec<Map<String, Value>> = vec![Map::new(); children.len()];
    for (prop, track) in obj {
        let Some(track_obj) = track.as_object() else {
            continue;
        };
        let Some(kfs) = track_obj.get("keyframes").and_then(Value::as_array) else {
            continue;
        };
        let mut per_child: Vec<Vec<Value>> = vec![Vec::new(); children.len()];
        for k in kfs {
            let Some(u) = k.get("time").and_then(Value::as_f64) else {
                continue;
            };
            let mut target = children.len() - 1;
            for (i, c) in children.iter().enumerate() {
                let end = offsets[i] + (c.display.to - c.display.from);
                // Left-biased: a keyframe exactly on a boundary lands in the earlier child.
                if u <= end || i + 1 == children.len() {
                    target = i;
                    break;
                }
            }
            let mut moved = k.clone();
            if let Some(o) = moved.as_object_mut() {
                o.insert("time".to_string(), Value::from(u - offsets[target]));
            }
            per_child[target].push(moved);
        }
        for (i, list) in per_child.into_iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            let mut next = track_obj.clone();
            next.insert("keyframes".to_string(), Value::Array(list));
            bags[i].insert(prop.clone(), Value::Object(next));
        }
    }
    children
        .iter()
        .zip(bags)
        .filter_map(|(c, b)| if b.is_empty() { None } else { Some((c.id.clone(), Value::Object(b))) })
        .collect()
}

pub(crate) fn partition_keyframe_value(
    source: &Value,
    local_split: f64,
) -> (Option<Value>, Option<Value>) {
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

pub(crate) fn clone_keyframe_value(source: &Value) -> Option<Value> {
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

pub(crate) fn clone_keyframes_for_clip(project: &mut Project, source_id: &str, clone_id: &str) {
    let Some(source) = project.keyframes_by_clip.get(source_id).cloned() else {
        return;
    };
    if let Some(copied) = clone_keyframe_value(&source) {
        project
            .keyframes_by_clip
            .insert(clone_id.to_string(), copied);
    }
}

/// Merge `property -> track` into the clip's keyframe bag in one step. Returns
/// false only when the payload carries nothing to write, so the caller can
/// report "not applied" without touching history.
pub(crate) fn apply_keyframe_track_batch(
    project: &mut Project,
    clip_id: &str,
    tracks: &Value,
) -> bool {
    let Some(next) = tracks.as_object() else {
        return false;
    };
    if next.is_empty() {
        return false;
    }
    let entry = project
        .keyframes_by_clip
        .entry(clip_id.to_string())
        .or_insert_with(|| Value::Object(Map::new()));
    if !entry.is_object() {
        *entry = Value::Object(Map::new());
    }
    let Some(obj) = entry.as_object_mut() else {
        return false;
    };
    for (property, track) in next {
        obj.insert(property.clone(), track.clone());
    }
    true
}

/// Drop several channels of one clip at once (a deleted mask must lose all six
/// affine tracks, not five of six). Returns false when nothing was removed.
pub(crate) fn remove_keyframe_track_batch(
    project: &mut Project,
    clip_id: &str,
    properties: &[String],
) -> bool {
    let Some(entry) = project.keyframes_by_clip.get_mut(clip_id) else {
        return false;
    };
    let Some(obj) = entry.as_object_mut() else {
        return false;
    };
    let before = obj.len();
    for property in properties {
        obj.remove(property);
    }
    obj.len() != before
}
