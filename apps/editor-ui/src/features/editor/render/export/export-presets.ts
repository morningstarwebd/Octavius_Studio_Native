/**
 * render/export/export-presets.ts — real, capability-filtered output presets.
 *
 * A preset is a configuration transformation, never a visual state. Choosing
 * one replaces the canonical config, and a preset whose required encoder is
 * missing from the shell's capability report is disabled with a reason instead
 * of silently falling back to a different codec.
 */

import {
  coerceConfig,
  legalAudioCodecs,
  legalCodecs,
  type ExportConfiguration,
} from "./export-config";
import {
  containerSupported,
  hasCapabilities,
  type ExportCapabilities,
} from "./export-capabilities";

export interface PresetAvailability {
  available: boolean;
  reason?: string;
}

export interface ExportPreset {
  id: string;
  label: string;
  description: string;
  availability: (caps: ExportCapabilities | null) => PresetAvailability;
  apply: (base: ExportConfiguration, caps: ExportCapabilities | null) => ExportConfiguration;
}

function requires(
  container: ExportConfiguration["container"],
  codec: string,
  audio: string,
  needsReport: boolean,
): (caps: ExportCapabilities | null) => PresetAvailability {
  return (caps) => {
    if (!hasCapabilities(caps)) {
      return needsReport
        ? { available: false, reason: "Encoder capability report is unavailable in this shell." }
        : { available: true };
    }
    if (!containerSupported(caps, container)) {
      return { available: false, reason: `${container.toUpperCase()} muxer is not available.` };
    }
    if (!legalCodecs(container, caps).includes(codec as never)) {
      return { available: false, reason: `${codec} encoder is not available in this build.` };
    }
    if (audio !== "none" && !legalAudioCodecs(container, caps).includes(audio as never)) {
      return { available: false, reason: `${audio} audio encoder is not available in this build.` };
    }
    return { available: true };
  };
}

function format(
  base: ExportConfiguration,
  patch: Partial<ExportConfiguration["video"]>,
  container: ExportConfiguration["container"] = "mp4",
  codec = "h264",
  audio = "aac",
): ExportConfiguration {
  return {
    ...base,
    container,
    video: { ...base.video, ...patch, codec },
    audio: { ...base.audio, codec: audio, enabled: audio !== "none" },
  };
}

export const EXPORT_PRESETS: readonly ExportPreset[] = [
  {
    id: "custom",
    label: "Custom",
    description: "Start from the current timeline and choose every setting.",
    availability: () => ({ available: true }),
    apply: (base) => base,
  },
  {
    id: "youtube",
    label: "YouTube",
    description: "1080p H.264 / AAC, VBR 16–24 Mbps.",
    availability: requires("mp4", "h264", "aac", false),
    apply: (base) =>
      format(
        base,
        {
          width: 1920,
          height: 1080,
          rateControl: "vbr",
          targetBitrateKbps: 16000,
          maxBitrateKbps: 24000,
          bufferSizeKb: 32000,
          gopSize: Math.round(base.video.frameRate * 2),
        },
        "mp4",
        "h264",
        "aac",
      ),
  },
  {
    id: "instagram",
    label: "Instagram / Reels",
    description: "Vertical 1080 × 1920, H.264 / AAC.",
    availability: requires("mp4", "h264", "aac", false),
    apply: (base) =>
      format(
        base,
        {
          width: 1080,
          height: 1920,
          rateControl: "vbr",
          targetBitrateKbps: 12000,
          maxBitrateKbps: 18000,
          bufferSizeKb: 24000,
        },
        "mp4",
        "h264",
        "aac",
      ),
  },
  {
    id: "tiktok",
    label: "TikTok",
    description: "Vertical 1080 × 1920, H.264 / AAC.",
    availability: requires("mp4", "h264", "aac", false),
    apply: (base) =>
      format(
        base,
        {
          width: 1080,
          height: 1920,
          rateControl: "vbr",
          targetBitrateKbps: 12000,
          maxBitrateKbps: 18000,
          bufferSizeKb: 24000,
        },
        "mp4",
        "h264",
        "aac",
      ),
  },
  {
    id: "vimeo",
    label: "Vimeo",
    description: "1080p H.264 / AAC, CBR target 20 Mbps.",
    availability: requires("mp4", "h264", "aac", false),
    apply: (base) =>
      format(
        base,
        {
          width: 1920,
          height: 1080,
          rateControl: "cbr",
          targetBitrateKbps: 20000,
        },
        "mp4",
        "h264",
        "aac",
      ),
  },
  {
    id: "broadcast",
    label: "Broadcast",
    description: "MXF DNxHD with PCM at 25 fps — only when the shell supports it.",
    availability: requires("mxf", "dnxhd", "pcm", true),
    apply: (base) =>
      format(
        base,
        { width: 1920, height: 1080, frameRate: 25, rateControl: "cq", quality: 75 },
        "mxf",
        "dnxhd",
        "pcm",
      ),
  },
  {
    id: "archive",
    label: "Archive / Master",
    description: "QuickTime ProRes 422 HQ with PCM — only when the shell supports it.",
    availability: requires("mov", "prores422_hq", "pcm", true),
    apply: (base) =>
      format(base, { rateControl: "cq", quality: 75 }, "mov", "prores422_hq", "pcm"),
  },
];

export function presetById(id: string): ExportPreset | undefined {
  return EXPORT_PRESETS.find((p) => p.id === id);
}

/** Apply a preset and re-validate against the same capability report. */
export function applyPreset(
  id: string,
  base: ExportConfiguration,
  caps: ExportCapabilities | null,
): ExportConfiguration {
  const preset = presetById(id);
  if (!preset || !preset.availability(caps).available) return coerceConfig(base, caps);
  return coerceConfig(preset.apply(base, caps), caps);
}
