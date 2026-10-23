use super::*;


    #[test]
    fn test_twirl_identity_params_leave_pixels_untouched() {
        // Angle 0 and radius 0 are the exact identity (Twirl::new → None).
        let src: Vec<u8> = (0..64 * 36 * 4).map(|i| (i % 251) as u8).collect();
        for (angle, radius) in [(0.0, 100.0), (90.0, 0.0), (0.0, 0.0)] {
            let mut buf = src.clone();
            apply_twirl(&mut buf, 64, 36, angle, radius, 50.0, 50.0);
            assert_eq!(buf, src, "angle={angle} radius={radius} must be identity");
        }
    }

    #[test]
    fn test_twirl_uniform_field_invariant_and_alpha_preserved() {
        // Rotating a flat field preserves color where it samples inside;
        // texels whose source rotates outside the frame go transparent —
        // verbatim donor `warp` (transparent-outside). The interior 8×8 of
        // the 16×16 frame is invariant.
        let mut px = vec![0u8; 16 * 16 * 4];
        for i in 0..256 {
            px[i * 4] = 200;
            px[i * 4 + 1] = 100;
            px[i * 4 + 2] = 50;
            px[i * 4 + 3] = 255;
        }
        let before = px.clone();
        apply_twirl(&mut px, 16, 16, 135.0, 500.0, 50.0, 50.0);
        for y in 4..12 {
            for x in 4..12 {
                let i = (y * 16 + x) * 4;
                assert_eq!(
                    [px[i], px[i + 1], px[i + 2], px[i + 3]],
                    [before[i], before[i + 1], before[i + 2], before[i + 3]],
                    "interior invariant under twirl at ({x},{y})"
                );
            }
        }
        // Corners rotated outside resolve transparent (donor `get_or_clear`).
        assert_eq!(px[3], 0, "corner must go transparent, not smear");
    }

    #[test]
    fn test_twirl_center_pixel_stable_on_odd_canvas() {
        // On an odd-size canvas the center pixel center maps to itself, so a
        // 9×9 gradient keeps its middle texel for any angle.
        let mut px = vec![0u8; 9 * 9 * 4];
        for y in 0..9 {
            for x in 0..9 {
                let i = (y * 9 + x) * 4;
                px[i] = (x * 28) as u8;
                px[i + 1] = (y * 28) as u8;
                px[i + 2] = 128;
                px[i + 3] = 255;
            }
        }
        let middle = (4 * 9 + 4) * 4;
        let expected = [px[middle], px[middle + 1], px[middle + 2], px[middle + 3]];
        apply_twirl(&mut px, 9, 9, 120.0, 500.0, 50.0, 50.0);
        assert_eq!(
            [px[middle], px[middle + 1], px[middle + 2], px[middle + 3]],
            expected,
            "center texel is the fixed point of the warp"
        );
    }

    #[test]
    fn test_twirl_moves_pixels_and_is_deterministic() {
        // A high-contrast quadrant image must change under a strong twirl,
        // and two runs must agree byte-for-byte.
        let mut px = vec![0u8; 32 * 32 * 4];
        for y in 0..32 {
            for x in 0..32 {
                let i = (y * 32 + x) * 4;
                let (r, g) = if x < 16 && y < 16 {
                    (255, 0)
                } else if x >= 16 && y >= 16 {
                    (0, 255)
                } else {
                    (0, 0)
                };
                px[i] = r;
                px[i + 1] = g;
                px[i + 2] = 64;
                px[i + 3] = 255;
            }
        }
        let mut a = px.clone();
        apply_twirl(&mut a, 32, 32, 180.0, 500.0, 50.0, 50.0);
        assert_ne!(a, px, "strong twirl must move pixels");
        let mut b = px.clone();
        apply_twirl(&mut b, 32, 32, 180.0, 500.0, 50.0, 50.0);
        assert_eq!(a, b, "twirl must be deterministic");
        // Interior stays opaque; border texels rotated outside the frame go
        // transparent (donor transparent-outside warp, not alpha damage:
        // every transparent texel samples outside the source rect).
        for y in 8..24 {
            for x in 8..24 {
                assert_eq!(a[(y * 32 + x) * 4 + 3], 255, "interior stays opaque");
            }
        }
    }

    #[test]
    fn test_twirl_effect_dispatch_end_to_end() {
        // Full dispatch path: kind "twirl" with true warp params reaches the
        // vendored kernel (not the CSS approximation).
        let renderer = TimelineRenderer::new(32, 32);
        let mut px = vec![0u8; 32 * 32 * 4];
        for y in 0..32 {
            for x in 0..32 {
                let i = (y * 32 + x) * 4;
                px[i] = if x < 16 { 255 } else { 0 };
                px[i + 1] = if y < 16 { 255 } else { 0 };
                px[i + 2] = 64;
                px[i + 3] = 255;
            }
        }
        let plain = px.clone();
        let effect = EvaluatedEffect {
            effect_id: "e".to_string(),
            kind: "twirl".to_string(),
            params: EffectParams {
                twirl_angle_deg: 180.0,
                twirl_radius_px: 500.0,
                twirl_cx_pct: 50.0,
                twirl_cy_pct: 50.0,
                ..Default::default()
            },
            order: 0,
            technology_family: TechnologyFamily::Native,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
            text: String::new(),
        };
        renderer
            .apply_effects(&mut px, 32, 32, &[effect], 0, "twirl-e2e", false)
            .unwrap();
        assert_ne!(px, plain, "dispatch must apply the real warp");
    }

    fn quadrant_fixture() -> Vec<u8> {
        // 32×32 quadrants: TL red, TR green, BL blue, BR white, opaque.
        let mut px = vec![0u8; 32 * 32 * 4];
        for y in 0..32 {
            for x in 0..32 {
                let i = (y * 32 + x) * 4;
                let (r, g, b) = match (x < 16, y < 16) {
                    (true, true) => (255, 0, 0),
                    (false, true) => (0, 255, 0),
                    (true, false) => (0, 0, 255),
                    (false, false) => (255, 255, 255),
                };
                px[i] = r;
                px[i + 1] = g;
                px[i + 2] = b;
                px[i + 3] = 255;
            }
        }
        px
    }

    #[test]
    fn test_distort_identity_params_are_exact() {
        // Every Batch A kernel must be byte-identical at neutral params.
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            assert_eq!(buf, src);
        };
        run(Box::new(|b| {
            apply_wave_warp(b, 32, 32, 0.0, 120.0, 90.0, 0.0, 0.0)
        }));
        run(Box::new(|b| {
            apply_lens_distortion(b, 32, 32, 0.0, 0.0, 0.0)
        }));
        run(Box::new(|b| apply_spherize(b, 32, 32, 0.0, 0.0, 50.0, 50.0)));
        run(Box::new(|b| apply_offset(b, 32, 32, 0.0, 0.0, 0.0)));
        run(Box::new(|b| {
            apply_magnify(b, 32, 32, 100.0, 50.0, 50.0, 100.0, false, 0.0, 100.0, 0.0)
        }));
        run(Box::new(|b| {
            apply_turbulent_displace(
                b,
                32,
                32,
                0,
                0.0,
                50.0,
                vendor::turbulent::TurbulentOffset::LegacyScalar(0.0),
                1.0,
                0.0,
                false,
                1.0,
                1.0,
                1,
            )
        }));
        run(Box::new(|b| {
            apply_corner_pin(b, 32, 32, [0.0, 0.0, 100.0, 0.0, 100.0, 100.0, 0.0, 100.0]);
        }));
    }

    #[test]
    fn test_blur_keying_identity_params_are_exact() {
        // Every Batch B/C kernel must be byte-identical at neutral params.
        // Keying identity uses an absent key color (magenta) at zero tolerance.
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            assert_eq!(buf, src);
        };
        run(Box::new(|b| {
            apply_bokeh_blur(b, 32, 32, 0.0, 4.0, 0.0, 50.0, 80.0)
        }));
        run(Box::new(|b| {
            apply_channel_blur(b, 32, 32, [0.0, 0.0, 0.0, 0.0], false, 0.0)
        }));
        run(Box::new(|b| apply_compound_blur(b, 32, 32, 0.0, false)));
        run(Box::new(|b| {
            apply_focus_blur(b, 32, 32, 0.0, 50.0, 50.0, 0.0, 0.0, 1000.0, 1000.0, false)
        }));
        run(Box::new(|b| {
            // Spill/choke/soften 0 here: spill rebalances the key channel and
            // cleanup blurs touch edges even at zero tolerance, so neutrality
            // needs all three at 0 (tolerance 0 keeps every fixture color:
            // all sit beyond tol 0.08 from magenta).
            apply_ultra_key(
                b,
                32,
                32,
                [255.0, 0.0, 255.0],
                0.0,
                0.0,
                45.0,
                10.0,
                50.0,
                0.0,
                10.0,
                0.0,
                0.0,
                0.0,
                0.0,
                50.0,
                25.0,
                50.0,
                50.0,
                100.0,
                0.0,
                100.0,
            )
        }));
        run(Box::new(|b| {
            apply_color_key(b, [255.0, 0.0, 255.0], 0.0, 0.0)
        }));
        // Luma identity is threshold 0 / cutoff 0 (keeps every non-black
        // pixel); 100/0 is a real ramp, not a no-op.
        run(Box::new(|b| apply_luma_key(b, 0.0, 0.0)));
    }

    /// THE BLUR FAMILY'S COST, MEASURED.
    ///
    /// WHY THIS EXISTS
    /// ---------------
    /// "The blur effects are not appropriate" and "the preview stalls" can be
    /// the SAME defect. The port had the donor's tap LAYOUT but not the
    /// donor's ALGORITHM:
    ///
    ///   - the donor's Gaussian is THREE BOX PASSES PER AXIS - "O(1) per
    ///     pixel for any radius" (donor `crates/render/src/effects.rs:775-779`)
    ///     - and the port used a direct `2r+1` tap convolution, so its cost
    ///     grew with the radius;
    ///   - the donor's bokeh "large radii run on a reduced image" (donor
    ///     `crates/render/src/vfx/blur.rs:33-37`) - and the port gathered at
    ///     full resolution with the full radius, 625 taps per pixel.
    ///
    /// The wall-clock budget below is deliberately LOOSE: `cargo test` builds
    /// at opt-level 0, so the same kernel is roughly 12x slower in a debug
    /// test than in the shipped binary. The bound catches the SECONDS class
    /// (the bug) without depending on the build profile. The ALGORITHMIC
    /// properties - the ones that must not regress - are asserted separately
    /// and exactly.
    #[test]
    fn the_blur_family_cost_is_bounded_at_preview_resolution() {
        // A 30 fps frame budget in RELEASE; the debug build is ~15-25x
        // slower, so the bound is set to catch the SECONDS class, not the
        // budget. The RELEASE figures at the preview raster are ~7-22 ms per
        // kernel, well inside a frame.
        //
        // The ALGORITHMIC regressions are asserted exactly elsewhere:
        // `the_donor_box_pass_beats_the_direct_convolution` (the Gaussian)
        // and `the_bokeh_gather_runs_on_a_reduced_image_like_the_donor`
        // (the bokeh). This bound is the coarse net.
        for (label, w, h, bound_ms) in [
            ("preview-180x320", 180u32, 320u32, 1_200u128),
            ("preview-720x1280", 720, 1280, 8_000),
        ] {
            let len = (w as usize) * (h as usize) * 4;

            let mut px = vec![128u8; len];
            let t0 = std::time::Instant::now();
            apply_bokeh_blur(&mut px, w, h, 60.0, 0.0, 0.0, 50.0, 80.0);
            let bokeh = t0.elapsed();

            let mut px = vec![128u8; len];
            let t0 = std::time::Instant::now();
            apply_channel_blur(&mut px, w, h, [100.0, 100.0, 100.0, 0.0], false, 0.0);
            let channel = t0.elapsed();

            let mut px = vec![128u8; len];
            let t0 = std::time::Instant::now();
            apply_compound_blur(&mut px, w, h, 60.0, false);
            let compound = t0.elapsed();

            let mut px = vec![128u8; len];
            let t0 = std::time::Instant::now();
            apply_focus_blur(&mut px, w, h, 60.0, 50.0, 50.0, 0.0, 0.0, 100.0, 40.0, false);
            let focus = t0.elapsed();

            println!(
                "{label}: bokeh={:?} channel={:?} compound={:?} focus={:?}",
                bokeh, channel, compound, focus
            );

            assert!(
                bokeh.as_millis() < bound_ms,
                "{label}: bokeh took {bokeh:?} - the donor's iris gather must run \
                 on a REDUCED image (donor `vfx/blur.rs:33-37`), not at full \
                 radius"
            );
            assert!(
                focus.as_millis() < bound_ms,
                "{label}: focus blur took {focus:?}"
            );
            assert!(
                channel.as_millis() < bound_ms,
                "{label}: channel blur took {channel:?}"
            );
            assert!(
                compound.as_millis() < bound_ms,
                "{label}: compound blur took {compound:?}"
            );
        }
    }

    /// THE DONOR'S LARGE-RADIUS RULE, EXACTLY.
    ///
    /// The donor halves the working image until the EFFECTIVE radius is 12 px
    /// or less, never below an 8x8 working image (donor `vfx/blur.rs:33-37`).
    /// This is what makes the iris gather affordable: 60 px becomes 7.5 px on
    /// an eighth-scale image, so 289 taps per pixel over 1/64th of the
    /// pixels instead of 625 taps per pixel over all of them.
    #[test]
    fn the_bokeh_gather_runs_on_a_reduced_image_like_the_donor() {
        // radius 60 at 180x320 -> halve until 60/down <= 12.
        let (w, h, down) = bokeh_work_size(180, 320, 60.0);
        assert!(
            60.0 / down <= 12.0 + f32::EPSILON,
            "the effective radius must be 12 or less, got {}",
            60.0 / down
        );
        assert!(down >= 4.0, "a 60 px radius must be reduced, got down={down}");
        assert!(w >= 8 && h >= 8, "the working image must stay usable: {w}x{h}");

        // A radius already under the threshold is NOT reduced.
        let (w, h, down) = bokeh_work_size(180, 320, 6.0);
        assert_eq!(down, 1.0, "a small radius needs no reduction");
        assert_eq!((w, h), (180, 320));

        // The donor's loop condition tests the CURRENT work size, so an 8x8
        // input halves once (to 4x4) and the loop then stops. The port
        // reproduces that exactly.
        let (w, h, down) = bokeh_work_size(8, 8, 60.0);
        assert_eq!(down, 2.0, "an 8x8 input halves once, as the donor does");
        assert_eq!((w, h), (4, 4), "the working image is the halved one");
    }

    fn dispatch_one(kind: &str, params: EffectParams) {
        // Full dispatch path: `apply_effects` must route `kind` to the real
        // kernel (not a no-op) — pixels must change on the quadrant fixture.
        let renderer = TimelineRenderer::new(32, 32);
        let mut px = quadrant_fixture();
        let effect = EvaluatedEffect {
            effect_id: "e".to_string(),
            kind: kind.to_string(),
            params,
            order: 0,
            technology_family: TechnologyFamily::Native,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
            text: String::new(),
        };
        renderer
            .apply_effects(&mut px, 32, 32, &[effect], 0, "batch-bc-e2e", false)
            .unwrap();
        assert_ne!(px, quadrant_fixture(), "{kind} dispatch must change pixels");
    }

    #[test]
    fn test_blur_keying_dispatch_end_to_end() {
        // Bokeh over quadrant edges: taps reach across the quadrant boundary.
        dispatch_one(
            "bokeh-blur",
            EffectParams {
                bokeh_amount: 12.0,
                bokeh_shape: 0.0,
                bokeh_highlight: 0.0,
                bokeh_threshold: 80.0,
                ..Default::default()
            },
        );
        // Channel: red-only blur bleeds red across the vertical boundary.
        dispatch_one(
            "channel-blur",
            EffectParams {
                channel_blur: [30.0, 0.0, 0.0, 0.0],
                ..Default::default()
            },
        );
        // Compound: own-luminance variable blur (white quadrant blurs most).
        dispatch_one(
            "compound-blur",
            EffectParams {
                compound_max: 60.0,
                ..Default::default()
            },
        );
        // Focus: tiny center, huge feather — edges blur, center holds shape
        // but the test only needs proof the kernel ran through dispatch.
        dispatch_one(
            "focus-blur",
            EffectParams {
                focus_amount: 60.0,
                focus_cx_pct: 50.0,
                focus_cy_pct: 50.0,
                focus_size_px: 2.0,
                focus_feather_px: 40.0,
                ..Default::default()
            },
        );
        // Ultra: default green key removes the green quadrant.
        dispatch_one(
            "ultra-key",
            EffectParams {
                ultra_key_color: [0.0, 204.0, 51.0],
                ultra_transparency: 45.0,
                ultra_highlight: 10.0,
                ultra_shadow: 50.0,
                ultra_tolerance: 50.0,
                ultra_pedestal: 10.0,
                ultra_choke: 0.0,
                ultra_soften: 0.0,
                ultra_spill: 0.0,
                ..Default::default()
            },
        );
        // Color key: pure blue key removes the blue quadrant.
        dispatch_one(
            "color-key",
            EffectParams {
                color_key_color: [0.0, 0.0, 255.0],
                color_tolerance: 100.0,
                color_feather: 10.0,
                ..Default::default()
            },
        );
        // Luma: threshold 50 / cutoff 10 — mid-tones partially key.
        dispatch_one(
            "luma-key",
            EffectParams {
                luma_threshold: 50.0,
                luma_cutoff: 10.0,
                ..Default::default()
            },
        );
    }

    #[test]
    fn test_wave1_identity_params_are_exact() {
        // Every Wave 1 kernel must be byte-identical at neutral params.
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            assert_eq!(buf, src);
        };
        // Black & white has no neutral (it always grays); covered by the
        // dispatch test below.
        run(Box::new(|b| apply_gamma_correction(b, 10.0)));
        run(Box::new(|b| {
            apply_channel_mix(
                b,
                [
                    100.0, 0.0, 0.0, 0.0, 0.0, 100.0, 0.0, 0.0, 0.0, 0.0, 100.0, 0.0,
                ],
                false,
            )
        }));
        run(Box::new(|b| {
            // Reversed with similarity 0 keeps every pixel (nothing is
            // within distance 0 of magenta, reversed keeps all).
            apply_color_pass(b, [255.0, 0.0, 255.0], 0.0, true)
        }));
        run(Box::new(|b| {
            apply_color_replace(b, 0.0, false, [255.0, 0.0, 255.0], [0.0, 0.0, 255.0])
        }));
        run(Box::new(|b| {
            apply_alpha_adjust(b, 100.0, false, false, false)
        }));
        // Double flip is identity (each single flip is verified by swap tests).
        run(Box::new(|b| {
            apply_hflip(b, 32, 32);
            apply_hflip(b, 32, 32);
        }));
        run(Box::new(|b| {
            apply_vflip(b, 32, 32);
            apply_vflip(b, 32, 32);
        }));
        // Logo cutout identity: black background at threshold 0 — every
        // fixture pixel differs fully from black, so all survive exactly.
        run(Box::new(|b| {
            apply_logo_cutout(b, 1.0, [0.0, 0.0, 0.0], 0.0, 10.0, false, false)
        }));
    }

    #[test]
    fn test_wave1_dispatch_end_to_end() {
        // Black & white: quadrants become gray.
        dispatch_one("black-white", EffectParams::default());
        // Gamma 20 (exponent 2) on mid-tones: saturated primaries are fixed
        // points of any gamma, so this needs its own mid-tone buffer.
        {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = vec![0u8; 32 * 32 * 4];
            for p in px.chunks_exact_mut(4) {
                p[0] = 180;
                p[1] = 90;
                p[2] = 45;
                p[3] = 255;
            }
            let effect = EvaluatedEffect {
                effect_id: "e".to_string(),
                kind: "gamma-correction".to_string(),
                params: EffectParams {
                    gamma_value: 20.0,
                    ..Default::default()
                },
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "gamma-e2e", false)
                .unwrap();
            // 180^2 → 127, 90^2 → 31, 45^2 → 7 (in 0..255).
            assert_eq!((px[0], px[1], px[2]), (127, 31, 7));
        }
        // Channel mix: swap red/blue rows.
        dispatch_one(
            "channel-mix",
            EffectParams {
                mix_matrix: [
                    0.0, 0.0, 100.0, 0.0, 0.0, 100.0, 0.0, 0.0, 100.0, 0.0, 0.0, 0.0,
                ],
                ..Default::default()
            },
        );
        // Color pass: keep red only.
        dispatch_one(
            "color-pass",
            EffectParams {
                pass_key_color: [255.0, 0.0, 0.0],
                pass_similarity: 10.0,
                ..Default::default()
            },
        );
        // Color replace: red becomes blue (solid).
        dispatch_one(
            "color-replace",
            EffectParams {
                replace_similarity: 100.0,
                replace_solid: true,
                replace_target: [255.0, 0.0, 0.0],
                replace_color: [0.0, 0.0, 255.0],
                ..Default::default()
            },
        );
        // Alpha adjust: halve opacity.
        dispatch_one(
            "alpha-adjust",
            EffectParams {
                alpha_opacity: 50.0,
                ..Default::default()
            },
        );
        // Flips swap halves on the quadrant fixture.
        dispatch_one("horizontal-flip", EffectParams::default());
        dispatch_one("vertical-flip", EffectParams::default());
        // Logo cutout on white: white quadrant keys out.
        dispatch_one(
            "logo-cutout",
            EffectParams {
                logo_bg: 0.0,
                logo_color: [255.0, 255.0, 255.0],
                logo_threshold: 5.0,
                logo_softness: 10.0,
                logo_unmult: true,
                ..Default::default()
            },
        );
    }

    #[test]
    fn test_wave3_stylize_identity_params_are_exact() {
        // Kernels that early-return at neutral params are byte-identical.
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            assert_eq!(buf, src);
        };
        // No stroke length and no brush size: nothing sampled.
        run(Box::new(|b| {
            apply_brush_strokes(b, 32, 32, 135.0, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0)
        }));
        // Zero border: donor early return.
        run(Box::new(|b| {
            apply_roughen_edges(
                b,
                32,
                32,
                0.0,
                [204.0, 128.0, 51.0],
                0.0,
                1.0,
                100.0,
                100.0,
                0.0,
                0.0,
                0.0,
                2.0,
                0.0,
                0.0,
            )
        }));
        // Closed strobe gate: kernel skips.
        run(Box::new(|b| {
            apply_strobe(b, false, [255.0, 255.0, 255.0], 0.0)
        }));
        // Zero stroke width: donor early return.
        run(Box::new(|b| {
            apply_stroke(b, 32, 32, [255.0, 255.0, 255.0], 0.0, 0.0, 100.0, false)
        }));
    }

    #[test]
    fn test_wave3_linear_kernels_hold_neutral_within_roundtrip() {
        // Kernels that run through linear-light space pick up at most ±1
        // per channel from the sRGB roundtrip at neutral params.
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            let max: u8 = buf
                .iter()
                .zip(src.iter())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            assert!(max <= 1, "roundtrip drift {max} exceeds ±1");
        };
        // Zero relief: no offset, zero luma difference.
        run(Box::new(|b| {
            apply_color_emboss(b, 32, 32, 45.0, 0.0, 100.0, 0.0)
        }));
        // Full blend with original: output equals input.
        run(Box::new(|b| apply_find_edges(b, 32, 32, false, 100.0)));
    }

    #[test]
    fn test_wave3_stylize_dispatch_end_to_end() {
        // Brush strokes average neighbourhoods: quadrant edges move.
        dispatch_one(
            "brush-strokes",
            EffectParams {
                brush_angle_deg: 135.0,
                brush_size: 2.0,
                brush_length: 10.0,
                brush_density: 1.0,
                brush_randomness: 1.0,
                brush_surface: 0.0,
                brush_blend: 0.0,
                ..Default::default()
            },
        );
        // Emboss relief picks up the quadrant edges.
        dispatch_one(
            "color-emboss",
            EffectParams {
                emboss_dir_deg: 45.0,
                emboss_relief: 1.0,
                emboss_contrast: 100.0,
                emboss_blend: 0.0,
                ..Default::default()
            },
        );
        // Roughen erodes alpha edges: cut the fixture in half first, so
        // the depth gradient at the cut drives visible erosion.
        {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = quadrant_fixture();
            for y in 0..32 {
                for x in 0..16 {
                    px[(y * 32 + x) * 4 + 3] = 0;
                }
            }
            let effect = EvaluatedEffect {
                effect_id: "e".to_string(),
                kind: "roughen-edges".to_string(),
                params: EffectParams {
                    rough_edge_type: 0.0,
                    rough_edge_color: [204.0, 128.0, 51.0],
                    rough_border_px: 8.0,
                    rough_sharp: 1.0,
                    rough_influence: 100.0,
                    rough_scale_pct: 100.0,
                    rough_stretch: 0.0,
                    rough_off_x: 0.0,
                    rough_off_y: 0.0,
                    rough_complexity: 2.0,
                    rough_evolution_deg: 0.0,
                    rough_seed: 0.0,
                    ..Default::default()
                },
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            let before = px.clone();
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "roughen-e2e", false)
                .unwrap();
            assert_ne!(px, before, "roughen dispatch must erode the cut edge");
        }
        // Mosaic blocks the quadrants (7 blocks tile across the 16px
        // seam; 10 would align exactly with it and stay invisible).
        dispatch_one(
            "mosaic",
            EffectParams {
                mosaic_bx: 7.0,
                mosaic_by: 7.0,
                mosaic_soft: 0.0,
                ..Default::default()
            },
        );
        // Find edges: Sobel response at the quadrant boundaries.
        dispatch_one(
            "find-edges",
            EffectParams {
                edge_invert: false,
                edge_blend: 0.0,
                ..Default::default()
            },
        );
        // Strobe gate open: full recolour toward white.
        dispatch_one(
            "strobe",
            EffectParams {
                strobe_color: [255.0, 255.0, 255.0],
                strobe_blend: 0.0,
                strobe_on: true,
                ..Default::default()
            },
        );
        // Stroke needs an alpha edge inside the frame: clear the left half,
        // outline the cut with an inside stroke.
        {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = quadrant_fixture();
            for y in 0..32 {
                for x in 0..16 {
                    px[(y * 32 + x) * 4 + 3] = 0;
                }
            }
            let effect = EvaluatedEffect {
                effect_id: "e".to_string(),
                kind: "stroke".to_string(),
                params: EffectParams {
                    stroke_color: [255.0, 255.0, 255.0],
                    stroke_width_px: 4.0,
                    stroke_position: 2.0,
                    stroke_opacity: 100.0,
                    stroke_only: false,
                    ..Default::default()
                },
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            let before = px.clone();
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "stroke-e2e", false)
                .unwrap();
            assert_ne!(px, before, "stroke dispatch must paint the cut edge");
        }
        // Mosaic is deterministic across runs.
        let mut a = quadrant_fixture();
        let mut b = quadrant_fixture();
        apply_mosaic(&mut a, 32, 32, 7.0, 7.0, 50.0);
        apply_mosaic(&mut b, 32, 32, 7.0, 7.0, 50.0);
        assert_eq!(a, b);
        assert_ne!(a, quadrant_fixture());
    }

    #[test]
    fn test_wave3_batch4_dispatch_end_to_end() {
        // vendor/color.rs: vignette darkens the frame corners.
        dispatch_one(
            "vignette",
            EffectParams {
                vignette_amount: -100.0,
                vignette_midpoint: 50.0,
                vignette_roundness: 0.0,
                vignette_feather: 100.0,
                vignette_color: [0.0, 0.0, 0.0],
                ..Default::default()
            },
        );
        // Cineon log→linear remaps intermediate code values (the quadrant
        // fixture is pure 0/1, which the density maps back to itself, so this
        // case uses a ramp where the remap is visible).
        {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = vec![0u8; 32 * 32 * 4];
            for y in 0..32 {
                for x in 0..32 {
                    let i = (y * 32 + x) * 4;
                    px[i] = (x * 8) as u8;
                    px[i + 1] = (x * 8) as u8;
                    px[i + 2] = (x * 8) as u8;
                    px[i + 3] = 255;
                }
            }
            let before = px.clone();
            let effect = EvaluatedEffect {
                effect_id: "e".into(),
                kind: "cineon-converter".to_string(),
                params: EffectParams {
                    cineon_mode: 0.0,
                    cineon_black10: 95.0,
                    cineon_white10: 685.0,
                    cineon_black_internal: 0.0,
                    cineon_white_internal: 255.0,
                    cineon_gamma: 1.7,
                    cineon_rolloff: 20.0,
                    ..Default::default()
                },
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "b4-cineon-e2e", false)
                .unwrap();
            assert_ne!(px, before, "cineon-converter dispatch must change pixels");
        }
        // Noise grain shifts the frame pixels (amount > 0, so never a no-op).
        dispatch_one(
            "noise",
            EffectParams {
                noise_amount: 100.0,
                noise_colored: true,
                noise_clip: true,
                noise_grain_size: 2.0,
                noise_t: 0.5,
                ..Default::default()
            },
        );
        // vendor/rounded_crop.rs: cropping shrinks the opaque bbox.
        dispatch_one(
            "rounded-crop",
            EffectParams {
                rp_left: 10.0,
                rp_top: 10.0,
                rp_right: 10.0,
                rp_bottom: 10.0,
                rp_radius: 4.0,
                rp_feather: 1.0,
                rp_border: 0.0,
                rp_border_color: [255.0, 255.0, 255.0],
                ..Default::default()
            },
        );
        // vendor/clone.rs: 2×2 grid resamples the frame.
        dispatch_one(
            "clone",
            EffectParams {
                clone_columns: 2.0,
                clone_rows: 2.0,
                clone_gap: 0.0,
                clone_mirror: false,
                ..Default::default()
            },
        );
        // vendor/auto_align.rs: aligning to the left edge moves content that
        // does not already touch it. The quadrant fixture is fully opaque and
        // full-frame, so the bbox is the whole frame and the translate is 0;
        // use an inset content bbox instead.
        {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = quadrant_fixture();
            // Inset the content: clear a 6px transparent gutter all round.
            for y in 0..32 {
                for x in 0..32 {
                    if y < 6 || y >= 26 || x < 6 || x >= 26 {
                        let i = (y * 32 + x) * 4;
                        px[i] = 0;
                        px[i + 1] = 0;
                        px[i + 2] = 0;
                        px[i + 3] = 0;
                    }
                }
            }
            let before = px.clone();
            let effect = EvaluatedEffect {
                effect_id: "e".into(),
                kind: "auto-align".to_string(),
                params: EffectParams {
                    aa_horizontal: 1.0,
                    aa_vertical: 1.0,
                    aa_margin_x: 0.0,
                    aa_margin_y: 0.0,
                    ..Default::default()
                },
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "b4-align-e2e", false)
                .unwrap();
            assert_ne!(px, before, "auto-align dispatch must move the content");
        }
    }

    #[test]
    fn test_wave3_batch4_neutral_params_are_noops() {
        // Every Batch 4 effect must be a byte-exact no-op at neutral params,
        // matching the registry defaults the panel ships with.
        let src = quadrant_fixture();
        let cases: Vec<(&str, EffectParams)> = vec![
            (
                "vignette",
                EffectParams {
                    vignette_amount: 0.0,
                    ..Default::default()
                },
            ),
            (
                "noise",
                EffectParams {
                    noise_amount: 0.0,
                    ..Default::default()
                },
            ),
            (
                "clone",
                EffectParams {
                    clone_columns: 1.0,
                    clone_rows: 1.0,
                    ..Default::default()
                },
            ),
            (
                "auto-align",
                EffectParams {
                    aa_horizontal: 0.0,
                    aa_vertical: 0.0,
                    ..Default::default()
                },
            ),
        ];
        for (kind, params) in cases {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = src.clone();
            let effect = EvaluatedEffect {
                effect_id: "e".into(),
                kind: kind.to_string(),
                params,
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "b4-neutral", false)
                .unwrap();
            assert_eq!(px, src, "{kind} must be a no-op at neutral params");
        }
        // A full-frame crop with no feather and no border is also a no-op.
        let renderer = TimelineRenderer::new(32, 32);
        let mut px = src.clone();
        let effect = EvaluatedEffect {
            effect_id: "e".into(),
            kind: "rounded-crop".to_string(),
            params: EffectParams {
                rp_left: 0.0,
                rp_top: 0.0,
                rp_right: 0.0,
                rp_bottom: 0.0,
                rp_radius: 0.0,
                rp_feather: 0.0,
                rp_border: 0.0,
                rp_border_color: [0.0, 0.0, 0.0],
                ..Default::default()
            },
            order: 0,
            technology_family: TechnologyFamily::Native,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
            text: String::new(),
        };
        renderer
            .apply_effects(&mut px, 32, 32, &[effect], 0, "b4-rc-neutral", false)
            .unwrap();
        assert_eq!(px, src, "rounded-crop must be a no-op at a full frame");
    }

    #[test]
    fn test_wave3_lights_identity_params_hold_within_roundtrip() {
        // Zero intensity adds zero light; RGB split early-returns at zero
        // amount. Linear-space kernels hold within the sRGB roundtrip.
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            let max: u8 = buf
                .iter()
                .zip(src.iter())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            assert!(max <= 1, "roundtrip drift {max} exceeds ±1");
        };
        run(Box::new(|b| {
            apply_echo_glow(
                b,
                32,
                32,
                60.0,
                4.0,
                12.0,
                1.8,
                0.0,
                50.0,
                [255.0, 217.0, 153.0],
            )
        }));
        run(Box::new(|b| {
            apply_edge_glow(b, 32, 32, 20.0, 2.0, 10.0, 0.0, [77.0, 204.0, 255.0], false)
        }));
        run(Box::new(|b| {
            apply_glint(
                b,
                32,
                32,
                75.0,
                1.0,
                60.0,
                45.0,
                0.0,
                [255.0, 255.0, 255.0],
                0.0,
            )
        }));
        run(Box::new(|b| {
            apply_light_leaks(
                b,
                32,
                32,
                [255.0, 115.0, 26.0],
                [255.0, 38.0, 89.0],
                0.0,
                100.0,
                30.0,
                0.0,
                0.0,
                0.0,
            )
        }));
        run(Box::new(|b| {
            apply_volumetric_rays(
                b,
                32,
                32,
                50.0,
                25.0,
                100.0,
                50.0,
                100.0,
                [255.0, 242.0, 204.0],
                false,
            )
        }));
        run(Box::new(|b| {
            apply_wonder_glow(
                b,
                32,
                32,
                60.0,
                25.0,
                0.0,
                100.0,
                false,
                [255.0, 204.0, 128.0],
                false,
            )
        }));
        run(Box::new(|b| {
            apply_lens_flare(
                b,
                32,
                32,
                50.0,
                50.0,
                0.0,
                0.0,
                0.0,
                [255.0, 230.0, 191.0],
                100.0,
                3.0,
            )
        }));
        // Zero amount early-returns: byte-exact.
        let mut buf = src.clone();
        apply_rgb_split(&mut buf, 32, 32, false, 0.0, 0.0, 50.0, 50.0, 0.0);
        assert_eq!(buf, src);
    }

    #[test]
    fn test_wave3_lights_dispatch_end_to_end() {
        // Echo glow blooms the white quadrant.
        dispatch_one(
            "echo-glow",
            EffectParams {
                echo_threshold: 60.0,
                echo_count: 4.0,
                echo_radius_px: 12.0,
                echo_spread: 1.8,
                echo_intensity: 100.0,
                echo_decay: 50.0,
                echo_color: [255.0, 217.0, 153.0],
                ..Default::default()
            },
        );
        // Edge glow fires on the quadrant seams.
        dispatch_one(
            "edge-glow",
            EffectParams {
                edge_threshold: 20.0,
                edge_width_px: 2.0,
                edge_radius_px: 10.0,
                edge_intensity: 150.0,
                edge_color: [77.0, 204.0, 255.0],
                edge_only: false,
                ..Default::default()
            },
        );
        // Glint streaks from the white quadrant.
        dispatch_one(
            "glint",
            EffectParams {
                glint_threshold: 75.0,
                glint_rays: 1.0,
                glint_length_px: 60.0,
                glint_rotation_deg: 45.0,
                glint_intensity: 100.0,
                glint_color: [255.0, 255.0, 255.0],
                glint_colorize: 0.0,
                ..Default::default()
            },
        );
        // Light leaks wash the frame (frozen clock at t=0).
        dispatch_one(
            "light-leaks",
            EffectParams {
                leaks_c1: [255.0, 115.0, 26.0],
                leaks_c2: [255.0, 38.0, 89.0],
                leaks_intensity: 70.0,
                leaks_scale_pct: 100.0,
                leaks_direction_deg: 30.0,
                leaks_t: 0.0,
                leaks_seed: 0.0,
                leaks_mode: 0.0,
                ..Default::default()
            },
        );
        // RGB split shifts red/blue apart.
        dispatch_one(
            "rgb-split",
            EffectParams {
                rgb_radial: false,
                rgb_amount_px: 10.0,
                rgb_angle_deg: 0.0,
                rgb_cx_pct: 50.0,
                rgb_cy_pct: 50.0,
                rgb_blend: 0.0,
                ..Default::default()
            },
        );
        // Volumetric rays from the upper-center source.
        dispatch_one(
            "volumetric-rays",
            EffectParams {
                vol_cx_pct: 50.0,
                vol_cy_pct: 25.0,
                vol_threshold: 60.0,
                vol_length_pct: 50.0,
                vol_intensity: 100.0,
                vol_color: [255.0, 242.0, 204.0],
                vol_only: false,
                ..Default::default()
            },
        );
        // Wonder glow blooms highlights.
        dispatch_one(
            "wonder-glow",
            EffectParams {
                wonder_threshold: 60.0,
                wonder_radius_px: 25.0,
                wonder_intensity: 100.0,
                wonder_saturation: 100.0,
                wonder_use_color: false,
                wonder_color: [255.0, 204.0, 128.0],
                wonder_screen: false,
                ..Default::default()
            },
        );
        // Lens flare cores at the frame center.
        dispatch_one(
            "lens-flare",
            EffectParams {
                flare_cx_pct: 50.0,
                flare_cy_pct: 50.0,
                flare_brightness: 100.0,
                flare_blend: 0.0,
                flare_lens_type: 0.0,
                flare_color: [255.0, 230.0, 191.0],
                flare_size_pct: 100.0,
                flare_ghosts: 3.0,
                ..Default::default()
            },
        );
    }

    #[test]
    fn test_wave3_batch3_identity_params_hold_within_roundtrip() {
        // Neutral params hold the frame within the sRGB roundtrip; long
        // shadow early-returns at zero length (byte-exact).
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            let max: u8 = buf
                .iter()
                .zip(src.iter())
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            assert!(max <= 1, "roundtrip drift {max} exceeds ±1");
        };
        // Full blend with original: output equals input.
        run(Box::new(|b| {
            apply_gradient(
                b,
                32,
                32,
                50.0,
                0.0,
                [0.0, 0.0, 0.0],
                50.0,
                100.0,
                [255.0, 255.0, 255.0],
                0.0,
                0.0,
                50.0,
                100.0,
            )
        }));
        // Zero opacity fill: output equals input.
        run(Box::new(|b| {
            apply_four_color_gradient(
                b,
                32,
                32,
                [255.0, 255.0, 0.0],
                [0.0, 255.0, 0.0],
                [255.0, 0.0, 255.0],
                [0.0, 0.0, 255.0],
                100.0,
                0.0,
            )
        }));
        // Unshifted drop shadow hides exactly under opaque content.
        run(Box::new(|b| {
            apply_drop_shadow(b, 32, 32, [0.0, 0.0, 0.0], 50.0, 135.0, 0.0, 0.0, false)
        }));
        // Zero swivel/tilt/distance: identity map, transparent sampling.
        run(Box::new(|b| apply_basic_3d(b, 32, 32, 0.0, 0.0, 0.0)));
        // Zero length early-returns: byte-exact.
        let mut buf = src.clone();
        apply_long_shadow(
            &mut buf,
            32,
            32,
            135.0,
            0.0,
            [0.0, 0.0, 0.0],
            50.0,
            true,
            false,
        );
        assert_eq!(buf, src);
    }

    #[test]
    fn test_wave3_batch3_dispatch_end_to_end() {
        // Gradient ramp replaces the quadrants.
        dispatch_one(
            "gradient",
            EffectParams {
                grad_start_x_pct: 50.0,
                grad_start_y_pct: 0.0,
                grad_start_color: [0.0, 0.0, 0.0],
                grad_end_x_pct: 50.0,
                grad_end_y_pct: 100.0,
                grad_end_color: [255.0, 255.0, 255.0],
                grad_shape: 0.0,
                grad_scatter: 0.0,
                grad_midpoint: 50.0,
                grad_blend: 0.0,
                ..Default::default()
            },
        );
        // Four-color fill replaces the quadrants.
        dispatch_one(
            "four-color-gradient",
            EffectParams {
                four_c1: [255.0, 255.0, 0.0],
                four_c2: [0.0, 255.0, 0.0],
                four_c3: [255.0, 0.0, 255.0],
                four_c4: [0.0, 0.0, 255.0],
                four_blend: 100.0,
                four_opacity: 100.0,
                ..Default::default()
            },
        );
        // Long shadow spills into a cleared half (angle 135: down-right).
        {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = quadrant_fixture();
            for y in 0..32 {
                for x in 16..32 {
                    px[(y * 32 + x) * 4 + 3] = 0;
                }
            }
            let effect = EvaluatedEffect {
                effect_id: "e".to_string(),
                kind: "long-shadow".to_string(),
                params: EffectParams {
                    long_angle_deg: 135.0,
                    long_length_px: 100.0,
                    long_color: [0.0, 0.0, 0.0],
                    long_opacity: 50.0,
                    long_fade: true,
                    long_only: false,
                    ..Default::default()
                },
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            let before = px.clone();
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "longshadow-e2e", false)
                .unwrap();
            assert_ne!(px, before, "long-shadow must spill into the cut half");
        }
        // Drop shadow shifts into a cleared half.
        {
            let renderer = TimelineRenderer::new(32, 32);
            let mut px = quadrant_fixture();
            for y in 0..32 {
                for x in 16..32 {
                    px[(y * 32 + x) * 4 + 3] = 0;
                }
            }
            let effect = EvaluatedEffect {
                effect_id: "e".to_string(),
                kind: "drop-shadow".to_string(),
                params: EffectParams {
                    drop_color: [0.0, 0.0, 0.0],
                    drop_opacity: 50.0,
                    drop_direction_deg: 135.0,
                    drop_distance_px: 5.0,
                    drop_softness: 0.0,
                    drop_only: false,
                    ..Default::default()
                },
                order: 0,
                technology_family: TechnologyFamily::Native,
                pipeline_stage: PipelineStage::PreCrop,
                masks: Vec::new(),
                text: String::new(),
            };
            let before = px.clone();
            renderer
                .apply_effects(&mut px, 32, 32, &[effect], 0, "dropshadow-e2e", false)
                .unwrap();
            assert_ne!(px, before, "drop-shadow must shift into the cut half");
        }
        // Basic 3D swivel warps the quadrants with transparent wedges.
        dispatch_one(
            "basic-3d",
            EffectParams {
                basic_swivel_deg: 30.0,
                basic_tilt_deg: 0.0,
                basic_distance: 0.0,
                ..Default::default()
            },
        );
    }

    #[test]
    fn test_transform_presets_identity_params_are_exact() {
        // Every transform preset must be byte-identical at neutral params.
        let src = quadrant_fixture();
        let run = |mut f: Box<dyn FnMut(&mut Vec<u8>)>| {
            let mut buf = src.clone();
            f(&mut buf);
            assert_eq!(buf, src);
        };
        run(Box::new(|b| {
            apply_grow_shrink(b, 32, 32, 100.0, 50.0, 50.0)
        }));
        run(Box::new(|b| apply_spin(b, 32, 32, 0.0, 50.0, 50.0, 100.0)));
        run(Box::new(|b| {
            apply_move_fx(b, 32, 32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)
        }));
        run(Box::new(|b| {
            apply_rotate_3d(b, 32, 32, 0.0, 0.0, 0.0, 0.0, 50.0, false)
        }));
        // Spacer with zero margins maps 1:1 (box = frame, radius 0, no fill).
        run(Box::new(|b| {
            apply_spacer(
                b,
                32,
                32,
                0.0,
                0.0,
                0.0,
                0.0,
                true,
                0.0,
                false,
                [0.0, 0.0, 0.0],
            )
        }));
    }

    #[test]
    fn test_grow_scales_about_center_and_keeps_alpha() {
        // 200% scale about the center: the center pixel survives, corners
        // come from inside the frame (f32 pipeline, so no byte-identity).
        let mut px = quadrant_fixture();
        apply_grow_shrink(&mut px, 32, 32, 200.0, 50.0, 50.0);
        // Center pixel of the top-left quadrant is red, still red.
        let mid = (8 * 32 + 8) * 4;
        assert_eq!((px[mid], px[mid + 1], px[mid + 2]), (255, 0, 0));
        assert_eq!(px[mid + 3], 255);
        // Shrinking (s<1) samples beyond the source: transparent corners.
        let mut sm = quadrant_fixture();
        apply_grow_shrink(&mut sm, 32, 32, 50.0, 50.0, 50.0);
        assert_eq!(sm[3], 0, "corner must become transparent");
    }

    #[test]
    fn test_rotate_3d_hide_back_clears_frame() {
        // Tilt past 90° with hide-back: donor fills the frame transparent.
        let mut px = quadrant_fixture();
        apply_rotate_3d(&mut px, 32, 32, 0.0, 120.0, 0.0, 0.0, 50.0, true);
        assert!(px.iter().all(|&v| v == 0), "frame must clear");
    }

    #[test]
    fn test_spacer_insets_and_fills() {
        // Uniform 8px margins on a 32px frame: box 16x16 centered, scaled
        // to fit → scale 0.5, drawn 16x16 at (8,8). Corners go transparent.
        let mut px = quadrant_fixture();
        apply_spacer(
            &mut px,
            32,
            32,
            8.0,
            8.0,
            8.0,
            8.0,
            true,
            0.0,
            false,
            [0.0, 0.0, 0.0],
        );
        assert_eq!(px[3], 0, "corner must be transparent");
        let mid = (16 * 32 + 16) * 4;
        assert_eq!(px[mid + 3], 255, "center must stay opaque");
        // Fill paints the outside with the background colour.
        apply_spacer(
            &mut px,
            32,
            32,
            8.0,
            8.0,
            8.0,
            8.0,
            true,
            0.0,
            true,
            [255.0, 0.0, 0.0],
        );
        assert_eq!((px[0], px[1], px[2], px[3]), (255, 0, 0, 255));
    }

    #[test]
    fn test_transform_presets_dispatch_end_to_end() {
        dispatch_one(
            "grow",
            EffectParams {
                grow_scale_pct: 150.0,
                ..Default::default()
            },
        );
        dispatch_one(
            "shrink",
            EffectParams {
                shrink_scale_pct: 50.0,
                ..Default::default()
            },
        );
        dispatch_one(
            "move",
            EffectParams {
                move_from_x: -10.0,
                move_from_y: 0.0,
                move_to_x: 0.0,
                move_to_y: 0.0,
                move_easing: 0.0,
                move_progress: 0.0,
                move_blur: 0.0,
                move_span: 0.0,
                ..Default::default()
            },
        );
        dispatch_one(
            "spin",
            EffectParams {
                spin_angle_deg: 45.0,
                ..Default::default()
            },
        );
        dispatch_one(
            "wiggle",
            EffectParams {
                wiggle_t: 1.5,
                wiggle_seed: 3.0,
                wiggle_amount_px: 20.0,
                ..Default::default()
            },
        );
        dispatch_one(
            "camera-shake",
            EffectParams {
                shake_t0: 0.5,
                shake_amount_px: 20.0,
                shake_zoom_pct: 5.0,
                ..Default::default()
            },
        );
        dispatch_one(
            "rotate-3d",
            EffectParams {
                rot3d_ay_deg: 30.0,
                rot3d_persp: 50.0,
                ..Default::default()
            },
        );
        dispatch_one(
            "spacer",
            EffectParams {
                spacer_left: 8.0,
                spacer_top: 8.0,
                spacer_right: 8.0,
                spacer_bottom: 8.0,
                spacer_uniform: true,
                spacer_radius: 0.0,
                spacer_fill: false,
                spacer_color: [0.0, 0.0, 0.0],
                ..Default::default()
            },
        );
    }

    #[test]
    fn test_mirror_swaps_halves() {
        // Angle 0: normal (1,0) about the center → right half mirrors left.
        let mut px = quadrant_fixture();
        apply_mirror(&mut px, 32, 32, 0.0, 50.0, 50.0);
        // Far-right column (was green/white) now samples far-left (red/blue).
        assert_eq!((px[(5 * 32 + 31) * 4], px[(5 * 32 + 31) * 4 + 1]), (255, 0));
        assert_eq!(
            (px[(20 * 32 + 31) * 4], px[(20 * 32 + 31) * 4 + 2]),
            (0, 255)
        );
        // Far-left column untouched.
        assert_eq!((px[(5 * 32 + 0) * 4], px[(5 * 32 + 0) * 4 + 1]), (255, 0));
    }

    #[test]
    fn test_offset_wraps_content() {
        // Shift +16 x on a 32-wide frame: left half shows old right half.
        let mut px = quadrant_fixture();
        apply_offset(&mut px, 32, 32, 16.0, 0.0, 0.0);
        assert_eq!((px[(5 * 32 + 0) * 4], px[(5 * 32 + 0) * 4 + 1]), (0, 255));
        assert_eq!((px[(5 * 32 + 16) * 4], px[(5 * 32 + 16) * 4 + 1]), (255, 0));
        // Deterministic.
        let mut again = quadrant_fixture();
        apply_offset(&mut again, 32, 32, 16.0, 0.0, 0.0);
        assert_eq!(px, again);
    }

    #[test]
    fn test_lens_corner_pin_and_magnify_change_and_conserve() {
        // 100-curvature lens must move corner pixels; center stays fixed.
        let mut px = quadrant_fixture();
        apply_lens_distortion(&mut px, 32, 32, 100.0, 0.0, 0.0);
        assert_ne!(px, quadrant_fixture(), "lens must warp");
        // Corner pin to a centered half box: corners go transparent, center
        // keeps sampling the middle of the source.
        let mut pin = quadrant_fixture();
        apply_corner_pin(
            &mut pin,
            32,
            32,
            [25.0, 25.0, 75.0, 25.0, 75.0, 75.0, 25.0, 75.0],
        );
        assert_eq!(
            (pin[3], pin[(31 * 32 + 31) * 4 + 3]),
            (0, 0),
            "outside quad transparent"
        );
        // Magnify 200% zooms (frame changes, stays deterministic); a flat
        // field is invariant and alpha is preserved.
        let mut mag = quadrant_fixture();
        apply_magnify(&mut mag, 32, 32, 200.0, 50.0, 50.0, 500.0, false, 0.0, 100.0, 0.0);
        assert_ne!(mag, quadrant_fixture(), "loupe must zoom");
        let mut mag2 = quadrant_fixture();
        apply_magnify(&mut mag2, 32, 32, 200.0, 50.0, 50.0, 500.0, false, 0.0, 100.0, 0.0);
        assert_eq!(mag, mag2, "loupe must be deterministic");
        let mut flat = vec![77u8; 16 * 16 * 4];
        for i in 0..256 {
            flat[i * 4 + 3] = 255;
        }
        let flat_before = flat.clone();
        apply_magnify(&mut flat, 16, 16, 300.0, 50.0, 50.0, 200.0, false, 0.0, 100.0, 0.0);
        assert_eq!(flat, flat_before, "flat field invariant under loupe");
    }

    #[test]
    fn test_spherize_wave_turbulent_behave() {
        // Spherize moves interior pixels; on an odd canvas the exact center
        // texel is the fixed point.
        let mut px = quadrant_fixture();
        apply_spherize(&mut px, 32, 32, 100.0, 0.0, 50.0, 50.0);
        assert_ne!(px, quadrant_fixture(), "spherize must bulge");
        let mut odd = vec![0u8; 33 * 33 * 4];
        for y in 0..33 {
            for x in 0..33 {
                let i = (y * 33 + x) * 4;
                odd[i] = (x * 7) as u8;
                odd[i + 1] = (y * 7) as u8;
                odd[i + 2] = 200;
                odd[i + 3] = 255;
            }
        }
        let mid = (16 * 33 + 16) * 4;
        let expected = [odd[mid], odd[mid + 1], odd[mid + 2], odd[mid + 3]];
        apply_spherize(&mut odd, 33, 33, 100.0, 0.0, 50.0, 50.0);
        assert_eq!(
            [odd[mid], odd[mid + 1], odd[mid + 2], odd[mid + 3]],
            expected,
            "odd-canvas center texel is the fixed point"
        );
        // Wave with height 60 moves pixels deterministically.
        let mut w1 = quadrant_fixture();
        apply_wave_warp(&mut w1, 32, 32, 60.0, 16.0, 90.0, 0.0, 0.0);
        assert_ne!(w1, quadrant_fixture(), "wave must displace");
        let mut w2 = quadrant_fixture();
        apply_wave_warp(&mut w2, 32, 32, 60.0, 16.0, 90.0, 0.0, 0.0);
        assert_eq!(w1, w2, "wave must be deterministic");
        // Turbulent is bounded by amount and deterministic.
        let mut t1 = quadrant_fixture();
        apply_turbulent_displace(
            &mut t1,
            32,
            32,
            0,
            20.0,
            16.0,
            vendor::turbulent::TurbulentOffset::LegacyScalar(0.0),
            3.0,
            45.0,
            false,
            1.0,
            1.0,
            1,
        );
        assert_ne!(t1, quadrant_fixture(), "turbulent must displace");
        let mut t2 = quadrant_fixture();
        apply_turbulent_displace(
            &mut t2,
            32,
            32,
            0,
            20.0,
            16.0,
            vendor::turbulent::TurbulentOffset::LegacyScalar(0.0),
            3.0,
            45.0,
            false,
            1.0,
            1.0,
            1,
        );
        assert_eq!(t1, t2, "turbulent must be deterministic");
        // Alpha integrity under the transparent-outside warp: a texel is
        // opaque exactly when its source maps inside the frame (donor
        // `warp`/`get_or_clear`). Proved per-pixel against the kernel map.
        let mut w3 = quadrant_fixture();
        apply_wave_warp(&mut w3, 32, 32, 4.0, 16.0, 90.0, 0.0, 0.0);
        let warp = vendor::wave::WaveWarp::new(4.0, 16.0, 90.0, 0.0, vendor::wave::WaveShape::Sine)
            .expect("valid");
        for y in 0..32 {
            for x in 0..32 {
                let (u, v) = warp.map(x as f64 + 0.5, y as f64 + 0.5);
                let inside = u >= 0.0 && v >= 0.0 && u < 32.0 && v < 32.0;
                assert_eq!(
                    w3[(y * 32 + x) * 4 + 3] == 255,
                    inside,
                    "alpha must equal inside-ness at ({x},{y})"
                );
            }
        }
    }
