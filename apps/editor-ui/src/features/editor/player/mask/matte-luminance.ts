/**
 * Matte alpha → mask luminance, shared by the Canvas2D raster path and the
 * tests. The RGB channels are quantized luminance and alpha is opaque
 * (255) because an SVG `<mask>` reads luminance.
 *
 * The transform is the exact native fold (see `Mask::apply_mask_semantics`):
 *
 *   s        = matteAlpha === "inverted" ? 1 - C : C
 *   normal:  vis = 1 - (1 - s) * opacity
 *   invert:  vis = 1 - s * opacity
 *   subtract: L = 1 - vis   (the SVG layer paints the complement, then
 *                           multiplies into the accumulated result)
 *
 * Because every step is affine in C, applying it before the browser's
 * bilinear upscale is identical to the native sample-then-transform order.
 */

export interface MatteSemantics {
  /** `mask.matteAlpha` from the wire contract. */
  alpha: "coverage" | "inverted";
  /** Mask strength 0..1. */
  opacity: number;
  /** Mask's own inversion flag. */
  inverted: boolean;
  /** Combine mode is `subtract` (layer luminance is complemented). */
  subtract: boolean;
}

export function defaultMatteSemantics(): MatteSemantics {
  return { alpha: "coverage", opacity: 1, inverted: false, subtract: false };
}

export function matteCoverage(alphaByte: number, semantics: MatteSemantics): number {
  const c = Math.min(255, Math.max(0, alphaByte)) / 255;
  const s = semantics.alpha === "inverted" ? 1 - c : c;
  const p = Math.min(1, Math.max(0, semantics.opacity));
  const vis = semantics.inverted ? 1 - s * p : 1 - (1 - s) * p;
  const luminance = semantics.subtract ? 1 - vis : vis;
  return Math.min(1, Math.max(0, luminance));
}

/**
 * Expand a single-channel matte into RGBA where RGB = luminance and A = 255.
 */
export function matteLuminanceRgba(
  alpha: Uint8Array | Uint8ClampedArray,
  semantics: MatteSemantics,
): Uint8ClampedArray {
  const out = new Uint8ClampedArray(alpha.length * 4);
  for (let i = 0; i < alpha.length; i++) {
    const value = Math.round(matteCoverage(alpha[i], semantics) * 255);
    const o = i * 4;
    out[o] = value;
    out[o + 1] = value;
    out[o + 2] = value;
    out[o + 3] = 255;
  }
  return out;
}
