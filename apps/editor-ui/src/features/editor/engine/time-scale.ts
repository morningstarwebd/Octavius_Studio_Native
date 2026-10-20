/**
 * engine/time-scale.ts — SHARED TIME CONVERSION UTILITIES
 *
 * This module provides a single source of truth for all time ↔ pixel conversions
 * used throughout the timeline, ruler, playhead, and player components.
 *
 * TIME INVARIANT: All internal time is stored in milliseconds (ms).
 * - clip.display.from / to = timeline position in ms
 * - clip.trim.from / to = source media position in ms
 * - sequence.duration = total timeline length in ms
 * - Frame conversion: frame = (ms / 1000) * fps
 *
 * MIXED FPS: A 24fps clip on a 30fps timeline preserves its real-time duration.
 * A 5-second clip is always 5 seconds (5000ms) regardless of timeline FPS.
 * The frame count changes: 5000/1000*30=150 frames on 30fps, 5000/1000*24=120 frames on 24fps.
 */

export const DEFAULT_FPS = 30;

// ─── Primary conversions (seconds-based, preferred) ────────────────────────────

/**
 * Convert seconds to pixel position at given zoom.
 * @param sec - Time in seconds
 * @param pixelsPerSecond - Pixels per second (zoom level)
 */
export const secondsToPx = (sec: number, pixelsPerSecond: number): number => {
  return sec * pixelsPerSecond;
};

/**
 * Convert pixel position to seconds at given zoom.
 * @param px - Position in pixels
 * @param pixelsPerSecond - Pixels per second (zoom level)
 */
export const pxToSeconds = (px: number, pixelsPerSecond: number): number => {
  return pixelsPerSecond > 0 ? px / pixelsPerSecond : 0;
};

/**
 * Conform a source frame to timeline time.
 * Handles mixed FPS: a 60fps source on a 30fps timeline maps each source frame
 * to the correct real-time position.
 * @param sourceFrame - Frame number in source media
 * @param sourceFps - Source media frame rate
 * @returns Time in milliseconds
 */
export const sourceFrameToMs = (sourceFrame: number, sourceFps: number): number => {
  return (sourceFrame / sourceFps) * 1000;
};

/**
 * Convert timeline time to the corresponding source frame number.
 * @param timeMs - Time in milliseconds
 * @param sourceFps - Source media frame rate
 * @returns Source frame number
 */
export const msToSourceFrame = (timeMs: number, sourceFps: number): number => {
  return Math.round((timeMs / 1000) * sourceFps);
};

/**
 * Conform a timeline frame to the equivalent source frame for a given clip.
 * This is the key function for mixed FPS playback.
 * @param timelineFrame - Frame number on the timeline
 * @param timelineFps - Timeline frame rate (e.g., 30)
 * @param sourceFps - Source media frame rate (e.g., 24, 60)
 * @returns Source frame number
 */
export const conformFrame = (
  timelineFrame: number,
  timelineFps: number,
  sourceFps: number
): number => {
  const timeSec = timelineFrame / timelineFps;
  return Math.round(timeSec * sourceFps);
};

// ─── Millisecond-based conversions (backward compatible) ───────────────────────

/**
 * Convert milliseconds to pixels
 * @param ms - Time in milliseconds
 * @param pixelsPerMs - Pixels per millisecond (zoom level)
 */
export const msToPx = (ms: number, pixelsPerMs: number): number => {
  return ms * pixelsPerMs;
};

/**
 * Convert pixels to milliseconds
 * @param px - Position in pixels
 * @param pixelsPerMs - Pixels per millisecond (zoom level)
 */
export const pxToMs = (px: number, pixelsPerMs: number): number => {
  return pixelsPerMs > 0 ? px / pixelsPerMs : 0;
};

/**
 * Convert milliseconds to frame number
 * @param ms - Time in milliseconds
 * @param fps - Frames per second (default: 30)
 */
export const msToFrame = (ms: number, fps: number = DEFAULT_FPS): number => {
  return Math.round((ms / 1000) * fps);
};

/**
 * Convert frame number to milliseconds
 * @param frame - Frame number
 * @param fps - Frames per second (default: 30)
 */
export const frameToMs = (frame: number, fps: number = DEFAULT_FPS): number => {
  return (frame / fps) * 1000;
};

/**
 * Convert pixels to frame number
 * @param px - Position in pixels
 * @param pixelsPerMs - Pixels per millisecond (zoom level)
 * @param fps - Frames per second (default: 30)
 */
export const pxToFrame = (px: number, pixelsPerMs: number, fps: number = DEFAULT_FPS): number => {
  const ms = pxToMs(px, pixelsPerMs);
  return msToFrame(ms, fps);
};

/**
 * Convert frame number to pixels
 * @param frame - Frame number
 * @param pixelsPerMs - Pixels per millisecond (zoom level)
 * @param fps - Frames per second (default: 30)
 */
export const frameToPx = (frame: number, pixelsPerMs: number, fps: number = DEFAULT_FPS): number => {
  const ms = frameToMs(frame, fps);
  return msToPx(ms, pixelsPerMs);
};

/**
 * Calculate pixelsPerMs from zoom level.
 * Zoom level = pixels per 100ms (legacy convention).
 * @param zoom - Zoom level (e.g., 0.1 = 100 pixels per second)
 */
export const zoomToPixelsPerMs = (zoom: number): number => {
  return zoom / 10;
};

// ─── Zoom bounds and Fit ──────────────────────────────────────────────────────

/**
 * Zoom bounds.
 *
 * Zoom is "pixels per 100 ms", so `pixelsPerSecond = zoom × 100` (see
 * {@link zoomToPixelsPerMs}). The upper bound therefore has to be large
 * enough for a Fit to be representable: a 10 s project fitted into 2000 px
 * needs `zoom = 20 / 10 = 2`, i.e. 200 px/s.
 */
export const ZOOM_MIN = 0.01;
/** 100 ⇒ 10 000 pixels per second. */
export const ZOOM_MAX = 100;

/**
 * Target width (px) the Fit action aims for.
 *
 * The timeline viewport is wider than this on a large monitor, so a Fit is
 * "the whole duration at a readable scale", not "the exact viewport width".
 */
export const ZOOM_FIT_TARGET_PX = 2000;

/**
 * The zoom that fits `durationMs` into `targetWidthPx`.
 *
 * The zoom model is `pixelsPerSecond = zoom × 100`, and a span of
 * `durationSeconds` occupies `durationSeconds × pixelsPerSecond` pixels, so:
 *
 * ```text
 * targetWidthPx = durationSeconds × zoom × 100
 *              ⇒ zoom = targetWidthPx / (100 × durationSeconds)
 * ```
 *
 * The retired formula divided by `1000` instead of `100`, which made the
 * resulting span a constant 200 px regardless of the duration — the whole
 * project fitted into a sliver of the viewport, ten times too far out.
 */
export function fitZoom(durationMs: number, targetWidthPx: number = ZOOM_FIT_TARGET_PX): number {
	const durationSeconds = durationMs / 1000;
	if (!Number.isFinite(durationSeconds) || durationSeconds <= 0) return ZOOM_MIN;
	const zoom = targetWidthPx / (100 * durationSeconds);
	return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, zoom));
}

/**
 * The pixel span a duration occupies at a given zoom.
 *
 * The inverse of {@link fitZoom}: `durationSeconds × zoom × 100`.
 */
export function zoomSpanPx(durationMs: number, zoom: number): number {
	return (durationMs / 1000) * zoom * 100;
}

// ─── Display formatting ───────────────────────────────────────────────────────

/**
 * Format milliseconds as MM:SS.FF display string.
 * @param ms - Time in milliseconds
 * @param fps - Frames per second for frame display (default: 30)
 */
export const msToDisplayTime = (ms: number, fps: number = DEFAULT_FPS): string => {
  const totalSeconds = ms / 1000;
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = Math.floor(totalSeconds % 60);
  const frame = Math.round((totalSeconds % 1) * fps);
  return `${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}.${frame.toString().padStart(2, "0")}`;
};

/**
 * Format seconds as MM:SS display string.
 * @param sec - Time in seconds
 */
export const secondsToDisplayTime = (sec: number): string => {
  const minutes = Math.floor(sec / 60);
  const seconds = Math.floor(sec % 60);
  return `${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}`;
};
