/**
 * preview-cache/opfs-storage.ts
 *
 * OPFS (Origin Private File System) storage for render files.
 *
 * OPFS provides 10-100x more storage quota than IndexedDB,
 * a file-like API, and survives browser cache clears.
 * Used for:
 *   - Rendered segment WebM files
 *   - Proxy media (MP4)
 *   - Conformed audio (Float32Array)
 *
 * Metadata (segment entries, hashes) stays in IndexedDB.
 * Only blobs move to OPFS.
 *
 * Phase 5: Added memory pressure monitoring with automatic pruning
 * when storage usage exceeds configurable thresholds.
 */

import { dbg } from "../../utils/debug-logger";

const OPFS_ROOT_NAME = "acs-preview-cache";
const RENDER_DIR = "render-files";
const PROXY_DIR = "proxies";
const AUDIO_DIR = "audio";

export interface OPFSStorageHandle {
  /** Directory handle for render files */
  renderDir: FileSystemDirectoryHandle;
  /** Directory handle for proxy media */
  proxyDir: FileSystemDirectoryHandle;
  /** Directory handle for conformed audio */
  audioDir: FileSystemDirectoryHandle;
}

export type MemoryPressureConfig = {
  /** Warning threshold in bytes (default: 500MB) */
  warningBytes: number;
  /** Critical threshold in bytes (default: 1GB) */
  criticalBytes: number;
  /** Auto-prune when exceeding critical threshold */
  autoPrune: boolean;
  /** Maximum bytes to keep after pruning (default: 400MB) */
  pruneToBytes: number;
}

export interface MemoryPressureState {
  /** Current total usage in bytes */
  currentBytes: number;
  /** Warning threshold */
  warningBytes: number;
  /** Critical threshold */
  criticalBytes: number;
  /** Pressure level: "normal" | "warning" | "critical" */
  level: "normal" | "warning" | "critical";
  /** Whether auto-prune is active */
  autoPruning: boolean;
}

const DEFAULT_PRESSURE_CONFIG: MemoryPressureConfig = {
  warningBytes: 500 * 1024 * 1024,   // 500 MB
  criticalBytes: 1024 * 1024 * 1024,  // 1 GB
  autoPrune: true,
  pruneToBytes: 400 * 1024 * 1024,    // 400 MB
};

class OPFSStorage {
  private root: FileSystemDirectoryHandle | null = null;
  private dirs: OPFSStorageHandle | null = null;
  private initPromise: Promise<void> | null = null;
  private isSupported: boolean | null = null;
  private pressureConfig: MemoryPressureConfig = { ...DEFAULT_PRESSURE_CONFIG };
  private pressureState: MemoryPressureState = {
    currentBytes: 0,
    warningBytes: DEFAULT_PRESSURE_CONFIG.warningBytes,
    criticalBytes: DEFAULT_PRESSURE_CONFIG.criticalBytes,
    level: "normal",
    autoPruning: false,
  };
  private pressureListeners = new Set<(state: MemoryPressureState) => void>();
  private pressureCheckInterval: ReturnType<typeof setInterval> | null = null;

  /**
   * Check if OPFS is available in this browser.
   */
  async checkSupport(): Promise<boolean> {
    if (this.isSupported !== null) return this.isSupported;
    try {
      this.isSupported =
        typeof navigator !== "undefined" &&
        typeof navigator.storage !== "undefined" &&
        typeof navigator.storage.getDirectory === "function";
    } catch {
      this.isSupported = false;
    }
    return this.isSupported;
  }

  /**
   * Initialize OPFS storage. Creates directory structure if needed.
   * Safe to call multiple times — only initializes once.
   */
  async init(): Promise<void> {
    if (this.dirs) return;
    if (this.initPromise) return this.initPromise;

    this.initPromise = this._init();
    return this.initPromise;
  }

  private async _init(): Promise<void> {
    if (!(await this.checkSupport())) {
      dbg("opfs", "OPFS not supported — falling back to IndexedDB");
      return;
    }

    try {
      this.root = await navigator.storage.getDirectory();

      // Create subdirectories
      this.dirs = {
        renderDir: await this.root.getDirectoryHandle(RENDER_DIR, { create: true }),
        proxyDir: await this.root.getDirectoryHandle(PROXY_DIR, { create: true }),
        audioDir: await this.root.getDirectoryHandle(AUDIO_DIR, { create: true }),
      };

      dbg("opfs", "OPFS storage initialized", {
        renderDir: RENDER_DIR,
        proxyDir: PROXY_DIR,
        audioDir: AUDIO_DIR,
      });

      // Start memory pressure monitoring.
      this.startPressureMonitoring();
    } catch (error) {
      dbg("opfs", "OPFS initialization failed", { error: String(error) });
      this.dirs = null;
    }
  }

  // ---- Memory Pressure Monitoring ----

  /**
   * Configure memory pressure thresholds.
   */
  configurePressure(config: Partial<MemoryPressureConfig>): void {
    this.pressureConfig = { ...this.pressureConfig, ...config };
    this.pressureState = {
      ...this.pressureState,
      warningBytes: this.pressureConfig.warningBytes,
      criticalBytes: this.pressureConfig.criticalBytes,
    };
    dbg("opfs", "configurePressure", this.pressureConfig);
  }

  /**
   * Get current memory pressure state.
   */
  getPressureState(): MemoryPressureState {
    return { ...this.pressureState };
  }

  /**
   * Subscribe to memory pressure changes.
   */
  onPressureChange(listener: (state: MemoryPressureState) => void): () => void {
    this.pressureListeners.add(listener);
    return () => this.pressureListeners.delete(listener);
  }

  private emitPressureChange(): void {
    for (const l of this.pressureListeners) {
      try { l(this.pressureState); } catch (e) { console.error("[opfs] pressure listener", e); }
    }
  }

  private startPressureMonitoring(): void {
    // Check every 10 seconds.
    this.pressureCheckInterval = setInterval(() => {
      this.checkPressure().catch(() => {});
    }, 10_000);

    // Initial check.
    this.checkPressure().catch(() => {});
  }

  private async checkPressure(): Promise<void> {
    const renderBytes = await this.totalBytes("render");
    const proxyBytes = await this.totalBytes("proxy");
    const audioBytes = await this.totalBytes("audio");
    const currentBytes = renderBytes + proxyBytes + audioBytes;

    let level: MemoryPressureState["level"] = "normal";
    if (currentBytes >= this.pressureConfig.criticalBytes) {
      level = "critical";
    } else if (currentBytes >= this.pressureConfig.warningBytes) {
      level = "warning";
    }

    const prevLevel = this.pressureState.level;
    this.pressureState = {
      ...this.pressureState,
      currentBytes,
      level,
    };

    if (prevLevel !== level) {
      dbg("opfs", `pressure level: ${prevLevel} -> ${level}`, {
        currentBytes,
        warningBytes: this.pressureConfig.warningBytes,
        criticalBytes: this.pressureConfig.criticalBytes,
      });
      this.emitPressureChange();
    }

    // Auto-prune if critical and enabled.
    if (level === "critical" && this.pressureConfig.autoPrune && !this.pressureState.autoPruning) {
      await this.autoPrune();
    }
  }

  private async autoPrune(): Promise<void> {
    this.pressureState = { ...this.pressureState, autoPruning: true };
    dbg("opfs", "auto-prune: starting", {
      currentBytes: this.pressureState.currentBytes,
      targetBytes: this.pressureConfig.pruneToBytes,
    });

    try {
      // Get all files sorted by modification time (oldest first).
      const files: Array<{ name: string; dir: "render" | "proxy" | "audio"; size: number; lastModified: number }> = [];

      for (const dir of ["render", "proxy", "audio"] as const) {
        const dirFiles = await this.listFilesWithMetadata(dir);
        files.push(...dirFiles);
      }

      // Sort by last modified (oldest first).
      files.sort((a, b) => a.lastModified - b.lastModified);

      // Delete oldest files until under threshold.
      let currentBytes = this.pressureState.currentBytes;
      const targetBytes = this.pressureConfig.pruneToBytes;
      let deletedCount = 0;

      for (const file of files) {
        if (currentBytes <= targetBytes) break;
        await this.delete(file.name, file.dir);
        currentBytes -= file.size;
        deletedCount++;
      }

      dbg("opfs", "auto-prune: complete", {
        deletedCount,
        currentBytes,
        targetBytes,
      });
    } catch (error) {
      dbg("opfs", "auto-prune: failed", { error: String(error) });
    } finally {
      this.pressureState = { ...this.pressureState, autoPruning: false };
      this.emitPressureChange();
    }
  }

  private async listFilesWithMetadata(
    dir: "render" | "proxy" | "audio",
  ): Promise<Array<{ name: string; dir: "render" | "proxy" | "audio"; size: number; lastModified: number }>> {
    if (!this.dirs) return [];

    const files: Array<{ name: string; dir: "render" | "proxy" | "audio"; size: number; lastModified: number }> = [];

    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      for await (const [name, handle] of dirHandle) {
        if (handle.kind === "file") {
          const file = await (handle as FileSystemFileHandle).getFile();
          files.push({
            name,
            dir,
            size: file.size,
            lastModified: file.lastModified,
          });
        }
      }
    } catch {
      // Ignore errors
    }

    return files;
  }

  /**
   * Stop memory pressure monitoring.
   */
  stopPressureMonitoring(): void {
    if (this.pressureCheckInterval) {
      clearInterval(this.pressureCheckInterval);
      this.pressureCheckInterval = null;
    }
  }

  /**
   * Write a blob to OPFS.
   * @param path - Relative path within the directory (e.g., "segment-abc.webm")
   * @param blob - The blob to write
   * @param dir - Which directory to write to ("render" | "proxy" | "audio")
   */
  async writeBlob(
    path: string,
    blob: Blob,
    dir: "render" | "proxy" | "audio" = "render",
  ): Promise<boolean> {
    if (!this.dirs) {
      dbg("opfs", "writeBlob: OPFS not initialized", { path });
      return false;
    }

    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      const fileHandle = await dirHandle.getFileHandle(path, { create: true });
      const writable = await fileHandle.createWritable();
      await writable.write(blob);
      await writable.close();

      dbg("opfs", "writeBlob: written", {
        path,
        size: blob.size,
        dir,
      });
      return true;
    } catch (error) {
      dbg("opfs", "writeBlob: failed", { path, error: String(error) });
      return false;
    }
  }

  /**
   * Read a blob from OPFS.
   * @param path - Relative path within the directory
   * @param dir - Which directory to read from
   * @returns The blob, or null if not found
   */
  async readBlob(
    path: string,
    dir: "render" | "proxy" | "audio" = "render",
  ): Promise<Blob | null> {
    if (!this.dirs) return null;

    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      const fileHandle = await dirHandle.getFileHandle(path);
      const file = await fileHandle.getFile();
      return file;
    } catch {
      // File doesn't exist
      return null;
    }
  }

  /**
   * Delete a file from OPFS.
   * @param path - Relative path within the directory
   * @param dir - Which directory to delete from
   */
  async delete(
    path: string,
    dir: "render" | "proxy" | "audio" = "render",
  ): Promise<void> {
    if (!this.dirs) return;

    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      await dirHandle.removeEntry(path);
      dbg("opfs", "delete: removed", { path, dir });
    } catch {
      // File doesn't exist — ignore
    }
  }

  /**
   * List all files in a directory with an optional prefix filter.
   * @param dir - Which directory to list
   * @param prefix - Optional prefix filter
   * @returns Array of file names
   */
  async list(
    dir: "render" | "proxy" | "audio" = "render",
    prefix?: string,
  ): Promise<string[]> {
    if (!this.dirs) return [];

    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      const files: string[] = [];
      for await (const [name] of dirHandle) {
        if (prefix && !name.startsWith(prefix)) continue;
        files.push(name);
      }
      return files;
    } catch {
      return [];
    }
  }

  /**
   * Check if a file exists in OPFS.
   * @param path - Relative path within the directory
   * @param dir - Which directory to check
   */
  async exists(
    path: string,
    dir: "render" | "proxy" | "audio" = "render",
  ): Promise<boolean> {
    if (!this.dirs) return false;

    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      await dirHandle.getFileHandle(path);
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Get the total size of all files in a directory.
   * @param dir - Which directory to measure
   * @returns Total size in bytes
   */
  async totalBytes(
    dir: "render" | "proxy" | "audio" = "render",
  ): Promise<number> {
    if (!this.dirs) return 0;

    let total = 0;
    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      for await (const [, fileHandle] of dirHandle) {
        if (fileHandle.kind === "file") {
          const file = await (fileHandle as FileSystemFileHandle).getFile();
          total += file.size;
        }
      }
    } catch {
      // Ignore errors
    }
    return total;
  }

  /**
   * Clear all files in a directory.
   * @param dir - Which directory to clear
   */
  async clear(
    dir: "render" | "proxy" | "audio" = "render",
  ): Promise<void> {
    if (!this.dirs) return;

    try {
      const dirHandle = dir === "proxy"
        ? this.dirs.proxyDir
        : dir === "audio"
          ? this.dirs.audioDir
          : this.dirs.renderDir;

      for await (const [name] of dirHandle) {
        await dirHandle.removeEntry(name);
      }
      dbg("opfs", "clear: cleared directory", { dir });
    } catch {
      // Ignore errors
    }
  }

  /**
   * Create an object URL from an OPFS file.
   * The caller is responsible for revoking the URL.
   * @param path - Relative path within the directory
   * @param dir - Which directory to read from
   * @returns Object URL, or null if file not found
   */
  async getObjectUrl(
    path: string,
    dir: "render" | "proxy" | "audio" = "render",
  ): Promise<string | null> {
    const blob = await this.readBlob(path, dir);
    if (!blob) return null;
    return URL.createObjectURL(blob);
  }
}

/**
 * Singleton OPFS storage instance.
 * Initialize once at app startup, then use throughout the app.
 */
export const opfsStorage = new OPFSStorage();
