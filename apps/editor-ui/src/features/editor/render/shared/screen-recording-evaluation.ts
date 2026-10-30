/**
 * Screen-recording evaluator cache.
 *
 * The recordly module's `createRecordlyEvaluator` builds a 60 Hz camera track
 * once per (data, duration, geometry) triple. That track is the expensive
 * part, so it must NOT be rebuilt for every rendered frame or every parity
 * sample. This module keeps a small, bounded cache of built tracks keyed by a
 * stable signature of the clip's recordly data plus the resolved geometry, and
 * hands back an evaluator that samples the cached track.
 *
 * The camera/cursor math itself always comes from the recordly module; this
 * file only caches and reuses it — it never reimplements any of it.
 */

import { buildCameraTrack, type CameraGeometry, type CameraTrack } from "../../recordly";
import type {
  RecordlyCameraFrame,
  RecordlyClipData,
  RecordlyCursorFrame,
} from "../../recordly";
import {
  createRecordlyEvaluator,
  readRecordlyData,
  resolveCameraGeometry,
  type RecordlyEvaluator,
} from "../../recordly";
import type { EvaluatedScreenRecording } from "./evaluated-scene";
import type { EvaluableClip, EvaluationInput } from "./evaluation-input";

/** Hard ceiling on distinct cached tracks so long sessions cannot leak memory. */
const MAX_CACHED_TRACKS = 24;

interface TrackCacheEntry {
  track: CameraTrack;
  /** Insertion order counter used for FIFO eviction. */
  seq: number;
}

let cacheSeq = 0;
const trackCache = new Map<string, TrackCacheEntry>();

/**
 * Build a stable cache key from the geometry-affecting parts of the recordly
 * data. `durationMs` and the full camera/cursor/appearance payload influence the
 * track; capture/caption/webcam fields do not, so they are excluded to keep the
 * key small and avoid churn when only captions change.
 */
export function screenRecordingTrackSignature(
  data: RecordlyClipData,
  durationMs: number,
  geometry: CameraGeometry,
): string {
  return [
    durationMs,
    geometry.stageWidth,
    geometry.stageHeight,
    geometry.maskX,
    geometry.maskY,
    geometry.maskWidth,
    geometry.maskHeight,
    JSON.stringify(data.camera),
    JSON.stringify(data.cursor),
    JSON.stringify(data.appearance),
    data.enabled ? "1" : "0",
  ].join("|");
}

function getOrCreateTrack(
  key: string,
  data: RecordlyClipData,
  durationMs: number,
  geometry: CameraGeometry,
): CameraTrack {
  const existing = trackCache.get(key);
  if (existing) return existing.track;
  const track = buildCameraTrack(data.camera, data.cursor, durationMs, geometry);
  trackCache.set(key, { track, seq: ++cacheSeq });
  if (trackCache.size > MAX_CACHED_TRACKS) {
    // Evict the oldest insertion (Map preserves insertion order).
    const oldest = trackCache.keys().next();
    if (!oldest.done) trackCache.delete(oldest.value);
  }
  return track;
}

/**
 * Return an evaluator that samples a cached camera track. Repeated calls with
 * the same signature reuse the track, so the 60 Hz build happens once while the
 * returned evaluator is cheap to construct per frame.
 */
export function getScreenRecordingEvaluator(
  data: RecordlyClipData,
  durationMs: number,
  geometry: CameraGeometry,
  viewportWidth: number,
): RecordlyEvaluator {
  const key = screenRecordingTrackSignature(data, durationMs, geometry);
  const track = getOrCreateTrack(key, data, durationMs, geometry);
  return createRecordlyEvaluator(data, durationMs, {
    geometry,
    viewportWidth,
    cameraTrack: track,
  });
}

/** Test seam: drop all cached tracks. */
export function __resetScreenRecordingTrackCache(): void {
  trackCache.clear();
  cacheSeq = 0;
}

/** Native pixel size of the recording, preferring the capture metadata. */
export function resolveRecordingVideoSize(
  data: RecordlyClipData,
  details: Record<string, unknown> | undefined,
): { width: number; height: number } {
  const capture = data.capture;
  if (capture && capture.captureWidth > 0 && capture.captureHeight > 0) {
    return { width: capture.captureWidth, height: capture.captureHeight };
  }
  const width = Number(details?.width) || 0;
  const height = Number(details?.height) || 0;
  if (width > 0 && height > 0) return { width, height };
  return { width: data.capture?.captureWidth || width || 1920, height: data.capture?.captureHeight || height || 1080 };
}

export interface ScreenRecordingSceneEvaluation {
  camera: RecordlyCameraFrame;
  cursor: RecordlyCursorFrame | null;
  geometry: CameraGeometry;
}

/**
 * Sample the screen-recording camera and cursor for a clip at CLIP-LOCAL time.
 *
 * `clipLocalMs` is playhead relative to the clip's display start — the same
 * domain every other per-frame consumer uses (see engine/clip-time.ts). Returns
 * `null` when the clip has no recordly data so callers can leave the frame
 * untouched.
 */
export function evaluateScreenRecordingScene(input: {
  data: RecordlyClipData;
  clipLocalMs: number;
  durationMs: number;
  stageWidth: number;
  stageHeight: number;
  videoWidth: number;
  videoHeight: number;
}): ScreenRecordingSceneEvaluation {
  const { data, clipLocalMs, durationMs, stageWidth, stageHeight, videoWidth, videoHeight } = input;
  const geometry = resolveCameraGeometry(
    data.appearance,
    stageWidth,
    stageHeight,
    videoWidth,
    videoHeight,
  );
  const evaluator = getScreenRecordingEvaluator(data, durationMs, geometry, stageWidth);
  const frame = evaluator.evaluate(clipLocalMs);
  return { camera: frame.camera, cursor: frame.cursor, geometry };
}

/**
 * Canonical screen-recording evaluation for the preview/export parity path.
 *
 * Derives clip-local, display-relative time and the stage/video geometry from
 * the engine clip and delegates all camera/cursor maths to the recordly module
 * via `evaluateScreenRecordingScene`, so preview and export can never drift.
 * Returns `null` for clips with no recordly data, keeping those clips byte-
 * identical to the pre-feature output.
 *
 * Lives here (rather than in `preview-evaluation.ts`) because that file is
 * already over the 400-line soft cap; this keeps the oversized file from
 * growing while still giving it a single thin call site.
 */
export function evaluateScreenRecordingForClip(
  clip: EvaluableClip,
  timeMs: number,
  input: EvaluationInput,
): EvaluatedScreenRecording | null {
  const data = readRecordlyData(clip.details);
  if (!data) return null;
  const durationMs = Math.max(0, (clip.display?.to ?? 0) - (clip.display?.from ?? 0));
  const clipLocalMs = Math.max(0, Math.min(durationMs, timeMs - (clip.display?.from ?? 0)));
  const video = resolveRecordingVideoSize(data, clip.details);
  return evaluateScreenRecordingScene({
    data,
    clipLocalMs,
    durationMs,
    stageWidth: input.width,
    stageHeight: input.height,
    videoWidth: video.width,
    videoHeight: video.height,
  });
}
