#![allow(non_snake_case)]

use super::*;
use crate::commands::{EditorCommand, PartialTimeRange, TransformPatch, TrimEdge, TrimRecovery};
use crate::model::{
    Clip, ClipType, CropSize, Position, Project, TimeRange, Track, TrackGroup, TrackType,
    Transition, TransitionAlignment, TransitionEasing, TransitionHandles, TransitionPlacement,
    UploadedFile,
};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

pub(crate) fn partition_keyframe_value(source: &Value, local_split: f64) -> (Option<Value>, Option<Value>) {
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
