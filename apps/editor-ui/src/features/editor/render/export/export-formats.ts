/**
 * Export format catalogue.
 *
 * The browser-side mirror of `ner_muxer::profiles` — the rulebook that decides
 * which codec may go in which container, what pixel format each implies, and
 * what audio each container accepts.
 *
 * ## Why the rulebook lives in Rust and this is a copy
 *
 * The Rust side is authoritative: it validates a pairing and refuses an illegal
 * one before a single frame renders, and it builds the actual ffmpeg arguments.
 * This file exists for the one thing Rust cannot do — offer the user a choice
 * they cannot get wrong.
 *
 * ## The rule this file follows
 *
 * **A menu never offers an illegal pair.** The codec list is filtered by the
 * chosen container rather than shown in full and rejected on submit. Someone
 * picking ProRes should never be able to select MP4 beside it and then read an
 * error, because that is the app telling the user their choice was meaningless
 * after they made it.
 *
 * ## Parity
 *
 * `tests/export-formats.test.ts` asserts this catalogue and the Rust rulebook
 * declare the same codecs, the same containers, and the same legal pairings.
 * Adding a format on one side without the other fails CI rather than producing
 * a menu entry the engine will refuse.
 */

/** Container identifiers, matching `ner_protocol::messages::Container`. */
export type ExportContainer =
  | "mp4"
  | "mov"
  | "mxf"
  | "mkv"
  | "avi"
  | "webm"
  | "flv"
  | "mpegts"
  | "ogg"
  | "mpeg2"
  | "pngsequence"
  | "exrsequence"
  | "dpxsequence"
  | "jpegsequence"
  | "targasequence";

/** Video codec identifiers, matching `ner_protocol::messages::VideoCodec`. */
export type ExportCodec =
  | "h264"
  | "h265"
  | "av1"
  | "vp9"
  | "vp8"
  | "prores422"
  | "prores422_lt"
  | "prores422_hq"
  | "prores4444"
  | "prores4444_xq"
  | "prores_raw"
  | "dnxhd"
  | "dnxhr"
  | "dnxhr_lb"
  | "mpeg2"
  | "mpeg4"
  | "jpeg2000"
  | "cineform"
  | "huffyuv"
  | "utvideo"
  | "uncompressed"
  | "png"
  | "exr"
  | "dpx"
  | "jpeg"
  | "targa";

/** Audio codec identifiers, matching `ner_protocol::messages::AudioCodec`. */
export type ExportAudioCodec =
  | "none"
  | "aac"
  | "mp3"
  | "pcm"
  | "flac"
  | "opus"
  | "vorbis"
  | "ac3"
  | "eac3"
  | "alac";

export type ExportQuality = "low" | "medium" | "high" | "ultra";

export interface ExportFormat {
  container: ExportContainer;
  codec: ExportCodec;
  audio: ExportAudioCodec;
  quality: ExportQuality;
}

/** Containers that produce a folder of pictures rather than one file. */
const SEQUENCES: ReadonlySet<ExportContainer> = new Set<ExportContainer>([
  "pngsequence",
  "exrsequence",
  "dpxsequence",
  "jpegsequence",
  "targasequence",
]);

export function isSequence(container: ExportContainer): boolean {
  return SEQUENCES.has(container);
}

/**
 * Which codecs each container accepts.
 *
 * These are real constraints, not preferences. ProRes exists only inside
 * QuickTime, DNx only inside MOV and MXF, and WebM is a Matroska profile
 * restricted to VP8/VP9/AV1 — putting H.264 in a WebM produces a file that
 * decodes on the machine that made it and in no browser anywhere.
 *
 * Note MP4 does NOT offer MPEG-4 Part 2. ffmpeg will mux it, but a file named
 * `.mp4` that is really Part 2 confuses every player and every NLE; it belongs
 * in AVI, which is where a Part 2 stream is expected.
 */
export const CODECS_BY_CONTAINER: Readonly<Record<ExportContainer, readonly ExportCodec[]>> = {
  mp4: ["h264", "h265", "av1", "vp9"],
  mov: ["h264", "h265", "prores422", "prores422_lt", "prores422_hq", "prores4444", "prores4444_xq", "prores_raw", "dnxhd", "dnxhr", "dnxhr_lb", "mpeg2", "jpeg2000", "cineform", "huffyuv", "utvideo", "uncompressed", "mpeg4"],
  mxf: ["h264", "h265", "dnxhd", "dnxhr", "dnxhr_lb", "jpeg2000", "cineform"],
  mkv: ["h264", "h265", "av1", "vp9", "vp8", "mpeg2", "mpeg4", "jpeg2000", "utvideo", "uncompressed"],
  avi: ["h264", "mpeg4", "cineform", "huffyuv", "utvideo", "uncompressed"],
  webm: ["av1", "vp9", "vp8"],
  flv: ["h264"],
  mpegts: ["h264", "h265", "mpeg2"],
  ogg: ["h264"],
  mpeg2: ["h264", "mpeg2"],
  pngsequence: ["png"],
  exrsequence: ["exr"],
  dpxsequence: ["dpx"],
  jpegsequence: ["jpeg"],
  targasequence: ["targa"],
};

/**
 * Which audio codecs each container accepts.
 *
 * `none` is in every list: silence fits anywhere, and "no audio" is the one
 * export everyone wants when there is no sound to carry.
 */
export const AUDIO_BY_CONTAINER: Readonly<Record<ExportContainer, readonly ExportAudioCodec[]>> = {
  mp4: ["aac", "mp3", "pcm", "ac3", "eac3", "alac", "none"],
  mov: ["pcm", "aac", "alac", "flac", "mp3", "ac3", "none"],
  // MXF takes PCM only. ffmpeg's MXF muxer routes audio through a
  // `pcm_rechunk` filter that accepts PCM sample formats and nothing else;
  // XF-AVC and XDCAM are PCM/A-law formats.
  mxf: ["pcm", "none"],
  mkv: ["opus", "vorbis", "aac", "mp3", "flac", "pcm", "ac3", "none"],
  avi: ["mp3", "aac", "pcm", "ac3", "none"],
  webm: ["opus", "vorbis", "none"],
  flv: ["aac", "mp3", "none"],
  mpegts: ["aac", "mp3", "pcm", "ac3", "eac3", "alac", "none"],
  ogg: ["opus", "vorbis", "aac", "mp3", "flac", "pcm", "ac3", "none"],
  mpeg2: ["aac", "mp3", "pcm", "ac3", "eac3", "alac", "none"],
  pngsequence: ["none"],
  exrsequence: ["none"],
  dpxsequence: ["none"],
  jpegsequence: ["none"],
  targasequence: ["none"],
};

/** Menu labels. Kept next to the ids so a new format has one place to appear. */
export const CONTAINER_LABELS: Readonly<Record<ExportContainer, string>> = {
  mp4: "MP4",
  mov: "QuickTime MOV",
  mxf: "MXF",
  mkv: "Matroska MKV",
  avi: "AVI",
  webm: "WebM",
  flv: "FLV",
  mpegts: "MPEG-TS",
  ogg: "Ogg",
  mpeg2: "MPEG Program Stream",
  pngsequence: "PNG sequence",
  exrsequence: "OpenEXR sequence",
  dpxsequence: "DPX sequence",
  jpegsequence: "JPEG sequence",
  targasequence: "Targa sequence",
};

export const CODEC_LABELS: Readonly<Record<ExportCodec, string>> = {
  h264: "H.264 / AVC",
  h265: "H.265 / HEVC",
  av1: "AV1",
  vp9: "VP9",
  vp8: "VP8",
  prores422: "Apple ProRes 422",
  prores422_lt: "Apple ProRes 422 LT",
  prores422_hq: "Apple ProRes 422 HQ",
  prores4444: "Apple ProRes 4444 (with alpha)",
  prores4444_xq: "Apple ProRes 4444 XQ (with alpha)",
  prores_raw: "Apple ProRes RAW (with alpha)",
  dnxhd: "Avid DNxHD",
  dnxhr: "Avid DNxHR",
  dnxhr_lb: "Avid DNxHR LB",
  mpeg2: "MPEG-2",
  mpeg4: "MPEG-4 Part 2",
  jpeg2000: "JPEG 2000",
  cineform: "GoPro CineForm",
  huffyuv: "HuffYUV",
  utvideo: "UT Video",
  uncompressed: "Uncompressed",
  png: "PNG",
  exr: "OpenEXR",
  dpx: "DPX",
  jpeg: "JPEG",
  targa: "Targa",
};

export const AUDIO_LABELS: Readonly<Record<ExportAudioCodec, string>> = {
  none: "No audio",
  aac: "AAC",
  mp3: "MP3",
  pcm: "PCM (uncompressed)",
  flac: "FLAC",
  opus: "Opus",
  vorbis: "Vorbis",
  ac3: "Dolby AC-3",
  eac3: "Dolby E-AC-3",
  alac: "Apple Lossless (ALAC)",
};

/** File extension per container, used for the suggested output filename. */
export const CONTAINER_EXTENSIONS: Readonly<Record<ExportContainer, string>> = {
  mp4: "mp4",
  mov: "mov",
  mxf: "mxf",
  mkv: "mkv",
  avi: "avi",
  webm: "webm",
  flv: "flv",
  mpegts: "ts",
  ogg: "ogv",
  mpeg2: "mpg",
  pngsequence: "png",
  exrsequence: "exr",
  dpxsequence: "dpx",
  jpegsequence: "jpg",
  targasequence: "tga",
};

/**
 * Codecs that preserve the renderer's alpha channel.
 *
 * The consequence matters more than the list: choosing anything else for a
 * timeline that uses alpha loses the transparency silently, and the symptom is a
 * black matte or a broken rotoscope rather than an error. The UI warns.
 */
const KEEPS_ALPHA: ReadonlySet<ExportCodec> = new Set<ExportCodec>([
  "prores4444",
  "prores4444_xq",
  "prores_raw",
  "exr",
  "dpx",
  "targa",
  "png",
]);

export function codecKeepsAlpha(codec: ExportCodec): boolean {
  return KEEPS_ALPHA.has(codec);
}

/**
 * Codecs defined against a fixed list of frame sizes and frame rates.
 *
 * DNx and ProRes are. A user who exports DNxHR from a 640x360 project gets an
 * ffmpeg error, so the UI warns before they spend ten minutes finding out.
 */
const NEEDS_STANDARD_GEOMETRY: ReadonlySet<ExportCodec> = new Set<ExportCodec>([
  "dnxhd",
  "dnxhr",
  "dnxhr_lb",
]);

export function codecNeedsStandardGeometry(codec: ExportCodec): boolean {
  return NEEDS_STANDARD_GEOMETRY.has(codec);
}

export function allContainers(): ExportContainer[] {
  return Object.keys(CONTAINER_LABELS) as ExportContainer[];
}

/** The codecs to offer for a container — never more than the rulebook allows. */
export function codecsFor(container: ExportContainer): ExportCodec[] {
  return [...CODECS_BY_CONTAINER[container]];
}

/** The audio codecs to offer for a container. */
export function audioFor(container: ExportContainer): ExportAudioCodec[] {
  return [...AUDIO_BY_CONTAINER[container]];
}

/** The audio codec to preselect for a container. */
export function defaultAudioFor(container: ExportContainer): ExportAudioCodec {
  const allowed = AUDIO_BY_CONTAINER[container];
  if (allowed.includes("aac")) return "aac";
  if (allowed.includes("opus")) return "opus";
  return allowed[0] ?? "none";
}

/**
 * Pick a sane default codec for a container: the first one, which the tables
 * order best-first for that container.
 */
export function defaultCodecFor(container: ExportContainer): ExportCodec {
  return CODECS_BY_CONTAINER[container][0];
}

/**
 * The recommended starting format: H.264 in MP4 with AAC.
 *
 * This is what the export did before formats were selectable, so it is what an
 * export with no explicit choice still produces.
 */
export function defaultFormat(): ExportFormat {
  return {
    container: "mp4",
    codec: "h264",
    audio: "aac",
    quality: "high",
  };
}

/**
 * Repair a format so it is legal, changing as little as possible.
 *
 * Used when the container changes: the previously chosen codec almost certainly
 * does not fit the new container, and rather than resetting the whole format we
 * keep whatever still applies. A container change should not silently discard
 * the user's quality choice.
 */
export function coerceFormat(format: ExportFormat): ExportFormat {
  const codecs = CODECS_BY_CONTAINER[format.container];
  const codec = codecs.includes(format.codec)
    ? format.codec
    : defaultCodecFor(format.container);
  const audioOptions = AUDIO_BY_CONTAINER[format.container];
  const audio = audioOptions.includes(format.audio)
    ? format.audio
    : defaultAudioFor(format.container);
  return { ...format, codec, audio };
}

/** Whether a pairing is legal, for a caller that wants to check before submit. */
export function isLegalFormat(format: ExportFormat): boolean {
  return (
    CODECS_BY_CONTAINER[format.container].includes(format.codec) &&
    AUDIO_BY_CONTAINER[format.container].includes(format.audio)
  );
}

/** A one-line description, for a summary line under the controls. */
export function describeFormat(format: ExportFormat): string {
  const parts = [
    `${CODEC_LABELS[format.codec]} in ${CONTAINER_LABELS[format.container]}`,
    AUDIO_LABELS[format.audio],
  ];
  return parts.join(", ");
}