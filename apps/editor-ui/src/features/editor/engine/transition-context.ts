/**
 * transition-context.ts
 *
 * Immutable snapshot of everything needed to evaluate/render a transition
 * at a specific timeline time. Consolidates scattered parameters from the
 * engine store into a single object that flows through the render pipeline.
 *
 * Design principles:
 * - Created once per evaluation (per frame or per query)
 * - Frozen / immutable — consumers cannot mutate
 * - Wraps TransitionOverlap for computed overlap data
 * - evaluateProgress() lives here (not in overlap) because progress depends on
 *   overlap + easing + current time — evaluation, not geometry
 * - No side effects — pure data + computed properties
 */

import {
  computeTransitionOverlap,
  type Easing,
  type TransitionOverlap,
} from "./transition-overlap";

// ── Types ───────────────────────────────────────────────────────

export interface ClipRef {
  readonly id: string;
  readonly display: { from: number; to: number };
  readonly trim: { from: number; to: number };
  readonly type: string;
  readonly details: Record<string, unknown>;
}

export interface TransitionRef {
  readonly id: string;
  readonly kind: string;
  readonly outgoingClipId: string;
  readonly incomingClipId: string | null;
  readonly durationMs: number;
  readonly alignment: "start" | "center" | "end";
  readonly easing: Easing;
  readonly params: Record<string, number>;
  readonly reverse: boolean;
}

export interface RenderSize {
  readonly width: number;
  readonly height: number;
}

export interface TransitionContext {
  /** The transition being evaluated */
  readonly transition: TransitionRef;
  /** The outgoing clip (the one that ends) */
  readonly outgoing: ClipRef;
  /** The incoming clip (the one that starts) */
  readonly incoming: ClipRef;
  /** The canonical overlap — presentation/render windows, handles */
  readonly overlap: TransitionOverlap;
  /** Current timeline time in milliseconds */
  readonly timeMs: number;
  /** Canvas/render size */
  readonly renderSize: RenderSize;
  /** Frames per second */
  readonly fps: number;
  /** Whether the transition is currently active (playhead within presentationWindow) */
  readonly isActive: boolean;
  /** Adjusted outgoing clip (display.to extended to presentationWindow.end) */
  readonly adjustedOutgoing: ClipRef;
  /** Adjusted incoming clip (display.from pulled back to presentationWindow.start, trim compensated) */
  readonly adjustedIncoming: ClipRef;
  /**
   * Evaluate transition progress. Returns null when the transition
   * is not renderable (renderWindow.status === "unrenderable").
   * The renderer decides the fallback (hard cut, skip, etc.).
   */
  evaluateProgress(easing: Easing): number | null;
}

// ── Helpers ─────────────────────────────────────────────────────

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

// ── Factory ─────────────────────────────────────────────────────

/**
 * Build a TransitionContext from engine state.
 *
 * @param transition - The transition definition
 * @param outgoingClip - The outgoing clip (must match transition.outgoingClipId)
 * @param incomingClip - The incoming clip (must match transition.incomingClipId)
 * @param timeMs - Current timeline time in ms
 * @param renderSize - Canvas dimensions
 * @param fps - Frames per second
 * @returns Frozen TransitionContext
 */
export function createTransitionContext(
  transition: TransitionRef,
  outgoingClip: ClipRef,
  incomingClip: ClipRef,
  timeMs: number,
  renderSize: RenderSize,
  fps: number,
): TransitionContext {
  const overlap = computeTransitionOverlap(
    transition.alignment,
    transition.durationMs,
    outgoingClip.display.to,
    outgoingClip,
    incomingClip,
  );

  const isActive = overlap.isActive(timeMs);

  // Build adjusted clips using presentationWindow (both clips visible during overlap)
  const adjustedOutgoing = buildAdjustedOutgoing(outgoingClip, overlap);
  const adjustedIncoming = buildAdjustedIncoming(incomingClip, overlap);

  // Capture overlap and timeMs for the closure
  const rw = overlap.renderWindow;

  return Object.freeze({
    transition,
    outgoing: outgoingClip,
    incoming: incomingClip,
    overlap,
    timeMs,
    renderSize,
    fps,
    isActive,
    adjustedOutgoing,
    adjustedIncoming,
    evaluateProgress(easing: Easing): number | null {
      if (rw.status === "unrenderable") return null;
      const raw = (timeMs - rw.start) / rw.duration;
      return applyEasing(Math.max(0, Math.min(1, raw)), easing);
    },
  });
}

// ── Clip Adjustment Helpers ─────────────────────────────────────

/**
 * Extend the outgoing clip's display.to to presentationWindow.end
 * so it remains mounted in the DOM during the full overlap window.
 *
 * EXPORTED — used by the WebGL compositor and DOM renderer to derive
 * adjusted clips from a single source of truth.
 */
export function buildAdjustedOutgoing(
  clip: ClipRef,
  overlap: TransitionOverlap,
): ClipRef {
  if (clip.display.to >= overlap.presentationWindow.end) return clip;
  return Object.freeze({
    ...clip,
    display: Object.freeze({ from: clip.display.from, to: overlap.presentationWindow.end }),
  });
}

/**
 * Pull the incoming clip's display.from back to presentationWindow.start
 * and compensate the trim offset so the correct source frame is shown.
 *
 * FREEZE GUARD: if the clip lacks enough pre-roll handle (trim.from) to play
 * the pulled-back segment, it is returned UNADJUSTED. Fabricating frames
 * before the in-point (the old max(0, ...) clamp) made the clip advance too
 * far by the end of the transition, so the post-transition renderer resumed
 * at an EARLIER source frame — the visible "rewind" at transition exit.
 * Unadjusted, computeSourceTime naturally holds the first frame until the
 * clip's real display.from, keeping the handoff boundary continuous.
 *
 * EXPORTED — both the WebGL compositor and the DOM renderer MUST use this
 * single function to derive the adjusted incoming clip. This guarantees
 * both paths agree on the authoritative timeline→source-time mapping.
 */
export function buildAdjustedIncoming(
  clip: ClipRef,
  overlap: TransitionOverlap,
): ClipRef {
  if (clip.display.from <= overlap.presentationWindow.start) return clip;
  const deltaMs = clip.display.from - overlap.presentationWindow.start;
  const playbackRate = Math.max(
    0.0625,
    (clip.details?.playbackRate as number) || 1,
  );
  // Source media consumed while playing the pulled-back segment.
  const neededSourceMs = deltaMs * playbackRate;
  if (clip.trim.from < neededSourceMs) return clip;
  const compensatedTrimFrom = clip.trim.from - neededSourceMs;
  return Object.freeze({
    ...clip,
    display: Object.freeze({ from: overlap.presentationWindow.start, to: clip.display.to }),
    trim: Object.freeze({ from: compensatedTrimFrom, to: clip.trim.to }),
  });
}

// ── Source Time Computation ─────────────────────────────────────

/**
 * Compute the source-media time (in seconds) for a clip at a given
 * timeline time. Accounts for playback rate.
 */
export function computeSourceTime(
  clip: ClipRef,
  timelineMs: number,
): number {
  const trimFrom = clip.trim.from;
  const trimTo = clip.trim.to;
  const playbackRate = Math.max(
    0.0625,
    (clip.details?.playbackRate as number) || 1,
  );
  const elapsed = timelineMs - clip.display.from;
  const sourceTime = trimFrom + elapsed * playbackRate;
  return trimTo > 0
    ? Math.max(trimFrom, Math.min(sourceTime, trimTo))
    : Math.max(trimFrom, sourceTime);
}

/**
 * Compute the source time for the outgoing clip within a transition context.
 */
export function computeOutgoingSourceTime(ctx: TransitionContext): number {
  return computeSourceTime(ctx.adjustedOutgoing, ctx.timeMs);
}

/**
 * Compute the source time for the incoming clip within a transition context.
 */
export function computeIncomingSourceTime(ctx: TransitionContext): number {
  return computeSourceTime(ctx.adjustedIncoming, ctx.timeMs);
}

// ── Seek Threshold ──────────────────────────────────────────────

/**
 * Compute the seek threshold for offscreen video in seconds.
 * This is half a frame duration.
 */
export function seekThreshold(fps: number): number {
  return (1000 / fps) / 2 / 1000;
}

// ── Frame Quantization ──────────────────────────────────────────

/**
 * Duration of a single frame in ms for the given fps.
 */
export function frameMs(fps: number): number {
  return 1000 / (fps || 30);
}

/**
 * Remotion-equivalent frame-quantized source time for a clip at a given
 * timeline time. Matches the DOM's Math.floor-based derivation:
 *   sequenceFrom  = floor(display.from / 1000 * fps)
 *   globalFrame   = floor(timeMs     / 1000 * fps)
 *   localFrame    = globalFrame - sequenceFrom
 *   startFrame    = floor(trim.from  / 1000 * fps)
 *   sourceFrame   = startFrame + localFrame
 *   sourceMs      = sourceFrame / fps * 1000
 */
export function domSourceFrameTime(
  clip: { display: { from: number }; trim: { from: number } },
  timeMs: number,
  fps: number,
): number {
  const safeFps = fps || 30;
  const sequenceFrom = Math.floor((clip.display.from / 1000) * safeFps);
  const globalFrame  = Math.floor((timeMs / 1000) * safeFps);
  const localFrame   = globalFrame - sequenceFrom;
  const startFrame   = Math.floor((clip.trim.from / 1000) * safeFps);
  const sourceFrame  = startFrame + localFrame;
  return (sourceFrame / safeFps) * 1000;
}

/**
 * Assert two source times are within one frame of each other.
 */
export function sourceTimesWithinOneFrame(
  aMs: number,
  bMs: number,
  fps: number,
): boolean {
  return Math.abs(aMs - bMs) <= frameMs(fps);
}

// ── Authoritative Incoming Source Time ───────────────────────────

/**
 * THE SINGLE AUTHORITATIVE function for computing the incoming clip's
 * source time at any timeline time during a transition.
 *
 * Uses `buildAdjustedIncoming` (the same function the DOM renderer uses)
 * so both the WebGL compositor and the DOM path derive from the SAME
 * adjusted clip mapping.  This is the ONLY function the compositor should
 * call when computing the incoming (clip B) source time.
 *
 * @param incomingClip  - The ORIGINAL (engine-store) incoming clip
 * @param overlap       - The canonical TransitionOverlap
 * @param timeMs        - Current timeline time in milliseconds
 * @returns Source-media time in milliseconds (continuous, not frame-quantized)
 */
export function computeIncomingSourceTimeAt(
  incomingClip: ClipRef,
  overlap: TransitionOverlap,
  timeMs: number,
): number {
  const adjusted = buildAdjustedIncoming(incomingClip, overlap);
  return computeSourceTime(adjusted, timeMs);
}
