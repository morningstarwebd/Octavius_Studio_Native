/**
 * Canonical clip-local time helpers (spec Phase 1).
 *
 * ALL keyframe creation must go through these — never Date.now().
 * Flow: player frame → timeline ms → clip-local ms.
 */

import { engineStore } from "./engine-core";

interface PlayerRefLike {
  getCurrentFrame?: () => number;
}

interface EngineTimeState {
  playerRef?: PlayerRefLike | null;
  rootSequenceId?: string | null;
  sequences?: Record<string, { fps?: number }> | null;
  clips?: Record<string, { display?: { from?: number; to?: number } }>;
}

/** Current timeline position in milliseconds, derived from the player frame. */
export function getTimelineTimeMs(): number {
  const state = engineStore.getState() as EngineTimeState;
  let frame = 0;
  try {
    frame = state.playerRef?.getCurrentFrame?.() ?? 0;
  } catch {
    frame = 0;
  }
  const rootSeq = state.sequences?.[state.rootSequenceId ?? ""] ?? undefined;
  const fps = rootSeq?.fps ?? 30;
  return (frame / fps) * 1000;
}

/**
 * Current CLIP-LOCAL time in milliseconds for a clip — the only valid
 * timestamp domain for keyframes. Returns 0 for unknown clips.
 */
export function getClipLocalTimeMs(clipId: string): number {
  const state = engineStore.getState() as EngineTimeState;
  const clip = state.clips?.[clipId];
  const clipStart = clip?.display?.from ?? 0;
  return Math.max(0, getTimelineTimeMs() - clipStart);
}
