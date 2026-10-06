/**
 * media/capabilities/strategy.ts
 *
 * Decides WHICH decode path to use from facts (MediaCapabilities) plus
 * runtime context. Purely stateless — the strategy is NEVER persisted. When
 * capabilities change (e.g. the native runtime launches), consumers recompute
 * the strategy from stored facts without re-importing.
 */

import type {
  DecodeStrategy,
  ImportAction,
  ImportDiagnostic,
  MediaCapabilities,
  MediaCodecId,
  MediaContainerId,
  ImportPlan,
} from "../types";

export interface StrategyContext {
  /** Native export/decoding runtime reachable and capable. */
  nativeRuntimeAvailable: boolean;
  /** FFmpeg (wasm) processing available for transcoding. */
  ffmpegAvailable: boolean;
  preference?: "auto" | "browser" | "native";
}

export function resolveDecodeStrategy(
  capabilities: MediaCapabilities,
  context: StrategyContext,
): DecodeStrategy {
  if (context.preference === "native" && capabilities.nativeDecodable && context.nativeRuntimeAvailable) {
    return "native";
  }
  if (capabilities.browserDecodable) return "browser";
  if (capabilities.nativeDecodable && context.nativeRuntimeAvailable) return "native";
  if (capabilities.ffmpegDecodable && context.ffmpegAvailable) return "transcode";
  // Genuinely nothing available. Returning "unsupported" here is what makes
  // `resolveImportPlan` reject with an actionable diagnostic, and that
  // diagnostic is the point: it tells the user to start the native runtime
  // rather than letting a decode fail later with nothing to act on.
  //
  // Note what is deliberately NOT done here: guessing "native" or "transcode"
  // when `context` says the runtime is absent. The desktop app always has the
  // runtime, so a format reaching this point belongs to a browser-only build,
  // and a clear message beats a decode that cannot work. The way every media
  // format reaches the native decoder in the desktop app is that
  // `CapabilityRegistry.get` reports it natively decodable — see
  // `capability-registry.ts`.
  return "unsupported";
}

export interface UnsupportedContext {
  container: MediaContainerId;
  videoCodec?: MediaCodecId;
}

/**
 * Build actionable diagnostics for a non-browser-decodable asset. The
 * pipeline routes these to the UI verbatim.
 */
export function buildUnsupportedDiagnostics(
  capabilities: MediaCapabilities,
  input: UnsupportedContext,
): ImportDiagnostic[] {
  const diagnostics: ImportDiagnostic[] = [];

  if (capabilities.nativeDecodable) {
    diagnostics.push({
      code: "NATIVE_NOT_AVAILABLE",
      severity: "error",
      message: "This format requires the native decoder, which is not connected.",
      suggestion: "Start the Octavius runtime to import ProRes, DNxHR, MXF, HEVC and cinema formats.",
      container: input.container,
      codec: input.videoCodec,
    });
  } else if (capabilities.ffmpegDecodable) {
    diagnostics.push({
      code: "TRANSCODE_NOT_AVAILABLE",
      severity: "error",
      message: "This media needs transcoding before it can be edited in the browser.",
      suggestion: "Transcode to H.264 MP4 for editing. Automatic transcoding is planned.",
      container: input.container,
      codec: input.videoCodec,
    });
  } else {
    diagnostics.push({
      code: "UNSUPPORTED_CODEC",
      severity: "error",
      message: "This container/codec combination is not supported by the editor.",
      suggestion: "Export the source as H.264 MP4 or ProRes MOV before importing.",
      container: input.container,
      codec: input.videoCodec,
    });
  }

  return diagnostics;
}

export function resolveImportPlan(
  capabilities: MediaCapabilities,
  context: StrategyContext,
  input: UnsupportedContext,
): ImportPlan {
  const strategy = resolveDecodeStrategy(capabilities, context);

  let action: ImportAction = "accept";
  let diagnostics: ImportDiagnostic[] = [];

  if (strategy === "browser" || strategy === "native") {
    action = "accept";
  } else {
    action = "reject";
    diagnostics = buildUnsupportedDiagnostics(capabilities, input);
  }

  return { action, strategy, capabilities, diagnostics };
}
