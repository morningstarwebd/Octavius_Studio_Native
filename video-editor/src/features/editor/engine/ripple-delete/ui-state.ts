/**
 * ripple-delete/ui-state.ts — playhead, selection, marker calculations (pure)
 */

import type { Project } from "../engine-core";
import type { NormalizedInterval } from "./intervals";
import { displacementAt, findContainingInterval } from "./intervals";

export function computePlayheadTo(
  playheadTime: number,
  intervals: NormalizedInterval[]
): number {
  if (intervals.length === 0) return playheadTime;
  const inside = findContainingInterval(playheadTime, intervals);
  if (inside) {
    // Inside deletion: move to start of deleted region after ripple
    const dispBefore = displacementAt(inside.from, intervals);
    return Math.max(0, inside.from - dispBefore);
  }
  const disp = displacementAt(playheadTime, intervals);
  return Math.max(0, playheadTime - disp);
}

export function computeSelectionTo(
  selection: string[],
  deletes: Set<string>,
  splitNewIdsByOriginal: Map<string, string[]>,
  state: Project
): string[] {
  if (!selection || selection.length === 0) return [];
  const result: string[] = [];
  for (const id of selection) {
    if (deletes.has(id)) {
      // If this clip was split, select its new pieces; otherwise clear
      const newIds = splitNewIdsByOriginal.get(id);
      if (newIds && newIds.length > 0) {
        result.push(...newIds);
      }
      // else deleted -> not selected
    } else {
      // Clip survived (trimmed or moved or untouched) — keep if still exists
      if (state.clips[id]) {
        // Check if it was deleted via linked cascade? deletes already covers
        result.push(id);
      } else {
        // Might be a deleted linked companion not in deletes but removed
        // Don't re-add
      }
    }
  }
  // Filter to only ids that will exist after apply (deletes removed, creates added)
  // The caller should further filter against new state; we return the intended selection.
  return result;
}

export type MarkerDelta = {
  markerId: string;
  newTimeMs: number;
  newEndTimeMs?: number;
};

export function computeMarkerDeltas(
  markers: { id: string; timeMs: number; endTimeMs?: number }[],
  intervals: NormalizedInterval[]
): MarkerDelta[] {
  const deltas: MarkerDelta[] = [];
  for (const m of markers) {
    const inside = findContainingInterval(m.timeMs, intervals);
    let newTime: number;
    if (inside) {
      const dispBefore = displacementAt(inside.from, intervals);
      newTime = Math.max(0, inside.from - dispBefore);
    } else {
      newTime = Math.max(0, m.timeMs - displacementAt(m.timeMs, intervals));
    }
    let newEnd: number | undefined;
    if (m.endTimeMs != null) {
      const insideEnd = findContainingInterval(m.endTimeMs, intervals);
      if (insideEnd) {
        const d = displacementAt(insideEnd.from, intervals);
        newEnd = Math.max(newTime, insideEnd.from - d);
      } else {
        newEnd = Math.max(newTime, m.endTimeMs - displacementAt(m.endTimeMs, intervals));
      }
      // If marker is a range and start==end after, keep minimal
      if (newEnd <= newTime) newEnd = undefined;
    }
    if (newTime !== m.timeMs || newEnd !== m.endTimeMs) {
      deltas.push({ markerId: m.id, newTimeMs: newTime, newEndTimeMs: newEnd });
    }
  }
  return deltas;
}
