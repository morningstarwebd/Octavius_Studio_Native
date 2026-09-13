/**
 * preview-cache/playback-coordinator.ts
 *
 * Central coordinator for playback state and segment handoff.
 *
 * Responsibilities:
 *   1. Playback state machine (STOPPED → PLAYING_LIVE → PLAYING_CACHED → etc.)
 *   2. Segment boundary state (next segment readiness, handoff metadata)
 *   3. Single writer enforcement (only one subsystem writes playhead at a time)
 *
 * Usage:
 *   - use-segment-cache.ts writes boundary state
 *   - use-cached-playhead-advance.ts reads boundary state
 *   - player.tsx reads playback state, calls transitions
 *   - playback-invariants.ts reads coordinator for assertions
 */

// ─── Playback State Machine ──────────────────────────────────

export type PlaybackState =
  | "STOPPED"
  | "PLAYING_LIVE"
  | "PLAYING_CACHED"
  | "SEEKING"
  | "BUFFERING"
  | "PAUSED";

/**
 * Allowed transitions.  Key = current state, value = set of
 * states that are legal next states.
 *
 * This is the single source of truth for what transitions
 * the player is allowed to make.  Any transition not in
 * this map is a bug.
 */
const ALLOWED_TRANSITIONS: Record<PlaybackState, Set<PlaybackState>> = {
  STOPPED:        new Set(["PLAYING_LIVE", "PLAYING_CACHED", "SEEKING", "PAUSED"]),
  PLAYING_LIVE:   new Set(["PAUSED", "SEEKING", "BUFFERING", "PLAYING_CACHED", "STOPPED"]),
  PLAYING_CACHED: new Set(["PAUSED", "SEEKING", "BUFFERING", "PLAYING_LIVE", "STOPPED"]),
  SEEKING:        new Set(["PLAYING_LIVE", "PLAYING_CACHED", "PAUSED", "STOPPED"]),
  BUFFERING:      new Set(["PLAYING_LIVE", "PLAYING_CACHED", "PAUSED", "STOPPED"]),
  PAUSED:         new Set(["PLAYING_LIVE", "PLAYING_CACHED", "SEEKING", "STOPPED"]),
};

type PlaybackStateListener = (state: PlaybackState, prev: PlaybackState) => void;

let _playbackState: PlaybackState = "STOPPED";
const _listeners = new Set<PlaybackStateListener>();

export function getPlaybackState(): PlaybackState {
  return _playbackState;
}

/**
 * Transition the playback state machine.
 * Logs and rejects illegal transitions in development.
 */
export function transitionPlaybackState(next: PlaybackState): boolean {
  const prev = _playbackState;
  if (prev === next) return true;
  const allowed = ALLOWED_TRANSITIONS[prev];
  if (!allowed || !allowed.has(next)) {
    if (process.env.NODE_ENV === "development") {
      console.error(
        `[PlaybackCoordinator] ILLEGAL TRANSITION: ${prev} → ${next}`,
        { allowed: Array.from(allowed ?? []) },
      );
    }
    return false;
  }
  _playbackState = next;
  for (const l of _listeners) {
    try { l(next, prev); } catch { /* ignore */ }
  }
  return true;
}

export function onPlaybackStateChange(listener: PlaybackStateListener): () => void {
  _listeners.add(listener);
  return () => { _listeners.delete(listener); };
}

// ─── Boundary State ──────────────────────────────────────────

export interface BoundaryState {
  /** Whether the next segment after the current one is ready for handoff. */
  nextSegmentReady: boolean;
  /** ID of the next segment (if known). */
  nextSegmentId: string | null;
  /** Timestamp when this state was last updated. */
  lastUpdated: number;
  /** Why the boundary state changed (for debugging). */
  reason: "prefetch-complete" | "prefetch-failed" | "bake-complete" | "invalidation" | "initial";
}

const _boundaryState: BoundaryState = {
  nextSegmentReady: false,
  nextSegmentId: null,
  lastUpdated: 0,
  reason: "initial",
};

type BoundaryStateListener = (state: BoundaryState) => void;
const _boundaryListeners = new Set<BoundaryStateListener>();

export function getBoundaryState(): Readonly<BoundaryState> {
  return _boundaryState;
}

/**
 * Convenience accessor: is the next segment ready for handoff?
 * Equivalent to getBoundaryState().nextSegmentReady but shorter
 * at call sites that only need the boolean.
 */
export function isNextSegmentReady(): boolean {
  return _boundaryState.nextSegmentReady;
}

/**
 * Update the boundary state.  Called exclusively by use-segment-cache.ts
 * when prefetch completes or fails.
 */
export function setBoundaryState(update: Partial<Omit<BoundaryState, "lastUpdated">>): void {
  Object.assign(_boundaryState, update, { lastUpdated: performance.now() });
  for (const l of _boundaryListeners) {
    try { l(_boundaryState); } catch { /* ignore */ }
  }
}

export function onBoundaryStateChange(listener: BoundaryStateListener): () => void {
  _boundaryListeners.add(listener);
  return () => { _boundaryListeners.delete(listener); };
}

// ─── Active Writer Tracking ──────────────────────────────────

export type PlaybackWriter = "live-sync" | "cached-playhead" | "none";

let _activeWriter: PlaybackWriter = "none";

export function getActiveWriter(): PlaybackWriter {
  return _activeWriter;
}

export function setActiveWriter(writer: PlaybackWriter): void {
  _activeWriter = writer;
}
