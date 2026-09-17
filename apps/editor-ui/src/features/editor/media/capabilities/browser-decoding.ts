/**
 * media/capabilities/browser-decoding.ts
 *
 * Runtime browser decode detection via HTMLMediaElement.canPlayType(). The
 * static profile table seeds expectations; this runtime check overrides them
 * per-session because browser support differs (Safari HEVC, Chrome H.264/AV1,
 * Firefox Opus, etc.). Never hardcode assumptions — probe at runtime.
 */

import type { MediaCodecId, MediaContainerId } from "../types";

export interface BrowserDecodeMatrix {
  (container: MediaContainerId, codec: MediaCodecId): boolean | null;
}

const MIME_STRINGS: Readonly<Partial<Record<MediaCodecId, Readonly<Partial<Record<MediaContainerId, string>>>>>> = {
  h264: { mp4: 'video/mp4; codecs="avc1.42E01E"', mov: 'video/mp4; codecs="avc1.42E01E"', "mpeg-ts": 'video/mp2t; codecs="avc1.42E01E"', "m2ts": 'video/mp2t; codecs="avc1.42E01E"' },
  hevc: { mp4: 'video/mp4; codecs="hvc1.1.6.L93.B0"', mov: 'video/mp4; codecs="hvc1.1.6.L93.B0"', "m2ts": 'video/mp2t; codecs="hvc1.1.6.L93.B0"' },
  av1: { mp4: 'video/mp4; codecs="av01.0.08M.08"', webm: 'video/webm; codecs="av01.0.08M.08"', mkv: 'video/webm; codecs="av01.0.08M.08"' },
  vp8: { webm: 'video/webm; codecs="vp8"', mkv: 'video/webm; codecs="vp8"' },
  vp9: { webm: 'video/webm; codecs="vp9"', mkv: 'video/webm; codecs="vp9"' },
  theora: { ogv: 'video/ogg; codecs="theora"', ogg: 'video/ogg; codecs="theora"' },
  aac: { mp4: 'audio/mp4; codecs="mp4a.40.2"', aac: "audio/aac" },
  mp3: { mp3: "audio/mpeg" },
  pcm: { wav: "audio/wav" },
  flac: { flac: "audio/flac" },
  opus: { opus: "audio/ogg; codecs=opus", ogg: "audio/ogg; codecs=opus", webm: "audio/webm; codecs=opus" },
  vorbis: { ogg: "audio/ogg; codecs=vorbis", webm: "audio/webm; codecs=vorbis" },
  vtt: { webm: "text/vtt" },
  unknown: {},
};

const UNSUPPORTED_ALWAYS: ReadonlySet<MediaCodecId> = new Set<MediaCodecId>([
  "prores",
  "dnxhd",
  "dnxhr",
  "cineform",
  "animation",
  "jpeg2000",
  "rawvideo",
  "vc1",
  "wmv3",
  "huffyuv",
  "utvideo",
  "avc-intra",
  "mpeg2",
  "mpeg4",
  "mjpeg",
  "ac3",
  "eac3",
  "wma",
  "dts",
  "truehd",
  "alac",
  "mov_text",
  "srt",
  "ass",
]);

let cachedMatrix: BrowserDecodeMatrix | null = null;
let cachePromise: Promise<BrowserDecodeMatrix> | null = null;

function hasDom(): boolean {
  return typeof document !== "undefined" && typeof document.createElement === "function";
}

function canPlay(container: MediaContainerId, codec: MediaCodecId): boolean | null {
  if (!hasDom()) return null;
  const mime = MIME_STRINGS[codec]?.[container];
  if (!mime) return null;
  try {
    const video = document.createElement("video");
    const result = video.canPlayType(mime);
    if (result === "probably") return true;
    if (result === "maybe") return true;
    if (result === "") return false;
    return false;
  } catch {
    return null;
  }
}

function buildMatrix(): BrowserDecodeMatrix {
  const cache = new Map<string, boolean | null>();
  return (container: MediaContainerId, codec: MediaCodecId): boolean | null => {
    const key = `${container}:${codec}`;
    const hit = cache.get(key);
    if (hit !== undefined) return hit;
    let result: boolean | null;
    if (UNSUPPORTED_ALWAYS.has(codec)) {
      result = false;
    } else {
      result = canPlay(container, codec);
    }
    cache.set(key, result);
    return result;
  };
}

/** Get (cached) the runtime decode matrix for this session. */
export function getBrowserDecodeMatrix(): BrowserDecodeMatrix {
  if (!cachedMatrix) cachedMatrix = buildMatrix();
  return cachedMatrix;
}

/** Async variant, safe to await at app start. */
export async function loadBrowserDecodeMatrix(): Promise<BrowserDecodeMatrix> {
  if (cachedMatrix) return cachedMatrix;
  if (!cachePromise) cachePromise = Promise.resolve().then(() => getBrowserDecodeMatrix());
  return cachePromise;
}

/** Feature detection for WebCodecs availability. */
export function isWebCodecsAvailable(): boolean {
  return (
    hasDom() &&
    typeof (window as unknown as Record<string, unknown>).VideoDecoder === "function" &&
    typeof (window as unknown as Record<string, unknown>).VideoEncoder === "function"
  );
}
