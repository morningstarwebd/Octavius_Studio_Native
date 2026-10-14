/**
 * transition-overlap.ts
 *
 * Canonical overlap model for the transition system.
 * Every subsystem (preview, export, evaluation, rendering) consumes
 * this single source of truth for overlap computation.
 *
 * Architecture:
 * - presentationWindow: both clips exist in the DOM (mounting, visibility, activation)
 * - renderWindow: blending geometry (renderer, export, shader progress)
 * - handles: diagnostic telemetry
 *
 * ASSUMPTION: Handle computation assumes constant playback rate.
 * Speed ramps, reverse playback, and arbitrary time remapping
 * are not supported by these helpers.
 */

// ── Types ───────────────────────────────────────────────────────

export type Easing =
  | "linear"
  | "ease-in"
  | "ease-out"
  | "ease-in-out"
  | "ease-in-out-cubic";

export type RenderWindowStatus =
  | "renderable"        // handles sufficient, blend normally
  | "shortened"         // handles exist but smaller than requested, blend shorter window
  | "unrenderable";     // no blend window exists (both handles = 0), renderer must fall back

export interface PresentationWindow {
  /** Timeline start of the overlap (both clips visible) */
  readonly start: number;
  /** Timeline end of the overlap (both clips visible) */
  readonly end: number;
}

export interface RenderWindow {
  /** Whether the transition can be blended */
  readonly status: RenderWindowStatus;
  /** Timeline start of the render window */
  readonly start: number;
  /** Timeline end of the render window */
  readonly end: number;
  /** Duration of the render window in ms (valid only when status !== "unrenderable") */
  readonly duration: number;
}

export interface TransitionOverlap {
  /** Both clips exist in the DOM — mounting, visibility, compositor activation */
  readonly presentationWindow: PresentationWindow;
  /** Blending geometry — renderer, export, shader progress */
  readonly renderWindow: RenderWindow;
  /** Diagnostic: available handles in ms */
  readonly handles: { left: number; right: number };
  /** The originally requested duration in ms */
  readonly requestedDuration: number;
  /** The cut point in ms */
  readonly cut: number;
  /** Whether the playhead is within the presentation window */
  isActive(time: number): boolean;
}

// ── Easing ──────────────────────────────────────────────────────

function applyEasing(raw: number, easing: Easing): number {
  switch (easing) {
    case "ease-in":
      return raw * raw;
    case "ease-out":
      return 1 - (1 - raw) * (1 - raw);
    case "ease-in-out":
      return 3 * raw * raw - 2 * raw * raw * raw;
    case "ease-in-out-cubic":
      return raw < 0.5
        ? 4 * raw * raw * raw
        : 1 - Math.pow(-2 * raw + 2, 3) / 2;
    default:
      return raw;
  }
}

// ── Handle Computation ──────────────────────────────────────────

/**
 * Compute the outgoing clip's TOTAL available handle in milliseconds.
 *
 * The handle is the amount of source media available beyond the visible
 * edit point, accounting for playback rate. This is an intrinsic property
 * of the clip — it does NOT depend on any requested transition duration.
 */
export function computeAvailableOutgoingHandle(
  clip: {
    display: { from: number; to: number };
    trim: { from: number; to: number };
    details: Record<string, unknown>;
  },
): number {
  const playbackRate = Math.max(
    0.0625,
    (clip.details?.playbackRate as number) || 1,
  );
  // Both display and trim are in milliseconds.
  // sourceVisibleEnd = how many ms of source media the visible portion consumes.
  const sourceVisibleEnd =
    clip.trim.from +
    (clip.display.to - clip.display.from) * playbackRate;
  const sourceAvailable = clip.trim.to - sourceVisibleEnd;
  return Math.max(0, sourceAvailable / playbackRate);
}

/**
 * Compute the incoming clip's TOTAL available handle in milliseconds.
 *
 * The handle is the amount of source media available before the visible
 * edit point, accounting for playback rate. This is an intrinsic property
 * of the clip — it does NOT depend on any requested transition duration.
 */
export function computeAvailableIncomingHandle(
  clip: {
    display: { from: number };
    trim: { from: number; to: number };
    details: Record<string, unknown>;
  },
): number {
  const playbackRate = Math.max(
    0.0625,
    (clip.details?.playbackRate as number) || 1,
  );
  // trim.from is in milliseconds — source media available before the visible start.
  const sourceAvailable = clip.trim.from;
  return Math.max(0, sourceAvailable / playbackRate);
}

/**
 * Compute the outgoing clip's available handle clamped to the requested
 * transition duration. Kept as the internal model used by the render
 * window computation (see golden tests).
 */
function computeOutgoingHandle(
  clip: {
    display: { from: number; to: number };
    trim: { from: number; to: number };
    details: Record<string, unknown>;
  },
  requestedDuration: number,
): number {
  return Math.min(computeAvailableOutgoingHandle(clip), requestedDuration);
}

/**
 * Compute the incoming clip's available handle clamped to the requested
 * transition duration. Kept as the internal model used by the render
 * window computation (see golden tests).
 */
function computeIncomingHandle(
  clip: {
    display: { from: number };
    trim: { from: number; to: number };
    details: Record<string, unknown>;
  },
  requestedDuration: number,
): number {
  return Math.min(computeAvailableIncomingHandle(clip), requestedDuration);
}

/**
 * Minimum storable transition duration in ms. Below half a millisecond no
 * value can play as a transition (one 60 fps frame is 16.7 ms); such values
 * are float dust from drag/resize math. Stored dust formats as
 * duration_ms=0.00 in native logs while taking the nonzero evaluation path
 * (Shortened, zero-width window), so the reducers reject it like zero.
 */
export const MIN_TRANSITION_DURATION_MS = 0.5;

/**
 * Clamp a requested transition duration to the maximum valid duration.
 *
 * - IN / OUT edge transitions are bounded by the clip's own display duration.
 * - BETWEEN transitions are bounded by the available media handles on each
 *   side, which depends on alignment:
 *   - center: needs duration/2 from each side → max = 2 * min(left, right)
 *   - start:  extends into the incoming clip → max = right handle
 *   - end:    extends into the outgoing clip → max = left handle
 *
 * @param requestedMs - The user-requested duration in ms
 * @param placement - IN / OUT / BETWEEN
 * @param alignment - center / start / end (only meaningful for BETWEEN)
 * @param leftHandleMs - Total available outgoing handle in ms (intrinsic)
 * @param rightHandleMs - Total available incoming handle in ms (intrinsic)
 * @param clipDisplayDurationMs - Clip's own display duration (IN/OUT bound)
 * @returns The clamped duration, or 0 if the transition cannot be represented
 */
export function clampTransitionDuration(
  requestedMs: number,
  placement: "IN" | "OUT" | "BETWEEN",
  alignment: "center" | "start" | "end",
  leftHandleMs: number,
  rightHandleMs: number,
  clipDisplayDurationMs: number,
): number {
  if (placement === "IN" || placement === "OUT") {
    if (clipDisplayDurationMs <= 0) return 0;
    return Math.max(0, Math.min(requestedMs, clipDisplayDurationMs));
  }

  const { effectiveLeft, effectiveRight } = getEffectiveTransitionSources(
    placement, alignment, leftHandleMs, rightHandleMs, clipDisplayDurationMs,
  );

  switch (alignment) {
    case "center": {
      const maxForCenter = 2 * Math.min(effectiveLeft, effectiveRight);
      return Math.max(0, Math.min(requestedMs, maxForCenter));
    }
    case "start":
      return Math.max(0, Math.min(requestedMs, effectiveRight));
    case "end":
      return Math.max(0, Math.min(requestedMs, effectiveLeft));
    default:
      return Math.max(0, Math.min(requestedMs, Math.min(effectiveLeft, effectiveRight)));
  }
}

// ── Effective Source Window ─────────────────────────────────────

/**
 * Compute the effective source-window handles for a transition.
 *
 * This is the SINGLE source of truth for handle semantics. Both
 * clampTransitionDuration() and computeRenderWindow() must use these
 * values to guarantee validation/rendering consistency.
 *
 * For BETWEEN center: when a handle is 0, fall back to the clip's display
 * duration (the visible frames can be used for the blend). This matches
 * the panel's validation semantics.
 *
 * For BETWEEN start/end: only the relevant side matters. The irrelevant
 * side is set to Infinity so Math.min ignores it in computeRenderWindow.
 *
 * For IN/OUT edge transitions: the clip's own display duration is the
 * source window (no second clip involved).
 */
export function getEffectiveTransitionSources(
  placement: "IN" | "OUT" | "BETWEEN",
  alignment: "center" | "start" | "end",
  leftHandleMs: number,
  rightHandleMs: number,
  clipDisplayDurationMs: number,
): { effectiveLeft: number; effectiveRight: number; isRenderable: boolean } {
  if (placement === "IN" || placement === "OUT") {
    return {
      effectiveLeft: clipDisplayDurationMs,
      effectiveRight: clipDisplayDurationMs,
      isRenderable: clipDisplayDurationMs > 0,
    };
  }

  switch (alignment) {
    case "center": {
      const effectiveLeft = leftHandleMs > 0 ? leftHandleMs : clipDisplayDurationMs;
      const effectiveRight = rightHandleMs > 0 ? rightHandleMs : clipDisplayDurationMs;
      return {
        effectiveLeft,
        effectiveRight,
        isRenderable: effectiveLeft > 0 && effectiveRight > 0,
      };
    }
    case "start":
      // Only the right handle matters (transition extends into incoming clip).
      return {
        effectiveLeft: Number.POSITIVE_INFINITY,
        effectiveRight: rightHandleMs,
        isRenderable: rightHandleMs > 0,
      };
    case "end":
      // Only the left handle matters (transition extends into outgoing clip).
      return {
        effectiveLeft: leftHandleMs,
        effectiveRight: Number.POSITIVE_INFINITY,
        isRenderable: leftHandleMs > 0,
      };
    default:
      return {
        effectiveLeft: leftHandleMs,
        effectiveRight: rightHandleMs,
        isRenderable: leftHandleMs > 0 && rightHandleMs > 0,
      };
  }
}

// ── Window Computation ──────────────────────────────────────────

function computePresentationWindow(
  alignment: "start" | "center" | "end",
  durationMs: number,
  cutPoint: number,
): PresentationWindow {
  let start: number;
  let end: number;

  if (alignment === "start") {
    start = cutPoint;
    end = cutPoint + durationMs;
  } else if (alignment === "end") {
    start = cutPoint - durationMs;
    end = cutPoint;
  } else {
    const half = durationMs / 2;
    start = cutPoint - half;
    end = cutPoint + half;
  }

  return Object.freeze({ start, end });
}

function computeRenderWindow(
  alignment: "start" | "center" | "end",
  requestedDuration: number,
  cutPoint: number,
  leftHandle: number,
  rightHandle: number,
  clipDisplayDurationMs: number,
): RenderWindow {
  const { effectiveLeft, effectiveRight, isRenderable } = getEffectiveTransitionSources(
    "BETWEEN", alignment, leftHandle, rightHandle, clipDisplayDurationMs,
  );

  if (!isRenderable) {
    return Object.freeze({
      status: "unrenderable" as const,
      start: cutPoint,
      end: cutPoint,
      duration: 0,
    });
  }

  const usableDuration = Math.min(requestedDuration, effectiveLeft, effectiveRight);
  const status: RenderWindowStatus =
    usableDuration < requestedDuration ? "shortened" : "renderable";

  let start: number;
  let end: number;

  if (alignment === "start") {
    start = cutPoint;
    end = cutPoint + usableDuration;
  } else if (alignment === "end") {
    start = cutPoint - usableDuration;
    end = cutPoint;
  } else {
    const half = usableDuration / 2;
    start = cutPoint - half;
    end = cutPoint + half;
  }

  return Object.freeze({ status, start, end, duration: usableDuration });
}

// ── Main Entry Point ────────────────────────────────────────────

/**
 * Compute the transition overlap with intent-based windows.
 *
 * @param alignment - "start", "center", or "end"
 * @param durationMs - Requested transition duration in milliseconds
 * @param cutPoint - Timeline position of the cut in milliseconds
 * @param outgoingClip - The outgoing clip with display, trim, and details
 * @param incomingClip - The incoming clip with display, trim, and details
 * @returns Immutable TransitionOverlap with separated presentation/render geometry
 */
export function computeTransitionOverlap(
  alignment: "start" | "center" | "end",
  durationMs: number,
  cutPoint: number,
  outgoingClip: {
    display: { from: number; to: number };
    trim: { from: number; to: number };
    details: Record<string, unknown>;
  },
  incomingClip: {
    display: { from: number };
    trim: { from: number; to: number };
    details: Record<string, unknown>;
  },
): TransitionOverlap {
  const leftHandle = computeOutgoingHandle(outgoingClip, durationMs);
  const rightHandle = computeIncomingHandle(incomingClip, durationMs);
  const clipDisplayDurationMs = outgoingClip.display.to - outgoingClip.display.from;

  const presentationWindow = computePresentationWindow(alignment, durationMs, cutPoint);
  const renderWindow = computeRenderWindow(alignment, durationMs, cutPoint, leftHandle, rightHandle, clipDisplayDurationMs);
  const handles = Object.freeze({ left: leftHandle, right: rightHandle });

  return Object.freeze({
    presentationWindow,
    renderWindow,
    handles,
    requestedDuration: durationMs,
    cut: cutPoint,
    isActive(time: number): boolean {
      return time >= presentationWindow.start && time <= presentationWindow.end;
    },
  });
}
