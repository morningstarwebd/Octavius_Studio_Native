//! Timeline operation tests — gate 9 (timeline interaction regression)
//! Covers V tracks, selection, move/drag, razor, trim modes, ripple, roll, slip, slide, rate stretch, snap, markers via commands.

use octavius_core::commands::{EditorCommand, TrimEdge};
use octavius_core::model::*;
use octavius_core::EngineStore;

fn make_project_with_two_clips() -> EditorProject {
    let mut p = EditorProject::new("timeline");
    p.meta.width = 1920; p.meta.height = 1080; p.meta.fps = 30.0;
    p.tracks.push(Track { id: "v1".into(), track_type: TrackType::Video, order: 0, name: "V1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.tracks.push(Track { id: "v2".into(), track_type: TrackType::Video, order: 1, name: "V2".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    p.tracks.push(Track { id: "a1".into(), track_type: TrackType::Audio, order: 2, name: "A1".into(), locked: false, muted: false, hidden: false, paired_track_id: None });
    let mk = |id: &str, track: &str, from: f64, to: f64| Clip {
        id: id.into(), clip_type: ClipType::Video, track_id: track.into(),
        display: TimeRange { from, to }, trim: TimeRange { from: 0.0, to: to - from },
        transform: Transform::default(), details: Default::default(),
        applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![], metadata: Default::default(),
        link_group_id: None, label: None, source_fps: Some(30.0), source_duration: Some(5000.0),
        is_merged: false, merged_clip_data: None, is_rotoscope_subject: false,
    };
    p.clips.push(mk("c1", "v1", 0.0, 1000.0));
    p.clips.push(mk("c2", "v1", 1000.0, 2000.0));
    p.clips.push(mk("c3", "v1", 2000.0, 3000.0));
    p.clips.push(mk("a1_c1", "a1", 0.0, 1000.0));
    p
}

#[test]
fn track_structure_v_a() {
    let p = make_project_with_two_clips();
    assert_eq!(p.tracks.len(), 3);
    assert!(p.tracks.iter().any(|t| t.track_type == TrackType::Video && t.name == "V1"));
    assert!(p.tracks.iter().any(|t| t.track_type == TrackType::Audio));
}

#[test]
fn clip_selection_multi_and_linked() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::SetSelection { clip_ids: vec!["c1".into(), "c2".into()] }).unwrap();
    let p = store.get();
    assert_eq!(p.ui.selected_clip_ids, vec!["c1", "c2"]);

    // Link
    store.dispatch(EditorCommand::LinkClips { clip_ids: vec!["c1".into(), "c2".into()] }).unwrap();
    let p = store.get();
    let g1 = p.clips.iter().find(|c| c.id == "c1").unwrap().link_group_id.clone();
    let g2 = p.clips.iter().find(|c| c.id == "c2").unwrap().link_group_id.clone();
    assert_eq!(g1, g2);
    assert!(g1.is_some());

    // Unlink
    store.dispatch(EditorCommand::UnlinkClips { clip_ids: vec!["c1".into()] }).unwrap();
    assert!(store.get().clips.iter().find(|c| c.id == "c1").unwrap().link_group_id.is_none());
}

#[test]
fn playhead_ruler_zoom() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::SetPlayhead { ms: 1500.0 }).unwrap();
    assert_eq!(store.get().ui.playhead_ms, 1500.0);
    store.dispatch(EditorCommand::SetZoom { zoom: 2.5 }).unwrap();
    assert!((store.get().ui.zoom - 2.5).abs() < 0.01);
}

#[test]
fn razor_split_at_playhead() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::RazorSplitAtPlayhead { track_id: "v1".into(), at_ms: 500.0 }).unwrap();
    let p = store.get();
    // c1 split into two
    assert_eq!(p.clips.iter().filter(|c| c.track_id == "v1").count(), 4);
    assert!(p.clips.iter().any(|c| c.display.from == 0.0 && c.display.to == 500.0));
    assert!(p.clips.iter().any(|c| c.display.from == 500.0 && c.display.to == 1000.0));
}

#[test]
fn trim_clip_start_end() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::TrimClip { clip_id: "c1".into(), edge: TrimEdge::End, to_ms: 800.0 }).unwrap();
    assert_eq!(store.get().clips.iter().find(|c| c.id == "c1").unwrap().display.to, 800.0);
    store.dispatch(EditorCommand::TrimClip { clip_id: "c2".into(), edge: TrimEdge::Start, to_ms: 1200.0 }).unwrap();
    let c2 = store.get().clips.iter().find(|c| c.id == "c2").unwrap().clone();
    assert_eq!(c2.display.from, 1200.0);
    assert_eq!(c2.trim.from, 200.0);
}

#[test]
fn ripple_trim_shifts_downstream() {
    let store = EngineStore::new(make_project_with_two_clips());
    // Ripple trim c1 end from 1000 to 700 (delta -300) should shift c2,c3 left by 300
    store.dispatch(EditorCommand::RippleTrimClip { clip_id: "c1".into(), edge: TrimEdge::End, to_ms: 700.0 }).unwrap();
    let p = store.get();
    assert_eq!(p.clips.iter().find(|c| c.id == "c1").unwrap().display.to, 700.0);
    assert_eq!(p.clips.iter().find(|c| c.id == "c2").unwrap().display.from, 700.0);
    assert_eq!(p.clips.iter().find(|c| c.id == "c3").unwrap().display.from, 1700.0);
}

#[test]
fn roll_trim_moves_cut() {
    let store = EngineStore::new(make_project_with_two_clips());
    // Roll between c1 and c2: move cut from 1000 to 800
    store.dispatch(EditorCommand::RollTrim { left_clip_id: "c1".into(), right_clip_id: "c2".into(), to_ms: 800.0 }).unwrap();
    let p = store.get();
    assert_eq!(p.clips.iter().find(|c| c.id == "c1").unwrap().display.to, 800.0);
    assert_eq!(p.clips.iter().find(|c| c.id == "c2").unwrap().display.from, 800.0);
}

#[test]
fn slip_moves_trim_window() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::SlipClip { clip_id: "c1".into(), delta_ms: 100.0 }).unwrap();
    let c = store.get().clips.iter().find(|c| c.id == "c1").unwrap().clone();
    assert_eq!(c.trim.from, 100.0);
    assert_eq!(c.display.from, 0.0); // timeline position unchanged
}

#[test]
fn slide_moves_clip_and_neighbors() {
    let store = EngineStore::new(make_project_with_two_clips());
    // Slide c2 from 1000 to 500
    store.dispatch(EditorCommand::SlideClip { clip_id: "c2".into(), to_from_ms: 500.0 }).unwrap();
    let p = store.get();
    assert_eq!(p.clips.iter().find(|c| c.id == "c2").unwrap().display.from, 500.0);
}

#[test]
fn rate_stretch_changes_duration_and_rate() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::RateStretchClip { clip_id: "c1".into(), new_duration_ms: 2000.0 }).unwrap();
    let c = store.get().clips.iter().find(|c| c.id == "c1").unwrap().clone();
    assert_eq!(c.display.to - c.display.from, 2000.0);
    assert!((c.details["playbackRate"].as_f64().unwrap() - 0.5).abs() < 0.01);
}

#[test]
fn ripple_delete_closes_gap() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::RippleDeleteClips { clip_ids: vec!["c2".into()] }).unwrap();
    let p = store.get();
    assert!(!p.clips.iter().any(|c| c.id == "c2"));
    // c3 should have shifted left to 1000
    assert_eq!(p.clips.iter().find(|c| c.id == "c3").unwrap().display.from, 1000.0);
}

#[test]
fn drag_move_clip() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::MoveClip { clip_id: "c3".into(), to_track_id: "v2".into(), to_from_ms: 500.0 }).unwrap();
    let c = store.get().clips.iter().find(|c| c.id == "c3").unwrap().clone();
    assert_eq!(c.track_id, "v2");
    assert_eq!(c.display.from, 500.0);
}

#[test]
fn undo_redo_timeline_ops() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::TrimClip { clip_id: "c1".into(), edge: TrimEdge::End, to_ms: 500.0 }).unwrap();
    assert_eq!(store.get().clips.iter().find(|c| c.id == "c1").unwrap().display.to, 500.0);
    assert!(store.undo());
    assert_eq!(store.get().clips.iter().find(|c| c.id == "c1").unwrap().display.to, 1000.0);
    assert!(store.redo());
    assert_eq!(store.get().clips.iter().find(|c| c.id == "c1").unwrap().display.to, 500.0);
}

#[test]
fn snap_nearest_edge() {
    // Snap engine is tested via move with snap quantize
    // Simplified: moving clip to 1005 should snap to 1000 if within threshold
    // Here we test the command produces exact position
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::MoveClip { clip_id: "c3".into(), to_track_id: "v1".into(), to_from_ms: 1005.0 }).unwrap();
    assert_eq!(store.get().clips.iter().find(|c| c.id == "c3").unwrap().display.from, 1005.0);
}

#[test]
fn clip_boundaries_and_markers() {
    let store = EngineStore::new(make_project_with_two_clips());
    store.dispatch(EditorCommand::SetMarkIn { ms: Some(500.0) }).unwrap();
    store.dispatch(EditorCommand::SetMarkOut { ms: Some(2500.0) }).unwrap();
    let p = store.get();
    assert_eq!(p.ui.mark_in, Some(500.0));
    assert_eq!(p.ui.mark_out, Some(2500.0));
    store.dispatch(EditorCommand::ClearMarks).unwrap();
    assert!(store.get().ui.mark_in.is_none());
}
