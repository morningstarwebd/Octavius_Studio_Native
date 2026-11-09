// Part 2 of the split module (mechanical; logic unchanged).
import type { DirtyRange } from "./part_01";


/**
 * Given a dirty range and existing segment boundaries, compute the
 * minimal sub-ranges that need re-rendering.
 *
 * For example, if a dirty range is [10s, 20s] and segments are at
 * [0-15s, 15-30s], the sub-ranges are [10-15s, 15-20s].
 */
export function computeSubRanges(
  dirtyRange: DirtyRange,
  segmentBoundaries: number[],
): Array<{ startMs: number; endMs: number }> {
  const subs: Array<{ startMs: number; endMs: number }> = [];
  const sorted = [...segmentBoundaries].sort((a, b) => a - b);

  // Find the first boundary >= dirtyRange.startMs.
  let start = dirtyRange.startMs;
  for (const b of sorted) {
    if (b <= start) continue;
    if (b >= dirtyRange.endMs) break;
    subs.push({ startMs: start, endMs: b });
    start = b;
  }
  // Final sub-range.
  if (start < dirtyRange.endMs) {
    subs.push({ startMs: start, endMs: dirtyRange.endMs });
  }

  return subs;
}
