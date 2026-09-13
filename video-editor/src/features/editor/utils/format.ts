/**
 * utils/format.ts — TIME DISPLAY FORMATTING
 *
 * All time values are in milliseconds internally.
 * These functions format them for display.
 */

/**
 * Convert milliseconds to MM:SS.FF display string.
 * @param ms - Time in milliseconds
 * @param fps - Frames per second for frame display (default: 30)
 * @returns Time in format MM:SS.FF
 */
export function formatTimelineUnit(ms?: number, fps: number = 30): string {
  if (!ms || ms < 0) return "00:00.00";
  const totalSeconds = ms / 1000;
  const mins = Math.floor(totalSeconds / 60);
  const secs = Math.floor(totalSeconds % 60);
  const frame = Math.round((totalSeconds % 1) * fps);
  return `${mins.toString().padStart(2, "0")}:${secs.toString().padStart(2, "0")}.${frame.toString().padStart(2, "0")}`;
}

/**
 * Format milliseconds to human-readable time string.
 * @param ms - Time in milliseconds
 * @param fps - Frames per second for frame display (default: 30)
 * @param includeFrames - Whether to show frame count for sub-second durations
 */
export function formatTimeToHumanReadable(
  ms: number,
  fps: number = 30,
  includeFrames = false
): string {
  if (!ms) return "00:00";

  if (ms < 1000) {
    if (includeFrames) {
      const frames = Math.floor((ms / 1000) * fps);
      return `${frames}f`;
    } else {
      const seconds = (ms / 1000).toFixed(1);
      return `${seconds}s`;
    }
  }

  const seconds = Math.floor(ms / 1000);
  if (seconds < 60) {
    return `${seconds}s`;
  }

  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    const remainingSeconds = seconds % 60;
    return `${minutes.toString().padStart(2, "0")}:${remainingSeconds.toString().padStart(2, "0")}`;
  }

  const hours = Math.floor(minutes / 60);
  const remainingMinutes = minutes % 60;
  const remainingSeconds = seconds % 60;

  return `${hours.toString().padStart(2, "0")}:${remainingMinutes.toString().padStart(2, "0")}:${remainingSeconds.toString().padStart(2, "0")}`;
}

/**
 * Convert milliseconds to HH:MM:SS display string.
 * @param ms - Time in milliseconds
 */
export function millisecondsToHHMMSS(ms: number): string {
  if (ms < 0) return "00:00:00";

  const totalSeconds = Math.floor(ms / 1000);
  const hours = Math.floor(totalSeconds / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;

  return `${hours.toString().padStart(2, "0")}:${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}`;
}
