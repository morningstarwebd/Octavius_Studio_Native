use super::*;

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
        (255, 0, 0, 255),
        "90Â°: top row samples red (F-02: +90 clockwise puts left/red on top, right/blue on bottom)"
    );
    assert_eq!(
        pixel_at(&canvas, 10, 5, 9),
        (0, 0, 255, 255),
        "90Â°: bottom row samples blue"
    );
}

// â”€â”€ Phase E: geometry-first verification â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€â”€
//
// E1 bounds / E2 anchor / E4 scale are verified pixel-level here against
// the TRANSFORM_CONTRACT.md Â§2.1 model (`pivot = anchor Ã— UNSCALED box`,
// scale/rotate about the pivot); E6 (raster clipping at the canvas edge)
// is verified in E2's edge-anchor case. The graph-side bounds contract
// (clamping, scale-independence) is locked in the render-graph tests.

// ── F-02 regression suite: block-transform rotation direction ──────────
// Shared contract (y-down, x-right; CSS positive = clockwise):
//   forward  dest = pivot + R(+theta) * scale * (src - pivot_src)
//   sampling src  = pivot_src + R(-theta) * rel / |scale|   (GPU fs_transform,
//                   media CPU composite_clip, and parallel.rs all do this)
// composite_block_transform previously applied R(+theta) again while
// sampling, i.e. it painted the rotation mirrored (effective -theta).
// The quadrant source below is non-square (12x6) with four distinct
// quadrant colours so mirror errors cannot hide behind symmetry.
// Sample points sit at texel centres inside quadrant interiors.

fn f02_quadrant_source() -> Vec<u8> {
    // 12x6: TL red, TR green, BL blue, BR yellow.
    let mut src = vec![0u8; 12 * 6 * 4];
    for y in 0..6u32 {
        for x in 0..12u32 {
            let c: [u8; 4] = match (x < 6, y < 3) {
                (true, true) => [255, 0, 0, 255],
                (false, true) => [0, 255, 0, 255],
                (true, false) => [0, 0, 255, 255],
                (false, false) => [255, 255, 0, 255],
            };
            let i = ((y * 12 + x) * 4) as usize;
            src[i..i + 4].copy_from_slice(&c);
        }
    }
    src
}

fn f02_render_block(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    canvas_w: u32,
    canvas_h: u32,
    dst_x: f64,
    dst_y: f64,
    rotate: f64,
    anchor_x: f64,
    anchor_y: f64,
) -> Vec<u8> {
    let mut canvas = vec![0u8; (canvas_w * canvas_h * 4) as usize];
    composite_block_transform(
        &mut canvas,
        canvas_w,
        canvas_h,
        src,
        src_w,
        src_h,
        dst_x,
        dst_y,
        1.0,
        1.0,
        rotate,
        anchor_x,
        anchor_y,
        false,
        false,
        src_w as f64,
        src_h as f64,
    );
    canvas
}

#[test]
fn f02_rotate_0_quadrants_identity() {
    let src = f02_quadrant_source();
    let canvas = f02_render_block(&src, 12, 6, 40, 40, 20.0, 20.0, 0.0, 0.5, 0.5);
    assert_eq!(pixel_at(&canvas, 40, 22, 21), (255, 0, 0, 255), "0deg TL red");
    assert_eq!(pixel_at(&canvas, 40, 29, 21), (0, 255, 0, 255), "0deg TR green");
    assert_eq!(pixel_at(&canvas, 40, 22, 24), (0, 0, 255, 255), "0deg BL blue");
    assert_eq!(pixel_at(&canvas, 40, 29, 24), (255, 255, 0, 255), "0deg BR yellow");
}

#[test]
fn f02_rotate_plus90_quadrants_clockwise() {
    // R(+90) clockwise (y-down): TL->NE, TR->SE, BR->SW, BL->NW.
    // Dest quadrants: NW=BL blue, NE=TL red, SE=TR green, SW=BR yellow.
    // The pre-fix CPU path sampled with R(+theta) and painted the mirror
    // image of this (NW=green, NE=yellow, SE=blue, SW=red).
    let src = f02_quadrant_source();
    let canvas = f02_render_block(&src, 12, 6, 40, 40, 20.0, 20.0, 90.0, 0.5, 0.5);
    assert_eq!(pixel_at(&canvas, 40, 24, 19), (0, 0, 255, 255), "+90 NW blue (from BL)");
    assert_eq!(pixel_at(&canvas, 40, 27, 19), (255, 0, 0, 255), "+90 NE red (from TL)");
    assert_eq!(pixel_at(&canvas, 40, 27, 25), (0, 255, 0, 255), "+90 SE green (from TR)");
    assert_eq!(pixel_at(&canvas, 40, 24, 25), (255, 255, 0, 255), "+90 SW yellow (from BR)");
}

#[test]
fn f02_rotate_minus90_quadrants_counterclockwise() {
    // R(-90): TL->SW, TR->NW, BR->NE, BL->SE.
    let src = f02_quadrant_source();
    let canvas = f02_render_block(&src, 12, 6, 40, 40, 20.0, 20.0, -90.0, 0.5, 0.5);
    assert_eq!(pixel_at(&canvas, 40, 24, 19), (0, 255, 0, 255), "-90 NW green (from TR)");
    assert_eq!(pixel_at(&canvas, 40, 27, 19), (255, 255, 0, 255), "-90 NE yellow (from BR)");
    assert_eq!(pixel_at(&canvas, 40, 27, 25), (0, 0, 255, 255), "-90 SE blue (from BL)");
    assert_eq!(pixel_at(&canvas, 40, 24, 25), (255, 0, 0, 255), "-90 SW red (from TL)");
}

#[test]
fn f02_rotate_45_east_marker_moves_southeast() {
    // Non-right angle: an east-of-pivot marker under R(+45) (y-down
    // clockwise) must land SOUTHEAST of the pivot. The defective inverse
    // map placed it northeast (effective -45).
    let mut src = vec![0u8; 20 * 20 * 4];
    for y in 8..12u32 {
        for x in 16..20u32 {
            let i = ((y * 20 + x) * 4) as usize;
            src[i..i + 4].copy_from_slice(&[255, 0, 0, 255]);
        }
    }
    let canvas = f02_render_block(&src, 20, 20, 60, 60, 20.0, 20.0, 45.0, 0.5, 0.5);
    let (mut sx, mut sy, mut n) = (0f64, 0f64, 0f64);
    for y in 0..60u32 {
        for x in 0..60u32 {
            let (r, g, _b, a) = pixel_at(&canvas, 60, x, y);
            if a > 0 && r > 150 && (r as i32 - g as i32) > 50 {
                sx += x as f64;
                sy += y as f64;
                n += 1.0;
            }
        }
    }
    assert!(n >= 4.0, "east marker must paint red-dominant pixels, got {n}");
    let (cx, cy) = (sx / n, sy / n);
    // Pivot dest = dst + anchor*box = (30, 30).
    assert!(
        cx > 30.0 && cy > 30.0,
        "+45 east marker centroid must be southeast of pivot (30,30), got ({cx:.1},{cy:.1})"
    );
    let dist = ((cx - 30.0).powi(2) + (cy - 30.0).powi(2)).sqrt();
    assert!(
        (4.0..10.0).contains(&dist),
        "marker centroid distance from pivot should be ~5.7 (8px at 45deg), got {dist:.2}"
    );
}

#[test]
fn f02_anchor_corner_pivot_rotate90() {
    // Anchor (0,0): the pivot is the source top-left corner, fixed at dst.
    // Under R(+90) the TL (red) quadrant near the pivot must appear
    // SOUTHWEST of the pivot in dest space (forward: (sx,sy)->(-sy,sx)
    // relative to pivot), and dest space EAST of the pivot is outside the
    // rotated content (transparent).
    let src = f02_quadrant_source();
    let canvas = f02_render_block(&src, 12, 6, 40, 40, 20.0, 20.0, 90.0, 0.0, 0.0);
    assert_eq!(
        pixel_at(&canvas, 40, 19, 21),
        (255, 0, 0, 255),
        "corner anchor +90: TL red lands southwest of pivot"
    );
    assert_eq!(
        pixel_at(&canvas, 40, 21, 21),
        (0, 0, 0, 0),
        "corner anchor +90: east of pivot is outside rotated content"
    );
}

// ── F-03 regression: Normal blending colour space ──────────────────────
// Contract (GPU fs_composite, gpu/shaders/composite.rs:157-185; pinned by
// gpu executor_test compositing.rs "50% white over blue" ~= 188):
// ALL blend modes composite in LINEAR light. Textures are Rgba8UnormSrgb,
// so sampling auto-decodes to linear and writes re-encode. The CPU
// composite_blend previously special-cased Normal in gamma space, so a
// 50% red over blue gave (128,0,128) on CPU vs (~188,0,~188) on GPU.
// Linear reference (Python): srgb_to_linear(1)=1; over(...)=0.5 linear;
// linear_to_srgb(0.5)=0.73536 -> byte 188.

#[test]
fn f03_normal_blend_red_over_blue_is_linear() {
    let (r, g, b, a) = composite_blend(
        0.0, 0.0, 1.0, 1.0, // dst blue opaque (encoded)
        1.0, 0.0, 0.0, 0.5, // src red alpha 0.5 (encoded)
        BlendMode::Normal,
        0.0,
    );
    assert!((r - 0.7354).abs() < 0.002, "R linear-over encoded: got {r}");
    assert!(g.abs() < 0.002, "G: got {g}");
    assert!((b - 0.7354).abs() < 0.002, "B linear-over encoded: got {b}");
    assert!((a - 1.0).abs() < 1e-9, "A: got {a}");
}

#[test]
fn f03_normal_blend_white_over_blue_matches_gpu_test() {
    // CPU twin of the GPU executor test expectation (~188,~188,255).
    let (r, g, b, a) = composite_blend(
        0.0, 0.0, 1.0, 1.0,
        1.0, 1.0, 1.0, 0.5,
        BlendMode::Normal,
        0.0,
    );
    assert!((r - 0.7354).abs() < 0.002, "R: got {r}");
    assert!((g - 0.7354).abs() < 0.002, "G: got {g}");
    assert!((b - 1.0).abs() < 0.002, "B: got {b}");
    assert!((a - 1.0).abs() < 1e-9, "A: got {a}");
}

#[test]
fn f03_normal_blend_opaque_and_transparent_identities() {
    // Opaque source wins exactly (both spaces agree at alpha=1).
    let (r, g, b, _a) = composite_blend(
        0.2, 0.4, 0.6, 1.0,
        0.9, 0.1, 0.3, 1.0,
        BlendMode::Normal,
        0.0,
    );
    assert!((r - 0.9).abs() < 0.002 && (g - 0.1).abs() < 0.002 && (b - 0.3).abs() < 0.002,
        "opaque src must win: got ({r},{g},{b})");
    // Transparent source leaves dst untouched.
    let (r, g, b, a) = composite_blend(
        0.2, 0.4, 0.6, 0.8,
        0.9, 0.1, 0.3, 0.0,
        BlendMode::Normal,
        0.0,
    );
    assert!((r - 0.2).abs() < 0.002 && (g - 0.4).abs() < 0.002 && (b - 0.6).abs() < 0.002 && (a - 0.8).abs() < 1e-9,
        "transparent src must keep dst: got ({r},{g},{b},{a})");
    // Semi-transparent over semi-transparent (reference computed in linear):
    // dst blue a=0.5, src red a=0.5 -> out_a=0.75,
    // lin_r=(1*0.5)/0.75=0.667 -> enc 0.836; lin_b=(1*0.5*0.5)/0.75=0.333 -> enc 0.612.
    let (r, g, b, a) = composite_blend(
        0.0, 0.0, 1.0, 0.5,
        1.0, 0.0, 0.0, 0.5,
        BlendMode::Normal,
        0.0,
    );
    assert!((a - 0.75).abs() < 1e-9, "out_a: got {a}");
    assert!((r - 0.836).abs() < 0.003, "R semi/semi: got {r}");
    assert!(g.abs() < 0.002, "G semi/semi: got {g}");
    assert!((b - 0.612).abs() < 0.003, "B semi/semi: got {b}");
}

#[test]
fn f03_composite_clip_semi_red_over_blue_pixel_is_linear() {
    // Pixel-level: media composite_clip (Normal) of a 50%-opacity opaque
    // red source over an opaque blue canvas must paint ~(188,0,188),
    // matching the GPU composite shader — not gamma (128,0,128).
    let renderer = TimelineRenderer::new(16, 16);
    let src = solid_src(8, 8, [255, 0, 0, 255]);
    let mut canvas = vec![0u8; 16 * 16 * 4];
    for px in canvas.chunks_exact_mut(4) {
        px.copy_from_slice(&[0, 0, 255, 255]);
    }
    let mut clip = video_clip_for_test(4.0, 4.0, 1.0, 0.0, 0.5, 0.5);
    clip.compositing.opacity = 0.5;
    renderer
        .composite_clip(
            &mut canvas,
            &src,
            8,
            8,
            &clip,
            0,
            false,
            &mut CompositeDetail::default(),
        )
        .unwrap();
    let (r, g, b, a) = pixel_at(&canvas, 16, 6, 6);
    assert!(
        (r as i16 - 188).abs() <= 3 && (b as i16 - 188).abs() <= 3 && g <= 3 && a == 255,
        "50% red over blue pixel must be ~(188,0,188,255), got ({r},{g},{b},{a})"
    );
}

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
