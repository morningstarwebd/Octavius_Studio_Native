/**
 * media/storage/opfs-media-store.ts
 *
 * OPFS storage for imported media originals. Content-addressed files named by
 * hash. Independent of the preview-cache OPFS tree (acs-media) so the import
 * layer owns its storage. Falls back gracefully when OPFS is unavailable.
 */

const OPFS_MEDIA_DIR = "acs-media";

export class OpfsMediaStore {
  private root: FileSystemDirectoryHandle | null = null;
  private dir: FileSystemDirectoryHandle | null = null;
  private initPromise: Promise<void> | null = null;
  private supported: boolean | null = null;

  async checkSupport(): Promise<boolean> {
    if (this.supported !== null) return this.supported;
    try {
      this.supported =
        typeof navigator !== "undefined" &&
        typeof navigator.storage !== "undefined" &&
        typeof navigator.storage.getDirectory === "function";
    } catch {
      this.supported = false;
    }
    return this.supported;
  }

  async init(): Promise<void> {
    if (this.dir) return;
    if (this.initPromise) return this.initPromise;
    this.initPromise = this.initialize();
    return this.initPromise;
  }

  private async initialize(): Promise<void> {
    if (!(await this.checkSupport())) return;
    try {
      this.root = await navigator.storage.getDirectory();
      this.dir = await this.root.getDirectoryHandle(OPFS_MEDIA_DIR, { create: true });
    } catch (error) {
      console.error("[media-opfs] init failed", error);
      this.dir = null;
    }
  }

  async put(fileName: string, blob: Blob): Promise<boolean> {
    await this.init();
    if (!this.dir) return false;
    try {
      const handle = await this.dir.getFileHandle(fileName, { create: true });
      const writable = await handle.createWritable();
      await writable.write(blob);
      await writable.close();
      return true;
    } catch (error) {
      console.error("[media-opfs] put failed", { fileName, error: String(error) });
      return false;
    }
  }

  async get(fileName: string): Promise<Blob | null> {
    await this.init();
    if (!this.dir) return null;
    try {
      const handle = await this.dir.getFileHandle(fileName);
      return await handle.getFile();
    } catch {
      return null;
    }
  }

  async has(fileName: string): Promise<boolean> {
    await this.init();
    if (!this.dir) return false;
    try {
      await this.dir.getFileHandle(fileName);
      return true;
    } catch {
      return false;
    }
  }

  async remove(fileName: string): Promise<void> {
    await this.init();
    if (!this.dir) return;
    try {
      await this.dir.removeEntry(fileName);
    } catch {
      // Ignore missing files
    }
  }

  async totalBytes(): Promise<number> {
    await this.init();
    if (!this.dir) return 0;
    let total = 0;
    try {
      const dir = this.dir as unknown as { entries(): AsyncIterableIterator<[string, FileSystemHandle]> };
      for await (const [, handle] of dir.entries()) {
        if (handle.kind === "file") {
          const file = await (handle as FileSystemFileHandle).getFile();
          total += file.size;
        }
      }
    } catch {
      // Ignore
    }
    return total;
  }

  async clear(): Promise<void> {
    await this.init();
    if (!this.dir) return;
    try {
      const dir = this.dir as unknown as { entries(): AsyncIterableIterator<[string, FileSystemHandle]> };
      for await (const [name] of dir.entries()) {
        await this.dir.removeEntry(name);
      }
    } catch {
      // Ignore
    }
  }
}

export const opfsMediaStore = new OpfsMediaStore();
