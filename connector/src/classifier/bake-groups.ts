/**
 * connector/src/classifier/bake-groups.ts
 *
 * Overlap-merge bake decisions into BakeGroups.
 */

import type { BakeGroup, BakeType } from "../types/transfer-plan.js";

export interface BakeCandidate {
  id: string;
  kind: "clip" | "transition";
  bakeType: BakeType;
  windowMs: [number, number];
  reasons: string[];
  alpha: boolean;
}

function windowsOverlap(a: [number, number], b: [number, number]): boolean {
  return a[0] < b[1] && b[0] < a[1];
}

function mergeWindow(a: [number, number], b: [number, number]): [number, number] {
  return [Math.min(a[0], b[0]), Math.max(a[1], b[1])];
}

export function buildBakeGroups(candidates: BakeCandidate[], defaultHandles: number): BakeGroup[] {
  if (candidates.length === 0) return [];

  // Sort by window start.
  const sorted = [...candidates].sort((x, y) => x.windowMs[0] - y.windowMs[0]);

  // Merge overlapping windows into groups.
  type GroupAcc = {
    clipIds: string[];
    transitionIds: string[];
    windowMs: [number, number];
    reasons: Set<string>;
    bakeTypes: Set<BakeType>;
    alpha: boolean;
  };

  const accs: GroupAcc[] = [];

  for (const c of sorted) {
    let merged = false;
    for (const acc of accs) {
      if (windowsOverlap(acc.windowMs, c.windowMs)) {
        acc.windowMs = mergeWindow(acc.windowMs, c.windowMs);
        if (c.kind === "clip") acc.clipIds.push(c.id);
        else acc.transitionIds.push(c.id);
        for (const r of c.reasons) acc.reasons.add(r);
        acc.bakeTypes.add(c.bakeType);
        acc.alpha = acc.alpha || c.alpha;
        merged = true;
        break;
      }
    }
    if (!merged) {
      accs.push({
        clipIds: c.kind === "clip" ? [c.id] : [],
        transitionIds: c.kind === "transition" ? [c.id] : [],
        windowMs: [...c.windowMs] as [number, number],
        reasons: new Set(c.reasons),
        bakeTypes: new Set([c.bakeType]),
        alpha: c.alpha,
      });
    }
  }

  // Second pass — if merging expanded windows it could create new overlaps;
  // iterate until stable (small N, brute force).
  let changed = true;
  while (changed) {
    changed = false;
    outer: for (let i = 0; i < accs.length; i++) {
      for (let j = i + 1; j < accs.length; j++) {
        if (windowsOverlap(accs[i].windowMs, accs[j].windowMs)) {
          accs[i].windowMs = mergeWindow(accs[i].windowMs, accs[j].windowMs);
          accs[i].clipIds.push(...accs[j].clipIds);
          accs[i].transitionIds.push(...accs[j].transitionIds);
          for (const r of accs[j].reasons) accs[i].reasons.add(r);
          for (const t of accs[j].bakeTypes) accs[i].bakeTypes.add(t);
          accs[i].alpha = accs[i].alpha || accs[j].alpha;
          accs.splice(j, 1);
          changed = true;
          break outer;
        }
      }
    }
  }

  // Decide group bake type: priority FULL_COMPOSITE > OVERLAY > TRANSITION > CLIP
  function resolveType(types: Set<BakeType>): BakeType {
    if (types.has("FULL_COMPOSITE_BAKE")) return "FULL_COMPOSITE_BAKE";
    if (types.has("OVERLAY_BAKE")) return "OVERLAY_BAKE";
    if (types.has("TRANSITION_BAKE")) return "TRANSITION_BAKE";
    return "CLIP_BAKE";
  }

  return accs.map((acc, idx) => ({
    id: `R-${String(idx + 1).padStart(3, "0")}`,
    bakeType: resolveType(acc.bakeTypes),
    clipIds: acc.clipIds,
    transitionIds: acc.transitionIds,
    windowMs: acc.windowMs,
    handles: defaultHandles,
    alpha: acc.alpha,
    reasons: [...acc.reasons],
  }));
}
