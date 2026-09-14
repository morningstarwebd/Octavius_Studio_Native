//! Bridge between the editor-core snapshot (`asset://` ecosystem contract)
//! and the engine's asset store (`runtime://sha256` durable-library alias).
//!
//! `.octproj` keeps portable `asset://sha256:<hex>` URIs (spec §8 — no
//! Rust-only types in the project file). The renderer stack resolves media
//! through `ner_decoder::AssetStore`, which speaks `runtime://sha256:<hex>`
//! (and plain paths). This module performs the ONE prefix rewrite at the
//! engine boundary for both preview and export, so the two stay identical.

use ner_protocol::snapshot::ExportSnapshot;
use octavius_core::commands::EditorCommand;
use octavius_core::model::EditorProject;

/// Build the engine-facing snapshot: same as `to_snapshot`, then rewrite
/// `asset://` clip sources to `runtime://` so `AssetStore` can resolve them
/// against the durable library directory.
pub fn engine_snapshot(project: &EditorProject) -> ExportSnapshot {
    let mut snap = octavius_core::model::to_snapshot(project);
    rewrite_asset_uris(&mut snap);
    snap
}

pub fn rewrite_asset_uris(snap: &mut ExportSnapshot) {
    fn rewrite(clips: &mut Vec<ner_protocol::snapshot::ExportClip>) {
        for clip in clips.iter_mut() {
            if let Some(src) = clip.details.get("src") {
                if let Some(s) = src.as_str() {
                    if let Some(hex) = s.strip_prefix("asset://sha256:") {
                        clip.details.insert(
                            "src".to_string(),
                            serde_json::Value::String(format!("runtime://sha256:{hex}")),
                        );
                    }
                }
            }
            if let Some(children) = clip.merged_clip_data.as_mut() {
                rewrite(children);
            }
        }
    }
    rewrite(&mut snap.clips);
}

/// What a dispatched command implies for the live preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PreviewEffect {
    /// Project content changed — reload the snapshot, keep the playhead.
    ReloadKeep,
    /// Only the playhead moved — seek instead of a full reload.
    Seek,
    /// UI-only change (zoom/selection/marks) — nothing to do.
    None,
}

pub fn preview_effect(cmd: &EditorCommand) -> PreviewEffect {
    use EditorCommand::*;
    match cmd {
        SetPlayhead { .. } => PreviewEffect::Seek,
        SetZoom { .. } | SetSelection { .. } | SetMarkIn { .. } | SetMarkOut { .. }
        | ClearMarks => PreviewEffect::None,
        Undo | Redo | ClearAll => PreviewEffect::ReloadKeep,
        _ => PreviewEffect::ReloadKeep,
    }
}

/// Count of clips that reference assets the project knows nothing about
/// (media offline). Used for the "missing media" badge in the UI.
pub fn unresolved_asset_count(project: &EditorProject) -> usize {
    project
        .clips
        .iter()
        .filter(|c| {
            matches!(c.clip_type, octavius_core::model::ClipType::Video | octavius_core::model::ClipType::Image | octavius_core::model::ClipType::Audio)
        })
        .filter(|c| {
            let src = c.details.get("src").and_then(|v| v.as_str()).unwrap_or("");
            if !src.starts_with("asset://sha256:") {
                return !src.is_empty();
            }
            let known = project
                .uploads
                .iter()
                .any(|u| u.asset_id.as_deref() == Some(src));
            !known
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::model::*;

    #[test]
    fn asset_uri_rewritten_to_runtime() {
        let mut p = EditorProject::new("t");
        p.clips.push(Clip {
            id: "c1".to_string(),
            clip_type: ClipType::Video,
            track_id: "v1".to_string(),
            display: TimeRange { from: 0.0, to: 100.0 },
            trim: TimeRange { from: 0.0, to: 100.0 },
            transform: Transform::default(),
            details: {
                let mut m = std::collections::HashMap::new();
                m.insert(
                    "src".to_string(),
                    serde_json::Value::String("asset://sha256:abcd".to_string()),
                );
                m
            },
            applied_effects: vec![],
            effect_ids: vec![],
            keyframe_ids: vec![],
            metadata: Default::default(),
            link_group_id: None,
            label: None,
            source_fps: None,
            source_duration: None,
            is_merged: false,
            merged_clip_data: None,
            is_rotoscope_subject: false,
        });
        let snap = engine_snapshot(&p);
        let src = snap.clips[0].details["src"].as_str().unwrap();
        assert_eq!(src, "runtime://sha256:abcd");
    }

    #[test]
    fn playhead_only_seek_no_reload() {
        assert_eq!(preview_effect(&EditorCommand::SetPlayhead { ms: 1.0 }), PreviewEffect::Seek);
        assert_eq!(preview_effect(&EditorCommand::SetZoom { zoom: 2.0 }), PreviewEffect::None);
        assert_eq!(
            preview_effect(&EditorCommand::DeleteClips { clip_ids: vec![] }),
            PreviewEffect::ReloadKeep
        );
    }
}
