/**
 * render/shared/encoder-interface.ts — Encoder interface
 *
 * Pluggable encoder backends for different output formats.
 * PNG sequence, WebM, GIF, MP4 via FFmpeg.
 */

// ─── EncoderInterface ─────────────────────────────────────────────────────

export interface EncoderInterface {
  readonly name: string;
  initialize(width: number, height: number, fps: number): Promise<void>;
  encodeFrame(canvas: HTMLCanvasElement): Promise<void>;
  finalize(): Promise<Blob>;
}

// ─── PngSequenceEncoder ──────────────────────────────────────────────────

export class PngSequenceEncoder implements EncoderInterface {
  readonly name = "png-sequence";
  private frames: Blob[] = [];

  async initialize(_width: number, _height: number, _fps: number): Promise<void> {
    this.frames = [];
  }

  async encodeFrame(canvas: HTMLCanvasElement): Promise<void> {
    const blob = await new Promise<Blob | null>((resolve) => {
      canvas.toBlob(resolve, "image/png");
    });
    if (blob) {
      this.frames.push(blob);
    }
  }

  async finalize(): Promise<Blob> {
    // Return combined blob of all frames (for future use)
    // Currently, muxer expects individual frames
    return new Blob(this.frames, { type: "application/octet-stream" });
  }

  getFrames(): readonly Blob[] {
    return this.frames;
  }
}
