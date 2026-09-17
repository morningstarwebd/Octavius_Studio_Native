// player/live-playhead.ts
//
// Frame-accurate playhead channel (Phase 2 — store-decoupling refactor).
//
// Before: every live/cached playback frame dispatched SET_PLAYHEAD into the
// engine store, waking the ~10 playhead-dependent UI subscribers
// (timeline ruler, playhead handle, timecode, clip-at-playhead, etc.) ~30x/sec.
// That synchronous cascade (reducer + listeners) measured 7–17ms/frame in the
// FRAME SKIP telemetry — the dominant steady-state stutter source.
//
// After: the live playback drivers write the frame-accurate value into
// `livePlayheadRef` on EVERY frame (so the Remotion-rendered compositor stays
// smooth at 30–60fps, reading it via useLivePlayheadMs), but only push the
// value into the global store at ~10Hz. The store write is what wakes the UI
// subscribers; 10Hz is plenty for a scrubber / timecode and cuts the cascade
// cost by ~3x. Critical handoff positions (segment boundaries, mark-out loops,
// seeks, pause) use { force: true } to land in the store immediately.

import { engineStore } from "../engine/engine-core";
import { setPlayhead } from "../engine/commands";

export const livePlayheadRef: { current: number } = { current: 0 };

const STORE_INTERVAL_MS = 100;
let lastStoreWrite = 0;
let lastStoredMs = NaN;

// Shared gate so the live (handleFrameUpdate) and player.tsx rAF sync loops
// together produce at most one store write per STORE_INTERVAL_MS — not one
// each.
function dispatchStoreThrottled(ms: number, force: boolean): void {
  const now = performance.now();
  if (force || !Number.isFinite(lastStoredMs) || now - lastStoreWrite >= STORE_INTERVAL_MS) {
    lastStoreWrite = now;
    lastStoredMs = ms;
    engineStore.dispatch(setPlayhead(ms), { skipHistory: true });
  }
}

// Frame-accurate path: writes the compositor ref every frame so the
// Remotion-rendered tree stays smooth, and pushes to the store (throttled).
// This is the media-authoritative writer during live playback (Option 1).
export function pushLivePlayhead(ms: number, opts?: { force?: boolean }): void {
  livePlayheadRef.current = ms;
  dispatchStoreThrottled(ms, opts?.force ?? false);
}

// Store-only path for the player.tsx rAF sync loop. It mirrors the live frame
// clock into the store for UI subscribers but MUST NOT touch livePlayheadRef
// (that is media-authoritative) — writing the frame clock there would re-introduce
// the playhead-races-ahead-of-decode bug.
export function pushPlayheadStore(ms: number, opts?: { force?: boolean }): void {
  dispatchStoreThrottled(ms, opts?.force ?? false);
}

export function flushLivePlayhead(): void {
  pushLivePlayhead(livePlayheadRef.current, { force: true });
}
