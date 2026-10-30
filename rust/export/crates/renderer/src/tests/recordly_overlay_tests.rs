//! Renderer-side parity tests for the screen-recording overlay.
//!
//! The identity cases (a non-recording clip, a disabled recording, a dissolved
//! layer, an invisible cursor) must not write a single byte; the paint cases pin
//! the numbers the preview's DOM produces. Every expectation is derived from the
//! same authorities the painter uses — `get_cursor_shape`, `click_effect_metrics`
//! and the frame-layout mirror of `recordly/frame.ts` — never from a
//! re-implementation. Fixtures live in `recordly_test_support.rs`.

use super::recordly_test_support::*;
use super::*;
use crate::recordly::{cpu_owns_clip, cpu_owns_frame};
use ner_evaluation::recordly::screen_recording::compose_camera_into_transform;
use ner_evaluation::recordly::{
    click_effect_metrics, get_cursor_shape, idle_camera, ClickEffectStyle, RecordlyCameraFrame,
    RecordlyCursorFrame,
};

// ─── the identity fast path ──────────────────────────────────────────────────
#[test]
fn a_clip_that_is_not_a_recording_is_byte_identical() {
    let canvas = &mut noisy(SIDE);
    let before = canvas.clone();
    paint_recording(canvas, SIDE, &clip_with(None), SIDE, SIDE);
    assert_eq!(
        canvas, &before,
        "recordly: None must not write a single byte"
    );
}

#[test]
fn a_disabled_recording_is_byte_identical() {
    let canvas = &mut noisy(SIDE);
    let before = canvas.clone();
    let mut rec = recording(Some(cursor(None)));
    rec.enabled = false;
    paint_recording(canvas, SIDE, &clip_with(Some(rec)), SIDE, SIDE);
    assert_eq!(canvas, &before, "enabled: false must not write a byte");
}

#[test]
fn a_fully_dissolved_layer_is_byte_identical() {
    let canvas = &mut noisy(SIDE);
    let before = canvas.clone();
    let mut clip = clip_with(Some(recording(Some(cursor(None)))));
    clip.transition_opacity = 0.0;
    paint_recording(canvas, SIDE, &clip, SIDE, SIDE);
    assert_eq!(canvas, &before, "opacity 0 must not write a byte");
}

#[test]
fn an_idle_appearance_with_no_cursor_paints_nothing() {
    // The wallpaper field holds the default `color:#0B0B0F`, which the preview's
    // resolver maps to *no element at all*; with no shadow, no radius and a frame
    // that spans the canvas there is nothing to paint, and the pass must not touch
    // a byte. (With the authored 12 % radius and 0.67 shadow the frame's corner
    // arcs do get a shadow — `the_frame_shadow_lives_outside_the_frame` pins that.)
    let mut rec = recording(None);
    rec.appearance = appearance_with(|a| {
        a.shadow_intensity = 0.0;
        a.border_radius = 0.0;
    });
    let canvas = &mut noisy(SIDE);
    let before = canvas.clone();
    paint_recording(canvas, SIDE, &clip_with(Some(rec)), SIDE, SIDE);
    assert_eq!(canvas, &before, "an idle recording must be inert");
}

#[test]
fn the_backend_gate_moves_only_frames_the_overlay_would_paint() {
    // The GPU executor has no overlay pass, so `pipeline` asks this gate before
    // submitting a frame. It must answer `true` for exactly the clips the CPU
    // pass paints and `false` for the four inert states, or a plain clip silently
    // loses GPU acceleration — or a recording silently loses its cursor.
    let live = clip_with(Some(recording(Some(cursor(None)))));
    assert!(
        cpu_owns_clip(&live),
        "a visible recording needs the CPU pass"
    );

    let mut no_bag = clip_with(Some(recording(Some(cursor(None)))));
    no_bag.recordly = None;
    assert!(
        !cpu_owns_clip(&no_bag),
        "recordly: None keeps the GPU backend"
    );

    let mut disabled = clip_with(Some(recording(Some(cursor(None)))));
    disabled.recordly.as_mut().unwrap().enabled = false;
    assert!(
        !cpu_owns_clip(&disabled),
        "enabled: false paints nothing, so the GPU may keep the frame"
    );

    let mut dissolved = clip_with(Some(recording(Some(cursor(None)))));
    dissolved.transition_opacity = 0.0;
    assert!(!cpu_owns_clip(&dissolved), "opacity 0 paints nothing");

    let mut hidden = clip_with(Some(recording(Some(cursor(None)))));
    hidden.visible = false;
    assert!(
        !cpu_owns_clip(&hidden),
        "`timeline/core.rs` skips invisible clips, so the gate must too"
    );

    // One paintable recording is enough to move the whole frame.
    let mut inert_frame = shape_frame(SIDE, SIDE, [0, 0, 0, 0], 0.0, vec![], 1.0);
    inert_frame.clips = vec![no_bag, disabled, dissolved, hidden];
    assert!(!cpu_owns_frame(&inert_frame));

    let mut live_frame = shape_frame(SIDE, SIDE, [0, 0, 0, 0], 0.0, vec![], 1.0);
    let mut second_hidden = clip_with(Some(recording(Some(cursor(None)))));
    second_hidden.visible = false;
    live_frame.clips = vec![second_hidden, live];
    assert!(cpu_owns_frame(&live_frame));
}

// ─── the artwork ─────────────────────────────────────────────────────────────
#[test]
fn a_fully_covered_pixel_is_exactly_the_shapes_fill() {
    let shape = get_cursor_shape("tahoe", ner_evaluation::recordly::CursorType::Arrow);
    let expected = crate::recordly::color::parse_hex_color(&shape.fill).expect("tahoe fill parses");
    let mut canvas = blank(SIDE);
    paint_recording(
        &mut canvas,
        SIDE,
        &clip_with(Some(recording(Some(cursor(None))))),
        SIDE,
        SIDE,
    );

    // Artwork box (30, 40) sits well inside the arrow polygon and 15+ px from
    // every stroked edge, so this pixel is pure fill.
    let got = pixel(&canvas, SIDE, ORIGIN[0] as i64 + 30, ORIGIN[1] as i64 + 40);
    assert_eq!(got[3], 255, "interior pixel must be fully covered");
    for channel in 0..3 {
        assert!(
            got[channel].abs_diff(expected[channel] as u8) <= 1,
            "fill channel {channel}: got {got:?}, expected {expected:?} (shape fill {})",
            shape.fill
        );
    }
}

#[test]
fn the_layer_alpha_dims_the_whole_overlay() {
    let mut full = blank(SIDE);
    let mut half_clip = clip_with(Some(recording(Some(cursor(None)))));
    paint_recording(&mut full, SIDE, &half_clip, SIDE, SIDE);

    half_clip.compositing.opacity = 0.5;
    let mut half = blank(SIDE);
    paint_recording(&mut half, SIDE, &half_clip, SIDE, SIDE);

    let x = ORIGIN[0] as i64 + 30;
    let y = ORIGIN[1] as i64 + 40;
    assert_eq!(pixel(&full, SIDE, x, y)[3], 255);
    let alpha = pixel(&half, SIDE, x, y)[3];
    assert!(
        (120..=132).contains(&alpha),
        "opacity 0.5 over an empty canvas must halve the coverage, got {alpha}"
    );
    assert_eq!(
        &pixel(&half, SIDE, x, y)[..3],
        &pixel(&full, SIDE, x, y)[..3],
        "source-over of the same colour moves only the alpha"
    );
}

// ─── the click effect ────────────────────────────────────────────────────────
#[test]
fn click_effect_centre_matches_the_preview() {
    // The preview renders `<ClickEffect size={100}>` with `const half = size`, so
    // its circles are centred on artwork-box units (100, 100) — the box's
    // bottom-right corner, NOT its centre (50, 50) and NOT the pointer tip.
    let mut canvas = blank(SIDE);
    paint_recording(
        &mut canvas,
        SIDE,
        &clip_with(Some(recording(Some(cursor(Some(effect(
            ClickEffectStyle::Echo,
            1.0,
        ))))))),
        SIDE,
        SIDE,
    );

    // The arrow artwork only reaches shape units (76, 94), so the row and column
    // through the box corner are clear of it and each of the four axis rays must
    // cross the ring band at exactly `outer_radius` — which pins the centre on
    // both axes. A centroid over the effect pixels would not: the cursor is
    // painted after the effect and hides the ring's upper-left arc, dragging the
    // mean down and right of the true centre.
    let metrics = click_effect_metrics(ClickEffectStyle::Echo, 100.0, 1.0, 1.0, 1.0);
    let expected = (ORIGIN[0] + 100.0, ORIGIN[1] + 100.0);
    let inner_edge = metrics.outer_radius - metrics.stroke_width / 2.0;
    let outer_edge = metrics.outer_radius + metrics.stroke_width / 2.0;
    let beyond_dot = metrics.dot_radius + 10.0;
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        let band: Vec<f64> = (0..120)
            .map(|step| step as f64)
            .filter(|t| *t > beyond_dot && *t < 100.0)
            .filter(|t| {
                let at = pixel(
                    &canvas,
                    SIDE,
                    (expected.0 + dx * t) as i64,
                    (expected.1 + dy * t) as i64,
                );
                at[3] == 255 && at[..3] == EFFECT_RGB[..]
            })
            .collect();
        let (first, last) = (
            *band.first().unwrap_or(&f64::NAN),
            *band.last().unwrap_or(&f64::NAN),
        );
        assert!(
            !band.is_empty(),
            "ray ({dx}, {dy}) found no ring pixel past the dot; the effect is not centred at {expected:?}"
        );
        assert!(
            (first - inner_edge).abs() <= 1.5 && (last - outer_edge).abs() <= 1.5,
            "ray ({dx}, {dy}): band [{first}, {last}] must bracket the ring edges [{inner_edge}, {outer_edge}]"
        );
    }
}

#[test]
fn the_echo_ring_fades_with_progress() {
    let centre = (ORIGIN[0] + 100.0, ORIGIN[1] + 100.0);
    let mut seen = Vec::new();
    for progress in [1.0, 0.5, 0.25] {
        let metrics = click_effect_metrics(ClickEffectStyle::Echo, 100.0, progress, 1.0, 1.0);
        let clip = clip_with(Some(recording(Some(cursor(Some(effect(
            ClickEffectStyle::Echo,
            progress,
        )))))));
        let mut canvas = blank(SIDE);
        paint_recording(&mut canvas, SIDE, &clip, SIDE, SIDE);
        // A pixel on the ring's mid radius, on the +x side: far from every
        // artwork edge, so only the effect can put colour there.
        let sample = pixel(
            &canvas,
            SIDE,
            (centre.0 + metrics.outer_radius) as i64,
            centre.1 as i64,
        );
        assert_eq!(
            &sample[..3],
            &EFFECT_RGB[..],
            "ring pixel must carry the effect colour at progress {progress}"
        );
        let expected = (metrics.alpha * 255.0) as u8;
        assert!(
            sample[3].abs_diff(expected) <= 4,
            "progress {progress}: ring alpha {} should track metrics alpha {expected}",
            sample[3]
        );
        seen.push(sample[3]);
    }
    assert!(
        seen.windows(2).all(|w| w[0] > w[1] && w[1] > 0),
        "ring alpha must fall off strictly with progress: {seen:?}"
    );
}

// ─── placement: the cursor rides the camera the footage rides ────────────────
#[test]
fn a_camera_zoom_carries_the_cursor_with_the_footage() {
    // The evaluation folds the camera into `clip.transform`; the overlay draws
    // through the media affine, so the cursor lands at the zoomed position and
    // NOT at the stage position the camera would put it at on its own.
    let mut clip = clip_with(Some(recording(Some(cursor(None)))));
    let camera = RecordlyCameraFrame {
        transform: ner_evaluation::recordly::CameraTransform {
            scale: 2.0,
            x: 50.0,
            y: 30.0,
        },
        ..idle_camera()
    };
    compose_camera_into_transform(&mut clip.transform, &camera);

    let mut canvas = blank(SIDE);
    paint_recording(&mut canvas, SIDE, &clip, SIDE, SIDE);

    // canvas = 2 * box + (50, 30): the box origin (46, 54) goes to (142, 138).
    let zoomed = (142.0 + 60.0, 138.0 + 80.0); // box (30, 40) at scale 2
    let at = pixel(&canvas, SIDE, zoomed.0 as i64, zoomed.1 as i64);
    assert!(
        at[3] > 200,
        "the cursor must ride the zoomed media affine to {zoomed:?}, got {at:?}"
    );
    let unscaled = pixel(
        &canvas,
        SIDE,
        (ORIGIN[0] + 30.0) as i64,
        (ORIGIN[1] + 40.0) as i64,
    );
    assert_eq!(
        unscaled,
        [0, 0, 0, 0],
        "the overlay must not also paint where the unzoomed box sat"
    );
}

#[test]
fn the_recorded_frame_rect_cuts_the_overlay() {
    // A canvas wider than the footage: the pointer sits on the frame's bottom-right
    // corner, so its box spills past it. The preview's `overflow: hidden` cuts
    // that spill; the renderer must too. With a 0 % radius the rect's four edges
    // are the only cut, so nothing here can come from the corner arcs.
    let size = 400u32;
    let rec = recording(Some(RecordlyCursorFrame {
        cx: 1.0,
        cy: 1.0,
        ..cursor(None)
    }));
    let clip = clip_with(Some(rec));
    let mut canvas = blank(size);
    paint_recording(&mut canvas, size, &clip, SIDE, SIDE);

    let mut painted_inside = 0usize;
    let mut painted_outside = 0usize;
    for y in 0..i64::from(size) {
        for x in 0..i64::from(size) {
            if pixel(&canvas, size, x, y)[3] == 0 {
                continue;
            }
            if x < i64::from(SIDE) && y < i64::from(SIDE) {
                painted_inside += 1;
            } else {
                painted_outside += 1;
            }
        }
    }
    assert!(
        painted_inside > 20,
        "the arrow's tip must paint inside the frame"
    );
    assert_eq!(
        painted_outside, 0,
        "nothing may spill past the recorded frame rect"
    );
}

#[test]
fn the_frame_radius_rounds_that_cut() {
    // The same div carries `borderRadius`, and 50 % of a 300×300 box clamps to
    // the disc of radius 150 about (150, 150). A cursor parked in the corner
    // straddles that disc, so the radius must cut what the rect alone kept and
    // keep only what lies inside it; a cursor whose whole artwork box sits
    // inside the disc must come out identical with or without the rounding.
    let corner = |radius| cursor_at(290.0 / f64::from(SIDE), 10.0 / f64::from(SIDE), radius);
    let centred = |radius| cursor_at(114.0 / f64::from(SIDE), 106.0 / f64::from(SIDE), radius);

    let kept = painted([corner(0.0), corner(50.0)], SIDE);
    assert!(
        kept[0] > 20 && kept[1] > 0 && kept[1] < kept[0],
        "the corner cursor must survive the rect, lose pixels to the radius, and keep some: {kept:?}"
    );

    let untouched = painted([centred(0.0), centred(50.0)], SIDE);
    assert_eq!(
        untouched[0], untouched[1],
        "a box wholly inside the disc may not be cut by the radius"
    );

    let mut canvas = blank(SIDE);
    paint_recording(
        &mut canvas,
        SIDE,
        &clip_with(Some(corner(50.0))),
        SIDE,
        SIDE,
    );
    let beyond = (0..i64::from(SIDE))
        .flat_map(|y| (0..i64::from(SIDE)).map(move |x| (x, y)))
        .filter(|(x, y)| pixel(&canvas, SIDE, *x, *y)[3] != 0)
        .filter(|(x, y)| (*x as f64 + 0.5 - 150.0).hypot(*y as f64 + 0.5 - 150.0) > 150.5)
        .count();
    assert_eq!(
        beyond, 0,
        "every surviving pixel must lie inside the rounded frame"
    );
}
