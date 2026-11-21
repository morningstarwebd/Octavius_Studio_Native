/**
 * Shared numeric primitives.
 *
 * Extracted verbatim from `components/ui/numeric-field.tsx` so that every
 * numeric control in the app uses the same rounding, clamping and precision
 * rules. Pure module — no React, no aliases, safe to import from tests.
 */

/** Clamp `v` into [min, max]. Infinite bounds are allowed. */
export function clamp(v: number, min = -Infinity, max = Infinity): number {
  return Math.min(max, Math.max(min, v));
}

/** Number of decimal places implied by a step value (max 4). */
export function precisionFromStep(step: number): number {
  const s = String(step);
  const dot = s.indexOf(".");
  return dot === -1 ? 0 : Math.min(4, s.length - dot - 1);
}

/**
 * Format a number for display: non-finite values become "0"; integer
 * precision rounds; otherwise trailing zeroes are trimmed.
 */
export function formatNumber(
  value: number,
  digits: number,
  min = -Infinity,
  max = Infinity,
): string {
  if (!Number.isFinite(value)) return "0";
  const rounded = clamp(value, min, max);
  return digits === 0
    ? String(Math.round(rounded))
    : rounded.toFixed(digits).replace(/\.?0+$/, "");
}

/** Two-decimal pixel quantization used by timeline geometry. */
export function roundPx2(v: number): number {
  return Math.round(v * 100) / 100;
}

/** Keyframe hit tolerance in milliseconds, derived from the project frame rate. */
export function kfEpsilon(fps: number): number {
  return Math.max(8, 1000 / Math.max(1, fps) / 2);
}
