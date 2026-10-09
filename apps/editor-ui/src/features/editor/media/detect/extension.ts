/**
 * media/detect/extension.ts
 *
 * Extension-based hints. Never authoritative — used only to seed expectations
 * before magic-byte / deep probing, and to pick a media kind for images the
 * browser can open without a container parser. Container detection by magic
 * bytes always takes precedence.
 */

import type { MediaContainerId } from "../types";
/**
 * The media family an extension implies.
 *
 * Declared here rather than in a shared `kinds.ts`: the browser importer that
 * derived a kind from a container plus its streams is gone, and with native
 * import the authoritative kind comes back as `ImportResult.kind`
 * (ffprobe-derived). All this table needs is the extension-family hint.
 */
export type MediaKind = "video" | "audio" | "image" | "text";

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
  bwf: { container: "bwf", kind: "audio" },
  pcm: { container: "pcm", kind: "audio" },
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
  dts: { container: "dts", kind: "audio" },
  ape: { container: "ape", kind: "audio" },
  au: { container: "au", kind: "audio" },
  snd: { container: "au", kind: "audio" },
  amr: { container: "amr", kind: "audio" },
  mid: { container: "mid", kind: "audio" },
  midi: { container: "midi", kind: "audio" },

  // Video: 3GPP and the remaining elementary-stream spellings.
  "3gp": { container: "3gp", kind: "video" },
  "3g2": { container: "3gp", kind: "video" },
  qt: { container: "mov", kind: "video" },
  divx: { container: "avi", kind: "video" },
  m1v: { container: "mpeg", kind: "video" },
  m2v: { container: "mpeg", kind: "video" },
  mpe: { container: "mpeg", kind: "video" },
  y4m: { container: "mpeg", kind: "video" },

  // Images
  jpg: { container: "jpeg", kind: "image" },
  jpeg: { container: "jpeg", kind: "image" },
  png: { container: "png", kind: "image" },
  webp: { container: "webp", kind: "image" },
  bmp: { container: "bmp", kind: "image" },
  tif: { container: "tiff", kind: "image" },
  tiff: { container: "tiff", kind: "image" },
  avif: { container: "avif", kind: "image" },
  heic: { container: "heic", kind: "image" },
  heif: { container: "heic", kind: "image" },
  jxl: { container: "jxl", kind: "image" },
  // SVG has no container signature to detect — it is XML text — so the hint
  // reports `unknown` and the deep probe supplies the truth. The KIND is what
  // matters here and it is correct, so the clip is placed on a video track and
  // is rasterised by the native decoder.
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
