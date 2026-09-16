//! N11 keyframe lane end-to-end proof.
//!
//! Loads a `MainWindow` over Slint's `TestingBackend`, drives `apply_keyframe_panel`
//! + the `keyframe-add`/`keyframe-clear` Slint callbacks, and asserts both
//! engine state (keyframe count + sorted keyframes) and panel projection
//! (`has_keyframe_target`, `keyframe-clip-id`, `keyframe-stops`).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Once;

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track, set_selection};
use octavius_core::model::{
    ClipType, TimeRange as SrcTimeRange, TrackGroup, TrackType, Transform as SrcTransform,
};
use octavius_desktop::{
    apply_keyframe_panel, bind_keyframe, bind_timeline, MainWindow, PlaybackController, TextUi,
    TimelineController,
};
use serde_json::json;
use slint::{ComponentHandle, Model};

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

fn boot_window_with_selected_clip() -> (MainWindow, Rc<RefCell<TimelineController>>) {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let ctl = Rc::new(RefCell::new(TimelineController::new("n11-panel")));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(octavius_core::model::Track {
            id: "v1".into(),
            track_type: TrackType::Video,
            group: TrackGroup::Video,
            name: "V1".into(),
            order: 0,
            locked: false,
            muted: false,
            hidden: false,
            clip_ids: vec!["c1".into()],
            paired_track_id: None,
        }));
    ctl.borrow_mut().store.dispatch(add_clip(
        octavius_core::model::Clip {
            id: "c1".into(),
            clip_type: ClipType::ColorMatte,
            track_id: "v1".into(),
            asset_id: None,
            name: "c1".into(),
            display: SrcTimeRange {
                from: 0.0,
                to: 1000.0,
            },
            trim: SrcTimeRange {
                from: 0.0,
                to: 1000.0,
            },
            transform: SrcTransform::default(),
            details: json!({"color": "#ff0000"}),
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
        },
        None,
    ));
    ctl.borrow_mut()
        .store
        .dispatch(set_selection(vec!["c1".into()]));
    (window, ctl)
}

#[test]
fn keyframe_lane_panel_round_trip_through_add_and_clear() {
    let (window, ctl) = boot_window_with_selected_clip();
    let app = Rc::new(RefCell::new(AppState::default()));
    let player = Rc::new(RefCell::new(PlaybackController::new()));
    let ui = Rc::new(RefCell::new(TextUi::new()));

    bind_timeline(&window, &app, &ctl);
    bind_keyframe(&window, &app, &ctl, &player, &ui);

    apply_keyframe_panel(&window, &ctl.borrow(), "opacity");
    assert!(window.get_has_keyframe_target());
    assert_eq!(
        window.get_keyframe_clip_id(),
        slint::SharedString::from("c1")
    );
    assert_eq!(window.get_keyframe_count(), 0);
    assert_eq!(window.get_keyframe_stops().iter().count(), 0);

    window.invoke_keyframe_add("c1".into(), "opacity".into(), 250.0);
    apply_keyframe_panel(&window, &ctl.borrow(), "opacity");
    assert_eq!(window.get_keyframe_count(), 1, "one keyframe after add");
    let kf_model = window.get_keyframe_stops();
    assert_eq!(kf_model.iter().count(), 1);
    let first = kf_model.iter().next().expect("one stop");
    assert!((first.time - 250.0).abs() < 1e-3);

    window.invoke_keyframe_add("c1".into(), "opacity".into(), 750.0);
    apply_keyframe_panel(&window, &ctl.borrow(), "opacity");
    assert_eq!(window.get_keyframe_count(), 2);
    let kf_model = window.get_keyframe_stops();
    // Two stops, ordered by time.
    let stops: Vec<_> = kf_model.iter().collect();
    assert_eq!(stops.len(), 2);
    assert!((stops[0].time - 250.0).abs() < 1e-3);
    assert!((stops[1].time - 750.0).abs() < 1e-3);

    window.invoke_keyframe_clear("c1".into(), "opacity".into());
    apply_keyframe_panel(&window, &ctl.borrow(), "opacity");
    assert_eq!(window.get_keyframe_count(), 0);
}
