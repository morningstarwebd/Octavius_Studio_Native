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
