/**
 * media/kinds.ts
 *
 * High-level media kind, shared between detection and the pipeline.
 */

import type { MediaContainerId } from "./types";

export type MediaKind = "video" | "audio" | "image";

const IMAGE_CONTAINERS: ReadonlySet<MediaContainerId> = new Set<MediaContainerId>([
  "jpeg",
  "png",
  "apng",
  "webp",
  "bmp",
  "tiff",
]);

const AUDIO_CONTAINERS: ReadonlySet<MediaContainerId> = new Set<MediaContainerId>([
  "wav",
  "mp3",
  "aac",
  "ac3",
  "eac3",
  "aiff",
  "aifc",
  "flac",
  "ogg",
  "opus",
  "caf",
  "wma",
]);

/** Derive the high-level kind from a detected container. Falls back to video. */
export function deriveKindFromContainer(container: MediaContainerId): MediaKind {
  if (IMAGE_CONTAINERS.has(container)) return "image";
  if (AUDIO_CONTAINERS.has(container)) return "audio";
  return "video";
}
