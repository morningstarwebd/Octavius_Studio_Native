//! N10 audio panel — real meters + waveform peaks via the runtime mixer.
//!
//! Headless `MainWindow` over the software testing backend: load one audio
//! clip with a real WAV fixture, mix through the runtime `ner-audio` path,
//! project meters/waveform into the Slint panel, then drive mute / volume /
//! fade controls through the panel and assert both engine state and panel
//! projection move together.

use octavius_app::app_state::AppState;
use octavius_core::commands::{add_clip, add_track, set_selection};
use octavius_core::model::{
    ClipType, TimeRange as SrcTimeRange, TrackGroup, TrackType, Transform as SrcTransform,
};
use octavius_desktop::{
    apply_text_panel, bind_audio, bind_timeline, push_monitor, set_audio_meter, MainWindow,
    PlaybackController, TextUi, TimelineController,
};
use octavius_playback::audio_chain::{
    meter_window, render_project_audio, synthesize_sine, temp_assets, waveform_peaks, write_wav,
};
use serde_json::json;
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

fn build_window_with_audio_clip() -> (MainWindow, Rc<RefCell<TimelineController>>) {
    backend();
    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));
    let ctl = Rc::new(RefCell::new(TimelineController::new("n10-panel")));
    ctl.borrow_mut()
        .store
        .dispatch(add_track(octavius_core::model::Track {
            id: "a1".into(),
            track_type: TrackType::Audio,
            group: TrackGroup::Audio,
            name: "A1".into(),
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
            clip_type: ClipType::Audio,
            track_id: "a1".into(),
            asset_id: None,
            name: "c1".into(),
            display: SrcTimeRange {
                from: 0.0,
                to: 250.0,
            },
            trim: SrcTimeRange {
                from: 0.0,
                to: 250.0,
            },
            transform: SrcTransform::default(),
            details: json!({"src": "beep.wav", "volume": 100, "fadeInMs": 0, "fadeOutMs": 0}),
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
            source_duration: Some(250.0),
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
fn audio_panel_real_meters_drive_panel_projection_and_control_round_trip() {
    let assets = temp_assets("panel");
    let wav = assets.join("beep.wav");
    let sfx = synthesize_sine(250.0, 48_000, 440.0, 880.0, 0.5);
    write_wav(&wav, &sfx, 48_000, 2).unwrap();

    let (window, ctl) = build_window_with_audio_clip();
    let app = Rc::new(RefCell::new(AppState::default()));
    let player = Rc::new(RefCell::new(PlaybackController::new()));
    let ui = Rc::new(RefCell::new(TextUi::new()));

    bind_timeline(&window, &app, &ctl);
    bind_audio(&window, &app, &ctl, &player, &ui);

    // Real mixer run from the project
    let project = ctl.borrow().store.project.clone();
    let mixed = render_project_audio(&project, &assets).expect("mix");
    let meter = meter_window(&mixed);
    let peaks = waveform_peaks(&mixed, 48);
    assert!(meter.peak_l > 0.3, "expected audible L; got {:?}", meter);
    set_audio_meter(&window, meter, peaks.clone());

    // Apply text panel so audio_state is projected (text panel calls audio).
    apply_text_panel(&window, &ctl.borrow(), &ui.borrow());
    push_monitor(&window, &ctl.borrow().store.project, &player.borrow());

    assert!(
        window.get_has_audio_target(),
        "panel should target the audio clip"
    );
    assert_eq!(
        window.get_audio_target_id(),
        slint::SharedString::from("c1")
    );
    assert_eq!(window.get_audio_volume(), 100.0);
    assert_eq!(window.get_audio_fade_in_ms(), 0.0);
    assert_eq!(window.get_audio_fade_out_ms(), 0.0);

    assert!(
        window.get_meter_peak_l() > 0.3,
        "panel L peak must track real mixer: {:?}",
        window.get_meter_peak_l()
    );
    assert!(
        window.get_meter_peak_r() > 0.3,
        "panel R peak must track real mixer: {:?}",
        window.get_meter_peak_r()
    );
    let wave_model = window.get_audio_waveform_peaks();
    let mut max_peak = 0.0f32;
    for v in wave_model.iter() {
        max_peak = max_peak.max(v);
    }
    assert!(
        max_peak > 0.0,
        "panel waveform empty: row_count={}",
        wave_model.row_count()
    );

    // Round-trip the panel controls.
    window.invoke_audio_volume_changed("c1".into(), 75.0);
    apply_text_panel(&window, &ctl.borrow(), &ui.borrow());
    assert_eq!(window.get_audio_volume(), 75.0);
    assert_eq!(
        ctl.borrow().store.project.clips.get("c1").unwrap().details["volume"]
            .as_f64()
            .unwrap(),
        75.0
    );

    window.invoke_audio_fade_in_changed("c1".into(), 80.0);
    window.invoke_audio_fade_out_changed("c1".into(), 120.0);
    apply_text_panel(&window, &ctl.borrow(), &ui.borrow());
    assert_eq!(window.get_audio_fade_in_ms(), 80.0);
    assert_eq!(window.get_audio_fade_out_ms(), 120.0);

    window.invoke_audio_mute_toggled("c1".into());
    assert!(
        ctl.borrow().store.project.tracks.get("a1").unwrap().muted,
        "mute toggle must flip the track muted flag"
    );
}
