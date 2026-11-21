/**
 * Shared timeline geometry helpers.
 *
 * Time conversions themselves stay in `engine/time-scale.ts` (the canonical
 * owner). This module holds the small pure helpers that were duplicated
 * between the timeline ruler, the keyframe ruler and the render bar.
 */

/** Full nice-interval ladder. Every value ×100 is an integer for exact modulo. */
export const NICE_INTERVALS_SECONDS: readonly number[] = [
  0.01, 0.02, 0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 15, 30, 60,
];

/** Coarser ladder used by the keyframe strip ruler. */
export const KEYFRAME_INTERVALS_SECONDS: readonly number[] = [
  0.25, 0.5, 1, 2, 5, 10, 15, 30, 60,
];

/** Smallest ladder step whose pixel width reaches `minPx`. */
export function pickNiceInterval(
  pixelsPerSecond: number,
  minPx: number,
  ladder: readonly number[] = NICE_INTERVALS_SECONDS,
): number {
  for (const interval of ladder) {
    if (interval * pixelsPerSecond >= minPx) return interval;
  }
  return ladder[ladder.length - 1];
}

/** Frame → canvas X including scroll offset (preview render bar contract). */
export function frameToPxWithScroll(
  frame: number,
  fps: number,
  pixelsPerMs: number,
  scrollLeft: number,
): number {
  return (frame / fps) * 1000 * pixelsPerMs - scrollLeft;
}

export { roundPx2 } from "./numeric";
