// player/live-playhead.ts
//
// Frame-accurate playhead channel (Phase 2 — store-decoupling refactor,
// extended in the preview-pipeline refactor for Phase 6).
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
//
// Phase 6 (preview-pipeline refactor): the native Rust clock publishes a
// monotonic-time anchor on play / pause / seek transitions, and the browser
// derives the visible playhead from that anchor on every rAF. The
// `livePlayheadRef.current` value is now derived from the anchor when one is
// available, falling back to the legacy discrete-tick value otherwise. This
// makes the playhead motion independent of Rust's clock tick cadence — see
// `native-playhead-anchor.ts` for the full derivation.

import { engineStore } from "../engine/engine-core";
import { setPlayhead } from "../engine/commands";
import { recordExecution } from "./native-execution-proof";
import { readNativePlayheadMs } from "./native-playhead-anchor";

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
	const force = opts?.force ?? false;
	// While the native Rust clock is the authority (W7.1), the web drivers' own
	// per-frame advances must not write the ref — otherwise two clocks race on
	// `livePlayheadRef` and the playhead jitters (I.1: one writer).
	//
	// A *forced* write still wins: `{ force: true }` is used for user intent
	// (scrub, seek, segment handoff) and for landing a final value, which is
	// never a clock tick.
	if (nativeDriving && !force) {
		// Fix 7 — the native clock owns the playhead and this web tick was
		// correctly suppressed. Recording it distinguishes "the native path is
		// driving" from "the native path is absent and the web clock is driving",
		// which look identical in the UI.
		recordExecution("live.playhead", "native", "web-tick-suppressed");
		return;
	}
	recordExecution(
		"live.playhead",
		nativeDriving ? "native" : "typescript",
		nativeDriving ? "forced-native-write" : "web-clock-writer",
	);
	livePlayheadRef.current = ms;
	dispatchStoreThrottled(ms, force);
}

// ── Native playhead authority (W7.1 / GATE 1.2) ─────────────────────────────
//
// The desktop shell runs the authoritative playback clock in Rust. While that
// clock is advancing, it — not the media element — owns `livePlayheadRef`.
// The latch is event-driven: it follows the transport's own `playing` flag, so
// there is no timer and no polling anywhere in this file.
//
// Default OFF, and only ever switched on from the native transport driver, so
// the web editor's behaviour is bit-identical (I.6).
let nativeDriving = false;

/** Switch playhead authority to (or away from) the native clock. */
export function setNativePlayheadAuthority(on: boolean): void {
	nativeDriving = on;
}

/** True while the native clock owns the playhead. */
export function hasNativePlayheadAuthority(): boolean {
	return nativeDriving;
}

/**
 * The native clock's writer. Deliberately bypasses the latch — this IS the
 * authority — and reuses the same throttled store path so the UI subscriber
 * cascade is unchanged from the web path.
 *
 * Phase 6: prefer the continuous anchor-based read when an anchor is
 * installed (`readNativePlayheadMs()`); fall back to the legacy discrete
 * value when the anchor has not been published yet (boot / web-only build).
 */
export function pushNativePlayhead(ms: number): void {
	recordExecution("live.playhead", "native", "native-clock-writer");
	const continuous = readNativePlayheadMs();
	livePlayheadRef.current = continuous ?? ms;
	dispatchStoreThrottled(continuous ?? ms, false);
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
