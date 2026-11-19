//! Pure-logic tests for the capture session: the transition table, click
//! classification, and the paused-span clock. None of these need an encoder,
//! an OS source, or a display.

use std::time::Duration;

use super::platform::Buttons;
use super::session::{classify_buttons, diagnostics_text, next_phase, CaptureClock, SessionEvent};
use super::types::{Phase, RecordingDiagnostics};

fn valid(phase: Phase, event: SessionEvent) -> Option<Phase> {
    next_phase(phase, event)
}

#[test]
fn the_lifecycle_only_moves_along_the_declared_edges() {
    use Phase::*;
    use SessionEvent::*;
    assert_eq!(valid(Idle, Begin), Some(Requesting));
    assert_eq!(valid(Requesting, Started), Some(Capturing));
    assert_eq!(valid(Requesting, Fail), Some(Failed));
    assert_eq!(valid(Requesting, Cancel), Some(Cancelled));
    assert_eq!(valid(Capturing, Pause), Some(Paused));
    assert_eq!(valid(Capturing, Stop), Some(Stopping));
    assert_eq!(valid(Paused, Resume), Some(Capturing));
    assert_eq!(valid(Paused, Stop), Some(Stopping));
    assert_eq!(valid(Stopping, Complete), Some(Completed));
    assert_eq!(valid(Stopping, Fail), Some(Failed));
    assert_eq!(valid(Capturing, Fail), Some(Failed));
    assert_eq!(valid(Paused, Fail), Some(Failed));
    assert_eq!(valid(Idle, Cancel), Some(Idle));
    assert_eq!(valid(Completed, Cancel), Some(Cancelled));
}

#[test]
fn a_finished_take_must_be_reset_to_idle_before_begin() {
    use Phase::*;
    use SessionEvent::*;
    // `start()` clears the previous take and resets the runtime to Idle first;
    // the table intentionally refuses Begin straight from a finished phase.
    assert_eq!(valid(Completed, Begin), None);
    assert_eq!(valid(Cancelled, Begin), None);
    assert_eq!(valid(Failed, Begin), None);
    assert_eq!(valid(Idle, Begin), Some(Requesting));
}

#[test]
fn illegal_moves_are_rejected_instead_of_guessed() {
    use Phase::*;
    use SessionEvent::*;
    // Start while already capturing / paused / stopping.
    assert_eq!(valid(Capturing, Begin), None);
    assert_eq!(valid(Paused, Begin), None);
    assert_eq!(valid(Stopping, Begin), None);
    // Stop or pause before the encoder started.
    assert_eq!(valid(Idle, Stop), None);
    assert_eq!(valid(Requesting, Stop), None);
    assert_eq!(valid(Idle, Pause), None);
    // Resume without a pause, pause twice via the table (the command layer
    // makes a repeated pause a no-op before reaching here).
    assert_eq!(valid(Capturing, Resume), None);
    assert_eq!(valid(Paused, Pause), None);
    // Stop while stopping is not a second stop.
    assert_eq!(valid(Stopping, Stop), None);
    assert_eq!(valid(Completed, Stop), None);
}

#[test]
fn a_first_press_is_a_click_and_a_quick_second_press_is_a_double_click() {
    let mut previous = Buttons::default();
    let mut last_left = None;

    let press = Buttons {
        left: true,
        ..Buttons::default()
    };
    assert_eq!(
        classify_buttons(&mut previous, press, 1000.0, &mut last_left),
        Some("click")
    );
    assert_eq!(last_left, Some(1000.0));

    // Release, then press again inside the double-click window.
    let release = Buttons::default();
    assert_eq!(
        classify_buttons(&mut previous, release, 1100.0, &mut last_left),
        None
    );
    assert_eq!(
        classify_buttons(&mut previous, press, 1200.0, &mut last_left),
        Some("double-click")
    );
    // A triple press starts a fresh click rather than a second double-click.
    assert_eq!(last_left, None);
    classify_buttons(&mut previous, release, 1300.0, &mut last_left);
    assert_eq!(
        classify_buttons(&mut previous, press, 1400.0, &mut last_left),
        Some("click")
    );
}

#[test]
fn a_slow_second_press_is_two_separate_clicks() {
    let mut previous = Buttons::default();
    let mut last_left = None;
    let press = Buttons {
        left: true,
        ..Buttons::default()
    };
    classify_buttons(&mut previous, press, 0.0, &mut last_left);
    classify_buttons(&mut previous, Buttons::default(), 100.0, &mut last_left);
    assert_eq!(
        classify_buttons(&mut previous, press, 900.0, &mut last_left),
        Some("click")
    );
}

#[test]
fn right_and_middle_presses_keep_their_own_names() {
    let mut previous = Buttons::default();
    let mut last_left = None;
    assert_eq!(
        classify_buttons(
            &mut previous,
            Buttons {
                right: true,
                ..Buttons::default()
            },
            10.0,
            &mut last_left
        ),
        Some("right-click")
    );
    let release = Buttons::default();
    classify_buttons(&mut previous, release, 20.0, &mut last_left);
    assert_eq!(
        classify_buttons(
            &mut previous,
            Buttons {
                middle: true,
                ..Buttons::default()
            },
            30.0,
            &mut last_left
        ),
        Some("middle-click")
    );
}

#[test]
fn a_held_button_does_not_emit_repeated_clicks() {
    let mut previous = Buttons::default();
    let mut last_left = None;
    let press = Buttons {
        left: true,
        ..Buttons::default()
    };
    assert_eq!(
        classify_buttons(&mut previous, press, 0.0, &mut last_left),
        Some("click")
    );
    assert_eq!(classify_buttons(&mut previous, press, 16.0, &mut last_left), None);
    assert_eq!(classify_buttons(&mut previous, press, 32.0, &mut last_left), None);
}

#[test]
fn the_clock_reports_each_paused_span() {
    let clock = CaptureClock::new();
    std::thread::sleep(Duration::from_millis(15));
    clock.pause();
    std::thread::sleep(Duration::from_millis(30));
    clock.resume();
    clock.close_pause();

    let intervals = clock.intervals();
    assert_eq!(intervals.len(), 1, "one pause, one interval: {intervals:?}");
    let span = intervals[0];
    assert!(
        (10.0..20.0).contains(&span.start_ms),
        "the span starts where the pause did: {span:?}"
    );
    assert!(
        (35.0..70.0).contains(&span.end_ms),
        "the span ends where the resume did: {span:?}"
    );
    assert!(span.end_ms >= span.start_ms);
    assert!(
        clock.intervals().len() == 1,
        "closing an open pause twice records nothing extra"
    );
}

#[test]
fn the_clock_excludes_paused_spans() {
    let clock = CaptureClock::new();
    let before_pause = clock.elapsed();
    clock.pause();
    std::thread::sleep(Duration::from_millis(80));
    let while_paused = clock.elapsed();
    clock.resume();
    std::thread::sleep(Duration::from_millis(20));
    let after_resume = clock.elapsed();

    // While paused the media clock does not advance.
    assert!(
        while_paused.as_millis() + 5 >= before_pause.as_millis(),
        "paused clock went backwards"
    );
    assert!(
        while_paused.as_millis() < before_pause.as_millis() + 50,
        "paused clock advanced during the pause"
    );
    // After resume it advances again, but without the 80 ms pause.
    let advanced = after_resume.saturating_sub(while_paused);
    assert!(
        advanced >= Duration::from_millis(10) && advanced < Duration::from_millis(70),
        "unexpected advance after resume: {advanced:?}"
    );
}

#[test]
fn the_diagnostics_report_names_the_session_and_its_log() {
    let diagnostics = RecordingDiagnostics {
        session_id: Some("session-1".to_string()),
        state: "failed".to_string(),
        error: Some("ffmpeg exited with status 1".to_string()),
        output_path: None,
        log_path: Some("C:/temp/octavius-recordings/diagnostics/session-1.log".to_string()),
        log: "gdigrab: cannot open desktop".to_string(),
        warnings: vec!["window closed".to_string()],
        platform: "windows".to_string(),
    };
    let text = diagnostics_text(&diagnostics);
    assert!(text.contains("session: session-1"));
    assert!(text.contains("state: failed"));
    assert!(text.contains("error: ffmpeg exited with status 1"));
    assert!(text.contains("output: none"));
    assert!(text.contains("  - window closed"));
    assert!(text.contains("gdigrab: cannot open desktop"));
    // A report with nothing to say still says so, rather than ending mid-line.
    let empty = diagnostics_text(&RecordingDiagnostics {
        session_id: None,
        state: "idle".to_string(),
        error: None,
        output_path: None,
        log_path: None,
        log: String::new(),
        warnings: Vec::new(),
        platform: "windows".to_string(),
    });
    assert!(empty.contains("session: none"));
    assert!(empty.contains("warnings:\n  none"));
    assert!(empty.contains("ffmpeg log:\n  (empty)"));
}
