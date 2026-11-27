/**
 * connector/src/package/bake-helpers.ts
 *
 * Builds a pruned ExportSnapshot for a single BakeGroup.
 * Only clips/transitions that belong to the group survive; the
 * snapshot is trimmed to the bake window and, when alpha=true,
 * the background is forced to transparent so the renderer emits
 * RGBA with alpha preserved.
 *
 * This is the sole place where bake isolation happens — no second
 * renderer, just the same snapshot shape fed to the existing pipeline.
 */

import type { ExportSnapshot } from "../types/snapshot.js";
import type { BakeGroup } from "../types/transfer-plan.js";

export interface PrunedSnapshot extends ExportSnapshot {
  /** Original snapshot id for traceability */
  prunedFrom: string;
  bakeGroupId: string;
}

export function buildPrunedSnapshot(
  snapshot: ExportSnapshot,
  group: BakeGroup,
): PrunedSnapshot {
  const clipIds = new Set(group.clipIds);
  const transitionIds = new Set(group.transitionIds);

  // Filter clips — keep only those in the bake group
  const prunedClips = snapshot.clips.filter((c) => clipIds.has(c.id));

  // Filter tracks — keep only tracks that contain kept clips, with clipIds pruned
  const prunedTracks = snapshot.tracks
    .map((t) => ({
      ...t,
      clipIds: t.clipIds.filter((id) => clipIds.has(id)),
    }))
    .filter((t) => t.clipIds.length > 0);

  // Filter transitions — only those in the group
  const prunedTransitions = snapshot.transitions.filter((t) => transitionIds.has(t.id));

  // Window with handles: expand by handles on each side, clamped to 0..duration
  const fps = snapshot.fps || 30;
  const handleMs = (group.handles / fps) * 1000;
  const windowFrom = Math.max(0, group.windowMs[0] - handleMs);
  const windowTo = Math.min(snapshot.durationMs, group.windowMs[1] + handleMs);
  const windowDurationMs = Math.max(1, windowTo - windowFrom);
  const totalFrames = Math.round((windowDurationMs / 1000) * fps);

  // Background: transparent when alpha, else keep original
  const background = group.alpha
    ? { type: "color" as const, value: "transparent" }
    : snapshot.background;

  // For the pruned snapshot, rebase display times so 0 == windowFrom.
  // Trim stays absolute (source offsets), display is rebased.
  const rebasedClips = prunedClips.map((c) => ({
    ...c,
    display: {
      from: c.display.from - windowFrom,
      to: c.display.to - windowFrom,
    },
  }));

  // Keyframes: keep only kept clips and copy their bags VERBATIM (A-04/ADR D-001).
  // Rebasing display.from already shifts the clip-local domain; subtracting
  // windowFrom again would make automation fire windowFrom ms early.
  const prunedKeyframes: ExportSnapshot["keyframesByClip"] = {};
  for (const id of clipIds) {
    if (snapshot.keyframesByClip[id]) {
      prunedKeyframes[id] = snapshot.keyframesByClip[id];
    }
  }

  return {
    ...snapshot,
    id: `${snapshot.id}__bake_${group.id}`,
    name: `${snapshot.name} [${group.id}]`,
    durationMs: windowDurationMs,
    startFrame: 0,
    endFrame: totalFrames,
    totalFrames,
    background,
    tracks: prunedTracks,
    clips: rebasedClips,
    transitions: prunedTransitions,
    keyframesByClip: prunedKeyframes,
    prunedFrom: snapshot.id,
    bakeGroupId: group.id,
  } as PrunedSnapshot;
}

/**
 * Validate that a bake group does not accidentally flatten underlying media.
 * Returns a warning if the group contains a FULL_COMPOSITE_BAKE that
 * includes clips that could have stayed native. Callers can surface
 * this to the manifest warnings.
 */
export function validateBakeIsolation(
  snapshot: ExportSnapshot,
  group: BakeGroup,
): string | null {
  if (group.bakeType !== "FULL_COMPOSITE_BAKE") return null;
  // If the group contains >1 clip that are not overlapping in time,
  // it may be over-flattening. This is a soft warning, not an error.
  if (group.clipIds.length > 1) {
    const clips = snapshot.clips.filter((c) => group.clipIds.includes(c.id));
    clips.sort((a, b) => a.display.from - b.display.from);
    for (let i = 1; i < clips.length; i++) {
      if (clips[i].display.from >= clips[i - 1].display.to) {
        return `FULL_COMPOSITE_BAKE ${group.id} contains non-overlapping clips ${clips[i - 1].id} and ${clips[i].id} — consider splitting`;
      }
    }
  }
  return null;
}
