//! Pure wire-type contract tests.

use super::*;

#[test]
fn a_rect_normalizes_to_the_captured_frame_and_clamps() {
    let rect = CaptureRect {
        x: 100,
        y: 50,
        width: 200,
        height: 100,
    };
    assert_eq!(rect.normalize(100, 50), (0.0, 0.0));
    assert_eq!(rect.normalize(200, 100), (0.5, 0.5));
    assert_eq!(rect.normalize(300, 150), (1.0, 1.0));
    assert_eq!(rect.normalize(0, 0), (0.0, 0.0));
    assert_eq!(rect.normalize(400, 300), (1.0, 1.0));
}

#[test]
fn degenerate_and_oversized_areas_are_rejected() {
    for (width, height) in [(0, 100), (100, 0), (1, 100), (32_768, 100)] {
        let rect = CaptureRect { x: 0, y: 0, width, height };
        assert!(rect.validate().is_err(), "{width}x{height} must be rejected");
    }
    assert!(CaptureRect { x: -200, y: -200, width: 640, height: 480 }.validate().is_ok());
}

#[test]
fn a_window_frame_extending_past_the_screen_is_clipped() {
    let screen = CaptureRect { x: 0, y: 0, width: 1920, height: 1080 };
    let window = CaptureRect { x: 8, y: 0, width: 1934, height: 1094 };
    assert_eq!(
        window.intersect_screen(screen),
        Some(CaptureRect { x: 8, y: 0, width: 1912, height: 1080 })
    );
    // A window fully outside the desktop is not a capturable source.
    assert_eq!(CaptureRect { x: 3000, y: 0, width: 100, height: 100 }.intersect_screen(screen), None);
}

#[test]
fn vertical_format_crops_a_landscape_source_into_a_real_vertical_frame() {
    let source = CaptureRect { x: 0, y: 0, width: 1920, height: 1080 };
    let vertical = source.with_aspect(Some("9:16"));
    assert_eq!(vertical.x, 656);
    assert_eq!(vertical.y, 0);
    assert_eq!(vertical.width, 608);
    assert_eq!(vertical.height, 1080);
    assert_eq!(source.with_aspect(Some("16:9")), source);
    assert_eq!(source.with_aspect(None), source);
}

#[test]
fn fps_falls_back_and_clamps() {
    assert_eq!(clamp_fps(None), DEFAULT_FPS);
    assert_eq!(clamp_fps(Some(f64::NAN)), DEFAULT_FPS);
    assert_eq!(clamp_fps(Some(0.0)), DEFAULT_FPS);
    assert_eq!(clamp_fps(Some(1.0)), MIN_FPS);
    assert_eq!(clamp_fps(Some(60.0)), 60.0);
    assert_eq!(clamp_fps(Some(1000.0)), MAX_FPS);
}

#[test]
fn only_finished_phases_accept_a_new_session() {
    assert!(Phase::Idle.accepts_new_session());
    assert!(Phase::Completed.accepts_new_session());
    assert!(Phase::Cancelled.accepts_new_session());
    assert!(Phase::Failed.accepts_new_session());
    assert!(!Phase::Requesting.accepts_new_session());
    assert!(!Phase::Capturing.accepts_new_session());
    assert!(!Phase::Paused.accepts_new_session());
    assert!(!Phase::Stopping.accepts_new_session());
}
