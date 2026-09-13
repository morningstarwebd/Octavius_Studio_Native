/**
 * render/shared/asset-provider.ts — Asset loading abstraction
 *
 * Renderer never loads media directly. AssetProvider handles all I/O.
 * ExportAssetProvider implements this for the export pipeline.
 */

import type { AssetProvider, VideoDecoderHandle, AssetRequest } from "./render-context";

// ─── ExportAssetProvider ──────────────────────────────────────────────────

interface CachedVideo {
  readonly src: string;
  readonly video: HTMLVideoElement;
  readonly durationMs: number;
}

interface CachedImage {
  readonly src: string;
  readonly bitmap: ImageBitmap;
}

interface CachedFont {
  readonly family: string;
  readonly face: FontFace;
}

interface CachedAudio {
  readonly src: string;
  readonly buffer: AudioBuffer;
}

export class ExportAssetProvider implements AssetProvider {
  private videoCache = new Map<string, CachedVideo>();
  private imageCache = new Map<string, CachedImage>();
  private fontCache = new Map<string, CachedFont>();
  private audioCache = new Map<string, CachedAudio>();
  private audioContext: OfflineAudioContext | null = null;

  async getVideoDecoder(src: string): Promise<VideoDecoderHandle | null> {
    const cached = this.videoCache.get(src);
    if (cached) {
      return {
        src: cached.src,
        durationMs: cached.durationMs,
        seek: async (timeMs: number) => {
          const timeSec = timeMs / 1000;
          if (Math.abs(cached.video.currentTime - timeSec) < 0.01) {
            return cached.video;
          }
          return new Promise((resolve) => {
            const onSeeked = () => {
              cached.video.removeEventListener("seeked", onSeeked);
              resolve(cached.video);
            };
            cached.video.addEventListener("seeked", onSeeked);
            cached.video.currentTime = timeSec;
          });
        },
        dispose: () => {
          cached.video.src = "";
        },
      };
    }

    try {
      const video = document.createElement("video");
      video.src = src;
      video.muted = true;
      if (!src.startsWith("blob:")) {
        video.crossOrigin = "anonymous";
      }
      video.preload = "auto";

      await new Promise<void>((resolve, reject) => {
        video.onloadeddata = () => resolve();
        video.onerror = () => reject(new Error(`Failed to load video: ${src}`));
      });

      const durationMs = video.duration * 1000;
      this.videoCache.set(src, { src, video, durationMs });

      return {
        src,
        durationMs,
        seek: async (timeMs: number) => {
          const timeSec = timeMs / 1000;
          if (Math.abs(video.currentTime - timeSec) < 0.01) {
            return video;
          }
          return new Promise((resolve) => {
            const onSeeked = () => {
              video.removeEventListener("seeked", onSeeked);
              resolve(video);
            };
            video.addEventListener("seeked", onSeeked);
            video.currentTime = timeSec;
          });
        },
        dispose: () => {
          video.src = "";
        },
      };
    } catch {
      return null;
    }
  }

  async getImageBitmap(src: string): Promise<ImageBitmap | null> {
    const cached = this.imageCache.get(src);
    if (cached) return cached.bitmap;

    try {
      const response = await fetch(src);
      if (!response.ok) return null;
      const blob = await response.blob();
      const bitmap = await createImageBitmap(blob);
      this.imageCache.set(src, { src, bitmap });
      return bitmap;
    } catch {
      return null;
    }
  }

  async getFont(family: string, url?: string): Promise<FontFace | null> {
    const cached = this.fontCache.get(family);
    if (cached) return cached.face;

    if (!url) return null;

    try {
      const response = await fetch(url);
      if (!response.ok) return null;
      const buffer = await response.arrayBuffer();
      const face = new FontFace(family, buffer);
      await face.load();
      (document.fonts as unknown as { add(face: FontFace): void }).add(face);
      this.fontCache.set(family, { family, face });
      return face;
    } catch {
      return null;
    }
  }

  async getAudioBuffer(src: string): Promise<AudioBuffer | null> {
    const cached = this.audioCache.get(src);
    if (cached) return cached.buffer;

    try {
      const response = await fetch(src);
      if (!response.ok) return null;
      const arrayBuffer = await response.arrayBuffer();

      if (!this.audioContext) {
        this.audioContext = new OfflineAudioContext(2, 1, 48000);
      }
      const audioBuffer = await this.audioContext.decodeAudioData(arrayBuffer);
      this.audioCache.set(src, { src, buffer: audioBuffer });
      return audioBuffer;
    } catch {
      return null;
    }
  }

  async preload(requests: readonly AssetRequest[]): Promise<void> {
    const promises = requests.map(async (req) => {
      switch (req.type) {
        case "video":
          return this.getVideoDecoder(req.src);
        case "image":
          return this.getImageBitmap(req.src);
        case "font":
          return this.getFont(req.src, req.url);
        case "audio":
          return this.getAudioBuffer(req.src);
      }
    });
    await Promise.allSettled(promises);
  }

  dispose(): void {
    for (const cached of Array.from(this.videoCache.values())) {
      cached.video.src = "";
    }
    this.videoCache.clear();
    this.imageCache.clear();
    this.fontCache.clear();
    this.audioCache.clear();
    this.audioContext = null;
  }
}
