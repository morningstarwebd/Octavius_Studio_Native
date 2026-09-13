/**
 * preview-cache/manager.ts
 *
 * `PreviewCacheManager` is the single source of truth for the cache.
 * The UI, the render code, the player, and the invalidation middleware
 * all talk to this object.
 *
 * Responsibilities:
 *  - persist / fetch blobs and entries in IndexedDB + OPFS
 *  - keep a process-local cache of `entry -> objectURL` for the player
 *  - answer `getStatus(timeMs)` for the timeline status bar
 *  - invalidate entries on engine mutations
 *  - LRU prune when storage pressure rises
 *
 * Storage strategy:
 *  - Metadata (entries, hashes) → IndexedDB (fast queries)
 *  - Blobs (WebM, MP4) → OPFS (large quota, survives cache clear)
 *  - Fallback to IndexedDB if OPFS unavailable
 */

import {
  deleteBlob,
  deleteEntry,
  getAllEntries,
  getBlob,
  getEntriesByClipId,
  getEntry,
  putBlob,
  putEntry,
  totalBytes,
  clearAll as idbClearAll,
} from "./idb";
import {
  hashSegment,
  transitionsInRange,
} from "./hash";
import {
  PREVIEW_CACHE_PERSIST_KEY,
  type ClipCacheEntry,
  type InvalidateContext,
  type PreviewCacheEntry,
  type PreviewCachePersistShape,
  type PreviewCacheStatus,
  type SegmentCacheEntry,
  type CacheState,
} from "./types";
import type { Project } from "../../engine/engine-core";
import { dbg, dbgThrottled } from "../../utils/debug-logger";
import { opfsStorage } from "./opfs-storage";
import type { PreviewTier } from "./preview-tiers";
import { getProxyGenerator } from "../proxy-generator";
import { mediaMonitor } from "../media-monitor";

// ---- CacheState mapping (private — manager owns this) ----

function cacheStateFromResult(
  status: "green" | "yellow" | "red",
  hasEntry: boolean,
  hasUrl: boolean,
): CacheState {
  if (!hasEntry) return "missing";
  if (status === "green" && hasUrl) return "ready";
  if (status === "yellow") return "stale";
  return "missing";
}

// ---- Status listener (status-bar subscribers) ----

type StatusListener = () => void;
const statusListeners = new Set<StatusListener>();

export function subscribePreviewCacheStatus(listener: StatusListener): () => void {
  statusListeners.add(listener);
  return () => {
    statusListeners.delete(listener);
  };
}

function emitStatusChange(): void {
  for (const l of statusListeners) {
    try {
      l();
    } catch (e) {
      console.error("[preview-cache] status listener", e);
    }
  }
}

// ---- Persisted metadata ----

let persistShape: PreviewCachePersistShape = loadPersisted();
const persistListeners = new Set<() => void>();

function loadPersisted(): PreviewCachePersistShape {
  if (typeof window === "undefined") return { entries: {}, lastPruneAt: 0 };
  try {
    const raw = localStorage.getItem(PREVIEW_CACHE_PERSIST_KEY);
    if (!raw) return { entries: {}, lastPruneAt: 0 };
    const parsed = JSON.parse(raw) as PreviewCachePersistShape;
    return {
      entries: parsed.entries ?? {},
      lastPruneAt: parsed.lastPruneAt ?? 0,
    };
  } catch {
    return { entries: {}, lastPruneAt: 0 };
  }
}

function savePersisted(): void {
  if (typeof window === "undefined") return;
  try {
    localStorage.setItem(PREVIEW_CACHE_PERSIST_KEY, JSON.stringify(persistShape));
  } catch (e) {
    console.warn("[preview-cache] persist failed", e);
  }
}

export function getPersistedEntries(): Record<string, PreviewCacheEntry> {
  return persistShape.entries;
}

export function onPreviewCachePersistChange(listener: () => void): () => void {
  persistListeners.add(listener);
  return () => {
    persistListeners.delete(listener);
  };
}

function emitPersistChange(): void {
  for (const l of persistListeners) {
    try {
      l();
    } catch (e) {
      console.error("[preview-cache] persist listener", e);
    }
  }
}

// ---- Object URL cache ----

const urlCache = new Map<string, string>();

/**
 * Write a blob to OPFS if available, fall back to IndexedDB.
 * @returns true if written to OPFS, false if written to IndexedDB
 */
async function writeBlobSmart(
  blobKey: string,
  blob: Blob,
  entry: PreviewCacheEntry,
): Promise<boolean> {
  // Try OPFS first for segment blobs (large files)
  if (entry.kind === "segment" && await opfsStorage.checkSupport()) {
    const path = `segment-${entry.id}.webm`;
    const success = await opfsStorage.writeBlob(path, blob, "render");
    if (success) {
      dbg("cache", `writeBlobSmart: wrote to OPFS`, { blobKey, path, size: blob.size });
      return true;
    }
  }
  // Fallback to IndexedDB
  await putBlob(blobKey, blob);
  dbg("cache", `writeBlobSmart: wrote to IndexedDB`, { blobKey, size: blob.size });
  return false;
}

/**
 * Read a blob from OPFS if available, fall back to IndexedDB.
 */
async function readBlobSmart(
  blobKey: string,
  entry: PreviewCacheEntry,
): Promise<Blob | null> {
  // Try OPFS first for segment blobs
  if (entry.kind === "segment" && await opfsStorage.checkSupport()) {
    const path = `segment-${entry.id}.webm`;
    const blob = await opfsStorage.readBlob(path, "render");
    if (blob) return blob;
  }
  // Fallback to IndexedDB
  return getBlob(blobKey);
}

/**
 * Delete a blob from OPFS and IndexedDB.
 */
async function deleteBlobSmart(
  blobKey: string,
  entry: PreviewCacheEntry,
): Promise<void> {
  // Delete from OPFS if present
  if (entry.kind === "segment" && await opfsStorage.checkSupport()) {
    const path = `segment-${entry.id}.webm`;
    await opfsStorage.delete(path, "render").catch(() => undefined);
  }
  // Delete from IndexedDB
  await deleteBlob(blobKey).catch(() => undefined);
}

async function ensureObjectUrl(entry: PreviewCacheEntry): Promise<string | null> {
  const cached = urlCache.get(entry.id);
  if (cached) return cached;
  const blob = await readBlobSmart(entry.blobKey, entry);
  if (!blob) return null;
  const url = URL.createObjectURL(blob);
  urlCache.set(entry.id, url);
    mediaMonitor.trackObjectUrl(entry.id, "created", entry.kind === "clip" ? entry.clipId : "");
  return url;
}

export function revokeObjectUrl(id: string): void {
  const url = urlCache.get(id);
  if (url) {
    URL.revokeObjectURL(url);
    mediaMonitor.trackObjectUrl(id, "revoked", "");
    urlCache.delete(id);
  }
}

// ---- Public API ----

// Current preview tier — managed by the tier selector UI
let currentTier: PreviewTier = "medium";

export function getCurrentTier(): PreviewTier {
  return currentTier;
}

export function setCurrentTier(tier: PreviewTier): void {
  currentTier = tier;
  dbg("cache", `setCurrentTier: ${tier}`);
  emitStatusChange();
}

export const previewCache = {
  /**
   * Initialize OPFS storage and proxy generator.
   * Call once at app startup.
   */
  async init(): Promise<void> {
    await opfsStorage.init();
    const proxyGen = getProxyGenerator();
    dbg("cache", `previewCache.init: OPFS ready=${await opfsStorage.checkSupport()}, proxy available=${proxyGen.getStatus().available}`);
  },

  /**
   * V1: write a clip's baked webm into the cache.
   * Returns the entry id (which the engine command then writes to
   * `details.previewCacheId`).
   */
  async setClip(
    draft: Omit<ClipCacheEntry, "createdAt" | "lastValidAt" | "status">,
    blob: Blob,
  ): Promise<ClipCacheEntry> {
    const entry: ClipCacheEntry = {
      ...draft,
      createdAt: Date.now(),
      lastValidAt: Date.now(),
      status: "fresh",
    };
    await writeBlobSmart(entry.blobKey, blob, entry);
    await putEntry(entry);
    persistShape.entries[entry.id] = entry;
    savePersisted();
    // eslint-disable-next-line no-console
    console.log(
      `[preview-cache] entry written kind=clip id=${entry.id} clipId=${entry.clipId} range=[${entry.startMs},${entry.endMs}] bytes=${blob.size} hash=${entry.compositionHash}`,
    );
    emitPersistChange();
    emitStatusChange();
    return entry;
  },

  /**
   * V2: write a segment's baked webm into the cache.
   * Uses OPFS for large files, falls back to IndexedDB.
   */
  async setSegment(
    draft: Omit<SegmentCacheEntry, "createdAt" | "lastValidAt" | "status">,
    blob: Blob,
  ): Promise<SegmentCacheEntry> {
    const entry: SegmentCacheEntry = {
      ...draft,
      createdAt: Date.now(),
      lastValidAt: Date.now(),
      status: "fresh",
    };
    await writeBlobSmart(entry.blobKey, blob, entry);
    await putEntry(entry);
    persistShape.entries[entry.id] = entry;
    savePersisted();
    dbg("cache", `previewCache.setSegment: WRITTEN`, {
      id: entry.id,
      range: `[${entry.startMs}, ${entry.endMs}]`,
      bytes: blob.size,
      clips: entry.clipIds.length,
      hash: entry.compositionHash.substring(0, 20),
    });
    // eslint-disable-next-line no-console
    console.log(
      `[preview-cache] entry written kind=segment id=${entry.id} range=[${entry.startMs},${entry.endMs}] bytes=${blob.size} clips=${entry.clipIds.length} hash=${entry.compositionHash}`,
    );
    emitPersistChange();
    emitStatusChange();
    return entry;
  },

  async getEntryById(id: string): Promise<PreviewCacheEntry | null> {
    const fromIdb = await getEntry(id);
    if (fromIdb) return fromIdb;
    return persistShape.entries[id] ?? null;
  },

  async getObjectUrl(id: string): Promise<string | null> {
    const entry = await this.getEntryById(id);
    if (!entry) return null;
    return ensureObjectUrl(entry);
  },

  async getEntriesForClip(clipId: string): Promise<PreviewCacheEntry[]> {
    const fromIdb = await getEntriesByClipId(clipId);
    if (fromIdb.length > 0) return fromIdb;
    return Object.values(persistShape.entries).filter((e) => {
      if (e.kind === "clip") return e.clipId === clipId;
      return e.clipIds.includes(clipId);
    });
  },

  async getEntriesForTimeRange(
    rootSequenceId: string,
    startMs: number,
    endMs: number,
  ): Promise<SegmentCacheEntry[]> {
    const all = await getAllEntries();
    const fromPersist = Object.values(persistShape.entries);
    const merged: PreviewCacheEntry[] = [];
    const seen = new Set<string>();
    for (const e of [...all, ...fromPersist]) {
      if (!e) continue;
      if (e.kind !== "segment") continue;
      if (e.rootSequenceId !== rootSequenceId) continue;
      if (seen.has(e.id)) continue;
      seen.add(e.id);
      merged.push(e);
    }
    const result = merged.filter(
      (e) =>
        e.kind === "segment" &&
        e.endMs > startMs &&
        e.startMs < endMs,
    ) as SegmentCacheEntry[];

    dbgThrottled("cache", `getEntriesForTimeRange`, {
      queryRange: `[${startMs.toFixed(1)}, ${endMs.toFixed(1)}]`,
      rootSequenceId,
      totalEntries: merged.length,
      matchingEntries: result.length,
      entryIds: result.map(e => e.id),
      entryRanges: result.map(e => `[${e.startMs}, ${e.endMs}]`),
    });

    return result;
  },

  /**
   * Compute the current status of a clip. V1 uses this; V2 uses
   * `getStatusForTime` for the status bar.
   */
  async getClipStatus(
    clipId: string,
    expectedHash: string,
  ): Promise<{ status: PreviewCacheStatus; entry: PreviewCacheEntry | null; url: string | null }> {
    const entries = await this.getEntriesForClip(clipId);
    const fresh = entries.find(
      (e) => e.status === "fresh" && e.compositionHash === expectedHash,
    );
    if (fresh) {
      const url = await ensureObjectUrl(fresh);
      return { status: "green", entry: fresh, url };
    }
    const stale = entries.find((e) => e.compositionHash === expectedHash);
    if (stale) {
      return { status: "yellow", entry: stale, url: null };
    }
    return { status: "red", entry: null, url: null };
  },

  /**
   * V2 status bar query: returns the entry covering `timeMs` (if any) and
   * its freshness.
   */
  async getStatusForTime(
    rootSequenceId: string,
    timeMs: number,
    state: Project,
  ): Promise<{
    status: PreviewCacheStatus;
    entry: SegmentCacheEntry | null;
    url: string | null;
  }> {
    const candidates = await this.getEntriesForTimeRange(
      rootSequenceId,
      timeMs,
      timeMs + 0.001,
    );
    if (candidates.length === 0) return { status: "red", entry: null, url: null };
    // Pick the most specific (smallest window) entry that is fresh.
    const fresh = candidates
      .filter((e) => e.status === "fresh")
      .sort((a, b) => a.endMs - a.startMs - (b.endMs - b.startMs))[0];
    if (fresh) {
      const expected = hashSegment(
        state,
        fresh.startMs,
        fresh.endMs,
        { width: fresh.width, height: fresh.height },
        fresh.fps,
      );
      if (expected.compositionHash === fresh.compositionHash) {
        const url = await ensureObjectUrl(fresh);
        return { status: "green", entry: fresh, url };
      }
    }
    return { status: "red", entry: null, url: null };
  },

  /**
   * V2 cache state query: returns CacheState for a time position.
   * Replaces getStatusForTime over time.  The mapping from the old
   * status model to the new one is owned entirely by this method.
   */
  async getCacheState(
    rootSequenceId: string,
    timeMs: number,
    state: Project,
  ): Promise<CacheState> {
    const result = await this.getStatusForTime(rootSequenceId, timeMs, state);
    return cacheStateFromResult(result.status, !!result.entry, !!result.url);
  },

  async invalidateById(id: string, reason?: string): Promise<void> {
    const entry = await this.getEntryById(id);
    if (!entry) return;
    dbg("cache", `previewCache.invalidateById`, {
      id,
      reason,
      range: entry.kind === "segment" ? `[${entry.startMs}, ${entry.endMs}]` : "clip",
      oldStatus: entry.status,
    });
    const stale: PreviewCacheEntry = { ...entry, status: "stale", reason };
    await putEntry(stale);
    persistShape.entries[id] = stale;
    savePersisted();
    revokeObjectUrl(id);
    emitPersistChange();
    emitStatusChange();
  },

  async deleteById(id: string): Promise<void> {
    const entry = await this.getEntryById(id);
    if (!entry) return;
    await deleteBlobSmart(entry.blobKey, entry);
    await deleteEntry(id).catch(() => undefined);
    delete persistShape.entries[id];
    savePersisted();
    revokeObjectUrl(id);
    emitPersistChange();
    emitStatusChange();
  },

  async clear(): Promise<void> {
    await idbClearAll().catch(() => undefined);
    // Also clear OPFS render files
    await opfsStorage.clear("render").catch(() => undefined);
    for (const id of Object.keys(persistShape.entries)) {
      revokeObjectUrl(id);
    }
    persistShape = { entries: {}, lastPruneAt: Date.now() };
    savePersisted();
    emitPersistChange();
    emitStatusChange();
  },

  async prune(maxBytes: number): Promise<void> {
    const usage = await totalBytes();
    if (usage <= maxBytes) return;
    const all = await getAllEntries();
    const sorted = [...all].sort((a, b) => a.lastValidAt - b.lastValidAt);
    for (const e of sorted) {
      if ((await totalBytes()) <= maxBytes) break;
      await this.deleteById(e.id);
    }
    persistShape.lastPruneAt = Date.now();
    savePersisted();
  },

  /**
   * Remove entries whose time ranges don't overlap any current clip.
   * Called when clips change to prevent stale green bars from old sessions.
   */
  async cleanupOrphanedEntries(
    rootSequenceId: string,
    clipRanges: Array<{ from: number; to: number }>,
  ): Promise<void> {
    const overlapsAny = (from: number, to: number) =>
      clipRanges.some((r) => r.from < to && r.to > from);
    const toDelete: string[] = [];
    for (const [id, e] of Object.entries(persistShape.entries)) {
      if (e.rootSequenceId !== rootSequenceId) continue;
      if (e.kind === 'segment' && !overlapsAny(e.startMs, e.endMs)) {
        toDelete.push(id);
      }
      if (e.kind === 'clip' && !overlapsAny(e.startMs, e.endMs)) {
        toDelete.push(id);
      }
    }
    for (const id of toDelete) {
      await this.deleteById(id);
    }
  },

  /**
   * Single entry point invoked by the engine middleware after every
   * dispatch. Computes the set of affected entries and marks them stale.
   *
   * The rules are described in `preview-cache/invalidate-rules.ts` and are
   * broken out so they can be unit-tested in isolation.
   *
   * Phase 2: Now returns dirty time ranges for partial re-bake support.
   */
  async invalidateOnEngineChange(ctx: InvalidateContext): Promise<void> {
    const { invalidateOnEngineChange } = await import("./invalidate-rules");
    const dirtyRanges = await invalidateOnEngineChange(ctx);

    // Convert dirty ranges to entry IDs for backward compatibility.
    const affectedIds = new Set<string>();
    for (const range of dirtyRanges) {
      const entries = await this.getEntriesForTimeRange(
        ctx.next.rootSequenceId,
        range.startMs,
        range.endMs,
      );
      for (const entry of entries) {
        affectedIds.add(entry.id);
      }
    }

    for (const id of affectedIds) {
      await this.invalidateById(id, "engine-change");
    }

    // Expose dirty ranges for the render queue to use for partial re-bake.
    this._lastDirtyRanges = dirtyRanges;
    emitStatusChange();
  },

  /**
   * Get the dirty ranges from the last invalidation.
   * Used by the render queue for partial re-bake scheduling.
   */
  _lastDirtyRanges: [] as Array<{ startMs: number; endMs: number; reason: string }>,

  /**
   * Get dirty ranges from the last invalidation.
   */
  getLastDirtyRanges(): Array<{ startMs: number; endMs: number; reason: string }> {
    return this._lastDirtyRanges;
  },
};

// Convenience exports for tests / debug.
export async function getAllPersistedEntries(): Promise<PreviewCacheEntry[]> {
  return Object.values(persistShape.entries);
}

// Avoid "unused" warning for `transitionsInRange`; used in hash-segment
// consumers and tests.
void transitionsInRange;

// Leak probe (Issue 2: loop degradation). Count of live segment cache entries,
// read synchronously for [Playback:LOOP-STATE] so we can tell whether the
// baked-segment cache grows across playback loops.
export function previewCacheSegmentCount(): number {
  const entries = persistShape?.entries;
  if (!entries) return 0;
  let n = 0;
  for (const e of Object.values(entries)) {
    if (e && (e as { kind?: string }).kind === "segment") n++;
  }
  return n;
}
