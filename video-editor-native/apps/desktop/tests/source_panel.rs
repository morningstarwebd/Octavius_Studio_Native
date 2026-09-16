//! N5 headless panel proof: Source Control Panel → `source-*` callbacks →
//! `octavius_app::source_ops` (frame math + insert-to-timeline) → Store →
//! timeline clip. This drives the panel's own callbacks, so it fails if any
//! part of the chain (Slint model projection, binding, engine op) is broken.
//!
//! One `#[test]` (headless Slint windows are thread-pinned).

use octavius_app::app_state::AppState;
use octavius_desktop::{
    apply_source_panel, bind_source, MainWindow, SourceUi, TimelineController,
};
use octavius_core::model::{ClipType, TrackType};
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

#[test]
fn source_panel_scrubs_frames_and_inserts_to_timeline() {
    backend();

    let window = MainWindow::new().expect("MainWindow constructs");
    window
        .window()
        .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    window
        .window()
        .set_size(slint::LogicalSize::new(1600.0, 900.0));

    let app = Rc::new(RefCell::new(AppState::default()));
    let ctl = Rc::new(RefCell::new(TimelineController::new("source")));
    let sui: Rc<RefCell<SourceUi>> = Rc::new(RefCell::new(SourceUi::new()));

    apply_source_panel(&window, &app.borrow(), &ctl.borrow(), &sui.borrow());
    bind_source(&window, &app, &ctl, &sui);

    // Empty state: nothing loaded.
    assert!(!window.get_source_has());
    assert_eq!(window.get_source_total_frames(), 0);

    // Load a 500 ms audio source (15 frames @ 30 fps).
    window.invoke_source_load(
        "file://boom.wav".into(),
        "boom.wav".into(),
        "audio".into(),
        500.0,
        0,
        0,
    );
    assert!(window.get_source_has());
    assert_eq!(window.get_source_name(), slint::SharedString::from("boom.wav"));
    assert_eq!(window.get_source_kind(), slint::SharedString::from("audio"));
    assert_eq!(window.get_source_total_frames(), 15);
    // duration timecode of 15 frames = 00:00:00:15.
    assert_eq!(
        window.get_source_duration_tc(),
        slint::SharedString::from("00:00:00:15")
    );
    assert_eq!(window.get_source_current_frame(), 0);
    assert_eq!(
        window.get_source_current_tc(),
        slint::SharedString::from("00:00:00:00")
    );
    // Selecting the panel via interaction.
    assert_eq!(
        window.get_selected_panel(),
        slint::SharedString::from("source")
    );

    // Frame markers projected: total 15 → interval = max(1, floor(15/20)) = 1.
    let marks = window.get_source_markers();
    assert_eq!(marks.iter().count(), 16); // 0..=15 inclusive
    assert!(marks.row_data(0).unwrap().second); // frame 0 is a second tick
    // 15 frames < 1 s, so the final marker (frame 15) is NOT a whole-second tick.
    assert!(!marks.row_data(15).unwrap().second);

    // Step forward twice → frame 2, current timecode 00:00:00:02.
    window.invoke_source_step(1);
    window.invoke_source_step(1);
    assert_eq!(window.get_source_current_frame(), 2);
    assert_eq!(
        window.get_source_current_tc(),
        slint::SharedString::from("00:00:00:02")
    );

    // Set In at frame 2, then step to frame 5 and Set Out.
    window.invoke_source_set_in();
    assert_eq!(
        window.get_source_in_tc(),
        slint::SharedString::from("00:00:00:02")
    );
    window.invoke_source_step(1);
    window.invoke_source_step(1);
    window.invoke_source_step(1); // frame 5
    window.invoke_source_set_out();
    assert_eq!(
        window.get_source_out_tc(),
        slint::SharedString::from("00:00:00:05")
    );

    // Insert (audio) with In/Out → a real clip on the cold-open A1 track.
    window.invoke_source_insert("audio".into());
    {
        let ctl_ref = ctl.borrow();
        let audio_clips: Vec<_> = ctl_ref
            .store
            .project
            .clips
            .values()
            .filter(|c| c.clip_type == ClipType::Audio)
            .collect();
        assert_eq!(audio_clips.len(), 1, "one audio clip inserted");
        let clip = audio_clips[0];
        // inSec = 2/30 ≈ 0.0667 s; outSec = 5/30 ≈ 0.1667 s → 100 ms duration.
        // display starts at 0 (A1 empty), trim = [inSec*1000, inSec*1000 + 100].
        assert!((clip.display.from - 0.0).abs() < 1e-6, "starts at 0");
        assert!((clip.display.to - 100.0).abs() < 1e-6, "display 0..100ms");
        assert!((clip.trim.from - (2000.0 / 30.0)).abs() < 1e-6, "trim from = inSec*1000");
        assert!(
            (clip.trim.to - (2000.0 / 30.0 + 100.0)).abs() < 1e-6,
            "trim to = inSec*1000 + 100"
        );
        assert_eq!(clip.insertion_in, Some(2000.0 / 30.0));
        // insertion_out == outSec*1000 == (inSec*1000 + 100ms region); f64 associativity
        // differs by ~3e-14 from the `inSec*1000 + 100` form, so compare with epsilon.
        assert!(clip
            .insertion_out
            .map_or(false, |v| (v - (2000.0 / 30.0 + 100.0)).abs() < 1e-6));
        // The inserted window must span exactly the 3-frame (100 ms) In→Out selection.
        assert!(clip
            .insertion_out
            .zip(clip.insertion_in)
            .map_or(false, |(o, i)| (o - i - 100.0).abs() < 1e-6));

        // The clip landed on an audio track.
        let track = ctl_ref.store.project.tracks[&clip.track_id].clone();
        assert_eq!(track.track_type, TrackType::Audio);
    }

    // Clear the source resets the panel.
    window.invoke_source_clear();
    assert!(!window.get_source_has());
    assert_eq!(window.get_source_total_frames(), 0);

    // No-source insert is a no-op (no extra clip, no panic).
    let before = ctl.borrow().store.project.clips.len();
    window.invoke_source_insert("video".into());
    assert_eq!(ctl.borrow().store.project.clips.len(), before);

    // Toggle play on, then off — the timer path must not panic.
    window.invoke_source_load(
        "file://c.mp4".into(),
        "c.mp4".into(),
        "video".into(),
        1000.0,
        1920,
        1080,
    );
    window.invoke_source_toggle_play();
    assert!(window.get_source_playing());
    window.invoke_source_toggle_play();
    assert!(!window.get_source_playing());
}
