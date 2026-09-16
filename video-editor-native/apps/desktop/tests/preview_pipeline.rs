//! Cross-node pipeline proof (N5×N6×N7): timeline state → player clock →
//! scene evaluation → effect evaluation → transition evaluation → monitor.
//! One `#[test]` (headless Slint windows are thread-pinned).

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track, set_playhead, set_selection};
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
use octavius_desktop::{
    apply_effects_panel, apply_transitions_panel, bind_effects, bind_player, bind_timeline,
    bind_transitions, push_monitor, refresh, MainWindow, PlaybackController, TimelineController,
    TransitionsUi,
};
use octavius_playback::scene::{evaluate_scene, render_monitor, MONITOR_H, MONITOR_W};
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

fn frame_bytes(project: &octavius_core::model::Project, time_ms: f64) -> Vec<u8> {
    render_monitor(project, time_ms, MONITOR_W, MONITOR_H)
        .unwrap()
        .rgba
}

fn red_mean(rgba: &[u8]) -> u64 {
    let n = rgba.len() / 4;
    rgba.chunks_exact(4).map(|px| px[0] as u64).sum::<u64>() / n as u64
}

#[test]
fn timeline_player_effects_transitions_render_one_pipeline() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("pipeline")));
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    let tui: Rc<RefCell<TransitionsUi>> = Rc::new(RefCell::new(TransitionsUi::new()));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(mk_track("v1", 0)));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("a", "v1", 0.0, 1000.0, "#800000"),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("b", "v1", 1000.0, 2000.0, "#000080"),
        Some("v1".to_string()),
    ));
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

    // Pipeline 1: timeline → player → monitor (no effects/transitions yet).
    let plain_a = frame_bytes(&ctl.borrow().store.project, 500.0);
    let plain_cut = frame_bytes(&ctl.borrow().store.project, 1000.0);

    // Pipeline 2: + effect (brighten A through the real panel).
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["a".to_string()]));
    sync_all();
    window.invoke_effect_apply("brightness".into());
    let fx = window.get_applied_effects().iter().next().unwrap();
    window.invoke_effect_param(fx.effect_id.clone(), "brightness".into(), 200.0);
    let effected_a = frame_bytes(&ctl.borrow().store.project, 500.0);
    assert_ne!(plain_a, effected_a, "effect changes the preview frame");
    assert!(red_mean(&effected_a) > red_mean(&plain_a));

    // Pipeline 3: + transition (fade a→b through the real panel).
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["b".to_string()]));
    sync_all();
    window.invoke_transition_apply("fade".into());
    assert_eq!(window.get_applied_transitions().iter().count(), 1);
    let both = frame_bytes(&ctl.borrow().store.project, 1000.0);
    assert_ne!(plain_cut, both, "transition changes the cut frame");
    assert_ne!(effected_a, both);

    // Pipeline 4+5: seek lands the exact evaluated frame (effect on A shapes
    // the dissolve: A-side of the blend is brighter than effect-free).
    ctl.borrow_mut().store.dispatch(set_playhead(900.0));
    player
        .borrow_mut()
        .sync_from_store(&ctl.borrow().store.project);
    sync_all();
    let frame = evaluate_scene(&ctl.borrow().store.project, 900.0);
    let ea = frame.clips.iter().find(|c| c.clip_id == "a").unwrap();
    assert_eq!(ea.effects.len(), 1, "effect stays active inside transition");
    assert!(ea.transition_opacity < 1.0, "dissolve attenuates A");
    let eb = frame.clips.iter().find(|c| c.clip_id == "b").unwrap();
    assert!(eb.transition_opacity > 0.0 && eb.transition_opacity < 1.0);

    // Pipeline 6: play advances clock → scene → effects → transitions →
    // changing frames; pause + seek lands exactly.
    window.invoke_transport_play();
    let f0 = frame_bytes(&ctl.borrow().store.project, 900.0);
    player.borrow_mut().tick(&mut ctl.borrow_mut(), 200.0);
    sync_all();
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 1100.0);
    let f1 = frame_bytes(&ctl.borrow().store.project, 1100.0);
    assert_ne!(f0, f1, "advancing clock changes the rendered frame");
    window.invoke_transport_pause();
    player.borrow_mut().tick(&mut ctl.borrow_mut(), 500.0);
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 1100.0);
    ctl.borrow_mut().store.dispatch(set_playhead(500.0));
    player
        .borrow_mut()
        .sync_from_store(&ctl.borrow().store.project);
    sync_all();
    assert_eq!(
        frame_bytes(&ctl.borrow().store.project, 500.0),
        effected_a,
        "seek after playback reproduces the exact frame"
    );
}
