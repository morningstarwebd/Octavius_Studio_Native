/**
 * Pure interpolation primitives — VALUES, not progress and not lifecycle.
 *
 * Color and discrete (boolean/enum) semantics mirror the keyframe engine's
 * domain rules. This module does not replace the keyframe engine; A3 will add
 * an adapter that routes its segment math through these primitives.
 */

export function clamp01(v: number): number {
  if (!Number.isFinite(v)) return 0;
  return v < 0 ? 0 : v > 1 ? 1 : v;
}

/** Linear interpolation of two numbers at eased progress t. */
export function lerp(a: number, b: number, t: number): number {
  return a + (b - a) * t;
}

export type KeyValue = number | string | boolean;

const HEX_COLOR = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i;

/** Booleans and non-color strings are discrete domains — they never interpolate. */
export function isDiscrete(value: KeyValue): boolean {
  return typeof value === "boolean" || (typeof value === "string" && !HEX_COLOR.test(value));
}

function parseHex(value: string): [number, number, number] | null {
  if (!HEX_COLOR.test(value)) return null;
  let hex = value.slice(1);
  if (hex.length === 3) hex = hex[0] + hex[0] + hex[1] + hex[1] + hex[2] + hex[2];
  const r = parseInt(hex.slice(0, 2), 16);
  const g = parseInt(hex.slice(2, 4), 16);
  const b = parseInt(hex.slice(4, 6), 16);
  if ([r, g, b].some((c) => Number.isNaN(c))) return null;
  return [r, g, b];
}

function toHexChannel(v: number): string {
  const clamped = Math.max(0, Math.min(255, Math.round(v)));
  return clamped.toString(16).padStart(2, "0");
}

/** Per-RGB-channel color interpolation, matching keyframe-engine semantics. */
export function lerpHexColor(a: string, b: string, t: number): string {
  const ca = parseHex(a);
  const cb = parseHex(b);
  if (!ca || !cb) return a;
  const k = clamp01(t);
  return `#${toHexChannel(lerp(ca[0], cb[0], k))}${toHexChannel(lerp(ca[1], cb[1], k))}${toHexChannel(lerp(ca[2], cb[2], k))}`;
}

/**
 * Interpolate two keyframe values at eased progress t.
 * Discrete domains and type mismatches HOLD at the left value.
 */
export function interpolateValue(a: KeyValue, b: KeyValue, easedT: number): KeyValue {
  if (isDiscrete(a) || isDiscrete(b) || typeof a !== typeof b) return a;
  if (typeof a === "number" && typeof b === "number") return lerp(a, b, easedT);
  if (typeof a === "string" && typeof b === "string") return lerpHexColor(a, b, easedT);
  return a;
}
