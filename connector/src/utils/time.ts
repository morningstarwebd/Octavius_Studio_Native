/** Time conversion helpers — single source of truth for ms ↔ frames. */

export function msToFrames(ms: number, fps: number): number {
  return Math.round((ms / 1000) * fps);
}

export function framesToMs(frames: number, fps: number): number {
  return (frames / fps) * 1000;
}

export function formatSrtTime(ms: number): string {
  const totalSec = Math.max(0, ms) / 1000;
  const hours = Math.floor(totalSec / 3600);
  const minutes = Math.floor((totalSec % 3600) / 60);
  const seconds = Math.floor(totalSec % 60);
  const millis = Math.round((totalSec - Math.floor(totalSec)) * 1000);
  const pad = (n: number, w: number) => String(n).padStart(w, "0");
  return `${pad(hours, 2)}:${pad(minutes, 2)}:${pad(seconds, 2)},${pad(millis, 3)}`;
}

export function isNtscFps(fps: number): boolean {
  // 23.976 ≈ 24*1000/1001, 29.97 ≈ 30*1000/1001
  return Math.abs(fps - 23.976) < 0.01 || Math.abs(fps - 29.97) < 0.01;
}

export function xmemlTimebase(fps: number): number {
  if (Math.abs(fps - 23.976) < 0.01) return 24;
  if (Math.abs(fps - 29.97) < 0.01) return 30;
  return Math.round(fps);
}
