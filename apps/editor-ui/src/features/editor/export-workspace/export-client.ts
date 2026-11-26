/**
 * export-workspace/export-client.ts — typed IPC surface for the export page.
 *
 * Command strings stay literal at the invoke site (the repo's bridge-wiring
 * gate reads source text). Every method degrades to null/false outside the
 * native shell rather than inventing a result.
 */

import { invokeNative } from "../bridge/native-event-bridge";
import { coerceCapabilities, type ExportCapabilities } from "../render/export/export-capabilities";
import { qualityScale, type ExportConfiguration } from "../render/export/export-config";

export type NativeInvoke = <T>(
  command: string,
  args?: Record<string, unknown>,
) => Promise<T> | null;

export type ExportStatus = "Idle" | "Queued" | "Running" | "Done" | "Failed" | "Cancelled" | (string & {});

/** Verbatim `ExportJob` wire shape from `octavius_app::export_manager`. */
export interface ExportJobWire {
  id: string;
  name: string;
  status: ExportStatus;
  progress_0_1: number;
  range_in_ms?: number | null;
  range_out_ms?: number | null;
  output?: string | null;
  error?: string | null;
}

export interface ExportProgressWire {
  job_id: string;
  name?: string;
  progress_0_1: number;
  stage?: string;
  message?: string;
  done_frames?: number;
  total_frames?: number;
}

export interface ExportDoneWire {
  job_id: string;
  ok: boolean;
  cancelled?: boolean;
  output?: string;
  error?: string | null;
}

/** Same arguments as the existing start command, plus the authoritative config. */
export interface StartExportArgs {
  outputPath: string;
  assetDir: string;
  fps: number;
  width: number;
  height: number;
  container: string;
  codec: string;
  audioCodec: string;
  quality: "low" | "medium" | "high" | "ultra";
  rangeInMs: number;
  rangeOutMs: number;
  config: ExportConfiguration;
}

export function qualityLabel(config: ExportConfiguration, caps: ExportCapabilities | null): StartExportArgs["quality"] {
  const scale = qualityScale(caps, config.video.codec);
  const value = config.video.quality ?? scale.default;
  const span = Math.max(1, scale.max - scale.min);
  const ratio = (value - scale.min) / span;
  if (ratio <= 0.33) return "low";
  if (ratio <= 0.66) return "medium";
  if (ratio <= 0.9) return "high";
  return "ultra";
}

/** Build start arguments from the canonical config; no second source of truth. */
export function startArgsFromConfig(
  config: ExportConfiguration,
  source: { width: number | null; height: number | null; fps: number | null; durationMs: number | null },
  caps: ExportCapabilities | null,
): StartExportArgs {
  return {
    outputPath: config.output.directory,
    assetDir: "",
    fps: Math.max(1, Math.round(config.video.frameRate || source.fps || 30)),
    width: config.video.width,
    height: config.video.height,
    container: config.container,
    codec: config.video.codec,
    audioCodec: config.audio.codec,
    quality: qualityLabel(config, caps),
    rangeInMs: 0,
    rangeOutMs: Math.max(0, source.durationMs ?? 0),
    config,
  };
}

function settle<T>(pending: Promise<T> | null): Promise<T | null> {
  return pending ?? Promise.resolve(null);
}

export function fetchCapabilities(invoke: NativeInvoke = invokeNative): Promise<ExportCapabilities | null> {
  return settle(invoke<unknown>("octavius_export_capabilities")).then((raw) =>
    raw === null ? null : coerceCapabilities(raw),
  );
}

export function fetchExportStatus(invoke: NativeInvoke = invokeNative): Promise<ExportJobWire[]> {
  return settle(invoke<unknown>("octavius_export_status")).then((raw) =>
    Array.isArray(raw) ? (raw as ExportJobWire[]) : [],
  );
}

export function startExport(args: StartExportArgs, invoke: NativeInvoke = invokeNative): Promise<string | null> {
  return settle(invoke<string>("octavius_export_start", { ...args }));
}

export function cancelExport(jobId: string, invoke: NativeInvoke = invokeNative): Promise<boolean> {
  return settle(invoke<boolean>("octavius_export_cancel", { jobId })).then((ok) => ok === true);
}

export interface PreviewFrame {
  pngBase64: string;
  width: number;
  height: number;
}

/** `octavius_render_frame` → base64 PNG (no data-url prefix on the wire). */
export function renderPreviewFrame(
  timeMs: number,
  width: number,
  height: number,
  invoke: NativeInvoke = invokeNative,
): Promise<PreviewFrame | null> {
  return settle(
    invoke<{ png_base64?: string; pngBase64?: string; width?: number; height?: number }>(
      "octavius_render_frame",
      { timeMs, width, height, reason: "export-workspace-preview" },
    ),
  ).then((frame) => {
    if (!frame) return null;
    const base64 = frame.png_base64 ?? frame.pngBase64;
    if (typeof base64 !== "string" || base64.length === 0) return null;
    return {
      pngBase64: base64,
      width: typeof frame.width === "number" ? frame.width : width,
      height: typeof frame.height === "number" ? frame.height : height,
    };
  });
}
