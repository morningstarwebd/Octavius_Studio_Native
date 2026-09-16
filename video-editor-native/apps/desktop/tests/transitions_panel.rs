//! N7 headless panel proof: generated-window transition browser/inspector →
//! Store (APPLY / UPDATE / REMOVE_TRANSITION + undo) → ner overlap/progress
//! evaluation → monitor. One `#[test]` (headless Slint windows are
//! thread-pinned).

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track, set_playhead, set_selection};
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
use octavius_desktop::{
    apply_effects_panel, apply_transitions_panel, bind_effects, bind_player, bind_timeline,
    bind_transitions, push_monitor, refresh, MainWindow, PlaybackController, TimelineController,
    TransitionsUi,
};
use octavius_playback::scene::{render_monitor, MONITOR_H, MONITOR_W};
use slint::{ComponentHandle, Model};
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

fn mk_matte(id: &str, track: &str, from: f64, to: f64, color: &str) -> Clip {
    Clip {
        id: id.to_string(),
        clip_type: ClipType::ColorMatte,
        track_id: track.to_string(),
        asset_id: None,
        name: id.to_string(),
        display: TimeRange { from, to },
        trim: TimeRange {
            from: 0.0,
            to: to - from,
        },
        transform: Default::default(),
        details: serde_json::json!({"color": color}),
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

fn means(project: &octavius_core::model::Project, time_ms: f64) -> (u64, u64) {
    let out = render_monitor(project, time_ms, MONITOR_W, MONITOR_H).unwrap();
    let n = out.rgba.len() / 4;
    let r = out.rgba.chunks_exact(4).map(|px| px[0] as u64).sum::<u64>() / n as u64;
    let b = out.rgba.chunks_exact(4).map(|px| px[2] as u64).sum::<u64>() / n as u64;
    (r, b)
}

#[test]
fn slint_transition_panel_applies_inspects_and_undoes() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("transitions")));
    // Pin zoom to 1 (0.1 px/ms) so the geometry assertions below are at a
    // known scale; the product default is TS's 0.1 (0.01 px/ms).
    ctl.borrow_mut().store.project.ui.zoom = 1.0;
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    let tui: Rc<RefCell<TransitionsUi>> = Rc::new(RefCell::new(TransitionsUi::new()));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(mk_track("v1", 0)));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("a", "v1", 0.0, 1000.0, "#ff0000"),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("b", "v1", 1000.0, 2000.0, "#0000ff"),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["b".to_string()]));
    ctl.borrow_mut().store.history = Default::default();
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    bind_effects(&window, &app, &ctl, &player);
    bind_transitions(&window, &app, &ctl, &player, &tui);

    let sync_all = || {
        refresh(&window, &app.borrow(), &ctl.borrow());
        apply_effects_panel(&window, &ctl.borrow());
        apply_transitions_panel(&window, &ctl.borrow(), &tui.borrow());
        push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    };
    sync_all();

    // Browser projects the full TS registry with the kind gate.
    assert_eq!(window.get_transition_browser().iter().count(), 67);
    let motion = window
        .get_transition_browser()
        .iter()
        .find(|e| e.kind == "fi-motion-camera")
        .expect("fi-motion-camera registered");
    assert!(motion.disabled);
    assert!(
        !window
            .get_transition_browser()
            .iter()
            .find(|e| e.kind == "wipe")
            .unwrap()
            .disabled
    );
    assert!(!window.get_has_transition_inspector());

    // Disabled kinds rejected at the panel.
    window.invoke_transition_apply("fi-motion-camera".into());
    assert_eq!(window.get_applied_transitions().iter().count(), 0);

    // Apply wipe at the selected clip (auto junction a→b, BETWEEN).
    window.invoke_transition_apply("wipe".into());
    assert_eq!(window.get_applied_transitions().iter().count(), 1);
    assert!(window.get_has_transition_inspector());
    assert_eq!(window.get_insp_duration_ms(), 500.0);
    assert_eq!(
        window.get_insp_alignment(),
        slint::SharedString::from("center")
    );
    let tid = window.get_insp_transition_id().to_string();
    assert!(!tid.is_empty());

    // The cut now blends through the real monitor chain.
    let (r, b) = means(&ctl.borrow().store.project, 1000.0);
    assert!(r > 50 && b > 50, "wipe mid-window blends A+B");

    // Duplicate pair + placement is rejected with a notice, no second entry.
    window.invoke_transition_apply("wipe".into());
    assert_eq!(window.get_applied_transitions().iter().count(), 1);
    assert_eq!(
        ctl.borrow().drop_error.as_deref(),
        Some("A transition is already applied here.")
    );

    // Duration slider changes the real interval (500→1000 widens to 500..1500).
    // Sample 1200: outside the narrow 750..1250 window's blend zone (p≈0.9
    // ≈pure B) yet a true blend (p=0.7) inside the widened one.
    let narrow = render_monitor(&ctl.borrow().store.project, 1200.0, MONITOR_W, MONITOR_H)
        .unwrap()
        .rgba;
    window.invoke_transition_duration(tid.clone().into(), 1000.0);
    assert_eq!(window.get_insp_duration_ms(), 1000.0);
    let widened = render_monitor(&ctl.borrow().store.project, 1200.0, MONITOR_W, MONITOR_H)
        .unwrap()
        .rgba;
    assert_ne!(narrow, widened, "widened window covers 1200");
    let (r2, b2) = means(&ctl.borrow().store.project, 1200.0);
    assert!(r2 > 10 && b2 > 10);

    // Alignment + easing cycle through the engine sets (apply default is
    // ease-in-out, matching TS `easing ?? "ease-in-out"`).
    window.invoke_transition_alignment(tid.clone().into());
    assert_eq!(
        window.get_insp_alignment(),
        slint::SharedString::from("start")
    );
    window.invoke_transition_easing(tid.clone().into());
    assert_eq!(
        window.get_insp_easing(),
        slint::SharedString::from("ease-in-out-cubic")
    );
    window.invoke_transition_easing(tid.clone().into());
    assert_eq!(
        window.get_insp_easing(),
        slint::SharedString::from("linear")
    );
    window.invoke_transition_reverse(tid.clone().into());
    assert!(window.get_insp_reverse());

    // Undo walks back every edit (apply + duration + alignment + 2× easing
    // + reverse each pushed one entry — TS-correct, none skip history).
    for _ in 0..6 {
        assert!(ctl.borrow_mut().store.undo());
    }
    sync_all();
    assert_eq!(window.get_applied_transitions().iter().count(), 0);
    assert!(!window.get_has_transition_inspector());
    let (r3, b3) = means(&ctl.borrow().store.project, 1000.0);
    assert!(r3 < 50 && b3 > 200, "undo restores the hard cut");
    assert!(ctl.borrow_mut().store.redo());
    sync_all();
    assert_eq!(window.get_applied_transitions().iter().count(), 1);

    // Place cycle covers the TS modes and re-projects.
    for expect in ["Start", "End", "Between", "Auto"] {
        window.invoke_transition_place_cycle();
        assert_eq!(
            window.get_transition_place(),
            slint::SharedString::from(expect)
        );
    }

    // Remove restores the cut.
    let tid2 = window.get_insp_transition_id().to_string();
    window.invoke_transition_remove(tid2.into());
    sync_all();
    assert_eq!(window.get_applied_transitions().iter().count(), 0);
    let (r4, b4) = means(&ctl.borrow().store.project, 1000.0);
    assert!(r4 < 50 && b4 > 200);

    // N7 bridge visual (timeline.tsx:2267-2366): geometry, click-select,
    // handle resize.
    window.invoke_transition_apply("wipe".into());
    sync_all();
    let bridges = window.get_transition_bridges();
    assert_eq!(bridges.iter().count(), 1);
    let br = bridges.iter().next().unwrap();
    let tid3 = br.id.to_string();
    // Lane stack first — the bridge band is lanes-local, so prove which lane
    // the cut sits in before asserting y.
    //
    // TS `getTrackGroups` (timeline.tsx:150-176) reverses every *visual* group
    // ("reverse so V2 renders above V1"); audio stays ascending. The source list
    // is the root sequence's `trackIds`, stably sorted by
    // (GROUP_ORDER[group], order) — so the cold-open V1 and this fixture's `v1`,
    // which tie on (video, 0), keep trackIds order (cold V1 first) and the
    // reversal then renders `v1` topmost. Hence lanes-local y = 0 and the
    // 20%..80% band lands at 7.2 / 21.6 (LANE_H = 36).
    let rows = window.get_lane_rows();
    assert_eq!(rows.iter().count(), 3);
    let first = rows.row_data(0).unwrap();
    assert_eq!(first.id, slint::SharedString::from("v1"));
    assert!((first.y - 0.0).abs() < 0.01);
    // Audio is the last group, after the video group + group separator.
    let last = rows.row_data(2).unwrap();
    assert_eq!(last.group, slint::SharedString::from("audio"));
    assert!((last.y - 76.0).abs() < 0.01);

    // center 500ms at cut 1000, zoom 1 (0.1 px/ms): w = 50px, x = 100 − 25.
    assert!((br.x - 75.0).abs() < 0.01);
    assert!((br.w - 50.0).abs() < 0.01);
    assert!((br.y - 7.2).abs() < 0.01 && (br.h - 21.6).abs() < 0.01);
    assert!(!br.selected);
    assert_eq!(br.sub.to_string(), "0.5s");
    // Click: selection carries the TRANSITION id (TS setSelection([t.id])),
    // the bridge projects selected, the inspector binds to it.
    window.invoke_bridge_clicked(tid3.clone().into());
    assert_eq!(ctl.borrow().store.project.ui.selection, vec![tid3.clone()]);
    assert!(
        window
            .get_transition_bridges()
            .iter()
            .next()
            .unwrap()
            .selected
    );
    assert_eq!(
        window.get_insp_transition_id(),
        slint::SharedString::from(tid3.clone())
    );
    // Left handle drag +100px → +1000ms (TS sign convention, floor 100).
    window.invoke_bridge_resize(tid3.clone().into(), "left".into(), 75.0);
    window.invoke_bridge_resize_move(tid3.clone().into(), "left".into(), 175.0);
    assert_eq!(window.get_insp_duration_ms(), 1500.0);
    let br2 = window.get_transition_bridges().iter().next().unwrap();
    assert!((br2.w - 150.0).abs() < 0.01 && (br2.x - 25.0).abs() < 0.01);
    window.invoke_bridge_resize_end();
    // Right handle drag −60px → +600ms (right: duration grows dragging left).
    window.invoke_bridge_resize(tid3.clone().into(), "right".into(), 175.0);
    window.invoke_bridge_resize_move(tid3.clone().into(), "right".into(), 115.0);
    assert_eq!(window.get_insp_duration_ms(), 2100.0);
    window.invoke_bridge_resize_end();

    // Real-window dissolve raster proof (same thread — Slint pinning).
    dissolve_raster_scenario();
}

fn dissolve_raster_scenario() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("xfade")));
    // Pin zoom to 1 (0.1 px/ms) so the geometry assertions below are at a
    // known scale; the product default is TS's 0.1 (0.01 px/ms).
    ctl.borrow_mut().store.project.ui.zoom = 1.0;
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    let tui: Rc<RefCell<TransitionsUi>> = Rc::new(RefCell::new(TransitionsUi::new()));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(mk_track("v1", 0)));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("a", "v1", 0.0, 1000.0, "#ff0000"),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("b", "v1", 1000.0, 2000.0, "#0000ff"),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["b".to_string()]));
    ctl.borrow_mut().store.history = Default::default();
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    bind_effects(&window, &app, &ctl, &player);
    bind_transitions(&window, &app, &ctl, &player, &tui);
    // Playhead just past the cut → auto resolves the (a → b) junction
    // (TS distToStart 0 < distToEnd 1000), a real BETWEEN placement.
    ctl.borrow_mut().store.dispatch(set_playhead(1000.0));
    player
        .borrow_mut()
        .sync_from_store(&ctl.borrow().store.project);
    refresh(&window, &app.borrow(), &ctl.borrow());
    apply_transitions_panel(&window, &ctl.borrow(), &tui.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    window.show().expect("testing backend show");

    let grab_blend = |window: &MainWindow| {
        window.window().request_redraw();
        let buf = window.window().take_snapshot().expect("snapshot");
        let (cx, cw, cy) = (
            window.get_center_x() as usize,
            window.get_preview_w() as usize,
            window.get_content_y() as usize,
        );
        let mut blend = 0usize;
        for y in (cy + 30)..(cy + 300).min(buf.height() as usize - 1) {
            for x in (cx + 12)..(cx + cw - 12).min(buf.width() as usize - 1) {
                let p = buf.as_slice()[y * (buf.width() as usize) + x];
                if p.r > 50 && p.b > 50 {
                    blend += 1;
                }
            }
        }
        blend
    };

    // Hard cut at 1000: pure blue only → no A+B blend pixels.
    let before = grab_blend(&window);
    assert!(before < 100, "before transition: no blend (saw {before})");
    window.invoke_transition_apply("fade".into());
    player
        .borrow_mut()
        .sync_from_store(&ctl.borrow().store.project);
    {
        let f = octavius_playback::scene::evaluate_scene(
            &ctl.borrow().store.project,
            player.borrow().engine.transport.playhead_ms,
        );
        eprintln!(
            "DBG clock={} clips={:?}",
            player.borrow().engine.transport.playhead_ms,
            f.clips
                .iter()
                .map(|c| (c.clip_id.clone(), c.visible, c.transition_opacity))
                .collect::<Vec<_>>()
        );
    }
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    let after = grab_blend(&window);
    {
        window.window().request_redraw();
        let buf = window.window().take_snapshot().expect("snapshot");
        let (cx, cy) = (
            window.get_center_x() as usize,
            window.get_content_y() as usize,
        );
        let mut acc = [0u64; 3];
        let mut n = 0u64;
        for y in (cy + 40)..(cy + 300).min(buf.height() as usize - 1) {
            for x in (cx + 20)..(cx + 600).min(buf.width() as usize - 1) {
                let p = buf.as_slice()[y * (buf.width() as usize) + x];
                acc[0] += p.r as u64;
                acc[1] += p.g as u64;
                acc[2] += p.b as u64;
                n += 1;
            }
        }
        eprintln!(
            "DBG region mean rgb={:?} n={n}",
            [acc[0] / n, acc[1] / n, acc[2] / n]
        );
    }
    assert!(
        after > 5000,
        "after fade: the dissolve must rasterize a visible red+blue blend (saw {after}, before {before}, transitions={})",
        ctl.borrow().store.project.transitions.len()
    );
}
