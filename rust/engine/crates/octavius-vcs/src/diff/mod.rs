//! Semantic timeline and project diff engine for Octavius VCS.
//!
//! Modular architecture conforming to §10.1, §12, and §20.2 physical line limit.

pub mod clips;
pub mod subsystems;
pub mod types;

pub use types::*;

use octavius_core::model::Project;

/// Computes the semantic diff between `base` and `target` projects.
pub fn diff_projects(base: &Project, target: &Project) -> SemanticDiffReport {
    let mut report = SemanticDiffReport::default();

    // 1. Clips Diff
    clips::diff_clips(base, target, &mut report);

    // 2. Subsystems Diff (Tracks, Transitions, Captions, Keyframes, Dependencies, Markers, Assets)
    subsystems::diff_subsystems(base, target, &mut report);

    // Build human-readable descriptions
    let mut descriptions = Vec::new();
    if report.summary.clips_added > 0 {
        descriptions.push(format!("{} clip(s) added", report.summary.clips_added));
    }
    if report.summary.clips_removed > 0 {
        descriptions.push(format!("{} clip(s) removed", report.summary.clips_removed));
    }
    if report.summary.clips_modified > 0 {
        descriptions.push(format!("{} clip(s) modified", report.summary.clips_modified));
    }
    if report.summary.tracks_changed > 0 {
        descriptions.push(format!("{} track(s) changed", report.summary.tracks_changed));
    }
    if report.summary.effects_changed > 0 {
        descriptions.push(format!("{} effect(s) changed", report.summary.effects_changed));
    }
    if report.summary.transitions_changed > 0 {
        descriptions.push(format!("{} transition(s) changed", report.summary.transitions_changed));
    }
    if report.summary.captions_changed > 0 {
        descriptions.push(format!("{} caption(s) changed", report.summary.captions_changed));
    }
    if report.summary.keyframes_changed > 0 {
        descriptions.push(format!("{} keyframe curve(s) changed", report.summary.keyframes_changed));
    }
    report.summary.descriptions = descriptions;

    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;
    use octavius_core::model::{Clip, ClipType, TimeRange, Transform};

    #[test]
    fn diff_identical_projects_produces_empty_summary() {
        let p1 = create_test_project("diff_test");
        let p2 = p1.clone();

        let report = diff_projects(&p1, &p2);
        assert_eq!(report.summary.clips_added, 0);
        assert_eq!(report.summary.clips_removed, 0);
        assert_eq!(report.summary.clips_modified, 0);
        assert_eq!(report.summary.tracks_changed, 0);
        assert_eq!(report.summary.effects_changed, 0);
        assert_eq!(report.summary.transitions_changed, 0);
        assert_eq!(report.summary.captions_changed, 0);
        assert_eq!(report.summary.keyframes_changed, 0);
        assert!(report.clip_diffs.is_empty());
        assert!(report.caption_diffs.is_empty());
        assert!(report.keyframe_diffs.is_empty());
    }

    #[test]
    fn diff_detects_clip_add_move_and_delete() {
        let p1 = create_test_project("diff_test");
        let mut p2 = p1.clone();

        // 1. Move a clip
        if let Some(c) = p2.clips.get_mut("clip-video-interview-1") {
            c.display.from += 1000.0;
        }

        // 2. Add a new clip
        let new_c = Clip {
            id: "clip_diff_new".to_string(),
            clip_type: ClipType::Video,
            track_id: "track-video-v1".to_string(),
            asset_id: None,
            name: "New Cut".to_string(),
            display: TimeRange {
                from: 20000.0,
                to: 25000.0,
            },
            trim: TimeRange {
                from: 0.0,
                to: 5000.0,
            },
            transform: Transform::default(),
            details: serde_json::json!({}),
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
        };
        p2.clips.insert("clip_diff_new".to_string(), new_c);

        let report = diff_projects(&p1, &p2);
        assert_eq!(report.summary.clips_added, 1);
        assert_eq!(report.summary.clips_modified, 1);
    }

    #[test]
    fn diff_detects_keyframes_captions_rotoscope_and_dependencies() {
        let p1 = create_test_project("diff_advanced");
        let mut p2 = p1.clone();

        // 1. Add keyframes
        p2.keyframes_by_clip.insert(
            "clip-video-interview-1".to_string(),
            serde_json::json!({
                "opacity": {
                    "keyframes": [
                        { "time": 0.0, "value": 0.0 },
                        { "time": 1000.0, "value": 1.0 }
                    ]
                }
            }),
        );

        // 2. Add caption
        p2.captions.insert(
            "caption_1".to_string(),
            serde_json::json!({
                "text": "Hello world caption",
                "from": 500.0,
                "to": 2500.0
            }),
        );

        // 3. Rotoscope modification
        if let Some(c) = p2.clips.get_mut("clip-video-interview-1") {
            c.rotoscope_matte_set_id = Some("matte-set-alpha".to_string());
            c.rotoscope_matte_version = Some(2);
            c.asset_id = Some("missing-asset-999".to_string());
        }

        let report = diff_projects(&p1, &p2);
        assert!(report.summary.keyframes_changed > 0);
        assert_eq!(report.summary.captions_changed, 1);
        assert_eq!(report.caption_diffs.len(), 1);
        assert_eq!(report.caption_diffs[0].caption_id, "caption_1");
        assert_eq!(report.caption_diffs[0].change_type, ChangeType::Added);
        assert_eq!(report.caption_diffs[0].text_after.as_deref(), Some("Hello world caption"));

        assert_eq!(report.keyframe_diffs.len(), 2);
        let added_kf = report.keyframe_diffs.iter().find(|k| k.property == "opacity").unwrap();
        assert_eq!(added_kf.clip_id, "clip-video-interview-1");
        assert_eq!(added_kf.change_type, ChangeType::Added);
        assert_eq!(added_kf.keyframes_after_count, 2);

        let deleted_kf = report.keyframe_diffs.iter().find(|k| k.property == "transform.opacity").unwrap();
        assert_eq!(deleted_kf.clip_id, "clip-video-interview-1");
        assert_eq!(deleted_kf.change_type, ChangeType::Deleted);

        // Check broken dependency detected
        let broken = report
            .dependency_diffs
            .iter()
            .find(|d| d.target_entity == "asset:missing-asset-999");
        assert!(broken.is_some());
        assert_eq!(broken.unwrap().status, "broken_missing_target");
    }
}
