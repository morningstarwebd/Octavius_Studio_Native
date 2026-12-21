//! Integration and regression tests for GPU executor.

use super::*;

#[tokio::test]
async fn texture_pool_never_reuses_other_format() {
    let Some(device) = GpuDevice::new().await.unwrap() else { return };
    let executor = RenderGraphExecutor::new(device);
    let (fp16, _) = executor.create_render_target_for_format(8, 8, "fp16", TextureFormat::Rgba16Float);
    assert!(executor.readback_texture(&fp16, 8, 8, 0).unwrap_err().to_string().contains("does not support"));
    let fp16 = Arc::new(fp16);
    let key = TexturePoolKey::from_texture(&fp16);
    executor.texture_pool.borrow_mut().entry(key).or_default().push(fp16);
    let (rgba8, _) = executor.create_render_target(8, 8, "rgba8");
    assert_eq!(rgba8.format(), TextureFormat::Rgba8UnormSrgb);
    assert_eq!(executor.texture_pool.borrow().get(&key).unwrap().len(), 1);
    let (fp16_again, _) = executor.create_render_target_for_format(8, 8, "fp16_again", TextureFormat::Rgba16Float);
    assert_eq!(fp16_again.format(), TextureFormat::Rgba16Float);
    assert_eq!(RenderGraphExecutor::texture_bytes(&rgba8), 8 * 8 * 4);
    assert_eq!(RenderGraphExecutor::texture_bytes(&fp16_again), 8 * 8 * 8);
    assert!(executor.texture_pool.borrow().get(&key).unwrap().is_empty());
}

#[tokio::test]
async fn readback_ring_keeps_format_specific_slots() {
    let Some(device) = GpuDevice::new().await.unwrap() else { return };
    let ring = ReadbackRing::with_capacity(4);
    let (rgba8, pitch8) = ring.acquire_for_format(&device.device, 40, 2, TextureFormat::Rgba8UnormSrgb);
    assert_eq!(pitch8, 256);
    ring.release_for_format(rgba8, 40, 2, pitch8, TextureFormat::Rgba8UnormSrgb);
    assert_eq!(ring.free_bytes(), 512);
    let (fp16, pitch16) = ring.acquire_for_format(&device.device, 40, 2, TextureFormat::Rgba16Float);
    assert_eq!(pitch16, 512);
    assert_eq!(ring.free_slots(), 1, "FP16 must not consume an RGBA8 slot");
    ring.release_for_format(fp16, 40, 2, pitch16, TextureFormat::Rgba16Float);
    assert_eq!(ring.free_bytes(), 1536);
    let (invalid, pitch) = ring.acquire_for_format(&device.device, 40, 2, TextureFormat::Rgba8UnormSrgb);
    let parked = ring.free_slots();
    ring.release_for_format(invalid, 40, 2, pitch * 2, TextureFormat::Rgba8UnormSrgb);
    assert_eq!(ring.free_slots(), parked, "invalid row pitch must not enter the pool");
}

#[cfg(test)]
mod transform_regression_tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;

    /// Regression test for the "GPU transform erases the text texture" report.
    /// Renders a known-nonzero (solid opaque) source texture through
    /// `render_transform` at scale 1.0 and 0.85 and asserts the OUTPUT contains
    /// at least one non-transparent pixel. This isolates the Transform stage
    /// from the text rasterizer / composite: if this passes, the transform is
    /// not the cause of a missing text layer (the real cause is elsewhere).
    #[tokio::test]
    async fn transform_preserves_nonzero_source_at_scale_1_and_0_85() {
        let dev = match GpuDevice::new().await.expect("GpuDevice::new panicked") {
            Some(d) => d,
            None => {
                eprintln!("SKIP transform_regression_tests: no GPU adapter available");
                return;
            }
        };
        let mut exec = RenderGraphExecutor::new(dev);

        // Known nonzero source: fully opaque red.
        let (sw, sh) = (64u32, 32u32);
        let mut rgba = vec![0u8; (sw * sh * 4) as usize];
        for p in rgba.chunks_mut(4) {
            p[0] = 255;
            p[1] = 0;
            p[2] = 0;
            p[3] = 255;
        }
        let tex = Arc::new(exec.create_render_target(sw, sh, "src").0);
        exec.write_texture_aligned(&tex, &rgba, sw, sh, "src");

        let node_id = "src".to_string();
        let mut prev: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();
        prev.insert(node_id.clone(), tex);

        for &scale in &[1.0_f64, 0.85_f64] {
            let out = exec
                .render_transform(
                    "t",
                    &Port::new(&node_id),
                    0.5 * sw as f64,
                    0.5 * sh as f64,
                    scale,
                    scale,
                    0.0,
                    0.5,
                    0.5,
                    false,
                    false,
                    sw as f32,
                    sh as f32,
                    &prev,
                    0,
                )
                .expect("render_transform failed");
            let (ow, oh) = (out.size().width, out.size().height);
            let pixels = exec
                .readback_texture(&out, ow, oh, 0)
                .expect("readback failed");
            let nonzero = pixels.chunks(4).any(|p| p[3] > 0);
            assert!(
                nonzero,
                "Transform at scale {} produced an entirely empty (all-zero) output texture",
                scale
            );
        }
    }

    /// F-02 parity anchor: the GPU `fs_transform` sampling map must place
    /// the four quadrants of this asymmetric 12x6 source exactly where the
    /// CPU `composite_block_transform` contract (renderer crate,
    /// `f02_rotate_plus90_quadrants_clockwise` /
    /// `f02_rotate_minus90_quadrants_counterclockwise`) places them:
    ///   +90 (clockwise, y-down): NW=blue  NE=red    SE=green  SW=yellow
    ///   -90:                     NW=green NE=yellow SE=blue   SW=red
    /// Sample points are quadrant interiors, so bilinear/sRGB round-trip
    /// tolerance is +/-2 LSB per channel. If no GPU adapter is available
    /// this test SKIP-prints and passes vacuously (existing convention);
    /// a passing run must therefore be read together with the absence of
    /// the SKIP line in the test output.
    #[tokio::test]
    async fn f02_gpu_transform_quadrants_match_cpu_contract() {
        let dev = match GpuDevice::new().await.expect("GpuDevice::new panicked") {
            Some(d) => d,
            None => {
                eprintln!("SKIP f02_gpu_transform_quadrants_match_cpu_contract: no GPU adapter available");
                return;
            }
        };
        let mut exec = RenderGraphExecutor::new(dev);
        let (sw, sh) = (12u32, 6u32);
        let mut rgba = vec![0u8; (sw * sh * 4) as usize];
        for y in 0..sh {
            for x in 0..sw {
                let c: [u8; 4] = match (x < 6, y < 3) {
                    (true, true) => [255, 0, 0, 255],
                    (false, true) => [0, 255, 0, 255],
                    (true, false) => [0, 0, 255, 255],
                    (false, false) => [255, 255, 0, 255],
                };
                let i = ((y * sw + x) * 4) as usize;
                rgba[i..i + 4].copy_from_slice(&c);
            }
        }
        let tex = Arc::new(exec.create_render_target(sw, sh, "src").0);
        exec.write_texture_aligned(&tex, &rgba, sw, sh, "src");
        let mut prev: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();
        prev.insert("src".to_string(), tex);

        // (rotate_deg, NW, NE, SE, SW)
        let cases: [(f64, [u8; 4], [u8; 4], [u8; 4], [u8; 4]); 2] = [
            (
                90.0,
                [0, 0, 255, 255],
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [255, 255, 0, 255],
            ),
            (
                -90.0,
                [0, 255, 0, 255],
                [255, 255, 0, 255],
                [0, 0, 255, 255],
                [255, 0, 0, 255],
            ),
        ];
        for (rotate, nw, ne, se, swc) in cases {
            let out = exec
                .render_transform(
                    "t",
                    &Port::new("src"),
                    // Builder-resolved AABB-local pivot (-min of the forward
                    // AABB, render-graph builder.rs:549-557): for this
                    // symmetric 12x6 box at +/-90deg, min=(-3,-6), so the
                    // pivot in the 6x12 output texture is (3,6) — NOT
                    // anchor*source (6,3), which is only correct unrotated.
                    3.0,
                    6.0,
                    1.0,
                    1.0,
                    rotate,
                    0.5,
                    0.5,
                    false,
                    false,
                    sw as f32,
                    sh as f32,
                    &prev,
                    0,
                )
                .expect("render_transform failed");
            let (ow, oh) = (out.size().width, out.size().height);
            assert_eq!((ow, oh), (6, 12), "rotated AABB must be 6x12, got {ow}x{oh}");
            let pixels = exec
                .readback_texture(&out, ow, oh, 0)
                .expect("readback failed");
            let px = |x: u32, y: u32| -> [u8; 4] {
                let i = ((y * ow + x) * 4) as usize;
                [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
            };
            let near = |got: [u8; 4], want: [u8; 4]| {
                got.iter()
                    .zip(want.iter())
                    .all(|(g, w)| (*g as i16 - *w as i16).abs() <= 2)
            };
            assert!(near(px(1, 2), nw), "rotate {rotate} NW: got {:?} want {:?}", px(1, 2), nw);
            assert!(near(px(4, 2), ne), "rotate {rotate} NE: got {:?} want {:?}", px(4, 2), ne);
            assert!(near(px(4, 9), se), "rotate {rotate} SE: got {:?} want {:?}", px(4, 9), se);
            assert!(near(px(1, 9), swc), "rotate {rotate} SW: got {:?} want {:?}", px(1, 9), swc);
        }
    }
}

#[cfg(test)]
mod effect_stack_regression_tests {
    use super::*;
    use ner_evaluation::types::{EffectParams, PipelineStage};
    use ner_render_graph::types::EffectOp;
    use std::collections::HashMap;
    use std::sync::Arc;

    /// Every dispatched effect must leave an opaque source visible. The
    /// full-catalog GPU export exposed kinds that turned a red source black.
    #[tokio::test]
    async fn gpu_effects_keep_an_opaque_source_visible() {
        let dev = match GpuDevice::new().await.expect("GpuDevice::new panicked") {
            Some(d) => d,
            None => {
                eprintln!("SKIP effect_stack_regression_tests: no GPU adapter available");
                return;
            }
        };
        let mut exec = RenderGraphExecutor::new(dev);
        let (sw, sh) = (64u32, 32u32);
        let mut rgba = vec![0u8; (sw * sh * 4) as usize];
        for p in rgba.chunks_mut(4) {
            p[0] = 255;
            p[3] = 255;
        }
        let tex = Arc::new(exec.create_render_target(sw, sh, "src").0);
        exec.write_texture_aligned(&tex, &rgba, sw, sh, "src");

        // Move with realistic mid-animation progress and pixel offsets:
        // the old shader treated a 100px offset as 100 UV units -> black.
        let mut move_params = EffectParams::default();
        move_params.move_from_x = -100.0;
        move_params.move_to_x = 0.0;
        move_params.move_progress = 0.5;        // F-08-Alias: plain "edge-glow" is pinned CPU-only now (donor kernel,
        // no generic-shader equivalent); its fi-* sibling below still runs here.
        for &kind in &["posterize", "move", "gaussian-blur", "ocx-fx-halo-edge"] {
            let op = EffectOp {
                effect_id: format!("test_{kind}"),
                kind: kind.to_string(),
                params: if kind == "move" { move_params } else { EffectParams::default() },
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
            };
            let mut prev: HashMap<String, Arc<wgpu::Texture>> = HashMap::new();
            prev.insert("src".to_string(), Arc::clone(&tex));
            let out = exec
                .render_effect_stack("fx", &Port::new("src"), &[op], &prev)
                .unwrap_or_else(|e| panic!("{kind} render failed: {e:?}"));
            let pixels = exec.readback_texture(&out, sw, sh, 0).expect("readback failed");
            assert!(
                pixels.chunks(4).any(|p| p[0] > 0 && p[3] > 0),
                "{kind} produced an entirely black/empty output"
            );
        }
    }
}

// â”€â”€â”€ Parity probe (verification only) â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
//
// Renders a single transition kind at an explicit `progress` against two solid
// source textures (red = outgoing, blue = incoming) and returns the raw RGBA8
// readback. This lets the transition-parity harness compare the native WGSL
// implementation byte-for-byte against the Preview (WebGL TransitionEngine)
// output at the *same* `progress` â€” the only meaningful parity check.

#[cfg(test)]
mod transition_parity_probe_tests {
    use super::*;
    use std::collections::HashMap;
    use std::path::PathBuf;

    const W: u32 = 64;
    const H: u32 = 64;

    fn out_dir() -> PathBuf {
        let d = std::env::var("TRANSITION_PARITY_DIR")
            .unwrap_or_else(|_| "D:/caption-tool-master/verify/frames".to_string());
        let p = PathBuf::from(d);
        std::fs::create_dir_all(&p).ok();
        p
    }

    /// Dump native (WGSL) transition frames for a curated set of kinds at fixed
    /// progress values, so they can be diffed against the Preview (WebGL)
    /// `TransitionEngine` output produced by `verify/capture-preview.mjs`.
    /// Frames written as `<dir>/native_<kind>_<p>.rgba`.
    #[tokio::test]
    async fn dump_native_parity_frames() {
        let dev = match GpuDevice::new().await.expect("GpuDevice::new panicked") {
            Some(d) => d,
            None => {
                eprintln!("SKIP dump_native_parity_frames: no GPU adapter available");
                return;
            }
        };
        let mut exec = RenderGraphExecutor::new(dev);

        // Driven by the authoritative native supported-set (single source of
        // truth for what Rust can render). Native kind names only; kind list is
        // no longer hand-maintained here.
        let kinds = ner_evaluation::types::SUPPORTED_TRANSITION_KINDS;
        let progress = [0.0_f64, 0.25, 0.5, 0.75, 1.0];
        let out = out_dir();
        let params = HashMap::new();

        for &kind in kinds {
            for &p in &progress {
                match exec.render_transition_probe(kind, p, &params, W, H) {
                    Ok(rgba) => {
                        let path = out.join(format!("native_{}_{}.rgba", kind, (p * 100.0) as u32));
                        std::fs::write(&path, &rgba).ok();
                        println!(
                            "[PARITY-NATIVE] wrote {} ({} bytes)",
                            path.display(),
                            rgba.len()
                        );
                    }
                    Err(e) => eprintln!("[PARITY-NATIVE] {}@{} FAILED: {:?}", kind, p, e),
                }
            }
        }
    }
}

#[cfg(test)]
mod effect_shader_validation_tests {
    use super::*;
    use ner_evaluation::types::{EffectParams, PipelineStage};
    use ner_render_graph::types::EffectOp;

    use super::effects::coverage::{ALIAS_KINDS, FAMILY_KINDS};
    use super::effects::shader::LEGACY_SHADER_KINDS;

    /// Every kind the GPU executor advertises: the original 52, the 16
    /// aliases and the 54 family shaders. Derived from the same constants the
    /// dispatcher uses, so a new arm cannot skip naga parsing.
    fn all_effect_kinds() -> Vec<&'static str> {
        let mut kinds = LEGACY_SHADER_KINDS.to_vec();
        kinds.extend_from_slice(ALIAS_KINDS);
        kinds.extend_from_slice(FAMILY_KINDS);
        kinds
    }

    fn op(kind: &str) -> EffectOp {
        EffectOp {
            effect_id: format!("test_{}", kind),
            kind: kind.to_string(),
            params: EffectParams::default(),
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
        }
    }

    #[test]
    fn every_effect_kind_generates_valid_wgsl() {
        let mut failures = Vec::new();
        for &kind in &all_effect_kinds() {
            let source = match RenderGraphExecutor::effect_fragment_shader(&op(kind)) {
                Ok(s) => s,
                Err(e) => {
                    failures.push(format!("{}: generation failed: {:?}", kind, e));
                    continue;
                }
            };
            let module = match naga::front::wgsl::parse_str(&source) {
                Ok(m) => m,
                Err(e) => {
                    failures.push(format!(
                        "{}: parse error: {}",
                        kind,
                        e.emit_to_string(&source)
                    ));
                    continue;
                }
            };
            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::default(),
            );
            if let Err(e) = validator.validate(&module) {
                failures.push(format!(
                    "{}: validation error: {}",
                    kind,
                    e.emit_to_string(&source)
                ));
            }
        }
        assert!(
            failures.is_empty(),
            "invalid effect shaders:\n{}",
            failures.join("\n")
        );
    }

    #[test]
    fn unknown_effect_kind_is_rejected_not_silently_rendered() {
        let err = RenderGraphExecutor::effect_fragment_shader(&op("no-such-effect"));
        assert!(err.is_err(), "unknown kind must bail");
    }
}
