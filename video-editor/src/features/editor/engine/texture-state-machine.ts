/**
 * texture-state-machine.ts
 *
 * Non-blocking state machine for offscreen video texture readiness.
 * Replaces the fire-and-forget seek pattern with explicit state tracking
 * to prevent black frames and stale textures.
 *
 * States:
 *   idle     → loaded     (loadeddata event)
 *   loaded   → seeking    (currentTime set)
 *   seeking  → ready      (seeked event + readyState >= 2)
 *   ready    → seeking    (new currentTime set for next frame)
 *   any      → idle       (cleanup / transition end)
 *
 * FPS-dependent seek threshold: if |currentTime - target| < (1000/fps)/2,
 * no seek is issued — the current frame is "close enough".
 */

// ── Types ───────────────────────────────────────────────────────

export type TextureState =
  | "idle"
  | "loaded"
  | "seeking"
  | "ready";

export interface TextureSlot {
  /** Current state */
  readonly state: TextureState;
  /** The target time we're seeking to (seconds) */
  readonly targetTime: number;
  /** The actual currentTime of the video element (seconds) */
  readonly actualTime: number;
  /** Drift = |actualTime - targetTime| in seconds */
  readonly drift: number;
  /** Whether the video is safe to use as a WebGL texture source */
  readonly usable: boolean;
  /** Number of seeks issued (for diagnostics) */
  readonly seekCount: number;
  /** Number of frames rendered from this slot (for diagnostics) */
  readonly renderCount: number;
}

export interface TextureStateMachine {
  /** Get current state of the outgoing video slot */
  readonly outgoing: TextureSlot;
  /** Get current state of the incoming video slot */
  readonly incoming: TextureSlot;
  /**
   * Whether BOTH slots are ready for rendering.
   * At least one slot must be "ready" or "loaded" (for the first frame).
   */
  readonly canRender: boolean;
  /**
   * Whether BOTH slots have completed at least one seek+render cycle.
   * Used to gate compositorReady (prevents hiding DOM clips too early).
   */
  readonly hasRenderedFirstFrame: boolean;
}

export interface TextureStateMachineConfig {
  fps: number;
  /** Tolerance in seconds — if drift < threshold, skip seek. Default: half frame */
  seekThresholdSec?: number;
}

// ── Factory ─────────────────────────────────────────────────────

function defaultThreshold(fps: number): number {
  return (1000 / fps) / 2 / 1000; // half frame in seconds
}

function makeSlot(state: TextureState = "idle"): TextureSlot {
  return Object.freeze({
    state,
    targetTime: 0,
    actualTime: 0,
    drift: 0,
    usable: false,
    seekCount: 0,
    renderCount: 0,
  });
}

/**
 * Create a mutable texture state machine.
 *
 * The returned object exposes frozen TextureSlot snapshots for diagnostics,
 * but the internal state is mutable via the transition functions.
 */
export function createTextureStateMachine(
  config: TextureStateMachineConfig,
): TextureStateMachine & {
  /** Notify that loadeddata fired on a video element */
  onLoaded(which: "outgoing" | "incoming"): void;
  /**
   * Request a seek to targetTime. Returns true if a seek was actually
   * issued (drift exceeded threshold), false if current frame is usable.
   */
  seekTo(
    which: "outgoing" | "incoming",
    targetTimeSec: number,
    video: HTMLVideoElement,
  ): boolean;
  /**
   * Notify that the seeked event fired. Transitions seeking → ready
   * if readyState >= 2.
   */
  onSeeked(which: "outgoing" | "incoming", video: HTMLVideoElement): void;
  /**
   * Mark a frame as rendered from this slot. Increments renderCount.
   */
  onRendered(which: "outgoing" | "incoming"): void;
  /** Reset both slots to idle (transition ended / cleanup) */
  reset(): void;
  /** Get a snapshot for diagnostics */
  snapshot(): TextureStateMachine;
} {
  const threshold = config.seekThresholdSec ?? defaultThreshold(config.fps);

  let outState: TextureState = "idle";
  let inState: TextureState = "idle";

  let outTarget = 0;
  let inTarget = 0;

  let outActual = 0;
  let inActual = 0;

  let outSeekCount = 0;
  let inSeekCount = 0;

  let outRenderCount = 0;
  let inRenderCount = 0;

  let outHasRendered = false;
  let inHasRendered = false;

  function buildSlot(
    state: TextureState,
    target: number,
    actual: number,
    seekCount: number,
    renderCount: number,
  ): TextureSlot {
    const drift = Math.abs(actual - target);
    return Object.freeze({
      state,
      targetTime: target,
      actualTime: actual,
      drift,
      usable: state === "ready" || (state === "loaded" && renderCount === 0),
      seekCount,
      renderCount,
    });
  }

  function onLoaded(which: "outgoing" | "incoming"): void {
    if (which === "outgoing") {
      if (outState === "idle") outState = "loaded";
    } else {
      if (inState === "idle") inState = "loaded";
    }
  }

  function seekTo(
    which: "outgoing" | "incoming",
    targetTimeSec: number,
    video: HTMLVideoElement,
  ): boolean {
    if (which === "outgoing") {
      outTarget = targetTimeSec;
      outActual = video.currentTime;

      if (outState === "ready" || outState === "loaded") {
        const drift = Math.abs(outActual - targetTimeSec);
        if (drift < threshold) {
          // Close enough — don't seek, mark as ready immediately
          outState = "ready";
          return false;
        }
        outState = "seeking";
        outSeekCount++;
        video.currentTime = targetTimeSec;
        return true;
      }
      // Already seeking — just update target
      if (outState === "seeking") {
        outTarget = targetTimeSec;
        video.currentTime = targetTimeSec;
        outSeekCount++;
        return true;
      }
      return false;
    } else {
      inTarget = targetTimeSec;
      inActual = video.currentTime;

      if (inState === "ready" || inState === "loaded") {
        const drift = Math.abs(inActual - targetTimeSec);
        if (drift < threshold) {
          inState = "ready";
          return false;
        }
        inState = "seeking";
        inSeekCount++;
        video.currentTime = targetTimeSec;
        return true;
      }
      if (inState === "seeking") {
        inTarget = targetTimeSec;
        video.currentTime = targetTimeSec;
        inSeekCount++;
        return true;
      }
      return false;
    }
  }

  function onSeeked(
    which: "outgoing" | "incoming",
    video: HTMLVideoElement,
  ): void {
    if (which === "outgoing") {
      outActual = video.currentTime;
      if (outState === "seeking" && video.readyState >= 2) {
        outState = "ready";
      }
    } else {
      inActual = video.currentTime;
      if (inState === "seeking" && video.readyState >= 2) {
        inState = "ready";
      }
    }
  }

  function onRendered(which: "outgoing" | "incoming"): void {
    if (which === "outgoing") {
      outRenderCount++;
      outHasRendered = true;
    } else {
      inRenderCount++;
      inHasRendered = true;
    }
  }

  function reset(): void {
    outState = "idle";
    inState = "idle";
    outTarget = 0;
    inTarget = 0;
    outActual = 0;
    inActual = 0;
    outSeekCount = 0;
    inSeekCount = 0;
    outRenderCount = 0;
    inRenderCount = 0;
    outHasRendered = false;
    inHasRendered = false;
  }

  function snapshot(): TextureStateMachine {
    return {
      outgoing: buildSlot(outState, outTarget, outActual, outSeekCount, outRenderCount),
      incoming: buildSlot(inState, inTarget, inActual, inSeekCount, inRenderCount),
      canRender:
        (outState === "ready" || outState === "loaded") &&
        (inState === "ready" || inState === "loaded"),
      hasRenderedFirstFrame: outHasRendered && inHasRendered,
    };
  }

  // Expose frozen snapshots via getter
  const sm: TextureStateMachine & {
    onLoaded: typeof onLoaded;
    seekTo: typeof seekTo;
    onSeeked: typeof onSeeked;
    onRendered: typeof onRendered;
    reset: typeof reset;
    snapshot: typeof snapshot;
  } = {
    get outgoing() {
      return buildSlot(outState, outTarget, outActual, outSeekCount, outRenderCount);
    },
    get incoming() {
      return buildSlot(inState, inTarget, inActual, inSeekCount, inRenderCount);
    },
    get canRender() {
      return (
        (outState === "ready" || outState === "loaded") &&
        (inState === "ready" || inState === "loaded")
      );
    },
    get hasRenderedFirstFrame() {
      return outHasRendered && inHasRendered;
    },
    onLoaded,
    seekTo,
    onSeeked,
    onRendered,
    reset,
    snapshot,
  };

  return sm;
}
