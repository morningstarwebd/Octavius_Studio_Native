/**
 * media/probe/media-info-mapper.ts
 *
 * Normalizes MediaInfo.js "object" output (MediaInfoResult) into the canonical
 * MediaProbeResult. This is the ONLY place MediaInfo's raw field strings
 * (Format, CodecID, FrameRate_Mode, Rotation, ...) are translated into the
 * normalized MediaContainerId / MediaCodecId vocabulary. Mapping tables are
 * exact-first with prefix fallbacks so slightly-differing vendor strings still
 * resolve; anything unrecognized falls back to "unknown" rather than throwing.
 *
 * MediaInfo is one replaceable probe provider — consumers never depend on this
 * module directly, only on the provider seam.
 */

import type {
  ImportDiagnostic,
  MediaAudioStreamInfo,
  MediaCodecId,
  MediaColorInfo,
  MediaContainerId,
  MediaProbeResult,
  MediaStreamInfo,
  MediaSubtitleStreamInfo,
  MediaVideoStreamInfo,
  ProbeValue,
} from "../types";
import { MEDIA_PROBE_RESULT_VERSION, exactValue, estimatedValue } from "../types";
import type { MediaInfoResult } from "mediainfo.js";

const SOURCE = "mediainfo" as const;

/**
 * MediaInfo reports `Duration` in **seconds** (a float — `2` for a 2-second
 * clip), but the canonical schema field is `durationMs` and every consumer
 * reads it as **milliseconds**: `pipeline/normalize.ts` rounds it, and
 * `store/upload-store.ts` divides by 1000 to get the seconds an asset stores.
 * The conversion therefore belongs here, at the single mapping boundary, and
 * nowhere else.
 *
 * This was wrong until GATE 3A.1: the raw seconds value was stored verbatim, so
 * a 2-second clip imported as **2 ms**. Reproduction: `verify/parity/probe-native.json`
 * (`durationMs: 2000`) vs `probe-web.json` (`durationMs.value: 2`) for the same
 * clip, with `probe_parity.rs` on the native side.
 *
 * Note the direction of the bug — the mapper was the *only* violator. Neither
 * consumer compensated, so there is no second place to change and no
 * double-conversion risk.
 */
const MEDIAINFO_DURATION_SECONDS_TO_MS = 1000;

/** Narrow view over a MediaInfo track; all fields optional & stringly-typed. */
interface MediaInfoTrackFields {
  "@type"?: "General" | "Video" | "Audio" | "Text" | "Image" | "Menu" | "Other" | string;
  Format?: string;
  Format_Profile?: string;
  Format_Level?: string;
  Format_Version?: string;
  Duration?: number;
  Width?: number;
  Height?: number;
  PixelAspectRatio?: number;
  FrameRate?: number;
  FrameRate_Mode?: string;
  Rotation?: string;
  BitDepth?: number;
  BitRate?: number;
  OverallBitRate?: number;
  Channels?: number;
  SamplingRate?: number;
  Language?: string;
  Default?: string;
  StreamKindID?: number;
  colour_description_present?: string;
  colour_primaries?: string;
  transfer_characteristics?: string;
  matrix_coefficients?: string;
  ColorSpace?: string;
  ChromaSubsampling?: string;
  MasteringDisplay_ColorPrimaries?: string;
  MasteringDisplay_Luminance?: string;
  MasteringDisplay_Luminance_Max?: number;
  MasteringDisplay_Luminance_Min?: number;
  MaxCLL?: number;
  MaxFALL?: number;
  HDR_Format?: string;
  HDR_Format_Commercial?: string;
  Encoded_Date?: string;
  Recorded_Date?: string;
  TimeCode_FirstFrame?: string;
  InternetMediaType?: string;
}

export interface MediaInfoMapperOptions {
  /** Source file size in bytes, attached verbatim. */
  fileSize?: number;
  /** Container used when MediaInfo cannot identify one. */
  fallbackContainer?: MediaContainerId;
}

const normalize = (value: string): string => value.trim().toLowerCase().replace(/\s+/g, " ");

function str(value: string | number | undefined): string | undefined {
  if (value === undefined || value === null) return undefined;
  const s = String(value).trim();
  return s.length > 0 ? s : undefined;
}

function num(value: number | undefined): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function flag(value: string | undefined): boolean | undefined {
  if (value === undefined) return undefined;
  return value.trim().toLowerCase() === "yes";
}

function resolveId<T extends string>(key: string | undefined, rules: ReadonlyArray<readonly [string, T]>): T | "unknown" {
  if (!key) return "unknown";
  const k = normalize(key);
  for (const [prefix, id] of rules) {
    if (k.startsWith(prefix)) return id;
  }
  return "unknown";
}

const CONTAINER_RULES: ReadonlyArray<readonly [string, MediaContainerId]> = [
  ["mpeg-4", "mp4"],
  ["quicktime", "mov"],
  ["matroska", "mkv"],
  ["webm", "webm"],
  ["mxf", "mxf"],
  ["avi", "avi"],
  ["mpeg program stream", "mpeg"],
  ["mpeg-ps", "mpeg"],
  ["mpeg transport stream", "mpeg-ts"],
  ["mpeg-2 transport", "mpeg-ts"],
  ["mpeg-ts", "mpeg-ts"],
  ["bdav", "m2ts"],
  ["flv", "flv"],
  ["windows media", "wmv"],
  ["asf", "asf"],
  ["dvd-video", "vob"],
  ["ogg video", "ogv"],
  ["ogv", "ogv"],
  ["ogg", "ogg"],
  ["dv", "dv"],
  ["gif", "gif"],
  ["animated png", "apng"],
  ["apng", "apng"],
  ["wave", "wav"],
  ["wav", "wav"],
  ["mpeg audio", "mp3"],
  ["mp3", "mp3"],
  ["adts", "aac"],
  ["aac", "aac"],
  ["ac-3", "ac3"],
  ["e-ac-3", "eac3"],
  ["aiff", "aiff"],
  ["aifc", "aifc"],
  ["flac", "flac"],
  ["caf", "caf"],
  ["opus", "opus"],
  ["wma", "wma"],
  ["jpeg", "jpeg"],
  ["jpg", "jpeg"],
  ["png", "png"],
  ["webp", "webp"],
  ["bmp", "bmp"],
  ["tiff", "tiff"],
  ["raw", "raw"],
];

const VIDEO_CODEC_RULES: ReadonlyArray<readonly [string, MediaCodecId]> = [
  ["avc-intra", "avc-intra"],
  ["h.264", "h264"],
  ["h264", "h264"],
  ["avc", "h264"],
  ["high efficiency video coding", "hevc"],
  ["h.265", "hevc"],
  ["hevc", "hevc"],
  ["av1", "av1"],
  ["vp8", "vp8"],
  ["vp9", "vp9"],
  ["mpeg-4 visual", "mpeg4"],
  ["mpeg-2 video", "mpeg2"],
  ["mpeg video", "mpeg2"],
  ["mpeg-4", "mpeg4"],
  ["motion jpeg", "mjpeg"],
  ["mjpeg", "mjpeg"],
  ["prores", "prores"],
  ["dnxhr", "dnxhr"],
  ["dnxhd", "dnxhd"],
  ["vc-3", "dnxhd"],
  ["cineform", "cineform"],
  ["animation", "animation"],
  ["jpeg 2000", "jpeg2000"],
  ["raw video", "rawvideo"],
  ["rawvideo", "rawvideo"],
  ["theora", "theora"],
  ["vc-1", "vc1"],
  ["windows media video", "wmv3"],
  ["wmv3", "wmv3"],
  ["wmv2", "wmv3"],
  ["huffyuv", "huffyuv"],
  ["ut video", "utvideo"],
  ["utvideo", "utvideo"],
];

const AUDIO_CODEC_RULES: ReadonlyArray<readonly [string, MediaCodecId]> = [
  ["e-ac-3", "eac3"],
  ["ac-3", "ac3"],
  ["ac3", "ac3"],
  ["mpeg audio", "mp3"],
  ["mp3", "mp3"],
  ["pcm", "pcm"],
  ["flac", "flac"],
  ["alac", "alac"],
  ["opus", "opus"],
  ["vorbis", "vorbis"],
  ["truehd", "truehd"],
  ["mlp fba", "truehd"],
  ["dts", "dts"],
  ["wma", "wma"],
  ["aac", "aac"],
];

const SUBTITLE_CODEC_RULES: ReadonlyArray<readonly [string, MediaCodecId]> = [
  ["timed text", "mov_text"],
  ["subrip", "srt"],
  ["srt", "srt"],
  ["ass", "ass"],
  ["ssa", "ass"],
  ["webvtt", "vtt"],
  ["vtt", "vtt"],
];

function mapContainer(format: string | undefined): MediaContainerId | undefined {
  const resolved = resolveId(format, CONTAINER_RULES);
  return resolved === "unknown" ? undefined : resolved;
}

function mapVideoCodec(format: string | undefined, profile: string | undefined): MediaCodecId {
  const base = resolveId(format, VIDEO_CODEC_RULES);
  if (base === "dnxhd" && profile && normalize(profile).startsWith("dnxhr")) return "dnxhr";
  return base;
}

function parseRotation(raw: string | undefined): number | undefined {
  if (!raw) return undefined;
  const parsed = Number.parseFloat(raw);
  return Number.isFinite(parsed) ? parsed : undefined;
}

function isHdrTransfer(transfer: string | undefined): boolean {
  if (!transfer) return false;
  const t = normalize(transfer);
  return t.includes("smpte2084") || t.includes("pq") || t.includes("hlg") || t.includes("arib-std-b67") || t.includes("bt.2100");
}

function mapHdrProfile(hdrFormat: string | undefined): MediaColorInfo["hdrProfile"] {
  if (!hdrFormat) return undefined;
  const f = normalize(hdrFormat);
  if (f.includes("dolby vision")) return "Dolby Vision";
  if (f.includes("hdr10+") || f.includes("hdr10 plus")) return "HDR10+";
  if (f.includes("hlg")) return "HLG";
  if (f.includes("hdr")) return "HDR10";
  return "unknown";
}

function buildColor(track: MediaInfoTrackFields): MediaColorInfo | undefined {
  const hdrFormat = str(track.HDR_Format) ?? str(track.HDR_Format_Commercial);
  const hasAny =
    track.colour_description_present === "Yes" ||
    str(track.colour_primaries) !== undefined ||
    str(track.transfer_characteristics) !== undefined ||
    str(track.matrix_coefficients) !== undefined ||
    str(track.MasteringDisplay_ColorPrimaries) !== undefined ||
    hdrFormat !== undefined ||
    num(track.PixelAspectRatio) !== undefined;

  if (!hasAny) return undefined;

  const color: MediaColorInfo = {};
  const colorSpace = str(track.ColorSpace);
  if (colorSpace) color.colorSpace = colorSpace;
  const primaries = str(track.colour_primaries);
  if (primaries) color.primaries = primaries;
  const transfer = str(track.transfer_characteristics);
  if (transfer) color.transfer = transfer;
  const matrix = str(track.matrix_coefficients);
  if (matrix) color.matrix = matrix;
  const par = num(track.PixelAspectRatio);
  if (par !== undefined && par > 0) {
    color.pixelAspectRatio = exactValue({ x: par, y: 1 }, SOURCE);
  }
  const hdrProfile = mapHdrProfile(hdrFormat);
  if (hdrProfile) color.hdrProfile = hdrProfile;
  if (Boolean(hdrFormat) || isHdrTransfer(transfer)) color.hdr = true;
  if (num(track.MasteringDisplay_Luminance_Max) !== undefined || num(track.MasteringDisplay_Luminance_Min) !== undefined) {
    color.masteringLuminance = {
      min: num(track.MasteringDisplay_Luminance_Min) ?? 0,
      max: num(track.MasteringDisplay_Luminance_Max) ?? 0,
    };
  }
  const maxCll = num(track.MaxCLL);
  if (maxCll !== undefined) color.maxCll = maxCll;
  const maxFall = num(track.MaxFALL);
  if (maxFall !== undefined) color.maxFall = maxFall;
  return color;
}

function mapVideoStream(track: MediaInfoTrackFields, index: number): MediaVideoStreamInfo {
  const codec = mapVideoCodec(track.Format, track.Format_Profile);
  const stream: MediaVideoStreamInfo = {
    index,
    kind: "video",
    codec,
    codecName: str(track.Format) ?? "unknown",
    width: num(track.Width),
    height: num(track.Height),
    profile: str(track.Format_Profile),
    level: str(track.Format_Level),
    language: str(track.Language),
    default: flag(track.Default),
  };
  const bitrate = num(track.BitRate);
  if (bitrate !== undefined) stream.bitrate = exactValue(bitrate, SOURCE);
  const frameRate = num(track.FrameRate);
  if (frameRate !== undefined) {
    stream.frameRate =
      track.FrameRate_Mode === "CFR" ? exactValue(frameRate, SOURCE) : estimatedValue(frameRate, SOURCE);
  }
  if (track.FrameRate_Mode === "CFR" || track.FrameRate_Mode === "VFR") {
    stream.frameRateMode = exactValue(track.FrameRate_Mode, SOURCE);
  }
  const rotation = parseRotation(track.Rotation);
  if (rotation !== undefined) stream.rotation = exactValue(rotation, SOURCE);
  return stream;
}

function mapAudioStream(track: MediaInfoTrackFields, index: number): MediaAudioStreamInfo {
  const stream: MediaAudioStreamInfo = {
    index,
    kind: "audio",
    codec: resolveId(track.Format, AUDIO_CODEC_RULES),
    codecName: str(track.Format) ?? "unknown",
    channels: num(track.Channels),
    sampleRate: num(track.SamplingRate),
    bitDepth: num(track.BitDepth),
    language: str(track.Language),
    default: flag(track.Default),
  };
  const bitrate = num(track.BitRate);
  if (bitrate !== undefined) stream.bitrate = exactValue(bitrate, SOURCE);
  return stream;
}

function mapSubtitleStream(track: MediaInfoTrackFields, index: number): MediaSubtitleStreamInfo {
  return {
    index,
    kind: "subtitle",
    codec: resolveId(track.Format, SUBTITLE_CODEC_RULES),
    codecName: str(track.Format) ?? "unknown",
    language: str(track.Language),
    default: flag(track.Default),
  };
}

function streamIndex(track: MediaInfoTrackFields, position: number): number {
  return typeof track.StreamKindID === "number" && Number.isInteger(track.StreamKindID) ? track.StreamKindID : position;
}

/**
 * Convert a MediaInfoResult into the canonical MediaProbeResult. Never throws:
 * a missing/empty result maps to an "unknown" container with NO_PROBE_RESULT
 * diagnostics, which the probe manager reports instead of propagating errors.
 */
export function mapMediaInfoResult(raw: MediaInfoResult | null | undefined, options?: MediaInfoMapperOptions): MediaProbeResult {
  const tracks: MediaInfoTrackFields[] = (raw?.media?.track ?? []).map((track) => track as MediaInfoTrackFields);
  const general = tracks.find((t) => t["@type"] === "General");
  const videos = tracks.filter((t) => t["@type"] === "Video");
  const audios = tracks.filter((t) => t["@type"] === "Audio");
  const texts = tracks.filter((t) => t["@type"] === "Text");

  const containerFormat = str(general?.Format) ?? str(general?.InternetMediaType);
  const container: MediaContainerId = mapContainer(containerFormat) ?? options?.fallbackContainer ?? "unknown";
  const containerName = containerFormat;

  const streams: MediaStreamInfo[] = [];
  videos.forEach((track, position) => streams.push(mapVideoStream(track, streamIndex(track, position))));
  audios.forEach((track, position) => streams.push(mapAudioStream(track, streamIndex(track, position))));
  texts.forEach((track, position) => streams.push(mapSubtitleStream(track, streamIndex(track, position))));

  const firstVideo = streams.find((s): s is MediaVideoStreamInfo => s.kind === "video");

  // MediaInfo's `Duration` is in seconds; the schema field is in milliseconds.
  // Fall back across tracks because some containers carry the duration only on
  // the video or audio track rather than on General.
  const rawDurationSeconds =
    num(general?.Duration) ?? num(videos[0]?.Duration) ?? num(audios[0]?.Duration) ?? 0;
  const durationMs: ProbeValue<number> = exactValue(
    rawDurationSeconds * MEDIAINFO_DURATION_SECONDS_TO_MS,
    SOURCE,
  );
  const frameRate = firstVideo?.frameRate;

  let vfr: ProbeValue<boolean> | undefined;
  if (firstVideo?.frameRateMode) {
    vfr = exactValue(firstVideo.frameRateMode.value === "VFR", SOURCE);
  }

  const rotation = firstVideo?.rotation;
  const color = firstVideo ? buildColor(videos[0]) : undefined;
  const creationDate = str(general?.Encoded_Date) ?? str(general?.Recorded_Date);
  const timecode = str(general?.TimeCode_FirstFrame);
  const overallBitrate = num(general?.OverallBitRate);
  const fileSize = options?.fileSize;

  const diagnostics: ImportDiagnostic[] = [];
  if (streams.length === 0) {
    diagnostics.push({
      code: "NO_PROBE_RESULT",
      severity: "error",
      message: "No media streams could be detected in this file.",
      suggestion: "The file may be in an unknown or proprietary format.",
      container,
    });
  } else {
    diagnostics.push({ code: "OK", severity: "info", message: "Media metadata extracted by deep probe.", container });
  }
  const unknownVideoCodec = videos.some((track) => mapVideoCodec(track.Format, track.Format_Profile) === "unknown");
  if (container === "unknown" || unknownVideoCodec) {
    diagnostics.push({
      code: "LOW_CONFIDENCE_METADATA",
      severity: "warning",
      message: "Some metadata could not be read precisely; values are estimates.",
      container,
    });
  }

  return {
    version: MEDIA_PROBE_RESULT_VERSION,
    source: SOURCE,
    container,
    containerName,
    streams,
    durationMs,
    frameRate,
    vfr,
    rotation,
    color,
    creationTime: creationDate ? exactValue(creationDate, SOURCE) : undefined,
    timecode: timecode ? exactValue(timecode, SOURCE) : undefined,
    bitrate: overallBitrate !== undefined ? exactValue(overallBitrate, SOURCE) : undefined,
    fileSize,
    diagnostics,
  };
}
