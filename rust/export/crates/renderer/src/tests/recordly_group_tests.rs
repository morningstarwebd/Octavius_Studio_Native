//! Parity tests for the recording layer dimmed as one atomic group.
//!
//! The preview puts the wallpaper, the frame and the cursor in a single element
//! and applies `opacity` to that element, so they meet the canvas as one
//! composited layer. The CPU compositor paints each of them onto the canvas in
//! turn and recombines them in `timeline/composite/group.rs`; these tests pin
//! the result to a plain source-over of the whole group.

use super::recordly_test_support::*;
use super::*;

fn solid_source(size: u32, colour: [u8; 4]) -> Vec<u8> {
    colour
        .iter()
        .copied()
        .cycle()
        .take((size * size * 4) as usize)
        .collect()
}

fn blue_canvas(size: u32) -> Vec<u8> {
    solid_source(size, [0, 0, 255, 255])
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

fn assert_near(actual: [u8; 4], expected: [u8; 3], tolerance: i32, what: &str) {
    for (index, want) in expected.iter().enumerate() {
        let delta = i32::from(actual[index]) - i32::from(*want);
        assert!(
            delta.abs() <= tolerance,
            "{what}: {actual:?} is not within {tolerance} of {expected:?}"
        );
    }
}

/// A padded recording with a red wallpaper and green footage, half transparent
/// over blue canvas content. The group composites red-under-green at full
/// strength first, then takes 50% — so the footage keeps no red bleed.
#[test]
fn the_layer_dims_as_one_group_over_existing_content() {
    let mut rec = recording(None);
    rec.geometry = padded_stage();
    rec.appearance = appearance_with(|a| {
        a.wallpaper = "#FF0000".to_string();
        a.shadow_intensity = 0.0;
    });
    let mut clip = clip_with(Some(rec));
    clip.compositing.opacity = 0.5;

    let src = solid_source(SIDE, [0, 255, 0, 255]);
    let mut canvas = blue_canvas(SIDE);
    composite(&mut canvas, SIDE, &clip, &src);

    assert_near(
        pixel(&canvas, SIDE, 150, 150),
        [0, 128, 128],
        2,
        "the footage is 50% green over the canvas, with no wallpaper bleed",
    );
    assert_near(
        pixel(&canvas, SIDE, 5, 5),
        [128, 0, 128],
        2,
        "the wallpaper band is 50% red over the canvas",
    );
}

/// Without padding the group result reduces to the ordinary per-layer alpha:
/// the footage is opaque and covers the layer's whole footprint.
#[test]
fn an_unpadded_layer_still_reduces_to_plain_opacity() {
    let mut rec = recording(None);
    rec.appearance = appearance_with(|a| {
        a.wallpaper = "#FF0000".to_string();
        a.shadow_intensity = 0.0;
    });
    let mut clip = clip_with(Some(rec));
    clip.compositing.opacity = 0.5;

    let src = solid_source(SIDE, [0, 255, 0, 255]);
    let mut canvas = blue_canvas(SIDE);
    composite(&mut canvas, SIDE, &clip, &src);

    assert_near(
        pixel(&canvas, SIDE, 150, 150),
        [0, 128, 128],
        2,
        "the full-stage footage is 50% green over the canvas",
    );
}
