use crate::*;

/// Inverse-mapped clip-level block transform composite, mirroring the GPU
/// `TRANSFORM_FRAGMENT` mapping pixel-for-pixel so the CPU text block-transform
/// path paints identical pixels to the GPU Transform node:
///
/// - output box = the transformed content corners' AABB (scale·rotate about
///   the pivot, plus flip which maps the rect onto itself)
/// - output-space pivot = the content-box pivot (`anchor × content size`),
///   the FIXED point of the similarity transform
/// - source-space anchor reference = `anchor × content size` (`px_pivot`)
/// - inverse map: `src = rotate⁻¹(rel) / |scale| + pivot`, then flip
///
/// `rel` uses pixel centers (`+0.5`) and sampling is bilinear, zero-padded
/// beyond the source rect (out-of-source = transparent, matching the DOM where
/// nothing exists outside the transformed content). Opacity is already baked
/// into `src` by the rasterizer, so this only source-over composites.
#[allow(clippy::too_many_arguments)]
pub(crate) fn composite_block_transform(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_x: f64,
    dst_y: f64,
    scale_x: f64,
    scale_y: f64,
    rotate_deg: f64,
    anchor_x: f64,
    anchor_y: f64,
    flip_x: bool,
    flip_y: bool,
    src_box_w: f64,
    src_box_h: f64,
) {
    composite_block_transform_masked(
        canvas, canvas_w, canvas_h, src, src_w, src_h, dst_x, dst_y, scale_x, scale_y,
        rotate_deg, anchor_x, anchor_y, flip_x, flip_y, src_box_w, src_box_h, None,
    );
}

/// [`composite_block_transform`] with an optional layer-space clip mask
/// (R0-B1 approved semantics: clip masks apply AFTER effects and transform,
/// in canvas/layer coordinates, matching `composite_clip`'s mask test).
#[allow(clippy::too_many_arguments)]
pub(crate) fn composite_block_transform_masked(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    src: &[u8],
    src_w: u32,
    src_h: u32,
    dst_x: f64,
    dst_y: f64,
    scale_x: f64,
    scale_y: f64,
    rotate_deg: f64,
    anchor_x: f64,
    anchor_y: f64,
    flip_x: bool,
    flip_y: bool,
    src_box_w: f64,
    src_box_h: f64,
    mask_stack: Option<&ResolvedMaskStack<'_>>,
) {
    // Rotation over-extent: the output box must be the rotated AABB of the
    // scaled source, not merely `source Ã— |scale|` â€” otherwise rotated text
    // (box + border + shadow) is clipped at the corners. Mirrors the GPU
    // executor's transform over-extent (gpu/src/executor.rs:1706-1723).
    //
    // Output box (DOM parity): the transformed content's AABB. The content box
    // corners are mapped through the forward similarity transform (scale·rotate
    // about the pivot) and the output box is their bounding box — NOT a
    // symmetric expansion about the source center. The old symmetric formula
    // (`dst − expansion/2`) was only exact for rotation about a centered pivot;
    // for pure scale it mis-placed the box by (1−scale)·anchor·size, cutting
    // one content edge and filling the other with edge-repeat junk.
    let px_pivot = anchor_x * src_box_w;
    let py_pivot = anchor_y * src_box_h;
    let rad = rotate_deg.to_radians();
    let cos = rad.cos();
    let sin = rad.sin();
    let inv_sx = 1.0 / scale_x.abs().max(0.0001);
    let inv_sy = 1.0 / scale_y.abs().max(0.0001);

    if src_w == 0 || src_h == 0 {
        return;
    }

    // Pivot on the canvas (fixed point): `dst` is the content box top-left, so
    // the pivot sits at dst + anchor × content_size.
    let pivot_cx = dst_x + px_pivot;
    let pivot_cy = dst_y + py_pivot;
    // Map the four content corners through the forward transform and take the
    // AABB. Flip mirrors the source about its own center and maps the rect onto
    // itself, so it does not change the output box.
    let corners = [
        (0.0f64, 0.0f64),
        (src_box_w, 0.0),
        (0.0, src_box_h),
        (src_box_w, src_box_h),
    ];
    let mut min_x = f64::MAX;
    let mut min_y = f64::MAX;
    let mut max_x = f64::MIN;
    let mut max_y = f64::MIN;
    for (cx_, cy_) in corners {
        let rx_ = (cx_ - px_pivot) * scale_x.abs();
        let ry_ = (cy_ - py_pivot) * scale_y.abs();
        let qx = rx_ * cos - ry_ * sin;
        let qy = rx_ * sin + ry_ * cos;
        min_x = min_x.min(qx);
        max_x = max_x.max(qx);
        min_y = min_y.min(qy);
        max_y = max_y.max(qy);
    }
    let out_w = (max_x - min_x).max(1.0);
    let out_h = (max_y - min_y).max(1.0);
    let org_x = pivot_cx + min_x;
    let org_y = pivot_cy + min_y;
    // Pivot in output-local coordinates.
    let pos_x = -min_x;
    let pos_y = -min_y;

    for dy in 0..out_h as i64 {
        for dx in 0..out_w as i64 {
            let rel_x = (dx as f64 + 0.5) - pos_x;
            let rel_y = (dy as f64 + 0.5) - pos_y;
            // Forward rotation is R(+Î¸) â€” the browser Preview / CSS clockwise
            // convention (y-down screen space). The INVERSE (sampling) map of
            // [[c, âˆ’s],[s, c]] is [[c, s],[âˆ’s, c]]â€¦ applied to rel that reads:
            // rx = c*relx + s*rely, ry = -s*relx + c*rely (F-02 fix: this is
            // R(-theta), the transpose of the forward matrix above). At +90deg
            // the source RIGHT column lands on the destination BOTTOM row and
            // the source LEFT column on the TOP row, matching the GPU
            // fs_transform shader and the media composite_clip CPU path.
            // The previous signs applied R(+theta) a second time while
            // sampling, painting every rotation mirrored.
            let rx = rel_x * cos + rel_y * sin;
            let ry = -rel_x * sin + rel_y * cos;
            let mut sx = rx * inv_sx + px_pivot;
            let mut sy = ry * inv_sy + py_pivot;
            if flip_x {
                sx = src_w as f64 - 1.0 - sx;
            }
            if flip_y {
                sy = src_h as f64 - 1.0 - sy;
            }
            // Coordinates outside the source resolve to TRANSPARENT (zero-pad),
            // not clamp-to-edge: the source is the unclamped content box, so an
            // out-of-source sample is genuinely empty content (e.g. the rotated
            // output's AABB corners). Edge-repeat here would smear opaque box
            // fill into empty regions — the "glued/deformed box" artifact.
            let (r, g, b, a) = sample_bilinear_zero_pad(src, src_w, src_h, sx, sy);
            if a == 0 {
                continue;
            }
            let cx = org_x as i64 + dx;
            let cy = org_y as i64 + dy;
            if cx < 0 || cx >= canvas_w as i64 || cy < 0 || cy >= canvas_h as i64 {
                continue;
            }
            let idx = ((cy as u32 * canvas_w + cx as u32) * 4) as usize;
            // Layer-space clip mask (R0-B1): coverage is evaluated at the
            // destination canvas pixel, after the transform sampling.
            let mut mask_coverage = 1.0;
            if let Some(stack) = mask_stack {
                mask_coverage = stack.coverage(
                    (cx as f64 + 0.5) / canvas_w as f64,
                    (cy as f64 + 0.5) / canvas_h as f64,
                    canvas_w as f64,
                    canvas_h as f64,
                );
                if mask_coverage <= 0.0 {
                    continue;
                }
            }
            let src_a = a as f64 / 255.0 * mask_coverage;
            let dst_a = canvas[idx + 3] as f64 / 255.0;
            let out_a = src_a + dst_a * (1.0 - src_a);
            if out_a > 0.0 {
                // Mirror the GPU COMPOSITE_FRAGMENT exactly: both textures are
                // Rgba8UnormSrgb, so src and dst are decoded sRGB→linear,
                // blended in linear, and re-encoded linear→sRGB on write.
                // Byte-derived inputs, so the forward LUT is bit-identical to
                // the scalar `srgb_to_linear(x as f64 / 255.0)` calls (same
                // construction argument as `SRGB_TO_LINEAR_LUT`); encodes go
                // through `linear_to_srgb_lut` (≤1 LSB, same precedent as the
                // additive path above). This removes all 6 per-pixel `powf`s
                // on the transformed-blit path.
                let src_r = srgb_byte_to_linear(r);
                let src_g = srgb_byte_to_linear(g);
                let src_b = srgb_byte_to_linear(b);
                let dst_r = srgb_byte_to_linear(canvas[idx]);
                let dst_g = srgb_byte_to_linear(canvas[idx + 1]);
                let dst_b = srgb_byte_to_linear(canvas[idx + 2]);
                let out_r = (src_r * src_a + dst_r * dst_a * (1.0 - src_a)) / out_a;
                let out_g = (src_g * src_a + dst_g * dst_a * (1.0 - src_a)) / out_a;
                let out_b = (src_b * src_a + dst_b * dst_a * (1.0 - src_a)) / out_a;
                canvas[idx] = (linear_to_srgb_lut(out_r.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                canvas[idx + 1] = (linear_to_srgb_lut(out_g.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                canvas[idx + 2] = (linear_to_srgb_lut(out_b.clamp(0.0, 1.0)) * 255.0 + 0.5) as u8;
                canvas[idx + 3] = (out_a * 255.0) as u8;
            }
        }
    }
}

/// Bilinear sample `(sx, sy)` from an RGBA buffer using the GPU texel
/// convention: texel `i`'s center sits at `i + 0.5`, so the interpolated
/// texel-space coordinate is `sx - 0.5` (`uv = sx / size`). This reproduces
/// `textureSample` with a clamp-to-edge linear sampler exactly: RGB is
/// interpolated in LINEAR space (the source is Rgba8UnormSrgb, so wgpu
/// auto-decodes each texel on sample, interpolates, and auto-re-encodes on
/// the sRGB write); alpha is unencoded and interpolates as raw bytes.
pub(crate) fn sample_bilinear(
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
    // Texel-center fast path: `fx == fy == 0` means the sample lands exactly
    // on texel (x0i, y0i), so every weight product is exact (`v*1.0+u*0.0 =
    // v` in IEEE-754 for nonnegative `v`, `u`) and the slow path provably
    // computes the float round-trip of the raw bytes — which
    // `srgb_roundtrip_is_identity_for_all_256` proves is the identity for all
    // 256 inputs (alpha likewise: `a*1.0+0.0 = a`). Returning the texel
    // bytes skips all 12 LUT reads, interpolation, and 3 `linear_to_srgb`
    // conversions with byte-identical output. Identity/unit transforms (the
    // dominant full-frame-video case) hit this for every pixel.
    if fx == 0.0 && fy == 0.0 {
        return (src[i00], src[i00 + 1], src[i00 + 2], src[i00 + 3]);
    }
    for c in 0..3 {
        // LUT path: source channels are 8-bit (256 possible values), so the
        // sRGB→linear decode is precomputed exactly (bit-identical to the
        // scalar `srgb_to_linear` call it replaces). This removes 12 `powf`
        // evaluations per destination pixel; the 3 `linear_to_srgb` encodes
        // below go through `linear_to_srgb_lut` (2^16 steps, ≤1 LSB
        // deviation — see its docs) instead of 3 scalar `powf`s.
        let v00 = srgb_byte_to_linear(src[i00 + c]);
        let v10 = srgb_byte_to_linear(src[i10 + c]);
        let v01 = srgb_byte_to_linear(src[i01 + c]);
        let v11 = srgb_byte_to_linear(src[i11 + c]);
        let top = v00 * (1.0 - fx) + v10 * fx;
        let bot = v01 * (1.0 - fx) + v11 * fx;
        // No `.clamp(0.0, 1.0)`: the weights are nonnegative and sum to 1 in
        // exact arithmetic over LUT values in [0, 1], and every partial
        // product/sum of nonnegatives stays nonnegative in IEEE-754, so the
        // interpolated value is already in [+0.0, ~1.0]; the clamp is a
        // proven no-op (upper overshoot is bounded by ~2ulp, far below the
        // +1 LSB rounding boundary; `as u8` saturates identically anyway).
        out[c] = (linear_to_srgb_lut(top * (1.0 - fy) + bot * fy) * 255.0 + 0.5) as u8;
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

/// Bilinear sample with zero-pad BEYOND the source rect: sample points outside
/// `[0, src_w) × [0, src_h)` resolve to transparent (0,0,0,0); points inside
/// use the standard edge-clamped bilinear (identical to `sample_bilinear`).
/// Used by the block-transform composite where the source is the UNCLAMPED
/// content box — the rotation-expanded output samples beyond the content box
/// in its AABB corners, and edge-repeat there would smear opaque pixels into
/// empty regions ("glued/deformed box" artifact).
pub(crate) fn sample_bilinear_zero_pad(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    sx: f64,
    sy: f64,
) -> (u8, u8, u8, u8) {
    // Texel-center space: the sample point covers [0, src_w) × [0, src_h).
    if sx < 0.0 || sy < 0.0 || sx >= src_w as f64 || sy >= src_h as f64 {
        return (0, 0, 0, 0);
    }
    sample_bilinear(src, src_w, src_h, sx, sy)
}
