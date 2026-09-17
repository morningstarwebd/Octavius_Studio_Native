/**
 * media-source.ts
 * ─────────────────────────────────────────────────────────────
 * Media source management for the render pipeline.
 * Handles video, image, audio, and other media types.
 *
 * Phase 3: Integrated proxy support — for preview tiers (proxy/low/medium),
 * the manager loads proxy MP4s from OPFS instead of original files.
 * This enables faster decode and reduced memory usage for long-form content.
 */

import type { MediaSource, RenderSize } from "./render-types";
import { opfsStorage } from "./preview-cache/opfs-storage";
import { getProxyGenerator, isWebCodecsSupported } from "./proxy-generator";
import { getCurrentTier } from "./preview-cache/manager";
import type { PreviewTier } from "./preview-cache/preview-tiers";
import { dbg } from "../utils/debug-logger";

export interface MediaSourceHandle {
  type: "video" | "image" | "audio" | "text" | "adjustment-layer" | "color-matte";
  element: HTMLVideoElement | HTMLImageElement | HTMLCanvasElement | null;
  url: string | null;
  /** Original source URL */
  originalUrl: string | null;
  /** Proxy URL if loaded (null if using original) */
  proxyUrl: string | null;
  /** Whether this source is using a proxy */
  usingProxy: boolean;
  duration: number;
  intrinsicWidth: number;
  intrinsicHeight: number;
  loaded: boolean;
  /** Asset ID for proxy lookup */
  assetId: string | null;
}

export class MediaSourceManager {
  private sources: Map<string, MediaSourceHandle> = new Map();
  private videoElements: Map<string, HTMLVideoElement> = new Map();
  private imageElements: Map<string, HTMLImageElement> = new Map();
  private currentTier: PreviewTier = "medium";

  /**
   * Set the current preview tier. When tier changes, video sources
   * can be reloaded with proxies if needed.
   */
  setTier(tier: PreviewTier): void {
    const prev = this.currentTier;
    this.currentTier = tier;
    if (prev !== tier) {
      dbg("media", `setTier: ${prev} -> ${tier}`);
    }
  }

  /**
   * Get the current preview tier.
   */
  getTier(): PreviewTier {
    return this.currentTier;
  }

  /**
   * Determine if we should use a proxy for the given tier.
   * Proxy tiers: proxy, low, medium
   * Original tiers: high, export
   */
  private shouldUseProxy(tier: PreviewTier): boolean {
    return tier !== "high" && tier !== "export";
  }

  /**
   * Get the proxy path for an asset based on the current tier.
   */
  private getProxyPathForTier(
    assetId: string,
    intrinsicWidth: number,
    intrinsicHeight: number,
    tier: PreviewTier,
  ): { width: number; height: number } | null {
    const proxyGen = getProxyGenerator();
    const { TIER_CONFIG } = require("./preview-cache/preview-tiers");
    const config = TIER_CONFIG[tier];
    if (!config) return null;

    // Scale down to tier dimensions while maintaining aspect ratio.
    const aspect = intrinsicWidth / intrinsicHeight;
    let width = config.width;
    let height = Math.round(width / aspect);
    if (height > config.height) {
      height = config.height;
      width = Math.round(height * aspect);
    }

    return { width, height };
  }

  load(
    id: string,
    source: MediaSource,
    onLoad?: () => void,
    onError?: (error: Error) => void
  ): MediaSourceHandle {
    const existing = this.sources.get(id);
    if (existing) {
      return existing;
    }

    const handle: MediaSourceHandle = {
      type: source.type,
      element: null,
      url: source.src || null,
      originalUrl: source.src || null,
      proxyUrl: null,
      usingProxy: false,
      duration: source.duration || 0,
      intrinsicWidth: source.intrinsicWidth || 0,
      intrinsicHeight: source.intrinsicHeight || 0,
      loaded: false,
      assetId: id,
    };

    switch (source.type) {
      case "video":
        this.loadVideo(id, source.src || "", handle, onLoad, onError);
        break;
      case "image":
        this.loadImage(id, source.src || "", handle, onLoad, onError);
        break;
      case "audio":
        handle.loaded = true;
        break;
      case "text":
        handle.loaded = true;
        break;
      case "color-matte":
        handle.loaded = true;
        break;
      case "adjustment-layer":
        handle.loaded = true;
        break;
    }

    this.sources.set(id, handle);
    return handle;
  }

  private async loadVideo(
    id: string,
    url: string,
    handle: MediaSourceHandle,
    onLoad?: () => void,
    onError?: (error: Error) => void
  ): Promise<void> {
    // Check if we should use a proxy for the current tier.
    if (this.shouldUseProxy(this.currentTier) && handle.assetId) {
      const proxyGen = getProxyGenerator();

      // Determine target proxy dimensions based on tier.
      const proxyDims = this.getProxyPathForTier(
        handle.assetId,
        handle.intrinsicWidth || 1920,
        handle.intrinsicHeight || 1080,
        this.currentTier,
      );

      if (proxyDims) {
        const proxyExists = await proxyGen.proxyExists(
          handle.assetId,
          proxyDims.width,
          proxyDims.height,
        );

        if (proxyExists) {
          const proxyUrl = await proxyGen.getProxyUrl(
            handle.assetId,
            proxyDims.width,
            proxyDims.height,
          );

          if (proxyUrl) {
            dbg("media", `loadVideo: using proxy`, {
              id,
              proxyDims,
              tier: this.currentTier,
            });
            handle.proxyUrl = proxyUrl;
            handle.usingProxy = true;
            handle.url = proxyUrl;
            this.loadVideoElement(id, proxyUrl, handle, onLoad, onError);
            return;
          }
        }
      }
    }

    // Fall back to original source.
    dbg("media", `loadVideo: using original`, {
      id,
      tier: this.currentTier,
    });
    this.loadVideoElement(id, url, handle, onLoad, onError);
  }

  private loadVideoElement(
    id: string,
    url: string,
    handle: MediaSourceHandle,
    onLoad?: () => void,
    onError?: (error: Error) => void
  ): void {
    const video = document.createElement("video");
    video.crossOrigin = "anonymous";
    video.preload = "auto";
    video.muted = true;

    video.onloadedmetadata = () => {
      handle.element = video;
      handle.duration = video.duration;
      handle.intrinsicWidth = video.videoWidth;
      handle.intrinsicHeight = video.videoHeight;
      handle.loaded = true;
      onLoad?.();
    };

    video.onerror = () => {
      onError?.(new Error(`Failed to load video: ${url}`));
    };

    video.src = url;
    this.videoElements.set(id, video);
  }

  private loadImage(
    id: string,
    url: string,
    handle: MediaSourceHandle,
    onLoad?: () => void,
    onError?: (error: Error) => void
  ): void {
    const img = document.createElement("img");
    img.crossOrigin = "anonymous";

    img.onload = () => {
      handle.element = img;
      handle.intrinsicWidth = img.naturalWidth;
      handle.intrinsicHeight = img.naturalHeight;
      handle.duration = Infinity;
      handle.loaded = true;
      onLoad?.();
    };

    img.onerror = () => {
      onError?.(new Error(`Failed to load image: ${url}`));
    };

    img.src = url;
    this.imageElements.set(id, img);
  }

  get(id: string): MediaSourceHandle | undefined {
    return this.sources.get(id);
  }

  getVideoElement(id: string): HTMLVideoElement | undefined {
    return this.videoElements.get(id);
  }

  getImageElement(id: string): HTMLImageElement | undefined {
    return this.imageElements.get(id);
  }

  seek(id: string, time: number): void {
    const video = this.videoElements.get(id);
    if (video) {
      video.currentTime = time;
    }
  }

  play(id: string): void {
    const video = this.videoElements.get(id);
    if (video) {
      video.play().catch(console.error);
    }
  }

  pause(id: string): void {
    const video = this.videoElements.get(id);
    if (video) {
      video.pause();
    }
  }

  createCanvas(
    id: string,
    size: RenderSize
  ): HTMLCanvasElement {
    const canvas = document.createElement("canvas");
    canvas.width = size.width;
    canvas.height = size.height;

    const handle = this.sources.get(id);
    if (handle?.element) {
      const ctx = canvas.getContext("2d");
      if (ctx) {
        if (handle.element instanceof HTMLVideoElement) {
          ctx.drawImage(handle.element, 0, 0, size.width, size.height);
        } else if (handle.element instanceof HTMLImageElement) {
          ctx.drawImage(handle.element, 0, 0, size.width, size.height);
        }
      }
    }

    return canvas;
  }

  unload(id: string): void {
    const video = this.videoElements.get(id);
    if (video) {
      video.pause();
      video.src = "";
      video.load();
      this.videoElements.delete(id);
    }

    const img = this.imageElements.get(id);
    if (img) {
      img.src = "";
      this.imageElements.delete(id);
    }

    // Revoke proxy URL if we created one.
    const handle = this.sources.get(id);
    if (handle?.proxyUrl) {
      URL.revokeObjectURL(handle.proxyUrl);
    }

    this.sources.delete(id);
  }

  unloadAll(): void {
    for (const id of this.videoElements.keys()) {
      this.unload(id);
    }
  }

  getLoadedCount(): number {
    let count = 0;
    for (const handle of this.sources.values()) {
      if (handle.loaded) {
        count++;
      }
    }
    return count;
  }

  getTotalCount(): number {
    return this.sources.size;
  }

  isReady(id: string): boolean {
    return this.sources.get(id)?.loaded || false;
  }

  /**
   * Check if a source is using a proxy.
   */
  isUsingProxy(id: string): boolean {
    return this.sources.get(id)?.usingProxy || false;
  }

  /**
   * Reload a video source with the current tier's proxy (if available).
   * Useful when the tier changes mid-session.
   */
  async reloadWithCurrentTier(
    id: string,
    onLoad?: () => void,
    onError?: (error: Error) => void,
  ): Promise<void> {
    const handle = this.sources.get(id);
    if (!handle || handle.type !== "video") return;

    const originalUrl = handle.originalUrl;
    if (!originalUrl) return;

    // Unload current video.
    const video = this.videoElements.get(id);
    if (video) {
      video.pause();
      video.src = "";
      video.load();
      this.videoElements.delete(id);
    }

    // Revoke proxy URL if we had one.
    if (handle.proxyUrl) {
      URL.revokeObjectURL(handle.proxyUrl);
      handle.proxyUrl = null;
      handle.usingProxy = false;
    }

    handle.loaded = false;
    handle.element = null;
    handle.url = originalUrl;

    // Reload with tier-aware proxy logic.
    await this.loadVideo(id, originalUrl, handle, onLoad, onError);
  }
}

let mediaSourceManagerInstance: MediaSourceManager | null = null;

export function getMediaSourceManager(): MediaSourceManager {
  if (!mediaSourceManagerInstance) {
    mediaSourceManagerInstance = new MediaSourceManager();
  }
  return mediaSourceManagerInstance;
}

export function createMediaSourceManager(): MediaSourceManager {
  return new MediaSourceManager();
}

export { MediaSourceManager as default };