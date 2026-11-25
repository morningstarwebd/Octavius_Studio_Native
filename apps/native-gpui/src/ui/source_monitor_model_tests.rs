//! Unit and engine-contract tests for the P07 source model.

use super::source_monitor_model::*;
use octavius_app::dispatch::Store;
use octavius_app::timeline_ops::drop::{commit_external_drop, DropOutcome};
use serde_json::json;

#[test]
fn empty_state_strings_stay_exact() {
    assert_eq!(TITLE_EMPTY, "Source: No clip selected");
    assert_eq!(EMPTY_HINT, "Select a media asset to open in Source");
    assert_eq!(TIMECODE_EMPTY, "--:--:--:--");
    assert_eq!(FRAME_EMPTY, "Frame -- / --");
    assert_eq!(super::source_monitor::MEDIA_MIN_H, 120.0);
    assert_eq!(super::source_monitor::SCRUBBER_H, 24.0);
}

fn dto() -> SourceMonitorDto {
    SourceMonitorDto {
        clip_id: "clip".into(),
        asset_id: "asset".into(),
        name: "Interview.mp4".into(),
        src: "file:///Interview.mp4".into(),
        file_type: "video".into(),
        full_duration_ms: 6_000.0,
        source_in_ms: 1_000.0,
        source_out_ms: 6_000.0,
        fps: 30.0,
        width: 1920.0,
        height: 1080.0,
        mark_in_ms: None,
        mark_out_ms: None,
        current_ms: 3_500.0,
    }
}

#[test]
fn frame_timecode_follows_react_padding_and_rollover() {
    assert_eq!(format_frame_timecode(0, 30.0), "00:00:00:00");
    assert_eq!(format_frame_timecode(29, 30.0), "00:00:00:29");
    assert_eq!(format_frame_timecode(30, 30.0), "00:00:01:00");
    assert_eq!(format_frame_timecode(3661 * 25 + 5, 25.0), "01:01:01:05");
    // React's Math.max(1, Math.round(fps)) makes fps=0 behave as 1.
    assert_eq!(format_frame_timecode(5, 0.0), "00:00:05:00");
}

#[test]
fn timecodes_and_counter_are_relative_to_media_start() {
    let model = dto();
    assert_eq!(model.title(), "Source: Interview.mp4");
    assert_eq!(model.total_frames(), 150);
    assert_eq!(model.frame_count(), "Frame 75 / 150");
    assert_eq!(
        model.timecodes(),
        ("00:00:00:00".into(), "00:00:02:15".into(), "00:00:05:00".into())
    );
    let mut marked = dto();
    marked.mark_in_ms = Some(2_000.0);
    marked.mark_out_ms = Some(5_000.0);
    assert_eq!(
        marked.timecodes().0,
        "00:00:01:00",
        "In must be zero-based from the media start, not from the trimmed In"
    );
    assert_eq!(marked.timecodes().2, "00:00:04:00");
}

#[test]
fn drop_intent_uses_full_source_duration_and_source_range() {
    let mut model = dto();
    model.mark_in_ms = Some(2_000.0);
    model.mark_out_ms = Some(5_000.0);
    let intent = model.drop_intent(InsertKind::Full).unwrap();
    assert_eq!(intent.asset_id, "asset");
    assert_eq!(intent.file_type, "video");
    // The engine clamps In/Out to duration_ms; the window length would truncate.
    assert_eq!(intent.duration_ms, 6_000.0);
    assert_eq!(intent.source_in_ms, Some(2_000.0));
    assert_eq!(intent.source_out_ms, Some(5_000.0));
    assert!(intent.drop_time_ms.is_none());
    assert!(intent.target_track_id.is_none());
    assert_eq!(intent.src, "file:///Interview.mp4");
    let audio = model.drop_intent(InsertKind::Audio).unwrap();
    assert_eq!(audio.file_type, "audio");
}

#[test]
fn react_guard_strings_are_exact() {
    let mut model = dto();
    model.mark_in_ms = Some(5_000.0);
    model.mark_out_ms = Some(2_000.0);
    assert_eq!(
        model.drop_intent(InsertKind::Full).unwrap_err().message,
        "Source Out must be after Source In."
    );
    let mut model = dto();
    model.file_type = "audio".into();
    assert_eq!(
        model.drop_intent(InsertKind::Video).unwrap_err().message,
        "Only video sources can be extracted as another media type."
    );
    let outcome = DropOutcome {
        success: false,
        error: None,
        clip_id: None,
        track_id: None,
        created_track: false,
    };
    assert_eq!(failure_notice(&outcome).message, "Could not add source to timeline");
}

#[test]
fn audio_insert_is_declined_for_non_audio_types() {
    for kind in ["image", "adjustment", "colormatte"] {
        let mut model = dto();
        model.file_type = kind.to_string();
        assert!(!model.can_insert(InsertKind::Audio));
        assert!(!model.can_insert(InsertKind::Video));
        assert!(model.drop_intent(InsertKind::Audio).is_err());
    }
    let mut model = dto();
    model.file_type = "audio".into();
    assert!(model.can_insert(InsertKind::Audio));
    assert!(!model.can_insert(InsertKind::Video));
}

#[test]
fn audio_source_can_insert_audio_only() {
    let mut model = dto();
    model.file_type = "audio".into();
    assert_eq!(model.drop_intent(InsertKind::Audio).unwrap().file_type, "audio");
}

#[test]
fn inverted_marks_never_panic_the_counter() {
    let mut model = dto();
    model.mark_in_ms = Some(5_000.0);
    model.mark_out_ms = Some(2_000.0);
    // React permits inverted marks and declines only at insert; rendering must
    // not panic (f64::clamp panics when min > max).
    assert!(model.frame_count().starts_with("Frame "));
}

#[test]
fn marks_are_clamped_to_the_selected_source_window() {
    let mut project = octavius_core::fixtures::create_test_project("P07 Mark Clamp");
    let id = "clip-video-interview-1".to_string();
    project.clips.get_mut(&id).unwrap().details = json!({ "src": "file:///Interview.mp4" });
    project.ui.selection = vec![id];
    // Fixture clip window is 1000..6000; stale marks from another clip must
    // not survive into a range the user never requested.
    let model = from_project(&project, Some(-500.0), Some(99_000.0)).unwrap();
    assert_eq!(model.mark_in_ms, Some(1_000.0));
    assert_eq!(model.mark_out_ms, Some(6_000.0));
}

#[test]
fn engine_keeps_the_full_requested_source_range() {
    let mut store = Store::new("P07 Engine Range");
    let model = dto();
    let intent = model.drop_intent(InsertKind::Full).unwrap();
    let outcome = commit_external_drop(&mut store, &intent);
    assert!(outcome.success, "unexpected engine decline: {:?}", outcome.error);
    let clip = store.project.clips.get(&outcome.clip_id.unwrap()).unwrap();
    assert_eq!(clip.trim.from, 1_000.0, "engine dropped the trimmed source head");
    assert_eq!(clip.trim.to, 6_000.0, "engine truncated the requested Out");
    assert_eq!(clip.trim.to - clip.trim.from, 5_000.0);
}

#[test]
fn source_comes_from_engine_selection_and_keeps_empty_state() {
    let mut project = octavius_core::fixtures::create_test_project("P07 Contract");
    assert!(from_project(&project, None, None).is_none());
    let id = "clip-video-interview-1".to_string();
    project.clips.get_mut(&id).unwrap().details = json!({ "src": "file:///Interview.mp4" });
    project.ui.selection = vec![id.clone()];
    project.ui.playhead_time = 2_500.0;
    let model = from_project(&project, None, None).unwrap();
    assert_eq!(model.name, "Interview_AngleA.mp4");
    assert_eq!(model.src, "file:///Interview.mp4");
    assert!(!model.src.starts_with("blob:"));
    assert_eq!(model.source_in_ms, 1_000.0);
    assert!((model.current_ms - 3_500.0).abs() < 0.01);
    let marked = from_project(&project, Some(2_000.0), Some(5_000.0)).unwrap();
    assert_eq!(marked.mark_in_ms, Some(2_000.0));
    assert_eq!(marked.mark_out_ms, Some(5_000.0));
    project.clips.get_mut(&id).unwrap().details = json!({ "src": "blob:http://localhost/uuid" });
    assert!(from_project(&project, None, None).is_none(), "blob: must not bind a source");
    project.ui.selection.push("clip-audio-1".to_string());
    assert!(from_project(&project, None, None).is_none(), "multi-selection must keep empty state");
}
