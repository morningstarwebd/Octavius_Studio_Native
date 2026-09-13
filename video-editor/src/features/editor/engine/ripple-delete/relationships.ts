/**
 * ripple-delete/relationships.ts — linked A/V sync helpers
 *
 * Protection is an absolute mutation constraint.
 * Among unprotected content, linked sync determines implicit inclusion (handled in scope.ts).
 * Here we provide helpers for post-carve link-group re-creation for split clips.
 */

import type { Clip } from "../engine-core";

function nanoid(): string {
  if (typeof crypto !== "undefined" && (crypto as unknown as { randomUUID?: () => string }).randomUUID) {
    return (crypto as unknown as { randomUUID: () => string }).randomUUID!().replace(/-/g, "").slice(0, 21);
  }
  return `id_${Date.now()}_${Math.random().toString(36).slice(2, 9)}`;
}

/**
 * For split clips derived from linked originals, create new link groups per segment index.
 *
 * Example: V clip and A clip share linkGroupId = "g1", both split into 2 retained segments.
 * Result: segment 0 (V1 + A1) share new group `g1_0`, segment 1 (V2 + A2) share `g1_1`.
 *
 * Returns a map from newClipId -> newLinkGroupId (or undefined to unlink).
 */
export function reLinkSplitGroups(
  // Map from original clip id -> { originalLinkGroupId, segmentCount, newIds[] }
  originalToNew: Map<string, { linkGroupId: string | undefined; newIds: string[] }>,
  // All new clips by id (for lookup)
  _newClipsById: Map<string, Clip>
): Map<string, string | undefined> {
  const result = new Map<string, string | undefined>();

  // Group originals by their linkGroupId
  const groups = new Map<string, string[]>(); // linkGroupId -> originalIds[]
  const unlinked: string[] = [];
  for (const [origId, info] of originalToNew.entries()) {
    if (info.linkGroupId) {
      const arr = groups.get(info.linkGroupId) ?? [];
      arr.push(origId);
      groups.set(info.linkGroupId, arr);
    } else {
      unlinked.push(origId);
    }
  }

  // For unlinked originals, keep them unlinked (no new group)
  for (const origId of unlinked) {
    const info = originalToNew.get(origId)!;
    for (const nid of info.newIds) result.set(nid, undefined);
  }

  // For each linked group
  for (const [_groupId, origIds] of groups.entries()) {
    // Check if all members have same segment count and >1 (actual split)
    const counts = origIds.map((id) => originalToNew.get(id)!.newIds.length);
    const firstCount = counts[0];
    const allSame = counts.every((c) => c === firstCount);

    if (!allSame || firstCount <= 1) {
      // Not a uniform split — keep surviving pieces unlinked or preserve original group for single-segment trims
      // For single-segment trims (count==1), we don't create new clips via this path (they are updates, not splits), so this branch shouldn't be hit.
      // For mismatched splits, unlink to avoid invalid grouping
      for (const origId of origIds) {
        const info = originalToNew.get(origId)!;
        for (const nid of info.newIds) result.set(nid, undefined);
      }
      continue;
    }

    // Uniform split into N segments -> create N new groups, one per segment index
    for (let segIdx = 0; segIdx < firstCount; segIdx++) {
      const newGroupId = nanoid();
      for (const origId of origIds) {
        const nid = originalToNew.get(origId)!.newIds[segIdx];
        result.set(nid, newGroupId);
      }
    }
  }

  return result;
}
