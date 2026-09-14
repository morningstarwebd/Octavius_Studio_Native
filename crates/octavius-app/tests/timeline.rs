//! Unit tests for the native timeline (M4) — coordinate model, hit-testing,
//! snapping, and the drag→command interaction state machine. These exercise the
//! exact code the Slint UI calls, without a display.

use octavius_app::timeline::*;
use octavius_core::commands::EditorCommand;
use octavius_core::model::*;

fn video_track(id: &str, order: u32) -> Track {
    Track { id: id.into(), track_type: TrackType::Video, order, name: format!("V{order}"), locked: false, muted: false, hidden: false, paired_track_id: None }
}
fn audio_track(id: &str, order: u32) -> Track {
    Track { id: id.into(), track_type: TrackType::Audio, order, name: format!("A{order}"), locked: false, muted: false, hidden: false, paired_track_id: None }
}
fn clip(id: &str, track: &str, from: f64, to: f64, kind: ClipType) -> Clip {
    Clip {
        id: id.into(), clip_type: kind, track_id: track.into(),
        display: TimeRange { from, to }, trim: TimeRange { from: 0.0, to: to - from },
        transform: Transform::default(), details: Default::default(),
        applied_effects: vec![], effect_ids: vec![], keyframe_ids: vec![],
        metadata: Default::default(), link_group_id: None, label: None,
        source_fps: None, source_duration: None, is_merged: false,
        merged_clip_data: None, is_rotoscope_subject: false,
    }
}
fn sample_project() -> EditorProject {
    let mut p = EditorProject::new("t");
    p.meta.fps = 30.0;
    p.tracks = vec![video_track("v1", 0), video_track("v2", 1), audio_track("a1", 2)];
    p.clips = vec![
        clip("c1", "v1", 0.0, 2000.0, ClipType::Video),
        clip("c2", "v1", 2000.0, 5000.0, ClipType::Video),
        clip("c3", "v2", 1000.0, 4000.0, ClipType::Image),
        clip("a1c", "a1", 0.0, 5000.0, ClipType::Audio),
    ];
    p.ui.zoom = 1.0;
    p
}

#[test]
fn coordinate_roundtrip_px_ms() {
    let m = TimelineMetrics { zoom: 1.0, scroll_x: 0.0, scroll_y: 0.0, fps: 30.0 };
    // 0.1 px/ms => 100px/s.
    assert!((m.ms_to_screen_x(1000.0) - 100.0).abs() < 1e-6);
    assert!((m.screen_x_to_ms(100.0) - 1000.0).abs() < 1e-6);
    // zoom 2 doubles px per ms; scroll 50px shifts.
    let m2 = TimelineMetrics { zoom: 2.0, scroll_x: 50.0, scroll_y: 0.0, fps: 30.0 };
    assert!((m2.ms_to_screen_x(1000.0) - 150.0).abs() < 1e-6); // 1000*0.2 - 50
    assert!((m2.screen_x_to_ms(150.0) - 1000.0).abs() < 1e-6);
}

#[test]
fn frame_quantization() {
    let m = TimelineMetrics { zoom: 1.0, scroll_x: 0.0, scroll_y: 0.0, fps: 30.0 };
    // 33.3ms -> frame 1 -> 33.333ms
    let q = m.snap_to_frame(33.0);
    assert!((q - 33.333333).abs() < 0.01, "{q}");
    assert_eq!(m.ms_to_frame(1000.0), 30);
    assert!((m.frame_to_ms(30) - 1000.0).abs() < 1e-3);
}

#[test]
fn zoom_and_scroll_keep_time_correct() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = false;
    // zoom in 3x anchored at lane x 100
    let before_ms = tl.metrics.screen_x_to_ms(100.0);
    tl.zoom_to(&p, 3.0, 100.0);
    let after_ms = tl.metrics.screen_x_to_ms(100.0);
    // The time under the cursor is preserved by zoom anchoring.
    assert!((before_ms - after_ms).abs() < 1.0, "anchor drift {before_ms} vs {after_ms}");
    // px_per_ms grew.
    assert!(tl.metrics.px_per_ms() > 0.1);
}

#[test]
fn track_layout_geometry() {
    let p = sample_project();
    let m = TimelineMetrics::default();
    let layout = m.track_layout(&p);
    assert_eq!(layout.len(), 3);
    // first video row starts right under the ruler
    assert!((layout[0].1 - RULER_HEIGHT).abs() < 1e-3);
    // video lane taller than audio lane
    assert!(layout[0].2 > layout[2].2);
    // y maps back to the right track
    let mid = layout[1].1 + layout[1].2 / 2.0;
    assert_eq!(m.y_to_track(&p, mid).unwrap().id, "v2");
    // ruler region maps to no track
    assert!(m.y_to_track(&p, 10.0).is_none());
}

#[test]
fn hit_test_selects_clip_edges_and_body() {
    let p = sample_project();
    let m = TimelineMetrics { zoom: 1.0, scroll_x: 0.0, scroll_y: 0.0, fps: 30.0 };
    // c1 spans 0..2000ms => 0..200px lane, y in v1 lane (~ RULER_HEIGHT+~34)
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    let hit_body = m.hit_test(&p, 100.0, y_v1, Modifiers::default());
    assert!(matches!(hit_body, Hit::Clip { ref clip_id, edge: ClipEdge::Body } if clip_id == "c1"));
    let hit_start = m.hit_test(&p, 1.0, y_v1, Modifiers::default());
    assert!(matches!(hit_start, Hit::Clip { edge: ClipEdge::Start, .. }));
    let hit_end = m.hit_test(&p, 199.0, y_v1, Modifiers::default());
    assert!(matches!(hit_end, Hit::Clip { edge: ClipEdge::End, .. }));
    // header gutter: a negative lane_x (pointer over the fixed header column)
    // is not a lane hit.
    let hit_gutter = m.hit_test(&p, -5.0, y_v1, Modifiers::default());
    assert!(matches!(hit_gutter, Hit::Empty));
    // ruler
    let hit_ruler = m.hit_test(&p, 100.0, 5.0, Modifiers::default());
    assert_eq!(hit_ruler, Hit::Ruler);
}

#[test]
fn snap_to_clip_edge() {
    let p = sample_project();
    let m = TimelineMetrics { zoom: 1.0, scroll_x: 0.0, scroll_y: 0.0, fps: 30.0 };
    let cands = snap_candidates(&p, &m);
    // c2 starts at 2000; approach from 2010 (within 8px=80ms at zoom1? 8/0.1=80ms)
    let r = apply_snap(2040.0, &m, &cands, true);
    assert!(r.snapped, "expected snap, got {}", r.ms);
    assert!((r.ms - 2000.0).abs() < 1e-6);
    // far from any edge: no snap
    let r2 = apply_snap(1500.0, &m, &cands, true);
    assert!(!r2.snapped);
}

#[test]
fn press_on_clip_selects() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    let ev = tl.press(&p, 100.0, y_v1, Modifiers::default());
    match ev {
        InteractionEvent::Command(EditorCommand::SetSelection { clip_ids }) => {
            assert_eq!(clip_ids, vec!["c1".to_string()]);
        }
        other => panic!("expected select, got {other:?}"),
    }
    assert!(tl.drag.is_some());
}

#[test]
fn shift_press_extends_selection() {
    let mut p = sample_project();
    p.ui.selected_clip_ids = vec!["c3".into()];
    let mut tl = Timeline::new(30.0);
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    let ev = tl.press(&p, 100.0, y_v1, Modifiers { shift: true, ..Default::default() });
    match ev {
        InteractionEvent::Command(EditorCommand::SetSelection { clip_ids }) => {
            assert!(clip_ids.contains(&"c3".to_string()));
            assert!(clip_ids.contains(&"c1".to_string()));
        }
        _ => panic!("expected select"),
    }
}

#[test]
fn drag_move_emits_moveclip() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = false;
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    tl.press(&p, 100.0, y_v1, Modifiers::default());
    // move +300px = +3000ms
    tl.move_drag(&p, 400.0, y_v1);
    let cmds = tl.release(&p);
    assert_eq!(cmds.len(), 1);
    match &cmds[0] {
        EditorCommand::MoveClip { clip_id, to_from_ms, .. } => {
            assert_eq!(clip_id, "c1");
            assert!((*to_from_ms - 3000.0).abs() < 20.0, "got {to_from_ms}");
        }
        other => panic!("expected move, got {other:?}"),
    }
    // and the reducer actually moves it
    let mut p2 = p.clone();
    octavius_core::commands::reduce(&mut p2, &cmds[0]).unwrap();
    assert!((p2.clips[0].display.from - 3000.0).abs() < 20.0);
}

#[test]
fn drag_move_snaps_to_neighbor_edge() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = true;
    let y_v2 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT + TRACK_GAP + VIDEO_TRACK_HEIGHT / 2.0;
    tl.press(&p, 150.0, y_v2, Modifiers::default()); // grab c3 body
    // drag so its start lands near 2000 (c1/c2 cut) — c3.origin_from=1000, want +1000ms=+100px
    tl.move_drag(&p, 150.0 + 100.0, y_v2);
    let cmds = tl.release(&p);
    match &cmds[0] {
        EditorCommand::MoveClip { to_from_ms, .. } => {
            assert!((*to_from_ms - 2000.0).abs() < 1e-6, "expected snapped to 2000, got {to_from_ms}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn drag_trim_end_emits_trimclip() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = false;
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    // c1 end at 200px
    tl.press(&p, 199.0, y_v1, Modifiers::default());
    tl.move_drag(&p, 150.0, y_v1); // pull end to 1500ms
    let cmds = tl.release(&p);
    assert!(matches!(cmds[0], EditorCommand::TrimClip { edge: octavius_core::commands::TrimEdge::End, .. }));
    if let EditorCommand::TrimClip { to_ms, .. } = &cmds[0] {
        assert!((*to_ms - 1500.0).abs() < 30.0, "got {to_ms}");
    }
}

#[test]
fn shift_trim_end_is_ripple() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    tl.press(&p, 199.0, y_v1, Modifiers::default());
    // re-arm with shift by pressing then checking mode via a direct drag build
    tl.press(&p, 199.0, y_v1, Modifiers { shift: true, ..Default::default() });
    tl.move_drag(&p, 150.0, y_v1);
    let cmds = tl.release(&p);
    assert!(matches!(cmds[0], EditorCommand::RippleTrimClip { .. }), "got {:?}", cmds[0]);
}

#[test]
fn razor_tool_splits_on_press() {
    let mut p = sample_project();
    p.ui.active_tool = "razor".into();
    let mut tl = Timeline::new(30.0);
    tl.tool = "razor".into();
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    let cmd = match tl.press(&p, 100.0, y_v1, Modifiers::default()) {
        InteractionEvent::Command(c) => c,
        other => panic!("expected command, got {other:?}"),
    };
    match &cmd {
        EditorCommand::SplitClip { clip_id, at_ms } => {
            assert_eq!(clip_id, "c1");
            assert!((at_ms - 1000.0).abs() < 30.0, "got {at_ms}");
        }
        other => panic!("expected split, got {other:?}"),
    }
    let mut p2 = p.clone();
    octavius_core::commands::reduce(&mut p2, &cmd).unwrap();
    assert_eq!(p2.clips.iter().filter(|c| c.track_id == "v1").count(), 3, "c1 split -> 2 clips + c2");
}

#[test]
fn scrub_ruler_sets_playhead() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    let ev = tl.press(&p, 100.0, 5.0, Modifiers::default());
    assert!(matches!(ev, InteractionEvent::Command(EditorCommand::SetPlayhead { .. })));
    let ev2 = tl.move_drag(&p, 300.0, 5.0);
    match ev2 {
        InteractionEvent::Command(EditorCommand::SetPlayhead { ms }) => {
            assert!((ms - 3000.0).abs() < 30.0);
        }
        other => panic!("expected scrub, got {other:?}"),
    }
}

#[test]
fn linked_clips_select_and_move_together() {
    let mut p = sample_project();
    p.clips[0].link_group_id = Some("L1".into());
    p.clips[2].link_group_id = Some("L1".into()); // c1 & c3 linked
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = false;
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    let ev = tl.press(&p, 100.0, y_v1, Modifiers::default());
    match ev {
        InteractionEvent::Command(EditorCommand::SetSelection { clip_ids }) => {
            assert!(clip_ids.contains(&"c1".to_string()) && clip_ids.contains(&"c3".to_string()));
        }
        _ => panic!("expected select"),
    }
    tl.move_drag(&p, 200.0, y_v1); // +1000ms
    let cmds = tl.release(&p);
    assert_eq!(cmds.len(), 2, "both linked clips move: {cmds:?}");
    assert!(cmds.iter().all(|c| matches!(c, EditorCommand::MoveClip { .. })));
}

#[test]
fn empty_lane_clears_selection() {
    let mut p = sample_project();
    p.ui.selected_clip_ids = vec!["c1".into()];
    let mut tl = Timeline::new(30.0);
    // click in v2 lane where no clip (c3 spans 1000-4000=100-400px; pick x=450px ->4500ms empty)
    let y_v2 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT + TRACK_GAP + VIDEO_TRACK_HEIGHT / 2.0;
    let ev = tl.press(&p, 480.0, y_v2, Modifiers::default());
    match ev {
        InteractionEvent::Command(EditorCommand::SetSelection { clip_ids }) => assert!(clip_ids.is_empty()),
        _ => panic!("expected clear"),
    }
}

#[test]
fn view_projection_positions_and_selects() {
    let p = sample_project();
    let m = TimelineMetrics { zoom: 1.0, scroll_x: 0.0, scroll_y: 0.0, fps: 30.0 };
    let view = project_view(&p, &m, None);
    assert_eq!(view.tracks.len(), 3);
    assert_eq!(view.clips.len(), 4);
    let c1 = view.clips.iter().find(|c| c.id == "c1").unwrap();
    assert!((c1.x - 0.0).abs() < 1e-3);
    assert!((c1.width - 200.0).abs() < 1e-3); // 2000ms * 0.1
    assert!(view.ticks.len() > 1);
    // playhead at 0
    assert!(view.playhead_x.abs() < 1e-3);
}

#[test]
fn view_reflects_drag_transient() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = false;
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    tl.press(&p, 100.0, y_v1, Modifiers::default());
    tl.move_drag(&p, 300.0, y_v1); // +2000ms transient
    let view = tl.view(&p); // committed project still has c1 at 0..2000
    let c1 = view.clips.iter().find(|c| c.id == "c1").unwrap();
    assert!(c1.x > 190.0, "transient should offset c1 right, got {}", c1.x);
}

#[test]
fn reduce_integration_all_drag_modes() {
    // End-to-end: for each mode, press/move/release then reduce without panic.
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = false;
    let p = sample_project();
    let y_v1 = RULER_HEIGHT + VIDEO_TRACK_HEIGHT / 2.0;
    for (mods, x, dx) in [
        (Modifiers::default(), 100.0, 200.0),                 // move
        (Modifiers { alt: true, ..Default::default() }, 100.0, 150.0), // slip
        (Modifiers { control: true, ..Default::default() }, 100.0, 180.0), // slide
    ] {
        tl.press(&p, x, y_v1, mods);
        tl.move_drag(&p, dx, y_v1);
        let cmds = tl.release(&p);
        let mut q = p.clone();
        for c in &cmds {
            octavius_core::commands::reduce(&mut q, c)
                .unwrap_or_else(|e| panic!("mode reduce failed: {e} on {c:?}"));
        }
    }
}

#[test]
fn audio_end_drag_is_rate_stretch() {
    let p = sample_project();
    let mut tl = Timeline::new(30.0);
    tl.snap_enabled = false;
    // a1 audio lane: tracks v1,v2 then a1. a1 top = RULER + 2*(VIDEO+GAP)
    let y_a1 = RULER_HEIGHT + 2.0 * (VIDEO_TRACK_HEIGHT + TRACK_GAP) + AUDIO_TRACK_HEIGHT / 2.0;
    // a1c end at 5000ms = 500px
    tl.press(&p, 499.0, y_a1, Modifiers::default());
    tl.move_drag(&p, 450.0, y_a1);
    let cmds = tl.release(&p);
    assert!(matches!(cmds[0], EditorCommand::RateStretchClip { .. }), "got {:?}", cmds[0]);
    let mut q = p.clone();
    octavius_core::commands::reduce(&mut q, &cmds[0]).unwrap();
    assert!(q.clips.iter().any(|c| c.details.contains_key("playbackRate")));
}
