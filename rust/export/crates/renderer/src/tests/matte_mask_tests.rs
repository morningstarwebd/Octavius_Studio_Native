//! Phase 2 integration: matte-backed masks through the CPU renderer and the
//! render pipeline.
//!
//! These prove the contract end to end rather than unit-by-unit: a supplied
//! matte controls painted output (shape visibility and effect application),
//! the requested timestamp selects the matte frame ("seeking"), one matte set
//! serves several effects, replacing a frame refreshes the output, and absent
//! frames follow the authored policy instead of silently becoming geometry.

use super::*;
use ner_evaluation::types::{
    EffectParams, EvaluatedEffect, Mask, MaskShape, PipelineStage, TechnologyFamily,
};
use ner_mask_intel::{
    InMemoryMatteProvider, MaskResult, MatteFormat, MatteFrame, MatteFrameProvider, MatteInput,
    MediaTime, MissingMattePolicy,
};
use std::sync::{Arc, Mutex};

const SET: &str = "roto";
const FILL: [u8; 4] = [0, 255, 0, 255];
const GREEN: (u8, u8, u8, u8) = (0, 255, 0, 255);
const BLACK: (u8, u8, u8, u8) = (0, 0, 0, 255);

fn matte_mask(time_ms: f64, width: u32, height: u32, missing: MissingMattePolicy) -> Mask {
    let mut input = MatteInput::at_ms("asset", SET, time_ms, width, height, MatteFormat::R8Unorm);
    input.missing = missing;
    Mask {
        matte: Some(input),
        ..Default::default()
    }
}

fn matte_frame(time_ms: f64, width: u32, height: u32, data: Vec<u8>) -> MatteFrame {
    let pts = MatteInput::at_ms("asset", SET, time_ms, width, height, MatteFormat::R8Unorm).pts;
    MatteFrame::from_r8(width, height, pts, data, 1.0).expect("valid matte frame")
}

/// `left` on the left half of the matte, `right` on the right half.
fn split_half(width: u32, height: u32, left: u8, right: u8) -> Vec<u8> {
    let mut data = vec![0u8; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            data[(y * width + x) as usize] = if x < width / 2 { left } else { right };
        }
    }
    data
}

fn provider(frames: &[(f64, Vec<u8>)], width: u32, height: u32) -> InMemoryMatteProvider {
    let mut provider = InMemoryMatteProvider::new();
    for (time_ms, data) in frames {
        provider.insert(SET, matte_frame(*time_ms, width, height, data.clone()));
    }
    provider
}

fn shared(provider: InMemoryMatteProvider) -> Arc<dyn MatteFrameProvider> {
    Arc::new(provider)
}

fn make_renderer(
    width: u32,
    height: u32,
    provider: Option<Arc<dyn MatteFrameProvider>>,
) -> TimelineRenderer {
    let mut renderer = TimelineRenderer::new(width, height);
    renderer.set_matte_provider(provider);
    renderer
}

fn shape(masks: Vec<Mask>) -> EvaluatedFrame {
    shape_frame(8, 8, FILL, 0.0, masks, 1.0)
}

fn effect(kind: &str, params: EffectParams, masks: Vec<Mask>) -> EvaluatedEffect {
    EvaluatedEffect {
        effect_id: "e".to_string(),
        kind: kind.to_string(),
        params,
        order: 0,
        technology_family: TechnologyFamily::Native,
        pipeline_stage: PipelineStage::PreCrop,
        masks,
        text: String::new(),
    }
}

fn uniform_gray() -> Vec<u8> {
    let mut px = vec![100u8; 8 * 8 * 4];
    for chunk in px.chunks_exact_mut(4) {
        chunk[3] = 255;
    }
    px
}

#[test]
fn supplied_matte_controls_shape_visibility() {
    let frame = shape(vec![matte_mask(0.0, 8, 8, MissingMattePolicy::Fail)]);

    let left = make_renderer(
        8,
        8,
        Some(shared(provider(&[(0.0, split_half(8, 8, 255, 0))], 8, 8))),
    );
    let out = left.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(
        pixel_at(&out.rgba, 8, 1, 1),
        GREEN,
        "matte-covered half paints the shape"
    );
    assert_eq!(
        pixel_at(&out.rgba, 8, 6, 1),
        BLACK,
        "matte-excluded half shows the background"
    );

    // Same project and frame; only the matte pixels change. The output must
    // follow the matte, proving it (not geometry) drives coverage.
    let right = make_renderer(
        8,
        8,
        Some(shared(provider(&[(0.0, split_half(8, 8, 0, 255))], 8, 8))),
    );
    let out = right.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(pixel_at(&out.rgba, 8, 1, 1), BLACK);
    assert_eq!(pixel_at(&out.rgba, 8, 6, 1), GREEN);
}

#[test]
fn seeking_resolves_the_matte_frame_for_the_requested_time() {
    let frames = [
        (0.0, split_half(8, 8, 255, 0)),
        (1000.0, split_half(8, 8, 0, 255)),
    ];
    let renderer = make_renderer(8, 8, Some(shared(provider(&frames, 8, 8))));

    let start = shape(vec![matte_mask(0.0, 8, 8, MissingMattePolicy::Fail)]);
    let out = renderer.render_frame(&start, &HashMap::new()).unwrap();
    assert_eq!(
        pixel_at(&out.rgba, 8, 1, 1),
        GREEN,
        "t=0 matte covers the left"
    );
    assert_eq!(pixel_at(&out.rgba, 8, 6, 1), BLACK);

    let one_second = shape(vec![matte_mask(1000.0, 8, 8, MissingMattePolicy::Fail)]);
    let out = renderer.render_frame(&one_second, &HashMap::new()).unwrap();
    assert_eq!(
        pixel_at(&out.rgba, 8, 1, 1),
        BLACK,
        "t=1s matte covers the right"
    );
    assert_eq!(pixel_at(&out.rgba, 8, 6, 1), GREEN);
}

#[test]
fn one_matte_serves_multiple_effects_and_follows_the_timestamp() {
    let frames = [
        (0.0, split_half(8, 8, 255, 0)),
        (1000.0, split_half(8, 8, 0, 255)),
    ];
    let renderer = make_renderer(8, 8, Some(shared(provider(&frames, 8, 8))));

    let at = |time_ms| {
        vec![
            effect(
                "brightness",
                EffectParams {
                    brightness: 0.5,
                    ..Default::default()
                },
                vec![matte_mask(time_ms, 8, 8, MissingMattePolicy::Fail)],
            ),
            effect(
                "invert",
                EffectParams {
                    invert: 1.0,
                    ..Default::default()
                },
                vec![matte_mask(time_ms, 8, 8, MissingMattePolicy::Fail)],
            ),
        ]
    };

    // Gray 100 -> brightness(0.5) -> 50 -> invert -> 205 inside the matte.
    // Outside both stacks are masked, so the pixel stays byte-identical.
    let mut px = uniform_gray();
    renderer
        .apply_effects(&mut px, 8, 8, &at(0.0), 0, "shared-matte", false)
        .unwrap();
    assert_eq!(
        px[(1 * 8 + 1) * 4],
        205,
        "both effects ran inside the shared matte"
    );
    assert_eq!(
        px[(1 * 8 + 6) * 4],
        100,
        "neither effect ran outside the matte"
    );

    // Same effects, next frame's matte: the masked region moves with time.
    let mut px = uniform_gray();
    renderer
        .apply_effects(&mut px, 8, 8, &at(1000.0), 1, "shared-matte", false)
        .unwrap();
    assert_eq!(
        px[(1 * 8 + 1) * 4],
        100,
        "previous frame's matte region is untouched"
    );
    assert_eq!(
        px[(1 * 8 + 6) * 4],
        205,
        "current frame's matte region is processed"
    );
}

struct MutableProvider(Arc<Mutex<InMemoryMatteProvider>>);

impl MatteFrameProvider for MutableProvider {
    fn get_matte(&self, set_id: &str, pts: MediaTime) -> MaskResult<Option<Arc<MatteFrame>>> {
        self.0
            .lock()
            .expect("matte provider lock poisoned")
            .get_matte(set_id, pts)
    }
}

#[test]
fn replacing_a_matte_frame_refreshes_the_rendered_output() {
    let inner = provider(&[(0.0, split_half(8, 8, 255, 0))], 8, 8);
    let mutable = Arc::new(MutableProvider(Arc::new(Mutex::new(inner))));
    let provider: Arc<dyn MatteFrameProvider> = mutable.clone();
    let renderer = make_renderer(8, 8, Some(provider));
    let frame = shape(vec![matte_mask(0.0, 8, 8, MissingMattePolicy::Fail)]);

    let first = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(pixel_at(&first.rgba, 8, 1, 1), GREEN);
    assert_eq!(pixel_at(&first.rgba, 8, 6, 1), BLACK);

    // The producer regenerates the matte for the same timestamp (an edit, a
    // re-track, a manual paint); the next render must use the new frame.
    mutable
        .0
        .lock()
        .unwrap()
        .insert(SET, matte_frame(0.0, 8, 8, split_half(8, 8, 0, 255)));
    let second = renderer.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(pixel_at(&second.rgba, 8, 1, 1), BLACK);
    assert_eq!(pixel_at(&second.rgba, 8, 6, 1), GREEN);
}

#[test]
fn missing_matte_frames_follow_the_authored_policy() {
    // The provider has the set but not this timestamp, so this is a missing
    // frame rather than an unknown set.
    let frames = [(0.0, split_half(8, 8, 255, 0))];
    let renderer = make_renderer(8, 8, Some(shared(provider(&frames, 8, 8))));

    let fail = shape(vec![matte_mask(500.0, 8, 8, MissingMattePolicy::Fail)]);
    assert!(
        renderer.render_frame(&fail, &HashMap::new()).is_err(),
        "default Fail policy must error, never fall back to geometry"
    );

    // No provider at all is the same failure, not a silent unmasked render.
    let unconfigured = make_renderer(8, 8, None);
    assert!(unconfigured.render_frame(&fail, &HashMap::new()).is_err());

    let empty = || shared(InMemoryMatteProvider::new());
    let transparent = shape(vec![matte_mask(
        500.0,
        8,
        8,
        MissingMattePolicy::Transparent,
    )]);
    let out = make_renderer(8, 8, Some(empty()))
        .render_frame(&transparent, &HashMap::new())
        .unwrap();
    assert_eq!(
        pixel_at(&out.rgba, 8, 1, 1),
        BLACK,
        "Transparent = zero coverage"
    );

    let opaque = shape(vec![matte_mask(500.0, 8, 8, MissingMattePolicy::Opaque)]);
    let out = make_renderer(8, 8, Some(empty()))
        .render_frame(&opaque, &HashMap::new())
        .unwrap();
    assert_eq!(
        pixel_at(&out.rgba, 8, 1, 1),
        GREEN,
        "Opaque = full coverage"
    );

    // A frame whose dimensions violate the declared contract is corrupt, not
    // a different resolution: it must error rather than rescale.
    let wrong_size = shared(provider(&[(500.0, vec![255u8; 16])], 4, 4));
    let frame = shape(vec![matte_mask(500.0, 8, 8, MissingMattePolicy::Fail)]);
    assert!(
        make_renderer(8, 8, Some(wrong_size))
            .render_frame(&frame, &HashMap::new())
            .is_err(),
        "dimension mismatch is an error, never a rescale"
    );
}

#[test]
fn geometry_masks_are_unaffected_by_an_attached_provider() {
    let mask = Mask {
        mask_type: MaskShape::Rectangle,
        x: 0.75,
        y: 0.5,
        width: 0.5,
        height: 1.0,
        ..Default::default()
    };
    let frame = shape(vec![mask]);

    let plain = make_renderer(8, 8, None)
        .render_frame(&frame, &HashMap::new())
        .unwrap();
    let attached = make_renderer(
        8,
        8,
        Some(shared(provider(&[(0.0, split_half(8, 8, 255, 0))], 8, 8))),
    )
    .render_frame(&frame, &HashMap::new())
    .unwrap();
    assert_eq!(
        plain.rgba, attached.rgba,
        "geometry-only masks must not consult (or notice) the matte provider"
    );
}

fn pixel_close(a: (u8, u8, u8, u8), b: (u8, u8, u8, u8), tolerance: u8) -> bool {
    [a.0, a.1, a.2, a.3]
        .iter()
        .zip([b.0, b.1, b.2, b.3].iter())
        .all(|(x, y)| x.abs_diff(*y) <= tolerance)
}

/// CPU and GPU must interpret the same matte identically. Covered and
/// excluded regions agree within the sRGB rounding tolerance, and the seam is
/// no longer a special case: both backends sample at pixel centers, so an
/// 8-wide matte split 4/4 lands exactly on the texel boundary between x=3 and
/// x=4.
#[test]
fn cpu_and_gpu_render_the_same_matte_mask() {
    let frame = shape(vec![matte_mask(0.0, 8, 8, MissingMattePolicy::Fail)]);
    let provider = shared(provider(&[(0.0, split_half(8, 8, 255, 0))], 8, 8));

    let mut cpu = RenderPipeline::with_backend_blocking(8, 8, Some(Backend::Cpu));
    cpu.set_matte_provider(Some(Arc::clone(&provider)));
    let cpu_out = cpu.render_frame(&frame, &HashMap::new()).unwrap();

    let mut gpu = RenderPipeline::with_backend_blocking(8, 8, None);
    if gpu.backend() != Backend::Gpu {
        eprintln!("SKIP cpu_and_gpu_render_the_same_matte_mask: no GPU adapter available");
        return;
    }
    gpu.set_matte_provider(Some(provider));
    let gpu_out = gpu.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(
        gpu.last_backend(),
        Backend::Gpu,
        "parity requires the GPU executor to have rendered this frame"
    );

    let cpu_px = |x: u32| pixel_at(&cpu_out.rgba, 8, x, 4);
    let gpu_px = |x: u32| pixel_at(&gpu_out.rgba, 8, x, 4);
    for x in 0..8 {
        assert!(
            pixel_close(cpu_px(x), gpu_px(x), 2),
            "pixel differs at x={x}: cpu={:?} gpu={:?}",
            cpu_px(x),
            gpu_px(x)
        );
    }
    // The seam is the texel boundary itself: the last covered column stays
    // opaque and the first excluded column is fully clipped, on both backends.
    assert!(cpu_px(3).1 > 0 && gpu_px(3).1 > 0, "x=3 is covered");
    assert_eq!(cpu_px(4).1, 0, "x=4 is the first excluded column on CPU");
    assert_eq!(gpu_px(4).1, 0, "x=4 is the first excluded column on GPU");
}

/// F-04 regression: PARTIAL matte coverage (128/255 ~= 0.502) on both
/// backends. Contract: mask coverage scales ALPHA only (straight RGB),
/// on CPU (`eff_opacity = opacity * coverage`) and GPU alike; the
/// compositor then source-overs in linear. Green fill over opaque black
/// at coverage 0.502: out_lin_g = 0.502 -> encoded ~= 188.
/// The GPU fs_mask shader previously wrote PREMULTIPLIED rgb
/// (`rgb * a*cov`), and fs_composite treats its source as straight and
/// multiplies by src_a again -> green darkened to ~137 on GPU only.
/// Binary mattes (above) cannot see this; uniform 128 exposes it.
#[test]
fn cpu_and_gpu_render_partial_matte_coverage_identically() {
    let frame = shape(vec![matte_mask(0.0, 8, 8, MissingMattePolicy::Fail)]);
    let uniform_half = vec![128u8; 8 * 8];
    let provider = shared(provider(&[(0.0, uniform_half)], 8, 8));

    let mut cpu = RenderPipeline::with_backend_blocking(8, 8, Some(Backend::Cpu));
    cpu.set_matte_provider(Some(Arc::clone(&provider)));
    let cpu_out = cpu.render_frame(&frame, &HashMap::new()).unwrap();

    let mut gpu = RenderPipeline::with_backend_blocking(8, 8, None);
    if gpu.backend() != Backend::Gpu {
        eprintln!("SKIP cpu_and_gpu_render_partial_matte_coverage_identically: no GPU adapter available");
        return;
    }
    gpu.set_matte_provider(Some(provider));
    let gpu_out = gpu.render_frame(&frame, &HashMap::new()).unwrap();
    assert_eq!(
        gpu.last_backend(),
        Backend::Gpu,
        "parity requires the GPU executor to have rendered this frame"
    );

    for (x, y) in [(2, 2), (4, 4), (6, 5)] {
        let cpu_px = pixel_at(&cpu_out.rgba, 8, x, y);
        let gpu_px = pixel_at(&gpu_out.rgba, 8, x, y);
        assert!(
            pixel_close(cpu_px, gpu_px, 3),
            "partial coverage pixel ({x},{y}) differs: cpu={cpu_px:?} gpu={gpu_px:?}"
        );
        // Absolute anchor (not just relative parity): ~50% green over
        // black in linear encodes to ~188. Double-multiplied premult
        // would land near 137 on the defective backend.
        for (name, px) in [("cpu", cpu_px), ("gpu", gpu_px)] {
            assert!(
                px.1 >= 182 && px.1 <= 194,
                "{name} ({x},{y}) green must be ~188 at 50% coverage, got {px:?}"
            );
            assert!(px.0 <= 3 && px.2 <= 3, "{name} ({x},{y}) must stay pure green, got {px:?}");
            assert_eq!(px.3, 255, "{name} ({x},{y}) alpha");
        }
    }
}
