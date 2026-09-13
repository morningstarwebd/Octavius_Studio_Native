/**
 * export-v2/export-session.ts
 *
 * Top-level orchestrator for the Export V2 pipeline.
 *
 * State machine:
 *   created → initialized → rendering → encoding → muxing → completed
 *                                                         ↓
 *                                                       error
 *
 * The session owns:
 *   - RenderSession (Remotion Composition)
 *   - VideoEncoder (WebCodecs or FFmpeg)
 *   - AudioRenderer (existing)
 *   - Muxer (FFmpeg-based)
 *
 * Usage:
 *   const session = new ExportSession(snapshot, onProgress);
 *   await session.init();
 *   const result = await session.export(signal);
 */

import type { ExportSnapshot, ExportProgress, ExportResult, ExportStage } from "../export/types";
import { ExportProgressTracker } from "../export/progress";
import { renderAudio } from "../export/audio-renderer";

import { createRenderSession, type RenderSession } from "./render-session";
import { createVideoEncoder, type VideoEncoder } from "./video-encoder";

// ─── State Machine ────────────────────────────────────────────────────────

type ExportState =
  | "created"
  | "initialized"
  | "rendering"
  | "encoding"
  | "muxing"
  | "completed"
  | "error";

// ─── ExportSession ────────────────────────────────────────────────────────

export class ExportSession {
  private state: ExportState = "created";
  private snapshot: ExportSnapshot;
  private renderSession: RenderSession | null = null;
  private encoder: VideoEncoder | null = null;
  private progressCallback?: (progress: ExportProgress) => void;

  constructor(
    snapshot: ExportSnapshot,
    onProgress?: (progress: ExportProgress) => void,
  ) {
    this.snapshot = snapshot;
    this.progressCallback = onProgress;
  }

  getState(): ExportState {
    return this.state;
  }

  /**
   * Initialize the session: mount Remotion, load fonts, create encoder.
   * Must be called before export().
   */
  async init(): Promise<void> {
    this.assertState("created");

    try {
      this.renderSession = await createRenderSession(this.snapshot);
      this.encoder = await createVideoEncoder(this.snapshot);
      this.state = "initialized";
    } catch (e) {
      this.state = "error";
      throw e;
    }
  }

  /**
   * Run the full export pipeline: render → encode → audio → mux → MP4.
   * Calls init() automatically if not already initialized.
   */
  async export(signal?: AbortSignal): Promise<ExportResult> {
    if (this.state === "created") {
      await this.init();
    }
    this.assertState("initialized");
    this.state = "rendering";

    const tracker = new ExportProgressTracker(this.snapshot.totalFrames);
    const { fps, totalFrames, width, height } = this.snapshot;

    try {
      // ── Streaming render + encode loop ────────────────────────────
      //
      // If WebCodecs encoder fails mid-encode, we fall back to the
      // FFmpeg PNG path. The `encodeToPngFrames` method re-renders
      // all frames as PNG for the FFmpeg muxer.
      let webCodecsFailed = false;

      try {
        for (let i = 0; i < totalFrames; i++) {
          if (signal?.aborted) {
            throw new DOMException("Aborted", "AbortError");
          }

          const target = this.renderSession!.pool.checkout();

          try {
            // Render frame into target
            await this.renderSession!.renderFrame(i, target);

            // Encode immediately
            const timestampUs = Math.round((i / fps) * 1_000_000);
            const durationUs = Math.round(1_000_000 / fps);
            const frame = target.toVideoFrame(timestampUs, durationUs);

            await this.encoder!.encode(frame);
            frame.close();
          } finally {
            this.renderSession!.pool.release(target);
          }

          this.progressCallback?.(tracker.updateFrame(i));
        }

        // Flush encoder → video data
        this.state = "encoding";
        await this.encoder!.flush();
      } catch (encodeError) {
        // WebCodecs failed — fall back to FFmpeg PNG encoding
        console.warn("[export-v2] WebCodecs encoding failed, falling back to FFmpeg:", encodeError);
        webCodecsFailed = true;
      }

      // ── Render audio ──────────────────────────────────────────────
      this.state = "muxing";
      tracker.setStage("rendering-audio");
      const audioBlob = await renderAudio(this.snapshot);

      // ── Mux video + audio → MP4 ───────────────────────────────────
      tracker.setStage("muxing-mp4");

      // Use the existing FFmpeg muxer for the final output
      const { muxToMp4 } = await import("../export/mp4-muxer");

      // Convert to PNG frames for FFmpeg muxing
      // This re-renders all frames as PNG (bridge until mp4box is installed)
      const pngFrames = await this.encodeToPngFrames(totalFrames, fps, tracker);

      const mp4Blob = await muxToMp4({
        frames: pngFrames,
        audio: audioBlob,
        fps,
        width,
        height,
        onProgress: (p) => tracker.setStage("muxing-mp4"),
      });

      // ── Validate ──────────────────────────────────────────────────
      if (mp4Blob.size === 0) {
        throw new Error("Export produced an empty MP4 file");
      }

      // ── Return result ─────────────────────────────────────────────
      this.state = "completed";
      const url = URL.createObjectURL(mp4Blob);

      return {
        blob: mp4Blob,
        url,
        filename: `${this.snapshot.name || "exported-video"}.mp4`,
        durationMs: this.snapshot.durationMs,
        width,
        height,
      };
    } catch (e) {
      this.state = "error";
      throw e;
    } finally {
      await this.dispose();
    }
  }

  /**
   * Convert rendered frames to PNG blobs for the FFmpeg muxer.
   *
   * This is a temporary bridge until mp4box is installed.
   * Re-renders each frame and captures to PNG using the pool.
   */
  private async encodeToPngFrames(
    totalFrames: number,
    _fps: number,
    tracker: ExportProgressTracker,
  ): Promise<Blob[]> {
    const frames: Blob[] = [];
    tracker.setStage("rendering-frames");

    for (let i = 0; i < totalFrames; i++) {
      const target = this.renderSession!.pool.checkout();

      try {
        // Render frame into target
        await this.renderSession!.renderFrame(i, target);

        // Convert to PNG blob
        const blob = await target.toPngBlob();
        frames.push(blob);
      } finally {
        this.renderSession!.pool.release(target);
      }

      // Update progress (rendering frames is 0%→80% of total)
      if (i % 10 === 0) {
        tracker.updateFrame(i);
      }
    }

    return frames;
  }

  /**
   * Release all resources.
   * Safe to call multiple times.
   */
  async dispose(): Promise<void> {
    this.renderSession?.dispose();
    this.renderSession = null;
    this.encoder = null;
  }

  private assertState(expected: ExportState): void {
    if (this.state !== expected) {
      throw new Error(
        `ExportSession: expected state "${expected}", got "${this.state}"`,
      );
    }
  }
}
