//! N4 headless wiring proof: real Slint callbacks → TimelineController →
//! Store.dispatch → reducer → projection → Slint properties. This exercises
//! the actual generated `MainWindow` event path (not Rust fns alone) on the
//! software test backend.

use octavius_app::app_state::AppState;
use octavius_app::app_state::EDITING_RAIL_W_PX;
use octavius_app::shell_bindings::compute_layout;
use octavius_app::timeline_view::LABEL_W;
use octavius_core::commands::{add_clip, add_track};
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
use octavius_desktop::{bind_timeline, refresh, MainWindow, TimelineController};
use slint::{ComponentHandle, LogicalSize, Model};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Once;

static BACKEND: Once = Once::new();

fn backend() {
    BACKEND.call_once(|| {
        slint::platform::set_platform(Box::new(i_slint_backend_testing::TestingBackend::new(
            i_slint_backend_testing::TestingBackendOptions {
                mock_time: true,
                threading: false,
                renderer_name: Some(slint::SharedString::from("software")),
            },
        )))
        .expect("headless software renderer initializes");
    });
}

fn mk_track(id: &str, order: i32) -> Track {
    Track {
        id: id.to_string(),
        track_type: TrackType::Video,
        group: TrackGroup::Video,
        name: format!("V{id}"),
        order,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: vec![],
        paired_track_id: None,
    }
}

fn mk_clip(id: &str, track: &str, from: f64, to: f64) -> Clip {
    Clip {
        id: id.to_string(),
        clip_type: ClipType::Video,
        track_id: track.to_string(),
        asset_id: None,
        name: id.to_string(),
        display: TimeRange { from, to },
        trim: TimeRange { from, to },
        transform: Default::default(),
        details: serde_json::Value::Null,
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

/// Window + app + controller seeded with track v1 and clips a[0,1000],
/// b[2000,3000] (zoom 1 → 0.1px/ms), wired through the single authority.
fn wired() -> (
    MainWindow,
    Rc<RefCell<AppState>>,
    Rc<RefCell<TimelineController>>,
) {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window.window().set_size(LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("wired")));
    // Cold-open parity seeds the TS V1/A1 pair; drop it so this fixture owns
    // the exact lane set it asserts on.
    ctl.borrow_mut().store.project.tracks.clear();
    for seq in ctl.borrow_mut().store.project.sequences.values_mut() {
        seq.track_ids.clear();
    }
    // Pin zoom to 1 (0.1 px/ms) so the px→ms assertions below are at a known
    // scale; the product default is TS's 0.1 (0.01 px/ms).
    ctl.borrow_mut().store.project.ui.zoom = 1.0;
    ctl.borrow_mut()
        .store
        .dispatch(add_track(mk_track("v1", 0)));
    for (id, from, to) in [("a", 0.0, 1000.0), ("b", 2000.0, 3000.0)] {
        ctl.borrow_mut().store.dispatch(add_clip(
            mk_clip(id, "v1", from, to),
            Some("v1".to_string()),
        ));
    }
    // Seeding is test setup, not user history (mirrors ops seeded()).
    ctl.borrow_mut().store.history = Default::default();
    bind_timeline(&window, &app, &ctl);
    refresh(&window, &app.borrow(), &ctl.borrow());
    (window, app, ctl)
}

fn scenario_projection_renders_seeded_clips_and_zero_playhead() {
    let (window, _, _) = wired();
    assert_eq!(window.get_clip_blocks().iter().count(), 2);
    assert_eq!(window.get_lane_rows().iter().count(), 1);
    assert_eq!(window.get_playhead_x(), 0.0);
    assert_eq!(
        window.get_active_tool(),
        slint::SharedString::from("select")
    );
}

fn scenario_slint_click_selects_clip_and_projection_marks_it() {
    let (window, _, ctl) = wired();
    window.invoke_clip_clicked("a".into());
    assert_eq!(ctl.borrow().store.project.ui.selection, vec!["a"]);
    let selected: Vec<bool> = window
        .get_clip_blocks()
        .iter()
        .map(|b| b.selected)
        .collect();
    assert!(
        selected.contains(&true),
        "projection must mark the selection"
    );
}

fn scenario_slint_razor_cut_splits_at_frame_snapped_time() {
    let (window, _, ctl) = wired();
    window.invoke_tool_changed(slint::SharedString::from("razor"));
    assert_eq!(window.get_active_tool(), slint::SharedString::from("razor"));
    // Clip a spans x 0..100 (zoom 1); cut at x=50 → 500ms → frame-snapped.
    window.invoke_razor_cut("a".into(), 50.0);
    assert_eq!(ctl.borrow().store.project.clips.len(), 3);
    assert_eq!(window.get_clip_blocks().iter().count(), 3);
}

fn scenario_slint_empty_click_seeks_and_clears_selection() {
    let (window, _, ctl) = wired();
    window.invoke_clip_clicked("a".into());
    window.invoke_empty_clicked(150.0);
    // 150px → 1500ms; selection cleared (select-family tool).
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 1500.0);
    assert!(ctl.borrow().store.project.ui.selection.is_empty());
    assert_eq!(window.get_playhead_x(), 150.0);
}

fn scenario_slint_delete_and_undo_roundtrip_through_store() {
    let (window, _, ctl) = wired();
    window.invoke_clip_clicked("a".into());
    window.invoke_delete_selection();
    assert!(!ctl.borrow().store.project.clips.contains_key("a"));
    assert_eq!(window.get_clip_blocks().iter().count(), 1);
    window.invoke_undo();
    assert!(ctl.borrow().store.project.clips.contains_key("a"));
    assert_eq!(window.get_clip_blocks().iter().count(), 2);
}

fn scenario_slint_press_release_drags_clip_with_snap() {
    let (window, _, ctl) = wired();
    // Clip b spans x 200..300 (lane y 0..36); press at 200, move to 250,
    // release → +500ms live, one undo entry for the gesture.
    window.invoke_clip_pressed("b".into(), 200.0, 10.0);
    assert_eq!(ctl.borrow().store.project.ui.selection, vec!["b"]);
    window.invoke_clip_moved("b".into(), 230.0, 10.0);
    assert_eq!(ctl.borrow().store.project.clips["b"].display.from, 2300.0);
    window.invoke_clip_moved("b".into(), 250.0, 10.0);
    assert_eq!(ctl.borrow().store.project.clips["b"].display.from, 2500.0);
    window.invoke_clip_released("b".into(), 250.0, 10.0);
    assert_eq!(ctl.borrow().store.project.clips["b"].display.from, 2500.0);
    assert_eq!(ctl.borrow().store.history.depth(), 1);
    window.invoke_undo();
    assert_eq!(ctl.borrow().store.project.clips["b"].display.from, 2000.0);
    // Click without travel commits nothing and burns no history.
    let depth = ctl.borrow().store.history.depth();
    window.invoke_clip_pressed("a".into(), 10.0, 10.0);
    window.invoke_clip_released("a".into(), 10.4, 10.0);
    assert_eq!(ctl.borrow().store.project.clips["a"].display.from, 0.0);
    assert_eq!(ctl.borrow().store.history.depth(), depth);
}

fn scenario_slint_drag_cancel_restores_press_state() {
    let (window, _, ctl) = wired();
    window.invoke_clip_pressed("b".into(), 200.0, 10.0);
    window.invoke_clip_moved("b".into(), 250.0, 10.0);
    assert_eq!(ctl.borrow().store.project.clips["b"].display.from, 2500.0);
    window.invoke_clip_cancelled();
    assert_eq!(ctl.borrow().store.project.clips["b"].display.from, 2000.0);
    assert_eq!(ctl.borrow().store.history.depth(), 0);
}

fn scenario_slint_trim_session_batches_one_undo() {
    let (window, _, ctl) = wired();
    ctl.borrow_mut()
        .store
        .project
        .clips
        .get_mut("a")
        .unwrap()
        .source_duration = Some(5000.0);
    // Right handle of a (x 0..100 at 0.1px/ms): press at 100, move +4px →
    // +40ms raw → frame-quantized +33.33ms.
    window.invoke_trim_pressed("a".into(), "right".into(), 100.0);
    window.invoke_trim_moved("a".into(), 102.0, false);
    window.invoke_trim_moved("a".into(), 104.0, false);
    window.invoke_trim_released();
    let to = ctl.borrow().store.project.clips["a"].display.to;
    assert!((to - 1033.3333).abs() < 0.01, "got {to}");
    assert_eq!(ctl.borrow().store.history.depth(), 1);
    window.invoke_undo();
    assert_eq!(ctl.borrow().store.project.clips["a"].display.to, 1000.0);
}

fn scenario_slint_track_controls_toggle_add_remove() {
    let (window, _, ctl) = wired();
    window.invoke_lane_lock("v1".into());
    assert!(ctl.borrow().store.project.tracks["v1"].locked);
    window.invoke_lane_hide("v1".into());
    assert!(ctl.borrow().store.project.tracks["v1"].hidden);
    window.invoke_add_track();
    assert_eq!(ctl.borrow().store.project.tracks.len(), 2);
    let new_id = ctl
        .borrow()
        .store
        .project
        .tracks
        .keys()
        .find(|k| k.as_str() != "v1")
        .unwrap()
        .clone();
    window.invoke_delete_track(new_id.clone().into());
    assert!(!ctl.borrow().store.project.tracks.contains_key(&new_id));
    // Header rows follow the engine: 2 → 1.
    assert_eq!(window.get_lane_rows().iter().count(), 1);
}

fn scenario_slint_trackselect_and_hand_pan() {
    let (window, _, ctl) = wired();
    window.invoke_tool_changed("trackSelect".into());
    window.invoke_clip_clicked("a".into());
    // Forward from a: a + b (linked? unlinked here — b.from 2000 ≥ 0).
    let sel = ctl.borrow().store.project.ui.selection.clone();
    assert!(sel.contains(&"a".to_string()) && sel.contains(&"b".to_string()));
    // Hand pan: press + move right by 60px → scroll decreases/stays 0 floor.
    window.invoke_tool_changed("hand".into());
    window.invoke_empty_pressed(300.0);
    window.invoke_empty_moved(360.0);
    window.invoke_empty_released();
    assert_eq!(ctl.borrow().store.project.ui.scroll_x, 0.0);
}

fn scenario_slint_ruler_ticks_and_snap_guide_project() {
    let (window, _, ctl) = wired();
    assert!(window.get_ruler_ticks().iter().count() > 0);
    // Drag a toward b.start with the snap engine: guideline appears, then
    // hides on release.
    window.invoke_clip_pressed("a".into(), 0.0, 10.0);
    window.invoke_clip_moved("a".into(), 99.0, 10.0);
    assert!(window.get_snap_guide_visible());
    window.invoke_clip_released("a".into(), 99.0, 10.0);
    assert!(!window.get_snap_guide_visible());
    assert_eq!(ctl.borrow().store.history.depth(), 1);
}

fn scenario_slint_split_marker_zoom_keys_route_to_engine() {
    let (window, _, ctl) = wired();
    window.invoke_clip_clicked("a".into());
    window.invoke_split_at_playhead();
    // Playhead 0 is outside a[0,1000)? 0 is the edge → guard rejects; seek
    // inside first via empty click at x=50 (500ms).
    window.invoke_empty_clicked(50.0);
    window.invoke_clip_clicked("a".into());
    window.invoke_split_at_playhead();
    assert_eq!(ctl.borrow().store.project.clips.len(), 3);
    window.invoke_add_marker();
    assert_eq!(ctl.borrow().store.project.timeline_markers.len(), 1);
    let z0 = ctl.borrow().store.project.ui.zoom;
    window.invoke_zoom_in();
    let z1 = ctl.borrow().store.project.ui.zoom;
    assert!(z1 > z0, "zoom-in multiplies by 1.5");
    window.invoke_zoom_out();
    let z2 = ctl.borrow().store.project.ui.zoom;
    assert!(z2 < z1, "zoom-out multiplies by 0.75");
}

fn scenario_slint_preview_lane_commits_on_release() {
    let (window, _, ctl) = wired();
    // Drag video clip a above the lane stack (y < 0): no lane hit, video
    // group, video lanes exist → ghost preview, lane switch deferred.
    window.invoke_clip_pressed("a".into(), 50.0, 18.0);
    window.invoke_clip_moved("a".into(), 60.0, -10.0);
    assert!(window.get_preview_lane_visible());
    assert!(!window.get_preview_lane_label().is_empty());
    window.invoke_clip_released("a".into(), 60.0, -10.0);
    assert!(!window.get_preview_lane_visible());
    assert_eq!(ctl.borrow().store.project.tracks.len(), 2);
    // The clip now lives on the new lane; one undo entry for all of it.
    let track_id = ctl.borrow().store.project.clips["a"].track_id.clone();
    assert_ne!(track_id, "v1");
    assert_eq!(ctl.borrow().store.history.depth(), 1);
    window.invoke_undo();
    assert_eq!(ctl.borrow().store.project.tracks.len(), 1);
    assert_eq!(ctl.borrow().store.project.clips["a"].track_id, "v1");
}

fn scenario_slint_drop_error_notice_on_invalid_lane() {
    use octavius_core::model::{TrackGroup, TrackType};
    let (window, _, ctl) = wired();
    ctl.borrow_mut().store.dispatch(add_track(Track {
        id: "a1".to_string(),
        track_type: TrackType::Audio,
        group: TrackGroup::Audio,
        name: "A1".to_string(),
        order: 1,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: vec![],
        paired_track_id: None,
    }));
    // Audio lane sits below v1 (y 40..76 with the 4px separator).
    window.invoke_clip_pressed("a".into(), 50.0, 18.0);
    window.invoke_clip_moved("a".into(), 60.0, 50.0);
    // Video → audio rejected by the reducer: error notice projects.
    assert_eq!(window.get_notice_kind(), slint::SharedString::from("error"));
    assert!(!window.get_notice_title().is_empty());
    assert_eq!(ctl.borrow().store.project.clips["a"].track_id, "v1");
    // Back over the video lane clears the error.
    window.invoke_clip_moved("a".into(), 60.0, 10.0);
    assert_eq!(window.get_notice_kind(), slint::SharedString::from(""));
    window.invoke_clip_released("a".into(), 60.0, 10.0);
}

fn scenario_slint_marks_clipboard_and_marker_drag() {
    let (window, _, ctl) = wired();
    // I/O/P marks at the playhead.
    window.invoke_empty_clicked(200.0);
    window.invoke_mark_in();
    assert_eq!(ctl.borrow().store.project.ui.mark_in, Some(2000.0));
    window.invoke_empty_clicked(400.0);
    window.invoke_mark_out();
    // Playhead clamps to content end (3000), so the mark lands there.
    assert_eq!(ctl.borrow().store.project.ui.mark_out, Some(3000.0));
    // Toggle-off within 1ms.
    window.invoke_mark_in();
    window.invoke_empty_clicked(200.0);
    window.invoke_mark_in();
    assert_eq!(ctl.borrow().store.project.ui.mark_in, Some(2000.0));
    window.invoke_clear_marks();
    assert!(ctl.borrow().store.project.ui.mark_in.is_none());
    assert!(ctl.borrow().store.project.ui.mark_out.is_none());
    // Clipboard round-trip through invokes.
    window.invoke_clip_clicked("a".into());
    window.invoke_clipboard_copy();
    window.invoke_empty_clicked(500.0);
    window.invoke_clipboard_paste();
    assert_eq!(ctl.borrow().store.project.clips.len(), 3);
    window.invoke_clipboard_cut();
    assert_eq!(ctl.borrow().store.project.clips.len(), 2);
    // Marker pin drag: M adds at playhead, drag +50px → +500ms.
    window.invoke_add_marker();
    let pin = window
        .get_marker_pins()
        .iter()
        .next()
        .expect("pin projects");
    let id: String = pin.id.to_string();
    let x: f32 = pin.x;
    // Ruler seek onto the pin is captured (never seeks).
    let ph = ctl.borrow().store.project.ui.playhead_time;
    window.invoke_seek(x);
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, ph);
    window.invoke_marker_pressed(id.clone().into(), x);
    window.invoke_marker_moved(id.clone().into(), x + 50.0);
    window.invoke_marker_released();
    assert_eq!(
        ctl.borrow().store.project.timeline_markers[0].time_ms,
        ph + 500.0
    );
}

/// Absolute lanes origin for real pointer events (Rust layout math).
fn lanes_origin(window: &MainWindow) -> (f32, f32) {
    let (cw, ch) = octavius_desktop::content_size(window);
    let app = AppState::default();
    let layout = compute_layout(cw, ch, &app);
    let lanes_x = layout.center_x + EDITING_RAIL_W_PX + LABEL_W;
    let lanes_y = layout.timeline_y + 48.0 + 28.0;
    (lanes_x as f32, lanes_y as f32)
}

fn scenario_slint_pointer_geometry_matches_projection() {
    use octavius_app::timeline_view::project_timeline;
    let (window, _, ctl) = wired();
    let (lx, ly) = lanes_origin(&window);
    // Clip a projects to lanes (0..100, 3..33); its window hit-box must be
    // exactly lanes origin + block offset (this is what the TouchArea sees;
    // pointer-event synthesis needs the Slint `internal` test feature,
    // whose fonts-dir include requires a full Slint repo checkout and is
    // unavailable here — so geometry is verified mathematically and the
    // event path via invoke_*).
    let (_, blocks, _) = project_timeline(&ctl.borrow().store.project);
    let a = blocks
        .iter()
        .find(|b| b.id == "a")
        .expect("clip a projects");
    assert!((a.x - 0.0).abs() < 1e-9);
    assert!((a.y - 3.0).abs() < 1e-9);
    assert!((a.w - 100.0).abs() < 1e-9);
    assert!(lx > 0.0 && ly > 28.0, "lanes origin inside the window");
    // Drive the same path the TouchArea would: press/move/release at the
    // projected lanes coordinates. Playhead sits at 0, so the 100ms target
    // is inside the magnetic zone and snaps toward it (75.0 — TS
    // snapToPlayhead parity, with the guideline showing edge 0).
    window.invoke_clip_pressed("a".into(), (a.x + 50.0) as f32, 18.0);
    window.invoke_clip_moved("a".into(), (a.x + 60.0) as f32, 18.0);
    assert_eq!(ctl.borrow().store.project.clips["a"].display.from, 75.0);
    assert!(window.get_snap_guide_visible());
    window.invoke_clip_released("a".into(), (a.x + 60.0) as f32, 18.0);
    assert_eq!(ctl.borrow().store.project.clips["a"].display.from, 75.0);
    assert!(!window.get_snap_guide_visible());
    // Bare-key command paths (key-text codes are Slint-side; the engine
    // paths they invoke are covered here via the same callbacks).
    window.invoke_tool_changed("razor".into());
    assert_eq!(window.get_active_tool(), slint::SharedString::from("razor"));
    window.invoke_tool_changed("select".into());
    window.invoke_add_marker();
    assert_eq!(ctl.borrow().store.project.timeline_markers.len(), 1);
    window.invoke_mark_in();
    assert!(ctl.borrow().store.project.ui.mark_in.is_some());
}

#[test]
fn slint_timeline_wiring_end_to_end() {
    scenario_projection_renders_seeded_clips_and_zero_playhead();
    scenario_slint_click_selects_clip_and_projection_marks_it();
    scenario_slint_razor_cut_splits_at_frame_snapped_time();
    scenario_slint_delete_and_undo_roundtrip_through_store();
    scenario_slint_empty_click_seeks_and_clears_selection();
    scenario_slint_press_release_drags_clip_with_snap();
    scenario_slint_drag_cancel_restores_press_state();
    scenario_slint_trim_session_batches_one_undo();
    scenario_slint_track_controls_toggle_add_remove();
    scenario_slint_trackselect_and_hand_pan();
    scenario_slint_ruler_ticks_and_snap_guide_project();
    scenario_slint_preview_lane_commits_on_release();
    scenario_slint_drop_error_notice_on_invalid_lane();
    scenario_slint_marks_clipboard_and_marker_drag();
    scenario_slint_pointer_geometry_matches_projection();
    scenario_slint_split_marker_zoom_keys_route_to_engine();
}
