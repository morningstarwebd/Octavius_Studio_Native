/**
 * media/probe/media-info-probe.ts
 *
 * Deep probe backed by MediaInfo.js (MediaInfoLib compiled to WASM). Runs after
 * the browser fast-path and upgrades the result with authoritative codec
 * identity, rotation, VFR, HDR and multi-stream metadata.
 *
 * The 2.5 MB WASM module is lazy: it is only fetched/instantiated on the first
 * deep probe, and all analyses share one serialized instance (MediaInfoLib is
 * single-threaded and refuses concurrent analyzeData calls). The module is
 * served as a static asset from /mediainfo/MediaInfoModule.wasm (copied from
 * node_modules) and located via `locateFile`.
 */

import type { MediaInfo as MediaInfoInstance, MediaInfoResult } from "mediainfo.js";
import type { MediaProbeResult } from "../types";
import type { MediaProbeProvider } from "./probe-provider";
import { mapMediaInfoResult } from "./media-info-mapper";

const SOURCE = "mediainfo" as const;
const CHUNK_SIZE = 256 * 1024;

const WASM_URL = "/mediainfo/MediaInfoModule.wasm";

let instancePromise: Promise<MediaInfoInstance> | null = null;
let analysisQueue: Promise<unknown> = Promise.resolve();

function getMediaInfoInstance(): Promise<MediaInfoInstance> {
  if (!instancePromise) {
    instancePromise = import("mediainfo.js")
      .then((mod) =>
        mod.default({
          format: "object",
          chunkSize: CHUNK_SIZE,
          locateFile: (path) => WASM_URL,
        }),
      )
      .then((instance) => instance)
      .catch((error) => {
        instancePromise = null;
        throw error;
      });
  }
  return instancePromise;
}

/** Serialize analyses on the shared instance — never two in flight. */
function enqueue<T>(work: () => Promise<T>): Promise<T> {
  const run = analysisQueue.then(work, work);
  analysisQueue = run.catch(() => undefined);
  return run;
}

function readChunk(file: File) {
  return async (size: number, offset: number): Promise<Uint8Array> => {
    const buffer = await file.slice(offset, offset + size).arrayBuffer();
    return new Uint8Array(buffer);
  };
}

function failureResult(file: File, error: unknown): MediaProbeResult {
  return {
    version: 1,
    source: SOURCE,
    container: "unknown",
    streams: [],
    durationMs: { value: 0, source: SOURCE, confidence: "unknown" },
    fileSize: file.size,
    diagnostics: [
      {
        code: "NO_PROBE_RESULT",
        severity: "error",
        message: `Deep probe failed: ${error instanceof Error ? error.message : String(error)}`,
        suggestion: "The file may be in an unknown or proprietary format.",
      },
    ],
  };
}

export class MediaInfoProbeProvider implements MediaProbeProvider {
  readonly name = "mediainfo";
  readonly priority = 20;

  supports(file: File): boolean {
    if (typeof file === "undefined") return false;
    if (file.size === 0) return false;
    return true;
  }

  async probe(file: File): Promise<MediaProbeResult> {
    try {
      const mediaInfo = await getMediaInfoInstance();
      const raw = await enqueue(() => mediaInfo.analyzeData(file.size, readChunk(file)));
      if (!raw || !raw.media || raw.media.track.length === 0) {
        return failureResult(file, new Error("No tracks reported"));
      }
      return mapMediaInfoResult(raw as MediaInfoResult, { fileSize: file.size });
    } catch (error) {
      return failureResult(file, error);
    }
  }
}

export const mediaInfoProbeProvider = new MediaInfoProbeProvider();
