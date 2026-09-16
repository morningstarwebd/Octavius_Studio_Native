//! N8 text/caption app operations.

use crate::dispatch::Store;
use octavius_core::commands::{
    add_clip, add_track, set_selection, update_details, update_transform, TransformPatch,
};
use octavius_core::model::{Project, Transform};
use octavius_core::text;
use serde_json::{json, Value};
use uuid::Uuid;

fn is_text_like(project: &Project, id: &str) -> bool {
    project
        .clips
        .get(id)
        .map(|c| {
            matches!(
                c.clip_type,
                octavius_core::model::ClipType::Text | octavius_core::model::ClipType::Caption
            )
        })
        .unwrap_or(false)
}

pub fn panel_clip_id(project: &Project) -> Option<String> {
    project
        .ui
        .selection
        .iter()
        .find(|id| is_text_like(project, id))
        .cloned()
}

pub fn details_patch(current: &Value, patch: &Value) -> Value {
    text::merge_text_details(current, patch)
}

pub fn update_details_json(store: &mut Store, clip_id: &str, patch: Value) -> bool {
    let Some(clip) = store.project.clips.get(clip_id) else {
        return false;
    };
    let merged = details_patch(&clip.details, &patch);
    store.dispatch(update_details(clip_id, merged))
}

pub fn update_transform_key(store: &mut Store, clip_id: &str, key: &str, value: f64) -> bool {
    let patch = match key {
        "x" => TransformPatch {
            x: Some(value),
            ..Default::default()
        },
        "y" => TransformPatch {
            y: Some(value),
            ..Default::default()
        },
        "scaleX" => TransformPatch {
            scale_x: Some(value),
            ..Default::default()
        },
        "scaleY" => TransformPatch {
            scale_y: Some(value),
            ..Default::default()
        },
        "rotate" => TransformPatch {
            rotate: Some(value),
            ..Default::default()
        },
        "opacity" => TransformPatch {
            opacity: Some(value.clamp(0.0, 1.0)),
            ..Default::default()
        },
        "anchorX" => TransformPatch {
            anchor_x: Some(value),
            ..Default::default()
        },
        "anchorY" => TransformPatch {
            anchor_y: Some(value),
            ..Default::default()
        },
        _ => return false,
    };
    store.dispatch(update_transform(clip_id, patch))
}

pub fn add_text(store: &mut Store) -> Option<String> {
    let id = format!("clip-{}", Uuid::new_v4());
    let (track, clip) = text::create_text_clip(&store.project, &id);
    let track_id = track.id.clone();
    let has_track = store.project.tracks.contains_key(&track_id);
    store.begin_batch();
    if !has_track {
        store.dispatch(add_track(track));
    }
    let added = store.dispatch(add_clip(clip, Some(track_id)));
    if added {
        store.dispatch(set_selection(vec![id.clone()]));
    }
    store.end_batch();
    added.then_some(id)
}

pub fn add_caption(store: &mut Store, text_value: &str) -> Option<String> {
    let id = format!("clip-{}", Uuid::new_v4());
    let track = text::create_caption_track(&store.project);
    let start = store.project.ui.playhead_time;
    let clip = text::make_caption_clip(&id, &track, text_value, start, start + 2000.0);
    let track_id = track.id.clone();
    let has_track = store.project.tracks.contains_key(&track_id);
    store.begin_batch();
    if !has_track {
        store.dispatch(add_track(track));
    }
    let added = store.dispatch(add_clip(clip, Some(track_id)));
    if added {
        store.dispatch(set_selection(vec![id.clone()]));
    }
    store.end_batch();
    added.then_some(id)
}

pub fn set_font(store: &mut Store, clip_id: &str, face_id: &str) -> bool {
    let Some(clip) = store.project.clips.get(clip_id) else {
        return false;
    };
    let Some(details) = text::set_font_details(clip, face_id) else {
        return false;
    };
    store.dispatch(update_details(clip_id, details))
}

pub fn apply_animation(store: &mut Store, clip_id: &str, key: &str) -> bool {
    if key.is_empty() {
        return update_details_json(store, clip_id, text::clear_text_animation_details());
    }
    let Some(patch) = text::text_animation_details(key) else {
        return false;
    };
    update_details_json(store, clip_id, patch)
}

pub fn apply_caption_template(store: &mut Store, clip_id: &str, id: &str) -> bool {
    let Some(clip) = store.project.clips.get(clip_id) else {
        return false;
    };
    let text_value = clip
        .details
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("Caption");
    let patch = text::apply_caption_template_details(id, text_value);
    update_details_json(store, clip_id, patch)
}

pub fn text_transform_value(clip: &octavius_core::model::Clip, key: &str) -> Value {
    let t = &clip.transform;
    let v = match key {
        "x" => t.x,
        "y" => t.y,
        "scaleX" => t.scale_x,
        "scaleY" => t.scale_y,
        "rotate" => t.rotate,
        "opacity" => t.opacity,
        "anchorX" => t.anchor_x,
        "anchorY" => t.anchor_y,
        _ => return Value::Null,
    };
    json!(v)
}

pub fn default_transform() -> Transform {
    Transform::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_text_creates_track_clip_and_selects() {
        let mut s = Store::new("t");
        let id = add_text(&mut s).unwrap();
        assert!(s
            .project
            .tracks
            .values()
            .any(|t| t.track_type == octavius_core::model::TrackType::Text));
        assert!(s.project.clips.contains_key(&id));
        assert_eq!(s.project.ui.selection, vec![id]);
    }

    #[test]
    fn add_caption_uses_template_defaults_and_playhead() {
        let mut s = Store::new("cap");
        s.project.ui.playhead_time = 1500.0;
        let id = add_caption(&mut s, "hello").unwrap();
        let clip = &s.project.clips[&id];
        assert_eq!(clip.clip_type, octavius_core::model::ClipType::Caption);
        assert_eq!(clip.display.from, 1500.0);
        assert_eq!(clip.details["text"], "hello");
        assert_eq!(clip.transform.scale_x, 0.85);
    }

    #[test]
    fn font_and_animation_ops_reach_details_authority() {
        let mut s = Store::new("font");
        let id = add_text(&mut s).unwrap();
        assert!(set_font(&mut s, &id, "font_dPgqNaXGEhj4b6lELZorieZO"));
        assert_eq!(s.project.clips[&id].details["fontFamily"], "Bebas Neue");
        assert!(apply_animation(&mut s, &id, "slideUp"));
        assert_eq!(
            s.project.clips[&id].details["animations"]["in"]["name"],
            "slideUp"
        );
        assert!(apply_animation(&mut s, &id, ""));
        assert!(s.project.clips[&id].details["animations"]["in"].is_null());
    }
}
