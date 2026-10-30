//! Cursor telemetry: interpolation, click decay and the overlay frame.

use crate::recordly::cursor::{
    compute_cursor_sway_rotation, cursor_bounce_scale, evaluate_cursor, get_cursor_viewport_scale,
    get_cursor_visual_state, interpolate_cursor_position, latest_cursor_type,
};
use crate::recordly::settings::CursorSettings;
use crate::recordly::types::{ClickEffectStyle, CursorInteraction, CursorType};

use super::sample;

#[test]
fn telemetry_interpolates_and_wraps() {
    let points = vec![sample(0.0, 0.1, 0.2), sample(1000.0, 0.3, 0.4)];
    let mid = interpolate_cursor_position(&points, 500.0, false).unwrap();
    assert!((mid.cx - 0.2).abs() < 1e-12 && (mid.cy - 0.3).abs() < 1e-12);
    assert_eq!(
        interpolate_cursor_position(&points, -10.0, false)
            .unwrap()
            .cx,
        0.1
    );
    assert_eq!(
        interpolate_cursor_position(&points, 1500.0, false)
            .unwrap()
            .cx,
        0.3
    );
    // Looping folds 1500 back onto 500.
    assert_eq!(
        interpolate_cursor_position(&points, 1500.0, true)
            .unwrap()
            .cx,
        0.2
    );
    assert!(interpolate_cursor_position(&[], 0.0, false).is_none());
}

#[test]
fn click_state_decays_to_idle() {
    let mut clicked = sample(1000.0, 0.5, 0.5);
    clicked.interaction = Some(CursorInteraction::Click);
    clicked.cursor_type = Some(CursorType::Pointer);
    let points = vec![sample(0.0, 0.1, 0.1), clicked, sample(2000.0, 0.9, 0.9)];

    let at_click = get_cursor_visual_state(&points, 1000.0, 350.0, 600.0);
    assert_eq!(at_click.click_bounce_progress, 1.0);
    assert!(
        (cursor_bounce_scale(1.0, 2.0) - 1.0).abs() < 1e-12,
        "sin(0) → no squash yet"
    );
    assert_eq!(at_click.click_progress, 0.0, "effect lags half the bounce");
    assert_eq!(
        at_click.cursor_type,
        CursorType::Arrow,
        "a click is not a shape"
    );

    let after_type = latest_cursor_type(&points, 1000.0);
    assert_eq!(after_type, CursorType::Arrow);
    assert_eq!(latest_cursor_type(&points, 1500.0), CursorType::Arrow);

    let mid_bounce = get_cursor_visual_state(&points, 1175.0, 350.0, 600.0);
    assert!((mid_bounce.click_bounce_progress - 0.5).abs() < 1e-12);
    assert_eq!(mid_bounce.click_progress, 1.0);

    let idle = get_cursor_visual_state(&points, 1360.0, 350.0, 600.0);
    assert_eq!(idle.click_bounce_progress, 0.0);
    let gone = get_cursor_visual_state(&points, 1975.0, 350.0, 600.0);
    assert_eq!(
        gone.click_progress, 0.0,
        "effect must retire after its window"
    );

    let squashing = cursor_bounce_scale(0.5, 2.0);
    assert!(
        (0.72..1.0).contains(&squashing),
        "squashes, but is clamped so the cursor never vanishes"
    );
}

#[test]
fn cursor_viewport_scale_and_sway_are_pure() {
    assert_eq!(get_cursor_viewport_scale(1920.0, 0.0), 1.0);
    assert_eq!(get_cursor_viewport_scale(960.0, 0.0), 0.5);
    assert_eq!(get_cursor_viewport_scale(-500.0, 0.25), 0.25);
    assert_eq!(compute_cursor_sway_rotation(100.0, 0.0, 16.6, 0.0), 0.0);
    assert!(compute_cursor_sway_rotation(100.0, 0.0, 16.6, 0.4) > 0.0);
    assert!(compute_cursor_sway_rotation(0.0, 0.0, 16.6, 0.4) == 0.0);
}

#[test]
fn evaluate_cursor_emits_a_framed_overlay_or_none() {
    let mut click = sample(500.0, 0.4, 0.6);
    click.interaction = Some(CursorInteraction::Click);
    let settings = CursorSettings {
        telemetry: vec![sample(0.0, 0.2, 0.2), click, sample(1000.0, 0.8, 0.8)],
        click_effect: ClickEffectStyle::Ripple,
        ..Default::default()
    };
    let frame = evaluate_cursor(&settings, 700.0, 1920.0, 1920.0).expect("telemetry present");
    assert!(frame.visible);
    assert!(frame.scale >= 8.0);
    assert!(frame.click_effect.is_some(), "inside the effect window");
    let effect = frame.click_effect.as_ref().unwrap();
    assert_eq!(effect.color, "#2563EB");
    assert_eq!(
        evaluate_cursor(&settings, 0.0, 1920.0, 1920.0)
            .unwrap()
            .click_effect,
        None
    );

    let disabled = CursorSettings {
        enabled: false,
        ..settings
    };
    assert!(evaluate_cursor(&disabled, 700.0, 1920.0, 1920.0).is_none());
    assert!(evaluate_cursor(&CursorSettings::default(), 0.0, 1920.0, 1920.0).is_none());
}
