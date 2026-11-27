/**
 * render/export/export-capabilities.ts — wire shape and feature gates.
 *
 * `octavius_export_capabilities()` reports what THIS ffmpeg build can actually
 * do. Absent data is never treated as "supported": an option with no evidence
 * is disabled with a reason, so the UI cannot offer an encoder, an HDR mode or
 * a colour tag the shell cannot produce.
 */

import type { Container, EncoderCapabilities } from "./export-config";
import { legalAudioCodecs, legalCodecs } from "./export-config";
import { CONTAINER_LABELS } from "./export-formats";

export interface QualityScale {
  min: number;
  max: number;
  default: number;
  label: string;
}

/** One row of the Rust `EncoderCapability` registry (serde camelCase). */
export interface EncoderCapabilityWire {
  codec: string;
  backend: string;
  /** compiled | installed | detected | verified — never conflated. */
  evidence: string;
  profiles: string[];
  pixelFormats: string[];
  bitDepths: number[];
  chromaFormats: string[];
  rateControls: string[];
  multipass: boolean;
  alpha: boolean;
  hdr: boolean;
  maxWidth: number;
  maxHeight: number;
  maxFpsNum: number;
  maxFpsDen: number;
}

export interface ExportCapabilities extends EncoderCapabilities {
  ffmpegVersion: string;
  containers: string[];
  videoEncoders: Record<string, string>;
  audioEncoders: Record<string, string>;
  hw: { detected: string[]; verified: string[] };
  qualityScales: Record<string, QualityScale>;
  presets: string[];
  /** Unified encoder registry; absent means an older shell (no native backend). */
  encoders?: EncoderCapabilityWire[];
  /** Optional declarations from newer shells; absent means unsupported. */
  hdrCodecs?: string[];
  bFrameCodecs?: string[];
  faststartContainers?: string[];
  metadataContainers?: string[];
  pixelFormats?: Record<string, string[]>;
  bitDepths?: Record<string, number[]>;
  profiles?: Record<string, string[]>;
  levels?: Record<string, string[]>;
  colorSpaces?: { spaces?: string[]; primaries?: string[]; transfers?: string[]; matrices?: string[] };
  threadsSupported?: boolean;
  streamMapping?: boolean;
}

export function emptyCapabilities(): ExportCapabilities {
  return {
    ffmpegVersion: "",
    containers: [],
    videoEncoders: {},
    audioEncoders: {},
    hw: { detected: [], verified: [] },
    qualityScales: {},
    presets: [],
  };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function strings(value: unknown): string[] {
  return Array.isArray(value) ? value.filter((v): v is string => typeof v === "string") : [];
}

function stringMap(value: unknown): Record<string, string> {
  if (!isRecord(value)) return {};
  const out: Record<string, string> = {};
  for (const [key, val] of Object.entries(value)) {
    if (typeof val === "string" && val.length > 0) out[key] = val;
  }
  return out;
}

function encoderCapabilities(value: unknown): EncoderCapabilityWire[] {
  if (!Array.isArray(value)) return [];
  return value.flatMap((row): EncoderCapabilityWire[] => {
    if (!isRecord(row) || typeof row.codec !== "string" || typeof row.backend !== "string") return [];
    const numberList = (v: unknown): number[] =>
      Array.isArray(v)
        ? v.filter((n): n is number => typeof n === "number" && Number.isFinite(n))
        : [];
    return [{
      codec: row.codec,
      backend: row.backend,
      evidence: typeof row.evidence === "string" ? row.evidence : "compiled",
      profiles: strings(row.profiles),
      pixelFormats: strings(row.pixelFormats),
      bitDepths: numberList(row.bitDepths),
      chromaFormats: strings(row.chromaFormats),
      rateControls: strings(row.rateControls),
      multipass: row.multipass === true,
      alpha: row.alpha === true,
      hdr: row.hdr === true,
      maxWidth: typeof row.maxWidth === "number" ? row.maxWidth : 0,
      maxHeight: typeof row.maxHeight === "number" ? row.maxHeight : 0,
      maxFpsNum: typeof row.maxFpsNum === "number" ? row.maxFpsNum : 0,
      maxFpsDen: typeof row.maxFpsDen === "number" ? row.maxFpsDen : 1,
    }];
  });
}

/** Defensive read of the shell payload; unknown fields stay unknown. */
export function coerceCapabilities(raw: unknown): ExportCapabilities {
  const root = isRecord(raw) ? raw : {};
  const hw = isRecord(root.hw) ? root.hw : {};
  const scales: Record<string, QualityScale> = {};
  if (isRecord(root.qualityScales)) {
    for (const [key, value] of Object.entries(root.qualityScales)) {
      if (!isRecord(value)) continue;
      const rawMin = typeof value.min === "number" && Number.isFinite(value.min) ? value.min : 0;
      const rawMax = typeof value.max === "number" && Number.isFinite(value.max) ? value.max : 100;
      const min = Math.min(rawMin, rawMax);
      const max = Math.max(rawMin, rawMax);
      const dflt = typeof value.default === "number" && Number.isFinite(value.default) ? value.default : 75;
      scales[key] = {
        min,
        max,
        default: Math.min(max, Math.max(min, dflt)),
        label: typeof value.label === "string" ? value.label : key,
      };
    }
  }
  const extras = isRecord(root.bitDepths) ? root.bitDepths : {};
  const bitDepths: Record<string, number[]> = {};
  for (const [key, value] of Object.entries(extras)) {
    if (Array.isArray(value)) {
      bitDepths[key] = value.filter(
        (n): n is number => typeof n === "number" && Number.isFinite(n),
      );
    }
  }
  const color = isRecord(root.colorSpaces) ? root.colorSpaces : {};
  return {
    ffmpegVersion: typeof root.ffmpegVersion === "string" ? root.ffmpegVersion : "",
    containers: strings(root.containers),
    videoEncoders: stringMap(root.videoEncoders),
    audioEncoders: stringMap(root.audioEncoders),
    hw: { detected: strings(hw.detected), verified: strings(hw.verified) },
    qualityScales: scales,
    presets: strings(root.presets),
    ...(root.encoders !== undefined ? { encoders: encoderCapabilities(root.encoders) } : {}),
    ...(root.hdrCodecs !== undefined ? { hdrCodecs: strings(root.hdrCodecs) } : {}),
    ...(root.bFrameCodecs !== undefined ? { bFrameCodecs: strings(root.bFrameCodecs) } : {}),
    ...(root.faststartContainers !== undefined
      ? { faststartContainers: strings(root.faststartContainers) }
      : {}),
    ...(root.metadataContainers !== undefined
      ? { metadataContainers: strings(root.metadataContainers) }
      : {}),
    ...(root.pixelFormats !== undefined ? { pixelFormats: stringMapList(root.pixelFormats) } : {}),
    ...(Object.keys(bitDepths).length > 0 ? { bitDepths } : {}),
    ...(root.profiles !== undefined ? { profiles: stringMapList(root.profiles) } : {}),
    ...(root.levels !== undefined ? { levels: stringMapList(root.levels) } : {}),
    ...(Object.keys(color).length > 0
      ? {
          colorSpaces: {
            ...(color.spaces !== undefined ? { spaces: strings(color.spaces) } : {}),
            ...(color.primaries !== undefined ? { primaries: strings(color.primaries) } : {}),
            ...(color.transfers !== undefined ? { transfers: strings(color.transfers) } : {}),
            ...(color.matrices !== undefined ? { matrices: strings(color.matrices) } : {}),
          },
        }
      : {}),
    ...(root.threadsSupported === true ? { threadsSupported: true } : {}),
    ...(root.streamMapping === true ? { streamMapping: true } : {}),
  };
}

function stringMapList(value: unknown): Record<string, string[]> {
  if (!isRecord(value)) return {};
  const out: Record<string, string[]> = {};
  for (const [key, val] of Object.entries(value)) {
    if (Array.isArray(val)) out[key] = strings(val);
  }
  return out;
}

/** True once the shell has answered with an actual capability report. */
export function hasCapabilities(caps: ExportCapabilities | null): caps is ExportCapabilities {
  return Boolean(caps && (caps.ffmpegVersion || caps.containers.length || Object.keys(caps.videoEncoders).length));
}

export function containersFor(caps: ExportCapabilities | null): Container[] {
  const all = Object.keys(CONTAINER_LABELS) as Container[];
  if (!hasCapabilities(caps)) return all;
  const reported = new Set(caps!.containers);
  return all.filter((c) => reported.has(c));
}

export function containerSupported(caps: ExportCapabilities | null, container: Container): boolean {
  return containersFor(caps).includes(container);
}

export function videoCodecSupported(caps: ExportCapabilities | null, container: Container, codec: string): boolean {
  return legalCodecs(container, caps).includes(codec as never);
}

export function audioCodecSupported(caps: ExportCapabilities | null, container: Container, codec: string): boolean {
  return legalAudioCodecs(container, caps).includes(codec as never);
}

export function hdrSupported(caps: ExportCapabilities | null, codec: string): boolean {
  return Boolean(hasCapabilities(caps) && caps!.hdrCodecs?.includes(codec));
}

export function gpuVerified(caps: ExportCapabilities | null, gpu: string | undefined): boolean {
  return Boolean(gpu && hasCapabilities(caps) && caps!.hw.verified.includes(gpu));
}

export function featureReason(label: string): string {
  return `${label} is not reported by this export shell.`;
}
