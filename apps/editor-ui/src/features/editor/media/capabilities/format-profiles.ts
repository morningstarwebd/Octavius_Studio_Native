/**
 * media/capabilities/format-profiles.ts
 *
 * Declarative capability data. This is the ONLY place formats are defined.
 * Adding a new codec/container means editing this table — never the pipeline,
 * the registry, or the strategy resolver. No `if (codec === ...)` anywhere.
 */

import type { MediaCodecId, MediaContainerId } from "../types";

export interface CodecProfile {
  codec: MediaCodecId;
  /** Containers this codec is expected inside. Empty = any container. */
  containers: readonly MediaContainerId[];
  browser: boolean;
  native: boolean;
  ffmpeg: boolean;
  exportable: boolean;
  proxiable: boolean;
  scrubbable: boolean;
}

export interface ContainerProfile {
  container: MediaContainerId;
  known: boolean;
  /** Whether a browser can plausibly play this container at all. */
  browserPlausible: boolean;
}

export const CODEC_PROFILES: readonly CodecProfile[] = [
  // Video codecs
  { codec: "h264", containers: ["mp4", "mov", "m2ts", "mpeg-ts", "mxf"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "hevc", containers: ["mp4", "mov", "m2ts", "mxf"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "av1", containers: ["mp4", "webm", "mkv"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "vp8", containers: ["webm", "mkv"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "vp9", containers: ["webm", "mkv"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "mpeg2", containers: ["mpeg", "vob", "mpeg-ts", "m2ts"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "mpeg4", containers: ["mp4", "avi", "mov"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "mjpeg", containers: ["avi", "mov", "mp4"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "prores", containers: ["mov", "mxf", "mkv"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "dnxhd", containers: ["mov", "mxf"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "dnxhr", containers: ["mov", "mxf"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "cineform", containers: ["mov", "avi", "mxf"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "animation", containers: ["mov", "avi"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "jpeg2000", containers: ["mov", "mxf", "mkv"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "rawvideo", containers: ["avi", "mov", "mkv", "raw"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "theora", containers: ["ogv", "ogg"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "vc1", containers: ["wmv", "asf", "mkv"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "wmv3", containers: ["wmv", "asf"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "huffyuv", containers: ["avi"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "utvideo", containers: ["avi", "mov", "mkv"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "avc-intra", containers: ["mxf", "mov"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "unknown", containers: [], browser: false, native: false, ffmpeg: true, exportable: false, proxiable: false, scrubbable: false },

  // Audio codecs
  { codec: "aac", containers: ["mp4", "mov", "m2ts", "aac"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "mp3", containers: ["mp3", "mp4", "mov"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "pcm", containers: ["wav", "mov", "aiff", "aifc", "caf", "mp4"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "flac", containers: ["flac", "ogg", "mov", "mkv"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "alac", containers: ["mp4", "mov"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "opus", containers: ["ogg", "opus", "webm", "mkv", "mp4"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "vorbis", containers: ["ogg", "ogv", "webm", "mkv"], browser: true, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "ac3", containers: ["ac3", "m2ts", "mpeg-ts", "mov", "mxf"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "eac3", containers: ["eac3", "m2ts", "mpeg-ts", "mov"], browser: false, native: true, ffmpeg: true, exportable: true, proxiable: true, scrubbable: true },
  { codec: "wma", containers: ["wma", "asf"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "dts", containers: ["mkv", "m2ts", "wav"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },
  { codec: "truehd", containers: ["m2ts", "mpeg-ts", "mkv"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: true, scrubbable: true },

  // Subtitle codecs (metadata only — not decoded into the timeline)
  { codec: "mov_text", containers: ["mp4", "mov"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: false, scrubbable: false },
  { codec: "srt", containers: ["mkv", "unknown"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: false, scrubbable: false },
  { codec: "ass", containers: ["mkv", "unknown"], browser: false, native: true, ffmpeg: true, exportable: false, proxiable: false, scrubbable: false },
  { codec: "vtt", containers: ["webm", "unknown"], browser: true, native: true, ffmpeg: true, exportable: false, proxiable: false, scrubbable: false },
];

const CODEC_PROFILE_BY_ID: ReadonlyMap<MediaCodecId, CodecProfile> = new Map(
  CODEC_PROFILES.map((p) => [p.codec, p]),
);

export const CONTAINER_PROFILES: readonly ContainerProfile[] = [
  { container: "mp4", known: true, browserPlausible: true },
  { container: "mov", known: true, browserPlausible: true },
  { container: "webm", known: true, browserPlausible: true },
  { container: "mkv", known: true, browserPlausible: false },
  { container: "mxf", known: true, browserPlausible: false },
  { container: "avi", known: true, browserPlausible: false },
  { container: "mpeg", known: true, browserPlausible: false },
  { container: "mpeg-ts", known: true, browserPlausible: true },
  { container: "m2ts", known: true, browserPlausible: true },
  { container: "flv", known: true, browserPlausible: false },
  { container: "f4v", known: true, browserPlausible: false },
  { container: "wmv", known: true, browserPlausible: false },
  { container: "asf", known: true, browserPlausible: false },
  { container: "vob", known: true, browserPlausible: false },
  { container: "ogg", known: true, browserPlausible: true },
  { container: "ogv", known: true, browserPlausible: true },
  { container: "dv", known: true, browserPlausible: false },
  { container: "gif", known: true, browserPlausible: true },
  { container: "apng", known: true, browserPlausible: true },
  { container: "wav", known: true, browserPlausible: true },
  { container: "mp3", known: true, browserPlausible: true },
  { container: "aac", known: true, browserPlausible: false },
  { container: "ac3", known: true, browserPlausible: false },
  { container: "eac3", known: true, browserPlausible: false },
  { container: "aiff", known: true, browserPlausible: true },
  { container: "aifc", known: true, browserPlausible: true },
  { container: "flac", known: true, browserPlausible: true },
  { container: "caf", known: true, browserPlausible: false },
  { container: "opus", known: true, browserPlausible: true },
  { container: "wma", known: true, browserPlausible: false },
  // Raw and broadcast PCM, Broadcast Wave, and the codecs the in-process
  // symphonia reader does not carry but the native ffmpeg decoder does. They are
  // recognised rather than absent, which is what stops the pipeline from
  // deciding they are unusable media.
  { container: "pcm", known: true, browserPlausible: false },
  { container: "bwf", known: true, browserPlausible: false },
  { container: "dts", known: true, browserPlausible: false },
  { container: "ape", known: true, browserPlausible: false },
  { container: "au", known: true, browserPlausible: false },
  { container: "amr", known: true, browserPlausible: false },
  { container: "mid", known: true, browserPlausible: false },
  { container: "midi", known: true, browserPlausible: false },
  // 3GPP video, and the modern picture formats the native decoder rasterises
  // through ffmpeg.
  { container: "3gp", known: true, browserPlausible: false },
  { container: "avif", known: true, browserPlausible: true },
  { container: "heic", known: true, browserPlausible: false },
  { container: "jxl", known: true, browserPlausible: false },
  { container: "svg", known: true, browserPlausible: true },
  { container: "jpeg", known: true, browserPlausible: true },
  { container: "png", known: true, browserPlausible: true },
  { container: "webp", known: true, browserPlausible: true },
  { container: "bmp", known: true, browserPlausible: true },
  { container: "tiff", known: true, browserPlausible: true },
  { container: "raw", known: true, browserPlausible: false },
  { container: "unknown", known: false, browserPlausible: false },
];

const CONTAINER_PROFILE_BY_ID: ReadonlyMap<MediaContainerId, ContainerProfile> = new Map(
  CONTAINER_PROFILES.map((p) => [p.container, p]),
);

export function getCodecProfile(codec: MediaCodecId): CodecProfile {
  return CODEC_PROFILE_BY_ID.get(codec) ?? {
    codec,
    containers: [],
    browser: false,
    native: false,
    ffmpeg: true,
    exportable: false,
    proxiable: false,
    scrubbable: false,
  };
}

export function getContainerProfile(container: MediaContainerId): ContainerProfile {
  return CONTAINER_PROFILE_BY_ID.get(container) ?? {
    container,
    known: false,
    browserPlausible: false,
  };
}
