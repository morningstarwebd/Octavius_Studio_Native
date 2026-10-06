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
  "gif",
  "avif",
  "heic",
  "jxl",
  "svg",
]);

// Every audio container the registry knows.
//
// This set decides which timeline track family an imported file may be placed
// on, so an omission here is not cosmetic: an audio format missing from it is
// routed to a video track, where the mixer never looks for it and the clip is
// silent no matter what the user does to it. `pcm`, `bwf`, `dts`, `ape`, `au`,
// `amr`, `mid` and `midi` were all missing, which is what made those formats
// appear to import and then do nothing.
const AUDIO_CONTAINERS: ReadonlySet<MediaContainerId> = new Set<MediaContainerId>([
  "wav",
  "bwf",
  "pcm",
  "mp3",
  "aac",
  "ac3",
  "eac3",
  "dts",
  "aiff",
  "aifc",
  "ape",
  "au",
  "amr",
  "mid",
  "midi",
  "flac",
  "ogg",
  "opus",
  "caf",
  "wma",
]);

/**
 * Derive the high-level kind from a detected container.
 *
 * Falls back to `video`. That default is deliberate and matches the native
 * engine: a file whose container was not identified is still worth placing on a
 * video track, because the native decoder decides whether it can be opened and
 * a decoder failing on an audio file is harmless whereas refusing to try is
 * not.
 */
export function deriveKindFromContainer(container: MediaContainerId): MediaKind {
  if (IMAGE_CONTAINERS.has(container)) return "image";
  if (AUDIO_CONTAINERS.has(container)) return "audio";
  return "video";
}

/**
 * Derive the kind from BOTH the container and what the file actually contains.
 *
 * A container alone is not sufficient, and the two formats where it fails are
 * exactly the ones a user is most likely to hand us:
 *
 * - **ISO-BMFF carries both.** `.m4a` and `.m4b` are `mp4` containers holding
 *   audio only. Classifying by container put every M4A on a video track, where
 *   the mixer never looks for it, so the clip imported, appeared in the bin,
 *   accepted every audio effect the editor offers — and was silent.
 * - **Matroska carries both.** A `.mkv` with one audio track and no video track
 *   has the same problem.
 *
 * Streams are the authority when there are any, because they are read from the
 * file rather than inferred from its name. The container is the fallback, and
 * the file name is the last resort before assuming motion.
 *
 * The order of precedence is: real streams -> container -> file name -> video.
 */
export function deriveKind(input: {
  /** Stream kinds the probe actually found, if it got that far. */
  streamKinds?: readonly ("video" | "audio" | "image" | "subtitle")[];
  container?: MediaContainerId;
  /** The kind the extension hint suggested, if the file name is informative. */
  hintedKind?: MediaKind;
}): MediaKind {
  const streams = input.streamKinds ?? [];

  // A file with no picture stream is not a video clip, whatever it is called.
  // Subtitles never stand alone as media, so they do not make a file audio.
  const hasVideo = streams.includes("video") || streams.includes("image");
  const hasAudio = streams.includes("audio");
  if (!hasVideo && hasAudio) return "audio";
  if (hasVideo) return "video";
  if (streams.length > 0) return "video";

  // An unambiguous container settles it. An ambiguous one falls through to the
  // file name, which is the only remaining signal before assuming motion.
  if (input.container && !AMBIGUOUS_CONTAINERS.has(input.container)) {
    const fromContainer = deriveKindFromContainer(input.container);
    if (fromContainer !== "video") return fromContainer;
  }
  if (input.hintedKind) return input.hintedKind;
  if (input.container) return deriveKindFromContainer(input.container);
  return "video";
}

/**
 * Containers that hold both pictures and samples, so their id alone cannot
 * decide the kind.
 */
const AMBIGUOUS_CONTAINERS: ReadonlySet<MediaContainerId> = new Set<MediaContainerId>([
  "mp4",
  "mkv",
  "webm",
  "ogg",
  "unknown",
  "raw",
]);
