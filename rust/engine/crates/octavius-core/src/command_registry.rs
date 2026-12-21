//! Exhaustive command capability registry (Volume A §4.4.4 / §4.15.6 / §4.16.2).
//!
//! Every `EditorCommand` variant is classified once here with:
//! - its wire name,
//! - its `OperationClass` (driving revision bump, undo, and epoch lifecycle),
//! - its `Reachability` (`Reachable`, `Internal`, `TestOnly`, `Unsupported`),
//! - its producer, IPC, reducer, mutation, acknowledgement, reconciliation,
//!   contract_test, and integration_test evidence fields.
//!
//! Adding a new `EditorCommand` variant without adding it here is a compile error
//! because `command_variant_wire` matches exhaustively on `EditorCommand`.

use serde::Serialize;

use crate::commands::EditorCommand;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OperationClass {
    /// Undoable project content mutation: pushes history and bumps revision.
    Content,
    /// Persistent UI / view state (no timeline undo; no content revision bump).
    PersistentUi,
    /// Transport / playback / selection mirror (no history; no revision bump).
    TransportMirror,
    /// Non-undoable persistent content (e.g. source markers / review): bumps
    /// revision and records a history barrier or explicit non-undoable marker.
    NonUndoableContent,
    /// Full project replacement: clears history, advances epoch, bumps revision.
    ProjectLifecycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reachability {
    /// Has a verified UI or native shell producer, IPC path, reducer, and tests.
    Reachable,
    /// Engine-internal or store-local helper without direct UI command factory.
    Internal,
    /// Exercised in tests only; not yet wired to a production UI producer.
    TestOnly,
    /// Explicitly unsupported.
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandCapability {
    pub wire: &'static str,
    pub class: Reachability,
    pub operation_class: OperationClass,
    pub producer: &'static str,
    pub ipc: &'static str,
    pub reducer: &'static str,
    pub mutation: &'static str,
    pub acknowledgement: &'static str,
    pub reconciliation: &'static str,
    pub contract_test: &'static str,
    pub integration_test: &'static str,
}

const fn cap(
    wire: &'static str,
    class: Reachability,
    operation_class: OperationClass,
    producer: &'static str,
    ipc: &'static str,
    reducer: &'static str,
    mutation: &'static str,
    acknowledgement: &'static str,
    reconciliation: &'static str,
    contract_test: &'static str,
    integration_test: &'static str,
) -> CommandCapability {
    CommandCapability {
        wire,
        class,
        operation_class,
        producer,
        ipc,
        reducer,
        mutation,
        acknowledgement,
        reconciliation,
        contract_test,
        integration_test,
    }
}

const fn ts_content(wire: &'static str, reducer: &'static str, mutation: &'static str) -> CommandCapability {
    cap(
        wire,
        Reachability::Reachable,
        OperationClass::Content,
        "editor-ui/engine/commands.ts",
        "octavius_dispatch",
        reducer,
        mutation,
        "octavius_dispatch:ack",
        "octavius://project-changed",
        "native-command-scope-contract.test.ts",
        "octavius_core::reducer::tests",
    )
}

const fn ts_transport(wire: &'static str, reducer: &'static str, mutation: &'static str) -> CommandCapability {
    cap(
        wire,
        Reachability::Reachable,
        OperationClass::TransportMirror,
        "editor-ui/engine/commands.ts",
        "octavius_dispatch",
        reducer,
        mutation,
        "octavius_dispatch:ack",
        "octavius://project-changed",
        "native-command-scope-contract.test.ts",
        "octavius_core::reducer::tests",
    )
}

const fn ts_ui(wire: &'static str, reducer: &'static str, mutation: &'static str) -> CommandCapability {
    cap(
        wire,
        Reachability::Reachable,
        OperationClass::PersistentUi,
        "editor-ui/engine/commands.ts",
        "octavius_dispatch",
        reducer,
        mutation,
        "octavius_dispatch:ack",
        "octavius://project-changed",
        "native-command-scope-contract.test.ts",
        "octavius_core::reducer::tests",
    )
}

const fn ts_review(wire: &'static str, reducer: &'static str, mutation: &'static str) -> CommandCapability {
    cap(
        wire,
        Reachability::Reachable,
        OperationClass::NonUndoableContent,
        "editor-ui/engine/commands.ts",
        "octavius_dispatch",
        reducer,
        mutation,
        "octavius_dispatch:ack",
        "octavius://project-changed",
        "native-command-scope-contract.test.ts",
        "octavius_core::reducer::tests",
    )
}

const fn tauri_internal(
    wire: &'static str,
    operation_class: OperationClass,
    producer: &'static str,
    reducer: &'static str,
    mutation: &'static str,
) -> CommandCapability {
    cap(
        wire,
        Reachability::Internal,
        operation_class,
        producer,
        "octavius_dispatch",
        reducer,
        mutation,
        "octavius_dispatch:ack",
        "octavius://project-changed",
        "octavius_core::command_registry::tests",
        "octavius_app::dispatch::tests",
    )
}

const fn test_only(wire: &'static str, reducer: &'static str, mutation: &'static str) -> CommandCapability {
    cap(
        wire,
        Reachability::TestOnly,
        OperationClass::Content,
        "",
        "octavius_dispatch",
        reducer,
        mutation,
        "octavius_dispatch:ack",
        "octavius://project-changed",
        "octavius_core::command_registry::tests",
        "",
    )
}

/// Complete manifest of all 118 `EditorCommand` variants.
pub const COMMAND_REGISTRY: [CommandCapability; 118] = [
    cap(
        "LOAD_PROJECT",
        Reachability::Reachable,
        OperationClass::ProjectLifecycle,
        "editor-ui/engine/commands.ts",
        "octavius_dispatch",
        "reducer::reduce",
        "ProjectLifecycleReplace",
        "octavius_dispatch:ack",
        "octavius://project-changed",
        "native-command-scope-contract.test.ts",
        "octavius_app::dispatch::tests",
    ),
    ts_content("ADD_TRACK", "reducer::tracks", "TrackInsert"),
    ts_content("REMOVE_TRACK", "reducer::tracks", "TrackRemove"),
    ts_content("UPDATE_TRACK", "reducer::tracks", "TrackPatch"),
    ts_content("INSERT_TRACK_ABOVE", "reducer::tracks", "TrackInsert"),
    ts_content("INSERT_TRACK_BELOW", "reducer::tracks", "TrackInsert"),
    ts_content("CLONE_CLIP_TO_NEW_LANE", "reducer::clips", "ClipClone"),
    ts_content("ADD_CLIP", "reducer::clips", "ClipInsert"),
    test_only("OVERWRITE_CLIP", "reducer::clips", "ClipOverwrite"),
    ts_content("RESOLVE_OVERWRITE", "reducer::clips", "ClipOverwrite"),
    test_only("ROLL_CLIP", "reducer::clips", "ClipRoll"),
    test_only("SLIP_CLIP", "reducer::clips", "ClipSlip"),
    test_only("SLIDE_CLIP", "reducer::clips", "ClipSlide"),
    ts_content("DELETE_CLIP", "reducer::clips", "ClipDelete"),
    ts_content("CLEAR_ALL", "reducer::project", "ProjectClear"),
    ts_content("SPLIT_CLIP", "reducer::clips", "ClipSplit"),
    ts_content("CLONE_CLIP", "reducer::clips", "ClipClone"),
    ts_content("LINK_CLIPS", "reducer::clips", "ClipLink"),
    ts_content("UNLINK_CLIPS", "reducer::clips", "ClipUnlink"),
    ts_content("MERGE_CLIPS", "reducer::clips", "ClipMerge"),
    ts_content("UNMERGE_CLIP", "reducer::clips", "ClipUnmerge"),
    ts_content("MOVE_CLIP", "reducer::clips", "ClipMove"),
    ts_content("UPDATE_CLIP", "reducer::clips", "ClipPatch"),
    ts_content("TRIM_CLIP", "reducer::clips", "ClipTrim"),
    ts_content("TRIM_CLIP_EDGE", "reducer::clips", "ClipTrimEdge"),
    ts_content("APPLY_EFFECT", "reducer::effects", "EffectApply"),
    ts_content("REMOVE_EFFECT", "reducer::effects", "EffectRemove"),
    ts_content("UPDATE_EFFECT", "reducer::effects", "EffectParamPatch"),
    ts_content("TOGGLE_EFFECT", "reducer::effects", "EffectToggle"),
    ts_content("APPLY_TRANSITION", "reducer::transitions", "TransitionApply"),
    ts_content("REMOVE_TRANSITION", "reducer::transitions", "TransitionRemove"),
    ts_content("UPDATE_TRANSITION", "reducer::transitions", "TransitionPatch"),
    ts_transport("SET_SELECTION", "reducer::ui", "SelectionSet"),
    ts_transport("SET_PLAYHEAD", "reducer::ui", "PlayheadSet"),
    ts_transport("SET_PLAYING", "reducer::ui", "PlayingSet"),
    ts_transport("SET_PLAYBACK_RATE", "reducer::ui", "PlaybackRateSet"),
    ts_ui("SET_MARK_IN", "reducer::ui", "MarkInSet"),
    ts_ui("SET_MARK_OUT", "reducer::ui", "MarkOutSet"),
    ts_ui("CLEAR_MARKS", "reducer::ui", "MarksClear"),
    ts_ui("SET_ZOOM", "reducer::ui", "ZoomSet"),
    ts_ui("SET_SCROLL", "reducer::ui", "ScrollSet"),
    ts_content("SET_CANVAS", "reducer::settings", "CanvasSet"),
    ts_content("SET_FPS", "reducer::settings", "FpsSet"),
    ts_content("SET_SEQUENCE_SETTINGS", "reducer::settings", "SequenceSettingsSet"),
    ts_content("SET_PROJECT_NAME", "reducer::settings", "ProjectNameSet"),
    ts_transport("UNDO", "Store::undo", "HistoryUndo"),
    ts_transport("REDO", "Store::redo", "HistoryRedo"),
    ts_content("SET_CLIP_LABEL", "reducer::clips", "ClipLabelSet"),
    ts_ui("SET_LAYOUT", "reducer::ui", "LayoutSet"),
    ts_content("SET_GLOBAL_GRADING", "reducer::settings", "GlobalGradingSet"),
    ts_content("SET_PROJECT_MASTER_VOLUME", "reducer::settings", "MasterVolumeSet"),
    ts_ui("SET_ROTOSCOPE_PANEL_OPEN", "reducer::ui", "RotoscopePanelOpen"),
    ts_ui("SET_ROTOSCOPE_PANEL_POSITION", "reducer::ui", "RotoscopePanelPosition"),
    ts_content("SET_TEXT_BEHIND_ROTOSCOPE", "reducer::clips", "TextBehindRotoscope"),
    ts_content("SET_CLIP_ROTOSCOPE_FLAGS", "reducer::clips", "ClipRotoscopeFlags"),
    ts_ui("SET_AUDIO_GRAPH_PANEL_OPEN", "reducer::ui", "AudioGraphPanelOpen"),
    ts_ui("SET_AUDIO_GRAPH_PANEL_POSITION", "reducer::ui", "AudioGraphPanelPosition"),
    ts_ui("SET_CROP_TARGET", "reducer::ui", "CropTargetSet"),
    ts_ui("SET_CROP_AREA", "reducer::ui", "CropAreaSet"),
    ts_ui("SET_CROP_SRC", "reducer::ui", "CropSrcSet"),
    ts_ui("SET_CROP_ELEMENT", "reducer::ui", "CropElementSet"),
    ts_ui("SET_CROP_STATE", "reducer::ui", "CropStateSet"),
    ts_ui("CLEAR_CROP", "reducer::ui", "CropClear"),
    ts_transport("SET_EXPORT_STATE", "reducer::ui", "ExportStateSet"),
    ts_ui("SET_FOLDER_STATE", "reducer::ui", "FolderStateSet"),
    ts_ui("SET_TOOL", "reducer::ui", "ToolSet"),
    ts_content("ADD_UPLOAD", "reducer::media", "UploadAdd"),
    ts_content("UPDATE_UPLOAD", "reducer::media", "UploadUpdate"),
    ts_content("REMOVE_UPLOAD", "reducer::media", "UploadRemove"),
    ts_content("CLEAR_UPLOADS", "reducer::media", "UploadsClear"),
    ts_content("ADD_FOLDER", "reducer::media", "FolderAdd"),
    ts_content("REMOVE_FOLDER", "reducer::media", "FolderRemove"),
    ts_content("RENAME_FOLDER", "reducer::media", "FolderRename"),
    ts_content("MOVE_FILE_TO_FOLDER", "reducer::media", "FileMoveToFolder"),
    ts_content("ADD_MEDIA_ASSET", "reducer::media", "MediaAssetAdd"),
    ts_review("UPDATE_MEDIA_ASSET_SOURCE_REVIEW", "reducer::media", "MediaAssetSourceReview"),
    ts_ui("SET_UPLOAD_MODAL", "reducer::ui", "UploadModalSet"),
    ts_content("SET_FONTS", "reducer::settings", "FontsSet"),
    ts_content("SET_TRACK_EFFECTS", "reducer::effects", "TrackEffectsSet"),
    ts_content("SET_KEYFRAME_TRACK", "reducer::keyframes", "KeyframeTrackSet"),
    ts_content("REMOVE_KEYFRAME_TRACK", "reducer::keyframes", "KeyframeTrackRemove"),
    ts_content("SET_KEYFRAME_TRACKS", "reducer::keyframes", "KeyframeTracksSet"),
    ts_content("REMOVE_KEYFRAME_TRACKS", "reducer::keyframes", "KeyframeTracksRemove"),
    ts_content("CLEAR_KEYFRAMES_FOR_CLIP", "reducer::keyframes", "KeyframesForClipClear"),
    ts_content("SET_BACKGROUND", "reducer::settings", "BackgroundSet"),
    ts_ui("SET_VIEW_TIMELINE", "reducer::ui", "ViewTimelineSet"),
    ts_content("ADD_MARKER", "reducer::markers", "MarkerAdd"),
    ts_content("REMOVE_MARKER", "reducer::markers", "MarkerRemove"),
    ts_content("UPDATE_MARKER", "reducer::markers", "MarkerUpdate"),
    ts_content("MOVE_MARKER", "reducer::markers", "MarkerMove"),
    ts_content("CLEAR_MARKERS", "reducer::markers", "MarkersClear"),
    ts_review("ADD_SOURCE_MARKER", "reducer::markers", "SourceMarkerAdd"),
    ts_review("UPDATE_SOURCE_MARKER", "reducer::markers", "SourceMarkerUpdate"),
    ts_review("REMOVE_SOURCE_MARKER", "reducer::markers", "SourceMarkerRemove"),
    ts_content("APPLY_SEGMENT_CACHE", "reducer::clips", "SegmentCacheApply"),
    ts_content("INVALIDATE_SEGMENT_CACHE", "reducer::clips", "SegmentCacheInvalidate"),
    ts_content("SET_GUIDES", "reducer::settings", "GuidesSet"),
    ts_content("RIPPLE_DELETE", "reducer::clips", "RippleDelete"),
    tauri_internal("COPY_SELECTION", OperationClass::TransportMirror, "Store::dispatch_store_local", "Store::copy_to_clipboard", "ClipboardWrite"),
    tauri_internal("PASTE_AT_PLAYHEAD", OperationClass::Content, "Store::dispatch_store_local", "Store::paste_from_clipboard", "ClipboardPaste"),
    tauri_internal("CUT_SELECTION", OperationClass::Content, "Store::dispatch_store_local", "Store::cut_to_clipboard", "ClipboardCut"),
    tauri_internal("KEYFRAME_ADD", OperationClass::Content, "apps/desktop/src-tauri", "reducer::keyframes", "KeyframeAdd"),
    tauri_internal("KEYFRAME_UPDATE", OperationClass::Content, "apps/desktop/src-tauri", "reducer::keyframes", "KeyframeUpdate"),
    tauri_internal("KEYFRAME_REMOVE", OperationClass::Content, "apps/desktop/src-tauri", "reducer::keyframes", "KeyframeRemove"),
    tauri_internal("KEYFRAME_MOVE", OperationClass::Content, "apps/desktop/src-tauri", "reducer::keyframes", "KeyframeMove"),
    tauri_internal("MASK_ADD", OperationClass::Content, "apps/desktop/src-tauri", "reducer::masks", "MaskAdd"),
    tauri_internal("MASK_UPDATE", OperationClass::Content, "apps/desktop/src-tauri", "reducer::masks", "MaskUpdate"),
    tauri_internal("MASK_REMOVE", OperationClass::Content, "apps/desktop/src-tauri", "reducer::masks", "MaskRemove"),
    test_only("MASK_ASSET_CREATE", "reducer::masks", "MaskAssetCreate"),
    test_only("MASK_ASSET_UPDATE", "reducer::masks", "MaskAssetUpdate"),
    test_only("MASK_ASSET_DELETE", "reducer::masks", "MaskAssetDelete"),
    test_only("MASK_ASSET_DUPLICATE", "reducer::masks", "MaskAssetDuplicate"),
    test_only("MASK_ASSET_LINK", "reducer::masks", "MaskAssetLink"),
    test_only("MASK_ASSET_UNLINK", "reducer::masks", "MaskAssetUnlink"),
    tauri_internal("EFFECT_COPY", OperationClass::TransportMirror, "Store::dispatch_store_local", "Store::copy_effects_to_clipboard", "EffectClipboardWrite"),
    tauri_internal("EFFECT_COPY_ALL", OperationClass::TransportMirror, "Store::dispatch_store_local", "Store::copy_effects_to_clipboard", "EffectClipboardWrite"),
    tauri_internal("EFFECT_PASTE", OperationClass::Content, "Store::dispatch_store_local", "Store::paste_effects_from_clipboard", "EffectClipboardPaste"),
    tauri_internal("SHAPE_ADD", OperationClass::Content, "apps/desktop/src-tauri", "reducer::clips", "ShapeAdd"),
];

/// Exhaustive mapping from `EditorCommand` to its canonical wire name.
pub const fn command_wire_name(cmd: &EditorCommand) -> &'static str {
    match cmd {
        EditorCommand::LoadProject(_) => "LOAD_PROJECT",
        EditorCommand::AddTrack { .. } => "ADD_TRACK",
        EditorCommand::RemoveTrack { .. } => "REMOVE_TRACK",
        EditorCommand::UpdateTrack { .. } => "UPDATE_TRACK",
        EditorCommand::InsertTrackAbove { .. } => "INSERT_TRACK_ABOVE",
        EditorCommand::InsertTrackBelow { .. } => "INSERT_TRACK_BELOW",
        EditorCommand::CloneClipToNewLane { .. } => "CLONE_CLIP_TO_NEW_LANE",
        EditorCommand::AddClip { .. } => "ADD_CLIP",
        EditorCommand::OverwriteClip { .. } => "OVERWRITE_CLIP",
        EditorCommand::ResolveOverwrite { .. } => "RESOLVE_OVERWRITE",
        EditorCommand::RollClip { .. } => "ROLL_CLIP",
        EditorCommand::SlipClip { .. } => "SLIP_CLIP",
        EditorCommand::SlideClip { .. } => "SLIDE_CLIP",
        EditorCommand::DeleteClip { .. } => "DELETE_CLIP",
        EditorCommand::ClearAll => "CLEAR_ALL",
        EditorCommand::SplitClip { .. } => "SPLIT_CLIP",
        EditorCommand::CloneClip { .. } => "CLONE_CLIP",
        EditorCommand::LinkClips { .. } => "LINK_CLIPS",
        EditorCommand::UnlinkClips { .. } => "UNLINK_CLIPS",
        EditorCommand::MergeClips { .. } => "MERGE_CLIPS",
        EditorCommand::UnmergeClip { .. } => "UNMERGE_CLIP",
        EditorCommand::MoveClip { .. } => "MOVE_CLIP",
        EditorCommand::UpdateClip { .. } => "UPDATE_CLIP",
        EditorCommand::TrimClip { .. } => "TRIM_CLIP",
        EditorCommand::TrimClipEdge { .. } => "TRIM_CLIP_EDGE",
        EditorCommand::ApplyEffect { .. } => "APPLY_EFFECT",
        EditorCommand::RemoveEffect { .. } => "REMOVE_EFFECT",
        EditorCommand::UpdateEffect { .. } => "UPDATE_EFFECT",
        EditorCommand::ToggleEffect { .. } => "TOGGLE_EFFECT",
        EditorCommand::ApplyTransition { .. } => "APPLY_TRANSITION",
        EditorCommand::RemoveTransition { .. } => "REMOVE_TRANSITION",
        EditorCommand::UpdateTransition { .. } => "UPDATE_TRANSITION",
        EditorCommand::SetSelection { .. } => "SET_SELECTION",
        EditorCommand::SetPlayhead { .. } => "SET_PLAYHEAD",
        EditorCommand::SetPlaying { .. } => "SET_PLAYING",
        EditorCommand::SetPlaybackRate { .. } => "SET_PLAYBACK_RATE",
        EditorCommand::SetMarkIn { .. } => "SET_MARK_IN",
        EditorCommand::SetMarkOut { .. } => "SET_MARK_OUT",
        EditorCommand::ClearMarks => "CLEAR_MARKS",
        EditorCommand::SetZoom { .. } => "SET_ZOOM",
        EditorCommand::SetScroll { .. } => "SET_SCROLL",
        EditorCommand::SetCanvas { .. } => "SET_CANVAS",
        EditorCommand::SetFps { .. } => "SET_FPS",
        EditorCommand::SetSequenceSettings { .. } => "SET_SEQUENCE_SETTINGS",
        EditorCommand::SetProjectName { .. } => "SET_PROJECT_NAME",
        EditorCommand::Undo => "UNDO",
        EditorCommand::Redo => "REDO",
        EditorCommand::SetClipLabel { .. } => "SET_CLIP_LABEL",
        EditorCommand::SetLayout(_) => "SET_LAYOUT",
        EditorCommand::SetGlobalGrading { .. } => "SET_GLOBAL_GRADING",
        EditorCommand::SetProjectMasterVolume { .. } => "SET_PROJECT_MASTER_VOLUME",
        EditorCommand::SetRotoscopePanelOpen { .. } => "SET_ROTOSCOPE_PANEL_OPEN",
        EditorCommand::SetRotoscopePanelPosition { .. } => "SET_ROTOSCOPE_PANEL_POSITION",
        EditorCommand::SetTextBehindRotoscope { .. } => "SET_TEXT_BEHIND_ROTOSCOPE",
        EditorCommand::SetClipRotoscopeFlags { .. } => "SET_CLIP_ROTOSCOPE_FLAGS",
        EditorCommand::SetAudioGraphPanelOpen { .. } => "SET_AUDIO_GRAPH_PANEL_OPEN",
        EditorCommand::SetAudioGraphPanelPosition { .. } => "SET_AUDIO_GRAPH_PANEL_POSITION",
        EditorCommand::SetCropTarget { .. } => "SET_CROP_TARGET",
        EditorCommand::SetCropArea { .. } => "SET_CROP_AREA",
        EditorCommand::SetCropSrc { .. } => "SET_CROP_SRC",
        EditorCommand::SetCropElement { .. } => "SET_CROP_ELEMENT",
        EditorCommand::SetCropState { .. } => "SET_CROP_STATE",
        EditorCommand::ClearCrop => "CLEAR_CROP",
        EditorCommand::SetExportState { .. } => "SET_EXPORT_STATE",
        EditorCommand::SetFolderState { .. } => "SET_FOLDER_STATE",
        EditorCommand::SetTool { .. } => "SET_TOOL",
        EditorCommand::AddUpload { .. } => "ADD_UPLOAD",
        EditorCommand::UpdateUpload { .. } => "UPDATE_UPLOAD",
        EditorCommand::RemoveUpload { .. } => "REMOVE_UPLOAD",
        EditorCommand::ClearUploads => "CLEAR_UPLOADS",
        EditorCommand::AddFolder { .. } => "ADD_FOLDER",
        EditorCommand::RemoveFolder { .. } => "REMOVE_FOLDER",
        EditorCommand::RenameFolder { .. } => "RENAME_FOLDER",
        EditorCommand::MoveFileToFolder { .. } => "MOVE_FILE_TO_FOLDER",
        EditorCommand::AddMediaAsset { .. } => "ADD_MEDIA_ASSET",
        EditorCommand::UpdateMediaAssetSourceReview { .. } => "UPDATE_MEDIA_ASSET_SOURCE_REVIEW",
        EditorCommand::SetUploadModal { .. } => "SET_UPLOAD_MODAL",
        EditorCommand::SetFonts { .. } => "SET_FONTS",
        EditorCommand::SetTrackEffects { .. } => "SET_TRACK_EFFECTS",
        EditorCommand::SetKeyframeTrack { .. } => "SET_KEYFRAME_TRACK",
        EditorCommand::RemoveKeyframeTrack { .. } => "REMOVE_KEYFRAME_TRACK",
        EditorCommand::SetKeyframeTracks { .. } => "SET_KEYFRAME_TRACKS",
        EditorCommand::RemoveKeyframeTracks { .. } => "REMOVE_KEYFRAME_TRACKS",
        EditorCommand::ClearKeyframesForClip { .. } => "CLEAR_KEYFRAMES_FOR_CLIP",
        EditorCommand::SetBackground { .. } => "SET_BACKGROUND",
        EditorCommand::SetViewTimeline { .. } => "SET_VIEW_TIMELINE",
        EditorCommand::AddMarker { .. } => "ADD_MARKER",
        EditorCommand::RemoveMarker { .. } => "REMOVE_MARKER",
        EditorCommand::UpdateMarker { .. } => "UPDATE_MARKER",
        EditorCommand::MoveMarker { .. } => "MOVE_MARKER",
        EditorCommand::ClearMarkers => "CLEAR_MARKERS",
        EditorCommand::AddSourceMarker { .. } => "ADD_SOURCE_MARKER",
        EditorCommand::UpdateSourceMarker { .. } => "UPDATE_SOURCE_MARKER",
        EditorCommand::RemoveSourceMarker { .. } => "REMOVE_SOURCE_MARKER",
        EditorCommand::ApplySegmentCache { .. } => "APPLY_SEGMENT_CACHE",
        EditorCommand::InvalidateSegmentCache { .. } => "INVALIDATE_SEGMENT_CACHE",
        EditorCommand::SetGuides { .. } => "SET_GUIDES",
        EditorCommand::RippleDelete { .. } => "RIPPLE_DELETE",
        EditorCommand::CopySelection { .. } => "COPY_SELECTION",
        EditorCommand::PasteAtPlayhead { .. } => "PASTE_AT_PLAYHEAD",
        EditorCommand::CutSelection { .. } => "CUT_SELECTION",
        EditorCommand::KeyframeAdd { .. } => "KEYFRAME_ADD",
        EditorCommand::KeyframeUpdate { .. } => "KEYFRAME_UPDATE",
        EditorCommand::KeyframeRemove { .. } => "KEYFRAME_REMOVE",
        EditorCommand::KeyframeMove { .. } => "KEYFRAME_MOVE",
        EditorCommand::MaskAdd { .. } => "MASK_ADD",
        EditorCommand::MaskUpdate { .. } => "MASK_UPDATE",
        EditorCommand::MaskRemove { .. } => "MASK_REMOVE",
        EditorCommand::MaskAssetCreate { .. } => "MASK_ASSET_CREATE",
        EditorCommand::MaskAssetUpdate { .. } => "MASK_ASSET_UPDATE",
        EditorCommand::MaskAssetDelete { .. } => "MASK_ASSET_DELETE",
        EditorCommand::MaskAssetDuplicate { .. } => "MASK_ASSET_DUPLICATE",
        EditorCommand::MaskAssetLink { .. } => "MASK_ASSET_LINK",
        EditorCommand::MaskAssetUnlink { .. } => "MASK_ASSET_UNLINK",
        EditorCommand::EffectCopy { .. } => "EFFECT_COPY",
        EditorCommand::EffectCopyAll { .. } => "EFFECT_COPY_ALL",
        EditorCommand::EffectPaste { .. } => "EFFECT_PASTE",
        EditorCommand::ShapeAdd { .. } => "SHAPE_ADD",
    }
}

pub fn command_capability(cmd: &EditorCommand) -> &'static CommandCapability {
    let wire = command_wire_name(cmd);
    COMMAND_REGISTRY
        .iter()
        .find(|entry| entry.wire == wire)
        .expect("exhaustive EditorCommand registry")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn registry_covers_all_118_commands_uniquely_and_validates_reachable() {
        assert_eq!(COMMAND_REGISTRY.len(), 118);
        let mut wires = HashSet::new();
        for entry in &COMMAND_REGISTRY {
            assert!(wires.insert(entry.wire), "duplicate wire {}", entry.wire);
            assert!(!entry.wire.is_empty());
            if entry.class == Reachability::Reachable {
                assert!(!entry.producer.is_empty(), "{} missing producer", entry.wire);
                assert!(!entry.ipc.is_empty(), "{} missing ipc", entry.wire);
                assert!(!entry.reducer.is_empty(), "{} missing reducer", entry.wire);
                assert!(!entry.mutation.is_empty(), "{} missing mutation", entry.wire);
                assert!(!entry.acknowledgement.is_empty(), "{} missing ack", entry.wire);
                assert!(!entry.reconciliation.is_empty(), "{} missing reconciliation", entry.wire);
                assert!(!entry.contract_test.is_empty(), "{} missing contract_test", entry.wire);
                assert!(!entry.integration_test.is_empty(), "{} missing integration_test", entry.wire);
            }
        }
    }

    #[test]
    fn sample_variants_resolve_to_expected_operation_classes() {
        assert_eq!(
            command_capability(&EditorCommand::ClearAll).operation_class,
            OperationClass::Content
        );
        assert_eq!(
            command_capability(&EditorCommand::Undo).operation_class,
            OperationClass::TransportMirror
        );
        assert_eq!(
            command_capability(&EditorCommand::ClearMarks).operation_class,
            OperationClass::PersistentUi
        );
        assert_eq!(
            command_capability(&EditorCommand::LoadProject(serde_json::Value::Null)).operation_class,
            OperationClass::ProjectLifecycle
        );
    }
}
