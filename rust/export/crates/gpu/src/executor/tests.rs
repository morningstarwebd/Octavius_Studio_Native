//! Integration and regression tests for GPU executor.

use super::*;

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

    /// One representative kind per `effect_fragment_shader` match arm (each
    /// arm in the CSS-FX family shares one body, but every kind is listed so a
    /// future per-kind arm can never skip validation).
    const ALL_EFFECT_KINDS: &[&str] = &[
        "brightness",
        "contrast",
        "saturate",
        "saturation",
        "hue-rotate",
        "sepia",
        "grayscale",
        "invert",
        "tint",
        "blur",
        "gaussian-blur",
        "sharpen",
        "color-balance",
        "extract",
        "lumetri-color",
        "asc-cdl",
        "brightness-contrast",
        "levels",
        "procamp",
        "posterize",
        "video-limiter",
        "lighting-effects",
        "glow",
        "camera-blur",
        "directional-blur",
        "unsharp-mask",
        "reduce-interlace-flicker",
        "lens-distortion",
        "magnify",
        "mirror",
        "offset",
        "spherize",
        "turbulent-displace",
        "twirl",
        "wave-warp",
        "fi-camera-shake-fx",
        "fi-alpha-fx",
        "fi-blur-fx",
        "fi-vignette-fx",
        "fi-mosaic-fx",
        "fi-rounded-crop-fx",
        "fi-stroke-fx",
        "fi-long-shadow-fx",
        "fi-echo-glow-fx",
        "fi-edge-glow-fx",
        "fi-rgb-split-fx",
        "fi-bokeh-blur-fx",
        "fi-focus-blur-fx",
        "fi-glint-fx",
        "fi-light-leaks-fx",
        "fi-volumetric-rays-fx",
        "fi-wonder-glow-fx",
    ];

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
        for &kind in ALL_EFFECT_KINDS {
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
