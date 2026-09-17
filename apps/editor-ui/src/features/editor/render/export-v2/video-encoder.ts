/**
 * export-v2/video-encoder.ts
 *
 * Pluggable video encoder with WebCodecs primary and FFmpeg fallback.
 *
 * WebCodecs path:
 *   VideoFrame → VideoEncoder → H.264 Annex B chunks → MP4Box mux
 *
 * FFmpeg fallback path:
 *   VideoFrame → PNG blobs → FFmpeg.wasm (libx264 + AAC) → MP4
 *
 * The encoder produces EncodedVideoChunk[] (WebCodecs) or Blob[] (FFmpeg).
 * The muxer handles the final container format.
 */

import type { ExportSnapshot } from "../export/types";

// ─── Types ────────────────────────────────────────────────────────────────

export interface VideoEncoder {
  encode(frame: VideoFrame): Promise<void>;
  flush(): Promise<EncodedVideoChunk[]>;
  getFallbackFrames?(): Blob[]; // Only for FFmpeg fallback
  /** Check if encoder is still usable (not closed/errored). */
  isUsable?(): boolean;
}

export interface EncoderOptions {
  width: number;
  height: number;
  fps: number;
  bitrate?: number;
}

// ─── Factory ──────────────────────────────────────────────────────────────

export async function createVideoEncoder(
  snapshot: ExportSnapshot,
): Promise<VideoEncoder> {
  if (isWebCodecsSupported()) {
    try {
      const encoder = new WebCodecsVideoEncoder({
        width: snapshot.width,
        height: snapshot.height,
        fps: snapshot.fps,
      });
      await encoder.init();
      return encoder;
    } catch (e) {
      console.warn("[export-v2] WebCodecs init failed, falling back to FFmpeg:", e);
    }
  }

  console.log("[export-v2] Using FFmpeg fallback encoder");
  return new FfmpegVideoEncoder({
    width: snapshot.width,
    height: snapshot.height,
    fps: snapshot.fps,
  });
}

function isWebCodecsSupported(): boolean {
  return (
    typeof VideoEncoder !== "undefined" &&
    typeof VideoFrame !== "undefined"
  );
}

/**
 * Pick an appropriate AVC codec string based on resolution.
 * Level 5.1 supports up to 8,709,120 pixels (e.g. 4096x2160).
 * Falls back to level 4.0 for smaller resolutions.
 */
function pickAvcCodec(width: number, height: number): string {
  const pixels = width * height;
  if (pixels > 4_147_200) {
    // Level 5.2 — up to 8,709,120 pixels
    return "avc1.640034";
  }
  if (pixels > 2_073_600) {
    // Level 5.1 — up to 4,147,200 pixels (1080p60, 4K30)
    return "avc1.640033";
  }
  if (pixels > 1_036_800) {
    // Level 4.0 — up to 2,073,600 pixels (1080p30, 720p60)
    return "avc1.640028";
  }
  // Level 3.1 — up to 1,036,800 pixels (720p30)
  return "avc1.64001f";
}

// ─── WebCodecs Encoder ────────────────────────────────────────────────────

class WebCodecsVideoEncoder implements VideoEncoder {
  private encoder: any; // VideoEncoder
  private chunks: EncodedVideoChunk[] = [];
  private options: EncoderOptions;
  private flushed = false;
  private closed = false;

  constructor(options: EncoderOptions) {
    this.options = options;
  }

  async init(): Promise<void> {
    this.encoder = new (window as any).VideoEncoder({
      output: (chunk: EncodedVideoChunk) => {
        this.chunks.push(chunk);
      },
      error: (e: DOMException) => {
        console.error("[export-v2] VideoEncoder error:", e);
        this.closed = true;
      },
    });

    const codec = pickAvcCodec(this.options.width, this.options.height);
    console.log(`[export-v2] Configuring WebCodecs with codec: ${codec}, ${this.options.width}x${this.options.height}`);

    this.encoder.configure({
      codec,
      width: this.options.width,
      height: this.options.height,
      bitrate: this.options.bitrate ?? 8_000_000,
      framerate: this.options.fps,
      hardwareAcceleration: "prefer-hardware",
      avc: { format: "annexb" },
    });
  }

  async encode(frame: VideoFrame): Promise<void> {
    if (this.flushed) throw new Error("Encoder already flushed");
    if (this.closed) throw new Error("Encoder is closed");
    this.encoder.encode(frame);
  }

  async flush(): Promise<EncodedVideoChunk[]> {
    if (this.flushed) return this.chunks;
    if (this.closed) return [];
    await this.encoder.flush();
    this.flushed = true;
    return this.chunks;
  }

  isUsable(): boolean {
    return !this.closed && !this.flushed;
  }
}

// ─── FFmpeg Fallback Encoder ──────────────────────────────────────────────

class FfmpegVideoEncoder implements VideoEncoder {
  private frames: Blob[] = [];
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private width: number;
  private height: number;

  constructor(options: EncoderOptions) {
    this.width = options.width;
    this.height = options.height;
    this.canvas = document.createElement("canvas");
    this.canvas.width = options.width;
    this.canvas.height = options.height;
    this.ctx = this.canvas.getContext("2d")!;
  }

  async init(): Promise<void> {
    // No-op — canvas is ready
  }

  async encode(frame: VideoFrame): Promise<void> {
    this.ctx.drawImage(frame, 0, 0, this.width, this.height);
    frame.close();
    const blob = await new Promise<Blob>((resolve) => {
      this.canvas.toBlob(
        (b) => resolve(b ?? new Blob()),
        "image/png",
      );
    });
    this.frames.push(blob);
  }

  async flush(): Promise<EncodedVideoChunk[]> {
    // FFmpeg path doesn't produce EncodedVideoChunks
    return [];
  }

  /** Returns PNG frame blobs for the FFmpeg muxer. */
  getFallbackFrames(): Blob[] {
    return this.frames;
  }
}
