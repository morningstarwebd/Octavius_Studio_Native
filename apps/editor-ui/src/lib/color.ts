/**
 * Shared color primitives.
 *
 * Extracted verbatim from `features/editor/panels/hsl-eyedropper-context.tsx`
 * so the eyedropper, the scope renderers and the grading UI can share one
 * implementation. Pure module — no React, no aliases, safe to import from
 * tests. Values are sRGB floats in the 0..1 range unless stated otherwise.
 */

export interface HSL {
  h: number; // degrees 0..360
  s: number; // percent 0..100
  l: number; // percent 0..100
}

export interface Range {
  min: number;
  max: number;
}

/** Rec.709 luminance of an sRGB color. */
export function luma709(r: number, g: number, b: number): number {
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** Convert sRGB (0..1) to HSL (degrees / percent / percent). */
export function rgbToHSL(r: number, g: number, b: number): HSL {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return { h: 0, s: 0, l: l * 100 };
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6;
  else if (max === g) h = ((b - r) / d + 2) / 6;
  else h = ((r - g) / d + 4) / 6;
  return { h: h * 360, s: s * 100, l: l * 100 };
}

/** Convert sRGB (0..1) to a lowercase hex string. */
export function rgbToHex(r: number, g: number, b: number): string {
  const to = (v: number) => {
    const n = Math.max(0, Math.min(255, Math.round(v * 255)));
    return n.toString(16).padStart(2, "0");
  };
  return `#${to(r)}${to(g)}${to(b)}`;
}

/** Accept either 0..1 or 0..255 samples and return 0..1 floats. */
export function normalizeRgbInput(r: number, g: number, b: number): [number, number, number] {
  const max = Math.max(r, g, b);
  const factor = max > 1.5 ? 255 : 1;
  return [r / factor, g / factor, b / factor];
}

/** Build a min/max range from a centre and spread, bounded to [min, max]. */
export function clampRange(lo: number, hi: number, min: number, max: number): Range {
  return { min: Math.max(min, Math.min(lo, hi)), max: Math.min(max, Math.max(lo, hi)) };
}
