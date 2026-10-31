//! Matte raster refinement: the authored feather/expansion controls applied to
//! the frame the renderers then sample.

use std::sync::Arc;

use ner_mask_intel::{
    f16_to_f32, f32_to_f16, refine_frame, InMemoryMatteProvider, MatteAlpha, MatteFormat,
    MatteFrame, MatteInput, MatteRefine, MediaTime,
};

const W: u32 = 17;

fn r8(width: u32, height: u32, pixels: Vec<u8>) -> Arc<MatteFrame> {
    Arc::new(
        MatteFrame::from_r8(width, height, MediaTime::new(0, 1, 1_000_000).unwrap(), pixels, 1.0).unwrap(),
    )
}

/// Coverage at the center of texel `(x, y)` — the coordinate convention every
/// renderer already shares. For an interior texel this is exactly its value.
fn center(frame: &MatteFrame, x: u32, y: u32) -> f64 {
    frame.sample_px(f64::from(x), f64::from(y))
}

fn center_u8(frame: &MatteFrame, x: u32, y: u32) -> u8 {
    (center(frame, x, y) * 255.0 + 0.5) as u8
}

fn step_frame() -> Arc<MatteFrame> {
    let mut pixels = vec![0u8; W as usize];
    for value in pixels.iter_mut().take(8) {
        *value = 255;
    }
    r8(W, 1, pixels)
}

/// Direct separable square-element scan: what the O(n) sliding extremum must
/// reproduce, with edge replication.
fn naive_extremum(pixels: &[u8], width: usize, height: usize, radius: usize, dilate: bool) -> Vec<u8> {
    let pick = |a: u8, b: u8| if dilate { a.max(b) } else { a.min(b) };
    let mut rows = vec![0u8; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut value = pixels[y * width + x];
            for k in 0..=2 * radius {
                let sx = (x as isize + k as isize - radius as isize).clamp(0, width as isize - 1) as usize;
                value = pick(value, pixels[y * width + sx]);
            }
            rows[y * width + x] = value;
        }
    }
    let mut out = vec![0u8; width * height];
    for y in 0..height {
        for x in 0..width {
            let mut value = rows[y * width + x];
            for k in 0..=2 * radius {
                let sy = (y as isize + k as isize - radius as isize).clamp(0, height as isize - 1) as usize;
                value = pick(value, rows[sy * width + x]);
            }
            out[y * width + x] = value;
        }
    }
    out
}

#[test]
fn identity_refinement_keeps_the_providers_frame() {
    let frame = step_frame();
    assert!(
        refine_frame(&frame, MatteRefine::default()).is_none(),
        "no authored control must not copy the frame"
    );
    let mut provider = InMemoryMatteProvider::new();
    provider.insert_arc("set", Arc::clone(&frame));
    let input = MatteInput::at_ms("asset", "set", 0.0, W, 1, MatteFormat::R8Unorm);
    let resolved = input
        .resolve(Some(&provider), MatteRefine::default())
        .expect("resolve");
    assert!(
        Arc::ptr_eq(resolved.frame().unwrap(), &frame),
        "the untouched fast path shares the Arc"
    );
}

#[test]
fn feather_ramps_over_the_authored_width_and_keeps_the_extremes() {
    let frame = step_frame();
    // σ_target = 2 matte px, and σ = feather_norm · width / 2 — the same
    // "slider is the visible transition width" contract the geometry masks use.
    let refine = MatteRefine::from_norms(4.0 / f64::from(W), 0.0);
    let soft = refine_frame(&frame, refine).expect("a two-pixel feather is representable");

    assert!(
        (center(&soft, 7, 0) - 0.5).abs() < 0.08,
        "the boundary keeps its half-coverage crossing, got {}",
        center(&soft, 7, 0)
    );
    assert!(center(&soft, 0, 0) > 0.98, "deep inside stays included");
    assert!(center(&soft, 16, 0) < 0.02, "deep outside stays excluded");
    assert!(
        center(&soft, 8, 0) > center(&frame, 8, 0) + 0.1,
        "the stored step became a ramp"
    );
    let mut previous = center(&soft, 2, 0);
    for x in 3..15 {
        let value = center(&soft, x, 0);
        assert!(value <= previous + 1e-3, "coverage must fall monotonically: {x}");
        previous = value;
    }
    assert_eq!(soft.width, W);
    assert_eq!(soft.height, 1);
    assert_eq!(soft.format, MatteFormat::R8Unorm);
}

#[test]
fn sub_texel_feather_is_a_no_op_rather_than_a_fake_soft_edge() {
    let frame = step_frame();
    // σ = 0.1 matte px: narrower than one texel, so nothing can be smeared.
    assert!(
        refine_frame(&frame, MatteRefine::from_norms(0.2 / f64::from(W), 0.0)).is_none(),
        "a feather below the matte's own resolution changes nothing"
    );
}

#[test]
fn dilation_matches_a_naive_square_element() {
    let width = 12usize;
    let height = 5usize;
    let mut pixels = vec![0u8; width * height];
    pixels[2 * width + 6] = 255;
    pixels[3 * width + 3] = 128;
    let frame = r8(width as u32, height as u32, pixels.clone());
    let radius = 2;
    let got = refine_frame(&frame, MatteRefine::from_norms(0.0, radius as f64 / width as f64))
        .expect("dilate");
    let expected = naive_extremum(&pixels, width, height, radius, true);
    for y in 0..height {
        for x in 0..width {
            assert_eq!(
                center_u8(&got, x as u32, y as u32),
                expected[y * width + x],
                "dilation disagreed at ({x},{y})"
            );
        }
    }
}

#[test]
fn erosion_matches_a_naive_square_element() {
    let width = 12usize;
    let height = 5usize;
    let mut pixels = vec![0u8; width * height];
    for row in 0..height {
        for x in 2..10 {
            pixels[row * width + x] = 255;
        }
    }
    pixels[0 * width + 2] = 0;
    let frame = r8(width as u32, height as u32, pixels.clone());
    let radius = 2;
    let got = refine_frame(&frame, MatteRefine::from_norms(0.0, -(radius as f64) / width as f64))
        .expect("erode");
    let expected = naive_extremum(&pixels, width, height, radius, false);
    for y in 0..height {
        for x in 0..width {
            assert_eq!(
                center_u8(&got, x as u32, y as u32),
                expected[y * width + x],
                "erosion disagreed at ({x},{y})"
            );
        }
    }
    assert_eq!(center_u8(&got, 3, 2), 0, "a hole inside the block erodes through");
}

#[test]
fn inverted_mattes_expand_the_visible_region_not_the_hole() {
    let refine = MatteRefine::from_norms(0.0, 1.0 / 16.0);
    assert_eq!(
        refine.for_alpha(MatteAlpha::Coverage),
        refine,
        "a normal matte refines as authored"
    );
    assert_eq!(
        refine.for_alpha(MatteAlpha::Inverted).expansion_norm,
        -refine.expansion_norm,
        "an inverted matte stores the complement, so the direction flips"
    );
}

#[test]
fn refinement_keeps_r16_storage_and_monotone_float_coverage() {
    let mut bytes = Vec::new();
    for x in 0..W {
        let bits = f32_to_f16(if x < 8 { 1.0f32 } else { 0.0 });
        bytes.push((bits & 0xff) as u8);
        bytes.push((bits >> 8) as u8);
    }
    let frame = Arc::new(
        MatteFrame::new(
            W,
            1,
            MediaTime::new(0, 1, 1_000_000).unwrap(),
            MatteFormat::R16Float,
            bytes,
            1.0,
        )
        .unwrap(),
    );
    let soft = refine_frame(&frame, MatteRefine::from_norms(4.0 / f64::from(W), 0.0)).expect("refine");
    assert_eq!(soft.format, MatteFormat::R16Float);
    assert_eq!(soft.data.len(), W as usize * 2);
    assert!(
        (center(&soft, 7, 0) - 0.5).abs() < 0.08,
        "half coverage survives the float encode"
    );
    assert!(center(&soft, 0, 0) > 0.98, "and the interior stays solid");
}

#[test]
fn half_encode_round_trips_the_coverage_scale() {
    for value in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        assert_eq!(f16_to_f32(f32_to_f16(value)), value, "{value} is exact");
    }
    let mut previous = -1.0f32;
    for i in 0..=255 {
        let value = i as f32 / 255.0;
        let back = f16_to_f32(f32_to_f16(value));
        assert!((back - value).abs() <= 1e-3, "{value} → {back}");
        assert!(back >= previous, "encoding must stay monotone");
        previous = back;
    }
    assert_eq!(f32_to_f16(f32::NAN) & 0x7c00, 0x7c00, "NaN stays NaN");
    assert_eq!(f32_to_f16(70_000.0), 0x7c00, "overflow saturates to infinity");
}

#[test]
fn refinement_is_deterministic_and_reaches_the_resolved_frame() {
    let frame = step_frame();
    let refine = MatteRefine::from_norms(4.0 / f64::from(W), 0.0);
    let mut provider = InMemoryMatteProvider::new();
    provider.insert_arc("set", Arc::clone(&frame));
    let input = MatteInput::at_ms("asset", "set", 0.0, W, 1, MatteFormat::R8Unorm);
    let first = input.resolve(Some(&provider), refine).expect("resolve");
    let second = input.resolve(Some(&provider), refine).expect("resolve again");
    let a = first.frame().expect("frame");
    let b = second.frame().expect("frame");
    assert_eq!(a.data, b.data, "one authored control is one deterministic field");
    assert_ne!(a.data, frame.data, "and it really did soften the step");
    assert_eq!(a.pts, frame.pts, "refinement never moves the timestamp");
    assert_eq!(a.confidence, frame.confidence, "or the producer's confidence");
}
