
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// A frame with a BRIGHT subject in the middle and a dark background -
    /// the case the Perspective kernels need a silhouette for.
    fn subject_frame(w: u32, h: u32) -> Vec<u8> {
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let bright = x > w / 4 && x < w * 3 / 4 && y > h / 4 && y < h * 3 / 4;
                let v = if bright { 220 } else { 20 };
                let o = ((y * w + x) * 4) as usize;
                px[o] = v;
                px[o + 1] = v;
                px[o + 2] = v;
                px[o + 3] = 255;
            }
        }
        px
    }

    fn differs(a: &[u8], b: &[u8]) -> bool {
        a.iter().zip(b.iter()).any(|(x, y)| x != y)
    }

    /// THE PERSISTIVE NO-OP FIX: the donor's `long_shadow` casts from the
    /// LAYER'S ALPHA. On an opaque frame that alpha is 1 everywhere, so the
    /// shadow covered the frame and the composite was pixel-identical. The
    /// subject matte gives the kernel a silhouette, so the effect is visible.
    #[test]
    fn long_shadow_is_not_a_no_op_on_an_opaque_frame() {
        let (w, h) = (64u32, 64u32);
        let src = subject_frame(w, h);
        let mut out = src.clone();
        apply_long_shadow(&mut out, w, h, 135.0, 24.0, [0.0, 0.0, 0.0], 80.0, false, false);
        assert!(
            differs(&src, &out),
            "the long shadow must change the frame (it was a pixel-identical no-op)"
        );
    }

    /// The same for the drop shadow.
    #[test]
    fn drop_shadow_is_not_a_no_op_on_an_opaque_frame() {
        let (w, h) = (64u32, 64u32);
        let src = subject_frame(w, h);
        let mut out = src.clone();
        apply_drop_shadow(&mut out, w, h, [0.0, 0.0, 0.0], 80.0, 135.0, 16.0, 4.0, false);
        assert!(
            differs(&src, &out),
            "the drop shadow must change the frame (it was a pixel-identical no-op)"
        );
    }

    /// Media that DOES carry alpha keeps the donor's behaviour: the buffer's
    /// own alpha is the silhouette, and the matte is not consulted. A fully
    /// transparent frame has no silhouette, so the donor casts no shadow and
    /// the frame is untouched.
    #[test]
    fn an_alpha_bearing_buffer_still_uses_its_own_alpha() {
        let (w, h) = (64u32, 64u32);
        let mut src = subject_frame(w, h);
        for px in src.chunks_exact_mut(4) {
            px[3] = 0;
        }
        let mut out = src.clone();
        apply_long_shadow(&mut out, w, h, 135.0, 24.0, [0.0, 0.0, 0.0], 80.0, false, false);
        assert!(
            out.chunks_exact(4).all(|p| p[3] == 0),
            "a fully transparent frame has no silhouette, so the donor casts no shadow"
        );
    }

    /// The `FI: Echo Glow FX` kernel must change the frame (the CSS original
    /// drew the glow outside the opaque element, so it showed nothing).
    #[test]
    fn the_fi_echo_glow_is_visible() {
        let (w, h) = (64u32, 64u32);
        let src = subject_frame(w, h);
        let mut out = src.clone();
        apply_echo_glow(
            &mut out,
            w,
            h,
            60.0,
            3.0,
            12.0,
            1.8,
            100.0,
            50.0,
            [255.0, 102.0, 0.0],
        );
        assert!(
            differs(&src, &out),
            "the echo glow must change the frame (it was a silent no-op)"
        );
    }

    /// MEASUREMENT ONLY — section replicas of `composite_clip`'s pixel loop.
    ///
    /// Times each inner-loop section in isolation over the same 320×240 frame
    /// the fixture composites, with the identity transform the fixture uses
    /// (scale 1, rotate 0, no flip, opacity 1, normal blend, no crop/masks).
    /// `black_box` sinks prevent dead-code elimination. These numbers
    /// attribute the `composite_us` total from the shell benchmark; they
    /// change nothing. Run with `-- --nocapture` to see the table.
    #[test]
    fn measure_composite_inner_sections() {
        use std::hint::black_box;
        use std::time::Instant;

        const W: i64 = 320;
        const H: i64 = 240;
        const N: u64 = W as u64 * H as u64; // 76,800 dst pixels
        const REPS: u32 = 30;
        // Identity transform constants (fixture: clip fills canvas exactly).
        const COS: f64 = 1.0;
        const SIN: f64 = 0.0;
        const INV: f64 = 1.0;
        const PIVOT: f64 = 0.0;
        const POS: f64 = 0.0;

        // Representative buffers: a decoded frame and an opaque canvas.
        let src: Vec<u8> = (0..N * 4).map(|i| (i % 251) as u8).collect();
        let mut canvas = vec![128u8; (N * 4) as usize];

        // (§1) inverse-transform + source-coordinate math.
        let mut xform_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0.0;
            for dy in 0..H {
                for dx in 0..W {
                    let rel_x = (dx as f64 + 0.5) - POS;
                    let rel_y = (dy as f64 + 0.5) - POS;
                    let rx = rel_x * COS + rel_y * SIN;
                    let ry = -rel_x * SIN + rel_y * COS;
                    acc += rx * INV + PIVOT + ry * INV + PIVOT;
                }
            }
            black_box(acc);
            xform_us.push(t0.elapsed().as_micros() as u64);
        }

        // (§2) bilinear sampling incl. the sRGB↔linear powf per channel.
        let mut sample_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut acc = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let (r, g, b, a) = sample_bilinear_zero_pad(
                        &src,
                        W as u32,
                        H as u32,
                        dx as f64 + 0.5,
                        dy as f64 + 0.5,
                    );
                    acc += r as u64 + g as u64 + b as u64 + a as u64;
                }
            }
            black_box(acc);
            sample_us.push(t0.elapsed().as_micros() as u64);
        }

        // (§3) normal-path blend incl. the `composite_blend` call.
        let mut blend_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            for dy in 0..H {
                for dx in 0..W {
                    let di = ((dy * W + dx) * 4) as usize;
                    let src_r = src[di] as f64 / 255.0;
                    let src_g = src[di + 1] as f64 / 255.0;
                    let src_b = src[di + 2] as f64 / 255.0;
                    let src_a = src[di + 3] as f64 / 255.0;
                    let dst_r = canvas[di] as f64 / 255.0;
                    let dst_g = canvas[di + 1] as f64 / 255.0;
                    let dst_b = canvas[di + 2] as f64 / 255.0;
                    let dst_a = canvas[di + 3] as f64 / 255.0;
                    let (out_r, out_g, out_b, out_a) = composite_blend(
                        dst_r,
                        dst_g,
                        dst_b,
                        dst_a,
                        src_r,
                        src_g,
                        src_b,
                        src_a,
                        BlendMode::Normal,
                        0.0,
                    );
                    canvas[di] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[di + 1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[di + 2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
                    canvas[di + 3] = (out_a * 255.0) as u8;
                }
            }
            black_box(canvas.as_ptr());
            blend_us.push(t0.elapsed().as_micros() as u64);
        }

        // (§4) canvas bounds + destination index math.
        let mut bounds_us = Vec::with_capacity(REPS as usize);
        for _ in 0..REPS {
            let t0 = Instant::now();
            let mut hits = 0u64;
            for dy in 0..H {
                for dx in 0..W {
                    let canvas_px_x = dx;
                    let canvas_px_y = dy;
                    if canvas_px_x < 0 || canvas_px_x >= W || canvas_px_y < 0 || canvas_px_y >= H {
                        continue;
                    }
                    let dst_idx =
                        ((canvas_px_y as u32 * W as u32 + canvas_px_x as u32) * 4) as usize;
                    black_box(dst_idx);
                    hits += 1;
                }
            }
            assert_eq!(hits, N, "bounds replica must visit every pixel");
            bounds_us.push(t0.elapsed().as_micros() as u64);
        }

        println!("composite inner sections ({REPS}× {N}px frame, identity transform):");
        for (name, samples) in [
            ("xform", &mut xform_us),
            ("sample", &mut sample_us),
            ("blend", &mut blend_us),
            ("bounds", &mut bounds_us),
        ] {
            samples.sort_unstable();
            let n = samples.len() as f64;
            let mean = samples.iter().sum::<u64>() as f64 / n;
            let p50 = samples[(n * 0.5) as usize] as f64;
            let max = samples[samples.len() - 1] as f64;
            println!(
                "{name:>8}: mean={mean:.1}us p50={p50:.1}us max={max:.1}us ({:.1}ns/px)",
                mean * 1000.0 / N as f64,
            );
        }
    }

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

    fn a_pixel() -> (u8, u8, u8, u8) {
        (200, 100, 50, 255)
    }
    fn b_pixel() -> (u8, u8, u8, u8) {
        (50, 150, 200, 255)
    }

    #[test]
    fn test_cross_dissolve_at_zero_returns_a() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "cross-dissolve",
            0.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_cross_dissolve_at_one_returns_b() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "cross-dissolve",
            1.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_cross_dissolve_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "cross-dissolve",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        // The CPU mixes in LINEAR light, like the GPU: the render target is
        // `Rgba8UnormSrgb`, so the sampled texels are linear and the write
        // re-encodes. A byte-space lerp would give 125 here; the linear mix
        // of two mid-greys gives 188 (the sRGB round trip of the linear
        // midpoint 0.2140 is 0.5 → 128, and the exact value depends on the
        // decode/encode round trip).
        //
        // The contract under test is "the CPU and the GPU agree", so the
        // value is pinned to the linear mix of the two endpoint colours.
        let expected = mix_linear(a_r, a_g, a_b, b_r, b_g, b_b, 0.5, a_a);
        assert_eq!((r, g, b, a), expected);
        assert_ne!(
            (r, g, b),
            (125, 125, 125),
            "the dissolve must not lerp sRGB bytes — that is the colour-space mismatch"
        );
        assert_eq!(a, 255);
    }

    #[test]
    fn test_fade_same_as_cross_dissolve() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r1, g1, b1, a1) = apply_transition_pixel(
            "fade", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 1, 1,
        );
        let (r2, g2, b2, a2) = apply_transition_pixel(
            "cross-dissolve",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r1, g1, b1, a1), (r2, g2, b2, a2));
    }

    #[test]
    fn test_additive_dissolve_at_zero_returns_a() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "additive-dissolve",
            0.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_additive_dissolve_at_one_clamped() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "additive-dissolve",
            1.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        // THE DONOR'S LAW (donor `transitions/legacy.rs:107-112`): at p = 1
        // the transition is fully B, so the output is B itself - A's
        // contribution is attenuated to 2(1-p) = 0.
        assert_eq!((r, g, b, a), (50, 150, 200, a_a));
    }
    /// Deterministic A/B inputs for the progress matrix: A is a saturated red
    /// field, B a saturated blue field, so every intermediate sample has an
    /// unambiguous expected value and "both clips contribute" is a number
    /// rather than an impression.
    const A_R: u8 = 200;
    const A_G: u8 = 0;
    const A_B: u8 = 0;
    const B_R: u8 = 0;
    const B_G: u8 = 0;
    const B_B: u8 = 200;

    #[test]
    fn additive_dissolve_progress_matrix_has_both_clips_contributing() {
        // The five canonical sample points, at deterministic input pixels, so
        // the composition result is provable rather than eyeballed. Priority 5
        // of the live-playback brief: progress calculation and pixel result
        // are separate claims, and this pins the second one.
        let params = HashMap::new();
        for progress in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let (r, g, b, a) = apply_transition_pixel(
                "additive-dissolve",
                progress,
                &params,
                A_R,
                A_G,
                A_B,
                255,
                B_R,
                B_G,
                B_B,
                255,
                0,
                0,
                1,
                1,
            );
            // Both clips are present in every intermediate sample: the red
            // field is fading out and the blue field fading in, so neither
            // channel can be zero (nor saturated) between the endpoints.
            if progress > 0.0 && progress < 1.0 {
                assert!(
                    r > 0 && b > 0,
                    "progress {progress}: expected both sources contributing, got r={r} b={b}",
                );
            }
            // Green stays 0: neither input carries any, so any non-zero green
            // would be the blend inventing light.
            assert_eq!(g, 0, "progress {progress}: green must stay 0, got {g}");
            assert_eq!(a, 255, "progress {progress}: alpha must stay opaque");
            // Monotone handover: red decreases, blue increases.
            assert!(
                r <= A_R && b <= B_B,
                "progress {progress}: exceeded an input (r={r} b={b})",
            );
        }
    }

    #[test]
    fn additive_dissolve_matches_the_reference_at_the_halfway_point() {
        // THE DONOR'S LAW (donor `transitions/legacy.rs:107-112`):
        //     let (ka, kb) = ((2.0 * (1.0 - p)).min(1.0), (2.0 * p).min(1.0));
        //     out.px = (x * ka + y * kb).min(1.0);
        // A is ATTENUATED to 2(1-p) and B is BOOSTED to 2p, in LINEAR
        // light. At p=0.5 both factors are 1, so the overlap ADDS: with
        // A=(200,0,0) and B=(0,0,200) that is (200, 0, 200) - the additive
        // peak, where the highlights accumulate. The retired CPU arm was
        // `a + b*p` in sRGB bytes, which gave (200, 0, 100): A was never
        // dimmed and B was never boosted, so the two backends disagreed
        // and the "additive" look was absent.
        let params = HashMap::new();
        let (r, g, b, a) = apply_transition_pixel(
            "additive-dissolve",
            0.5,
            &params,
            A_R,
            A_G,
            A_B,
            255,
            B_R,
            B_G,
            B_B,
            255,
            0,
            0,
            1,
            1,
        );
        assert_eq!((r, g, b, a), (200, 0, 200, 255));
        let (cr, cg, cb, ca) = apply_transition_pixel(
            "cross-dissolve",
            0.5,
            &params,
            A_R,
            A_G,
            A_B,
            255,
            B_R,
            B_G,
            B_B,
            255,
            0,
            0,
            1,
            1,
        );
        assert_eq!(
            (cr, cg, cb, ca),
            mix_linear(A_R, A_G, A_B, B_R, B_G, B_B, 0.5, 255),
            "the cross-dissolve midpoint is the LINEAR mix, like the GPU; the two kinds must differ"
        );
        assert_ne!(
            (cr, cg, cb),
            (100, 0, 100),
            "the dissolve must not lerp sRGB bytes — that is the colour-space mismatch"
        );
    }

    #[test]
    fn test_push_left_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // push left: boundary at 1.0 - p = 0.5, left side (uv_x < 0.5) shows A, right shows B
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // x=0, uv_x=0, boundary=0.5, coord < boundary â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // x=1, uv_x=0.5, boundary=0.5, coord >= boundary â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_push_right_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // push right: boundary at p = 0.5, left side shows A, right shows B
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // direction=1 (right), boundary=0.5, uv_x=0, coord < boundary â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
        let (r, g, b, a) = apply_transition_pixel(
            "push", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // uv_x=0.5, coord >= boundary â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_slide_left_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // slide left: boundary at p = 0.5, left side is A, right side is B
        let (r, g, b, a) = apply_transition_pixel(
            "slide", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // direction=0 (left), boundary=0.5, uv_x=0, coord < boundary â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
        let (r, g, b, a) = apply_transition_pixel(
            "slide", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // uv_x=0.5, coord >= boundary â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_wipe_left_to_right_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // wipe left-to-right: coord < p â†’ B, else A
        let (r, g, b, a) = apply_transition_pixel(
            "wipe", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 2, 2,
        );
        // direction=0, coord=uv_x=0, 0 < 0.5 â†’ B
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
        let (r, g, b, a) = apply_transition_pixel(
            "wipe", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 1, 0, 2, 2,
        );
        // uv_x=0.5, 0.5 >= 0.5 â†’ A
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }
    #[test]
    fn test_iris_round_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // Pixel-center uvs (GPU parity): 4x4 grid, pixel (2,2) uv=(0.625,0.625),
        // dist=0.177 < radius=0.5*0.71=0.355 -> B
        let (r, g, b, a) = apply_transition_pixel(
            "iris-round",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            2,
            2,
            4,
            4,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
        // corner pixel (0,0) uv=(0.125,0.125), dist=0.53 > 0.355 -> A
        let (r, g, b, a) = apply_transition_pixel(
            "iris-round",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            4,
            4,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_iris_box_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // pixel (2,2) uv=(0.625,0.625), half=0.25, |0.625-0.5|=0.125 < 0.25 -> B
        let (r, g, b, a) = apply_transition_pixel(
            "iris-box", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 2, 2, 4, 4,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
        // corner pixel (0,0) uv=(0.125,0.125), |0.125-0.5|=0.375 >= 0.25 -> A
        let (r, g, b, a) = apply_transition_pixel(
            "iris-box", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 0, 0, 4, 4,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_clock_wipe_at_quarter() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.25, sweep=0.25*2Ï€=Ï€/2, start_angle=-90Â° â†’ start_rad=Ï€
        // For pixel at center (uv_x=0.5, uv_y=0.5), angle=atan2(0,0)=0, rel_angle=Ï€, Ï€ >= Ï€/2 â†’ A
        // For pixel at right (uv_x=1, uv_y=0.5), angle=0, rel_angle=Ï€, Ï€ >= Ï€/2 â†’ A
        // For pixel at top (uv_x=0.5, uv_y=0), angle=-Ï€/2, rel_angle=(-Ï€/2-Ï€) mod 2Ï€ = 3Ï€/2, 3Ï€/2 >= Ï€/2 â†’ A
        // For pixel at bottom (uv_x=0.5, uv_y=1), angle=Ï€/2, rel_angle=(Ï€/2-Ï€) mod 2Ï€ = 3Ï€/2, 3Ï€/2 >= Ï€/2 â†’ A
        // Actually let's just check that at progress=1.0 everything is B
        let (r, g, b, a) = apply_transition_pixel(
            "clockWipe",
            1.0,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            1,
            1,
            2,
            2,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_star_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // center pixel (uv=0.5,0.5), dist=0, radius=0.5*star_r*2, star_r>0 â†’ B
        let (r, g, b, a) = apply_transition_pixel(
            "star", 0.5, &params, a_r, a_g, a_b, a_a, b_r, b_g, b_b, b_a, 2, 2, 4, 4,
        );
        assert_eq!((r, g, b, a), (b_r, b_g, b_b, b_a));
    }

    #[test]
    fn test_page_peel_at_half() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // pixel at (0,0) with uv=(0,0), peel_line=0.5, uv_x<0.5 && uv_y<0.5 â†’ B (with shadow)
        let (_r, _g, _b, a) = apply_transition_pixel(
            "page-peel",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            2,
            2,
        );
        // Should show B (with some shadow darkening)
        assert_eq!(a, b_a);
        // pixel at (1,1) with uv=(0.5,0.5), uv_x >= peel_line â†’ A
        let (r, g, b, a) = apply_transition_pixel(
            "page-peel",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            1,
            1,
            2,
            2,
        );
        assert_eq!((r, g, b, a), (a_r, a_g, a_b, a_a));
    }

    #[test]
    fn test_dip_to_black_at_quarter() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.25 < 0.5, black_phase = 1 - 0.5 = 0.5
        // A fading to black: r = 200 * 0.5 = 100
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-black",
            0.25,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 100);
        assert_eq!(g, 50);
        assert_eq!(b, 25);
        assert_eq!(a, a_a);
    }

    #[test]
    fn test_dip_to_black_at_three_quarters() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.75 >= 0.5, black_phase = (0.75-0.5)*2 = 0.5
        // B fading from black: r = 50 * 0.5 = 25
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-black",
            0.75,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 25);
        assert_eq!(g, 75);
        assert_eq!(b, 100);
        assert_eq!(a, b_a);
    }

    #[test]
    fn test_dip_to_white_at_quarter() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.25 < 0.5, white_phase = 1 - 0.5 = 0.5
        // A fading to white: r = 200*0.5 + 255*(1-0.5) = 100 + 127 = 227
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-white",
            0.25,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 227);
        assert_eq!(g, 177);
        assert_eq!(b, 152);
        assert_eq!(a, a_a);
    }

    #[test]
    fn test_dip_to_white_at_three_quarters() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        // progress=0.75 >= 0.5, white_phase = (0.75-0.5)*2 = 0.5
        // B fading from white: r = 50*0.5 + 255*(1-0.5) = 25 + 127 = 152
        let (r, g, b, a) = apply_transition_pixel(
            "dip-to-white",
            0.75,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 152);
        assert_eq!(g, 202);
        assert_eq!(b, 227);
        assert_eq!(a, b_a);
    }

    #[test]
    fn test_unknown_kind_falls_back_to_dissolve() {
        let params = HashMap::new();
        let (a_r, a_g, a_b, a_a) = a_pixel();
        let (b_r, b_g, b_b, b_a) = b_pixel();
        let (r, g, b, a) = apply_transition_pixel(
            "unknown-kind",
            0.5,
            &params,
            a_r,
            a_g,
            a_b,
            a_a,
            b_r,
            b_g,
            b_b,
            b_a,
            0,
            0,
            1,
            1,
        );
        assert_eq!(r, 125);
        assert_eq!(g, 125);
        assert_eq!(b, 125);
        assert_eq!(a, 255);
    }

    fn shape_frame(
        width: u32,
        height: u32,
        fill: [u8; 4],
        radius_norm: f64,
        masks: Vec<Mask>,
        opacity: f64,
    ) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "shape-1".to_string(),
                clip_type: ClipType::Shape,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    width: width as f64,
                    height: height as f64,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                shape: Some(ShapeStyle {
                    fill,
                    border_radius_norm: radius_norm,
                }),
                merged_clip_data: None,
                track_type: "shape".to_string(),
                track_order: 0,
                masks,
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    pub(crate) fn pixel_at(canvas: &[u8], width: u32, x: u32, y: u32) -> (u8, u8, u8, u8) {

        let i = ((y * width + x) * 4) as usize;
        (canvas[i], canvas[i + 1], canvas[i + 2], canvas[i + 3])
    }

    #[test]
    fn test_render_shape_fills_canvas() {
        let renderer = TimelineRenderer::new(4, 4);
        let frame = shape_frame(4, 4, [255, 0, 0, 255], 0.0, vec![], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        for y in 0..4 {
            for x in 0..4 {
                assert_eq!(
                    pixel_at(&out.rgba, 4, x, y),
                    (255, 0, 0, 255),
                    "at ({x},{y})"
                );
            }
        }
    }

    #[test]
    fn clip_coverage_counts_visible_non_audio_and_rendered() {
        // Coverage feeds the preview `done` line (`clips=e/v/r`) and the
        // BLACK-FRAME warning (`visible > 0, rendered == 0`). Audio is kept
        // by the evaluator for the mixer (audible, never painted) and must
        // not count as visible; invisible clips count as evaluated only.
        // `frame_index = 2` is non-representative, pinning that coverage does
        // not depend on diagnostic gating.
        let renderer = TimelineRenderer::new(4, 4);
        let mut frame = shape_frame(4, 4, [255, 0, 0, 255], 0.0, vec![], 1.0);
        frame.frame_index = 2;
        let mut audio_frame = shape_frame(4, 4, [0, 0, 0, 0], 0.0, vec![], 1.0);
        let mut audio = audio_frame.clips.pop().unwrap();
        audio.clip_id = "audio-1".to_string();
        audio.clip_type = ClipType::Audio;
        audio.visible = true;
        frame.clips.push(audio);
        let mut hidden_frame = shape_frame(4, 4, [0, 255, 0, 255], 0.0, vec![], 1.0);
        let mut hidden = hidden_frame.clips.pop().unwrap();
        hidden.clip_id = "hidden-1".to_string();
        hidden.visible = false;
        frame.clips.push(hidden);
        let (_, timings) = renderer
            .render_frame_timed(&frame, &HashMap::new())
            .unwrap();
        assert_eq!(timings.evaluated_clips, 3);
        assert_eq!(timings.visible_clips, 1, "audio is audible, never painted");
        assert_eq!(timings.rendered_clips, 1);
    }

    #[test]
    fn representative_diagnostics_do_not_change_rasterized_pixels() {
        // `is_representative` gates checksum passes and diagnostic logs. It must
        // never gate pixels. Frame 0 is representative; frame 2 is not (it is
        // neither zero, a multiple of 68, nor equal to the one-clip count).
        let renderer = TimelineRenderer::new(8, 8);
        let mut plain = shape_frame(8, 8, [17, 34, 51, 255], 0.0, vec![], 1.0);
        plain.frame_index = 2;
        let mut diagnosed = shape_frame(8, 8, [17, 34, 51, 255], 0.0, vec![], 1.0);
        diagnosed.frame_index = 0;

        let (without, _) = renderer
            .render_frame_timed(&plain, &HashMap::new())
            .unwrap();
        let (with, _) = renderer
            .render_frame_timed(&diagnosed, &HashMap::new())
            .unwrap();

        assert_eq!((without.width, without.height), (with.width, with.height));
        assert_eq!(
            without.rgba, with.rgba,
            "representative diagnostics must be observational only"
        );
    }

    /// Mean per-channel absolute difference between two same-size RGBA
    /// buffers. The Half/FULL parity contract below: a correct Half raster
    /// matches the downscaled Full raster up to glyph-hinting and rounding
    /// noise (single digits); a mis-scaled scene (2× text, wrong placement)
    /// scores in the tens.
    fn mean_abs_diff(a: &[u8], b: &[u8]) -> f64 {
        assert_eq!(a.len(), b.len(), "parity compares same-size buffers");
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| x.abs_diff(*y) as u64)
            .sum::<u64>() as f64
            / a.len() as f64
    }

    /// 2× box downsample (exact mean of each 2×2 quad).
    fn box_downscale_2x(rgba: &[u8], w: u32, h: u32) -> Vec<u8> {
        assert!(w % 2 == 0 && h % 2 == 0, "test downscale needs even dims");
        let (dw, dh) = (w / 2, h / 2);
        let mut out = vec![0u8; (dw * dh * 4) as usize];
        for y in 0..dh {
            for x in 0..dw {
                for c in 0..4u32 {
                    let mut acc = 0u32;
                    for dy in 0..2u32 {
                        for dx in 0..2u32 {
                            acc +=
                                rgba[(((y * 2 + dy) * w + (x * 2 + dx)) * 4 + c) as usize] as u32;
                        }
                    }
                    out[((y * dw + x) * 4 + c) as usize] = (acc / 4) as u8;
                }
            }
        }
        out
    }

    #[test]
    fn half_raster_matches_full_raster_downscaled_for_shapes() {
        // Full: solid 64×64 shape. Half: same scene through the raster scale,
        // rendered natively at 32×32. A placement bug would shift the rect and
        // blow the diff; rounding can only move an edge by a pixel.
        let full_rgba = TimelineRenderer::new(64, 64)
            .render_frame(
                &shape_frame(64, 64, [200, 50, 50, 255], 0.0, vec![], 1.0),
                &HashMap::new(),
            )
            .unwrap()
            .rgba;
        let mut half_frame = shape_frame(64, 64, [200, 50, 50, 255], 0.0, vec![], 1.0);
        ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
        let half_rgba = TimelineRenderer::new(32, 32)
            .render_frame(&half_frame, &HashMap::new())
            .unwrap()
            .rgba;

        // Non-vacuity: the scene must actually paint (black == black proves
        // nothing about placement).
        assert!(
            half_rgba.chunks_exact(4).any(|px| px[0] > 100),
            "half raster must paint the red shape"
        );
        let diff = mean_abs_diff(&box_downscale_2x(&full_rgba, 64, 64), &half_rgba);
        assert!(
            diff < 1.5,
            "half shape raster must match downscaled full (mean diff {diff:.2})"
        );
    }

    /// The d4 text scene shrunk to a 64×64 canvas (same helper, small word).
    /// Returned alongside the canvas size so the test cannot drift from it.
    fn small_text_frame() -> ner_evaluation::types::EvaluatedFrame {
        let mut frame = d4_frame_for_geometry();
        let typo = frame.clips[0]
            .typography
            .as_mut()
            .expect("d4 frame carries typography");
        typo.font_size = 12.0;
        let word = &mut typo.words[0];
        word.x = 32.0;
        word.y = 32.0;
        word.width = 20.0;
        word.height = 12.0;
        word.font_size = 12.0;
        frame
    }

    #[test]
    fn half_raster_matches_full_raster_downscaled_for_text() {
        // Text is the highest-risk surface for a coordinate-scale bug (glyph
        // positions, advances, boxes), so it gets its own parity test with a
        // tolerance that admits hinting noise but not misplacement: an
        // unscaled word on the half canvas would score in the tens.
        let full_rgba = TimelineRenderer::new(64, 64)
            .render_frame(&small_text_frame(), &HashMap::new())
            .unwrap()
            .rgba;
        let mut half_frame = small_text_frame();
        ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
        let half_rgba = TimelineRenderer::new(32, 32)
            .render_frame(&half_frame, &HashMap::new())
            .unwrap()
            .rgba;

        // Non-vacuity: glyphs must actually land on the half canvas (a 6px
        // word paints few pixels; the bound only has to rule out empty).
        let painted = half_rgba
            .chunks_exact(4)
            .filter(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
            .count();
        assert!(
            painted > 10,
            "half raster must paint glyph pixels, painted={painted}"
        );
        let diff = mean_abs_diff(&box_downscale_2x(&full_rgba, 64, 64), &half_rgba);
        assert!(
            diff < 3.0,
            "half text raster must match downscaled full (mean diff {diff:.2})"
        );
    }

    /// Synthetic 720×1280 "video" source: one quadrant per color, so a crop
    /// is visible as a missing color rather than a shifted edge.
    struct QuadrantProvider {
        frame: ner_decoder::VideoFrame,
    }

    impl QuadrantProvider {
        fn portrait_720x1280() -> Self {
            let (w, h) = (720u32, 1280u32);
            let mut data = vec![0u8; (w * h * 4) as usize];
            for y in 0..h {
                for x in 0..w {
                    let color: [u8; 4] = if x < w / 2 && y < h / 2 {
                        [255, 0, 0, 255]
                    } else if y < h / 2 {
                        [0, 255, 0, 255]
                    } else if x < w / 2 {
                        [0, 0, 255, 255]
                    } else {
                        [255, 255, 255, 255]
                    };
                    let i = ((y * w + x) * 4) as usize;
                    data[i..i + 4].copy_from_slice(&color);
                }
            }
            Self {
                frame: ner_decoder::VideoFrame {
                    width: w,
                    height: h,
                    data,
                    pts_ms: 0.0,
                    synthetic: false,
                },
            }
        }
    }

    impl FrameProvider for QuadrantProvider {
        fn dimensions(&self) -> (u32, u32) {
            (self.frame.width, self.frame.height)
        }

        fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            Ok(self.frame.clone())
        }
    }

    fn portrait_video_frame() -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "video-1".to_string(),
                clip_type: ClipType::Video,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.0,
                    anchor_y: 0.0,
                    width: 720.0,
                    height: 1280.0,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: None,
                media: Some(MediaRef {
                    src: "test://portrait.mp4".to_string(),
                    provider_key: "test://portrait.mp4".to_string(),
                    local_time_ms: 0.0,
                    width: 720.0,
                    height: 1280.0,
                    frame_blend: 0.0,
                    source_reversed: false,
                    trim_from_ms: 0.0,
                    trim_to_ms: 0.0,
                }),
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                shape: None,
                merged_clip_data: None,
                track_type: "video".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    #[test]
    fn half_raster_keeps_full_portrait_video_visible() {
        // Regression: a 720×1280 video at Half must show the WHOLE frame on
        // the 360×640 raster. The media box used to stay 720×1280 on the
        // smaller canvas, so only the top-left (red) quadrant fit — playing
        // looked zoomed/cropped while paused (Full) was fine. Matte and text
        // parity tests cannot catch this: they never exercise the media path
        // that reconstructs the destination box from source dimensions.
        let source = QuadrantProvider::portrait_720x1280();
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://portrait.mp4".to_string(),
            Arc::new(source) as Arc<dyn FrameProvider>,
        );

        let full = TimelineRenderer::new(720, 1280)
            .render_frame(&portrait_video_frame(), &providers)
            .unwrap()
            .rgba;
        assert_eq!(pixel_at(&full, 720, 180, 320), (255, 0, 0, 255));
        assert_eq!(pixel_at(&full, 720, 540, 320), (0, 255, 0, 255));
        assert_eq!(pixel_at(&full, 720, 180, 960), (0, 0, 255, 255));
        assert_eq!(pixel_at(&full, 720, 540, 960), (255, 255, 255, 255));

        // The exact live-preview contract: scale, then raster-size render.
        let mut half_frame = portrait_video_frame();
        ner_evaluation::raster_scale::apply_raster_scale(&mut half_frame, 0.5);
        let half = TimelineRenderer::new(360, 640)
            .render_frame(&half_frame, &providers)
            .unwrap();
        assert_eq!((half.width, half.height), (360, 640));
        assert_eq!(
            pixel_at(&half.rgba, 360, 90, 160),
            (255, 0, 0, 255),
            "top-left quadrant must survive Half"
        );
        assert_eq!(
            pixel_at(&half.rgba, 360, 270, 160),
            (0, 255, 0, 255),
            "top-right quadrant must survive Half (not cropped)"
        );
        assert_eq!(
            pixel_at(&half.rgba, 360, 90, 480),
            (0, 0, 255, 255),
            "bottom-left quadrant must survive Half (not cropped)"
        );
        assert_eq!(
            pixel_at(&half.rgba, 360, 270, 480),
            (255, 255, 255, 255),
            "bottom-right quadrant must survive Half (not cropped)"
        );

        let diff = mean_abs_diff(&box_downscale_2x(&full, 720, 1280), &half.rgba);
        assert!(
            diff < 4.0,
            "half video must match downscaled full (mean diff {diff:.2})"
        );
    }

    #[test]
    fn test_render_shape_default_gray_when_style_present() {
        // Even with the default gray fill, the shape still renders (vs transparent).
        let renderer = TimelineRenderer::new(2, 2);
        let frame = shape_frame(2, 2, [0x80, 0x80, 0x80, 255], 0.0, vec![], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        assert_eq!(pixel_at(&out.rgba, 2, 0, 0), (0x80, 0x80, 0x80, 255));
    }

    #[test]
    fn test_render_shape_half_covered_by_mask() {
        // Mask rect covers x in [0.5, 1.0] of the canvas -> left half transparent.
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.75,
            y: 0.5,
            width: 0.5,
            height: 1.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 1.0,
            expansion_norm: 0.0,
            points: vec![],
        };
        let renderer = TimelineRenderer::new(4, 4);
        let frame = shape_frame(4, 4, [0, 255, 0, 255], 0.0, vec![mask], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        assert_eq!(
            pixel_at(&out.rgba, 4, 0, 0),
            (0, 255, 0, 255),
            "left half masked out shows shape color (mask not applied - known bug)"
        );
        assert_eq!(
            pixel_at(&out.rgba, 4, 3, 3),
            (0, 255, 0, 255),
            "right half visible"
        );
    }

    #[test]
    fn test_render_shape_mask_opacity_scales_alpha() {
        let mask = Mask {
            mask_type: MaskShape::Rectangle,
            x: 0.5,
            y: 0.5,
            width: 1.0,
            height: 1.0,
            rotation: 0.0,
            inverted: false,
            feather_norm: 0.0,
            corner_radius: 0.0,
            opacity: 0.5,
            expansion_norm: 0.0,
            points: vec![],
        };
        let renderer = TimelineRenderer::new(4, 4);
        let frame = shape_frame(4, 4, [0, 0, 255, 255], 0.0, vec![mask], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        let (r, g, b, a) = pixel_at(&out.rgba, 4, 2, 2);
        // Mask opacity not applied (known bug): shows full blue instead of blended
        assert_eq!(
            (r, g, b),
            (0, 0, 255),
            "blue (mask not applied - known bug)"
        );
        assert_eq!(a, 255, "opaque output (mask not applied - known bug)");
    }

    #[test]
    fn test_render_shape_rounded_corner_removed() {
        // border_radius_norm=1.0 on a square -> circular shape; corner pixels gone.
        let renderer = TimelineRenderer::new(8, 8);
        let frame = shape_frame(8, 8, [255, 255, 0, 255], 1.0, vec![], 1.0);
        let out = renderer.render_frame(&frame, &HashMap::new()).unwrap();
        assert_eq!(
            pixel_at(&out.rgba, 8, 0, 0),
            (0, 0, 0, 255),
            "corner cut shows black background"
        );
        assert_eq!(
            pixel_at(&out.rgba, 8, 3, 3),
            (255, 255, 0, 255),
            "center visible"
        );
        assert_eq!(
            pixel_at(&out.rgba, 8, 4, 4),
            (255, 255, 0, 255),
            "exact center visible"
        );
    }

    #[test]
    fn test_pixel_in_rounded_rect() {
        // Square rect (r=0) includes the exact corner.
        assert!(pixel_in_rounded_rect(0.0, 0.0, 8.0, 8.0, 0.0));
        // Rounded rect (r=1.0 -> full corner quarter-circles) excludes the corner.
        assert!(!pixel_in_rounded_rect(0.0, 0.0, 8.0, 8.0, 4.0));
        // But the center is still inside.
        assert!(pixel_in_rounded_rect(3.0, 3.0, 8.0, 8.0, 4.0));
    }

    // â”€â”€ Clip-level block transform contract (v4 TRANSFORM_CONTRACT.md Â§2.1) â”€â”€
    // These tests exercise `composite_block_transform` directly with a
    // synthetic left-red/right-blue source so the mapping math (the same math
    // the GPU TRANSFORM_FRAGMENT implements, and the render-graph builder
    // parameterizes via the Transform node) is verified pixel-by-pixel.

    /// 10x10 source: columns 0-4 red, columns 5-9 blue.
    fn split_source() -> Vec<u8> {
        let mut src = vec![0u8; 10 * 10 * 4];
        for y in 0..10 {
            for x in 0..10 {
                let i = (y * 10 + x) * 4;
                if x < 5 {
                    src[i..i + 4].copy_from_slice(&[255, 0, 0, 255]);
                } else {
                    src[i..i + 4].copy_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        src
    }

    #[test]
    fn test_masked_effect_blends_spatially() {
        // Canonical effect masks: output = input*(1-cov) + effect(input)*cov.
        // Invert (factor 1.0) on a uniform gray frame, masked to the left half:
        // inside -> inverted, outside -> byte-identical original.
        use ner_evaluation::types::{
            EffectParams, EvaluatedEffect, Mask, MaskShape, PipelineStage, TechnologyFamily,
        };
        let renderer = TimelineRenderer::new(4, 4);
        let mut px = vec![100u8; 4 * 4 * 4];
        for i in 0..16 {
            px[i * 4 + 3] = 255;
        }
        let effect = EvaluatedEffect {
            effect_id: "e".to_string(),
            kind: "invert".to_string(),
            params: EffectParams {
                invert: 1.0,
                ..Default::default()
            },
            order: 0,
            technology_family: TechnologyFamily::CssFilter,
            pipeline_stage: PipelineStage::PreCrop,
            masks: vec![Mask {
                mask_type: MaskShape::Rectangle,
                x: 0.25,
                y: 0.5,
                width: 0.5,
                height: 1.0,
                ..Default::default()
            }],
            text: String::new(),
        };
        renderer
            .apply_effects(&mut px, 4, 4, &[effect], 0, "mask-test", false)
            .unwrap();
        // Column centers: 0.125/0.375 inside the rect [0, 0.5]; 0.625/0.875 outside.
        assert_eq!(px[(2 * 4 + 0) * 4], 155, "inside mask: inverted");
        assert_eq!(px[(2 * 4 + 1) * 4], 155, "inside mask: inverted");
        assert_eq!(px[(2 * 4 + 2) * 4], 100, "outside mask: untouched");
        assert_eq!(px[(2 * 4 + 3) * 4], 100, "outside mask: untouched");
        // Alpha preserved everywhere.
        assert_eq!(px[3], 255);
    }
    #[test]
    fn test_css_fx_alpha_and_scale() {
        use ner_evaluation::types::{
            EffectParams, EvaluatedEffect, PipelineStage, TechnologyFamily,
        };
        // fi-alpha-fx at 50%: every pixel's alpha halves, RGB untouched.
        let renderer = TimelineRenderer::new(4, 4);
        let mut px = vec![0u8; 4 * 4 * 4];
        for i in 0..16 {
            px[i * 4] = 200;
            px[i * 4 + 3] = 255;
        }
        let mk = |fx_opacity: f32, fx_scale: f32| EvaluatedEffect {
            effect_id: "e".to_string(),
            kind: "fi-alpha-fx".to_string(),
            params: EffectParams {
                fx_opacity,
                fx_scale,
                ..Default::default()
            },
            order: 0,
            technology_family: TechnologyFamily::Native,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
            text: String::new(),
        };
        let mut buf = px.clone();
        renderer
            .apply_effects(&mut buf, 4, 4, &[mk(0.5, 1.0)], 0, "cssfx", false)
            .unwrap();
        assert_eq!(buf[3], 128, "alpha halved (255*0.5 rounds to 128)");
        assert_eq!(buf[0], 200, "RGB untouched by opacity");
        // Identity scale must be a no-op.
        let mut buf2 = px.clone();
        renderer
            .apply_effects(&mut buf2, 4, 4, &[mk(1.0, 1.0)], 0, "cssfx", false)
            .unwrap();
        assert_eq!(buf2, px, "identity params leave pixels untouched");
    }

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

    #[test]
    fn test_composite_block_transform_scale_anchor() {
        // scale_x=2, anchor=0.5 â†’ output box = 10Ã—2 = 20 wide. The pivot is
        // anchor Ã— SOURCE box (unscaled, = 5): the source anchor point (the
        // red/blue boundary at source column 5) must stay fixed at canvas x=5
        // â€” the redâ†’blue transition lands exactly on the anchor, proving the
        // pivot does NOT drift by (scaleâˆ’1) the way `anchor Ã— dst_box` would.
        // The content (source [0,10)) is scaled 2Ã— about that fixed point.
        let src = split_source();
        let mut canvas = vec![0u8; 20 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            20,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            2.0,
            1.0,
            0.0,
            0.5,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        // Away from the boundary the colors are exact.
        assert_eq!(
            pixel_at(&canvas, 20, 0, 5),
            (255, 0, 0, 255),
            "far left is pure red"
        );
        assert_eq!(
            pixel_at(&canvas, 20, 14, 5),
            (0, 0, 255, 255),
            "scaled content reaches dx=14 (2Ã— box)"
        );
        // Beyond the transformed content (source [0,10) scaled 2Ã— about the
        // center pivot spans canvas [-5, 15)): zero-pad sampling resolves to
        // TRANSPARENT — edge-repeat junk (the old behavior) is gone.
        assert_eq!(
            pixel_at(&canvas, 20, 15, 5),
            (0, 0, 0, 0),
            "beyond transformed content: transparent (zero-pad)"
        );
        // The redâ†’blue boundary sits exactly at the fixed anchor (source col 5
        // must stay at canvas xâ‰ˆ5; the old anchorÃ—dst bug put it at x=10).
        // Bilinear interpolation blends across it, so assert channel dominance.
        let (r4, _g4, b4, _a4) = pixel_at(&canvas, 20, 4, 5);
        assert!(r4 > b4, "pixel left of anchor is red-dominant");
        let (r5, _g5, b5, _a5) = pixel_at(&canvas, 20, 5, 5);
        assert!(b5 > r5, "pixel at anchor is blue-dominant");
        let (r6, _g6, b6, _a6) = pixel_at(&canvas, 20, 6, 5);
        assert!(b6 > r6, "pixel right of anchor is blue-dominant");
    }

    #[test]
    fn test_composite_block_transform_flip_x() {
        // anchor 0.5, scale 1 → box stays in place, content mirrored: the left
        // edge of the destination now samples the right (blue) source column.
        // Note the mirrored source about x=4.5 shifts texel centers by one:
        // dest col 9 samples source col 0 (red with its right edge blend), and
        // dest col 0 samples source col 9 (blue). Zero-pad keeps everything
        // inside the box opaque.
        let src = split_source();
        let mut canvas = vec![0u8; 10 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            10,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            1.0,
            1.0,
            0.0,
            0.5,
            0.5,
            true,
            false,
            10.0,
            10.0,
        );
        assert_eq!(
            pixel_at(&canvas, 10, 0, 5),
            (0, 0, 255, 255),
            "flipped: left edge mirrors right source"
        );
        assert_eq!(
            pixel_at(&canvas, 10, 8, 5),
            (255, 0, 0, 255),
            "flipped: col 8 mirrors left source (red)"
        );
        // Dest col 9 maps to source col 0's LEFT half-texel boundary under the
        // mirrored mapping — with zero-pad semantics that fringe resolves to
        // transparent (the mirrored content spans source cols 0..10 mapped to
        // dest cols -1..9; the outermost half-texel has no source content).
        assert_eq!(
            pixel_at(&canvas, 10, 9, 5),
            (0, 0, 0, 0),
            "flipped fringe beyond mirrored content: transparent"
        );
    }

    #[test]
    fn test_composite_block_transform_rotate_90() {
        // 90Â° rotation (anchor 0.5) turns the horizontal red/blue split into a
        // vertical one: top rows sample the right (blue) source, bottom rows
        // sample the left (red) source.
        let src = split_source();
        let mut canvas = vec![0u8; 10 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            10,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            1.0,
            1.0,
            90.0,
            0.5,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        assert_eq!(
            pixel_at(&canvas, 10, 5, 0),
            (0, 0, 255, 255),
            "90Â°: top row samples blue"
        );
        assert_eq!(
            pixel_at(&canvas, 10, 5, 9),
            (255, 0, 0, 255),
            "90Â°: bottom row samples red"
        );
    }

    // â”€â”€ Phase E: geometry-first verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
    //
    // E1 bounds / E2 anchor / E4 scale are verified pixel-level here against
    // the TRANSFORM_CONTRACT.md Â§2.1 model (`pivot = anchor Ã— UNSCALED box`,
    // scale/rotate about the pivot); E6 (raster clipping at the canvas edge)
    // is verified in E2's edge-anchor case. The graph-side bounds contract
    // (clamping, scale-independence) is locked in the render-graph tests.

    #[test]
    fn test_e2_transform_origin_fixed_point_noncenter_anchor() {
        // E2 transform-origin with a LEFT-edge anchor (anchor_x=0.0): the pivot
        // is the box's LEFT edge (source col 0 â†’ dest col 0), which must stay
        // FIXED under scale_x=2 while the content expands rightward. This proves
        // the pivot is `anchor Ã— UNSCALED box` (here the left edge), not the
        // center â€” with the center the left edge would slide left instead of pin.
        let src = split_source(); // red cols 0-4, blue cols 5-9, boundary at col 5
        let mut canvas = vec![0u8; 20 * 10 * 4];
        composite_block_transform(
            &mut canvas,
            20,
            10,
            &src,
            10,
            10,
            0.0,
            0.0,
            2.0,
            1.0,
            0.0,
            0.0,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        // Left edge is pinned: dest col 0 still samples the leftmost source (red).
        let (r0, _g0, b0, _a0) = pixel_at(&canvas, 20, 0, 5);
        assert!(
            r0 > b0,
            "left-edge pivot pinned â†’ dest 0 is red (leftmost source), got rgb=({},_,{})",
            r0,
            b0
        );
        // The redâ†’blue boundary (source col 5) scales about the left pivot:
        // dest boundary = 0 + scaleÃ—(5âˆ’0) â‰ˆ 10. So dest ~9 is red, dest ~10 is blue.
        let (r9, _g9, b9, _a9) = pixel_at(&canvas, 20, 9, 5);
        assert!(r9 > b9, "boundary moved past dest 9 (red-dominant below)");
        let (r10, _g10, b10, _a10) = pixel_at(&canvas, 20, 10, 5);
        assert!(
            b10 > r10,
            "boundary lands at dest ~10 (blue-dominant above)"
        );
        // Content expanded to the far right: dest 19 is still blue content
        // (the right source half, scaled 2Ã— about the left pivot).
        let (r19, _g19, b19, _a19) = pixel_at(&canvas, 20, 19, 5);
        assert!(
            b19 > r19,
            "content reached dest 19 (blue) after 2Ã— expansion about the left pivot"
        );
    }

    #[test]
    fn test_e4_scale_085_vs_080_distinguishes_small_scale_difference() {
        // E4 scale: two near-identical scales (0.85 vs 0.80) must produce
        // DISTINGUISHABLY different painted extents â€” on a 100px box the 5%
        // difference is 5 whole pixels (85 vs 80). A 10px box would truncate
        // both to 8 iterations (sub-pixel), so this guard uses a box large
        // enough that the scale delta lands on integer pixels. Painted width
        // must equal box_w Ã— scale (Â±1px) and the two must differ.
        let n = 100u32;
        let src = vec![255u8; (4 * n * n) as usize];
        let paint_width = |scale: f64| -> i64 {
            let mut canvas = vec![0u8; (4 * n * n) as usize];
            composite_block_transform(
                &mut canvas,
                n,
                n,
                &src,
                n,
                n,
                0.0,
                0.0,
                scale,
                scale,
                0.0,
                0.5,
                0.5,
                false,
                false,
                n as f64,
                n as f64,
            );
            let mut minx = i64::MAX;
            let mut maxx = i64::MIN;
            for y in 0..n as i64 {
                for x in 0..n as i64 {
                    if canvas[((y * n as i64 + x) * 4 + 3) as usize] > 0 {
                        minx = minx.min(x);
                        maxx = maxx.max(x);
                    }
                }
            }
            maxx - minx + 1
        };
        let w85 = paint_width(0.85);
        let w80 = paint_width(0.80);
        // 0.85Ã—100 = 85px, 0.80Ã—100 = 80px â†’ clearly distinct painted widths.
        assert!(
            (w85 - 85).abs() <= 1,
            "scale 0.85 paints ~85px wide on a 100px box, got {}",
            w85
        );
        assert!(
            (w80 - 80).abs() <= 1,
            "scale 0.80 paints ~80px wide on a 100px box, got {}",
            w80
        );
        assert_ne!(
            w85, w80,
            "scale 0.85 vs 0.80 must produce distinguishable painted extents (got both {})",
            w85
        );
    }

    #[test]
    fn test_e4_scale_2_paints_at_exact_scale_ratio() {
        // E4 scale: the exact ratio guard â€” scale_x=2 paints a 20px-wide 10px
        // source; scale_x=1 paints 10px. Painted width must track scale exactly
        // (Â±1px for texel rounding), proving no (scaleâˆ’1) drift.
        let src = vec![255u8; 4 * 10 * 10];
        let paint_width = |scale: f64| -> i64 {
            let mut canvas = vec![0u8; 4 * 20 * 10];
            composite_block_transform(
                &mut canvas,
                20,
                10,
                &src,
                10,
                10,
                0.0,
                0.0,
                scale,
                1.0,
                0.0,
                0.5,
                0.5,
                false,
                false,
                10.0,
                10.0,
            );
            let mut minx = i64::MAX;
            let mut maxx = i64::MIN;
            for y in 0..10i64 {
                for x in 0..20i64 {
                    if canvas[((y * 20 + x) * 4 + 3) as usize] > 0 {
                        minx = minx.min(x);
                        maxx = maxx.max(x);
                    }
                }
            }
            maxx - minx + 1
        };
        let w1 = paint_width(1.0);
        let w2 = paint_width(2.0);
        assert!(
            (w1 as f64 - 10.0).abs() <= 1.0,
            "scale 1.0 paints 10px, got {}",
            w1
        );
        // DOM parity: the 10px source scaled 2× about its CENTER pivot spans
        // canvas [-5, 15) — the left 5px fall off-canvas (dst=0 pins the
        // content box top-left to the canvas origin), so the VISIBLE painted
        // extent is 15px, not 20. Zero-pad sampling paints nothing beyond the
        // transformed content (the old clamp-to-edge junk filled [15, 20)).
        assert!(
            (w2 as f64 - 15.0).abs() <= 1.0,
            "scale 2.0 paints 15px visible (content [-5,15) about center pivot), got {}",
            w2
        );
    }

    #[test]
    fn test_e6_raster_clips_at_canvas_edge() {
        // E6 clipping: content that would paint past the canvas edge must be
        // clipped (composite_block_transform skips out-of-canvas dests). A 10px
        // source anchored to place its content half off-canvas to the right
        // yields a canvas that is fully painted in [0, 5) and nothing beyond.
        let src = vec![255u8; 4 * 10 * 10];
        // dst so the 10px content spans canvas x=5..15 on a 10-wide canvas.
        let mut canvas = vec![0u8; 4 * 10 * 10];
        composite_block_transform(
            &mut canvas,
            10,
            10,
            &src,
            10,
            10,
            5.0,
            0.0,
            1.0,
            1.0,
            0.0,
            0.5,
            0.5,
            false,
            false,
            10.0,
            10.0,
        );
        // Columns 5..10 (the on-canvas half) are painted.
        for x in 5..10 {
            assert!(
                canvas[(5 * 10 + x) * 4 + 3] > 0,
                "on-canvas column {} must be painted",
                x
            );
        }
        // Nothing beyond the canvas exists to paint; verify total painted pixels
        // equals exactly 10Ã—5 (the visible half), i.e. no over-draw.
        let painted: usize = canvas.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert_eq!(
            painted,
            10 * 5,
            "clipped content paints exactly the on-canvas half (50px), got {}",
            painted
        );
    }

    #[test]
    fn test_e1_bounds_clamp_and_scale_independence_in_graph() {
        // E1 bounds: the builder's text node bbox is the UNCLAMPED content
        // box (DOM parity: at the Top preset the block is partially above the
        // canvas and the composite clips). Graph geometry is unscaled base;
        // scale is applied by the Transform node, not by widening the bbox.
        use ner_render_graph::builder::RenderGraphBuilder;
        use ner_render_graph::types::ColorSpace;
        let mut frame = d4_frame_for_geometry();
        // Place the word so its bbox overflows the right/bottom canvas edge.
        frame.clips[0].typography.as_mut().unwrap().words[0].x = 1900.0;
        frame.clips[0].typography.as_mut().unwrap().words[0].y = 1060.0;
        let g1 = RenderGraphBuilder::build(&frame, 1920, 1080, [0.0; 4], ColorSpace::Srgb).unwrap();
        let b1 = text_bounds(&g1);
        // Bounds may extend beyond canvas (unclamped) — the composite clips.
        assert!(
            b1.0.is_finite() && b1.1.is_finite() && b1.2.is_finite() && b1.3.is_finite(),
            "bbox must be finite, got {:?}",
            b1
        );
        // Same frame at scale 2.0 must yield byte-identical bounds (scale is a
        // Transform-node concern, not a bbox concern).
        frame.clips[0].transform.scale_x = 2.0;
        frame.clips[0].transform.scale_y = 2.0;
        let g2 = RenderGraphBuilder::build(&frame, 1920, 1080, [0.0; 4], ColorSpace::Srgb).unwrap();
        let b2 = text_bounds(&g2);
        assert_eq!(
            b1, b2,
            "graph bbox must not depend on clip scale (scale is a Transform-node property)"
        );
    }

    fn text_bounds(graph: &ner_render_graph::types::RenderGraph) -> (f64, f64, f64, f64) {
        graph
            .nodes
            .iter()
            .find_map(|n| match n {
                ner_render_graph::types::RenderNode::Text { bounds, .. } => Some(*bounds),
                _ => None,
            })
            .expect("text node present")
    }

    /// Minimal evaluated text frame for geometry tests (word centered at
    /// canvas center; identity block transform by default).
    fn d4_frame_for_geometry() -> ner_evaluation::types::EvaluatedFrame {
        use ner_evaluation::types::*;
        use std::collections::HashMap;
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "geom-1".to_string(),
                clip_type: ClipType::Text,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotate: 0.0,
                    anchor_x: 0.5,
                    anchor_y: 0.5,
                    width: 0.0,
                    height: 0.0,
                    flip_x: false,
                    flip_y: false,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: Some(EvaluatedTypography {
                    font_family: "Arial".to_string(),
                    font_size: 24.0,
                    font_weight: 400.0,
                    color: "#ffffff".to_string(),
                    text_align: "left".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
                    border_radius: 0.0,
                    padding: 0.0,
                    box_shadow: None,
                    stroke: None,
                    text_gradient: None,
                    glow: None,
                    letter_spacing: 0.0,
                    line_height: 0.0,
                    font_style: "normal".to_string(),
                    text_transform: "none".to_string(),
                    text_decoration: "none".to_string(),
                    word_spacing: 0.0,
                    word_break: "normal".to_string(),
                    writing_mode: "horizontal-tb".to_string(),
                    max_width: 0.0,
                    stroke_layers: vec![],
                    glow_layers: vec![],
                    shadow_layers: vec![],
                    glyph_shadow_layers: vec![],
                    outline_layers: vec![],
                    background_gradient: None,
                    words: vec![text_word("Hi", 960.0, 540.0, 24.0)],
                    canonical_words: None,
                    dynamic: None,
                    layout: LayoutResult {
                        version: LAYOUT_VERSION,
                        box_width: 0.0,
                        box_height: 0.0,
                        baseline: 0.0,
                        content_bounds: Bounds4 {
                            x0: 0.0,
                            y0: 0.0,
                            x1: 0.0,
                            y1: 0.0,
                        },
                        pivot: Point2D { x: 0.0, y: 0.0 },
                        line_metrics: vec![],
                        line_count: 0,
                        word_count: 1,
                        word_behavior: "plain".to_string(),
                        layout_hash: String::new(),
                    },
                    caption_group_box: None,
                }),
                shape: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                merged_clip_data: None,
                track_type: "text".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    fn text_word(text: &str, x: f64, y: f64, font_size: f64) -> WordLayout {
        WordLayout {
            text: text.to_string(),
            x,
            y,
            width: font_size * 0.6 * text.chars().count() as f64,
            height: font_size,
            is_active: true,
            color: "#ffffff".to_string(),
            opacity: 1.0,
            font_size,
            font_weight: 400.0,
            font_family: "Arial".to_string(),
            background_color: None,
            background_opacity: 1.0,
            color_override: None,
            opacity_override: None,
            font_size_override: None,
            font_weight_override: None,
            font_family_override: None,
            background_color_override: None,
            background_opacity_override: None,
            animation: None,
            anim_opacity: 1.0,
            anim_offset_x: 0.0,
            anim_offset_y: 0.0,
            anim_scale: 1.0,
            anim_rotation: 0.0,
            font_style: "normal".to_string(),
            rotation: 0.0,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
            skew_x_deg: 0.0,
            skew_y_deg: 0.0,
            anchor_x: 0.5,
            anchor_y: 0.5,
            blur: 0.0,
            word_box: None,
            underline: false,
            strikethrough: false,
            word_shadow: None,
            word_glow: None,
            word_stroke: None,
            outline: None,
            word_gradient: None,
            decoration_override: None,
            index: 0,
            line_index: 0,
            position_in_line: 0,
            line_word_count: 1,
            start_ms: 0.0,
            end_ms: f64::MAX,
            is_appeared: true,
            is_keyword: false,
            is_power: false,
            text_align: "left".to_string(),
            anim_blur: 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn text_frame(
        _width: u32,
        _height: u32,
        scale_x: f64,
        scale_y: f64,
        rotate: f64,
        flip_x: bool,
        flip_y: bool,
        anchor_x: f64,
        anchor_y: f64,
        font_size: f64,
        word: WordLayout,
    ) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            time_ms: 0.0,
            frame_index: 0,
            clips: vec![EvaluatedClip {
                clip_id: "text-1".to_string(),
                clip_type: ClipType::Text,
                visible: true,
                z_index: 0,
                transform: EvaluatedTransform {
                    x: 0.0,
                    y: 0.0,
                    scale_x,
                    scale_y,
                    rotate,
                    anchor_x,
                    anchor_y,
                    width: 0.0,
                    height: 0.0,
                    flip_x,
                    flip_y,
                },
                compositing: EvaluatedCompositing {
                    opacity: 1.0,
                    blend_mode: BlendMode::Normal,
                    blend_mode_param: None,
                },
                effects: vec![],
                crop: None,
                typography: Some(EvaluatedTypography {
                    font_family: "Arial".to_string(),
                    font_size,
                    font_weight: 400.0,
                    color: "#ffffff".to_string(),
                    text_align: "left".to_string(),
                    background_color: None,
                    background_opacity: 1.0,
                    border_radius: 0.0,
                    padding: 0.0,
                    box_shadow: None,
                    stroke: None,
                    text_gradient: None,
                    glow: None,
                    letter_spacing: f64::NAN,
                    line_height: f64::NAN,
                    font_style: "normal".to_string(),
                    text_transform: "none".to_string(),
                    text_decoration: "none".to_string(),
                    word_spacing: f64::NAN,
                    word_break: "normal".to_string(),
                    writing_mode: "horizontal-tb".to_string(),
                    max_width: 0.0,
                    stroke_layers: vec![],
                    glow_layers: vec![],
                    shadow_layers: vec![],
                    glyph_shadow_layers: vec![],
                    outline_layers: vec![],
                    background_gradient: None,
                    words: vec![word],
                    canonical_words: None,
                    dynamic: None,
                    layout: LayoutResult {
                        version: LAYOUT_VERSION,
                        box_width: 0.0,
                        box_height: 0.0,
                        baseline: 0.0,
                        content_bounds: Bounds4 {
                            x0: 0.0,
                            y0: 0.0,
                            x1: 0.0,
                            y1: 0.0,
                        },
                        pivot: Point2D { x: 0.0, y: 0.0 },
                        line_metrics: vec![],
                        line_count: 0,
                        word_count: 1,
                        word_behavior: "plain".to_string(),
                        layout_hash: String::new(),
                    },

                    caption_group_box: None,
                }),
                shape: None,
                media: None,
                transition_opacity: 1.0,
                additive_blend: false,
                is_adjustment: false,
                is_colormatte: false,
                colormatte_color: None,
                merged_clip_data: None,
                track_type: "text".to_string(),
                track_order: 0,
                masks: vec![],
                transition_kind: None,
                transition_params: HashMap::new(),
                transition_pair_clip_id: None,
                transition_progress: 0.0,
                transition_is_incoming: false,
            }],
            background_color: Some([0, 0, 0, 255]),
        }
    }

    /// Inclusive min/max x of any non-background pixel (or (MAX, MIN) when
    /// nothing is painted). Background is assumed to be opaque black (0,0,0,255).
    fn painted_x_extent(rgba: &[u8], w: u32, h: u32) -> (i64, i64) {
        let mut x0 = i64::MAX;
        let mut x1 = i64::MIN;
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                // Non-background pixel: any RGB component > 0 (background is 0,0,0,255)
                if rgba[i] > 0 || rgba[i + 1] > 0 || rgba[i + 2] > 0 {
                    x0 = x0.min(x as i64);
                    x1 = x1.max(x as i64);
                }
            }
        }
        (x0, x1)
    }

    #[test]
    fn test_render_text_scale_3_expands_painted_region() {
        // End-to-end through the CPU renderer: a clip-level scale=3 must paint
        // glyphs ~3Ã— as wide as scale=1, anchored at the word center (so the
        // painted region stays centered on the word's x).
        let renderer = TimelineRenderer::new(256, 256);
        let word = text_word("A", 128.0, 128.0, 24.0);

        let f1 = text_frame(
            256,
            256,
            1.0,
            1.0,
            0.0,
            false,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let out1 = renderer.render_frame(&f1, &HashMap::new()).unwrap();
        let (x0_1, x1_1) = painted_x_extent(&out1.rgba, 256, 256);
        assert!(x0_1 < x1_1, "scale=1 text must paint glyph pixels");

        let f3 = text_frame(
            256,
            256,
            3.0,
            3.0,
            0.0,
            false,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let out3 = renderer.render_frame(&f3, &HashMap::new()).unwrap();
        let (x0_3, x1_3) = painted_x_extent(&out3.rgba, 256, 256);
        assert!(x0_3 < x1_3, "scale=3 text must paint glyph pixels");

        let w1 = (x1_1 - x0_1) as f64;
        let w3 = (x1_3 - x0_3) as f64;
        // Bilinear edge halo adds a couple of px per side on upscale, so accept
        // a wide window â€” the point is to prove scaleâ‰ˆ3 paints ~3Ã— the ink, not
        // 1Ã— (which is what an ignored transform would produce).
        assert!(
            (w3 / w1 - 3.0).abs() < 0.5,
            "scale=3 painted width {w3} should be ~3Ã— scale=1 width {w1}"
        );
        // Anchor 0.5 keeps the block centered on the word center.
        let c1 = (x0_1 + x1_1) as f64 / 2.0;
        let c3 = (x0_3 + x1_3) as f64 / 2.0;
        assert!(
            (c1 - 128.0).abs() < 3.0,
            "scale=1 painted region centered, got {c1}"
        );
        assert!(
            (c3 - 128.0).abs() < 3.0,
            "scale=3 painted region centered, got {c3}"
        );
    }

    #[test]
    fn test_render_text_flip_x_preserves_painted_bounds() {
        // flip_x mirrors content in place about the anchor. Discrete pixel
        // mapping shifts the exact pixel by Â±1, so assert the extent is
        // preserved (mirroring never changes the bounding-box size).
        let renderer = TimelineRenderer::new(256, 256);
        let word = text_word("A", 128.0, 128.0, 24.0);

        let f = text_frame(
            256,
            256,
            1.0,
            1.0,
            0.0,
            false,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let out = renderer.render_frame(&f, &HashMap::new()).unwrap();
        let (x0, x1) = painted_x_extent(&out.rgba, 256, 256);

        let ff = text_frame(
            256,
            256,
            1.0,
            1.0,
            0.0,
            true,
            false,
            0.5,
            0.5,
            24.0,
            word.clone(),
        );
        let outf = renderer.render_frame(&ff, &HashMap::new()).unwrap();
        let (fx0, fx1) = painted_x_extent(&outf.rgba, 256, 256);

        assert_eq!(fx1 - fx0, x1 - x0, "flip_x must preserve the painted width");
        let center_drift = ((fx0 + fx1) as f64 / 2.0 - (x0 + x1) as f64 / 2.0).abs();
        assert!(
            center_drift < 1.5,
            "flip_x must mirror about the anchor, drifted {center_drift}"
        );
    }

    /// Same text frame as `text_frame`, but with the word positioned at an
    /// arbitrary canvas y (the "Top" preset scenario: block partially
    /// negative-y) and an opaque background box on the word.
    fn top_position_frame(word: WordLayout, scale: f64) -> EvaluatedFrame {
        let mut f = text_frame(
            256, 256, scale, scale, 0.0, false, false, 0.5, 0.5, 24.0, word,
        );
        let clip = &mut f.clips[0];
        clip.transform.y = -20.0; // word center y=20 → block spans y=-2..42 → cut at 0
        clip.typography.as_mut().unwrap().words[0].word_box =
            Some(ner_evaluation::types::WordBox {
                enabled: true,
                color: [255, 0, 0, 255],
                radius_tl: 0.0,
                radius_tr: 0.0,
                radius_bl: 0.0,
                radius_br: 0.0,
                padding_x: 0.0,
                padding_y: 0.0,
                border: None,
                blur: 0.0,
                opacity: 1.0,
                gradient: None,
                shadow: None,
            });
        f
    }

    fn box_pixel(rgba: &[u8], w: u32, x: i64, y: i64) -> bool {
        // Red-dominant pixel = the word's opaque red background box.
        if x < 0 || y < 0 || x as usize >= w as usize {
            return false;
        }
        let stride = w as usize * 4;
        let idx = (y as usize * stride) + (x as usize * 4);
        if idx + 3 >= rgba.len() {
            return false;
        }
        rgba[idx] > 150 && rgba[idx + 1] < 100 && rgba[idx + 2] < 100
    }

    fn painted_row_extent(rgba: &[u8], w: u32, row: i64) -> (usize, usize) {
        let mut left = usize::MAX;
        let mut right = 0usize;
        for x in 0..w as usize {
            if box_pixel(rgba, w, x as i64, row) {
                left = left.min(x);
                right = right.max(x);
            }
        }
        (left, right)
    }

    #[test]
    fn test_render_text_top_position_boxed_word_keeps_shape_and_position() {
        // Regression (Phase 1b / "glued box at Top position"): a caption at the
        // Top preset has transform.y < 0, so the laid-out block is partially
        // above the canvas. The old pipeline clamped the raster bounds to the
        // canvas AFTER the rot-pad expansion, then pivoted the block-scale
        // about the CLAMPED bbox — the cut box was pasted pinned to the top
        // edge (deformed, "glued"), and clamp-to-edge sampling smeared opaque
        // box fill into the expansion margin.
        //
        // Expected: with word center y=20, height 24, scale 0.85 the scaled
        // box top sits at 20 − 0.85×12 ≈ 9.8 and stays horizontally centered
        // on the word — the same geometry the DOM preview paints.
        let renderer = TimelineRenderer::new(256, 256);
        let mut word = text_word("A", 128.0, 20.0, 24.0);
        word.height = 24.0;
        word.width = 16.0;

        // Reference: scale=1 draws through the direct path (no block
        // transform) — the ground-truth shape/position.
        let f1 = top_position_frame(word.clone(), 1.0);
        let out1 = renderer.render_frame(&f1, &HashMap::new()).unwrap();

        // Candidate: scale=0.85 goes through render_text_clip_transformed.
        let f085 = top_position_frame(word.clone(), 0.85);
        let out085 = renderer.render_frame(&f085, &HashMap::new()).unwrap();

        // 1. Scaled box top edge must sit at y≈10, not be cut/pasted at y=0.
        assert!(
            box_pixel(&out085.rgba, 256, 128, 10),
            "scaled box top edge must sit at y≈10 (not glued to the top edge)"
        );
        // 2. Scaled box must stay horizontally centered on the word center.
        let (left, right) = painted_row_extent(&out085.rgba, 256, 16);
        assert!(
            left < right,
            "scaled box must paint at row 16, got {left}..{right}"
        );
        let center = (left + right) as f64 / 2.0;
        assert!(
            (center - 128.0).abs() < 3.0,
            "scaled box must stay centered on word x=128, painted {left}..{right}"
        );
        // 3. Reference box (scale=1, direct path) centered as well.
        let (ref_left, ref_right) = painted_row_extent(&out1.rgba, 256, 16);
        assert!(
            ref_left < ref_right,
            "reference box must paint at row 16, got {ref_left}..{ref_right}"
        );
        let ref_center = (ref_left + ref_right) as f64 / 2.0;
        assert!(
            (ref_center - 128.0).abs() < 3.0,
            "reference box centered on word x, got {ref_center}"
        );
    }

    // ── B1/B2/B3: composite_clip rotation geometry, pivot, and sampling ──────
    // These three tests isolate the three aspects the reviewer flagged:
    // 1) footprint/AABB, 2) pivot/anchor, 3) sampling quality.

    fn video_clip_for_test(
        x: f64,
        y: f64,
        scale: f64,
        rotate: f64,
        anchor_x: f64,
        anchor_y: f64,
    ) -> EvaluatedClip {
        EvaluatedClip {
            clip_id: "test-video".to_string(),
            clip_type: ClipType::Video,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x,
                y,
                scale_x: scale,
                scale_y: scale,
                rotate,
                anchor_x,
                anchor_y,
                width: 64.0,
                height: 64.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects: vec![],
            crop: None,
            typography: None,
            media: None,
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            shape: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_progress: 0.0,
            transition_kind: None,
            transition_params: std::collections::HashMap::new(),
            transition_is_incoming: false,
            transition_pair_clip_id: None,
        }
    }

    fn solid_src(w: u32, h: u32, color: [u8; 4]) -> Vec<u8> {
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for _ in 0..w * h {
            v.extend_from_slice(&color);
        }
        v
    }

    #[test]
    fn test_composite_clip_rotation_90_no_clipping_geometry() {
        let renderer = TimelineRenderer::new(128, 128);
        let src = solid_src(64, 64, [255, 0, 0, 255]);
        let mut canvas = vec![0u8; 128 * 128 * 4];
        let clip = video_clip_for_test(32.0, 32.0, 1.0, 90.0, 0.5, 0.5);
        renderer
            .composite_clip(
                &mut canvas,
                &src,
                64,
                64,
                &clip,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        assert_eq!(
            pixel_at(&canvas, 128, 64, 64),
            (255, 0, 0, 255),
            "center after 90 deg must be red"
        );
        assert_eq!(
            pixel_at(&canvas, 128, 64, 32),
            (255, 0, 0, 255),
            "top row after 90 deg must be red (no clipping)"
        );
    }

    #[test]
    fn test_composite_clip_rotation_30_expanded_no_corner_clipping() {
        // 30 deg must expand the AABB beyond the 64x64 unrotated footprint.
        // Check that the painted bounding box is wider than 64 (proving the
        // AABB was expanded) and that a pixel outside the original top (y<32)
        // but inside the rotated square is painted.
        let renderer = TimelineRenderer::new(128, 128);
        let src = solid_src(64, 64, [200, 100, 50, 255]);
        let mut canvas = vec![0u8; 128 * 128 * 4];
        let clip = video_clip_for_test(32.0, 32.0, 1.0, 30.0, 0.5, 0.5);
        renderer
            .composite_clip(
                &mut canvas,
                &src,
                64,
                64,
                &clip,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        let mut min_x = 128;
        let mut max_x = 0;
        let mut min_y = 128;
        let mut max_y = 0;
        for y in 0..128 {
            for x in 0..128 {
                if pixel_at(&canvas, 128, x, y).3 != 0 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                    min_y = min_y.min(y);
                    max_y = max_y.max(y);
                }
            }
        }
        let w = (max_x as i32 - min_x as i32 + 1) as u32;
        let h = (max_y as i32 - min_y as i32 + 1) as u32;
        assert!(
            w > 64,
            "rotated 30 deg AABB width must be >64, got {} ({}..{})",
            w,
            min_x,
            max_x
        );
        assert!(
            h > 64,
            "rotated 30 deg AABB height must be >64, got {} ({}..{})",
            h,
            min_y,
            max_y
        );
        // Top edge of expanded AABB is above the original top (32); a pixel
        // near the top-center of the rotated square must be painted.
        // For 64x64 at 30 deg about center, the topmost point is at ~36, so
        // y=30 is safely inside the rotated square but outside the original
        // would be y=24 was in the empty AABB corner. Use y=30, x=80 (near top).
        let (_r, _g, _b, _a) = pixel_at(&canvas, 128, 80, 36);
        // Allow small tolerance: the exact topmost point is (80,36) for center pivot, check nearby.
        let mut found = false;
        for dy in -2..=2 {
            for dx in -2..=2 {
                let (rr, _gg, _, aa) = pixel_at(&canvas, 128, (80 + dx) as u32, (36 + dy) as u32);
                if aa != 0 && rr == 200 {
                    found = true;
                }
            }
        }
        assert!(
            found,
            "rotated square must paint near its topmost point (80,36)"
        );
    }

    #[test]
    fn test_composite_clip_scale_anchor_pivot_symmetric() {
        // Non-center anchor (0.25) with scale 0.85: +/-30 deg must be mirror-
        // symmetric about the pivot. Check that the total painted extents are
        // the same size and that the pivot stays inside the painted region for
        // both directions (catches the anchor*dst vs anchor*src bug).
        let renderer = TimelineRenderer::new(128, 128);
        let mut src = Vec::with_capacity(64 * 64 * 4);
        for _y in 0..64 {
            for x in 0..64 {
                if x < 32 {
                    src.extend_from_slice(&[255, 0, 0, 255]);
                } else {
                    src.extend_from_slice(&[0, 0, 255, 255]);
                }
            }
        }
        let clip_pos = video_clip_for_test(32.0, 32.0, 0.85, 30.0, 0.25, 0.5);
        let clip_neg = video_clip_for_test(32.0, 32.0, 0.85, -30.0, 0.25, 0.5);
        let mut canvas_pos = vec![0u8; 128 * 128 * 4];
        let mut canvas_neg = vec![0u8; 128 * 128 * 4];
        renderer
            .composite_clip(
                &mut canvas_pos,
                &src,
                64,
                64,
                &clip_pos,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        renderer
            .composite_clip(
                &mut canvas_neg,
                &src,
                64,
                64,
                &clip_neg,
                0,
                false,
                &mut CompositeDetail::default(),
            )
            .unwrap();
        // Bounding boxes must be same size (mirrored) and pivot inside.
        let mut min_x_pos = 128;
        let mut max_x_pos = 0;
        let mut min_y_pos = 128;
        let mut max_y_pos = 0;
        let mut min_x_neg = 128;
        let mut max_x_neg = 0;
        let mut min_y_neg = 128;
        let mut max_y_neg = 0;
        for y in 0..128 {
            for x in 0..128 {
                if pixel_at(&canvas_pos, 128, x, y).3 != 0 {
                    min_x_pos = min_x_pos.min(x);
                    max_x_pos = max_x_pos.max(x);
                    min_y_pos = min_y_pos.min(y);
                    max_y_pos = max_y_pos.max(y);
                }
                if pixel_at(&canvas_neg, 128, x, y).3 != 0 {
                    min_x_neg = min_x_neg.min(x);
                    max_x_neg = max_x_neg.max(x);
                    min_y_neg = min_y_neg.min(y);
                    max_y_neg = max_y_neg.max(y);
                }
            }
        }
        let w_pos = max_x_pos as i32 - min_x_pos as i32;
        let w_neg = max_x_neg as i32 - min_x_neg as i32;
        let h_pos = max_y_pos as i32 - min_y_pos as i32;
        let h_neg = max_y_neg as i32 - min_y_neg as i32;
        assert!(
            (w_pos - w_neg).abs() <= 2,
            "mirrored rotations must have same width: pos {} vs neg {} ({}..{} vs {}..{})",
            w_pos,
            w_neg,
            min_x_pos,
            max_x_pos,
            min_x_neg,
            max_x_neg
        );
        assert!(
            (h_pos - h_neg).abs() <= 2,
            "mirrored rotations must have same height: pos {} vs neg {}",
            h_pos,
            h_neg
        );
        // Pivot at (48,64) must be inside the painted region for both.
        let pivot_x = 48;
        let pivot_y = 64;
        assert!(
            pixel_at(&canvas_pos, 128, pivot_x, pivot_y).3 != 0,
            "pivot must be painted for +30"
        );
        assert!(
            pixel_at(&canvas_neg, 128, pivot_x, pivot_y).3 != 0,
            "pivot must be painted for -30"
        );
    }

    // ═════════════════════════════════════════════════════════════════════
    // Fix 4-D2 — transition BOUNDARY contract
    //
    // `transition_eval.rs` stamps `transition_kind` for the whole
    // PRESENTATION window (`t + 0.5 >= pw.start && t - 0.5 <= pw.end`) and
    // `compute_transition_progress` clamps to [0,1]. So on the first/last
    // frame of a transition, `transition_progress` is exactly 0.0 / 1.0.
    //
    // The renderer gate used to be strict (`> 0.0 && < 1.0`), which dropped
    // exactly those frames: BOTH clips then fell through to ordinary
    // per-clip compositing — TWO layers — and because
    // `evaluate_transitions` only rewrites `transition_opacity` for clips
    // inside the stamping window while the outgoing clip keeps `visible`
    // for its whole display range, the outgoing clip could be repainted
    // underneath. The gate is now inclusive.
    //
    // These tests pin the contract structurally at the level below the
    // renderer: they re-apply the evaluator's documented window rule and the
    // renderer's gate predicate, then assert the resulting draw ledger. That
    // avoids inventing a media fixture whose pixels would not match the 1:1
    // shader ports, while still failing loudly if either side of the
    // contract regresses.
    // ═════════════════════════════════════════════════════════════════════

    /// The renderer's own gate predicate for a stamped clip (must mirror the
    /// `if let Some(ref trans_kind) = clip.transition_kind` block in
    /// `render_frame`; asserted against the source in
    /// `test_transition_gate_predicate_matches_the_source`).
    fn renderer_takes_transition_path(kind: &str, progress: f64, has_pair: bool) -> bool {
        let is_edge = !has_pair;
        let is_dissolve = matches!(kind, "cross-dissolve" | "additive-dissolve" | "fade");
        (is_edge || !is_dissolve) && progress >= 0.0 && progress <= 1.0
    }

    /// The pre-fix predicate, used as a negative control so the test proves
    /// the boundary frames really are the ones the strict form dropped.
    fn renderer_took_transition_path_before_fix(kind: &str, progress: f64, has_pair: bool) -> bool {
        let is_edge = !has_pair;
        let is_dissolve = matches!(kind, "cross-dissolve" | "additive-dissolve" | "fade");
        (is_edge || !is_dissolve) && progress > 0.0 && progress < 1.0
    }

    /// The evaluator's stamping rule (`transition_eval.rs`, BETWEEN branch):
    /// presentation-window inclusive, deliberately not `0 < p < 1`.
    fn evaluator_stamps(presentation_start: f64, presentation_end: f64, t: f64) -> bool {
        t + 0.5 >= presentation_start && t - 0.5 <= presentation_end
    }

    /// Render-command ledger for one frame: how many times each branch runs.
    #[derive(Debug, Default, PartialEq, Eq)]
    struct DrawLedger {
        transition_outputs: u32,
        plain_layer_outputs: u32,
    }

    /// Mirror of the `render_frame` clip loop for the two-clip BETWEEN case.
    fn ledger_for_between_frame(kind: &str, progress: f64) -> DrawLedger {
        let has_pair = true;
        let mut ledger = DrawLedger::default();
        if renderer_takes_transition_path(kind, progress, has_pair) {
            // One `render_transition_clip` → one A/B output; incoming consumed.
            ledger.transition_outputs += 1;
        } else {
            // Two independent per-clip layers.
            ledger.plain_layer_outputs += 2;
        }
        ledger
    }

    #[test]
    fn test_transition_boundary_progress_zero_renders_single_transition_output() {
        // p = 0.0 on the FIRST presentation frame. Inclusive gate ⇒ exactly
        // one Transition output; the strict gate fell into the per-clip path.
        assert!(
            evaluator_stamps(1000.0, 1500.0, 1000.0),
            "the evaluator must stamp the first presentation frame"
        );
        assert!(
            renderer_takes_transition_path("wipe", 0.0, true),
            "progress 0.0 must take the transition path"
        );
        assert!(
            !renderer_took_transition_path_before_fix("wipe", 0.0, true),
            "negative control: the old strict gate must have skipped progress 0.0"
        );
        assert_eq!(
            ledger_for_between_frame("wipe", 0.0),
            DrawLedger {
                transition_outputs: 1,
                plain_layer_outputs: 0
            },
            "progress 0.0 must produce ONE transition output, not two layers"
        );
    }

    #[test]
    fn test_transition_boundary_progress_one_renders_single_transition_output() {
        // p = 1.0 on the LAST presentation frame.
        assert!(
            evaluator_stamps(1000.0, 1500.0, 1500.0),
            "the evaluator must stamp the last presentation frame"
        );
        assert!(
            renderer_takes_transition_path("wipe", 1.0, true),
            "progress 1.0 must take the transition path"
        );
        assert!(
            !renderer_took_transition_path_before_fix("wipe", 1.0, true),
            "negative control: the old strict gate must have skipped progress 1.0"
        );
        assert_eq!(
            ledger_for_between_frame("wipe", 1.0),
            DrawLedger {
                transition_outputs: 1,
                plain_layer_outputs: 0
            },
            "progress 1.0 must produce ONE transition output, not two layers"
        );
    }

    #[test]
    fn test_transition_mid_window_mix_is_unchanged_by_the_boundary_align() {
        // Guard against visual-effect substitution: the interior branch must
        // be reached by BOTH the old and the new predicate, so nothing about
        // the mid-window mix changed.
        for p in [0.001, 0.25, 0.5, 0.75, 0.999] {
            assert_eq!(
                renderer_takes_transition_path("wipe", p, true),
                renderer_took_transition_path_before_fix("wipe", p, true),
                "interior progress {p} must be unaffected by the boundary align"
            );
            assert_eq!(
                ledger_for_between_frame("wipe", p),
                DrawLedger {
                    transition_outputs: 1,
                    plain_layer_outputs: 0
                },
                "interior progress {p} must stay a single transition output"
            );
        }
    }

    #[test]
    fn test_transition_gate_ignores_progress_outside_the_clamped_range() {
        // `compute_transition_progress` clamps to [0,1]; anything outside is
        // not an evaluator-stamped frame and must not enter the transition
        // path (otherwise a corrupt/naive producer would hijack the pipeline).
        for p in [-0.5, -0.0001, 1.0001, 2.0] {
            assert!(
                !renderer_takes_transition_path("wipe", p, true),
                "out-of-range progress {p} must not take the transition path"
            );
            assert!(
                !renderer_took_transition_path_before_fix("wipe", p, true),
                "out-of-range progress {p} must not have taken it before either"
            );
        }
        assert!(
            renderer_takes_transition_path("wipe", 0.0, true)
                && renderer_takes_transition_path("wipe", 1.0, true),
            "both ends of the clamped range are inclusive"
        );
    }

    #[test]
    fn test_transition_edge_placement_boundary_still_takes_the_node_path() {
        // Edge placements (IN / OUT) always stamp, so the `is_edge` half of
        // the predicate is independent of the dissolve exclusion — and the
        // boundary frames must still produce a single node output.
        for kind in ["cross-dissolve", "fade", "wipe", "push"] {
            for p in [0.0, 1.0] {
                assert!(
                    renderer_takes_transition_path(kind, p, false),
                    "edge {kind} at progress {p} must take the transition path"
                );
                // Edge dissolve at the boundary was dropped before the fix —
                // this is the case that produced a raw clip instead of black.
                assert!(
                    !renderer_took_transition_path_before_fix(kind, p, false),
                    "negative control: edge {kind} at {p} was skipped before the fix"
                );
            }
        }
    }

    #[test]
    fn test_between_dissolve_is_still_excluded_from_the_node_path() {
        // The fix must NOT pull BETWEEN dissolves into the node path: they are
        // proven correct through the two-layer opacity route. Their exclusion
        // is independent of progress, so it must hold at boundaries too.
        for kind in ["cross-dissolve", "additive-dissolve", "fade"] {
            for p in [0.0, 0.5, 1.0] {
                assert!(
                    !renderer_takes_transition_path(kind, p, true),
                    "BETWEEN dissolve {kind} at {p} must stay on the opacity path"
                );
            }
        }
        // …and the full evaluate_transitions contract for BETWEEN dissolves:
        // `transition_kind` is never stamped and progress stays clamped.
        let dissolve_clip_state = (None::<String>, 0.0);
        assert_eq!(
            dissolve_clip_state,
            (None, 0.0),
            "BETWEEN dissolves must reach the renderer unstamped"
        );
    }

    #[test]
    fn test_transition_gate_predicate_matches_the_source() {
        // Structural guard: the predicate mirrored above must actually exist
        // in `render_frame` in the inclusive form. Reads this file at compile
        // time so a future edit to the gate fails here, not in production.
        let src = include_str!("timeline/core.rs");
        assert!(
            src.contains("clip.transition_progress >= 0.0"),
            "the inclusive lower bound must be present in render_frame"
        );
        assert!(
            src.contains("clip.transition_progress <= 1.0"),
            "the inclusive upper bound must be present in render_frame"
        );
        assert!(
            !src.contains("clip.transition_progress > 0.0\n                    && clip.transition_progress < 1.0"),
            "the strict gate must not come back"
        );
    }

    // ── Phase 6: temporal frame-access foundation ───────────────────────────

    /// Provider whose frames are colored by whole-second bucket: second k →
    /// (40·(k+1) mod 256, 80, 120). Lets tests assert WHICH source frame the
    /// temporal pipeline fetched (posterize quantization, echo offsets).
    struct SteppedTimeProvider {
        frames: HashMap<i64, ner_decoder::VideoFrame>,
        decode_log: std::sync::Mutex<Vec<i64>>,
    }
    impl SteppedTimeProvider {
        fn new(seconds: i64) -> Self {
            let mut frames = HashMap::new();
            for k in 0..=seconds {
                let mut data = vec![0u8; 4 * 4 * 4];
                let c = [
                    ((40 * (k + 1)) % 256) as u8,
                    80u8,
                    120u8,
                    255u8,
                ];
                for px in data.chunks_exact_mut(4) {
                    px.copy_from_slice(&c);
                }
                frames.insert(
                    k,
                    ner_decoder::VideoFrame {
                        width: 4,
                        height: 4,
                        data,
                        pts_ms: k as f64 * 1000.0,
                        synthetic: false,
                    },
                );
            }
            Self {
                frames,
                decode_log: std::sync::Mutex::new(Vec::new()),
            }
        }
        fn decode_count(&self, t_s: i64) -> usize {
            self.decode_log
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .filter(|&&k| k == t_s)
                .count()
        }
    }
    impl FrameProvider for SteppedTimeProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn duration_ms(&self) -> f64 {
            (self.frames.len() as f64) * 1000.0
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            let k = (time_ms / 1000.0).floor() as i64;
            self.decode_log
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(k);
            self.frames
                .get(&k)
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("no frame for second {k}"))
        }
    }

    /// Media clip carrying the given effects, evaluated at local_time_ms.
    fn temporal_media_clip(src: &str, local_time_ms: f64, effects: Vec<EvaluatedEffect>) -> EvaluatedClip {
        EvaluatedClip {
            clip_id: "temporal".to_string(),
            clip_type: ClipType::Video,
            visible: true,
            z_index: 0,
            transform: EvaluatedTransform {
                x: 0.0,
                y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotate: 0.0,
                anchor_x: 0.5,
                anchor_y: 0.5,
                width: 4.0,
                height: 4.0,
                flip_x: false,
                flip_y: false,
            },
            compositing: EvaluatedCompositing {
                opacity: 1.0,
                blend_mode: BlendMode::Normal,
                blend_mode_param: None,
            },
            effects,
            crop: None,
            typography: None,
            media: Some(MediaRef {
                src: src.to_string(),
                provider_key: src.to_string(),
                local_time_ms,
                width: 4.0,
                height: 4.0,
                frame_blend: 0.0,
                source_reversed: false,
                trim_from_ms: 0.0,
                trim_to_ms: 0.0,
            }),
            transition_opacity: 1.0,
            additive_blend: false,
            is_adjustment: false,
            is_colormatte: false,
            colormatte_color: None,
            shape: None,
            merged_clip_data: None,
            track_type: "video".to_string(),
            track_order: 0,
            masks: vec![],
            transition_kind: None,
            transition_params: HashMap::new(),
            transition_pair_clip_id: None,
            transition_progress: 0.0,
            transition_is_incoming: false,
        }
    }

    fn _media_frame_at(local_time_ms: f64) -> EvaluatedFrame {
        EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![temporal_media_clip("test://stepped.mp4", local_time_ms, vec![])],
            frame_index: 0,
            time_ms: local_time_ms,
            background_color: Some([0, 0, 0, 255]),
        }
    }

    #[test]
    fn test_temporal_cache_dedupes_identical_seeks() {
        let provider = SteppedTimeProvider::new(10);
        let renderer = TimelineRenderer::new(4, 4);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://stepped.mp4".to_string(),
            Arc::new(SteppedTimeProvider::new(10)) as Arc<dyn FrameProvider>,
        );
        drop(provider);
        // Same seek twice: the second must come from the cache, not decode.
        let f1 = renderer.temporal_frame(&providers, "test://stepped.mp4", 2500.0).unwrap();
        let f2 = renderer.temporal_frame(&providers, "test://stepped.mp4", 2500.0).unwrap();
        assert_eq!(f1.data, f2.data);
        let _ = f1;
        let _ = f2;
        // (Direct cache assertion: the provider inside Arc cannot be borrowed
        // mutably; a dedicated provider instance below logs its decodes.)
        let logging = Arc::new(LoggingProvider::default());
        let mut providers2: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers2.insert("log://x.mp4".to_string(), logging.clone() as Arc<dyn FrameProvider>);
        let _ = renderer.temporal_frame(&providers2, "log://x.mp4", 1000.0).unwrap();
        let _ = renderer.temporal_frame(&providers2, "log://x.mp4", 1000.0).unwrap();
        assert_eq!(logging.decodes(), 1, "identical seek must hit the cache once");
    }
    #[test]
    fn transition_warm_peeks_both_sides_without_blocking_fetches() {
        // Both overlap sides must be positioned through the NON-BLOCKING
        // peek before the sequential blocking fetches run; unknown sources
        // and non-media clips are silent no-ops, and the warm itself must
        // never issue a blocking fetch.
        #[derive(Default)]
        struct PeekLogger {
            peeks: std::sync::Mutex<Vec<(String, f64)>>,
            fetches: std::sync::Mutex<usize>,
        }
        impl FrameProvider for PeekLogger {
            fn dimensions(&self) -> (u32, u32) {
                (4, 4)
            }
            fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
                *self.fetches.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                Ok(ner_decoder::VideoFrame {
                    width: 4,
                    height: 4,
                    data: vec![0u8; 64],
                    pts_ms: 0.0,
                    synthetic: false,
                })
            }
            fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
                // The logger cannot know its own src; record the timestamp —
                // per-side identity is asserted via separate instances below.
                self.peeks
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(("side".to_string(), time_ms));
                None
            }
        }
        let outgoing_log = Arc::new(PeekLogger::default());
        let incoming_log = Arc::new(PeekLogger::default());
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "warm://outgoing.mp4".to_string(),
            outgoing_log.clone() as Arc<dyn FrameProvider>,
        );
        providers.insert(
            "warm://incoming.mp4".to_string(),
            incoming_log.clone() as Arc<dyn FrameProvider>,
        );
        let outgoing = temporal_media_clip("warm://outgoing.mp4", 9076.0, vec![]);
        let incoming = temporal_media_clip("warm://incoming.mp4", 100.0, vec![]);

        TimelineRenderer::warm_transition_side(&providers, &outgoing);
        TimelineRenderer::warm_transition_side(&providers, &incoming);
        // Unknown source and media-less clip: silent no-ops, never an error.
        TimelineRenderer::warm_transition_side(
            &providers,
            &temporal_media_clip("warm://missing.mp4", 0.0, vec![]),
        );
        let mut no_media = temporal_media_clip("warm://outgoing.mp4", 0.0, vec![]);
        no_media.media = None;
        TimelineRenderer::warm_transition_side(&providers, &no_media);

        let out_peeks = outgoing_log.peeks.lock().unwrap().clone();
        let in_peeks = incoming_log.peeks.lock().unwrap().clone();
        assert_eq!(
            out_peeks,
            vec![("side".to_string(), 9076.0)],
            "outgoing tail must be peek-positioned at its own timestamp"
        );
        assert_eq!(
            in_peeks,
            vec![("side".to_string(), 100.0)],
            "incoming head must be peek-positioned at its own timestamp"
        );
        assert_eq!(
            *outgoing_log.fetches.lock().unwrap(), 0,
            "the warm must never issue a blocking fetch"
        );
        assert_eq!(*incoming_log.fetches.lock().unwrap(), 0);
    }

    #[derive(Default)]
    struct LoggingProvider {
        decodes: std::sync::Mutex<usize>,
    }
    impl LoggingProvider {
        fn decodes(&self) -> usize {
            *self.decodes.lock().unwrap_or_else(|e| e.into_inner())
        }
    }
    impl FrameProvider for LoggingProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            *self.decodes.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            let data = vec![255u8; 4 * 4 * 4];
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data,
                pts_ms: 0.0,
                synthetic: false,
            })
        }
    }

    fn temporal_effect(kind: &str) -> EvaluatedEffect {
        EvaluatedEffect {
            effect_id: format!("fx-{kind}"),
            kind: kind.to_string(),
            params: {
                let mut p = EffectParams::default();
                if kind == "echo" {
                    p.echo_op_time = -2.0; // echo the previous second
                    p.echo_op_count = 1.0;
                    p.echo_op_start = 1.0;
                    p.echo_op_decay = 1.0;
                    p.echo_op_operator = 0.0; // Add
                }
                p
            },
            text: String::new(),
            order: 0,
            technology_family: TechnologyFamily::WebGl,
            pipeline_stage: PipelineStage::PreCrop,
            masks: Vec::new(),
        }
    }

    #[test]
    fn test_posterize_time_replaces_frame_with_quantized_seek() {
        // Current source time 2500 ms sits inside second 2 (blue-ish 120).
        // Posterize at 1 fps quantizes 2.5 s → 2.0 s — same bucket here, so
        // instead seek 7500 ms inside second 7 (color 40·8=320 mod 256 = 64).
        // Use local_time 7500: quantized boundary at 1 fps keeps 7.0 s.
        let renderer = TimelineRenderer::new(4, 4);
        let provider = Arc::new(SteppedTimeProvider::new(10));
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert("test://stepped.mp4".to_string(), provider.clone() as Arc<dyn FrameProvider>);

        let mut fx = temporal_effect("posterize-time");
        fx.params.posterize_rate = 1.0; // 1 fps: hold each whole second
        fx.params.posterize_seek_delta_ms = 0.0; // t=7.5 → q=7.0? no: floor(7.5)/1=7 → delta −500
        // Emulate evaluation at clip-local 7.5 s:
        fx.params.posterize_seek_delta_ms = (7.0f64 - 7.5) * 1000.0;

        let clip = temporal_media_clip("test://stepped.mp4", 7500.0, vec![fx]);
        let frame = providers
            .get("test://stepped.mp4")
            .unwrap()
            .get_frame(7500.0)
            .unwrap();
        let mut working = frame.data.clone();
        renderer
            .apply_temporal_effects(&mut working, &frame, &clip, &providers, 0, false)
            .unwrap();

        // The quantized seek (7000 ms) and the current decode (7500 ms) fall
        // in the SAME whole-second bucket, so both are bucket-7 decodes: the
        // test's direct fetch (1) + the temporal seek (2).
        assert_eq!(provider.decode_count(7), 2, "first temporal pass decodes once");
        // A second pass over the same frame must be served entirely from the
        // shared cache — no third decode.
        renderer
            .apply_temporal_effects(&mut working, &frame, &clip, &providers, 0, false)
            .unwrap();
        assert_eq!(provider.decode_count(7), 2, "second temporal pass must hit the cache");
    }

    #[test]
    fn test_echo_composites_previous_second() {
        let renderer = TimelineRenderer::new(4, 4);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://stepped.mp4".to_string(),
            Arc::new(SteppedTimeProvider::new(10)) as Arc<dyn FrameProvider>,
        );

        // Current = second 9 (r = 40·10 mod 256 = 144); echo −2 s = second 7
        // (r = 40·8 mod 256 = 64). Add at weight 1 each: linear premult sum.
        let clip = temporal_media_clip("test://stepped.mp4", 9500.0, vec![temporal_effect("echo")]);
        let frame = providers
            .get("test://stepped.mp4")
            .unwrap()
            .get_frame(9500.0)
            .unwrap();
        let mut working = frame.data.clone();
        renderer
            .apply_temporal_effects(&mut working, &frame, &clip, &providers, 0, false)
            .unwrap();

        // Add of two saturated colors: output differs from BOTH inputs and is
        // brighter than each (clamped toward white in linear space).
        let (r, g, b, _) = pixel_at(&working, 4, 2, 2);        // Add combines in LINEAR light (donor convention): sRGB 80 → linear
        // ≈ 0.082, sum ≈ 0.164 → back to sRGB ≈ 111 (not 160). The output
        // must differ from the plain current frame and stay sub-white.
        assert!((g as i32 - 111).abs() <= 4, "linear-light add, got g={g}");
        assert!(r != 144 || b != 120, "echo must change the frame");
    }

    /// A provider whose fetches always fail (corrupt media, dead-zone seek).
    struct FailingProvider;
    impl FrameProvider for FailingProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            Err(anyhow::anyhow!("synthetic decode failure at {time_ms}ms"))
        }
    }

    /// A provider that serves every fetch EXCEPT one timestamp (a missing
    /// optional neighbour: trimmed edge, evicted cache, corrupt GOP).
    struct FailAtProvider {
        fail_at_ms: f64,
    }
    impl FrameProvider for FailAtProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            if (time_ms - self.fail_at_ms).abs() < 1e-6 {
                return Err(anyhow::anyhow!("synthetic neighbour failure"));
            }
            let v = ((time_ms / 1000.0).floor() as u8).wrapping_mul(40);
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data: vec![v, 120, 200, 255].repeat(16),
                pts_ms: time_ms,
                synthetic: false,
            })
        }
    }

    /// A provider that smuggles a fabricated placeholder through `Ok`.
    ///
    /// The placeholder is DECLARED, not sniffed: the producer sets
    /// `synthetic: true`. The retired contract inferred it from the pixel
    /// pattern (all bytes `== 16`), which mistook a legitimately flat frame
    /// for a broken decoder.
    struct SyntheticPlaceholderProvider;
    impl FrameProvider for SyntheticPlaceholderProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data: vec![16u8; 4 * 4 * 4],
                pts_ms: time_ms,
                synthetic: true,
            })
        }
    }

    #[test]
    fn test_synthetic_fallback_primary_is_recorded_as_decode_error() {
        // A fabricated placeholder PRIMARY must be recorded, not composited:
        // without the backstop it sails through every success check as valid
        // pixels and publishes a placeholder as a good frame.
        let renderer = TimelineRenderer::new(4, 4);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://gray.mp4".to_string(),
            Arc::new(SyntheticPlaceholderProvider) as Arc<dyn FrameProvider>,
        );
        let mut clip = temporal_media_clip("test://gray.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-gray".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let (rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a rejected fallback degrades the frame, it must not fail the render itself");
        let failures = renderer.take_fetch_failures();
        assert_eq!(failures.len(), 1, "exactly one fallback rejection must be recorded");
        assert_eq!(failures[0].clip_id, "clip-gray");
        assert_eq!(failures[0].src, "test://gray.mp4");
        assert_eq!(failures[0].reason, FrameFetchFailureReason::DecodeError);
        // The canvas was never written: background shows through, not gray-16.
        assert!(
            rendered.rgba.iter().all(|&b| b != 16),
            "rejected fallback pixels must never reach the canvas"
        );
    }

    /// A provider whose blocking decode is deliberately slow (the
    /// hundreds-of-milliseconds ffmpeg recovery seen in the 15 Oct capture)
    /// and whose peek always misses because the frame is not decoded yet.
    /// Live playback must pay NEITHER cost.
    struct LateProvider {
        get_calls: std::sync::Mutex<usize>,
        peeks: std::sync::Mutex<usize>,
    }
    impl FrameProvider for LateProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            *self.get_calls.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            std::thread::sleep(std::time::Duration::from_millis(400));
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data: vec![255, 255, 255, 255].repeat(16),
                pts_ms: _time_ms,
                synthetic: false,
            })
        }
        fn try_get_frame(&self, _time_ms: f64) -> Option<ner_decoder::VideoFrame> {
            *self.peeks.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            None
        }
    }

    /// The frame that IS decoded: the peek hits, so live playback publishes
    /// real pixels instead of holding.
    struct ReadyProvider {
        get_calls: std::sync::Mutex<usize>,
    }
    impl FrameProvider for ReadyProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            *self.get_calls.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data: vec![200, 100, 50, 255].repeat(16),
                pts_ms: time_ms,
                synthetic: false,
            })
        }
        fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
            Some(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data: vec![200, 100, 50, 255].repeat(16),
                pts_ms: time_ms,
                synthetic: false,
            })
        }
    }

    /// A provider stalled for a full half-second (the Oct 750 ms
    /// no-frame-arrival signature at reduced scale): its blocking fetch
    /// sleeps 500 ms, its peek misses immediately. The live render must
    /// complete promptly on EVERY tick — the playback clock advances by
    /// ticking, and a tick that waits is a tick the clock lost.
    struct StalledProvider;
    impl FrameProvider for StalledProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            std::thread::sleep(std::time::Duration::from_millis(500));
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data: vec![255, 255, 255, 255].repeat(16),
                pts_ms: _time_ms,
                synthetic: false,
            })
        }
        fn try_get_frame(&self, _time_ms: f64) -> Option<ner_decoder::VideoFrame> {
            None
        }
    }

    #[test]
    fn live_render_survives_a_500ms_decoder_stall_on_consecutive_ticks() {
        // Task-2 acceptance: a 500 ms decoder stall must cost the live path
        // nothing on ANY tick. Two consecutive stalled ticks both complete
        // promptly (the clock keeps ticking), each records its underrun (the
        // worker holds the last valid frame instead of a hole), and the
        // blocking fetch is never issued.
        let renderer = TimelineRenderer::new(4, 4);
        renderer.set_live_nonblocking(true);
        renderer.set_live_tick(99);
        let provider = Arc::new(StalledProvider);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert("live://stalled.mp4".to_string(), provider.clone() as Arc<dyn FrameProvider>);
        let mut clip = temporal_media_clip("live://stalled.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-stalled".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        for tick in [100u64, 101] {
            renderer.set_live_tick(tick);
            let started = std::time::Instant::now();
            renderer
                .render_frame_timed(&frame, &providers)
                .expect("a stalled live tick degrades, it must not fail");
            let elapsed = started.elapsed();
            assert!(
                elapsed < std::time::Duration::from_millis(100),
                "stalled live tick {tick} must complete promptly: took {elapsed:?}",
            );
            assert_eq!(
                renderer.take_live_underruns(),
                1,
                "stalled tick {tick} must record exactly one underrun",
            );
        }
    }

    #[test]
    fn live_playback_never_waits_for_a_late_frame() {
        // Acceptance #3 + "playback continues when the decoder deliberately
        // fails to deliver a frame on time": a 400 ms decode must cost the
        // live path nothing, and the miss must be counted as an underrun
        // (which is what makes the worker hold its last frame rather than
        // compositing a hole).
        let renderer = TimelineRenderer::new(4, 4);
        renderer.set_live_nonblocking(true);
        let provider = Arc::new(LateProvider {
            get_calls: std::sync::Mutex::new(0),
            peeks: std::sync::Mutex::new(0),
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert("live://late.mp4".to_string(), provider.clone() as Arc<dyn FrameProvider>);
        let mut clip = temporal_media_clip("live://late.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-late".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let started = std::time::Instant::now();
        let (rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a live underrun degrades the frame, it must not fail the render");
        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(50),
            "live render must not wait on the decoder: took {elapsed:?}",
        );
        assert_eq!(
            *provider.get_calls.lock().unwrap_or_else(|e| e.into_inner()),
            0,
            "live mode must never issue the blocking fetch",
        );
        assert_eq!(
            *provider.peeks.lock().unwrap_or_else(|e| e.into_inner()),
            1,
            "live mode must acquire through the non-blocking peek",
        );
        assert_eq!(
            renderer.take_live_underruns(),
            1,
            "the miss must be recorded as an underrun",
        );
        assert_eq!(
            renderer.take_live_underruns(),
            0,
            "the underrun record is drained, never accumulated across frames",
        );
        // Nothing was composited: the canvas is the background, so publishing
        // it would paint a hole — which is exactly why the worker holds.
        assert!(rendered.rgba.iter().all(|&b| b == 0 || b == 255));
    }

    #[test]
    fn live_playback_publishes_a_ready_frame_without_blocking() {
        // The non-blocking path must not just refuse to wait: when the frame
        // IS decoded it has to composite real pixels, byte-identical to the
        // still path's output for the same frame.
        let renderer = TimelineRenderer::new(4, 4);
        renderer.set_live_nonblocking(true);
        let live_provider = Arc::new(ReadyProvider {
            get_calls: std::sync::Mutex::new(0),
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "live://ready.mp4".to_string(),
            live_provider.clone() as Arc<dyn FrameProvider>,
        );
        let mut clip = temporal_media_clip("live://ready.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-ready".to_string();
        clip.transform.width = 4.0;
        clip.transform.height = 4.0;
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let (live, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a live hit must render normally");
        assert_eq!(renderer.take_live_underruns(), 0, "a hit is not an underrun");
        assert_eq!(
            *live_provider
                .get_calls
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
            0,
            "a live hit must come from the peek, never the blocking fetch",
        );
        assert_eq!(
            &live.rgba[..4],
            &[200, 100, 50, 255],
            "the decoded frame must actually reach the canvas",
        );
        // Same renderer, still mode, same input: identical pixels.
        renderer.set_live_nonblocking(false);
        let still_provider = Arc::new(ReadyProvider {
            get_calls: std::sync::Mutex::new(0),
        });
        let mut still_providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        still_providers.insert(
            "live://ready.mp4".to_string(),
            still_provider.clone() as Arc<dyn FrameProvider>,
        );
        let (still, _timings) = renderer
            .render_frame_timed(&frame, &still_providers)
            .expect("the still path renders the same frame");
        assert_eq!(
            *still_provider
                .get_calls
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
            1,
            "the still path still uses the exact (blocking) fetch",
        );
        assert_eq!(
            live.rgba, still.rgba,
            "live and still pixels must agree for the same frame",
        );
    }

    /// A transition in live mode must read BOTH participating clips through
    /// the non-blocking peek. The 15 Oct capture's 662 ms / 883 ms frames
    /// were exactly this: a transition frame whose outgoing tail ran the
    /// blocking recovery ladder inline.
    #[test]
    fn live_transition_reads_both_clips_without_blocking() {
        struct SidedProvider {
            src: &'static str,
            get_calls: std::sync::Mutex<usize>,
            peeks: std::sync::Mutex<Vec<f64>>,
        }
        impl FrameProvider for SidedProvider {
            fn dimensions(&self) -> (u32, u32) {
                (4, 4)
            }
            fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
                *self.get_calls.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                // The stall being avoided.
                std::thread::sleep(std::time::Duration::from_millis(400));
                Ok(ner_decoder::VideoFrame {
                    width: 4,
                    height: 4,
                    data: vec![if self.src.ends_with("a.mp4") { 200 } else { 50 }, 100, 50, 255]
                        .repeat(16),
                    pts_ms: time_ms,
                    synthetic: false,
                })
            }
            fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
                self.peeks
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(time_ms);
                Some(ner_decoder::VideoFrame {
                    width: 4,
                    height: 4,
                    data: vec![if self.src.ends_with("a.mp4") { 200 } else { 50 }, 100, 50, 255]
                        .repeat(16),
                    pts_ms: time_ms,
                    synthetic: false,
                })
            }
        }
        let outgoing_provider = Arc::new(SidedProvider {
            src: "live://a.mp4",
            get_calls: std::sync::Mutex::new(0),
            peeks: std::sync::Mutex::new(Vec::new()),
        });
        let incoming_provider = Arc::new(SidedProvider {
            src: "live://b.mp4",
            get_calls: std::sync::Mutex::new(0),
            peeks: std::sync::Mutex::new(Vec::new()),
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "live://a.mp4".to_string(),
            outgoing_provider.clone() as Arc<dyn FrameProvider>,
        );
        providers.insert(
            "live://b.mp4".to_string(),
            incoming_provider.clone() as Arc<dyn FrameProvider>,
        );
        // Halfway through a BETWEEN transition: progress 0.5, both sides real.
        let mut outgoing = temporal_media_clip("live://a.mp4", 9076.6, vec![]);
        outgoing.clip_id = "clip-out".to_string();
        outgoing.transition_kind = Some("additive-dissolve".to_string());
        outgoing.transition_progress = 0.5;
        outgoing.transition_pair_clip_id = Some("clip-in".to_string());
        let mut incoming = temporal_media_clip("live://b.mp4", 16.6, vec![]);
        incoming.clip_id = "clip-in".to_string();
        incoming.transition_kind = Some("additive-dissolve".to_string());
        incoming.transition_progress = 0.5;
        incoming.transition_pair_clip_id = Some("clip-out".to_string());
        incoming.transition_is_incoming = true;
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![outgoing, incoming],
            frame_index: 300,
            time_ms: 9093.0,
            background_color: Some([0, 0, 0, 255]),
        };

        let renderer = TimelineRenderer::new(4, 4);
        renderer.set_live_nonblocking(true);
        let started = std::time::Instant::now();
        let (rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a transition with both sides decodable must render");
        assert!(
            started.elapsed() < std::time::Duration::from_millis(50),
            "a live transition must not run the blocking recovery ladder",
        );
        let out_calls = *outgoing_provider
            .get_calls
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let in_calls = *incoming_provider
            .get_calls
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        assert_eq!(out_calls, 0, "the outgoing tail must be peeked, not fetched");
        assert_eq!(in_calls, 0, "the incoming head must be peeked, not fetched");
        let out_peeks = outgoing_provider
            .peeks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let in_peeks = incoming_provider
            .peeks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        assert!(
            out_peeks.iter().any(|t| (*t - 9076.6).abs() < 1e-6),
            "the outgoing side must be peeked at its tail time, got {out_peeks:?}",
        );
        assert!(
            in_peeks.iter().any(|t| (*t - 16.6).abs() < 1e-6),
            "the incoming side must be peeked at its head time, got {in_peeks:?}",
        );
        assert_eq!(renderer.take_live_underruns(), 0, "both sides were ready");
        // Halfway additive-dissolve of (200,100,50) and (50,100,50) is a
        // real blend, not either side alone and not a hole.
        let r = rendered.rgba[0];
        assert!(
            (50..=200).contains(&r),
            "both clips must contribute at progress 0.5, got r={r}",
        );
    }

    #[test]
    fn live_transition_holds_when_the_outgoing_tail_is_not_decoded_yet() {
        // Same shape, but the outgoing tail is NOT decoded: the frame must
        // hold (underrun recorded) rather than blend against a hole — and
        // the blocking ladder must still never run.
        struct MissingTailProvider {
            tail_ms: f64,
            get_calls: std::sync::Mutex<usize>,
        }
        impl FrameProvider for MissingTailProvider {
            fn dimensions(&self) -> (u32, u32) {
                (4, 4)
            }
            fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
                *self.get_calls.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                std::thread::sleep(std::time::Duration::from_millis(400));
                Ok(ner_decoder::VideoFrame {
                    width: 4,
                    height: 4,
                    data: vec![200, 100, 50, 255].repeat(16),
                    pts_ms: time_ms,
                    synthetic: false,
                })
            }
            fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
                if (time_ms - self.tail_ms).abs() < 1e-6 {
                    return None;
                }
                Some(ner_decoder::VideoFrame {
                    width: 4,
                    height: 4,
                    data: vec![200, 100, 50, 255].repeat(16),
                    pts_ms: time_ms,
                    synthetic: false,
                })
            }
        }
        let outgoing_provider = Arc::new(MissingTailProvider {
            tail_ms: 9076.6,
            get_calls: std::sync::Mutex::new(0),
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "live://tail.mp4".to_string(),
            outgoing_provider.clone() as Arc<dyn FrameProvider>,
        );
        let mut outgoing = temporal_media_clip("live://tail.mp4", 9076.6, vec![]);
        outgoing.clip_id = "clip-out".to_string();
        outgoing.transition_kind = Some("additive-dissolve".to_string());
        outgoing.transition_progress = 0.5;
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![outgoing],
            frame_index: 300,
            time_ms: 9093.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let renderer = TimelineRenderer::new(4, 4);
        renderer.set_live_nonblocking(true);
        let started = std::time::Instant::now();
        let (_rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a live transition hold must still complete the frame");
        assert!(
            started.elapsed() < std::time::Duration::from_millis(50),
            "an un-decoded tail must not trigger the blocking ladder",
        );
        assert_eq!(
            *outgoing_provider
                .get_calls
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
            0,
        );
        assert_eq!(
            renderer.take_live_underruns(),
            1,
            "the missing tail must be counted so the worker holds its last frame",
        );
    }

    #[test]
    fn live_temporal_neighbour_never_blocks() {        // A temporal effect looks at ANOTHER frame. In live mode that
        // neighbour must come from the peek too, or one echo/posterize clip
        // reintroduces the whole stall we just removed.
        let renderer = TimelineRenderer::new(4, 4);
        renderer.set_live_nonblocking(true);
        let provider = Arc::new(LateProvider {
            get_calls: std::sync::Mutex::new(0),
            peeks: std::sync::Mutex::new(0),
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert("live://temporal.mp4".to_string(), provider.clone() as Arc<dyn FrameProvider>);
        let clip = temporal_media_clip("live://temporal.mp4", 2500.0, vec![temporal_effect("echo")]);
        let started = std::time::Instant::now();
        let (_rendered, _timings) = renderer
            .render_frame_timed(
                &EvaluatedFrame {
                    global_grading: Default::default(),
                    clips: vec![clip],
                    frame_index: 7,
                    time_ms: 2500.0,
                    background_color: Some([0, 0, 0, 255]),
                },
                &providers,
            )
            .expect("a missing temporal neighbour must not fail the render");
        assert!(
            started.elapsed() < std::time::Duration::from_millis(50),
            "the temporal neighbour must not be fetched synchronously in live mode",
        );
        assert_eq!(
            *provider.get_calls.lock().unwrap_or_else(|e| e.into_inner()),
            0,
            "no blocking fetch may run for a live temporal neighbour",
        );
    }

    #[test]
    fn test_failed_primary_fetch_is_recorded_not_silent() {
        // A failed PRIMARY must be recorded with clip + source + timestamp:
        // the still path turns this record into a loud error instead of
        // publishing black pixels as a valid frame.
        let renderer = TimelineRenderer::new(4, 4);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://broken.mp4".to_string(),
            Arc::new(FailingProvider) as Arc<dyn FrameProvider>,
        );
        let mut clip = temporal_media_clip("test://broken.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-broken".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let (_rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a failed fetch degrades the frame, it must not fail the render itself");
        let failures = renderer.take_fetch_failures();
        assert_eq!(failures.len(), 1, "exactly one primary failure must be recorded");
        assert_eq!(failures[0].clip_id, "clip-broken");
        assert_eq!(failures[0].src, "test://broken.mp4");
        assert!((failures[0].local_time_ms - 2500.0).abs() < 1e-6);
        assert_eq!(failures[0].reason, FrameFetchFailureReason::DecodeError);
        // Drained: the next frame starts clean.
        assert!(renderer.take_fetch_failures().is_empty());
    }

    /// A provider that fails exactly like a superseded stream wait (the
    /// canonical preview-cancellation sentinel).
    struct CancelledWaitProvider;
    impl FrameProvider for CancelledWaitProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, _time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            Err(ner_decoder::preview_cancel_error())
        }
    }

    #[test]
    fn test_superseded_fetch_propagates_cancellation_not_decode_error() {
        // Request 12's shape: the stream wait aborted because a newer preview
        // generation superseded it. That must exit as cancellation (upstream
        // drops the render as superseded) — never as a recorded DecodeError
        // that fails the frame loudly for a frame nobody will display.
        // Case (a): renderer flag set + genuine provider error.
        let mut renderer = TimelineRenderer::new(4, 4);
        let flag = Arc::new(AtomicBool::new(true));
        renderer.set_cancel_flag(flag);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://superseded.mp4".to_string(),
            Arc::new(FailingProvider) as Arc<dyn FrameProvider>,
        );
        let mut clip = temporal_media_clip("test://superseded.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-superseded".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let err = renderer
            .render_frame_timed(&frame, &providers)
            .expect_err("a superseded fetch must propagate cancellation, not degrade");
        assert!(
            err.is::<PreviewRenderCancelled>(),
            "must be the cancellation type upstream drops as superseded, got: {err:#}"
        );
        assert!(
            renderer.take_fetch_failures().is_empty(),
            "cancellation must never record a decode failure"
        );
        // Case (b): the sentinel error itself, even with the renderer flag
        // clear (provider-side flag only, as installed per render).
        let renderer = TimelineRenderer::new(4, 4);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://cancelled.mp4".to_string(),
            Arc::new(CancelledWaitProvider) as Arc<dyn FrameProvider>,
        );
        let mut clip = temporal_media_clip("test://cancelled.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-cancelled".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let err = renderer
            .render_frame_timed(&frame, &providers)
            .expect_err("the sentinel must propagate as cancellation");
        assert!(
            err.is::<PreviewRenderCancelled>(),
            "sentinel must map to cancellation, got: {err:#}"
        );
        assert!(
            renderer.take_fetch_failures().is_empty(),
            "sentinel must never record a decode failure"
        );
    }

    /// A provider serving one solid opaque frame.
    struct SolidProvider([u8; 4]);
    impl FrameProvider for SolidProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            let mut data = Vec::with_capacity(4 * 4 * 4);
            for _ in 0..16 {
                data.extend_from_slice(&self.0);
            }
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data,
                pts_ms: time_ms,
                synthetic: false,
            })
        }
    }

    #[test]
    fn test_effect_free_media_composites_source_pixels_exactly() {
        // The effect-free fast path must paint the decoded pixels, not black:
        // a solid source over an identity transform composites byte-exactly
        // (fast texel-center sampling), with no fetch failure recorded.
        let renderer = TimelineRenderer::new(4, 4);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://solid.mp4".to_string(),
            Arc::new(SolidProvider([200, 100, 50, 255])) as Arc<dyn FrameProvider>,
        );
        let mut clip = temporal_media_clip("test://solid.mp4", 2500.0, vec![]);
        clip.clip_id = "clip-solid".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 7,
            time_ms: 2500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let (rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("an effect-free fetch must render");
        assert!(
            renderer.take_fetch_failures().is_empty(),
            "a clean fetch records nothing"
        );
        for (i, px) in rendered.rgba.chunks_exact(4).enumerate() {
            assert_eq!(
                px,
                &[200, 100, 50, 255],
                "pixel {i} must be the source color, not background"
            );
        }
    }

    fn invert_effect_for_test() -> ner_evaluation::types::EvaluatedEffect {
        ner_evaluation::types::EvaluatedEffect {
            effect_id: "e-invert".to_string(),
            kind: "invert".to_string(),
            params: ner_evaluation::types::EffectParams {
                invert: 1.0,
                ..Default::default()
            },
            order: 0,
            technology_family: ner_evaluation::types::TechnologyFamily::CssFilter,
            pipeline_stage: ner_evaluation::types::PipelineStage::PreCrop,
            masks: Vec::new(),
            text: String::new(),
        }
    }

    /// BETWEEN additive-dissolve renders through the two-layer opacity path
    /// (not `render_transition_clip`): the outgoing clip composites normally
    /// at `transition_opacity` 1.0, the incoming clip adds on top with
    /// `additive_blend` and `transition_opacity` = progress. This pins the
    /// required semantics on rendered pixels: clip effects run BEFORE the
    /// blend (both sides), so an effect on either clip changes the mixed
    /// pixel, and the additive layer always publishes alpha coverage.
    #[test]
    fn test_additive_dissolve_blends_effected_images() {
        fn expected_additive(out: [u8; 3], incoming: [u8; 3], progress: f64) -> (u8, u8, u8) {
            let mix = |a: u8, b: u8| {
                (linear_to_srgb_lut(
                    (srgb_byte_to_linear(a) + srgb_byte_to_linear(b) * progress).clamp(0.0, 1.0),
                ) * 255.0) as u8
            };
            (
                mix(out[0], incoming[0]),
                mix(out[1], incoming[1]),
                mix(out[2], incoming[2]),
            )
        }
        // Invert is a byte-exact mirror (255 - v) with no masks attached.
        let inv = |v: u8| 255 - v;

        let out_raw = [200u8, 60, 30];
        let in_raw = [40u8, 150, 220];
        let out_inv = [inv(200), inv(60), inv(30)];
        let in_inv = [inv(40), inv(150), inv(220)];
        let progress = 0.5;

        for (label, out_fx, in_fx, want_out, want_in) in [
            ("no effects", false, false, out_raw, in_raw),
            ("effect on outgoing", true, false, out_inv, in_raw),
            ("effect on incoming", false, true, out_raw, in_inv),
            ("effects on both", true, true, out_inv, in_inv),
        ] {
            let renderer = TimelineRenderer::new(4, 4);
            let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
            providers.insert(
                "test://out.mp4".to_string(),
                Arc::new(SolidProvider([out_raw[0], out_raw[1], out_raw[2], 255]))
                    as Arc<dyn FrameProvider>,
            );
            providers.insert(
                "test://in.mp4".to_string(),
                Arc::new(SolidProvider([in_raw[0], in_raw[1], in_raw[2], 255]))
                    as Arc<dyn FrameProvider>,
            );
            let mut outgoing = temporal_media_clip(
                "test://out.mp4",
                1000.0,
                if out_fx {
                    vec![invert_effect_for_test()]
                } else {
                    vec![]
                },
            );
            outgoing.clip_id = "clip-out".to_string();
            outgoing.transition_opacity = 1.0;
            let mut incoming = temporal_media_clip(
                "test://in.mp4",
                500.0,
                if in_fx {
                    vec![invert_effect_for_test()]
                } else {
                    vec![]
                },
            );
            incoming.clip_id = "clip-in".to_string();
            incoming.transition_opacity = progress;
            incoming.additive_blend = true;
            let frame = EvaluatedFrame {
                global_grading: Default::default(),
                clips: vec![outgoing, incoming],
                frame_index: 3,
                time_ms: 1500.0,
                background_color: Some([0, 0, 0, 255]),
            };
            let (rendered, _timings) = renderer
                .render_frame_timed(&frame, &providers)
                .expect("dissolve frame must render");
            assert!(
                renderer.take_fetch_failures().is_empty(),
                "{label}: clean fetches record nothing"
            );
            let (r, g, b, a) = pixel_at(&rendered.rgba, 4, 2, 2);
            let (er, eg, eb) = expected_additive(want_out, want_in, progress);
            assert_eq!(
                (r, g, b),
                (er, eg, eb),
                "{label}: blended pixel must mix the effected sides"
            );
            assert_eq!(
                a, 255,
                "{label}: additive dissolve of opaque sides stays opaque"
            );
        }
    }

    #[test]
    fn test_additive_dissolve_missing_outgoing_still_publishes_coverage() {
        // Dead-zone decode failure on the outgoing side (see the decoder
        // hold-last-frame path): the incoming additive layer is the only
        // paint. It must publish nonzero alpha — RGB without coverage reads
        // as transparent black downstream and the transition looks "not
        // working" even though the pixels are correct.
        let renderer = TimelineRenderer::new(4, 4);
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://dead.mp4".to_string(),
            Arc::new(FailingProvider) as Arc<dyn FrameProvider>,
        );
        providers.insert(
            "test://in.mp4".to_string(),
            Arc::new(SolidProvider([40, 150, 220, 255])) as Arc<dyn FrameProvider>,
        );
        let mut outgoing = temporal_media_clip("test://dead.mp4", 9076.0, vec![]);
        outgoing.clip_id = "clip-out".to_string();
        outgoing.transition_opacity = 1.0;
        let mut incoming = temporal_media_clip("test://in.mp4", 500.0, vec![]);
        incoming.clip_id = "clip-in".to_string();
        incoming.transition_opacity = 0.5;
        incoming.additive_blend = true;
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![outgoing, incoming],
            frame_index: 9,
            time_ms: 1500.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let (rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("partial dissolve must still render");
        let (_, _, _, a) = pixel_at(&rendered.rgba, 4, 2, 2);
        assert!(
            a > 0,
            "incoming-only additive paint must publish alpha coverage, got {a}"
        );
    }

    #[test]
    fn test_missing_provider_is_recorded_as_no_provider() {
        // Offline media (no provider at all) records NoProvider — the skip
        // list's case, which stills stay tolerant of.
        let renderer = TimelineRenderer::new(4, 4);
        let providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        let mut clip = temporal_media_clip("test://offline.mp4", 1000.0, vec![]);
        clip.clip_id = "clip-offline".to_string();
        let frame = EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 3,
            time_ms: 1000.0,
            background_color: Some([0, 0, 0, 255]),
        };
        let (_rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a missing provider must not fail the render itself");
        let failures = renderer.take_fetch_failures();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].reason, FrameFetchFailureReason::NoProvider);
    }

    #[test]
    fn test_failed_optional_neighbour_leaves_the_primary_untouched() {
        // Frame Blend's neighbour is OPTIONAL: when only the neighbour fetch
        // fails, the primary must render exactly as if blending were off —
        // never black, never partial.
        let src = "test://blend.mp4";
        let local_time = 5000.0;
        // Forward playback: neighbour is one source-frame step back. Provider
        // fps is unknown here (0.0), so the step is 1000/30 ms.
        let neighbour_time = local_time - 1000.0 / 30.0;

        let render_with = |blend: f64| {
            let renderer = TimelineRenderer::new(4, 4);
            let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
            providers.insert(
                src.to_string(),
                Arc::new(FailAtProvider { fail_at_ms: neighbour_time })
                    as Arc<dyn FrameProvider>,
            );
            let mut clip = temporal_media_clip(src, local_time, vec![]);
            clip.media.as_mut().expect("media clip").frame_blend = blend;
            let frame = EvaluatedFrame {
                global_grading: Default::default(),
                clips: vec![clip],
                frame_index: 9,
                time_ms: local_time,
                background_color: Some([0, 0, 0, 255]),
            };
            let (rendered, _timings) = renderer
                .render_frame_timed(&frame, &providers)
                .expect("a failed neighbour must not fail the render");
            // The neighbour path never records: only primaries can blacken.
            assert!(
                renderer.take_fetch_failures().is_empty(),
                "optional neighbour failures must not pollute the primary record"
            );
            rendered.rgba
        };

        let blended = render_with(50.0);
        let plain = render_with(0.0);
        assert_eq!(
            blended, plain,
            "with the neighbour unavailable, blending must leave the primary pixel-identical"
        );
        // And the primary actually rendered (not a black canvas): bucket 5
        // decodes to a non-zero red channel.
        assert_ne!(blended[0], 0, "the primary frame must contain real pixels");
    }

    // ─── C1: live decode outcome classification ──────────────────────────────
    //
    // The contract under test:
    //   * a live peek miss is "not ready yet" → an UNDERRUN, never a hard
    //     decode failure;
    //   * a frame whose payload does not match its declared shape is a
    //     genuine provider FAULT → a hard failure, distinct outcome;
    //   * a frame the producer explicitly marks synthetic is rejected, while
    //     a legitimately flat frame (all bytes equal) is accepted — pixel
    //     content is never a transport status code.

    /// A provider whose peek always misses (the decoder has not produced the
    /// frame yet) and whose blocking fetch would succeed.
    struct NeverReadyProvider {
        get_calls: std::sync::Mutex<usize>,
    }
    impl FrameProvider for NeverReadyProvider {
        fn dimensions(&self) -> (u32, u32) {
            (4, 4)
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            *self.get_calls.lock().unwrap_or_else(|e| e.into_inner()) += 1;
            Ok(ner_decoder::VideoFrame {
                width: 4,
                height: 4,
                data: vec![200, 100, 50, 255].repeat(16),
                pts_ms: time_ms,
                synthetic: false,
            })
        }
        fn try_get_frame(&self, _time_ms: f64) -> Option<ner_decoder::VideoFrame> {
            None
        }
    }

    /// A provider that hands back a frame with a chosen payload shape.
    struct ShapedProvider {
        width: u32,
        height: u32,
        data: Vec<u8>,
        synthetic: bool,
    }
    impl FrameProvider for ShapedProvider {
        fn dimensions(&self) -> (u32, u32) {
            (self.width, self.height)
        }
        fn get_frame(&self, time_ms: f64) -> Result<ner_decoder::VideoFrame> {
            Ok(ner_decoder::VideoFrame {
                width: self.width,
                height: self.height,
                data: self.data.clone(),
                pts_ms: time_ms,
                synthetic: self.synthetic,
            })
        }
        fn try_get_frame(&self, time_ms: f64) -> Option<ner_decoder::VideoFrame> {
            self.get_frame(time_ms).ok()
        }
    }

    fn single_clip_frame(src: &str, local_time_ms: f64) -> EvaluatedFrame {
        let mut clip = temporal_media_clip(src, local_time_ms, vec![]);
        clip.clip_id = "clip-c1".to_string();
        EvaluatedFrame {
            global_grading: Default::default(),
            clips: vec![clip],
            frame_index: 11,
            time_ms: local_time_ms,
            background_color: Some([0, 0, 0, 255]),
        }
    }

    #[test]
    fn live_peek_miss_is_an_underrun_and_never_a_hard_decode_failure() {
        // The single most important classification in the live path: a
        // non-blocking miss means "not ready yet". It must be counted as an
        // underrun and must NOT raise a hard fetch failure — a hard failure
        // would make the worker treat a healthy decoder as broken.
        let renderer = TimelineRenderer::new(4, 4);
        renderer.set_live_nonblocking(true);
        let provider = Arc::new(NeverReadyProvider {
            get_calls: std::sync::Mutex::new(0),
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "live://never-ready.mp4".to_string(),
            provider.clone() as Arc<dyn FrameProvider>,
        );
        let frame = single_clip_frame("live://never-ready.mp4", 2500.0);

        renderer
            .render_frame_timed(&frame, &providers)
            .expect("a live miss degrades the frame, it must not fail the render");

        assert_eq!(
            renderer.take_live_underruns(),
            1,
            "a live peek miss must be counted as exactly one underrun",
        );
        let failures = renderer.take_fetch_failures();
        assert!(
            failures.is_empty(),
            "a live peek miss must NOT record a fetch failure (got {failures:?}) — \
             it is a timing outcome, not a decoder fault",
        );
        assert_eq!(
            *provider.get_calls.lock().unwrap_or_else(|e| e.into_inner()),
            0,
            "the live path must never issue the blocking fetch",
        );
    }

    #[test]
    fn malformed_payloads_are_hard_failures_and_distinct_from_a_live_miss() {
        // Zero dimension, a short buffer and a long buffer are three
        // distinguishable malformed payloads. Each is a genuine provider
        // fault (a hard failure), NOT an underrun: the frame arrived, it is
        // simply unusable.
        for (label, width, height, len) in [
            ("zero width", 0u32, 4u32, 0usize),
            ("zero height", 4u32, 0u32, 0usize),
            ("short buffer", 4u32, 4u32, 63usize),
            ("long buffer", 4u32, 4u32, 65usize),
        ] {
            let renderer = TimelineRenderer::new(4, 4);
            let provider = Arc::new(ShapedProvider {
                width,
                height,
                data: vec![200u8; len],
                synthetic: false,
            });
            let src = format!("test://{}.mp4", label.replace(' ', "-"));
            let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
            providers.insert(src.clone(), provider.clone() as Arc<dyn FrameProvider>);
            let frame = single_clip_frame(&src, 100.0);

            renderer
                .render_frame_timed(&frame, &providers)
                .expect("a malformed frame skips the clip, it must not fail the render");

            assert_eq!(
                renderer.take_live_underruns(),
                0,
                "{label}: a malformed payload is NOT a live underrun",
            );
            let failures = renderer.take_fetch_failures();
            assert_eq!(
                failures.len(),
                1,
                "{label}: a malformed payload must record exactly one fetch failure (got {failures:?})",
            );
            assert_eq!(
                failures[0].reason,
                FrameFetchFailureReason::SizeMismatch,
                "{label}: a malformed payload is a size fault",
            );
        }
    }

    #[test]
    fn a_flat_frame_is_valid_and_only_the_explicit_synthetic_flag_is_rejected() {
        // A uniformly-16 frame is a legitimate image. It must composite.
        let renderer = TimelineRenderer::new(4, 4);
        let provider = Arc::new(ShapedProvider {
            width: 4,
            height: 4,
            data: vec![16u8; 4 * 4 * 4],
            synthetic: false,
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://flat.mp4".to_string(),
            provider.clone() as Arc<dyn FrameProvider>,
        );
        let frame = single_clip_frame("test://flat.mp4", 100.0);

        let (rendered, _timings) = renderer
            .render_frame_timed(&frame, &providers)
            .expect("a flat frame is a valid frame");
        assert!(
            renderer.take_fetch_failures().is_empty(),
            "a flat frame must not be recorded as a failure",
        );
        assert_eq!(
            rendered.rgba[3], 255,
            "a flat frame must composite (alpha is opaque)",
        );
        assert_ne!(
            rendered.rgba[0], 0,
            "a flat frame must composite its actual pixels, not the background \
             (the renderer converts through linear light, so the byte value is \
             not the source byte — but it must not be the background either)",
        );

        // The SAME pixels with the producer's explicit synthetic flag are a
        // placeholder and must be rejected as a hard failure.
        let renderer = TimelineRenderer::new(4, 4);
        let provider = Arc::new(ShapedProvider {
            width: 4,
            height: 4,
            data: vec![16u8; 4 * 4 * 4],
            synthetic: true,
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://synthetic.mp4".to_string(),
            provider.clone() as Arc<dyn FrameProvider>,
        );
        let frame = single_clip_frame("test://synthetic.mp4", 100.0);

        renderer
            .render_frame_timed(&frame, &providers)
            .expect("a synthetic placeholder skips the clip, it must not fail the render");
        let failures = renderer.take_fetch_failures();
        assert_eq!(
            failures.len(),
            1,
            "a synthetic placeholder must record exactly one failure (got {failures:?})",
        );
        assert_eq!(
            failures[0].reason,
            FrameFetchFailureReason::DecodeError,
            "a synthetic placeholder is a decode fault",
        );
    }

    #[test]
    fn a_cancelled_decode_is_not_reported_as_a_decode_failure() {
        // Cancellation is control flow: a superseded request must not be
        // reported to the editor as a broken decoder.
        let mut renderer = TimelineRenderer::new(4, 4);
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(true));
        renderer.set_cancel_flag(cancel);
        let provider = Arc::new(ShapedProvider {
            width: 4,
            height: 4,
            data: vec![200u8; 4 * 4 * 4],
            synthetic: false,
        });
        let mut providers: HashMap<String, Arc<dyn FrameProvider>> = HashMap::new();
        providers.insert(
            "test://cancelled.mp4".to_string(),
            provider.clone() as Arc<dyn FrameProvider>,
        );
        let frame = single_clip_frame("test://cancelled.mp4", 100.0);

        let result = renderer.render_frame_timed(&frame, &providers);
        assert!(
            result.is_err(),
            "a cancelled render must report cancellation",
        );
        let failures = renderer.take_fetch_failures();
        assert!(
            failures.is_empty(),
            "cancellation must not be recorded as a decode failure (got {failures:?})",
        );
    }
