//! Atomic-group compositing for a screen-recording layer.
//!
//! The preview wraps the wallpaper, the frame and the cursor in one element and
//! dims that element (`opacity` on `screen-recording-layer.tsx`'s
//! `AbsoluteFill`), so the three composite against each other *first* and the
//! result meets the canvas once. The CPU compositor paints them straight onto
//! the canvas, so the layer's alpha would otherwise apply to each separately and
//! a partially transparent recording would let the wallpaper bleed through the
//! footage.
//!
//! Recombine them here instead of restructuring the pixel loops: the canvas
//! before the clip is the backdrop, the canvas after it is the group painted at
//! full strength, and one source-over pass by the layer's own alpha restores the
//! preview's order for any overlap. Pixels the layer never touched read the same
//! in both copies, so they stay exactly as they were.

use crate::{composite_blend, BlendMode};

/// Blend `canvas` (the layer painted at full strength) over `underlay` (the
/// canvas before the layer) with `alpha`, the layer's own opacity.
pub(crate) fn blend_group(canvas: &mut [u8], underlay: &[u8], alpha: f64) {
    let alpha = alpha.clamp(0.0, 1.0);
    for (dst, base) in canvas.chunks_exact_mut(4).zip(underlay.chunks_exact(4)) {
        let group_a = f64::from(dst[3]) / 255.0 * alpha;
        if group_a <= 0.0 {
            // Nothing of the layer landed here: the backdrop is all that is left.
            dst.copy_from_slice(base);
            continue;
        }
        let (r, g, b, a) = composite_blend(
            f64::from(base[0]) / 255.0,
            f64::from(base[1]) / 255.0,
            f64::from(base[2]) / 255.0,
            f64::from(base[3]) / 255.0,
            f64::from(dst[0]) / 255.0,
            f64::from(dst[1]) / 255.0,
            f64::from(dst[2]) / 255.0,
            group_a,
            BlendMode::Normal,
            0.0,
        );
        dst[0] = (r.clamp(0.0, 1.0) * 255.0) as u8;
        dst[1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
        dst[2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
        dst[3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
    }
}
