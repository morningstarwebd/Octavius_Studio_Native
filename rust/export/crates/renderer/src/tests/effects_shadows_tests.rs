use super::*;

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

