/** Time conversion helpers — single source of truth for ms ↔ frames. */

export function msToFrames(ms: number, fps: number): number {
  return Math.round((ms / 1000) * fps);
}

export function framesToMs(frames: number, fps: number): number {
  return (frames / fps) * 1000;
}

export function formatSrtTime(ms: number): string {
  // Round to whole milliseconds once, then decompose. Rounding the fractional
  // second independently could yield ",1000" without carrying into seconds
  // (e.g. 999.7 ms), which is not a valid SRT timestamp.
  const totalMs = Math.round(Math.max(0, ms));
  const millis = totalMs % 1000;
  const totalSec = Math.floor(totalMs / 1000);
  const hours = Math.floor(totalSec / 3600);
  const minutes = Math.floor((totalSec % 3600) / 60);
  const seconds = totalSec % 60;
  const pad = (n: number, w: number) => String(n).padStart(w, "0");
  return `${pad(hours, 2)}:${pad(minutes, 2)}:${pad(seconds, 2)},${pad(millis, 3)}`;
}

export function isNtscFps(fps: number): boolean {
  // 23.976 ≈ 24*1000/1001, 29.97 ≈ 30*1000/1001, 59.94 ≈ 60*1000/1001
  return Math.abs(fps - 23.976) < 0.01 || Math.abs(fps - 29.97) < 0.01 || Math.abs(fps - 59.94) < 0.01;
}

export function xmemlTimebase(fps: number): number {
  if (Math.abs(fps - 23.976) < 0.01) return 24;
  if (Math.abs(fps - 29.97) < 0.01) return 30;
  if (Math.abs(fps - 59.94) < 0.01) return 60;
  return Math.round(fps);
}
