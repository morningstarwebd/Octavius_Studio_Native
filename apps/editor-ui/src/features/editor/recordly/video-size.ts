/**
 * Native pixel size of the screen-recording clip's source video.
 *
 * Prefers the capture metadata stamped at record time (`data.capture`),
 * falling back to the clip's `details.width/height`, then to 1920x1080.
 * Pure — no store, no clock; safe to call from any consumer.
 */

import type { RecordlyClipData } from "./types";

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
  return {
    width: data.capture?.captureWidth || width || 1920,
    height: data.capture?.captureHeight || height || 1080,
  };
}
