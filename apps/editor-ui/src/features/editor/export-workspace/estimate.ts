/**
 * export-workspace/estimate.ts — honest, derived size estimate.
 *
 * No magic "example" number: the value comes from the canonical config and
 * the real timeline duration. CQ modes are explicitly approximate because the
 * shell reports a quality scale, not a bitrate.
 */

import type { ExportConfiguration } from "../render/export/export-config";
import { isSequence } from "../render/export/export-formats";

export interface SizeEstimate {
  bytes: number;
  approximate: boolean;
  label: string;
}

const SEQUENCE_BYTES_PER_PIXEL: Readonly<Record<string, number>> = {
  png: 0.55,
  exr: 1.8,
  dpx: 3.2,
  jpeg: 0.18,
  targa: 1.1,
};

function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "—";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value >= 10 || unit === 0 ? value.toFixed(1) : value.toFixed(2)} ${units[unit]}`;
}

/** Rough bits-per-pixel target for quality-mode codecs. */
function qualityBpp(config: ExportConfiguration): number {
  const codec = config.video.codec;
  const quality = config.video.quality ?? 75;
  const factor = Math.min(1.5, Math.max(0.35, quality / 75));
  if (codec.includes("prores") || codec === "cineform") return 0.9 * factor;
  if (codec.startsWith("dnx")) return 0.75 * factor;
  if (codec === "h265" || codec === "av1" || codec === "vp9") return 0.055 * factor;
  if (codec === "uncompressed" || codec === "huffyuv" || codec === "utvideo") return 1.5;
  return 0.12 * factor;
}

export function estimateSize(config: ExportConfiguration, durationMs: number): SizeEstimate {
  if (!Number.isFinite(durationMs) || durationMs <= 0) {
    return { bytes: 0, approximate: true, label: "—" };
  }
  const seconds = durationMs / 1000;
  const pixels = config.video.width * config.video.height;
  let videoBytes = 0;
  let approximate = false;

  if (isSequence(config.container)) {
    const frames = Math.max(1, Math.ceil(seconds * config.video.frameRate));
    const bpp = SEQUENCE_BYTES_PER_PIXEL[config.video.codec] ?? 1;
    videoBytes = pixels * bpp * frames;
    approximate = true;
  } else if (config.video.rateControl === "cbr") {
    videoBytes = ((config.video.targetBitrateKbps ?? 16000) * 1000 * seconds) / 8;
  } else if (config.video.rateControl === "vbr") {
    const target = config.video.targetBitrateKbps ?? 16000;
    const max = Math.max(target, config.video.maxBitrateKbps ?? target * 1.5);
    videoBytes = (((target * 0.7 + max * 0.3) * 1000 * seconds) / 8) * 1.02;
    approximate = true;
  } else {
    videoBytes =
      pixels * qualityBpp(config) * Math.max(1, config.video.frameRate) * seconds;
    approximate = true;
  }

  let audioBytes = 0;
  if (config.audio.enabled && config.audio.codec !== "none") {
    if (config.audio.codec === "pcm") {
      const depth = config.audio.bitDepth ?? 16;
      const channels = config.audio.channels === "mono" ? 1 : 2;
      audioBytes = config.audio.sampleRate * channels * (depth / 8) * seconds;
    } else {
      audioBytes = ((config.audio.bitrateKbps ?? 192) * 1000 * seconds) / 8;
    }
  }

  const containerOverhead = isSequence(config.container) ? 1.005 : 1.02;
  const bytes = Math.max(0, (videoBytes + audioBytes) * containerOverhead);
  return { bytes, approximate, label: `${approximate ? "~" : ""}${formatBytes(bytes)}` };
}
