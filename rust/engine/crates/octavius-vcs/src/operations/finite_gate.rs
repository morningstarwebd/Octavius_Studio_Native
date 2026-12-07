//! RS-9: non-finite floats must never reach canonical serialization.
//!
//! `serde_json` serializes `NaN` / `±infinity` as `null`; the typed decoder
//! then rejects the snapshot, so a single bad float makes the HEAD commit
//! permanently undecodable (load, switch and restore all fail). Validators
//! written as `from > to` never fire for NaN because every comparison with
//! NaN is false. This sweep runs inside the publication gate, before any
//! transaction opens.
//!
//! Scope: every persisted `f32`/`f64` scalar in the project model that is not
//! already owned by a subsystem adapter (transform, colour, effects, markers,
//! media and transition duration have their own finite checks). `serde_json`
//! `Value` fields cannot carry NaN: JSON numbers are finite by construction.

use octavius_core::model::{Clip, Project, TimeRange};

/// First non-finite value found, identified by its canonical property path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonFiniteValue {
    pub path: String,
}

impl std::fmt::Display for NonFiniteValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "non-finite number at {}", self.path)
    }
}

fn check(path: String, value: f64, out: &mut Vec<NonFiniteValue>) {
    if !value.is_finite() {
        out.push(NonFiniteValue { path });
    }
}

fn check_opt(path: String, value: Option<f64>, out: &mut Vec<NonFiniteValue>) {
    if let Some(v) = value {
        check(path, v, out);
    }
}

fn check_range(prefix: &str, range: &TimeRange, out: &mut Vec<NonFiniteValue>) {
    check(format!("{prefix}.from"), range.from, out);
    check(format!("{prefix}.to"), range.to, out);
}

fn check_clip(id: &str, clip: &Clip, out: &mut Vec<NonFiniteValue>) {
    let base = format!("clip.{id}");
    check_range(&format!("{base}.display"), &clip.display, out);
    check_range(&format!("{base}.trim"), &clip.trim, out);
    check_opt(format!("{base}.source_fps"), clip.source_fps, out);
    check_opt(format!("{base}.source_duration"), clip.source_duration, out);
    check_opt(format!("{base}.insertion_in"), clip.insertion_in, out);
    check_opt(format!("{base}.insertion_out"), clip.insertion_out, out);
    if let Some(merged) = &clip.merged_clip_data {
        for inner in merged {
            check_clip(&format!("{id}.merged.{}", inner.id), inner, out);
        }
    }
}

/// Every non-finite persisted scalar in `project`, in deterministic order
/// (project scalar, sequences by id, clips by id, then collections in order).
pub fn find_non_finite(project: &Project) -> Vec<NonFiniteValue> {
    let mut out = Vec::new();
    check("project.master_volume".into(), project.master_volume as f64, &mut out);

    let mut sequence_ids: Vec<&String> = project.sequences.keys().collect();
    sequence_ids.sort();
    for id in sequence_ids {
        let seq = &project.sequences[id];
        check(format!("sequence.{id}.duration"), seq.duration, &mut out);
        check(format!("sequence.{id}.fps"), seq.fps, &mut out);
    }

    let mut clip_ids: Vec<&String> = project.clips.keys().collect();
    clip_ids.sort();
    for id in clip_ids {
        check_clip(id, &project.clips[id], &mut out);
    }

    let mut transition_ids: Vec<&String> = project.transitions.keys().collect();
    transition_ids.sort();
    for id in transition_ids {
        let t = &project.transitions[id];
        check(format!("transition.{id}.duration_ms"), t.duration_ms, &mut out);
        check(
            format!("transition.{id}.handles.left_available_ms"),
            t.handles.left_available_ms,
            &mut out,
        );
        check(
            format!("transition.{id}.handles.right_available_ms"),
            t.handles.right_available_ms,
            &mut out,
        );
    }

    for (i, u) in project.uploads.iter().enumerate() {
        check(format!("uploads[{i}].progress"), u.progress, &mut out);
        check_opt(format!("uploads[{i}].duration"), u.duration, &mut out);
        check_opt(format!("uploads[{i}].fps"), u.fps, &mut out);
    }
    for (i, a) in project.media_assets.iter().enumerate() {
        check_opt(format!("media_assets[{i}].duration"), a.duration, &mut out);
        check_opt(format!("media_assets[{i}].fps"), a.fps, &mut out);
    }
    for (i, m) in project.timeline_markers.iter().enumerate() {
        check(format!("timeline_markers[{i}].time_ms"), m.time_ms, &mut out);
        check_opt(format!("timeline_markers[{i}].end_time_ms"), m.end_time_ms, &mut out);
    }

    let ui = &project.ui;
    check("ui.playhead_time".into(), ui.playhead_time, &mut out);
    check("ui.playback_rate".into(), ui.playback_rate, &mut out);
    check_opt("ui.mark_in".into(), ui.mark_in, &mut out);
    check_opt("ui.mark_out".into(), ui.mark_out, &mut out);
    check("ui.zoom".into(), ui.zoom, &mut out);
    check("ui.scroll_x".into(), ui.scroll_x, &mut out);
    check("ui.scroll_y".into(), ui.scroll_y, &mut out);
    for (i, v) in ui.crop_area.iter().enumerate() {
        check(format!("ui.crop_area[{i}]"), *v, &mut out);
    }
    check("ui.crop_scale".into(), ui.crop_scale, &mut out);
    check("ui.export_progress".into(), ui.export_progress, &mut out);

    out
}

/// Fail-closed entry point for the publication gate: the first non-finite
/// value is a hard error.
pub fn validate_finite(project: &Project) -> Result<(), NonFiniteValue> {
    match find_non_finite(project).into_iter().next() {
        Some(v) => Err(v),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use octavius_core::fixtures::create_test_project;

    fn first_path(project: &Project) -> Option<String> {
        find_non_finite(project).into_iter().next().map(|v| v.path)
    }

    #[test]
    fn fixture_project_is_finite() {
        let project = create_test_project("rs9-clean");
        assert_eq!(first_path(&project), None);
    }

    #[test]
    fn nan_clip_display_is_rejected_by_the_publication_gate() {
        let mut project = create_test_project("rs9-nan-clip");
        let id = project.clips.keys().next().expect("fixture clip").clone();
        project.clips.get_mut(&id).unwrap().display.from = f64::NAN;
        assert_eq!(first_path(&project), Some(format!("clip.{id}.display.from")));
        // The gate must refuse it: adapter validators (`from > to`) pass NaN.
        assert!(crate::operations::validate_publication_gate(&project).is_err());
    }

    #[test]
    fn infinite_sequence_fps_is_rejected() {
        let mut project = create_test_project("rs9-inf-fps");
        let id = project.sequences.keys().next().expect("fixture sequence").clone();
        project.sequences.get_mut(&id).unwrap().fps = f64::INFINITY;
        assert_eq!(first_path(&project), Some(format!("sequence.{id}.fps")));
        assert!(crate::operations::validate_publication_gate(&project).is_err());
    }

    #[test]
    fn nan_master_volume_is_rejected() {
        let mut project = create_test_project("rs9-nan-volume");
        project.master_volume = f32::NAN;
        assert_eq!(first_path(&project), Some("project.master_volume".to_string()));
        assert!(crate::operations::validate_publication_gate(&project).is_err());
    }

    #[test]
    fn merged_clip_children_are_checked_recursively() {
        let mut project = create_test_project("rs9-merged");
        let id = project.clips.keys().next().expect("fixture clip").clone();
        let parent = project.clips.get_mut(&id).unwrap();
        let mut inner = parent.clone();
        inner.id = "inner".to_string();
        inner.trim.to = f64::NEG_INFINITY;
        parent.merged_clip_data = Some(vec![inner]);
        assert_eq!(
            first_path(&project),
            Some(format!("clip.{id}.merged.inner.trim.to"))
        );
    }
}
