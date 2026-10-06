/**
 * media/pipeline/normalize.ts
 *
 * Normalizes a validated probe result into the values the editor actually
 * consumes. Pure and immutable — the probe is passed through unchanged.
 * Normalization covers: schema-version check, duration clamping, frame-rate
 * extraction, rotation to [0, 360), VFR flagging, and display-dimension
 * correction (pixel aspect ratio + 90/270 rotation). Any adjustments are
 * reported as non-fatal warnings, never as silent mutations.
 */

import type { ImportDiagnostic, MediaProbeResult } from "../types";
import { MEDIA_PROBE_RESULT_VERSION } from "../types";
import type { MediaKind } from "../kinds";
import { deriveKind } from "../kinds";
import type { MediaVideoStreamInfo } from "../types";

export interface NormalizedMedia {
  kind: MediaKind;
  /** Immutable passthrough of the probed result. */
  probe: MediaProbeResult;
  /** Clamped, rounded duration in milliseconds. */
  durationMs: number;
  frameRate?: number;
  /** Rotation normalized to [0, 360) degrees; 0 when absent. */
  rotation: number;
  vfr: boolean;
  /** Square-pixel display width (PAR- and rotation-corrected). */
  width?: number;
  /** Square-pixel display height (PAR- and rotation-corrected). */
  height?: number;
  warnings: readonly ImportDiagnostic[];
}

function normalizeRotation(value: number | undefined): number {
  if (value === undefined || !Number.isFinite(value)) return 0;
  return ((value % 360) + 360) % 360;
}

/**
 * Normalize a probe result into editor-facing values. Never mutates the input.
 */
export function normalizeProbeResult(probe: MediaProbeResult): NormalizedMedia {
  const warnings: ImportDiagnostic[] = [];

  if (probe.version !== MEDIA_PROBE_RESULT_VERSION) {
    warnings.push({
      code: "LOW_CONFIDENCE_METADATA",
      severity: "warning",
      message: `Probe schema version ${probe.version} is newer than the supported ${MEDIA_PROBE_RESULT_VERSION}; some values may be incomplete.`,
    });
  }

  // The kind comes from the streams the probe actually read, not from the
  // container id alone. ISO-BMFF and Matroska both carry pictures and samples,
  // so `.m4a` and an audio-only `.mkv` are the same container as their video
  // counterparts — classifying them by container put them on a video track,
  // where the mixer never looks for them and the clip was silent.
  const kind: MediaKind = deriveKind({
    streamKinds: probe.streams.map((s) => s.kind),
    container: probe.container,
  });
  const durationMs = Math.max(0, Math.round(probe.durationMs.value ?? 0));
  const frameRate =
    probe.frameRate?.value && probe.frameRate.value > 0 ? probe.frameRate.value : undefined;
  const rotation = normalizeRotation(probe.rotation?.value);
  const vfr = probe.vfr?.value ?? false;

  if (vfr && probe.frameRate) {
    warnings.push({
      code: "LOW_CONFIDENCE_METADATA",
      severity: "warning",
      message: "This file uses variable frame rate; the reported frame rate is an estimate.",
    });
  }

  const video = probe.streams.find((s): s is MediaVideoStreamInfo => s.kind === "video");
  let width = video?.width;
  let height = video?.height;

  const par = probe.color?.pixelAspectRatio?.value;
  if (width && height && par && par.x > 0 && par.y > 0 && par.x !== par.y) {
    width = Math.round((width * par.x) / par.y);
    warnings.push({
      code: "LOW_CONFIDENCE_METADATA",
      severity: "info",
      message: `Pixel aspect ratio ${par.x}:${par.y} applied; display dimensions normalized.`,
    });
  }

  if (width && height && (rotation === 90 || rotation === 270)) {
    const swap = width;
    width = height;
    height = swap;
  }

  return { kind, probe, durationMs, frameRate, rotation, vfr, width, height, warnings };
}
