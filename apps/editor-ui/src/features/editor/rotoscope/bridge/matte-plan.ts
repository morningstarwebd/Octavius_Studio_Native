/**
 * Pure planning for browser → native matte staging.
 *
 * The native exporter asks the matte provider for an exact source timestamp
 * (`pts_us`) per output frame, derived by `clip_eval::source_time`. This
 * module mirrors that clock with the SAME primitive the player uses
 * (`player/mask/matte-time.ts`), so:
 *
 *   - the staged file key is the native request timestamp, and
 *   - the alpha stored under that key is the frame the preview would show.
 *
 * Every output frame in the clip's display window contributes one request.
 * Clip-local frame indices are NOT keys: a 2x speed clip asks for two source
 * timestamps per displayed frame, and a reverse clip walks them backwards.
 * Keys are deduplicated and sorted; the stager declares exactly this set.
 */

import { matteFrameIndexFromSourceMs, resolveMaskTimes } from "../../player/mask/matte-time";
import type { KeyframeTrack } from "../../engine/keyframe-engine";

export interface MatteClipTiming {
  clipId: string;
  setId: string;
  version: number;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  details: Record<string, unknown>;
  /** Keyframed speed track for THIS clip (`timeRemap`), if any. */
  speedTrack: KeyframeTrack | null;
}

export interface MatteSetMeta {
  setId: string;
  version: number;
  fps: number;
  totalFrames: number;
  width: number;
  height: number;
}

/** Output window to plan over — identical to the exporter's frame range. */
export interface MatteExportWindow {
  startFrame: number;
  totalFrames: number;
  fps: number;
}

export interface MatteFrameRequest {
  /** `pts_us` the native evaluator will request (source clock). */
  ptsUs: number;
  /** Index into the matte set the preview resolves for this request. */
  frameIndex: number;
}

export interface MatteSetPlan extends MatteSetMeta {
  clipIds: string[];
  requests: MatteFrameRequest[];
}

/**
 * Canonical matte mask for `details.masks`.
 *
 * It deliberately has NO `enabled` key: the browser treats such an entry as
 * inactive (the subject canvas already applies the matte), while the native
 * evaluator processes every entry whose `enabled` is not `false`. That is what
 * prevents the preview from applying the mask twice.
 */
export function canonicalMatteMask(meta: {
  setId: string;
  version: number;
  width: number;
  height: number;
}): Record<string, unknown> {
  return {
    id: `matte-${meta.setId}`,
    type: "matte",
    combine: "lighten",
    opacity: 1,
    inverted: false,
    feather: 0,
    x: 0.5,
    y: 0.5,
    width: 0,
    height: 0,
    rotation: 0,
    cornerRadius: 0,
    points: [],
    matteSetId: meta.setId,
    matteVersion: meta.version,
    matteTimeDomain: "source",
    matteWidth: meta.width,
    matteHeight: meta.height,
    matteFormat: "r8",
    matteAlpha: "coverage",
    missingMatte: "fail",
  };
}

/** Source timestamps the native evaluator requests, in output-frame order. */
export function nativeMatteRequestsForClip(
  clip: MatteClipTiming,
  meta: MatteSetMeta,
  window: MatteExportWindow,
): MatteFrameRequest[] {
  const out: MatteFrameRequest[] = [];
  const fps = window.fps;
  if (!(fps > 0) || window.totalFrames <= 0) return out;
  for (let i = 0; i < window.totalFrames; i++) {
    const timelineMs = ((window.startFrame + i) / fps) * 1000;
    if (timelineMs < clip.display.from || timelineMs >= clip.display.to) continue;
    const clipMs = timelineMs - clip.display.from;
    const times = resolveMaskTimes({
      clipMs,
      timelineMs,
      trim: clip.trim,
      details: clip.details,
      speedTrack: clip.speedTrack,
    });
    out.push({
      ptsUs: Math.round(times.sourceMs * 1000),
      frameIndex: matteFrameIndexFromSourceMs(
        times.sourceMs,
        clip.trim.from,
        meta.fps,
        meta.totalFrames,
      ),
    });
  }
  return out;
}

/**
 * Merge every clip that references `meta.setId` into one staged set.
 *
 * Native accepts one version per set per export, so a version disagreement is
 * a hard error here rather than a render-time surprise. Two clips may legitimately
 * request the same timestamp (shared trim); they must agree on the alpha frame
 * or the preview has already lost parity with the model.
 */
export function planMatteSet(
  clips: MatteClipTiming[],
  meta: MatteSetMeta,
  window: MatteExportWindow,
): MatteSetPlan {
  if (!(meta.fps > 0) || meta.totalFrames <= 0) {
    throw new Error(`matte set '${meta.setId}' has an invalid frame clock`);
  }
  if (!(meta.width > 0) || !(meta.height > 0)) {
    throw new Error(`matte set '${meta.setId}' has invalid analysis dimensions`);
  }
  const clipIds: string[] = [];
  const byPts = new Map<number, number>();
  for (const clip of clips) {
    if (clip.setId !== meta.setId) continue;
    if (clip.version !== meta.version) {
      throw new Error(
        `clip '${clip.clipId}' references matte set '${meta.setId}' v${clip.version}, but the ` +
          `loaded set is v${meta.version}`,
      );
    }
    clipIds.push(clip.clipId);
    for (const req of nativeMatteRequestsForClip(clip, meta, window)) {
      const existing = byPts.get(req.ptsUs);
      if (existing !== undefined && existing !== req.frameIndex) {
        throw new Error(
          `matte set '${meta.setId}' request ${req.ptsUs}us resolves to frame ${req.frameIndex} ` +
            `for clip '${clip.clipId}' but frame ${existing} for another clip`,
        );
      }
      byPts.set(req.ptsUs, req.frameIndex);
    }
  }
  const requests = Array.from(byPts, ([ptsUs, frameIndex]) => ({ ptsUs, frameIndex })).sort(
    (a, b) => a.ptsUs - b.ptsUs,
  );
  return { ...meta, clipIds, requests };
}

/** Base64 for an alpha buffer without spreading megabytes of arguments. */
export function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}
