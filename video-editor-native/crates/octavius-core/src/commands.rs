//! Command wire format — TS-EXACT `{type, payload}` action objects.
//!
//! TS source: `engine-core.ts` action union (`{type:"ADD_CLIP";payload:{...}}`)
//! + `engine/commands.ts` factories. `#[serde(tag="type",content="payload")]`
//! with SCREAMING_SNAKE variants serializes to the identical JSON the TS
//! store dispatches, so scripted edit sequences yield identical project JSON
//! (N4 acceptance). Factories keep TS names/args (`addClip(clip, trackId?)`,
//! `moveClip(clipId,newStart,newTrackId?)`, `setVolume` percent 0–200…).
//!
//! NOTE: field/binding casing is intentionally TS camelCase for byte-identical
//! project JSON (non_snake_case allowed at file scope for this reason only).

#![allow(non_snake_case)]

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{
    AppliedEffect, Background, Clip, CropSize, FontData, MediaAsset, ProjectFolder, TimeRange,
    TimelineMarker, Track, UploadedFile,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrimEdge {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TrimRecovery {
    Soft,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "kebab-case")]
pub enum RippleScope {
    #[serde(rename = "all-unlocked")]
    AllUnlocked,
    #[serde(rename = "selected-tracks")]
    SelectedTracks { trackIds: Vec<String> },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartialTimeRange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransformPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale_y: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip_x: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flip_y: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_x: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_y: Option<f64>,
}

/// Wire-compatible editor command. Variant ↔ TS action string is 1:1.
/// Field casing is intentionally TS camelCase for byte-identical project JSON.
#[allow(non_snake_case)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", content = "payload")]
pub enum EditorCommand {
    #[serde(rename = "LOAD_PROJECT")]
    LoadProject(serde_json::Value),
    #[serde(rename = "ADD_TRACK")]
    AddTrack(Track),
    #[serde(rename = "REMOVE_TRACK")]
    RemoveTrack { trackId: String },
    #[serde(rename = "UPDATE_TRACK")]
    UpdateTrack {
        trackId: String,
        #[serde(default)]
        locked: Option<bool>,
        #[serde(default)]
        muted: Option<bool>,
        #[serde(default)]
        hidden: Option<bool>,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        order: Option<i32>,
        #[serde(default)]
        pairedTrackId: Option<String>,
    },
    #[serde(rename = "INSERT_TRACK_ABOVE")]
    InsertTrackAbove { sourceTrackId: String },
    #[serde(rename = "INSERT_TRACK_BELOW")]
    InsertTrackBelow { sourceTrackId: String },
    #[serde(rename = "CLONE_CLIP_TO_NEW_LANE")]
    CloneClipToNewLane { clipId: String, position: String },
    #[serde(rename = "ADD_CLIP")]
    AddClip {
        clip: Clip,
        #[serde(default)]
        trackId: Option<String>,
    },
    #[serde(rename = "DELETE_CLIP")]
    DeleteClip { clipIds: Vec<String> },
    #[serde(rename = "CLEAR_ALL")]
    ClearAll,
    #[serde(rename = "SPLIT_CLIP")]
    SplitClip { clipId: String, splitTimeMs: f64 },
    #[serde(rename = "CLONE_CLIP")]
    CloneClip { clipId: String },
    #[serde(rename = "LINK_CLIPS")]
    LinkClips { clipIds: Vec<String> },
    #[serde(rename = "UNLINK_CLIPS")]
    UnlinkClips { clipIds: Vec<String> },
    #[serde(rename = "MERGE_CLIPS")]
    MergeClips { clipIds: Vec<String> },
    #[serde(rename = "UNMERGE_CLIP")]
    UnmergeClip { clipId: String },
    #[serde(rename = "MOVE_CLIP")]
    MoveClip {
        clipId: String,
        newStart: f64,
        #[serde(default)]
        newTrackId: Option<String>,
    },
    #[serde(rename = "UPDATE_CLIP")]
    UpdateClip {
        clipId: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        details: Option<Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        transform: Option<TransformPatch>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        display: Option<PartialTimeRange>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trim: Option<PartialTimeRange>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        appliedEffects: Option<Vec<AppliedEffect>>,
    },
    /// TS TRIM_CLIP carries absolute display (+optional trim), NOT a delta.
    #[serde(rename = "TRIM_CLIP")]
    TrimClip {
        clipId: String,
        display: TimeRange,
        #[serde(default)]
        trim: Option<TimeRange>,
    },
    #[serde(rename = "TRIM_CLIP_EDGE")]
    TrimClipEdge {
        clipId: String,
        edge: TrimEdge,
        newTrim: TimeRange,
        ripple: bool,
        #[serde(default)]
        recovery: Option<TrimRecovery>,
    },
    #[serde(rename = "APPLY_EFFECT")]
    ApplyEffect {
        clipId: String,
        effect: crate::model::AppliedEffect,
    },
    #[serde(rename = "REMOVE_EFFECT")]
    RemoveEffect { clipId: String, effectId: String },
    #[serde(rename = "UPDATE_EFFECT")]
    UpdateEffect {
        clipId: String,
        effectId: String,
        params: serde_json::Value,
    },
    #[serde(rename = "TOGGLE_EFFECT")]
    ToggleEffect {
        clipId: String,
        effectId: String,
        enabled: bool,
    },
    #[serde(rename = "APPLY_TRANSITION")]
    ApplyTransition { transition: crate::model::Transition },
    #[serde(rename = "REMOVE_TRANSITION")]
    RemoveTransition { transitionId: String },
    #[serde(rename = "UPDATE_TRANSITION")]
    UpdateTransition { transitionId: String, changes: Value },
    #[serde(rename = "SET_SELECTION")]
    SetSelection { clipIds: Vec<String> },
    #[serde(rename = "SET_PLAYHEAD")]
    SetPlayhead { timeMs: f64 },
    #[serde(rename = "SET_PLAYING")]
    SetPlaying { playing: bool },
    #[serde(rename = "SET_PLAYBACK_RATE")]
    SetPlaybackRate { rate: f64 },
    #[serde(rename = "SET_MARK_IN")]
    SetMarkIn { timeMs: Option<f64> },
    #[serde(rename = "SET_MARK_OUT")]
    SetMarkOut { timeMs: Option<f64> },
    #[serde(rename = "CLEAR_MARKS")]
    ClearMarks,
    #[serde(rename = "SET_ZOOM")]
    SetZoom { zoom: f64 },
    #[serde(rename = "SET_SCROLL")]
    SetScroll {
        #[serde(default)]
        scrollX: Option<f64>,
        #[serde(default)]
        scrollY: Option<f64>,
    },
    #[serde(rename = "SET_CANVAS")]
    SetCanvas { width: u32, height: u32 },
    #[serde(rename = "SET_FPS")]
    SetFps { fps: f64 },
    #[serde(rename = "UNDO")]
    Undo,
    #[serde(rename = "REDO")]
    Redo,
    #[serde(rename = "SET_CLIP_LABEL")]
    SetClipLabel {
        clipId: String,
        label: Option<String>,
    },
    #[serde(rename = "SET_LAYOUT")]
    SetLayout(serde_json::Value),
    #[serde(rename = "SET_GLOBAL_GRADING")]
    SetGlobalGrading {
        #[serde(default)]
        enabled: Option<bool>,
        #[serde(default)]
        params: Option<serde_json::Value>,
    },
    #[serde(rename = "SET_ROTOSCOPE_PANEL_OPEN")]
    SetRotoscopePanelOpen { open: bool },
    #[serde(rename = "SET_ROTOSCOPE_PANEL_POSITION")]
    SetRotoscopePanelPosition { x: f64, y: f64 },
    #[serde(rename = "SET_TEXT_BEHIND_ROTOSCOPE")]
    SetTextBehindRotoscope { enabled: bool },
    #[serde(rename = "SET_CLIP_ROTOSCOPE_FLAGS")]
    SetClipRotoscopeFlags {
        clipId: String,
        #[serde(default)]
        isRotoscopeSubject: Option<Value>,
        #[serde(default)]
        rotoscopeSourceTrackId: Option<Value>,
        #[serde(default)]
        rotoscopeMatteSetId: Option<Value>,
        #[serde(default)]
        rotoscopeMatteVersion: Option<Value>,
        #[serde(default)]
        rotoscopeMatteQuality: Option<Value>,
    },
    #[serde(rename = "SET_AUDIO_GRAPH_PANEL_OPEN")]
    SetAudioGraphPanelOpen { open: bool },
    #[serde(rename = "SET_AUDIO_GRAPH_PANEL_POSITION")]
    SetAudioGraphPanelPosition { x: f64, y: f64 },
    #[serde(rename = "SET_CROP_TARGET")]
    SetCropTarget { target: Option<String> },
    #[serde(rename = "SET_CROP_AREA")]
    SetCropArea { area: [f64; 4] },
    #[serde(rename = "SET_CROP_SRC")]
    SetCropSrc { src: String },
    #[serde(rename = "SET_CROP_ELEMENT")]
    SetCropElement { element: Option<String> },
    #[serde(rename = "SET_CROP_STATE")]
    SetCropState {
        #[serde(default)]
        fileLoading: Option<bool>,
        #[serde(default)]
        step: Option<i32>,
        #[serde(default)]
        scale: Option<f64>,
        #[serde(default)]
        size: Option<CropSize>,
    },
    #[serde(rename = "CLEAR_CROP")]
    ClearCrop,
    #[serde(rename = "SET_EXPORT_STATE")]
    SetExportState {
        #[serde(default)]
        projectId: Option<String>,
        #[serde(default)]
        exporting: Option<bool>,
        #[serde(default)]
        exportType: Option<String>,
        #[serde(default)]
        exportProgress: Option<f64>,
        #[serde(default)]
        exportOutput: Option<Value>,
        #[serde(default)]
        displayProgressModal: Option<bool>,
        #[serde(default)]
        exportStage: Option<String>,
        #[serde(default)]
        exportDetail: Option<String>,
        #[serde(default)]
        exportElapsedMs: Option<f64>,
        #[serde(default)]
        exportEstimatedMs: Option<f64>,
        #[serde(default)]
        exportTotalFrames: Option<f64>,
        #[serde(default)]
        exportCurrentFrame: Option<f64>,
    },
    #[serde(rename = "SET_FOLDER_STATE")]
    SetFolderState {
        #[serde(default)]
        valueFolder: Option<String>,
        #[serde(default)]
        folderVideos: Option<Vec<Value>>,
    },
    #[serde(rename = "SET_TOOL")]
    SetTool { tool: crate::model::ActiveTool },
    #[serde(rename = "ADD_UPLOAD")]
    AddUpload { upload: UploadedFile },
    #[serde(rename = "UPDATE_UPLOAD")]
    UpdateUpload { id: String, patch: Value },
    #[serde(rename = "REMOVE_UPLOAD")]
    RemoveUpload { id: String },
    #[serde(rename = "CLEAR_UPLOADS")]
    ClearUploads,
    #[serde(rename = "ADD_FOLDER")]
    AddFolder { folder: ProjectFolder },
    #[serde(rename = "REMOVE_FOLDER")]
    RemoveFolder { id: String },
    #[serde(rename = "RENAME_FOLDER")]
    RenameFolder { id: String, name: String },
    #[serde(rename = "MOVE_FILE_TO_FOLDER")]
    MoveFileToFolder { fileId: String, folderId: Option<String> },
    #[serde(rename = "ADD_MEDIA_ASSET")]
    AddMediaAsset { asset: MediaAsset },
    #[serde(rename = "SET_UPLOAD_MODAL")]
    SetUploadModal { show: bool },
    #[serde(rename = "SET_FONTS")]
    SetFonts { fonts: Vec<FontData> },
    #[serde(rename = "SET_KEYFRAME_TRACK")]
    SetKeyframeTrack {
        clipId: String,
        property: String,
        track: Value,
    },
    #[serde(rename = "REMOVE_KEYFRAME_TRACK")]
    RemoveKeyframeTrack { clipId: String, property: String },
    #[serde(rename = "CLEAR_KEYFRAMES_FOR_CLIP")]
    ClearKeyframesForClip { clipId: String },
    #[serde(rename = "SET_BACKGROUND")]
    SetBackground { background: Background },
    #[serde(rename = "SET_VIEW_TIMELINE")]
    SetViewTimeline { visible: bool },
    #[serde(rename = "ADD_MARKER")]
    AddMarker { marker: TimelineMarker },
    #[serde(rename = "REMOVE_MARKER")]
    RemoveMarker { id: String },
    #[serde(rename = "UPDATE_MARKER")]
    UpdateMarker { id: String, updates: Value },
    #[serde(rename = "MOVE_MARKER")]
    MoveMarker { id: String, timeMs: f64 },
    #[serde(rename = "CLEAR_MARKERS")]
    ClearMarkers,
    #[serde(rename = "APPLY_SEGMENT_CACHE")]
    ApplySegmentCache {
        clipIds: Vec<String>,
        cacheId: String,
        compositionHash: String,
    },
    #[serde(rename = "INVALIDATE_SEGMENT_CACHE")]
    InvalidateSegmentCache { clipIds: Vec<String> },
    #[serde(rename = "SET_GUIDES")]
    SetGuides {
        #[serde(default)]
        visible: Option<bool>,
        #[serde(default)]
        composition: Option<Value>,
        #[serde(default)]
        aspectRatio: Option<Value>,
        #[serde(default)]
        safeZone: Option<Value>,
        #[serde(default)]
        customOverlay: Option<Value>,
    },
    #[serde(rename = "RIPPLE_DELETE")]
    RippleDelete {
        regions: Vec<TimeRange>,
        scope: RippleScope,
        #[serde(default = "default_true")]
        preserveLinkedSync: bool,
    },
}

// ---- Factories: same names/args as TS `commands.ts` ----

/// TS: `addClip(clip, trackId?)`.
pub fn add_clip(clip: Clip, track_id: Option<String>) -> EditorCommand {
    EditorCommand::AddClip { clip, trackId: track_id }
}
/// TS: `deleteClip(clipId)` delegates to `deleteClips([clipId])`.
pub fn delete_clip(clip_id: &str) -> EditorCommand {
    delete_clips(vec![clip_id.to_string()])
}
/// TS: `deleteClips(clipIds)`.
pub fn delete_clips(clip_ids: Vec<String>) -> EditorCommand {
    EditorCommand::DeleteClip { clipIds: clip_ids }
}
/// TS: `moveClip(clipId, newStart, newTrackId?)`.
pub fn move_clip(clip_id: &str, new_start: f64, new_track_id: Option<String>) -> EditorCommand {
    EditorCommand::MoveClip {
        clipId: clip_id.to_string(),
        newStart: new_start,
        newTrackId: new_track_id,
    }
}
/// TS: `updateTransform(clipId, patch)` — partial transform on UPDATE_CLIP.
pub fn update_transform(clip_id: &str, patch: TransformPatch) -> EditorCommand {
    EditorCommand::UpdateClip {
        clipId: clip_id.to_string(),
        details: None,
        transform: Some(patch),
        display: None,
        trim: None,
        name: None,
        appliedEffects: None,
    }
}
/// TS: `updateDetails(clipId, patch)` — partial details on UPDATE_CLIP.
pub fn update_details(clip_id: &str, patch: Value) -> EditorCommand {
    EditorCommand::UpdateClip {
        clipId: clip_id.to_string(),
        details: Some(patch),
        transform: None,
        display: None,
        trim: None,
        name: None,
        appliedEffects: None,
    }
}
/// TS: `setVolume(clipId, percent)` — percent canonical 0–200, 100 = unity.
pub fn set_volume(clip_id: &str, percent_0_200: f64) -> EditorCommand {
    update_details(
        clip_id,
        serde_json::json!({"volume": percent_0_200.max(0.0).min(200.0)}),
    )
}
/// TS: `setOpacity(clipId, value)` — UI value is percent; engine stores 0–1.
pub fn set_opacity(clip_id: &str, value_percent: f64) -> EditorCommand {
    update_transform(
        clip_id,
        TransformPatch { opacity: Some((value_percent / 100.0).max(0.0).min(1.0)), ..Default::default() },
    )
}
/// TS: `setOpacityRaw(clipId, value01)` — already engine units.
pub fn set_opacity_raw(clip_id: &str, value_0_1: f64) -> EditorCommand {
    update_transform(
        clip_id,
        TransformPatch { opacity: Some(value_0_1.max(0.0).min(1.0)), ..Default::default() },
    )
}
/// TS: `applyEffect(clipId, effect)`.
pub fn apply_effect(clip_id: &str, effect: AppliedEffect) -> EditorCommand {
    EditorCommand::ApplyEffect { clipId: clip_id.to_string(), effect }
}
/// TS: `setSelection(clipIds)` — never undoable (engine skips history).
pub fn set_selection(clip_ids: Vec<String>) -> EditorCommand {
    EditorCommand::SetSelection { clipIds: clip_ids }
}
/// TS: `setPlayhead(timeMs)` — playhead-only, never undoable.
pub fn set_playhead(time_ms: f64) -> EditorCommand {
    EditorCommand::SetPlayhead { timeMs: time_ms }
}
/// TS: `setZoom(zoom)`.
pub fn set_zoom(zoom: f64) -> EditorCommand {
    EditorCommand::SetZoom { zoom }
}
/// TS: `splitClip(clipId, splitTimeMs)`.
pub fn split_clip(clip_id: &str, split_time_ms: f64) -> EditorCommand {
    EditorCommand::SplitClip { clipId: clip_id.to_string(), splitTimeMs: split_time_ms }
}
/// TS: `setClipLabel(clipId, label?)` — label color key or undefined.
pub fn set_clip_label(clip_id: &str, label: Option<String>) -> EditorCommand {
    EditorCommand::SetClipLabel { clipId: clip_id.to_string(), label }
}
/// TS: `linkClips(clipIds)` — assigns shared linkGroupId.
pub fn link_clips(clip_ids: Vec<String>) -> EditorCommand {
    EditorCommand::LinkClips { clipIds: clip_ids }
}
/// TS: `setTool(tool)` — engine tool union (editing-toolbar ids).
pub fn set_tool(tool: crate::model::ActiveTool) -> EditorCommand {
    EditorCommand::SetTool { tool }
}

/// TS: `rippleDelete(regions, scope, opts)` — canonical timeline primitive.
pub fn ripple_delete(
    regions: Vec<TimeRange>,
    scope: RippleScope,
    preserve_linked_sync: bool,
) -> EditorCommand {
    EditorCommand::RippleDelete {
        regions,
        scope,
        preserveLinkedSync: preserve_linked_sync,
    }
}

/// TS `EDIT_MUTATION_COMMANDS`: structural timeline mutations used for
/// edit-driven media warm-up/play stabilization. This is command classification,
/// not UI wiring.
pub fn is_edit_mutation_command(cmd: &EditorCommand) -> bool {
    matches!(
        cmd,
        EditorCommand::SplitClip { .. }
            | EditorCommand::TrimClip { .. }
            | EditorCommand::TrimClipEdge { .. }
            | EditorCommand::MoveClip { .. }
            | EditorCommand::CloneClip { .. }
            | EditorCommand::CloneClipToNewLane { .. }
            | EditorCommand::DeleteClip { .. }
            | EditorCommand::AddClip { .. }
            | EditorCommand::UpdateClip { .. }
            | EditorCommand::LinkClips { .. }
            | EditorCommand::UnlinkClips { .. }
            | EditorCommand::MergeClips { .. }
            | EditorCommand::UnmergeClip { .. }
            | EditorCommand::AddTrack { .. }
            | EditorCommand::RemoveTrack { .. }
            | EditorCommand::UpdateTrack { .. }
            | EditorCommand::InsertTrackAbove { .. }
            | EditorCommand::InsertTrackBelow { .. }
            | EditorCommand::ApplyTransition { .. }
            | EditorCommand::RemoveTransition { .. }
            | EditorCommand::ApplyEffect { .. }
            | EditorCommand::RemoveEffect { .. }
            | EditorCommand::ToggleEffect { .. }
            | EditorCommand::RippleDelete { .. }
            | EditorCommand::Undo
            | EditorCommand::Redo
            | EditorCommand::LoadProject(_)
    )
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire_tag(cmd: EditorCommand) -> String {
        serde_json::to_value(&cmd).unwrap()["type"].as_str().unwrap().to_string()
    }

    /// Wire tags must equal TS action strings byte-for-byte.
    #[test]
    fn wire_tags_match_ts_action_strings() {
        let cases: Vec<(EditorCommand, &str)> = vec![
            (delete_clip("c1"), "DELETE_CLIP"),
            (set_playhead(10.0), "SET_PLAYHEAD"),
            (set_selection(vec!["a".into()]), "SET_SELECTION"),
            (set_zoom(2.0), "SET_ZOOM"),
            (EditorCommand::Undo, "UNDO"),
            (EditorCommand::Redo, "REDO"),
            (EditorCommand::SetPlaybackRate { rate: 1.5 }, "SET_PLAYBACK_RATE"),
            (EditorCommand::ClearMarks, "CLEAR_MARKS"),
            (EditorCommand::AddFolder { folder: ProjectFolder { id: "f".into(), name: "F".into(), created_at: 0 } }, "ADD_FOLDER"),
            (EditorCommand::SetGuides { visible: Some(true), composition: None, aspectRatio: None, safeZone: None, customOverlay: None }, "SET_GUIDES"),
        ];
        for (cmd, tag) in cases {
            assert_eq!(wire_tag(cmd), tag, "wire tag for {tag}");
        }
        let v = serde_json::to_value(EditorCommand::RippleDelete {
            regions: vec![crate::model::TimeRange { from: 1000.0, to: 2000.0 }],
            scope: RippleScope::AllUnlocked,
            preserveLinkedSync: true,
        })
        .unwrap();
        assert_eq!(v["type"], "RIPPLE_DELETE");
        assert_eq!(v["payload"]["scope"]["mode"], "all-unlocked");

        // Payload keys are TS camelCase.
        let v = serde_json::to_value(move_clip("c", 500.0, None)).unwrap();
        assert!(v["payload"]["newStart"].is_number());
        assert!(v["payload"]["clipId"].is_string());
        let v = serde_json::to_value(EditorCommand::SetScroll { scrollX: Some(10.0), scrollY: Some(20.0) }).unwrap();
        assert_eq!(v["payload"]["scrollX"], 10.0);
        assert_eq!(v["payload"]["scrollY"], 20.0);
    }

    #[test]
    fn delete_clip_payload_matches_ts_clip_ids_array() {
        let v = serde_json::to_value(delete_clip("c1")).unwrap();
        assert_eq!(v["payload"]["clipIds"], serde_json::json!(["c1"]));
    }

    #[test]
    fn set_volume_writes_percent_details() {
        let EditorCommand::UpdateClip { details: Some(patch), .. } = set_volume("c", 150.0) else {
            panic!("wrong variant")
        };
        assert_eq!(patch["volume"], 150.0);
    }
}
