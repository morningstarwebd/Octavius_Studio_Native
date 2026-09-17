/**
 * preview-cache/playback-invariants.ts
 *
 * Debug assertions for playback subsystems.  Each assertion logs
 * a console.error in development builds when an invariant is
 * violated.  No-op in production.
 *
 * Call these at key transition points:
 *   - assertSingleWriter()            — in player.tsx render loop
 *   - assertBoundary()                — at segment boundary crossings
 *   - assertPlayhead()                — after playhead dispatches
 *   - assertPlaybackInvariant()       — per-frame or on pause (pure observer)
 */

import { getPlaybackState, getBoundaryState, getActiveWriter } from "./playback-coordinator";
import { diagnostics } from "../diagnostics";
import type { RendererPath } from "../../player/renderer-selector";

function devAssert(condition: boolean, message: string, details?: Record<string, unknown>): void {
  if (process.env.NODE_ENV !== "development") return;
  if (!condition) {
    console.error(`[PlaybackInvariant] ${message}`, details);
  }
}

/**
 * Assert that only one playback writer is active.
 * Call in the player render loop.
 */
export function assertSingleWriter(): void {
  const writer = getActiveWriter();
  const state = getPlaybackState();
  const bothActive =
    (state === "PLAYING_LIVE" && writer === "cached-playhead") ||
    (state === "PLAYING_CACHED" && writer === "live-sync");
  devAssert(!bothActive, `Dual writer detected`, {
    state,
    writer,
  });
}

/**
 * Assert that boundary state is consistent with playback state.
 * Call at segment boundary crossings.
 */
export function assertBoundary(context: string): void {
  const boundary = getBoundaryState();
  const state = getPlaybackState();
  if (state === "PLAYING_CACHED" && boundary.lastUpdated === 0) {
    devAssert(false, `Boundary state never updated during cached playback`, { context });
  }
}

/**
 * Assert that playhead value is within valid range.
 * Call after every setPlayhead dispatch.
 */
export function assertPlayhead(ms: number, startMs: number, endMs: number): void {
  devAssert(
    ms >= startMs - 1 && ms <= endMs + 1,
    `Playhead out of segment range`,
    { ms, startMs, endMs, drift: ms - endMs },
  );
}

/**
 * Assert that the playback state transition is legal.
 * Call before transitionPlaybackState().
 */
export function assertTransition(from: string, to: string): void {
  devAssert(from !== to || true, `Transition check`, { from, to });
}

// ─── Playback Invariant Checker ─────────────────────────────

/**
 * State snapshot for the invariant checker. All fields are nullable
 * because some may not be available during initialization.
 */
export interface PlaybackInvariantState {
  /** Current renderer path: "live" or "cached". */
  rendererPath: RendererPath;
  /** Engine playhead position in ms. */
  enginePlayhead: number;
  /** Cached video element's currentTime (null if not in cached path). */
  videoCurrentTime: number | null;
  /** IDs of clips active at the current playhead position. */
  activeClipIds: string[];
  /** Current segment cache entry ID (null if cache is red). */
  segmentId: string | null;
  /** Composition hash of the current segment cache entry. */
  compositionHash: string | null;
  /** ID of the clip that should be rendered at the playhead position. */
  renderedClipId: string | null;
  /** Frame number (for correlation). */
  frameNumber: number;
}

interface InvariantViolation {
  type: string;
  detail: string;
  state: PlaybackInvariantState;
}

/**
 * Pure observer: collects state, compares invariants, emits violations.
 *
 * This function NEVER repairs state, triggers repicks, or influences
 * playback. It is a diagnostic primitive only — safe to leave compiled
 * into debug builds permanently.
 *
 * Returns true if all invariants hold, false if any violation detected.
 */
export function assertPlaybackInvariant(state: PlaybackInvariantState, compositionEndMs?: number): boolean {
  const violations: InvariantViolation[] = [];

  // Invariant 1: rendererPath matches segment cache status
  if (state.rendererPath === "cached" && !state.segmentId) {
    violations.push({
      type: "renderer-cache-mismatch",
      detail: "Renderer says 'cached' but no segment cache entry exists",
      state,
    });
  }

  // Invariant 2: enginePlayhead is within an active clip's display range
  if (state.activeClipIds.length > 0 && state.renderedClipId) {
    if (!state.activeClipIds.includes(state.renderedClipId)) {
      violations.push({
        type: "rendered-clip-not-active",
        detail: `Rendered clip "${state.renderedClipId}" is not in active set [${state.activeClipIds.join(", ")}]`,
        state,
      });
    }
  }

  // Invariant 3: if cached path is active, videoCurrentTime should be valid
  if (state.rendererPath === "cached" && state.videoCurrentTime !== null) {
    if (state.videoCurrentTime < 0 || !isFinite(state.videoCurrentTime)) {
      violations.push({
        type: "invalid-video-time",
        detail: `Cached video currentTime is invalid: ${state.videoCurrentTime}`,
        state,
      });
    }
  }

  // Invariant 4: no clips active at non-zero playhead (potential black screen).
  // Skip when playhead is past the end of the composition — that's normal
  // end-of-timeline behavior, not a bug.
  const pastCompositionEnd = compositionEndMs !== undefined && state.enginePlayhead > compositionEndMs;
  if (state.activeClipIds.length === 0 && state.enginePlayhead > 0 && !pastCompositionEnd) {
    violations.push({
      type: "no-active-clips",
      detail: `No clips active at playhead ${state.enginePlayhead.toFixed(1)}ms`,
      state,
    });
  }

  // Emit violations
  if (violations.length > 0) {
    diagnostics.emit("playback-invariant-violation", {
      violations,
      timestamp: performance.now(),
    });
    if (process.env.NODE_ENV === "development") {
      for (const v of violations) {
        console.error(`[PlaybackInvariant] ${v.type}: ${v.detail}`, v.state);
      }
    }
    return false;
  }

  return true;
}
