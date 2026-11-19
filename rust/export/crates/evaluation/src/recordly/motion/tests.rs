//! Behaviour tests for native motion generation.

use super::*;

fn click(time_ms: f64, cx: f64, cy: f64) -> TelemetryPoint {
    TelemetryPoint {
        time_ms,
        cx,
        cy,
        pressure: None,
        interaction: Some(CursorInteraction::Click),
        cursor_type: None,
    }
}

#[test]
fn no_clicks_produces_no_tracks() {
    let result = generate_motion(&[], 10_000.0, 1920, 1080, None, MotionPresetId::Balanced);
    assert!(result.tracks.is_empty());
}

#[test]
fn one_click_produces_four_editable_tracks() {
    let result = generate_motion(
        &[click(2000.0, 0.25, 0.75)],
        10_000.0,
        1920,
        1080,
        None,
        MotionPresetId::Balanced,
    );
    assert_eq!(result.tracks.len(), 4);
    assert_eq!(result.tracks[0].property, "scaleX");
    let keys = &result.tracks[0].keyframes;
    assert_eq!(keys.len(), 4);
    assert!(keys.iter().all(|key| key.source == "tracking"));
    assert!(keys.windows(2).all(|pair| pair[0].time_ms < pair[1].time_ms));
    assert!(keys.iter().all(|key| key.time_ms <= 10_000.0));
    assert_eq!(keys[1].value, 180.0);
    assert_eq!(keys[3].value, 100.0);
}

#[test]
fn nearby_clicks_chain_into_a_pan() {
    let result = generate_motion(
        &[click(2000.0, 0.2, 0.5), click(3300.0, 0.8, 0.5)],
        8000.0,
        1920,
        1080,
        None,
        MotionPresetId::Bold,
    );
    let keys = &result.tracks[0].keyframes;
    assert!(keys.len() > 4, "chained clicks add pan keys");
    assert!(keys.iter().filter(|key| key.value == 240.0).count() >= 3);
    let x = &result.tracks[2].keyframes;
    assert!(x.iter().any(|key| key.value < 0.0) && x.iter().any(|key| key.value > 0.0));
}

#[test]
fn presets_change_the_zoom_amount() {
    for (preset, scale) in [
        (MotionPresetId::Subtle, 140.0),
        (MotionPresetId::Balanced, 180.0),
        (MotionPresetId::Bold, 240.0),
    ] {
        let result = generate_motion(
            &[click(1000.0, 0.5, 0.5)],
            4000.0,
            1920,
            1080,
            None,
            preset,
        );
        assert_eq!(result.tracks[0].keyframes[1].value, scale);
    }
}

#[test]
fn many_chained_clicks_keep_keyframe_ids_unique() {
    let telemetry: Vec<_> = (0..10)
        .map(|index| click(1000.0 + index as f64 * 1200.0, 0.1 + index as f64 * 0.08, 0.5))
        .collect();
    let result = generate_motion(&telemetry, 30_000.0, 1920, 1080, None, MotionPresetId::Balanced);
    for track in &result.tracks {
        let mut ids: Vec<_> = track.keyframes.iter().map(|key| key.id.as_str()).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "keyframe ids must be unique");
    }
}

#[test]
fn times_are_never_duplicated_or_out_of_range() {
    let telemetry: Vec<_> = (0..20)
        .map(|index| click(index as f64 * 5.0, 0.5, 0.5))
        .collect();
    let result = generate_motion(&telemetry, 100.0, 1920, 1080, None, MotionPresetId::Balanced);
    for track in &result.tracks {
        assert!(track.keyframes.windows(2).all(|pair| pair[0].time_ms < pair[1].time_ms));
        assert!(track.keyframes.iter().all(|key| key.time_ms <= 100.0));
    }
}
