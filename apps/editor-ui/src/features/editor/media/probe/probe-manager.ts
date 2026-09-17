/**
 * media/probe/probe-manager.ts
 *
 * Runs probe providers in priority order and merges their results into a
 * single canonical MediaProbeResult. The browser fast-path answers first
 * (instant); the MediaInfo deep probe then upgrades codecs, rotation, VFR and
 * HDR. Merging keeps the highest-confidence value per field so a guess never
 * overwrites an exact reading.
 *
 * Providers never throw — failures surface as diagnostics so the manager can
 * keep falling back instead of aborting the import.
 */

import type {
  ImportDiagnostic,
  MediaColorInfo,
  MediaProbeResult,
  ProbeValue,
  MediaStreamInfo,
} from "../types";
import { MEDIA_PROBE_RESULT_VERSION, mergeProbeValue, unknownValue } from "../types";
import type { MediaProbeProvider } from "./probe-provider";
import { browserProbeProvider } from "./browser-probe";
import { mediaInfoProbeProvider } from "./media-info-probe";
import { nativeProbeProvider } from "./native-probe";

/** Providers with priority < this are "fast" (metadata-only). */
export const FAST_PROBE_MAX_PRIORITY = 15;

function hasNonUnknownContainer(result: MediaProbeResult): boolean {
  return result.container !== "unknown";
}

function hasStreams(result: MediaProbeResult): boolean {
  return result.streams.length > 0;
}

function mergeValue<T>(primary: ProbeValue<T> | undefined, secondary: ProbeValue<T> | undefined): ProbeValue<T> | undefined {
  if (primary && secondary) return mergeProbeValue(primary, secondary);
  return secondary ?? primary;
}

function mergeDiagnostics(a: readonly ImportDiagnostic[], b: readonly ImportDiagnostic[]): ImportDiagnostic[] {
  const combined = [...a, ...b];
  const anyOk = combined.some((d) => d.code === "OK");
  // A provider that failed to open the file shouldn't leave its error behind
  // when a deeper provider succeeded.
  const filtered = anyOk ? combined.filter((d) => d.code !== "NO_PROBE_RESULT") : combined;
  const seen = new Set<string>();
  const out: ImportDiagnostic[] = [];
  for (const diagnostic of filtered) {
    const key = `${diagnostic.code}|${diagnostic.message}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(diagnostic);
  }
  return out;
}

/**
 * Merge a deeper probe over an earlier one. `secondary` is treated as the
 * deeper/more authoritative result when it has streams or a known container.
 */
export function mergeProbeResults(primary: MediaProbeResult, secondary: MediaProbeResult): MediaProbeResult {
  const secondaryUpgrades =
    hasStreams(secondary) || (hasNonUnknownContainer(secondary) && !hasNonUnknownContainer(primary));

  return {
    version: MEDIA_PROBE_RESULT_VERSION,
    source: secondaryUpgrades ? secondary.source : primary.source,
    container: secondaryUpgrades && hasNonUnknownContainer(secondary) ? secondary.container : primary.container,
    containerName: secondaryUpgrades ? (secondary.containerName ?? primary.containerName) : primary.containerName,
    streams: (hasStreams(secondary) ? secondary.streams : primary.streams) as readonly MediaStreamInfo[],
    durationMs: mergeValue(primary.durationMs, secondary.durationMs) ?? unknownValue(0, secondary.source),
    frameRate: mergeValue(primary.frameRate, secondary.frameRate),
    vfr: mergeValue(primary.vfr, secondary.vfr),
    rotation: mergeValue(primary.rotation, secondary.rotation),
    color: (secondary.color ?? primary.color) as MediaColorInfo | undefined,
    creationTime: mergeValue(primary.creationTime, secondary.creationTime),
    timecode: mergeValue(primary.timecode, secondary.timecode),
    bitrate: mergeValue(primary.bitrate, secondary.bitrate),
    fileSize: secondary.fileSize ?? primary.fileSize,
    diagnostics: mergeDiagnostics(primary.diagnostics, secondary.diagnostics),
  };
}

export interface ProbeOptions {
  /** Only run fast (metadata) providers; skip the deep MediaInfo probe. */
  fastOnly?: boolean;
}

export class ProbeManager {
  private providers: MediaProbeProvider[];

  constructor(providers: readonly MediaProbeProvider[]) {
    this.providers = [...providers].sort((a, b) => a.priority - b.priority);
  }

  add(provider: MediaProbeProvider): void {
    this.providers.push(provider);
    this.providers.sort((a, b) => a.priority - b.priority);
  }

  async probe(file: File, options: ProbeOptions = {}): Promise<MediaProbeResult> {
    let result: MediaProbeResult | null = null;

    for (const provider of this.providers) {
      if (options.fastOnly && provider.priority >= FAST_PROBE_MAX_PRIORITY) break;
      if (!provider.supports(file)) continue;
      try {
        const current = await provider.probe(file);
        if (!current) continue;
        result = result ? mergeProbeResults(result, current) : current;
      } catch {
        // Provider contract says never throw; stay defensive.
      }
    }

    if (result) return result;

    return {
      version: MEDIA_PROBE_RESULT_VERSION,
      source: "browser",
      container: "unknown",
      streams: [],
      durationMs: unknownValue(0, "browser"),
      diagnostics: [
        {
          code: "NO_PROBE_RESULT",
          severity: "error",
          message: "No probe provider could read this file.",
          suggestion: "The file may be in an unknown or proprietary format.",
        },
      ],
    };
  }
}

/** Default provider set: browser fast-path → MediaInfo deep probe → native. */
export const probeManager = new ProbeManager([browserProbeProvider, mediaInfoProbeProvider, nativeProbeProvider]);
