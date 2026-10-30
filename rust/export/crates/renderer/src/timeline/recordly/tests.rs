//! Numeric pins for the cursor painter — the cases the geometry mirror has to
//! keep. Everything here is derived from the same authorities the painter uses
//! (`get_cursor_shape`, `click_effect_metrics`), never from a re-implementation.
//!
//! Setup used by every test: a 300×300 canvas, a mask covering the whole stage,
//! an idle camera and raster 1, so one artwork box unit is exactly one canvas
//! pixel. That makes the mapped positions hand-checkable:
//!
//! ```text
//! sampled = mask + (cx, cy) * mask_size = (60, 60)
//! origin  = sampled - hotspot * size    = (60 - 14, 60 - 6) = (46, 54)
//! box(p)  = origin + p                  (size = 100, rotation = 0)
//! ```

use super::overlay::paint_cursor;
use super::paint;
use super::raster::parse_hex_color;
use crate::tests::helpers::shape_frame;
use ner_evaluation::recordly::{
    click_effect_metrics, default_click_effect_color, get_cursor_shape, idle_camera,
    CameraGeometry, ClickEffectState, ClickEffectStyle, CursorType, EvaluatedScreenRecording,
    Hotspot, RecordlyCursorFrame,
};

const SIDE: u32 = 300;
/// tahoe `Arrow` hotspot `(14, 6)` normalised — the tip of the pointer.
const ARROW_HOTSPOT: Hotspot = Hotspot { x: 0.14, y: 0.06 };
/// The pointer position these tests sample at, in stage px (identity camera).
const SAMPLED: [f64; 2] = [60.0, 60.0];
/// `origin = SAMPLED - hotspot * size` with `size = 100`.
const ORIGIN: [f64; 2] = [46.0, 54.0];
/// `#2563EB` — `default_click_effect_color()`, spelled once for assertions.
const EFFECT_RGB: [u8; 3] = [37, 99, 235];

fn hypot(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn full_stage_geometry() -> CameraGeometry {
    CameraGeometry {
        stage_width: f64::from(SIDE),
        stage_height: f64::from(SIDE),
        mask_x: 0.0,
        mask_y: 0.0,
        mask_width: f64::from(SIDE),
        mask_height: f64::from(SIDE),
    }
}

/// `SAMPLED` as normalised mask coordinates (the mask is the whole stage).
fn sampled_normalised() -> (f64, f64) {
    let side = f64::from(SIDE);
    (SAMPLED[0] / side, SAMPLED[1] / side)
}

fn cursor(click_effect: Option<ClickEffectState>) -> RecordlyCursorFrame {
    let (cx, cy) = sampled_normalised();
    RecordlyCursorFrame {
        visible: true,
        cx,
        cy,
        scale: 100.0,
        rotation: 0.0,
        cursor_type: CursorType::Arrow,
        hotspot: ARROW_HOTSPOT,
        cursor_style: "tahoe".to_string(),
        click_effect,
    }
}

fn effect(kind: ClickEffectStyle, progress: f64) -> ClickEffectState {
    ClickEffectState {
        kind,
        progress,
        color: default_click_effect_color().to_string(),
        scale: 1.0,
        opacity: 1.0,
    }
}

fn blank() -> Vec<u8> {
    vec![0u8; (SIDE * SIDE * 4) as usize]
}

fn noisy_canvas() -> Vec<u8> {
    (0..(SIDE * SIDE * 4))
        .map(|i| (i as usize % 241) as u8)
        .collect()
}

fn pixel(canvas: &[u8], x: i64, y: i64) -> [u8; 4] {
    let index = ((y * i64::from(SIDE) + x) * 4) as usize;
    [
        canvas[index],
        canvas[index + 1],
        canvas[index + 2],
        canvas[index + 3],
    ]
}

/// Paint on the identity camera, raster 1 — the affine is pinned elsewhere, so
/// these tests hold it fixed to keep every expected pixel arithmetic.
fn paint_identity(canvas: &mut [u8], frame: &RecordlyCursorFrame, alpha: f64) {
    paint_cursor(
        canvas,
        SIDE,
        SIDE,
        frame,
        &full_stage_geometry(),
        &idle_camera(),
        1.0,
        alpha,
    );
}

fn recording(cursor: Option<RecordlyCursorFrame>, enabled: bool) -> EvaluatedScreenRecording {
    EvaluatedScreenRecording {
        camera: idle_camera(),
        cursor,
        geometry: full_stage_geometry(),
        enabled,
        appearance: Default::default(),
    }
}

fn clip_with(recording: EvaluatedScreenRecording) -> ner_evaluation::types::EvaluatedClip {
    let mut frame = shape_frame(SIDE, SIDE, [0, 0, 0, 0], 0.0, vec![], 1.0);
    let mut clip = frame.clips.pop().unwrap();
    clip.recordly = Some(recording);
    clip
}

// ─── identity fast path through the public entry point ───────────────────────
#[test]
fn a_disabled_recording_leaves_every_byte_alone() {
    let mut canvas = noisy_canvas();
    let before = canvas.clone();
    paint(
        &mut canvas,
        SIDE,
        SIDE,
        &clip_with(recording(Some(cursor(None)), false)),
    );
    assert_eq!(
        canvas.as_slice(),
        before.as_slice(),
        "enabled: false must not write a byte"
    );
}

#[test]
fn an_invisible_cursor_leaves_every_byte_alone() {
    let mut canvas = noisy_canvas();
    let before = canvas.clone();
    let hidden = RecordlyCursorFrame {
        visible: false,
        ..cursor(None)
    };
    paint(
        &mut canvas,
        SIDE,
        SIDE,
        &clip_with(recording(Some(hidden), true)),
    );
    assert_eq!(
        canvas.as_slice(),
        before.as_slice(),
        "cursor.visible: false must not write a byte"
    );
}

#[test]
fn a_zero_layer_alpha_writes_nothing() {
    // The call site feeds the painter `compositing.opacity * transition_opacity`,
    // so a fully dissolved clip must be inert rather than half-visible.
    let canvas = &mut noisy_canvas();
    let before = canvas.clone();
    paint_cursor(
        canvas,
        SIDE,
        SIDE,
        &cursor(None),
        &full_stage_geometry(),
        &idle_camera(),
        1.0,
        0.0,
    );
    assert_eq!(canvas, &before, "alpha 0 must not write a byte");
}

// ─── (b) the artwork paints the shape's own fill ─────────────────────────────
#[test]
fn a_fully_covered_pixel_is_exactly_the_shapes_fill() {
    let shape = get_cursor_shape("tahoe", CursorType::Arrow);
    let expected = parse_hex_color(&shape.fill).expect("tahoe fill parses as hex");
    let mut canvas = blank();
    paint_identity(&mut canvas, &cursor(None), 1.0);

    // Artwork box (30, 40) is well inside the arrow polygon (its left edge is at
    // x = 12 and the closing edge crosses y = 40 near x = 55) and 15+ px from
    // every stroked edge, so this pixel is pure fill.
    let got = pixel(&canvas, ORIGIN[0] as i64 + 30, ORIGIN[1] as i64 + 40);
    assert_eq!(got[3], 255, "interior pixel must be fully covered");
    for channel in 0..3 {
        assert!(
            got[channel].abs_diff(expected[channel] as u8) <= 1,
            "fill channel {channel}: got {got:?}, expected {expected:?} (shape fill {})",
            shape.fill
        );
    }
}

// ─── the layer alpha dims the whole overlay ─────────────────────────────────
#[test]
fn layer_alpha_scales_the_coverage() {
    let mut full = blank();
    paint_identity(&mut full, &cursor(None), 1.0);
    let mut half = blank();
    paint_identity(&mut half, &cursor(None), 0.5);

    let x = ORIGIN[0] as i64 + 30;
    let y = ORIGIN[1] as i64 + 40;
    assert_eq!(pixel(&full, x, y)[3], 255);
    let alpha = pixel(&half, x, y)[3];
    assert!(
        (120..=132).contains(&alpha),
        "alpha 0.5 over an empty canvas must halve the coverage, got {alpha}"
    );
    // Same colour, only the alpha moves: source-over of an identical colour.
    assert_eq!(&pixel(&half, x, y)[..3], &pixel(&full, x, y)[..3]);
}

// ─── (d) the click effect fades with progress ────────────────────────────────
#[test]
fn echo_effect_alpha_falls_off_with_progress() {
    // size = 100 with identity camera and raster 1, so box_len = 1 and the
    // effect radii come out of `click_effect_metrics` in canvas px directly.
    let centre = (ORIGIN[0] + 100.0, ORIGIN[1] + 100.0);
    let mut seen = Vec::new();
    for progress in [1.0, 0.5, 0.25] {
        let metrics = click_effect_metrics(ClickEffectStyle::Echo, 100.0, progress, 1.0, 1.0);
        let mut canvas = blank();
        paint_identity(
            &mut canvas,
            &cursor(Some(effect(ClickEffectStyle::Echo, progress))),
            1.0,
        );
        // A pixel on the ring, on the +x side of the centre: 170+ px from every
        // artwork edge, so only the effect can put colour there. The band is
        // 9 px wide and the pixel straddles its mid radius, so its 3×3 coverage
        // samples are all inside → alpha == metrics.alpha exactly.
        let sample = pixel(
            &canvas,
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

#[test]
fn ripple_and_spotlight_paint_and_fade_with_progress() {
    for kind in [ClickEffectStyle::Ripple, ClickEffectStyle::Spotlight] {
        // Peak (not summed) alpha: the spotlight's disc legitimately GROWS as it
        // fades, so a total would say nothing about the fade itself.
        let peak = |canvas: &[u8]| {
            canvas
                .chunks(4)
                .filter(|p| p[3] > 0 && p[..3] == EFFECT_RGB[..])
                .map(|p| u32::from(p[3]))
                .max()
                .unwrap_or(0)
        };
        let mut strong = blank();
        paint_identity(&mut strong, &cursor(Some(effect(kind, 0.95))), 1.0);
        let mut fading = blank();
        paint_identity(&mut fading, &cursor(Some(effect(kind, 0.5))), 1.0);
        let (strong_peak, fading_peak) = (peak(&strong), peak(&fading));
        assert!(
            strong_peak > 0 && fading_peak > 0,
            "{kind:?} must paint effect-coloured pixels at both progress values"
        );
        assert!(
            strong_peak > fading_peak,
            "{kind:?} peak alpha must fall with progress: {strong_peak} vs {fading_peak}"
        );
    }
}

// ─── the preview's click-effect centre, pinned ───────────────────────────────
#[test]
fn click_effect_centre_matches_the_preview() {
    // The preview renders `<ClickEffect size={100}>` with `const half = size`, so
    // its circles are centred on artwork-box units (100, 100) — the box's
    // bottom-right corner, NOT its centre (50, 50) and NOT the pointer tip.
    let mut canvas = blank();
    paint_identity(
        &mut canvas,
        &cursor(Some(effect(ClickEffectStyle::Echo, 1.0))),
        1.0,
    );
    // The artwork alone, so the effect's footprint is exactly the set of pixels
    // that differ. Taking only "pure effect colour" pixels instead would bias the
    // centroid: the arc that crosses the pointer blends into a mixed colour.
    let mut baseline = blank();
    paint_identity(&mut baseline, &cursor(None), 1.0);

    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut count = 0u32;
    for y in 0..i64::from(SIDE) {
        for x in 0..i64::from(SIDE) {
            if pixel(&canvas, x, y) != pixel(&baseline, x, y) {
                sum_x += x as f64;
                sum_y += y as f64;
                count += 1;
            }
        }
    }
    assert!(count > 200, "expected a full ring + dot of effect pixels");
    let centroid = (sum_x / f64::from(count), sum_y / f64::from(count));
    // The ring and the dot are both symmetric about the centre, which sits on a
    // pixel corner, so the rasterised footprint's centroid is the surrounding
    // pixel-centre lattice point: box (100, 100) + 0.5. The pointer's own
    // polygons blend on top of the effect arc near the arrow's bottom-right,
    // which shifts the diff-set centroid by a few pixels; the tolerance below
    // accepts that occlusion but still rejects the two wrong centres, which
    // are 40 and 60 pixels away.
    let expected = (ORIGIN[0] + 100.5, ORIGIN[1] + 100.5);
    let wrong_box_centre = (ORIGIN[0] + 50.5, ORIGIN[1] + 50.5);
    assert!(
        hypot(centroid, expected) < 10.0,
        "effect centroid {centroid:?} must sit near the preview's box (100, 100) = {expected:?}"
    );
    assert!(
        hypot(centroid, wrong_box_centre) > 40.0,
        "the effect must NOT be centred on the artwork box centre {wrong_box_centre:?}"
    );
    assert!(
        hypot(centroid, (SAMPLED[0], SAMPLED[1])) > 60.0,
        "the effect must NOT be centred on the pointer tip {SAMPLED:?}"
    );
    // Occlusion-proof pin, independent of the centroid's blend bias: the echo's
    // solid dot is centred on the same point, so the pixel at box (100, 100) is
    // pure effect colour, while the artwork box's centre stays arrow fill.
    let dot = pixel(
        &canvas,
        ORIGIN[0] as i64 + 100,
        ORIGIN[1] as i64 + 100,
    );
    assert_eq!(
        &dot[..3],
        &EFFECT_RGB[..],
        "the echo dot must land on artwork-box (100, 100), got {dot:?}"
    );
    let box_centre = pixel(&canvas, ORIGIN[0] as i64 + 50, ORIGIN[1] as i64 + 50);
    assert_ne!(
        &box_centre[..3],
        &EFFECT_RGB[..],
        "the effect must not be centred on artwork-box (50, 50), got {box_centre:?}"
    );
}
