/**
 * media/probe/native-probe.ts
 *
 * Native runtime probe seam (reserved). The Rust runtime ships a
 * `probe_video` call; when connected it will implement this provider with the
 * deepest, most authoritative results. Until then `supports()` returns false
 * so the manager skips it entirely — strategy.ts already surfaces
 * NATIVE_NOT_AVAILABLE when a file needs the native decoder.
 */

import type { MediaProbeResult } from "../types";
import type { MediaProbeProvider } from "./probe-provider";

const SOURCE = "native" as const;

export class NativeProbeProvider implements MediaProbeProvider {
  readonly name = "native";
  readonly priority = 30;

  supports(file: File): boolean {
    // The native runtime is not connected in this session.
    return false;
  }

  async probe(file: File): Promise<MediaProbeResult> {
    return {
      version: 1,
      source: SOURCE,
      container: "unknown",
      streams: [],
      durationMs: { value: 0, source: SOURCE, confidence: "unknown" },
      fileSize: file.size,
      diagnostics: [
        {
          code: "NATIVE_NOT_AVAILABLE",
          severity: "error",
          message: "The native probe is not available in this session.",
          suggestion: "Start the Octavius runtime to probe ProRes, DNxHR, MXF, HEVC and cinema formats.",
        },
      ],
    };
  }
}

export const nativeProbeProvider = new NativeProbeProvider();
