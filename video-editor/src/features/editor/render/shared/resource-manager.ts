/**
 * render/shared/resource-manager.ts — LRU resource management
 *
 * LRU + memory budget + deterministic frame reuse.
 * No reference counting — sequential export doesn't need it.
 */

import type { ExportClip } from "../export/types";

// ─── Types ──────────────────────────────────────────────────────────────────

interface VideoEntry {
  element: HTMLVideoElement;
  lastUsed: number;
  nextVisibleFrame: number;
}

interface ImageEntry {
  element: HTMLImageElement;
  lastUsed: number;
  nextVisibleFrame: number;
}

export interface ResourceManager {
  videos: Map<string, VideoEntry>;
  images: Map<string, ImageEntry>;
  memoryBudget: number;
  currentMemory: number;
}

// ─── Factory ────────────────────────────────────────────────────────────────

export function createResourceManager(memoryBudgetMB: number = 500): ResourceManager {
  return {
    videos: new Map(),
    images: new Map(),
    memoryBudget: memoryBudgetMB * 1024 * 1024,
    currentMemory: 0,
  };
}

// ─── Memory Estimation ──────────────────────────────────────────────────────

function estimateVideoMemory(video: HTMLVideoElement): number {
  return video.videoWidth * video.videoHeight * 4; // RGBA
}

function estimateImageMemory(img: HTMLImageElement): number {
  return img.naturalWidth * img.naturalHeight * 4;
}

// ─── Next Visible Frame ─────────────────────────────────────────────────────

export function computeNextVisibleFrame(
  clip: ExportClip,
  currentFrame: number,
  fps: number
): number {
  const displayStartFrame = Math.floor(clip.display.from / 1000 * fps);
  const displayEndFrame = Math.ceil(clip.display.to / 1000 * fps);

  if (currentFrame >= displayEndFrame) {
    return Infinity; // Never visible again
  }

  return displayStartFrame;
}

// ─── Eviction ───────────────────────────────────────────────────────────────

function evictIfNeeded(manager: ResourceManager, currentFrame: number): void {
  while (manager.currentMemory > manager.memoryBudget * 0.8) {
    let oldestKey = "";
    let oldestTime = Infinity;
    let oldestType: "videos" | "images" = "videos";

    // Find least recently used video
    for (const [key, entry] of manager.videos) {
      if (entry.lastUsed < oldestTime && entry.nextVisibleFrame > currentFrame + 3) {
        oldestTime = entry.lastUsed;
        oldestKey = key;
        oldestType = "videos";
      }
    }

    // Find least recently used image
    for (const [key, entry] of manager.images) {
      if (entry.lastUsed < oldestTime && entry.nextVisibleFrame > currentFrame + 3) {
        oldestTime = entry.lastUsed;
        oldestKey = key;
        oldestType = "images";
      }
    }

    if (oldestKey) {
      const entry = manager[oldestType].get(oldestKey);
      if (entry) {
        if (oldestType === "videos") {
          manager.currentMemory -= estimateVideoMemory(entry.element as HTMLVideoElement);
        } else {
          manager.currentMemory -= estimateImageMemory(entry.element as HTMLImageElement);
        }
        manager[oldestType].delete(oldestKey);
      }
    } else {
      break;
    }
  }
}

// ─── Resource Loading ───────────────────────────────────────────────────────

export async function getVideo(
  manager: ResourceManager,
  src: string,
  currentFrame: number,
  nextVisibleFrame: number
): Promise<HTMLVideoElement | null> {
  const existing = manager.videos.get(src);
  if (existing) {
    existing.lastUsed = Date.now();
    existing.nextVisibleFrame = nextVisibleFrame;
    return existing.element;
  }

  evictIfNeeded(manager, currentFrame);

  try {
    const video = document.createElement("video");
    video.src = src;
    video.muted = true;
    video.crossOrigin = "anonymous";
    video.preload = "auto";

    await new Promise<void>((resolve, reject) => {
      video.onloadeddata = () => resolve();
      video.onerror = () => reject(new Error(`Failed to load video: ${src}`));
    });

    const mem = estimateVideoMemory(video);
    manager.videos.set(src, {
      element: video,
      lastUsed: Date.now(),
      nextVisibleFrame,
    });
    manager.currentMemory += mem;
    return video;
  } catch (e) {
    console.warn(`[ResourceManager] Failed to load video: ${src}`, e);
    return null;
  }
}

export async function getImage(
  manager: ResourceManager,
  src: string,
  currentFrame: number,
  nextVisibleFrame: number
): Promise<HTMLImageElement | null> {
  const existing = manager.images.get(src);
  if (existing) {
    existing.lastUsed = Date.now();
    existing.nextVisibleFrame = nextVisibleFrame;
    return existing.element;
  }

  evictIfNeeded(manager, currentFrame);

  try {
    const img = document.createElement("img");
    img.crossOrigin = "anonymous";
    img.src = src;

    await new Promise<void>((resolve, reject) => {
      img.onload = () => resolve();
      img.onerror = () => reject(new Error(`Failed to load image: ${src}`));
    });

    const mem = estimateImageMemory(img);
    manager.images.set(src, {
      element: img,
      lastUsed: Date.now(),
      nextVisibleFrame,
    });
    manager.currentMemory += mem;
    return img;
  } catch (e) {
    console.warn(`[ResourceManager] Failed to load image: ${src}`, e);
    return null;
  }
}
