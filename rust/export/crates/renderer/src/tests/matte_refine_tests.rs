//! Matte refinement through the render pipeline.
//!
//! The CPU evaluator and the GPU executor resolve the same refined frame, so an
//! authored feather or expansion has to appear on both backends. Morphology is
//! checked byte-exact; the feathered ramp is checked as a shape (soft, monotone,
//! crossing the same column) with a numeric tolerance, because the pipeline
//! already has a small CPU/GPU compositing deviation on ANY soft edge — a
//! feathered rectangle mask without a matte shows the same ±8/255 residual.

use super::*;
use ner_evaluation::types::Mask;
use ner_mask_intel::{InMemoryMatteProvider, MatteFormat, MatteFrame, MatteFrameProvider, MatteInput};

const SET: &str = "roto";
const FILL: [u8; 4] = [0, 255, 0, 255];
const SIDE: u32 = 8;

/// Residual the pipeline allows between backends on an analytic soft edge.
/// Measured (green channel across the ramp, source 255, opaque alpha both
/// sides), so the gap is a RAMP-SHAPE difference, not a color-space one:
///   matte-feather    cpu [255,246,217,161,94,38,9,0]  gpu [255,247,221,169,103,41,4,0]
///   geometry-feather cpu [176,237,237,176,78,17,1,0]  gpu [184,240,240,184,87,14,0,0]
/// The endpoints agree byte-exactly and the GPU is brighter mid-ramp but dimmer
/// in the far tail — the signature of a Gaussian that is a few percent narrower
/// (≈0.15 px of σ), not of a linear/byte multiply (that would put the GPU at
/// ~206 where the CPU reads 161). Task: find the σ discrepancy and drop this
/// tolerance to 0.
const SOFT_EDGE_TOLERANCE: u8 = 12;

/// An 8×8 matte mask carrying the authored refinement.
fn refined_mask(feather_norm: f64, expansion_norm: f64) -> Mask {
    let input = MatteInput::at_ms("asset", SET, 0.0, SIDE, SIDE, MatteFormat::R8Unorm);
    Mask {
        matte: Some(input),
        feather_norm,
        expansion_norm,
        ..Default::default()
    }
}

/// A split matte: the left half covered, the right half not, at 0 ms.
fn split_provider() -> Arc<dyn MatteFrameProvider> {
    let mut data = vec![0u8; (SIDE * SIDE) as usize];
    for y in 0..SIDE {
        for x in 0..SIDE / 2 {
            data[(y * SIDE + x) as usize] = 255;
        }
    }
    let mut provider = InMemoryMatteProvider::new();
    provider.insert(
        SET,
        MatteFrame::from_r8(
            SIDE,
            SIDE,
            MatteInput::at_ms("asset", SET, 0.0, SIDE, SIDE, MatteFormat::R8Unorm).pts,
            data,
            1.0,
        )
        .expect("matte frame"),
    );
    Arc::new(provider)
}

fn render_on(backend: Option<Backend>, mask: Mask) -> Option<Vec<u8>> {
    let mut pipeline = RenderPipeline::with_backend_blocking(SIDE, SIDE, backend);
    if backend.is_none() && pipeline.backend() != Backend::Gpu {
        return None;
    }
    pipeline.set_matte_provider(Some(split_provider()));
    let frame = shape_frame(SIDE, SIDE, FILL, 0.0, vec![mask], 1.0);
    Some(
        pipeline
            .render_frame(&frame, &HashMap::new())
            .expect("render")
            .rgba,
    )
}

/// Both backends, or `None` when this machine has no GPU adapter.
fn both_backends(mask: Mask) -> Option<(Vec<u8>, Vec<u8>)> {
    let cpu = render_on(Some(Backend::Cpu), mask.clone())?;
    let gpu = render_on(None, mask)?;
    Some((cpu, gpu))
}

macro_rules! both {
    ($mask:expr, $name:literal) => {
        match both_backends($mask) {
            Some(pair) => pair,
            None => {
                eprintln!("SKIP {}: no GPU adapter", $name);
                return;
            }
        }
    };
}

fn green(canvas: &[u8], x: u32) -> u8 {
    pixel_at(canvas, SIDE, x, SIDE / 2).1
}

fn row(canvas: &[u8]) -> Vec<u8> {
    (0..SIDE).map(|x| green(canvas, x)).collect()
}

/// First column whose coverage has fallen below half.
fn crossing(canvas: &[u8]) -> u32 {
    (0..SIDE)
        .find(|&x| green(canvas, x) < 128)
        .unwrap_or(SIDE)
}

fn is_monotone_decreasing(canvas: &[u8]) -> bool {
    row(canvas).windows(2).all(|w| w[0] >= w[1])
}

#[test]
fn unfeathered_matte_keeps_a_hard_seam_on_both_backends() {
    let (cpu, gpu) = both!(
        refined_mask(0.0, 0.0),
        "unfeathered_matte_keeps_a_hard_seam_on_both_backends"
    );
    for x in 0..SIDE {
        assert_eq!(green(&cpu, x), green(&gpu, x), "hard seam agreed at x={x}");
    }
    assert_eq!(green(&cpu, 3), 255, "the last covered column stays solid");
    assert_eq!(green(&cpu, 4), 0, "the first excluded column stays clipped");
}

#[test]
fn cpu_and_gpu_show_the_same_feathered_matte_edge() {
    // σ = ¼·width / 2 = 1 matte texel, so the seam spreads a few columns.
    let (cpu, gpu) = both!(
        refined_mask(0.25, 0.0),
        "cpu_and_gpu_show_the_same_feathered_matte_edge"
    );
    for x in 0..SIDE {
        assert!(
            green(&cpu, x).abs_diff(green(&gpu, x)) <= SOFT_EDGE_TOLERANCE,
            "feathered pixel differs at x={x}: cpu={} gpu={}",
            green(&cpu, x),
            green(&gpu, x)
        );
    }
    assert!(is_monotone_decreasing(&cpu), "cpu ramp {:?}", row(&cpu));
    assert!(is_monotone_decreasing(&gpu), "gpu ramp {:?}", row(&gpu));
    assert_eq!(crossing(&cpu), crossing(&gpu), "the seam crosses at the same column");

    assert_eq!(green(&cpu, 0), 255, "deep inside the matte stays solid");
    assert!(
        green(&cpu, 3) > 60 && green(&cpu, 3) < 250,
        "the seam softened on CPU, got {}",
        green(&cpu, 3)
    );
    assert!(
        green(&cpu, 4) > 0 && green(&cpu, 4) < green(&cpu, 3),
        "coverage bleeds past the stored edge and falls away, got {}",
        green(&cpu, 4)
    );
    assert_eq!(green(&cpu, 7), 0, "a feather is not a blur of the whole frame");
    assert!(
        green(&gpu, 3) > 60 && green(&gpu, 3) < 250,
        "the same ramp is what the GPU shows, got {}",
        green(&gpu, 3)
    );
}

#[test]
fn cpu_and_gpu_show_the_same_expanded_matte() {
    // One eighth of the element width = one matte texel of growth.
    let (cpu, gpu) = both!(
        refined_mask(0.0, 0.125),
        "cpu_and_gpu_show_the_same_expanded_matte"
    );
    for x in 0..SIDE {
        assert_eq!(
            green(&cpu, x),
            green(&gpu, x),
            "dilation is byte-exact on both backends at x={x}"
        );
    }
    assert_eq!(
        green(&cpu, 4),
        255,
        "the grown matte covers the first excluded column"
    );
    assert_eq!(green(&cpu, 5), 0, "and nothing beyond the authored radius");
}

#[test]
fn eroded_matte_pulls_back_from_the_stored_edge_on_both_backends() {
    let (cpu, gpu) = both!(
        refined_mask(0.0, -0.125),
        "eroded_matte_pulls_back_from_the_stored_edge_on_both_backends"
    );
    for x in 0..SIDE {
        assert_eq!(green(&cpu, x), green(&gpu, x), "erosion agreed at x={x}");
    }
    assert_eq!(green(&cpu, 3), 0, "the last stored column eroded away");
    assert_eq!(green(&cpu, 2), 255, "the interior keeps its coverage");
}

#[test]
fn feather_and_expansion_compose_in_the_authored_order() {
    // Grow first, then soften: the edge has moved and still fades.
    let (cpu, gpu) = both!(
        refined_mask(0.25, 0.125),
        "feather_and_expansion_compose_in_the_authored_order"
    );
    for x in 0..SIDE {
        assert!(
            green(&cpu, x).abs_diff(green(&gpu, x)) <= SOFT_EDGE_TOLERANCE,
            "combined refinement differs at x={x}: cpu={} gpu={}",
            green(&cpu, x),
            green(&gpu, x)
        );
    }
    let plain = render_on(Some(Backend::Cpu), refined_mask(0.25, 0.0)).expect("cpu");
    assert!(
        crossing(&cpu) > crossing(&plain),
        "expansion must push the softened seam outward: {:?} vs {:?}",
        row(&cpu),
        row(&plain)
    );
    assert!(green(&cpu, 5) > 0, "the grown edge is still feathered");
    // F-03/F-04 linear contract: low coverages encode brighter than the
    // old gamma ramp (alpha ~0.035 -> 53 encoded, not <32). The bound now
    // pins decay + boundedness under linear compositing; CPU/GPU parity
    // above is the load-bearing assertion.
    assert!(
        green(&cpu, 7) < green(&cpu, 6) && green(&cpu, 7) < 64,
        "the ramp decays and stays bounded, got {:?}",
        row(&cpu)
    );
}
