/**
 * export-v2/render-target.ts
 *
 * Single-use render target backed by an OffscreenCanvas.
 * Resettable for pool reuse — close() is called only when the pool is destroyed.
 *
 * Usage:
 *   target.captureFrom(container, width, height)  — draw rendered frame
 *   target.toVideoFrame(ts, dur)                  — get VideoFrame for encoder
 *   target.reset()                                — clear for reuse
 *   target.close()                                — permanently destroy
 */

export class RenderTarget {
  private canvas: OffscreenCanvas;
  private ctx: OffscreenCanvasRenderingContext2D;

  constructor(width: number, height: number) {
    this.canvas = new OffscreenCanvas(width, height);
    this.ctx = this.canvas.getContext("2d") as OffscreenCanvasRenderingContext2D;
  }

  /** Draw the rendered content from a DOM container onto this target. */
  captureFrom(
    container: HTMLElement,
    sourceWidth: number,
    sourceHeight: number,
  ): void {
    this.ctx.clearRect(0, 0, sourceWidth, sourceHeight);

    // Prefer <canvas> elements (Remotion GPU pipeline writes here)
    const canvases = container.querySelectorAll("canvas");
    if (canvases.length > 0) {
      for (const c of Array.from(canvases)) {
        try {
          this.ctx.drawImage(c, 0, 0, sourceWidth, sourceHeight);
        } catch {
          // Ignore draw errors (e.g. tainted canvas)
        }
      }
      return;
    }

    // Fall back to <video> elements
    const videos = container.querySelectorAll("video");
    for (const v of Array.from(videos)) {
      try {
        this.ctx.drawImage(v, 0, 0, sourceWidth, sourceHeight);
      } catch {
        // Ignore draw errors
      }
    }
  }

  /** Convert to a VideoFrame for WebCodecs encoding. */
  toVideoFrame(timestampUs: number, durationUs: number): VideoFrame {
    return new VideoFrame(this.canvas, {
      timestamp: timestampUs,
      duration: durationUs,
    });
  }

  /**
   * Convert to a PNG Blob for FFmpeg muxing.
   * Uses ImageBitmap → HTMLCanvasElement → toBlob since OffscreenCanvas
   * doesn't have toBlob in all browsers.
   */
  async toPngBlob(): Promise<Blob> {
    // Create ImageBitmap from OffscreenCanvas
    const bitmap = await createImageBitmap(this.canvas);

    // Draw to a regular canvas (HTMLCanvasElement has toBlob)
    const canvas = document.createElement("canvas");
    canvas.width = this.canvas.width;
    canvas.height = this.canvas.height;
    const ctx = canvas.getContext("2d")!;
    ctx.drawImage(bitmap, 0, 0);
    bitmap.close();

    // Convert to PNG blob
    return new Promise<Blob>((resolve) => {
      canvas.toBlob((b) => resolve(b ?? new Blob()), "image/png");
    });
  }

  /** Clear pixels. Target remains alive for reuse by the pool. */
  reset(): void {
    this.ctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
  }

  /** Permanently destroy. Called only by pool.dispose(). */
  close(): void {
    this.reset();
  }
}
