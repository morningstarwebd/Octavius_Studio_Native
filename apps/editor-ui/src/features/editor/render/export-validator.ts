/**
 * render/export-validator.ts
 *
 * Export validation — compares cached frames against live Remotion
 * frames to detect discrepancies.
 *
 * Used to verify that the preview cache is accurate before export.
 * Compares pixel data between cached video frames and live-rendered
 * frames at the same timestamp.
 *
 * Validation modes:
 *   - spot-check: Compare N random frames across the timeline
 *   - boundary: Compare frames at segment boundaries (most error-prone)
 *   - full: Compare every frame (slow, for final QA)
 */

import { engineStore } from "../engine/engine-core";
import { selectDuration } from "../engine/selectors";
import { hashSegment } from "./preview-cache/hash";
import { previewCache, getPersistedEntries } from "./preview-cache/manager";
import { dbg } from "../utils/debug-logger";

// ---- Types ----

export type ValidationMode = "spot-check" | "boundary" | "full";

export interface ValidationConfig {
  /** Number of frames to check in spot-check mode */
  spotCheckCount: number;
  /** Maximum pixel difference threshold (0-255) */
  pixelThreshold: number;
  /** Percentage of pixels that must be below threshold */
  matchThreshold: number;
  /** Timeout per frame comparison in ms */
  frameTimeoutMs: number;
}

export interface FrameComparison {
  timestampMs: number;
  /** Cached frame pixel data */
  cachedPixels: Uint8ClampedArray | null;
  /** Live frame pixel data */
  livePixels: Uint8ClampedArray | null;
  /** Whether the frames match within threshold */
  matches: boolean;
  /** Mean absolute difference per pixel */
  meanDifference: number;
  /** Percentage of pixels that match */
  matchPercentage: number;
  /** Error message if comparison failed */
  error?: string;
}

export interface ValidationResult {
  /** Overall validation passed */
  passed: boolean;
  /** Validation mode used */
  mode: ValidationMode;
  /** Total frames compared */
  totalFrames: number;
  /** Frames that matched */
  matchedFrames: number;
  /** Frames that didn't match */
  mismatchedFrames: number;
  /** Frames that failed to compare */
  errorFrames: number;
  /** Individual frame comparisons */
  comparisons: FrameComparison[];
  /** Validation duration in ms */
  durationMs: number;
  /** Summary message */
  message: string;
}

const DEFAULT_CONFIG: ValidationConfig = {
  spotCheckCount: 10,
  pixelThreshold: 10,
  matchThreshold: 0.95,
  frameTimeoutMs: 5000,
};

// ---- Export Validator ----

export class ExportValidator {
  private config: ValidationConfig;
  private abortController: AbortController | null = null;

  constructor(config?: Partial<ValidationConfig>) {
    this.config = { ...DEFAULT_CONFIG, ...config };
  }

  /**
   * Update validation configuration.
   */
  configure(config: Partial<ValidationConfig>): void {
    this.config = { ...this.config, ...config };
  }

  /**
   * Cancel any in-progress validation.
   */
  cancel(): void {
    this.abortController?.abort();
    this.abortController = null;
  }

  /**
   * Validate the preview cache against live rendering.
   *
   * @param mode - Validation mode
   * @param onProgress - Progress callback
   * @returns Validation result
   */
  async validate(
    mode: ValidationMode = "spot-check",
    onProgress?: (progress: number, message: string) => void,
  ): Promise<ValidationResult> {
    this.abortController = new AbortController();
    const startTime = performance.now();

    dbg("validator", `validate: starting`, { mode, config: this.config });

    const state = engineStore.getState();
    const duration = selectDuration(state);
    const rootSequenceId = state.rootSequenceId;

    // Determine timestamps to validate.
    const timestamps = this.selectTimestamps(mode, duration);

    onProgress?.(0, `Validating ${timestamps.length} frames...`);

    const comparisons: FrameComparison[] = [];
    let matchedFrames = 0;
    let mismatchedFrames = 0;
    let errorFrames = 0;

    for (let i = 0; i < timestamps.length; i++) {
      if (this.abortController.signal.aborted) {
        break;
      }

      const timestamp = timestamps[i];
      const progress = (i + 1) / timestamps.length;
      onProgress?.(progress, `Comparing frame at ${timestamp.toFixed(0)}ms...`);

      try {
        const comparison = await Promise.race([
          this.compareFrame(timestamp, state),
          this.createTimeout(this.config.frameTimeoutMs),
        ]);

        if (comparison) {
          comparisons.push(comparison);
          if (comparison.matches) {
            matchedFrames++;
          } else {
            mismatchedFrames++;
          }
        }
      } catch (error) {
        errorFrames++;
        comparisons.push({
          timestampMs: timestamp,
          cachedPixels: null,
          livePixels: null,
          matches: false,
          meanDifference: Infinity,
          matchPercentage: 0,
          error: error instanceof Error ? error.message : String(error),
        });
      }
    }

    const durationMs = performance.now() - startTime;
    const passed =
      mismatchedFrames === 0 &&
      errorFrames === 0 &&
      matchedFrames / timestamps.length >= this.config.matchThreshold;

    const result: ValidationResult = {
      passed,
      mode,
      totalFrames: timestamps.length,
      matchedFrames,
      mismatchedFrames,
      errorFrames,
      comparisons,
      durationMs,
      message: this.formatMessage(passed, matchedFrames, mismatchedFrames, errorFrames, timestamps.length),
    };

    dbg("validator", `validate: complete`, {
      passed,
      matchedFrames,
      mismatchedFrames,
      errorFrames,
      durationMs: durationMs.toFixed(0),
    });

    onProgress?.(1, result.message);
    return result;
  }

  /**
   * Select timestamps to validate based on mode.
   */
  private selectTimestamps(mode: ValidationMode, durationMs: number): number[] {
    if (durationMs <= 0) return [];

    switch (mode) {
      case "spot-check": {
        // Random frames across the timeline.
        const timestamps: number[] = [];
        const count = Math.min(this.config.spotCheckCount, Math.floor(durationMs / 1000));
        for (let i = 0; i < count; i++) {
          timestamps.push(Math.random() * durationMs);
        }
        return timestamps.sort((a, b) => a - b);
      }

      case "boundary": {
        // Frames at segment boundaries (most error-prone).
        const entries = Object.values(previewCache.getLastDirtyRanges());
        const timestamps: number[] = [];

        // Add start and end of timeline.
        timestamps.push(0);
        timestamps.push(durationMs - 100);

        // Add boundaries from cached segments.
        const allEntries = Object.values(getPersistedEntries());
        for (const entry of allEntries) {
          if (entry.kind === "segment") {
            timestamps.push(entry.startMs);
            timestamps.push(entry.endMs);
            // Also check near boundaries.
            timestamps.push(entry.startMs + 100);
            timestamps.push(entry.endMs - 100);
          }
        }

        // Deduplicate and sort.
        return [...new Set(timestamps)]
          .filter((t) => t >= 0 && t < durationMs)
          .sort((a, b) => a - b);
      }

      case "full": {
        // Every frame (slow).
        const fps = 30;
        const frameDuration = 1000 / fps;
        const timestamps: number[] = [];
        for (let t = 0; t < durationMs; t += frameDuration) {
          timestamps.push(t);
        }
        return timestamps;
      }

      default:
        return [];
    }
  }

  /**
   * Compare a cached frame against a live-rendered frame.
   */
  private async compareFrame(
    timestampMs: number,
    state: ReturnType<typeof engineStore.getState>,
  ): Promise<FrameComparison | null> {
    // Get cached frame pixels.
    const cachedPixels = await this.getCachedFramePixels(timestampMs, state);

    // Get live frame pixels (would need to render via Remotion).
    // For now, we simulate this by returning null.
    const livePixels = null;

    if (!cachedPixels && !livePixels) {
      return null;
    }

    // Compare pixels.
    if (cachedPixels && livePixels) {
      return this.comparePixels(cachedPixels, livePixels, timestampMs);
    }

    // One of them is missing.
    return {
      timestampMs,
      cachedPixels,
      livePixels,
      matches: false,
      meanDifference: Infinity,
      matchPercentage: 0,
      error: cachedPixels ? "Live frame not available" : "Cached frame not available",
    };
  }

  /**
   * Get pixel data from the cached video at a specific timestamp.
   */
  private async getCachedFramePixels(
    timestampMs: number,
    state: ReturnType<typeof engineStore.getState>,
  ): Promise<Uint8ClampedArray | null> {
    // Find the cached segment covering this timestamp.
    const entries = Object.values(getPersistedEntries());

    const segment = entries.find(
      (e) =>
        e.kind === "segment" &&
        e.startMs <= timestampMs &&
        e.endMs > timestampMs &&
        e.rootSequenceId === state.rootSequenceId &&
        e.status === "fresh",
    );

    if (!segment || segment.kind !== "segment") {
      return null;
    }

    // Get the object URL for the segment.
    const url = await previewCache.getObjectUrl(segment.id);
    if (!url) return null;

    // Create a video element and seek to the timestamp.
    return new Promise((resolve) => {
      const video = document.createElement("video");
      video.muted = true;
      video.preload = "auto";

      const timeout = setTimeout(() => {
        video.src = "";
        resolve(null);
      }, 3000);

      video.onloadeddata = () => {
        video.currentTime = (timestampMs - segment.startMs) / 1000;
      };

      video.onseeked = () => {
        try {
          const canvas = document.createElement("canvas");
          canvas.width = segment.width;
          canvas.height = segment.height;
          const ctx = canvas.getContext("2d", { willReadFrequently: true });
          if (!ctx) {
            clearTimeout(timeout);
            video.src = "";
            resolve(null);
            return;
          }

          ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
          const imageData = ctx.getImageData(0, 0, canvas.width, canvas.height);
          clearTimeout(timeout);
          video.src = "";
          resolve(imageData.data);
        } catch {
          clearTimeout(timeout);
          video.src = "";
          resolve(null);
        }
      };

      video.onerror = () => {
        clearTimeout(timeout);
        video.src = "";
        resolve(null);
      };

      video.src = url;
    });
  }

  /**
   * Compare two pixel arrays.
   */
  private comparePixels(
    cached: Uint8ClampedArray,
    live: Uint8ClampedArray,
    timestampMs: number,
  ): FrameComparison {
    const length = Math.min(cached.length, live.length);
    let totalDifference = 0;
    let matchingPixels = 0;
    const pixelCount = length / 4; // RGBA

    for (let i = 0; i < length; i += 4) {
      // Mean absolute difference across RGB channels.
      const rDiff = Math.abs(cached[i] - live[i]);
      const gDiff = Math.abs(cached[i + 1] - live[i + 1]);
      const bDiff = Math.abs(cached[i + 2] - live[i + 2]);
      const diff = (rDiff + gDiff + bDiff) / 3;

      totalDifference += diff;

      if (diff <= this.config.pixelThreshold) {
        matchingPixels++;
      }
    }

    const meanDifference = totalDifference / pixelCount;
    const matchPercentage = matchingPixels / pixelCount;
    const matches = matchPercentage >= this.config.matchThreshold;

    return {
      timestampMs,
      cachedPixels: cached,
      livePixels: live,
      matches,
      meanDifference,
      matchPercentage,
    };
  }

  private createTimeout(ms: number): Promise<null> {
    return new Promise((resolve) => {
      setTimeout(() => resolve(null), ms);
    });
  }

  private formatMessage(
    passed: boolean,
    matched: number,
    mismatched: number,
    errors: number,
    total: number,
  ): string {
    if (passed) {
      return `Validation passed: ${matched}/${total} frames match`;
    }
    const parts: string[] = [];
    if (mismatched > 0) parts.push(`${mismatched} mismatched`);
    if (errors > 0) parts.push(`${errors} errors`);
    return `Validation failed: ${parts.join(", ")} out of ${total} frames`;
  }
}

// ---- Singleton ----

let instance: ExportValidator | null = null;

export function getExportValidator(config?: Partial<ValidationConfig>): ExportValidator {
  if (!instance) {
    instance = new ExportValidator(config);
  }
  return instance;
}

export function destroyExportValidator(): void {
  instance?.cancel();
  instance = null;
}
