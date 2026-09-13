/**
 * frame-cache.ts
 * ─────────────────────────────────────────────────────────────
 * Frame caching system using IndexedDB for persistent storage.
 * Stores decoded frames to avoid re-decoding expensive operations.
 */

import {
  createStore,
  get as idbGet,
  set as idbSet,
  del as idbDel,
  keys as idbKeys,
  clear as idbClear,
  type UseStore,
} from "idb-keyval";
import type { RenderSize } from "./render-types";

export interface CachedFrame {
  id: string;
  time: number;
  size: RenderSize;
  data: ImageData | ArrayBuffer;
  timestamp: number;
  lastAccessed: number;
}

export interface FrameCacheConfig {
  maxSize: number;
  maxAge: number;
  maxFrames: number;
}

const DEFAULT_CACHE_CONFIG: FrameCacheConfig = {
  maxSize: 100 * 1024 * 1024,
  maxAge: 30 * 60 * 1000,
  maxFrames: 200,
};

export class FrameCache {
  // idb-keyval provides a simple key-value surface over IndexedDB
  // (db "video-editor-frames", store "frames", out-of-line string keys).
  private db: UseStore | null = null;
  private memoryCache: Map<string, CachedFrame> = new Map();
  private config: FrameCacheConfig;
  private isInitialized = false;

  constructor(config: Partial<FrameCacheConfig> = {}) {
    this.config = { ...DEFAULT_CACHE_CONFIG, ...config };
  }

  async initialize(): Promise<boolean> {
    try {
      this.db = createStore("video-editor-frames", "frames");
      this.isInitialized = true;
      this.cleanupOldFrames();

      return true;
    } catch (error) {
      console.error("FrameCache: Failed to initialize", error);
      return false;
    }
  }

  private generateFrameId(
    sourceId: string,
    time: number,
    size: RenderSize
  ): string {
    return `${sourceId}-${time.toFixed(3)}-${size.width}x${size.height}`;
  }

  async get(
    sourceId: string,
    time: number,
    size: RenderSize
  ): Promise<CachedFrame | null> {
    const id = this.generateFrameId(sourceId, time, size);

    const memoryFrame = this.memoryCache.get(id);
    if (memoryFrame) {
      memoryFrame.lastAccessed = Date.now();
      await this.updateInDB(memoryFrame);
      return memoryFrame;
    }

    if (!this.db) return null;

    try {
      const dbFrame = await idbGet<CachedFrame>(id, this.db);
      if (dbFrame) {
        dbFrame.lastAccessed = Date.now();
        this.memoryCache.set(id, dbFrame);
        await this.updateInDB(dbFrame);
        return dbFrame;
      }
    } catch (error) {
      console.error("FrameCache: Failed to get frame from DB", error);
    }

    return null;
  }

  async set(
    sourceId: string,
    time: number,
    size: RenderSize,
    data: ImageData | ArrayBuffer
  ): Promise<void> {
    const id = this.generateFrameId(sourceId, time, size);

    const frame: CachedFrame = {
      id,
      time,
      size,
      data,
      timestamp: Date.now(),
      lastAccessed: Date.now(),
    };

    this.memoryCache.set(id, frame);

    if (this.db) {
      try {
        await idbSet(id, frame, this.db);
      } catch (error) {
        console.error("FrameCache: Failed to store frame in DB", error);
      }
    }

    await this.enforceLimits();
  }

  async invalidate(sourceId: string): Promise<void> {
    const prefix = `${sourceId}-`;

    for (const id of this.memoryCache.keys()) {
      if (id.startsWith(prefix)) {
        this.memoryCache.delete(id);
      }
    }

    if (this.db) {
      const allKeys = await idbKeys(this.db);

      for (const key of allKeys) {
        if (typeof key === "string" && key.startsWith(prefix)) {
          await idbDel(key, this.db);
        }
      }
    }
  }

  async clear(): Promise<void> {
    this.memoryCache.clear();

    if (this.db) {
      await idbClear(this.db);
    }
  }

  private async updateInDB(frame: CachedFrame): Promise<void> {
    if (!this.db) return;

    try {
      await idbSet(frame.id, frame, this.db);
    } catch (error) {
      console.error("FrameCache: Failed to update frame in DB", error);
    }
  }

  private async enforceLimits(): Promise<void> {
    if (this.memoryCache.size <= this.config.maxFrames) {
      return;
    }

    const sortedFrames = Array.from(this.memoryCache.values()).sort(
      (a, b) => a.lastAccessed - b.lastAccessed
    );

    const toRemove = sortedFrames.slice(
      0,
      this.memoryCache.size - this.config.maxFrames
    );

    for (const frame of toRemove) {
      this.memoryCache.delete(frame.id);

      if (this.db) {
        try {
          await idbDel(frame.id, this.db);
        } catch (error) {
          console.error("FrameCache: Failed to remove frame from DB", error);
        }
      }
    }
  }

  private async cleanupOldFrames(): Promise<void> {
    const now = Date.now();
    const threshold = now - this.config.maxAge;

    for (const [id, frame] of this.memoryCache.entries()) {
      if (frame.lastAccessed < threshold) {
        this.memoryCache.delete(id);

        if (this.db) {
          try {
            await idbDel(id, this.db);
          } catch (error) {
            console.error("FrameCache: Failed to cleanup old frame", error);
          }
        }
      }
    }
  }

  getStats(): { frameCount: number; memorySize: number } {
    return {
      frameCount: this.memoryCache.size,
      memorySize: this.estimateMemoryUsage(),
    };
  }

  private estimateMemoryUsage(): number {
    let total = 0;

    for (const frame of this.memoryCache.values()) {
      if (frame.data instanceof ImageData) {
        total += frame.data.data.byteLength;
      } else if (frame.data instanceof ArrayBuffer) {
        total += frame.data.byteLength;
      }
    }

    return total;
  }

  isReady(): boolean {
    return this.isInitialized;
  }

  async destroy(): Promise<void> {
    await this.clear();
    // NOTE: idb-keyval does not expose a close() on its store handle;
    // dropping the reference releases our handle to the connection.
    this.db = null;
    this.isInitialized = false;
  }
}

let frameCacheInstance: FrameCache | null = null;

export function getFrameCache(config?: Partial<FrameCacheConfig>): FrameCache {
  if (!frameCacheInstance) {
    frameCacheInstance = new FrameCache(config);
  }
  return frameCacheInstance;
}

export function createFrameCache(
  config?: Partial<FrameCacheConfig>
): FrameCache {
  return new FrameCache(config);
}