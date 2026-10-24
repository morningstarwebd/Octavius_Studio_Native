use super::*;

    /// Pre-change scalar oracle for `sample_bilinear`: the exact `powf` path
    /// the LUT replaced. Kept so parity tests compare the optimized output
    /// against the semantics we shipped, not against itself.
    #[cfg(test)]
    fn sample_bilinear_scalar_oracle(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: f64,
        sy: f64,
    ) -> (u8, u8, u8, u8) {
        let cx = (sx - 0.5).clamp(0.0, (src_w - 1) as f64);
        let cy = (sy - 0.5).clamp(0.0, (src_h - 1) as f64);
        let x0i = cx.floor() as usize;
        let y0i = cy.floor() as usize;
        let x1i = (x0i + 1).min(src_w as usize - 1);
        let y1i = (y0i + 1).min(src_h as usize - 1);
        let fx = cx - x0i as f64;
        let fy = cy - y0i as f64;

        let i00 = (y0i * src_w as usize + x0i) * 4;
        let i10 = (y0i * src_w as usize + x1i) * 4;
        let i01 = (y1i * src_w as usize + x0i) * 4;
        let i11 = (y1i * src_w as usize + x1i) * 4;

        let mut out = [0u8; 4];
        for c in 0..3 {
            let v00 = srgb_to_linear(src[i00 + c] as f64 / 255.0);
            let v10 = srgb_to_linear(src[i10 + c] as f64 / 255.0);
            let v01 = srgb_to_linear(src[i01 + c] as f64 / 255.0);
            let v11 = srgb_to_linear(src[i11 + c] as f64 / 255.0);
            let top = v00 * (1.0 - fx) + v10 * fx;
            let bot = v01 * (1.0 - fx) + v11 * fx;
            out[c] =
                (linear_to_srgb(top * (1.0 - fy) + bot * fy).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        let a00 = src[i00 + 3] as f64;
        let a10 = src[i10 + 3] as f64;
        let a01 = src[i01 + 3] as f64;
        let a11 = src[i11 + 3] as f64;
        let top = a00 * (1.0 - fx) + a10 * fx;
        let bot = a01 * (1.0 - fx) + a11 * fx;
        out[3] = (top * (1.0 - fy) + bot * fy) as u8;
        (out[0], out[1], out[2], out[3])
    }

    #[test]
    fn srgb_lut_matches_scalar_for_all_256_inputs() {
        for b in 0..=u8::MAX {
            assert_eq!(
                srgb_byte_to_linear(b).to_bits(),
                srgb_to_linear(b as f64 / 255.0).to_bits(),
                "LUT mismatch at input {b}"
            );
        }
    }

    #[test]
    fn linear_to_srgb_lut_roundtrips_all_256_bytes() {
        // Every real 8-bit value must survive decode→encode through both
        // tables: this is the content the renderer actually processes.
        for b in 0..=u8::MAX {
            let back = (linear_to_srgb_lut(srgb_byte_to_linear(b)) * 255.0 + 0.5) as u8;
            assert_eq!(back, b, "round-trip mismatch at byte {b}");
        }
    }

    #[test]
    fn linear_to_srgb_lut_bounded_vs_scalar() {
        // Dense uniform sweep plus targeted edge values (linear-branch
        // threshold ±ε, 0, 1, and fine steps across the steep region just
        // above the threshold). Rendered bytes must differ by at most 1 LSB
        // under both call-site rounding modes (round in `sample_bilinear`,
        // truncate on the additive path).
        let mut worst = 0.0f64;
        let mut check = |v: f64| {
            let s = linear_to_srgb(v);
            let l = linear_to_srgb_lut(v);
            let d = (l - s).abs() * 255.0;
            if d > worst {
                worst = d;
            }
            assert!(
                d <= 1.0,
                "LUT deviation {d:.4} LSB exceeds 1 at input {v:.9} (scalar {s:.9}, lut {l:.9})"
            );
        };
        let n = 200_000u32;
        for i in 0..=n {
            check(i as f64 / n as f64);
        }
        for v in [
            0.0,
            1.0,
            0.0031308,
            0.0031308 - 1e-9,
            0.0031308 + 1e-9,
            0.0031308 + 1e-6,
            0.04045,
            0.5,
        ] {
            check(v);
        }
        // Dense pass over the steep region where quantization hurts most.
        for i in 0..=20_000u32 {
            check(0.0031308 + (i as f64 / 20_000.0) * 0.05);
        }
        assert!(
            worst <= 1.0,
            "worst observed deviation {worst:.4} LSB exceeds the 1 LSB budget"
        );
    }

    #[test]
    fn sample_bilinear_lut_matches_scalar_oracle() {
        // Sources: black/white, primaries, threshold-straddling dark values
        // (0.04045·255 ≈ 10.3, so 10 takes the linear branch, 11 the powf
        // branch), mid-grays, alpha sweep, gradient, checker.
        let solid = |px: (u8, u8, u8, u8)| {
            let mut v = Vec::with_capacity(4 * 4 * 4);
            for _ in 0..16 {
                v.extend_from_slice(&[px.0, px.1, px.2, px.3]);
            }
            (v, 4u32, 4u32)
        };
        let gradient: (Vec<u8>, u32, u32) = {
            let (w, h) = (8u32, 8u32);
            let mut v = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    v.extend_from_slice(&[
                        ((x * 37) % 256) as u8,
                        ((y * 53) % 256) as u8,
                        (((x + y) * 29) % 256) as u8,
                        255,
                    ]);
                }
            }
            (v, w, h)
        };
        let checker: (Vec<u8>, u32, u32) = {
            let (w, h) = (5u32, 3u32);
            let mut v = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let on = (x + y) % 2 == 0;
                    v.extend_from_slice(&[
                        if on { 250 } else { 5 },
                        if on { 10 } else { 240 },
                        if on { 11 } else { 9 },
                        if on { 255 } else { 0 },
                    ]);
                }
            }
            (v, w, h)
        };
        let one_px = (vec![123u8, 45, 200, 128], 1u32, 1u32);

        let sources: Vec<(Vec<u8>, u32, u32)> = [
            solid((0, 0, 0, 255)),
            solid((255, 255, 255, 255)),
            solid((255, 0, 0, 255)),
            solid((0, 255, 0, 255)),
            solid((0, 0, 255, 255)),
            solid((10, 10, 10, 255)),
            solid((11, 11, 11, 255)),
            solid((128, 128, 128, 128)),
            solid((200, 100, 50, 37)),
            gradient,
            checker,
            one_px,
        ]
        .into_iter()
        .collect();

        // Sample points: texel centers, quarter offsets, edges, corners,
        // and out-of-range (exercises the clamp path).
        let points: Vec<(f64, f64)> = [
            (0.5, 0.5),
            (1.0, 1.0),
            (1.25, 1.75),
            (2.5, 2.5),
            (0.0, 0.0),
            (3.99, 3.99),
            (-2.0, -2.0),
            (100.0, 100.0),
            (0.51, 2.49),
            (1.5, 0.5),
        ]
        .into_iter()
        .collect();

        for (src, w, h) in &sources {
            for (sx, sy) in &points {
                assert_eq!(
                    sample_bilinear(src, *w, *h, *sx, *sy),
                    sample_bilinear_scalar_oracle(src, *w, *h, *sx, *sy),
                    "parity mismatch w={w} h={h} at ({sx}, {sy})"
                );
                // Zero-pad wrapper delegates for in-range points and must
                // agree with the oracle there too.
                if *sx >= 0.0 && *sy >= 0.0 && *sx < *w as f64 && *sy < *h as f64 {
                    assert_eq!(
                        sample_bilinear_zero_pad(src, *w, *h, *sx, *sy),
                        sample_bilinear_scalar_oracle(src, *w, *h, *sx, *sy),
                        "zero-pad parity mismatch w={w} h={h} at ({sx}, {sy})"
                    );
                }
            }
        }
    }

    #[test]
    fn sample_bilinear_zero_pad_transparent_outside() {
        let src = vec![255u8, 255, 255, 255];
        for (sx, sy) in [(-0.1, 0.5), (0.5, -0.1), (1.0, 0.5), (0.5, 1.0)] {
            assert_eq!(
                sample_bilinear_zero_pad(&src, 1, 1, sx, sy),
                (0, 0, 0, 0),
                "expected transparent at ({sx}, {sy})"
            );
        }
    }

    /// MEASUREMENT ONLY — cost of the 3 remaining `linear_to_srgb` (`powf`)
    /// conversions per pixel that the LUT deliberately left scalar.
    ///
    /// Pure-ALU loop over 76,800 interpolated floats × 3 channels; no cache or
    /// call-overhead effects, so this estimates the conversion floor inside
    /// the post-LUT sample section — not the section total. Run with
    /// `-- --nocapture` to see the number.
    ///
    /// NOTE: the production path now uses `linear_to_srgb_lut` (see the
    /// scaled arm of `measure_sample_convert_share` for its in-situ number);
    /// this scalar test is kept as the semantic oracle and the pre-change
    /// cost reference.
    #[test]
    fn measure_linear_to_srgb_cost() {
        use std::hint::black_box;
        use std::time::Instant;

        const N: usize = 320 * 240; // 76,800 dst pixels
        const REPS: u32 = 30;
        // Interpolated linear values spanning the convert's two branches.
        let lin: Vec<f64> = (0..N).map(|i| (i % 1000) as f64 / 1000.0).collect();

        let mut us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for &v in &lin {
                acc = acc.wrapping_add(linear_to_srgb(v).to_bits());
                acc = acc.wrapping_add(linear_to_srgb(v * 0.5).to_bits());
                acc = acc.wrapping_add(linear_to_srgb(1.0 - v * 0.25).to_bits());
            }
            black_box(acc);
            us.push(t0.elapsed().as_micros() as u64);
        }
        us.sort_unstable();
        let n = us.len() as f64;
        let mean = us.iter().sum::<u64>() as f64 / n;
        let p50 = us[(n * 0.5) as usize] as f64;
        println!("linear_to_srgb 3×{N}px: mean={mean:.1}us p50={p50:.1}us");
    }

    /// ORACLE — does the float round-trip reproduce every 8-bit input?
    /// `sample_bilinear`'s tail is `linear_to_srgb(srgb_to_linear(b/255))`
    /// clamped, scaled, and truncated. If this is the identity for all 256
    /// inputs, texel-center samples (`fx == fy == 0`) provably equal the raw
    /// source bytes and the float work can be skipped exactly there.
    #[test]
    fn srgb_roundtrip_is_identity_for_all_256() {
        for b in 0..=u8::MAX {
            let back = (linear_to_srgb(srgb_byte_to_linear(b)).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            assert_eq!(back, b, "round-trip must reproduce input {b}");
        }
    }

    /// MEASUREMENT ONLY — ablation copy of `sample_bilinear` with the 3
    /// `linear_to_srgb` conversions replaced by the identity. Downstream ops
    /// (clamp/mul/add/cast) run unchanged, so full-minus-ablation isolates the
    /// in-situ convert cost inside the real loop shape. Test-only scaffold.
    #[cfg(test)]
    fn sample_bilinear_no_convert(
        src: &[u8],
        src_w: u32,
        src_h: u32,
        sx: f64,
        sy: f64,
    ) -> (u8, u8, u8, u8) {
        let cx = (sx - 0.5).clamp(0.0, (src_w - 1) as f64);
        let cy = (sy - 0.5).clamp(0.0, (src_h - 1) as f64);
        let x0i = cx.floor() as usize;
        let y0i = cy.floor() as usize;
        let x1i = (x0i + 1).min(src_w as usize - 1);
        let y1i = (y0i + 1).min(src_h as usize - 1);
        let fx = cx - x0i as f64;
        let fy = cy - y0i as f64;

        let i00 = (y0i * src_w as usize + x0i) * 4;
        let i10 = (y0i * src_w as usize + x1i) * 4;
        let i01 = (y1i * src_w as usize + x0i) * 4;
        let i11 = (y1i * src_w as usize + x1i) * 4;

        let mut out = [0u8; 4];
        for c in 0..3 {
            let v00 = srgb_byte_to_linear(src[i00 + c]);
            let v10 = srgb_byte_to_linear(src[i10 + c]);
            let v01 = srgb_byte_to_linear(src[i01 + c]);
            let v11 = srgb_byte_to_linear(src[i11 + c]);
            let top = v00 * (1.0 - fx) + v10 * fx;
            let bot = v01 * (1.0 - fx) + v11 * fx;
            // Ablation: identity instead of `linear_to_srgb`.
            let s = top * (1.0 - fy) + bot * fy;
            out[c] = (s.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
        let a00 = src[i00 + 3] as f64;
        let a10 = src[i10 + 3] as f64;
        let a01 = src[i01 + 3] as f64;
        let a11 = src[i11 + 3] as f64;
        let top = a00 * (1.0 - fx) + a10 * fx;
        let bot = a01 * (1.0 - fx) + a11 * fx;
        out[3] = (top * (1.0 - fy) + bot * fy) as u8;
        (out[0], out[1], out[2], out[3])
    }

    /// MEASUREMENT ONLY — full vs no-convert over the identity-coord frame
    /// the fixture composites. NOTE the ablation copy has no texel-center
    /// fast path, so on identity coords it interpolates while production
    /// takes the fast path: a negative delta there measures the fast-path
    /// benefit, not the convert cost. The convert cost is isolated by the
    /// scaled arm below (both sides interpolate).
    ///
    /// NOTE: production now encodes through `linear_to_srgb_lut`. The scaled
    /// 0.5× arm covers the slow path that matters for half-resolution drag
    /// compositing. Run with `-- --nocapture`.
    #[test]
    fn measure_sample_convert_share() {
        use std::hint::black_box;
        use std::time::Instant;

        const W: u32 = 320;
        const H: u32 = 240;
        const REPS: u32 = 30;
        const N: u64 = W as u64 * H as u64;
        let src: Vec<u8> = (0..N * 4).map(|i| (i % 251) as u8).collect();

        let mut full_us = Vec::with_capacity(REPS as usize);
        let mut ablated_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) =
                        sample_bilinear(&src, W, H, dx as f64 + 0.5, dy as f64 + 0.5);
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            full_us.push(t0.elapsed().as_micros() as u64);

            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) =
                        sample_bilinear_no_convert(&src, W, H, dx as f64 + 0.5, dy as f64 + 0.5);
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            ablated_us.push(t0.elapsed().as_micros() as u64);
        }
        for samples in [&mut full_us, &mut ablated_us] {
            samples.sort_unstable();
        }
        let median = |s: &[u64]| s[(s.len() as f64 * 0.5) as usize] as f64;
        let (full, ablated) = (median(&full_us), median(&ablated_us));
        println!(
            "sample_bilinear identity frame: full={full:.1}us no-convert={ablated:.1}us \
             convert≈{:.1}us ({:.0}% of section)",
            full - ablated,
            100.0 * (full - ablated) / full,
        );

        // Scaled slow path (0.5× — the drag-compositing case): every sample
        // interpolates, so the encode cost is live in `full` and absent in
        // the ablation. Same delta reading, meaningful arm.
        let (sw, sh) = (640u32, 480u32);
        let ssrc: Vec<u8> = (0..sw as u64 * sh as u64 * 4)
            .map(|i| (i % 251) as u8)
            .collect();
        let mut sfull_us = Vec::with_capacity(REPS as usize);
        let mut sablated_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) = sample_bilinear(
                        &ssrc,
                        sw,
                        sh,
                        dx as f64 * 0.5 + 0.25,
                        dy as f64 * 0.5 + 0.25,
                    );
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            sfull_us.push(t0.elapsed().as_micros() as u64);

            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) = sample_bilinear_no_convert(
                        &ssrc,
                        sw,
                        sh,
                        dx as f64 * 0.5 + 0.25,
                        dy as f64 * 0.5 + 0.25,
                    );
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            sablated_us.push(t0.elapsed().as_micros() as u64);
        }
        for samples in [&mut sfull_us, &mut sablated_us] {
            samples.sort_unstable();
        }
        let (sfull, sablated) = (median(&sfull_us), median(&sablated_us));
        println!(
            "sample_bilinear scaled 0.5x frame: full={sfull:.1}us no-convert={sablated:.1}us \
             encode≈{:.1}us ({:.0}% of section, {:.1}ns/px)",
            sfull - sablated,
            100.0 * (sfull - sablated) / sfull,
            (sfull - sablated) * 1000.0 / N as f64,
        );
    }

    /// MEASUREMENT ONLY — production `composite_block_transform` on a 0.5×
    /// scaled blit (320×240 canvas from a 640×480 source: the reduced-raster
    /// playback case). Times the real function, not a replica, so LUT and
    /// threading changes move this number. Run with `-- --nocapture`.
    #[test]
    fn measure_block_transform_scaled_blit() {
        use std::hint::black_box;
        use std::time::Instant;

        const CW: u32 = 320;
        const CH: u32 = 240;
        const SW: u32 = 640;
        const SH: u32 = 480;
        const REPS: u32 = 30;
        let src: Vec<u8> = (0..SW as u64 * SH as u64 * 4)
            .map(|i| (i % 251) as u8)
            .collect();
        let mut times_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let mut canvas = vec![128u8; (CW * CH * 4) as usize];
            let t0 = Instant::now();
            composite_block_transform(
                &mut canvas,
                CW,
                CH,
                &src,
                SW,
                SH,
                0.0,
                0.0,
                0.5,
                0.5,
                0.0,
                0.5,
                0.5,
                false,
                false,
                SW as f64,
                SH as f64,
            );
            black_box(canvas.as_ptr());
            times_us.push(t0.elapsed().as_micros() as u64);
        }
        times_us.sort_unstable();
        let n = times_us.len() as f64;
        let mean = times_us.iter().sum::<u64>() as f64 / n;
        let p50 = times_us[(n * 0.5) as usize] as f64;
        let px = CW as f64 * CH as f64;
        println!(
            "block_transform 0.5x blit ({}px canvas): mean={mean:.1}us p50={p50:.1}us ({:.1}ns/px)",
            px as u64,
            mean * 1000.0 / px,
        );
    }

    /// Parity for the transformed-blit LUT conversion: the old scalar path
    /// (6 `powf`s per pixel) vs the LUT path must agree within 1 LSB on every
    /// channel, over a byte sweep × alpha sweep. The forward LUT is
    /// bit-identical by construction; this pins the ≤1 LSB encode bound where
    /// the production code actually blends.
    #[test]
    fn block_transform_blend_lut_stays_within_1lsb_of_scalar() {
        fn scalar_channel(s: u8, d: u8, src_a: f64, dst_a: f64) -> u8 {
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a <= 0.0 {
                return 0;
            }
            let lin_s = srgb_to_linear(s as f64 / 255.0);
            let lin_d = srgb_to_linear(d as f64 / 255.0);
            let out_lin = (lin_s * src_a + lin_d * dst_a * (1.0 - src_a)) / out_a;
            (linear_to_srgb(out_lin.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8
        }
        fn lut_channel(s: u8, d: u8, src_a: f64, dst_a: f64) -> u8 {
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a <= 0.0 {
                return 0;
            }
            let lin_s = srgb_byte_to_linear(s);
            let lin_d = srgb_byte_to_linear(d);
            let out_lin = (lin_s * src_a + lin_d * dst_a * (1.0 - src_a)) / out_a;
            (linear_to_srgb_lut(out_lin.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8
        }
        let mut worst = 0u8;
        for s in (0u8..=255).step_by(17) {
            for d in (0u8..=255).step_by(17) {
                for (sa, da) in [(1.0, 1.0), (0.5, 1.0), (1.0, 0.5), (0.25, 0.75)] {
                    let diff = scalar_channel(s, d, sa, da).abs_diff(lut_channel(s, d, sa, da));
                    worst = worst.max(diff);
                }
            }
        }
        assert!(
            worst <= 1,
            "LUT blit must stay within 1 LSB of scalar, worst={worst}"
        );
    }

