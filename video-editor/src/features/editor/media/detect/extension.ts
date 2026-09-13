/**
 * media/detect/extension.ts
 *
 * Extension-based hints. Never authoritative — used only to seed expectations
 * before magic-byte / deep probing, and to pick a media kind for images the
 * browser can open without a container parser. Container detection by magic
 * bytes always takes precedence.
 */

import type { MediaContainerId } from "../types";
import type { MediaKind } from "../kinds";

export interface ExtensionHint {
  container: MediaContainerId;
  kind: MediaKind;
}

const EXTENSION_HINTS: Record<string, ExtensionHint> = {
  // Video containers
  mp4: { container: "mp4", kind: "video" },
  m4v: { container: "mp4", kind: "video" },
  mov: { container: "mov", kind: "video" },
  mxf: { container: "mxf", kind: "video" },
  mkv: { container: "mkv", kind: "video" },
  webm: { container: "webm", kind: "video" },
  avi: { container: "avi", kind: "video" },
  mpg: { container: "mpeg", kind: "video" },
  mpeg: { container: "mpeg", kind: "video" },
  vob: { container: "vob", kind: "video" },
  ts: { container: "mpeg-ts", kind: "video" },
  mts: { container: "m2ts", kind: "video" },
  m2ts: { container: "m2ts", kind: "video" },
  flv: { container: "flv", kind: "video" },
  f4v: { container: "f4v", kind: "video" },
  wmv: { container: "wmv", kind: "video" },
  asf: { container: "asf", kind: "video" },
  ogv: { container: "ogv", kind: "video" },
  dv: { container: "dv", kind: "video" },
  dif: { container: "dv", kind: "video" },
  gif: { container: "gif", kind: "image" },
  apng: { container: "apng", kind: "image" },

  // Audio containers
  wav: { container: "wav", kind: "audio" },
  mp3: { container: "mp3", kind: "audio" },
  aac: { container: "aac", kind: "audio" },
  m4a: { container: "mp4", kind: "audio" },
  aiff: { container: "aiff", kind: "audio" },
  aif: { container: "aiff", kind: "audio" },
  aifc: { container: "aifc", kind: "audio" },
  flac: { container: "flac", kind: "audio" },
  ogg: { container: "ogg", kind: "audio" },
  oga: { container: "ogg", kind: "audio" },
  opus: { container: "opus", kind: "audio" },
  caf: { container: "caf", kind: "audio" },
  wma: { container: "wma", kind: "audio" },
  ac3: { container: "ac3", kind: "audio" },
  eac3: { container: "eac3", kind: "audio" },

  // Images
  jpg: { container: "jpeg", kind: "image" },
  jpeg: { container: "jpeg", kind: "image" },
  png: { container: "png", kind: "image" },
  webp: { container: "webp", kind: "image" },
  bmp: { container: "bmp", kind: "image" },
  tif: { container: "tiff", kind: "image" },
  tiff: { container: "tiff", kind: "image" },
  svg: { container: "unknown", kind: "image" },
};

/** Case-insensitive hint lookup. */
export function getExtensionHint(fileName: string): ExtensionHint | null {
  const dot = fileName.lastIndexOf(".");
  if (dot < 0) return null;
  const ext = fileName.slice(dot + 1).toLowerCase();
  return EXTENSION_HINTS[ext] ?? null;
}

/** Whether the extension is known to our hint table at all. */
export function isKnownExtension(fileName: string): boolean {
  return getExtensionHint(fileName) !== null;
}
