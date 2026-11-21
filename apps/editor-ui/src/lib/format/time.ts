/**
 * Shared time-formatting functions.
 *
 * These are deliberately SEPARATE functions: the call sites have different
 * display contracts (frame timecode, hundredths, rounded seconds, etc.).
 * Each implementation is copied verbatim from its original owner so migration
 * cannot change what the user sees.
 */

const pad2 = (n: number): string => String(n).padStart(2, "0");

/** Canonical editor timecode HH:MM:SS:FF from milliseconds. */
export function formatTimecode(ms: number, fps: number): string {
  const safeFps = fps > 0 && Number.isFinite(fps) ? fps : 30;
  const totalMs = Math.max(0, Math.floor(ms));
  const totalFrames = Math.floor((totalMs / 1000) * safeFps);
  const frame = totalFrames % Math.max(1, Math.round(safeFps));
  const totalSeconds = Math.floor(totalMs / 1000);
  const seconds = totalSeconds % 60;
  const minutes = Math.floor(totalSeconds / 60) % 60;
  const hours = Math.floor(totalSeconds / 3600);
  return `${pad2(hours)}:${pad2(minutes)}:${pad2(seconds)}:${pad2(frame)}`;
}

/** Frame-derived HH:MM:SS:FF used by the audio transport strip. */
export function formatAudioTimecode(ms: number, fps: number): string {
  let safeMs = ms;
  if (!Number.isFinite(safeMs) || safeMs < 0) safeMs = 0;
  const safeFps = Math.max(1, Math.round(fps));
  const totalFrames = Math.floor((safeMs / 1000) * safeFps);
  const ff = totalFrames % safeFps;
  const totalSeconds = Math.floor(totalFrames / safeFps);
  const ss = totalSeconds % 60;
  const mm = Math.floor(totalSeconds / 60) % 60;
  const hh = Math.floor(totalSeconds / 3600);
  return `${pad2(hh)}:${pad2(mm)}:${pad2(ss)}:${pad2(ff)}`;
}

/** HH:MM:SS:FF from an absolute frame number (Source monitor). */
export function formatFrameTimecode(frame: number, fps: number): string {
  const timecodeFps = Math.max(1, Math.round(fps));
  const seconds = Math.floor(frame / timecodeFps);
  return [
    Math.floor(seconds / 3600),
    Math.floor((seconds % 3600) / 60),
    seconds % 60,
    frame % timecodeFps,
  ].map((field) => String(field).padStart(2, "0")).join(":");
}

/** M:SS.hh (hundredths), minutes not padded — silence analysis. */
export function formatTimeHundredths(ms: number): string {
  const totalSec = ms / 1000;
  const min = Math.floor(totalSec / 60);
  const sec = Math.floor(totalSec % 60);
  const millis = Math.floor((totalSec % 1) * 100);
  return `${min}:${sec.toString().padStart(2, "0")}.${millis.toString().padStart(2, "0")}`;
}

/** MM:SS.hh (hundredths), minutes padded — caption review. */
export function formatTimeZeroPadded(ms: number): string {
  const totalSec = ms / 1000;
  const min = Math.floor(totalSec / 60);
  const sec = Math.floor(totalSec % 60);
  const ms2 = Math.floor((totalSec % 1) * 100);
  return `${String(min).padStart(2, "0")}:${String(sec).padStart(2, "0")}.${String(ms2).padStart(2, "0")}`;
}

/** M:SS with rounded seconds — export progress. */
export function formatTimeSeconds(ms: number): string {
  const totalSec = Math.round(ms / 1000);
  const min = Math.floor(totalSec / 60);
  const sec = totalSec % 60;
  return `${min}:${String(sec).padStart(2, "0")}`;
}

/** M:SS or null for missing/zero — media search result cards. */
export function formatDurationSeconds(ms?: number): string | null {
  if (!ms || ms <= 0) return null;
  const totalSec = Math.round(ms / 1000);
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

/** "Frame X / Y". */
export function formatFrameCount(frame: number, total: number): string {
  return `Frame ${frame} / ${total}`;
}

/** "Just now" / "3m ago" / "2h ago" / "5d ago". */
export function formatRelativeTime(unixMs: number): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - unixMs) / 1000));
  if (diffSec < 60) return "Just now";
  const diffMin = Math.floor(diffSec / 60);
  if (diffMin < 60) return `${diffMin}m ago`;
  const diffHours = Math.floor(diffMin / 60);
  if (diffHours < 24) return `${diffHours}h ago`;
  const diffDays = Math.floor(diffHours / 24);
  return `${diffDays}d ago`;
}

/** Seconds with exactly three decimals, no unit suffix. */
export function formatSecondsFixed(ms: number): string {
  return (ms / 1000).toFixed(3);
}

/** Seconds with exactly three decimals and an "s" suffix. */
export function formatSecondsSuffixed(ms: number): string {
  return `${(ms / 1000).toFixed(3)}s`;
}

/** M:SS.mmm with the seconds field zero-padded to 6 characters — audio toolbar. */
export function formatAudioDuration(ms: number): string {
  const s = ms / 1000;
  const m = Math.floor(s / 60);
  return `${m}:${(s - m * 60).toFixed(3).padStart(6, "0")}`;
}
