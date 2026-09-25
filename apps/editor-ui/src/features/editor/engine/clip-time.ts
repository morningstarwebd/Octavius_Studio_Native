/**
 * Canonical clip-local time helpers (spec Phase 1).
 *
 * ALL keyframe creation must go through these — never Date.now().
 * Flow: engine playhead (mirrored from the native clock) → clip-local ms.
 */

import { engineStore } from "./engine-core";

interface EngineTimeState {
  rootSequenceId?: string | null;
  sequences?: Record<string, { fps?: number }> | null;
  clips?: Record<string, { display?: { from?: number; to?: number } }>;
  ui?: { playheadTime?: number } | null;
}

/**
 * Current timeline position in milliseconds.
 *
 * Phase 4: the Remotion player is unmounted, so the store playhead — mirrored
 * from the native clock, which is the sole time authority — is the only source.
 * The old `playerRef == null → 0` fallback froze keyframe timing at zero during
 * native playback; reading the playhead directly fixes that instead.
 */
export function getTimelineTimeMs(): number {
  const state = engineStore.getState() as EngineTimeState;
  return state.ui?.playheadTime ?? 0;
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
