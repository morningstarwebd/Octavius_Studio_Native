//! P11 typed keyframe actions. Every enabled control builds an `EditorCommand`
//! from project truth; UI-only and stub controls build none.
//! React truth: `panels/keyframe-panel.tsx:239-305`, `lib/numeric.ts` (kfEpsilon),
//! `curves/graph/curve-tab.tsx:446-452`, `curves/use-curve-staging.ts:233-274`.
//! Command shapes: `octavius-core/src/commands.rs:437-457,537-575`.

use crate::ui::keyframe_strip_model::StripTool;
use crate::ui::keyframes_model::{dedup_properties, track_keys, value_at};
use crate::ui::panels::InteractivePanel;
use gpui::Context;
use octavius_core::commands::EditorCommand;
use octavius_core::model::Project;
use serde_json::{json, Map, Value};

/// React `MOTION_PROPERTIES[].key`, index-aligned with the panel labels.
pub const MOTION_PROPERTY_PATHS: [&str; 7] = [
    "positionX", "positionY", "scale", "rotation", "anchorX", "anchorY", "opacity",
];

pub fn property_path(selected: Option<usize>) -> &'static str {
    selected.and_then(|i| MOTION_PROPERTY_PATHS.get(i).copied()).unwrap_or("positionX")
}

/// React `handleAddKeyframe`: `Math.max(0, Math.round(localPlayhead))`.
/// No frame-density quantisation and no upper clamp — the engine owns range.
pub fn normalize_time(local_ms: f64) -> f64 {
    local_ms.round().max(0.0)
}

/// React `kfEpsilon(fps) = Math.max(8, 1000 / fps / 2)` used for delete hits.
pub fn kf_epsilon(fps: f64) -> f64 {
    let fps = if fps > 0.0 { fps } else { 30.0 };
    (1000.0 / fps / 2.0).max(8.0)
}

/// Property ranges are copied from React `MOTION_PROPERTIES` min/max.
pub fn normalize_value(property: &str, value: f64) -> f64 {
    let (min, max) = match property {
        "scale" => (1.0, 500.0),
        "rotation" => (-360.0, 360.0),
        "anchorX" | "anchorY" | "opacity" => (0.0, 100.0),
        "positionX" | "positionY" => (-4000.0, 4000.0),
        _ => (f64::NEG_INFINITY, f64::INFINITY),
    };
    if value.is_finite() { value.clamp(min, max) } else { 0.0 }
}

/// Curve staging: committed snapshot + preview, keyed by BOTH clip and property
/// so a draft can never be applied to a different clip.
#[derive(Clone, Debug, Default)]
pub struct CurveDraft {
    pub clip_id: String,
    pub property: String,
    pub committed: Value,
    pub staged: Value,
}

#[derive(Clone, Debug, Default)]
pub struct KeyframeUiState {
    pub curve_draft: Option<CurveDraft>,
}

/// All command inputs come from the engine snapshot; no UI-owned truth.
#[derive(Clone, Debug)]
pub struct KeyframeContext {
    pub clip_id: String,
    pub property: String,
    pub has_selected_property: bool,
    pub clip_from_ms: f64,
    pub local_time_ms: f64,
    pub fps: f64,
    pub track: Option<Value>,
    /// Every `(property, track)` on the selected clip — React nav scans all
    /// properties when no row is selected.
    pub all_tracks: Vec<(String, Value)>,
    pub has_any_keyframes: bool,
    pub selected_keyframe_id: Option<String>,
    pub draft: Option<CurveDraft>,
}

impl KeyframeContext {
    pub fn from_project(
        project: &Project, selected_prop: Option<usize>, selected_keyframe_id: Option<String>,
        draft: Option<CurveDraft>,
    ) -> Self {
        let clip_id = project.ui.selection.first().cloned().unwrap_or_default();
        let clip = project.clips.get(&clip_id);
        let from = clip.map(|c| c.display.from).unwrap_or(0.0);
        let fps = project.sequences.get(&project.root_sequence_id)
            .map(|s| s.fps).unwrap_or(30.0);
        let property = property_path(selected_prop);
        let bag = project.keyframes_by_clip.get(&clip_id);
        let all_tracks: Vec<(String, Value)> = bag
            .and_then(|v| v.as_object())
            .map(|obj| obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default();
        let has_any_keyframes = all_tracks.iter().any(|(_, track)| {
            track.get("keyframes").and_then(Value::as_array).is_some_and(|a| !a.is_empty())
        });
        Self {
            clip_id,
            property: property.to_string(),
            has_selected_property: selected_prop.is_some(),
            clip_from_ms: from,
            local_time_ms: (project.ui.playhead_time - from).max(0.0),
            fps,
            track: bag.and_then(|o| o.get(property)).cloned(),
            all_tracks,
            has_any_keyframes,
            selected_keyframe_id,
            draft,
        }
    }

    fn ready(&self) -> bool { !self.clip_id.is_empty() }
}

fn draft_matches(ctx: &KeyframeContext, draft: &CurveDraft) -> bool {
    draft.clip_id == ctx.clip_id && draft.property == ctx.property
}

fn valid_id(ctx: &KeyframeContext, id: &str) -> bool {
    track_keys(ctx.track.as_ref()).iter().any(|(k, _)| k == id)
}

/// Previous/next target as `(property, clip-local time)`. No property selected
/// ⇒ scan every track on the clip, exactly like React's `getKeyframeTimes(null)`.
pub fn prev_next_target(ctx: &KeyframeContext, back: bool) -> Option<(String, f64)> {
    let scoped: Vec<(&str, &Value)> = if ctx.has_selected_property {
        ctx.track.as_ref().into_iter().map(|t| (ctx.property.as_str(), t)).collect()
    } else {
        ctx.all_tracks.iter().map(|(p, t)| (p.as_str(), t)).collect()
    };
    let mut best: Option<(String, f64)> = None;
    for (property, track) in scoped {
        for (_, time) in track_keys(Some(track)) {
            let in_range = if back { time < ctx.local_time_ms - 0.5 } else { time > ctx.local_time_ms + 0.5 };
            let better = best.as_ref().map(|(_, t)| if back { time > *t } else { time < *t }).unwrap_or(true);
            if in_range && better { best = Some((property.to_string(), time)); }
        }
    }
    best
}

#[derive(Clone, Debug, PartialEq)]
pub enum KeyframeControl {
    SelectProperty(usize), ToggleTimeline, PrevKeyframe, AddKeyframe, NextKeyframe,
    DeleteKeyframe, DuplicateKeyframe, ToggleStrip, ClearTrack, ClearClip, ClearClipAll,
    CurveAddKeyframes, CurveReset, CurveRevert, CurveApply,
    UpdateKeyframe { keyframe_id: String, value: Value, interpolation: Option<String> },
    MoveKeyframe { keyframe_id: String, time_ms: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind { Command, UiOnly, Stub }

/// Complete enabled-control inventory; chrome strings are the keys.
pub const CONTROL_MAP: &[(&str, KeyframeControl, ControlKind)] = &[
    ("‹", KeyframeControl::PrevKeyframe, ControlKind::Command),
    ("+", KeyframeControl::AddKeyframe, ControlKind::Command),
    ("›", KeyframeControl::NextKeyframe, ControlKind::Command),
    ("⧉", KeyframeControl::DuplicateKeyframe, ControlKind::Stub),
    ("⌫", KeyframeControl::DeleteKeyframe, ControlKind::Command),
    ("▤", KeyframeControl::ToggleStrip, ControlKind::UiOnly),
    ("Add Keyframes", KeyframeControl::CurveAddKeyframes, ControlKind::UiOnly),
    ("↺ Reset", KeyframeControl::CurveReset, ControlKind::Command),
    ("Revert", KeyframeControl::CurveRevert, ControlKind::Command),
    ("✓ Apply", KeyframeControl::CurveApply, ControlKind::Command),
];

pub fn build_command(ctx: &KeyframeContext, control: &KeyframeControl) -> Option<EditorCommand> {
    if !ctx.ready() { return None; }
    let clip = ctx.clip_id.clone();
    let prop = ctx.property.clone();
    let keys = track_keys(ctx.track.as_ref());
    match control {
        KeyframeControl::SelectProperty(_) | KeyframeControl::ToggleTimeline
        | KeyframeControl::DuplicateKeyframe | KeyframeControl::ToggleStrip
        | KeyframeControl::CurveAddKeyframes => None,
        KeyframeControl::AddKeyframe => {
            let raw = value_at(ctx.track.as_ref(), ctx.local_time_ms, &prop).as_f64().unwrap_or(0.0);
            Some(EditorCommand::KeyframeAdd {
                clipId: clip, property: prop, timeMs: normalize_time(ctx.local_time_ms),
                value: json!(normalize_value(&ctx.property, raw)),
                interpolation: Some("linear".to_string()), keyframeId: None,
            })
        }
        KeyframeControl::PrevKeyframe | KeyframeControl::NextKeyframe => {
            let back = matches!(control, KeyframeControl::PrevKeyframe);
            let (_, target) = prev_next_target(ctx, back)?;
            Some(EditorCommand::SetPlayhead { timeMs: ctx.clip_from_ms + target })
        }
        KeyframeControl::DeleteKeyframe => {
            let id = match &ctx.selected_keyframe_id {
                Some(id) if valid_id(ctx, id) => id.clone(),
                Some(_) => return None, // stale id from another clip/property
                None => keys.iter()
                    .find(|(_, t)| (t - ctx.local_time_ms).abs() <= kf_epsilon(ctx.fps))
                    .map(|(id, _)| id.clone())?,
            };
            Some(EditorCommand::KeyframeRemove { clipId: clip, property: prop, keyframeId: id })
        }
        KeyframeControl::UpdateKeyframe { keyframe_id, value, interpolation } => {
            if !valid_id(ctx, keyframe_id) { return None; }
            Some(EditorCommand::KeyframeUpdate {
                clipId: clip, property: prop, keyframeId: keyframe_id.clone(),
                value: Some(value.clone()), interpolation: interpolation.clone(),
            })
        }
        KeyframeControl::MoveKeyframe { keyframe_id, time_ms } => {
            if !valid_id(ctx, keyframe_id) { return None; }
            Some(EditorCommand::KeyframeMove {
                clipId: clip, property: prop, keyframeId: keyframe_id.clone(),
                timeMs: normalize_time(*time_ms),
            })
        }
        KeyframeControl::ClearTrack => ctx.track.as_ref().map(|_| {
            EditorCommand::RemoveKeyframeTrack { clipId: clip, property: prop }
        }),
        KeyframeControl::ClearClip => {
            if !ctx.has_any_keyframes { return None; }
            let props = dedup_properties(&ctx.all_tracks.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>());
            (!props.is_empty()).then(|| EditorCommand::RemoveKeyframeTracks { clipId: clip, properties: props })
        }
        KeyframeControl::ClearClipAll => ctx.has_any_keyframes.then(|| {
            EditorCommand::ClearKeyframesForClip { clipId: clip }
        }),
        KeyframeControl::CurveReset | KeyframeControl::CurveRevert => ctx.draft.as_ref()
            .filter(|d| draft_matches(ctx, d))
            .map(|d| EditorCommand::SetKeyframeTrack {
                clipId: clip, property: d.property.clone(), track: d.committed.clone(),
            }),
        KeyframeControl::CurveApply => ctx.draft.as_ref()
            .filter(|d| draft_matches(ctx, d))
            .map(|d| {
                let mut tracks = Map::new();
                tracks.insert(d.property.clone(), d.staged.clone());
                EditorCommand::SetKeyframeTracks { clipId: clip, tracks: Value::Object(tracks) }
            }),
    }
}

/// UI-only controls touch local state; all others dispatch through the bridge.
pub fn on_control<T: 'static>(panel: &mut InteractivePanel, control: KeyframeControl, cx: &mut Context<T>) {
    match &control {
        KeyframeControl::SelectProperty(idx) => panel.selected_kf_prop = Some(*idx),
        KeyframeControl::ToggleTimeline => panel.kf_timeline_open = !panel.kf_timeline_open,
        KeyframeControl::CurveAddKeyframes => panel.tab = 1,
        // React dispatches a DOM CustomEvent for the strip. Native has no DOM
        // event bus: expand the visible drawer and toggle local strip state.
        KeyframeControl::ToggleStrip => { panel.kf_timeline_open = true; panel.kf_strip_open = !panel.kf_strip_open; }
        _ => {}
    }
    let snapshot = panel.bridge.read(cx).project_snapshot();
    let mut ctx = KeyframeContext::from_project(
        &snapshot, panel.selected_kf_prop,
        panel.kf_selected_keyframe.clone(), panel.kf_ui.curve_draft.clone(),
    );
    // A staged draft is bound to its clip+property; a selection change drops it.
    if panel.kf_ui.curve_draft.as_ref().is_some_and(|d| !draft_matches(&ctx, d)) {
        panel.kf_ui.curve_draft = None;
        ctx.draft = None;
    }
    if matches!(control, KeyframeControl::PrevKeyframe | KeyframeControl::NextKeyframe) {
        if let Some((property, _)) = prev_next_target(&ctx, matches!(control, KeyframeControl::PrevKeyframe)) {
            if let Some(idx) = MOTION_PROPERTY_PATHS.iter().position(|p| *p == property) {
                panel.selected_kf_prop = Some(idx);
            }
        }
    }
    if let Some(command) = build_command(&ctx, &control) {
        panel.bridge.update(cx, |bridge, cx| { bridge.dispatch(command, cx); });
    }
    if matches!(control, KeyframeControl::CurveApply | KeyframeControl::CurveRevert) {
        panel.kf_ui.curve_draft = None;
    }
    cx.notify();
}

/// Strip tool ids from `shell.rs::keyframe_strip` → typed panel controls.
pub fn strip_tool_control(tool: StripTool) -> Option<KeyframeControl> {
    Some(match tool {
        StripTool::Prev => KeyframeControl::PrevKeyframe,
        StripTool::Add => KeyframeControl::AddKeyframe,
        StripTool::Next => KeyframeControl::NextKeyframe,
        StripTool::Delete => KeyframeControl::DeleteKeyframe,
        StripTool::ZoomOut | StripTool::ZoomIn | StripTool::Close => return None,
    })
}

/// Public entry point for the shell strip callbacks (shell.rs owned by P10).
pub fn dispatch_strip_tool<T: 'static>(panel: &mut InteractivePanel, tool_id: &str, cx: &mut Context<T>) {
    let Some(tool) = StripTool::from_id(tool_id) else { return };
    let Some(control) = strip_tool_control(tool) else { cx.notify(); return };
    on_control(panel, control, cx);
}

/// Preview a staged curve track from a graph/strip edit, bound to clip+property.
pub fn stage_curve<T: 'static>(panel: &mut InteractivePanel, staged: Value, cx: &mut Context<T>) {
    let snapshot = panel.bridge.read(cx).project_snapshot();
    let ctx = KeyframeContext::from_project(&snapshot, panel.selected_kf_prop, None, None);
    panel.kf_ui.curve_draft = Some(CurveDraft {
        clip_id: ctx.clip_id,
        property: ctx.property,
        committed: ctx.track.clone().unwrap_or(Value::Null),
        staged,
    });
    cx.notify();
}
