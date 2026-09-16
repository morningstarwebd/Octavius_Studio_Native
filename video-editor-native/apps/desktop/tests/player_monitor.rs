//! N5 headless pipeline proof: generated-window transport callbacks →
//! PlaybackController → Store (SET_PLAYING / SET_PLAYHEAD, transient) →
//! ner-evaluation → ner-renderer → `monitor-frame` Slint property.
//!
//! One `#[test]` (headless Slint windows are thread-pinned). Pixel-content
//! proof goes through the same `render_monitor` the window pushes.

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track};
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
use octavius_desktop::{
    bind_player, bind_timeline, push_monitor, refresh, MainWindow, PlaybackController,
    TimelineController,
};
use octavius_playback::scene::{render_monitor, MONITOR_H, MONITOR_W};
use slint::ComponentHandle;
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

fn channel_mean(rgba: &[u8], ch: usize) -> u64 {
    let n = rgba.len() / 4;
    rgba.chunks_exact(4).map(|px| px[ch] as u64).sum::<u64>() / n as u64
}

#[test]
fn slint_transport_drives_clock_store_and_monitor() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("player")));
    // Pin zoom to 1 (0.1 px/ms) so the geometry assertions below are at a
    // known scale; the product default is TS's 0.1 (0.01 px/ms).
    ctl.borrow_mut().store.project.ui.zoom = 1.0;
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(mk_track("v1", 0)));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("red", "v1", 0.0, 1000.0, "#ff0000"),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("blue", "v1", 1000.0, 2000.0, "#0000ff"),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut().store.history = Default::default();
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    refresh(&window, &app.borrow(), &ctl.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());

    // Monitor is wired: a real frame at the expected raster size.
    assert_eq!(window.get_monitor_frame().size().width, MONITOR_W);
    assert_eq!(window.get_monitor_frame().size().height, MONITOR_H);
    assert!(!window.get_is_playing());

    // Play flips store + window transport state, transiently (no history).
    window.invoke_transport_play();
    assert!(ctl.borrow().store.project.ui.is_playing);
    assert!(window.get_is_playing());
    assert!(!ctl.borrow().store.can_undo());

    // Clock advances through the store mirror; monitor follows the scene.
    player.borrow_mut().tick(&mut ctl.borrow_mut(), 500.0);
    refresh(&window, &app.borrow(), &ctl.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 500.0);
    assert_eq!(window.get_playhead_ms(), 500.0_f32);
    let red = render_monitor(&ctl.borrow().store.project, 500.0, MONITOR_W, MONITOR_H).unwrap();
    assert!(channel_mean(&red.rgba, 0) > 200);
    assert!(channel_mean(&red.rgba, 2) < 50);

    // Crossing the cut changes the rendered frame (red → blue).
    player.borrow_mut().tick(&mut ctl.borrow_mut(), 1000.0);
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 1500.0);
    let blue = render_monitor(&ctl.borrow().store.project, 1500.0, MONITOR_W, MONITOR_H).unwrap();
    assert!(channel_mean(&blue.rgba, 2) > 200);
    assert!(channel_mean(&blue.rgba, 0) < 50);
    assert_ne!(red.rgba, blue.rgba);

    // Pause freezes the clock; the mirror stops with it.
    window.invoke_transport_pause();
    assert!(!ctl.borrow().store.project.ui.is_playing);
    player.borrow_mut().tick(&mut ctl.borrow_mut(), 500.0);
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 1500.0);

    // Frame step = ±1000/fps and pauses like every scrub.
    window.invoke_transport_step_forward();
    assert!((ctl.borrow().store.project.ui.playhead_time - (1500.0 + 1000.0 / 30.0)).abs() < 1e-6);
    window.invoke_transport_step_back();
    assert!((ctl.borrow().store.project.ui.playhead_time - 1500.0).abs() < 1e-6);

    // Stop returns to 0 and pauses (capability-map STOP row).
    window.invoke_transport_play();
    player.borrow_mut().tick(&mut ctl.borrow_mut(), 100.0);
    window.invoke_transport_stop();
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 0.0);
    assert!(!ctl.borrow().store.project.ui.is_playing);
    assert!(!window.get_is_playing());

    // Reaching content end pauses exactly at the boundary.
    window.invoke_transport_play();
    player.borrow_mut().tick(&mut ctl.borrow_mut(), 5000.0);
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 2000.0);
    assert!(!ctl.borrow().store.project.ui.is_playing);

    // Timeline scrub while playing pauses (player-bus SEEK parity).
    window.invoke_transport_play();
    assert!(ctl.borrow().store.project.ui.is_playing);
    window.invoke_seek(50.0); // 50px @ 0.1px/ms, zoom 1 → 500ms
    assert!(!ctl.borrow().store.project.ui.is_playing);
    assert_eq!(ctl.borrow().store.project.ui.playhead_time, 500.0);
    player
        .borrow_mut()
        .sync_from_store(&ctl.borrow().store.project);
    assert_eq!(player.borrow().engine.transport.playhead_ms, 500.0);

    // Real-window raster proof: the monitor frame reaches the actual Slint
    // window tree (software snapshot), not just the Rust-side image property.
    window.show().expect("testing backend show");
    refresh(&window, &app.borrow(), &ctl.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    window.window().request_redraw();
    let snap = window.window().take_snapshot().expect("software snapshot");
    let px = |x: usize, y: usize| {
        let p = snap.as_slice()[y * (snap.width() as usize) + x];
        (p.r as i32, p.g as i32, p.b as i32)
    };
    // Preview panel box (center-x+8 .. center-x+preview-w, content-y+28 ..):
    // red matte at t=500 must rasterize a red-dominant band in the monitor.
    let (cx, cw, cy) = (
        window.get_center_x() as usize,
        window.get_preview_w() as usize,
        window.get_content_y() as usize,
    );
    let (mut red, mut non_black) = (0usize, 0usize);
    for y in (cy + 30)..(cy + 300).min(snap.height() as usize - 1) {
        for x in (cx + 12)..(cx + cw - 12).min(snap.width() as usize - 1) {
            let (r, g, b) = px(x, y);
            if r > 200 && g < 80 && b < 80 {
                red += 1;
            }
            if r > 20 || g > 20 || b > 20 {
                non_black += 1;
            }
        }
    }
    assert!(
        red > 5000,
        "program monitor must rasterize the evaluated red frame (saw {red} red px, {non_black} lit px)"
    );
}
