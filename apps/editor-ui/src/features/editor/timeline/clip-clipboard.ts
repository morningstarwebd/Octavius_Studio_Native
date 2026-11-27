import type { Clip } from "../engine/engine-core";

let buffer: Clip[] | null = null;
const listeners = new Set<() => void>();

export function subscribeClipboard(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
function notify(): void { listeners.forEach((l) => l()); }

export function setClipboard(clips: Clip[]) {
  buffer = clips.length > 0 ? JSON.parse(JSON.stringify(clips)) : null;
  notify();
}

export function getClipboard(): Clip[] | null {
  return buffer ? JSON.parse(JSON.stringify(buffer)) : null;
}

export function hasClipboard(): boolean {
  return buffer !== null && buffer.length > 0;
}

export function clearClipboard() {
  buffer = null;
  notify();
}
