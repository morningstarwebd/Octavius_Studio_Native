import type { Clip } from "../engine/engine-core";

let buffer: Clip[] | null = null;

export function setClipboard(clips: Clip[]) {
  buffer = clips.length > 0 ? JSON.parse(JSON.stringify(clips)) : null;
}

export function getClipboard(): Clip[] | null {
  return buffer ? JSON.parse(JSON.stringify(buffer)) : null;
}

export function hasClipboard(): boolean {
  return buffer !== null && buffer.length > 0;
}

export function clearClipboard() {
  buffer = null;
}
