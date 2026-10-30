//! Parity tests for the recording's padded/cropped `content` map: the preview
//! applies it in a stage-sized content div between the camera and the footage
//! (`screen-recording-layer.tsx`), so export must place the footage inside the
//! frame rect instead of painting it at the full layout box.

use super::recordly_test_support::*;
use super::*;
use ner_evaluation::recordly::CropRegion;

/// A horizontal ramp in red, so a sampled coordinate is readable back off the
/// canvas (`r ≈ sx`).
fn horizontal_ramp(size: u32) -> Vec<u8> {
    let mut src = Vec::with_capacity((size * size * 4) as usize);
    for _y in 0..size {
        for x in 0..size {
            src.extend_from_slice(&[(x % 256) as u8, 0, 0, 255]);
        }
    }
    src
}

fn composite(canvas: &mut [u8], size: u32, clip: &EvaluatedClip, src: &[u8]) {
    let renderer = TimelineRenderer::new(size, size);
    renderer
        .composite_clip(
            canvas,
            src,
            size,
            size,
            clip,
            0,
            false,
            &mut CompositeDetail::default(),
        )
        .unwrap();
}

fn red_at(canvas: &[u8], size: u32, x: i64, y: i64) -> u8 {
    pixel(canvas, size, x, y)[0]
}

#[test]
fn the_content_fold_matches_the_frame_layout() {
    use crate::recordly::layout::content_fold;

    // Padding shrinks the stage box by the fit factor and moves it to the mask.
    let mut padded = recording(None);
    padded.geometry = padded_stage();
    let fold = content_fold(&padded, SIDE, SIDE).expect("padded frame moves the footage");
    assert!((fold.scale - 2.0 / 3.0).abs() < 1e-12, "{fold:?}");
    assert!((fold.translate_x - 50.0).abs() < 1e-12, "{fold:?}");
    assert!((fold.translate_y - 50.0).abs() < 1e-12, "{fold:?}");

    // A centred half crop scales 2x around the crop origin.
    let mut cropped = recording(None);
    cropped.geometry = full_stage_1920();
    cropped.appearance.crop_region = CropRegion {
        x: 0.25,
        y: 0.25,
        width: 0.5,
        height: 0.5,
    };
    let fold = content_fold(&cropped, 1920, 1080).expect("a crop moves the footage");
    assert!((fold.scale - 2.0).abs() < 1e-12, "{fold:?}");
    assert!((fold.translate_x + 960.0).abs() < 1e-9, "{fold:?}");
    assert!((fold.translate_y + 540.0).abs() < 1e-9, "{fold:?}");

    // The ordinary full-stage, full-crop recording is the identity map.
    assert!(content_fold(&recording(None), SIDE, SIDE).is_none());
}

#[test]
fn a_padded_recording_shrinks_its_footage_into_the_frame() {
    let mut rec = recording(None);
    rec.geometry = padded_stage();
    let clip = clip_with(Some(rec));
    let src = horizontal_ramp(SIDE);
    let mut canvas = blank(SIDE);
    composite(&mut canvas, SIDE, &clip, &src);

    assert_eq!(
        pixel(&canvas, SIDE, 10, 150)[3],
        0,
        "the padding band stays transparent (no wallpaper, no shadow)"
    );
    assert_eq!(
        pixel(&canvas, SIDE, 250, 150)[3],
        0,
        "the footage ends where the 50 px padded frame ends"
    );

    let centre = red_at(&canvas, SIDE, 150, 150);
    assert!(
        (148..=153).contains(&centre),
        "stage 150 maps to footage 150, got {centre}"
    );
    let shrunk = red_at(&canvas, SIDE, 60, 150);
    assert!(
        (10..=22).contains(&shrunk),
        "the 2/3 fold makes canvas 60 sample footage ~16, got {shrunk}"
    );
}

#[test]
fn a_cropped_recording_scales_the_kept_rect_across_the_frame() {
    let mut rec = recording(None);
    rec.geometry = full_stage();
    rec.appearance.crop_region = CropRegion {
        x: 0.25,
        y: 0.25,
        width: 0.5,
        height: 0.5,
    };
    let clip = clip_with(Some(rec));
    let src = horizontal_ramp(SIDE);
    let mut canvas = blank(SIDE);
    composite(&mut canvas, SIDE, &clip, &src);

    // Without the fold the crop test would reject these corners (they lie
    // outside the kept 75..225 rect), leaving the canvas transparent.
    let left = red_at(&canvas, SIDE, 5, 5);
    let right = red_at(&canvas, SIDE, 295, 295);
    assert_eq!(
        pixel(&canvas, SIDE, 5, 5)[3],
        255,
        "the crop fills the frame"
    );
    assert!(
        (70..=85).contains(&left),
        "canvas 5 samples footage ~78 after the 2x crop, got {left}"
    );
    assert!(
        (215..=230).contains(&right),
        "canvas 295 samples footage ~223 after the 2x crop, got {right}"
    );
}

#[test]
fn an_identity_frame_keeps_the_composite_byte_identical() {
    let src = noisy(SIDE);
    let plain = clip_with(None);
    let identity = clip_with(Some(recording(None)));

    let mut a = blank(SIDE);
    let mut b = blank(SIDE);
    composite(&mut a, SIDE, &plain, &src);
    composite(&mut b, SIDE, &identity, &src);
    assert_eq!(a, b, "the identity content map must paint nothing extra");
}
