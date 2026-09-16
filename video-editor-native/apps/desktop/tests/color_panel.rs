//! N9 Color workspace generated-window proof.
//!
//! One test only: headless Slint windows are thread-pinned. The Color tab uses
//! the generated source-derived Lumetri control list; changes must move both
//! Store state and monitor pixels/scopes.

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track, set_selection};
use octavius_core::model::{Clip, ClipType, TimeRange, Track, TrackGroup, TrackType};
use octavius_desktop::{
    apply_effects_panel, apply_text_panel, apply_transitions_panel, bind_color, bind_effects,
    bind_player, bind_text, bind_timeline, bind_transitions, push_monitor, refresh,
    PlaybackController, TextUi, TimelineController, TransitionsUi,
};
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

fn video_clip() -> Clip {
    Clip {
        id: "matte".into(),
        clip_type: ClipType::ColorMatte,
        track_id: "v1".into(),
        asset_id: None,
        name: "chart".into(),
        display: TimeRange {
            from: 0.0,
            to: 1000.0,
        },
        trim: TimeRange {
            from: 0.0,
            to: 1000.0,
        },
        transform: Default::default(),
        details: serde_json::json!({"color": "#d07070"}),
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

fn checksum(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(*b as u64))
}

#[test]
fn color_workspace_lumetri_and_scopes_reach_the_monitor() {
    backend();
    let window = TextPanel::build();
    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("n9")));
    let player: Rc<RefCell<PlaybackController>> = Rc::new(RefCell::new(PlaybackController::new()));
    let tui: Rc<RefCell<TransitionsUi>> = Rc::new(RefCell::new(TransitionsUi::new()));
    let ui: Rc<RefCell<TextUi>> = Rc::new(RefCell::new(TextUi::new()));
    ctl.borrow_mut().store.dispatch(add_track(Track {
        id: "v1".into(),
        track_type: TrackType::Video,
        group: TrackGroup::Video,
        name: "V1".into(),
        order: 0,
        locked: false,
        muted: false,
        hidden: false,
        clip_ids: vec![],
        paired_track_id: None,
    }));
    ctl.borrow_mut()
        .store
        .dispatch(add_clip(video_clip(), Some("v1".into())));
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["matte".to_string()]));
    bind_timeline(&window, &app, &ctl);
    bind_player(&window, &app, &ctl, &player);
    bind_effects(&window, &app, &ctl, &player);
    bind_transitions(&window, &app, &ctl, &player, &tui);
    bind_text(&window, &app, &ctl, &player, &ui);
    bind_color(&window, &app, &ctl, &player, &ui);
    refresh(&window, &app.borrow(), &ctl.borrow());
    apply_effects_panel(&window, &ctl.borrow());
    apply_transitions_panel(&window, &ctl.borrow(), &tui.borrow());
    apply_text_panel(&window, &ctl.borrow(), &ui.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());

    window.invoke_right_tab_selected("color".into());
    assert_eq!(window.get_right_tab(), "color");
    assert_eq!(window.get_color_target_id(), "matte");
    assert!(!window.get_has_color_effect());
    assert!(window.get_color_controls().iter().count() >= 30);
    assert!(window.get_color_bool_controls().iter().count() >= 10);
    let before = checksum(
        &octavius_playback::scene::render_monitor(&ctl.borrow().store.project, 500.0, 160, 90)
            .unwrap()
            .rgba,
    );
    assert!(window.get_scope_waveform_peak() > 0.0);
    assert!(window.get_scope_red_total() > 0.0);

    window.invoke_color_number("matte".into(), "basicCorrection.light.exposure".into(), 2.0);
    assert!(window.get_has_color_effect());
    let after = checksum(
        &octavius_playback::scene::render_monitor(&ctl.borrow().store.project, 500.0, 160, 90)
            .unwrap()
            .rgba,
    );
    assert_ne!(before, after, "Lumetri control must change rendered pixels");
    assert!(window.get_scope_waveform_peak() > 0.0);

    window.invoke_color_number(
        "matte".into(),
        "basicCorrection.whiteBalance.saturation".into(),
        0.0,
    );
    let desat = checksum(
        &octavius_playback::scene::render_monitor(&ctl.borrow().store.project, 500.0, 160, 90)
            .unwrap()
            .rgba,
    );
    assert_ne!(after, desat, "saturation control must move pixels");

    window.invoke_color_select_rgb_curve("master".into());
    window.invoke_color_add_point();
    assert_eq!(window.get_color_curve_points().iter().count(), 1);
    window.invoke_color_set_point("64,192".into(), "master".into());
    let p = window.get_color_curve_points().iter().next().unwrap();
    assert_eq!((p.x, p.y), (64.0, 192.0));
    window.invoke_color_remove_point();
    assert_eq!(window.get_color_curve_points().iter().count(), 0);

    window.invoke_color_reset();
    assert!(window.get_color_controls().iter().all(|c| {
        !c.path.contains("exposure")
            || (c.path.ends_with("light.exposure") && (c.value - 0.0).abs() < f32::EPSILON)
    }));
}

struct TextPanel;

impl TextPanel {
    fn build() -> octavius_desktop::MainWindow {
        let window = octavius_desktop::MainWindow::new().expect("MainWindow constructs");
        window
            .window()
            .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
        window
            .window()
            .set_size(slint::LogicalSize::new(1600.0, 900.0));
        window
    }
}
