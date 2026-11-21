/**
 * Pure time conversions — ms, frames and normalized progress.
 *
 * Frame math is exact: integer frames via Math.floor, rational fps preserved.
 * No easing, no scheduling, no playback authority.
 */

import { clamp01 } from "./interpolate";

export const DEFAULT_FPS = 30;

function safeFps(fps: number): number {
  return fps > 0 && Number.isFinite(fps) ? fps : DEFAULT_FPS;
}

/** Milliseconds → integer frame at the given sequence frame rate. */
export function msToFrame(ms: number, fps: number): number {
  return Math.floor((ms / 1000) * safeFps(fps));
}

/** Integer frame → milliseconds (may be fractional for non-integer fps). */
export function frameToMs(frame: number, fps: number): number {
  return (frame / safeFps(fps)) * 1000;
}

/** Normalized progress of `ms` inside [fromMs, toMs], clamped to [0,1]. */
export function progressAt(ms: number, fromMs: number, toMs: number): number {
  if (!Number.isFinite(ms)) return 0;
  if (!(toMs > fromMs)) return ms >= toMs ? 1 : 0;
  return clamp01((ms - fromMs) / (toMs - fromMs));
}
