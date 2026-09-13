/**
 * ripple-delete/intervals.ts — pure interval normalization
 *
 * All times are milliseconds (clip.display {from,to} convention).
 * Zero-length intervals are invalid.
 * Frame snapping uses the sequence fps when provided.
 */

export type Interval = { from: number; to: number };
export type NormalizedInterval = Interval;

export function normalizeIntervals(
  regions: Interval[],
  fps?: number
): NormalizedInterval[] {
  if (!regions || regions.length === 0) return [];

  // Filter invalid + normalize direction
  let valid: Interval[] = [];
  for (const r of regions) {
    if (typeof r.from !== "number" || typeof r.to !== "number") continue;
    if (!Number.isFinite(r.from) || !Number.isFinite(r.to)) continue;
    let from = r.from;
    let to = r.to;
    // Ensure from < to (swap if reversed)
    if (from > to) {
      const t = from;
      from = to;
      to = t;
    }
    if (from >= to) continue; // zero-length invalid
    valid.push({ from, to });
  }
  if (valid.length === 0) return [];

  // Frame snap if fps provided
  if (fps && fps > 0) {
    const frame = 1000 / fps;
    valid = valid.map((r) => {
      const snappedFrom = Math.round(r.from / frame) * frame;
      const snappedTo = Math.round(r.to / frame) * frame;
      // Ensure still valid after snap
      if (snappedFrom >= snappedTo) return null as unknown as Interval;
      return { from: snappedFrom, to: snappedTo };
    }).filter(Boolean) as Interval[];
    if (valid.length === 0) return [];
  }

  // Sort by from
  valid.sort((a, b) => a.from - b.from);

  // Merge overlapping or adjacent (touching) intervals
  const merged: Interval[] = [valid[0]];
  for (let i = 1; i < valid.length; i++) {
    const curr = valid[i];
    const last = merged[merged.length - 1];
    // Adjacent = touching at boundary should merge: curr.from <= last.to
    if (curr.from <= last.to) {
      last.to = Math.max(last.to, curr.to);
    } else {
      merged.push({ ...curr });
    }
  }

  return merged;
}

export function totalRemovedDuration(intervals: NormalizedInterval[]): number {
  let sum = 0;
  for (const r of intervals) sum += r.to - r.from;
  return sum;
}

/**
 * Cumulative removed duration strictly before position `pos`.
 * For a position `pos`, displacement = sum of interval durations where interval.to <= pos
 * (intervals completely before pos in original timeline).
 */
export function displacementAt(pos: number, intervals: NormalizedInterval[]): number {
  let disp = 0;
  for (const r of intervals) {
    if (r.to <= pos) disp += r.to - r.from;
    else break; // intervals sorted
  }
  return disp;
}

/**
 * Displacement for a marker/playhead that may lie inside a deletion region.
 * Returns { inside: true, interval } if pos is inside a region, else inside:false.
 */
export function findContainingInterval(pos: number, intervals: NormalizedInterval[]): NormalizedInterval | null {
  for (const r of intervals) {
    if (pos >= r.from && pos < r.to) return r;
    if (r.from > pos) break;
  }
  return null;
}

/**
 * For a clip [clipFrom, clipTo), compute retained segments after subtracting intervals.
 * Exact-boundary touching is NOT overlap (clip.to === interval.from is untouched).
 */
export function getRetainedSegments(
  clipFrom: number,
  clipTo: number,
  intervals: NormalizedInterval[]
): Interval[] {
  if (intervals.length === 0) return [{ from: clipFrom, to: clipTo }];
  const result: Interval[] = [];
  let cursor = clipFrom;
  for (const r of intervals) {
    if (r.to <= cursor) continue; // interval before cursor
    if (r.from >= clipTo) break; // past clip
    // Overlap: interval intersects [cursor, clipTo)
    if (cursor < r.from) {
      result.push({ from: cursor, to: Math.min(r.from, clipTo) });
    }
    cursor = Math.max(cursor, r.to);
    if (cursor >= clipTo) break;
  }
  if (cursor < clipTo) {
    result.push({ from: cursor, to: clipTo });
  }
  return result;
}
