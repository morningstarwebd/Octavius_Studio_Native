// Main-thread clip frame provider (Phase 1 acquisition). Seeks a hidden <video> to the requested
// frame and produces an analysis-resolution ImageBitmap for transfer to the worker. Phase 2 will
// replace this with an in-worker WebCodecs VideoDecoder — the engine contract stays identical.

function roundEven(n: number): number {
  return Math.max(2, Math.round(n / 2) * 2);
}

export class ClipFrameProvider {
  private video: HTMLVideoElement | null = null;
  readonly analysisWidth: number;
  readonly analysisHeight: number;

  constructor(
    private src: string,
    sourceWidth: number,
    sourceHeight: number,
    maxAnalysisWidth = 1280,
    private inPointSec = 0,
  ) {
    const scale = Math.min(1, maxAnalysisWidth / sourceWidth);
    this.analysisWidth = roundEven(sourceWidth * scale);
    this.analysisHeight = roundEven(sourceHeight * scale);
  }

  private ensureVideo(): Promise<HTMLVideoElement> {
    if (this.video) return Promise.resolve(this.video);
    return new Promise((resolve, reject) => {
      const v = document.createElement("video");
      v.muted = true;
      v.playsInline = true;
      v.preload = "auto";
      v.crossOrigin = "anonymous";
      v.src = this.src;
      v.onloadedmetadata = () => resolve(v);
      v.onerror = () => reject(new Error("Failed to load video metadata"));
      this.video = v;
    });
  }

  /** Seek to the given frame (indexed by fps, relative to this clip's in-point) and return an analysis-resolution ImageBitmap. */
  async getFrame(frameIndex: number, fps: number): Promise<ImageBitmap> {
    const v = await this.ensureVideo();
    const ts = Math.max(0, this.inPointSec + frameIndex / Math.max(1e-3, fps));
    await this.seekTo(v, ts);
    return createImageBitmap(v, {
      resizeWidth: this.analysisWidth,
      resizeHeight: this.analysisHeight,
      resizeQuality: "medium",
    });
  }

  private seekTo(v: HTMLVideoElement, ts: number): Promise<void> {
    return new Promise((resolve, reject) => {
      const onSeeked = () => {
        cleanup();
        resolve();
      };
      const onError = () => {
        cleanup();
        reject(new Error("Video seek failed"));
      };
      const cleanup = () => {
        v.removeEventListener("seeked", onSeeked);
        v.removeEventListener("error", onError);
      };
      v.addEventListener("seeked", onSeeked);
      v.addEventListener("error", onError);
      if (Math.abs(v.currentTime - ts) < 1e-3) {
        // already there — still dispatch via microtask
        requestAnimationFrame(() => onSeeked());
      } else {
        v.currentTime = ts;
      }
    });
  }

  dispose(): void {
    if (this.video) {
      this.video.pause();
      this.video.removeAttribute("src");
      this.video.load();
      this.video = null;
    }
  }
}
