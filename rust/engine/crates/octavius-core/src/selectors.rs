//! Selectors — TS-EXACT port of `engine/selectors.ts` (656 lines).
//!
//! TS source: `video-editor/src/features/editor/engine/selectors.ts`.
//! Same inputs/outputs (plan §5). Notable TS contracts:
//! - `selectOrderedTracks` sorts by `order`; `selectAllClips` reads
//!   `display.to` for duration; `selectClipAtPlayhead` hit-tests the playhead.
//! - `selectAudibleVolumeTargets`: extraction-muted videos (volume 0 + linked
//!   extracted-audio companion) redirect to the companion (media-toolbar).

use crate::model::{Clip, Project, Track};

/// TS `selectAllClips`.
pub fn select_all_clips(project: &Project) -> Vec<&Clip> {
    project.clips.values().collect()
}

/// TS `selectOrderedTracks` — sorted by `order`.
pub fn select_ordered_tracks(project: &Project) -> Vec<&Track> {
    let mut v: Vec<&Track> = project.tracks.values().collect();
    v.sort_by_key(|t| t.order);
    v
}

/// TS `selectSelection` — selected clip ids (`ui.selection`).
pub fn select_selection(project: &Project) -> &[String] {
    &project.ui.selection
}

/// TS `selectPlayheadTime` (`ui.playheadTime`).
pub fn select_playhead_time(project: &Project) -> f64 {
    project.ui.playhead_time
}

/// TS `selectDuration` — max `display.to` (= sequence duration).
pub fn select_duration(project: &Project) -> f64 {
    project
        .clips
        .values()
        .map(|c| c.display.to)
        .fold(0.0, f64::max)
}

/// TS `selectSelectedClips`.
pub fn select_selected_clips(project: &Project) -> Vec<&Clip> {
    project
        .ui
        .selection
        .iter()
        .filter_map(|id| project.clips.get(id))
        .collect()
}

/// TS `selectActiveClip` — first selected clip, if any.
pub fn select_active_clip(project: &Project) -> Option<&Clip> {
    project
        .ui
        .selection
        .first()
        .and_then(|id| project.clips.get(id))
}

/// TS `selectTrackClips` — clips on a track ordered by `display.from`.
pub fn select_track_clips<'a>(project: &'a Project, track_id: &str) -> Vec<&'a Clip> {
    let mut v: Vec<&Clip> = project
        .clips
        .values()
        .filter(|c| c.track_id == track_id)
        .collect();
    v.sort_by(|a, b| a.display.from.partial_cmp(&b.display.from).unwrap());
    v
}

/// TS `selectClipAtPlayhead` — topmost clip under the playhead.
pub fn select_clip_at_playhead(project: &Project) -> Option<&Clip> {
    let t = project.ui.playhead_time;
    let mut hits: Vec<&Clip> = project
        .clips
        .values()
        .filter(|c| c.display.from <= t && t < c.display.to)
        .collect();
    hits.sort_by(|a, b| a.display.from.partial_cmp(&b.display.from).unwrap());
    hits.into_iter().last()
}

/// TS `selectAudibleVolumeTargets`: ids the volume slider reads/writes.
/// Extraction-muted video (volume 0 + same-group audio companion) redirects
/// to the companion so the slider only touches audible audio.
pub fn select_audible_volume_targets(project: &Project) -> Vec<String> {
    let mut out = Vec::new();
    for id in &project.ui.selection {
        let Some(c) = project.clips.get(id) else {
            continue;
        };
        let is_video_like = matches!(
            c.clip_type,
            crate::model::ClipType::Video | crate::model::ClipType::Audio
        );
        if !is_video_like {
            continue;
        }
        if c.volume_percent() == 0.0 {
            if let Some(g) = c.link_group_id.clone() {
                let companion = project.clips.values().find(|o| {
                    o.id != c.id
                        && o.link_group_id.as_deref() == Some(g.as_str())
                        && matches!(o.clip_type, crate::model::ClipType::Audio)
                });
                if let Some(comp) = companion {
                    out.push(comp.id.clone());
                    continue;
                }
            }
        }
        out.push(c.id.clone());
    }
    out
}

/// TS `selectFps` — root sequence fps.
pub fn select_fps(project: &Project) -> f64 {
    project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| s.fps)
        .unwrap_or(30.0)
}

/// Root sequence canvas size.
///
/// Mirrors [`select_fps`]: the root sequence is the program monitor's frame of
/// reference, so callers that need "the canvas" (preview sizing, fallback
/// element geometry) must not reach into `sequences` directly and pick a
/// different one. `(0, 0)` means "no canvas known" — the same convention
/// `render_monitor` uses to mean "derive from the sequence".
pub fn select_canvas(project: &Project) -> (u32, u32) {
    project
        .sequences
        .get(&project.root_sequence_id)
        .map(|s| (s.canvas.width, s.canvas.height))
        .unwrap_or((0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::EditorCommand;
    use crate::model::{create_empty_project, TimeRange};
    use crate::reducer::reduce;

    #[test]
    fn select_canvas_reads_the_root_sequence() {
        let mut project = create_empty_project("P");
        // The default project's root sequence carries the canvas.
        let (w, h) = select_canvas(&project);
        assert!(w > 0 && h > 0, "default project must have a canvas, got {w}x{h}");

        // An unknown root id degrades to "no canvas known", not a panic.
        project.root_sequence_id = "missing".into();
        assert_eq!((0, 0), select_canvas(&project));
    }

    fn clip(id: &str, from: f64, to: f64) -> Clip {
        Clip {
            id: id.into(),
            clip_type: crate::model::ClipType::Video,
            track_id: "t".into(),
            asset_id: None,
            name: id.into(),
            display: TimeRange { from, to },
            trim: TimeRange {
                from: 0.0,
                to: to - from,
            },
            transform: Default::default(),
            details: serde_json::json!({"volume": 100}),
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
        }
    }

    #[test]
    fn duration_is_max_display_to() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack(crate::model::Track {
                id: "t".into(),
                track_type: crate::model::TrackType::Video,
                group: crate::model::TrackGroup::Video,
                name: "V0".into(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec![],
                paired_track_id: None,
            }),
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 100.0, 1000.0),
                trackId: Some("t".into()),
            },
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("b", 500.0, 2500.0),
                trackId: Some("t".into()),
            },
        );
        assert_eq!(select_duration(&p), 2500.0);
    }

    #[test]
    fn clip_at_playhead_hit_tests_display() {
        let mut p = create_empty_project("t");
        reduce(
            &mut p,
            EditorCommand::AddTrack(crate::model::Track {
                id: "t".into(),
                track_type: crate::model::TrackType::Video,
                group: crate::model::TrackGroup::Video,
                name: "V0".into(),
                order: 0,
                locked: false,
                muted: false,
                hidden: false,
                clip_ids: vec![],
                paired_track_id: None,
            }),
        );
        reduce(
            &mut p,
            EditorCommand::AddClip {
                clip: clip("a", 0.0, 1000.0),
                trackId: Some("t".into()),
            },
        );
        reduce(&mut p, EditorCommand::SetPlayhead { timeMs: 500.0 });
        assert_eq!(select_clip_at_playhead(&p).unwrap().id, "a");
        reduce(&mut p, EditorCommand::SetPlayhead { timeMs: 1500.0 });
        assert!(select_clip_at_playhead(&p).is_none());
    }
}
