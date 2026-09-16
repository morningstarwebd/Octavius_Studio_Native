//! N6 headless panel proof: generated-window effects browser/controls →
//! Store (APPLY / UPDATE / TOGGLE / REMOVE_EFFECT) → ner evaluation →
//! monitor. One `#[test]` (headless Slint windows are thread-pinned).

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track, set_selection};
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
use octavius_desktop::{
    apply_effects_panel, bind_effects, bind_player, bind_timeline, push_monitor, refresh,
    MainWindow, PlaybackController, TimelineController,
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

fn mk_matte(id: &str, track: &str, from: f64, to: f64) -> Clip {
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
        details: serde_json::json!({"color": "#808080"}),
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

fn mean_red(project: &octavius_core::model::Project, time_ms: f64) -> u64 {
    let out = render_monitor(project, time_ms, MONITOR_W, MONITOR_H).unwrap();
    let n = out.rgba.len() / 4;
    out.rgba.chunks_exact(4).map(|px| px[0] as u64).sum::<u64>() / n as u64
}

#[test]
fn slint_effects_panel_drives_real_render_chain() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("effects")));
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(mk_track("v1", 0)));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("m", "v1", 0.0, 2000.0),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["m".to_string()]));
    ctl.borrow_mut().store.history = Default::default();
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    bind_effects(&window, &app, &ctl, &player);
    refresh(&window, &app.borrow(), &ctl.borrow());
    apply_effects_panel(&window, &ctl.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());

    // Browser projects the full TS registry with the product gate.
    assert_eq!(window.get_effect_browser().iter().count(), 46);
    let fi_blur = window
        .get_effect_browser()
        .iter()
        .find(|e| e.kind == "fi-blur-fx")
        .expect("fi-blur-fx registered");
    assert!(fi_blur.disabled);
    let brightness = window
        .get_effect_browser()
        .iter()
        .find(|e| e.kind == "brightness")
        .expect("brightness registered");
    assert!(!brightness.disabled);
    assert_eq!(window.get_applied_effects().iter().count(), 0);

    // Disabled kinds are rejected at the panel (TS effects-tab:254).
    window.invoke_effect_apply("fi-blur-fx".into());
    assert_eq!(window.get_applied_effects().iter().count(), 0);
    assert!(ctl.borrow().store.project.clips["m"]
        .applied_effects
        .is_empty());

    // Apply through the real window → engine state + slider projection.
    let plain = mean_red(&ctl.borrow().store.project, 1000.0);
    window.invoke_effect_apply("brightness".into());
    assert_eq!(window.get_applied_effects().iter().count(), 1);
    let row = window.get_applied_effects().iter().next().unwrap();
    assert!(row.enabled);
    let effect_id = row.effect_id.to_string();
    let slider = window
        .get_effect_params()
        .iter()
        .find(|p| p.key == "brightness")
        .expect("brightness slider projected");
    assert_eq!((slider.minimum, slider.maximum), (0.0, 200.0));
    assert_eq!(slider.value, 100.0);

    // Slider → UPDATE_EFFECT → evaluation → observably different monitor.
    window.invoke_effect_param(effect_id.clone().into(), "brightness".into(), 200.0);
    let boosted = mean_red(&ctl.borrow().store.project, 1000.0);
    assert!(boosted > plain + 20);
    let slider2 = window
        .get_effect_params()
        .iter()
        .find(|p| p.key == "brightness")
        .unwrap();
    assert_eq!(slider2.value, 200.0);

    // Slider clamps into the TS control range (panel-level).
    window.invoke_effect_param(effect_id.clone().into(), "brightness".into(), 9999.0);
    let slider3 = window
        .get_effect_params()
        .iter()
        .find(|p| p.key == "brightness")
        .unwrap();
    assert_eq!(slider3.value, 200.0);

    // Toggle off → plain frame; toggle on → effect back.
    window.invoke_effect_toggle(effect_id.clone().into());
    assert!(!window.get_applied_effects().iter().next().unwrap().enabled);
    assert_eq!(mean_red(&ctl.borrow().store.project, 1000.0), plain);
    window.invoke_effect_toggle(effect_id.clone().into());
    assert!(window.get_applied_effects().iter().next().unwrap().enabled);

    // Remove → engine state empty, panel empty.
    window.invoke_effect_remove(effect_id.into());
    assert_eq!(window.get_applied_effects().iter().count(), 0);
    assert_eq!(window.get_effect_params().iter().count(), 0);
    assert_eq!(mean_red(&ctl.borrow().store.project, 1000.0), plain);

    // Real-window raster proof (same thread — Slint window pinning).
    effect_raster_scenario();
}

fn effect_raster_scenario() {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("fx")));
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(mk_track("v1", 0)));
    ctl.borrow_mut().store.dispatch(add_clip(
        mk_matte("m", "v1", 0.0, 2000.0),
        Some("v1".to_string()),
    ));
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["m".to_string()]));
    ctl.borrow_mut().store.history = Default::default();
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    bind_effects(&window, &app, &ctl, &player);
    refresh(&window, &app.borrow(), &ctl.borrow());
    apply_effects_panel(&window, &ctl.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    window.show().expect("testing backend show");

    let grab = |window: &MainWindow| {
        window.window().request_redraw();
        window.window().take_snapshot().expect("snapshot")
    };
    let bright_count = |buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>| {
        let (cx, cw, cy) = (
            window.get_center_x() as usize,
            window.get_preview_w() as usize,
            window.get_content_y() as usize,
        );
        let mut bright = 0usize;
        for y in (cy + 30)..(cy + 300).min(buf.height() as usize - 1) {
            for x in (cx + 12)..(cx + cw - 12).min(buf.width() as usize - 1) {
                let p = buf.as_slice()[y * (buf.width() as usize) + x];
                if p.r > 240 && p.g > 240 && p.b > 240 {
                    bright += 1;
                }
            }
        }
        bright
    };

    // Gray matte (#808080): brightness 200% must push it toward white and
    // this must be visible in the actual window snapshot.
    window.invoke_effect_apply("brightness".into());
    let fx = window.get_applied_effects().iter().next().unwrap();
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    let before_bright = bright_count(&grab(&window));
    assert!(before_bright < 100, "plain gray frame must not be white");
    window.invoke_effect_param(fx.effect_id.clone(), "brightness".into(), 200.0);
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());
    let after_bright = bright_count(&grab(&window));
    assert!(after_bright > before_bright + 5000, "brightness slider must visibly brighten the window monitor: {before_bright} → {after_bright}");
}
