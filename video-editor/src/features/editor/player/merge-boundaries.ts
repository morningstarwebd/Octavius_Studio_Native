// merge-boundaries.ts
//
// Published by composition.tsx and read by use-media-pacing.ts.
//
// The renderer (composition.tsx buildMergedRenderClips) collapses two adjacent
// same-source video clips (e.g. one clip split into two pieces) into ONE
// continuous render segment keyed by the FIRST half's id. There is then no real
// media seam at the split: the source time is continuous across the original
// cut, so no element swap / remount happens.
//
// The seam-hold (use-media-pacing.ts) otherwise reads the RAW engine clips and
// sees A->B as a genuine boundary. It then (a) engages a hold and probes the
// non-existent `.video-${B.id}` element -> realElementExists:false ->
// failOpen oscillation / stall on replay, and (b) spuriously pauses+resumes a
// clip that is actually continuous -> jump / flash / overlap / prev-next frame
// at the split.
//
// Publishing the set of clip ids that are the SECOND half of such a merge lets
// the seam-hold skip those phantom boundaries.
//
// NOTE: a module-level singleton is acceptable for this fix; a future
// CompositionContext / engine-derived selector would be the production-grade
// replacement, but it is not required to prove (and fix) the hypothesis.

export const mergedInternalBoundaryIds = new Set<string>();

export function setMergedInternalBoundaryIds(ids: Iterable<string>): void {
  mergedInternalBoundaryIds.clear();
  for (const id of ids) mergedInternalBoundaryIds.add(id);
}
