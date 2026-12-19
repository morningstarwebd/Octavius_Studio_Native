/**
 * render/export/export-config.ts — canonical v1 export configuration.
 *
 * The shape below is the TypeScript mirror of the shell's camelCase serde
 * contract. It is deliberately the ONLY config object the export workspace
 * writes: every control patches this object, and the same object is forwarded
 * to `octavius_export_start` as the authoritative `config` argument.
 *
 * Format tables are imported from `export-formats.ts` rather than copied —
 * that file is the browser mirror of the Rust muxer rulebook.
 */

import {
  getRenderingProfile,
  type RenderingProfile,
} from "../../settings/app-preferences";
import {
  coerceRenderingProfile,
} from "../../player/preview-quality";
import {
  AUDIO_BY_CONTAINER,
  CODECS_BY_CONTAINER,
  type ExportAudioCodec,
  type ExportCodec,
  type ExportContainer,
} from "./export-formats";

export type Container = ExportContainer;
export type RateControl = "cbr" | "vbr" | "cq";
export type AccelMode = "auto" | "hardware" | "software";

export interface ExportConfiguration {
  version: 1;
  /** Authoritative working precision; mirrored from the canonical Rust config. */
  renderingProfile: RenderingProfile;
  container: Container;
  video: {
    enabled: boolean;
    codec: string;
    profile?: string;
    level?: string;
    width: number;
    height: number;
    frameRate: number;
    rateControl: RateControl;
    targetBitrateKbps?: number;
    maxBitrateKbps?: number;
    bufferSizeKb?: number;
    quality?: number;
    pixelFormat?: string;
    bitDepth?: number;
    gopSize?: number;
    preset?: string;
    accel: AccelMode;
    gpu?: string;
    /** `ffmpeg` (default) or `native-h264`. Unknown values are rejected by Rust. */
    backend?: string;
  };
  audio: {
    enabled: boolean;
    codec: string;
    bitrateKbps?: number;
    sampleRate: number;
    channels: "mono" | "stereo";
    bitDepth?: number;
  };
  processing: {
    colorSpace?: string;
    primaries?: string;
    transfer?: string;
    matrix?: string;
    hdr: boolean;
  };
  output: { directory: string; filename: string; overwrite: boolean };
}

/** Minimal capability slice needed for validation (no React / IPC dependency). */
export interface EncoderCapabilities {
  containers?: readonly string[];
  videoEncoders?: Readonly<Record<string, string>>;
  audioEncoders?: Readonly<Record<string, string>>;
  qualityScales?: Readonly<Record<string, { min: number; max: number; default: number; label?: string }>>;
}

export const CONFIG_VERSION = 1 as const;

export const RESOLUTION_PRESETS: ReadonlyArray<{ label: string; width: number; height: number }> = [
  { label: "640 × 360 (16:9)", width: 640, height: 360 },
  { label: "960 × 540 (16:9)", width: 960, height: 540 },
  { label: "1280 × 720 (16:9)", width: 1280, height: 720 },
  { label: "1920 × 1080 (16:9)", width: 1920, height: 1080 },
  { label: "2560 × 1440 (16:9)", width: 2560, height: 1440 },
  { label: "3840 × 2160 (16:9)", width: 3840, height: 2160 },
  { label: "7680 × 4320 (16:9)", width: 7680, height: 4320 },
  { label: "1080 × 1920 (9:16)", width: 1080, height: 1920 },
  { label: "1440 × 2560 (9:16)", width: 1440, height: 2560 },
  { label: "2160 × 3840 (9:16)", width: 2160, height: 3840 },
];

export const FRAME_RATES = [23.976, 24, 25, 29.97, 30, 50, 59.94, 60] as const;

/** ffmpeg encoder names a codec id can map to, checked against the shell report. */
const VIDEO_ENCODER_HINTS: Readonly<Record<string, readonly string[]>> = {
  h264: ["h264", "libx264", "h264_nvenc", "h264_qsv", "h264_amf", "h264_videotoolbox"],
  h265: ["h265", "libx265", "hevc_nvenc", "hevc_qsv", "hevc_amf"],
  av1: ["av1", "libaom-av1", "libsvtav1", "av1_nvenc", "av1_qsv"],
  vp9: ["vp9", "libvpx-vp9", "vp9_qsv"],
  vp8: ["vp8", "libvpx"],
  prores422: ["prores422", "prores_ks", "prores"],
  prores422_lt: ["prores422_lt", "prores_ks", "prores"],
  prores422_hq: ["prores422_hq", "prores_ks", "prores"],
  prores4444: ["prores4444", "prores_ks", "prores"],
  prores4444_xq: ["prores4444_xq", "prores_ks", "prores"],
  prores_raw: ["prores_raw", "prores_ks"],
  dnxhd: ["dnxhd", "libdnxhd"],
  dnxhr: ["dnxhd", "libdnxhd"],
  dnxhr_lb: ["dnxhd", "libdnxhd"],
  mpeg2: ["mpeg2", "mpeg2video"],
  mpeg4: ["mpeg4", "libxvid"],
  jpeg2000: ["jpeg2000", "libopenjpeg"],
  cineform: ["cineform", "cfhd"],
  huffyuv: ["huffyuv", "ffvhuff"],
  utvideo: ["utvideo"],
  uncompressed: ["uncompressed", "rawvideo", "ffv1"],
  png: ["png"],
  exr: ["exr", "openexr"],
  dpx: ["dpx"],
  jpeg: ["jpeg", "mjpeg"],
  targa: ["targa"],
};

const AUDIO_ENCODER_HINTS: Readonly<Record<string, readonly string[]>> = {
  aac: ["aac", "libfdk_aac"],
  mp3: ["mp3", "libmp3lame"],
  pcm: ["pcm", "pcm_s16le", "pcm_s24le", "pcm_f32le"],
  flac: ["flac"],
  opus: ["opus", "libopus"],
  vorbis: ["vorbis", "libvorbis"],
  ac3: ["ac3"],
  eac3: ["eac3"],
  alac: ["alac"],
};

function hasEncoderReport(caps?: EncoderCapabilities | null): boolean {
  return Boolean(caps && Object.keys(caps.videoEncoders ?? {}).length > 0);
}

function encoderAvailable(
  table: Readonly<Record<string, string>> | undefined,
  hints: readonly string[],
): boolean {
  if (!table) return false;
  return hints.some((key) => typeof table[key] === "string" && table[key].length > 0);
}

/** Video codecs legal in this container AND advertised by the shell, if known. */
export function legalCodecs(container: Container, caps?: EncoderCapabilities | null): ExportCodec[] {
  const allowed = CODECS_BY_CONTAINER[container] ?? [];
  if (!hasEncoderReport(caps)) return [...allowed];
  return allowed.filter((codec) =>
    encoderAvailable(caps?.videoEncoders, VIDEO_ENCODER_HINTS[codec] ?? [codec]),
  );
}

/** Audio codecs legal in this container AND advertised by the shell, if known. */
export function legalAudioCodecs(container: Container, caps?: EncoderCapabilities | null): ExportAudioCodec[] {
  const allowed = AUDIO_BY_CONTAINER[container] ?? ["none"];
  if (!caps || Object.keys(caps.audioEncoders ?? {}).length === 0) return [...allowed];
  return allowed.filter(
    (codec) =>
      codec === "none" ||
      encoderAvailable(caps.audioEncoders, AUDIO_ENCODER_HINTS[codec] ?? [codec]),
  );
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function num(value: unknown, fallback: number, min: number, max: number): number {
  if (typeof value !== "number" || !Number.isFinite(value)) return fallback;
  return Math.min(max, Math.max(min, value));
}

export function qualityScale(
  caps: EncoderCapabilities | null | undefined,
  codec: string,
): { min: number; max: number; default: number } {
  const scale = caps?.qualityScales?.[codec];
  const min = scale && Number.isFinite(scale.min) ? scale.min : 0;
  const max = scale && Number.isFinite(scale.max) ? scale.max : 100;
  const fallback = scale && Number.isFinite(scale.default) ? scale.default : 75;
  return { min, max, default: Math.min(max, Math.max(min, fallback)) };
}

/** Suggested starting point; source values come from the real timeline. */
export function defaultConfig(source?: {
  width?: number | null;
  height?: number | null;
  fps?: number | null;
}): ExportConfiguration {
  return {
    version: CONFIG_VERSION,
    renderingProfile: getRenderingProfile(),
    container: "mp4",
    video: {
      enabled: true,
      codec: "h264",
      profile: "High",
      level: "4.2",
      width: Math.round(num(source?.width, 1920, 16, 8192) / 2) * 2,
      height: Math.round(num(source?.height, 1080, 16, 8192) / 2) * 2,
      frameRate: num(source?.fps, 30, 1, 240),
      rateControl: "vbr",
      targetBitrateKbps: 16000,
      maxBitrateKbps: 24000,
      bufferSizeKb: 32000,
      quality: 75,
      accel: "auto",
      gopSize: 60,
      preset: "medium",
    },
    audio: { enabled: true, codec: "aac", bitrateKbps: 192, sampleRate: 48000, channels: "stereo" },
    processing: { hdr: false },
    output: { directory: "", filename: "Octavius_Export", overwrite: false },
  };
}

/** Validate and clamp an unknown wire value into the canonical v1 shape. */
export function coerceConfig(raw: unknown, caps?: EncoderCapabilities | null): ExportConfiguration {
  const base = defaultConfig();
  const root = isRecord(raw) ? raw : {};
  const v = isRecord(root.video) ? root.video : {};
  const a = isRecord(root.audio) ? root.audio : {};
  const p = isRecord(root.processing) ? root.processing : {};
  const o = isRecord(root.output) ? root.output : {};

  const container: Container =
    typeof root.container === "string" && root.container in CODECS_BY_CONTAINER
      ? (root.container as Container)
      : base.container;
  const codecs = legalCodecs(container, caps);
  const codec =
    typeof v.codec === "string" && codecs.includes(v.codec as ExportCodec)
      ? (v.codec as ExportCodec)
      : (codecs[0] ?? "h264");
  const audios = legalAudioCodecs(container, caps);
  const audioCodec =
    typeof a.codec === "string" && audios.includes(a.codec as ExportAudioCodec)
      ? (a.codec as ExportAudioCodec)
      : (audios.find((c) => c !== "none") ?? "none");

  const rateControl: RateControl =
    v.rateControl === "cbr" || v.rateControl === "vbr" || v.rateControl === "cq"
      ? v.rateControl
      : base.video.rateControl;
  const scale = qualityScale(caps, codec);
  const width = Math.round(num(v.width, base.video.width, 16, 8192) / 2) * 2;
  const height = Math.round(num(v.height, base.video.height, 16, 8192) / 2) * 2;
  const bitDepth = num(v.bitDepth, 8, 8, 16);
  const audioBitDepth = num(a.bitDepth, 16, 8, 32);

  return {
    version: CONFIG_VERSION,
    renderingProfile: coerceRenderingProfile(root.renderingProfile),
    container,
    video: {
      enabled: typeof v.enabled === "boolean" ? v.enabled : base.video.enabled,
      codec,
      ...(typeof v.profile === "string" && v.profile.trim() ? { profile: v.profile } : {}),
      ...(typeof v.level === "string" && v.level.trim() ? { level: v.level } : {}),
      width,
      height,
      frameRate: num(v.frameRate, base.video.frameRate, 1, 240),
      rateControl,
      ...(rateControl !== "cq"
        ? { targetBitrateKbps: num(v.targetBitrateKbps, base.video.targetBitrateKbps!, 1, 1_000_000) }
        : {}),
      ...(rateControl === "vbr"
        ? {
            maxBitrateKbps: num(v.maxBitrateKbps, base.video.maxBitrateKbps!, 1, 1_000_000),
            // Issue #11: the native H.264 encoder carries no VBV/buffer
            // model (EncoderConfig has no buffer field), so bufferSizeKb is
            // dropped for that backend instead of being silently ignored.
            // The FFmpeg muxer path honors it via -bufsize.
            ...(v.backend === "native-h264"
              ? {}
              : { bufferSizeKb: num(v.bufferSizeKb, base.video.bufferSizeKb!, 0, 1_000_000) }),
          }
        : {}),
      ...(rateControl === "cq" ? { quality: num(v.quality, scale.default, scale.min, scale.max) } : {}),
      ...(typeof v.pixelFormat === "string" && v.pixelFormat.trim() ? { pixelFormat: v.pixelFormat } : {}),
      ...(bitDepth !== 8 ? { bitDepth } : {}),
      gopSize: num(v.gopSize, base.video.gopSize!, 1, 3600),
      ...(typeof v.preset === "string" && v.preset.trim() ? { preset: v.preset } : {}),
      accel: v.accel === "hardware" || v.accel === "software" ? v.accel : "auto",
      ...(typeof v.gpu === "string" && v.gpu.trim() ? { gpu: v.gpu } : {}),
      ...(v.backend === "native-h264" || v.backend === "ffmpeg" ? { backend: v.backend } : {}),
    },
    audio: {
      enabled: typeof a.enabled === "boolean" ? a.enabled : base.audio.enabled,
      codec: audioCodec,
      ...(audioCodec !== "none" && audioCodec !== "pcm"
        ? { bitrateKbps: num(a.bitrateKbps, base.audio.bitrateKbps!, 8, 1536) }
        : {}),
      sampleRate: a.sampleRate === 44100 || a.sampleRate === 48000 ? a.sampleRate : base.audio.sampleRate,
      channels: a.channels === "mono" ? "mono" : "stereo",
      ...(audioCodec === "pcm" ? { bitDepth: audioBitDepth } : {}),
    },
    processing: {
      ...(typeof p.colorSpace === "string" && p.colorSpace.trim() ? { colorSpace: p.colorSpace } : {}),
      ...(typeof p.primaries === "string" && p.primaries.trim() ? { primaries: p.primaries } : {}),
      ...(typeof p.transfer === "string" && p.transfer.trim() ? { transfer: p.transfer } : {}),
      ...(typeof p.matrix === "string" && p.matrix.trim() ? { matrix: p.matrix } : {}),
      hdr: p.hdr === true,
    },
    output: {
      directory: typeof o.directory === "string" ? o.directory : "",
      filename:
        typeof o.filename === "string" && o.filename.trim() ? o.filename.trim() : base.output.filename,
      overwrite: o.overwrite === true,
    },
  };
}
