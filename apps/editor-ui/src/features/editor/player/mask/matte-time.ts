/**
 * Browser mirror of the Rust `clip_eval::source_time` mapping.
 *
 * `source`-domain mattes must resolve to the frame the media element is
 * actually showing, so this reuses the SAME integration primitive as the
 * player's own speed path (`computeSourceTimeAtFrame`, which also backs
 * `buildSourceTimeLUT`). Do not re-derive the source clock anywhere else.
 */

import type { KeyframeTrack } from "../../engine/keyframe-engine";
import { computeSourceTimeAtFrame } from "../../engine/keyframe-engine";
import { sourceTimeForDisplay } from "../../engine/keyframe-engine/source-time";
import type { Mask } from "../../engine/engine-core";

export type MatteTimeDomain = "clip" | "source" | "timeline";

export interface MaskTimes {
  /** Display-relative time (0 at the clip's first displayed frame). */
  clipMs: number;
  /** Media-local time after trim, speed, reverse and endpoint clamp. */
  sourceMs: number;
  /** Absolute timeline time. */
  timelineMs: number;
}

export interface MaskTimeInput {
  /** Display-relative time: `currentFrame / fps * 1000`. */
  clipMs: number;
  /** Absolute timeline time: `display.from + clipMs`. */
  timelineMs: number;
  trim: { from: number; to: number };
  details: Record<string, unknown>;
  /** Keyframed speed track (`timeRemap`), when it has >1 keyframe. */
  speedTrack?: KeyframeTrack | null;
}

const MIN_SPEED = 0.0625;

/** Raw source time inside the trim window (no reverse, no clamp). */
export function sourceTimeMs(input: MaskTimeInput): number {
  const { clipMs, trim, details, speedTrack } = input;
  if (speedTrack && speedTrack.keyframes.length > 1) {
    return trim.from + computeSourceTimeAtFrame(speedTrack, clipMs);
  }
  const timeRemap = typeof details.timeRemap === "number" ? details.timeRemap : 100;
  const playbackRate = typeof details.playbackRate === "number" ? details.playbackRate : 1;
  const factor = Math.max(MIN_SPEED, (timeRemap / 100) * Math.max(0, playbackRate));
  return trim.from + clipMs * factor;
}

/** Full three-clock resolution, including reverse mirror and trim clamp. */
export function resolveMaskTimes(input: MaskTimeInput): MaskTimes {
  const { trim, details } = input;
  let local = sourceTimeMs(input);
  if (details.reverse === true && trim.to > trim.from) {
    // Shared reverse formula (source-time.ts): trimTo - rel with rel = local - trimFrom.
    const mirrored = sourceTimeForDisplay({
      displayMs: local,
      clipStartMs: trim.from,
      trimFrom: trim.from,
      trimTo: trim.to,
      speed: 1,
      reverse: true,
    });
    // Policy (pinned by the parity test): a mirror landing exactly on the
    // exclusive end steps back half a millisecond so the last displayed
    // frame stays inside the half-open range.
    local = mirrored >= trim.to ? trim.to - 0.5 : mirrored;
  }
  if (trim.to > trim.from || trim.to > 0) {
    local = Math.max(trim.from, Math.min(trim.to, local));
  } else {
    local = Math.max(trim.from, local);
  }
  return { clipMs: input.clipMs, sourceMs: local, timelineMs: input.timelineMs };
}

export function matteDomainOf(mask: Mask): MatteTimeDomain {
  const domain = (mask as { matteTimeDomain?: unknown }).matteTimeDomain;
  return domain === "source" || domain === "timeline" ? domain : "clip";
}

/** Resolve the timestamp a matte entry asks for, in seconds. */
export function matteTimeSeconds(mask: Mask, times: MaskTimes): number {
  if (typeof mask.mattePtsUs === "number" && Number.isFinite(mask.mattePtsUs)) {
    return mask.mattePtsUs / 1_000_000;
  }
  const domain = matteDomainOf(mask);
  const ms =
    domain === "source" ? times.sourceMs : domain === "timeline" ? times.timelineMs : times.clipMs;
  return ms / 1000;
}

/** Frame index into a matte set captured at `fps`. */
export function matteFrameIndex(timeSec: number, fps: number, totalFrames: number): number {
  if (!(fps > 0) || totalFrames <= 0) return 0;
  return Math.max(0, Math.min(totalFrames - 1, Math.round(timeSec * fps)));
}

/**
 * Frame index for a matte set captured over the clip's trimmed segment.
 *
 * Rotoscope sets are keyed from the segment start (`trim.from`), matching the
 * panel's `ClipFrameProvider` and the preview's `currentTime - trimFrom`.
 * Both the player and the export staging planner call this, so the frame the
 * preview shows and the alpha staged for a native request cannot diverge.
 */
export function matteFrameIndexFromSourceMs(
  sourceMs: number,
  trimFromMs: number,
  fps: number,
  totalFrames: number,
): number {
  return matteFrameIndex(Math.max(0, sourceMs - trimFromMs) / 1000, fps, totalFrames);
}
