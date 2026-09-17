/**
 * ripple-delete/scope.ts — track scope resolution
 *
 * Default: all-unlocked (every track where !locked).
 * Linked-sync: when preserveLinkedSync=true, linked companions on otherwise-
 * excluded tracks are implicitly included unless their track is locked.
 * Protection (locked) is an absolute mutation constraint.
 */

import type { Project } from "../engine-core";

// Local duplicate to avoid runtime circular import with engine-core
function getLinkedClipIds(state: { clips: Record<string, { linkGroupId?: string; id: string }> }, clipId: string): string[] {
  const clip = (state.clips as Record<string, { linkGroupId?: string; id: string }>)[clipId];
  if (!clip || !clip.linkGroupId) return [clipId];
  const groupId = clip.linkGroupId;
  return Object.values(state.clips)
    .filter((c) => (c as { linkGroupId?: string }).linkGroupId === groupId)
    .map((c) => (c as { id: string }).id);
}

export type RippleScope =
  | { mode: "all-unlocked" }
  | { mode: "selected-tracks"; trackIds: string[] };

export type ScopeResolution = {
  explicitTrackIds: string[];
  implicitLinkedTrackIds: string[];
  blockedTrackIds: string[];
  effectiveTrackIds: string[];
  /** Human-readable warnings for UI */
  warnings: string[];
};

export function resolveScope(
  state: Project,
  scope: RippleScope,
  preserveLinkedSync: boolean
): ScopeResolution {
  const allTracks = Object.values(state.tracks ?? {});
  const warnings: string[] = [];

  let explicitTrackIds: string[] = [];
  const blockedTrackIds: string[] = [];

  if (scope.mode === "all-unlocked") {
    for (const t of allTracks) {
      if (!t) continue;
      if (t.locked) {
        blockedTrackIds.push(t.id);
      } else {
        explicitTrackIds.push(t.id);
      }
    }
  } else {
    // selected-tracks
    const requested = new Set(scope.trackIds ?? []);
    for (const tid of requested) {
      const t = (state.tracks as Record<string, typeof allTracks[number]>)[tid];
      if (!t) {
        warnings.push(`Track ${tid} not found — ignored.`);
        continue;
      }
      if (t.locked) {
        blockedTrackIds.push(t.id);
        warnings.push(`Track ${t.name} is locked and will not be modified.`);
      } else {
        explicitTrackIds.push(t.id);
      }
    }
  }

  const explicitSet = new Set(explicitTrackIds);
  const implicitLinkedTrackIds: string[] = [];

  if (preserveLinkedSync) {
    const implicitSet = new Set<string>();
    // For each clip on explicit tracks that is linked, pull its companions
    for (const tid of explicitTrackIds) {
      const track = state.tracks[tid];
      if (!track) continue;
      for (const cid of track.clipIds ?? []) {
        const clip = state.clips[cid];
        if (!clip?.linkGroupId) continue;
        const linkedIds = getLinkedClipIds(state, cid);
        for (const lid of linkedIds) {
          if (lid === cid) continue;
          const linkedClip = state.clips[lid];
          if (!linkedClip) continue;
          const linkedTrackId = linkedClip.trackId;
          if (explicitSet.has(linkedTrackId)) continue;
          if (implicitSet.has(linkedTrackId)) continue;
          const linkedTrack = state.tracks[linkedTrackId];
          if (!linkedTrack) continue;
          if (linkedTrack.locked) {
            if (!blockedTrackIds.includes(linkedTrackId)) {
              blockedTrackIds.push(linkedTrackId);
              warnings.push(
                `Linked track ${linkedTrack.name} is locked and cannot follow ripple — linked sync will be broken for clips on ${linkedTrack.name}.`
              );
            }
            continue;
          }
          implicitSet.add(linkedTrackId);
        }
      }
    }
    implicitLinkedTrackIds.push(...implicitSet);
    if (implicitLinkedTrackIds.length > 0) {
      const names = implicitLinkedTrackIds
        .map((id) => state.tracks[id]?.name ?? id)
        .join(", ");
      warnings.push(`Linked tracks ${names} will also be modified to preserve A/V sync.`);
    }
  }

  const effectiveTrackIds = [...explicitTrackIds, ...implicitLinkedTrackIds];

  return {
    explicitTrackIds,
    implicitLinkedTrackIds,
    blockedTrackIds,
    effectiveTrackIds,
    warnings,
  };
}
