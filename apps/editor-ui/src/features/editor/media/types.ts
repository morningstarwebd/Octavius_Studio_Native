/**
 * media/types.ts
 *
 * Canonical metadata model for the Universal Media Import System.
 *
 * MediaProbeResult is the single schema every probe provider (browser,
 * MediaInfo, native runtime) produces and every consumer reads. It is the
 * ONLY model the rest of the application may consume after registration.
 *
 * The import subsystem is the only component allowed to understand media
 * containers and codecs. Every subsystem after registration operates
 * exclusively on normalized media assets.
 */

/** Schema version for MediaProbeResult. Bump on breaking model changes. */
export const MEDIA_PROBE_RESULT_VERSION = 1 as const;

export type ProbeSource = "browser" | "mediainfo" | "native";

/** How trustworthy a probed value is. */
export type ProbeConfidence = "exact" | "estimated" | "inferred" | "unknown";

/**
 * A probed scalar with provenance + confidence. Two providers may disagree;
 * consumers should prefer the value with the highest non-unknown confidence.
 */
export interface ProbeValue<T> {
  value: T;
  source: ProbeSource;
  confidence: ProbeConfidence;
}

export function exactValue<T>(value: T, source: ProbeSource): ProbeValue<T> {
  return { value, source, confidence: "exact" };
}

export function estimatedValue<T>(value: T, source: ProbeSource): ProbeValue<T> {
  return { value, source, confidence: "estimated" };
}

export function inferredValue<T>(value: T, source: ProbeSource): ProbeValue<T> {
  return { value, source, confidence: "inferred" };
}

export function unknownValue<T>(fallback: T, source: ProbeSource): ProbeValue<T> {
  return { value: fallback, source, confidence: "unknown" };
}

const CONFIDENCE_RANK: Record<ProbeConfidence, number> = {
  exact: 4,
  estimated: 3,
  inferred: 2,
  unknown: 1,
};

/**
 * Merge two probe values for the same field, keeping the value with the
 * highest confidence (exact > estimated > inferred > unknown). On ties the
 * primary (first) value wins. Never overwrites an exact value with a guess.
 */
export function mergeProbeValue<T>(primary: ProbeValue<T>, secondary: ProbeValue<T>): ProbeValue<T> {
  if (CONFIDENCE_RANK[secondary.confidence] > CONFIDENCE_RANK[primary.confidence]) {
    return secondary;
  }
  return primary;
}

/** Normalized container identifiers. */
export type MediaContainerId =
  | "mp4"
  | "mov"
  | "mxf"
  | "mkv"
  | "webm"
  | "avi"
  | "mpeg"
  | "mpeg-ts"
  | "m2ts"
  | "flv"
  | "f4v"
  | "wmv"
  | "asf"
  | "vob"
  | "ogg"
  | "ogv"
  | "dv"
  | "gif"
  | "apng"
  | "wav"
  | "mp3"
  | "aac"
  | "ac3"
  | "eac3"
  | "aiff"
  | "aifc"
  | "flac"
  | "caf"
  | "opus"
  | "wma"
  | "pcm"
  | "bwf"
  | "dts"
  | "ape"
  | "au"
  | "amr"
  | "mid"
  | "midi"
  | "3gp"
  | "avif"
  | "heic"
  | "jxl"
  | "svg"
  | "jpeg"
  | "png"
  | "webp"
  | "bmp"
  | "tiff"
  | "raw"
  | "unknown";

/** Normalized codec identifiers. */
export type MediaCodecId =
  | "h264"
  | "hevc"
  | "av1"
  | "vp8"
  | "vp9"
  | "mpeg2"
  | "mpeg4"
  | "mjpeg"
  | "prores"
  | "dnxhd"
  | "dnxhr"
  | "cineform"
  | "animation"
  | "jpeg2000"
  | "rawvideo"
  | "theora"
  | "vc1"
  | "wmv3"
  | "huffyuv"
  | "utvideo"
  | "avc-intra"
  | "aac"
  | "mp3"
  | "pcm"
  | "flac"
  | "alac"
  | "opus"
  | "vorbis"
  | "ac3"
  | "eac3"
  | "wma"
  | "dts"
  | "truehd"
  | "mov_text"
  | "srt"
  | "ass"
  | "vtt"
  | "unknown";

export interface MediaVideoStreamInfo {
  index: number;
  kind: "video";
  codec: MediaCodecId;
  codecName: string;
  width?: number;
  height?: number;
  pixelFormat?: string;
  profile?: string;
  level?: string;
  frameRate?: ProbeValue<number>;
  frameRateMode?: ProbeValue<"CFR" | "VFR">;
  rotation?: ProbeValue<number>;
  bitrate?: ProbeValue<number>;
  language?: string;
  default?: boolean;
}

export interface MediaAudioStreamInfo {
  index: number;
  kind: "audio";
  codec: MediaCodecId;
  codecName: string;
  channels?: number;
  sampleRate?: number;
  bitDepth?: number;
  bitrate?: ProbeValue<number>;
  language?: string;
  default?: boolean;
}

export interface MediaSubtitleStreamInfo {
  index: number;
  kind: "subtitle";
  codec: MediaCodecId;
  codecName: string;
  language?: string;
  default?: boolean;
}

export type MediaStreamInfo = MediaVideoStreamInfo | MediaAudioStreamInfo | MediaSubtitleStreamInfo;

export interface MediaColorInfo {
  colorSpace?: string;
  primaries?: string;
  transfer?: string;
  matrix?: string;
  pixelAspectRatio?: ProbeValue<{ x: number; y: number }>;
  hdr?: boolean;
  hdrProfile?: "HDR10" | "HDR10+" | "Dolby Vision" | "HLG" | "SDR" | "unknown";
  masteringLuminance?: { min: number; max: number };
  maxCll?: number;
  maxFall?: number;
}

export type DiagnosticSeverity = "info" | "warning" | "error";

export type DiagnosticCode =
  | "OK"
  | "UNSUPPORTED_CONTAINER"
  | "UNSUPPORTED_CODEC"
  | "CORRUPT_MEDIA"
  | "MISSING_DECODER"
  | "MISSING_VIDEO_STREAM"
  | "MISSING_AUDIO_STREAM"
  | "BROWSER_UNSUPPORTED"
  | "FILE_TOO_LARGE"
  | "EMPTY_FILE"
  | "ENCRYPTED"
  | "INCOMPLETE_FILE"
  | "NO_PROBE_RESULT"
  | "NOT_MEDIA"
  | "LOW_CONFIDENCE_METADATA"
  | "NATIVE_NOT_AVAILABLE"
  | "TRANSCODE_NOT_AVAILABLE";

export interface ImportDiagnostic {
  code: DiagnosticCode;
  severity: DiagnosticSeverity;
  message: string;
  suggestion?: string;
  container?: MediaContainerId;
  codec?: MediaCodecId;
}

/** Canonical, immutable probe output. */
export interface MediaProbeResult {
  version: typeof MEDIA_PROBE_RESULT_VERSION;
  /** Primary provider that produced this result. */
  source: ProbeSource;
  container: MediaContainerId;
  containerName?: string;
  streams: readonly MediaStreamInfo[];
  durationMs: ProbeValue<number>;
  frameRate?: ProbeValue<number>;
  vfr?: ProbeValue<boolean>;
  rotation?: ProbeValue<number>;
  color?: MediaColorInfo;
  creationTime?: ProbeValue<string>;
  timecode?: ProbeValue<string>;
  bitrate?: ProbeValue<number>;
  fileSize?: number;
  diagnostics: readonly ImportDiagnostic[];
}

/** Facts about a media asset — answers "can X decode it?". Never a decision. */
export interface MediaCapabilities {
  browserDecodable: boolean;
  nativeDecodable: boolean;
  ffmpegDecodable: boolean;
  exportable: boolean;
  proxiable: boolean;
  scrubbable: boolean;
}

/** The decode path decision, derived from facts. Never persisted. */
export type DecodeStrategy = "browser" | "native" | "transcode" | "unsupported";

export type ImportAction = "accept" | "reject";

export interface ImportPlan {
  action: ImportAction;
  strategy: DecodeStrategy;
  capabilities: MediaCapabilities;
  diagnostics: readonly ImportDiagnostic[];
}

/** Final pipeline output. The import pipeline ends here — at registration. */
export interface ImportResult {
  assetId: string;
  probe: MediaProbeResult;
  plan: ImportPlan;
  /** Stable content identity when known (e.g. "asset://sha256:<hex>"). */
  assetRef?: string;
  /** Runtime URL for immediate use (object URL for local files). */
  runtimeUrl: string;
  kind: "video" | "audio" | "image";
  fileName: string;
  fileSize: number;
  /** Non-fatal diagnostics surfaced to the UI. */
  diagnostics: readonly ImportDiagnostic[];
}

export type ImportStage =
  | "started"
  | "validating"
  | "detecting"
  | "probing"
  | "metadata-ready"
  | "capability-check"
  | "normalizing"
  | "registering"
  | "thumbnail"
  | "persisting"
  | "completed"
  | "failed";

export type PersistStatus = "pending" | "persisted" | "failed" | "skipped";

/** Canonical stable asset reference, e.g. "asset://sha256:<hex>". */
export type AssetRef = string;

export type ResolvedAssetStatus = "ready" | "missing" | "unsupported";

export interface ResolvedAsset {
  status: ResolvedAssetStatus;
  objectUrl?: string;
  diagnostic?: ImportDiagnostic;
}

/** File size policy for imports. */
export interface ImportLimits {
  maxBytes: number;
  maxChunkBytes: number;
}
