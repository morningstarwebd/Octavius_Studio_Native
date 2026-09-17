/**
 * inspect/preview-cache-inspector.ts
 *
 * Browser-only DevTools helper that exposes the preview cache on
 * `window.__previewCache` so you can poke at it from the console.
 *
 * Usage from DevTools:
 *
 *   await __previewCache.list()                  // all entries
 *   await __previewCache.get('<entryId>')        // one entry + blob
 *   await __previewCache.saveAs('<entryId>')     // download the webm
 *   await __previewCache.clear()                 // wipe the cache
 *
 * This module is a thin wrapper around the existing `previewCache`
 * singleton. It does not change the render pipeline; it only reads from
 * IndexedDB and the in-memory `persistShape`.
 */

import { getBlob, getAllEntries } from "../render/preview-cache/idb";
import { previewCache } from "../render/preview-cache/manager";
import type { PreviewCacheEntry } from "../render/preview-cache/types";

export interface PreviewCacheInspectorEntry {
  id: string;
  kind: "clip" | "segment";
  status: "fresh" | "stale";
  rootSequenceId: string;
  range: { from: number; to: number };
  blobBytes: number;
  compositionHash: string;
  // V1-only:
  clipId?: string;
  // V2-only:
  clips?: number;
  reason?: string;
  createdAt: number;
  lastValidAt: number;
}

export interface PreviewCacheInspectorDetail {
  entry: PreviewCacheEntry;
  blob: Blob | null;
  blobBytes: number;
  objectUrl: string | null;
}

export interface PreviewCacheInspector {
  list(): Promise<PreviewCacheInspectorEntry[]>;
  get(id: string): Promise<PreviewCacheInspectorDetail | null>;
  saveAs(id: string, filename?: string): Promise<boolean>;
  clear(): Promise<void>;
}

function summarize(e: PreviewCacheEntry): PreviewCacheInspectorEntry {
  const base: PreviewCacheInspectorEntry = {
    id: e.id,
    kind: e.kind,
    status: e.status,
    rootSequenceId: e.rootSequenceId,
    range: { from: e.startMs, to: e.endMs },
    blobBytes: 0, // filled in by the inspector
    compositionHash: e.compositionHash,
    reason: e.reason,
    createdAt: e.createdAt,
    lastValidAt: e.lastValidAt,
  };
  if (e.kind === "clip") {
    base.clipId = e.clipId;
  } else {
    base.clips = e.clipIds.length;
  }
  return base;
}

export function createPreviewCacheInspector(): PreviewCacheInspector {
  return {
    async list() {
      const idbEntries = await getAllEntries();
      const out: PreviewCacheInspectorEntry[] = [];
      for (const e of idbEntries) {
        const blob = await getBlob(e.blobKey);
        const s = summarize(e);
        s.blobBytes = blob?.size ?? 0;
        out.push(s);
      }
      out.sort((a, b) => b.createdAt - a.createdAt);
      return out;
    },

    async get(id) {
      const entry = await previewCache.getEntryById(id);
      if (!entry) return null;
      const blob = await getBlob(entry.blobKey);
      const objectUrl = blob != null ? URL.createObjectURL(blob) : null;
      return {
        entry,
        blob: blob ?? null,
        blobBytes: blob?.size ?? 0,
        objectUrl,
      };
    },

    async saveAs(id, filename) {
      const detail = await this.get(id);
      if (!detail || !detail.blob) {
        // eslint-disable-next-line no-console
        console.warn(
          `[preview-cache] saveAs: no blob for entry ${id} (entry missing or blob evicted)`,
        );
        return false;
      }
      const name =
        filename ?? `preview-cache-${detail.entry.kind}-${id}.webm`;
      const url = URL.createObjectURL(detail.blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = name;
      a.style.display = "none";
      document.body.appendChild(a);
      a.click();
      a.remove();
      // Give the browser a moment to start the download before revoking.
      setTimeout(() => URL.revokeObjectURL(url), 5000);
      // eslint-disable-next-line no-console
      console.log(
        `[preview-cache] saveAs: triggered download entry=${id} bytes=${detail.blobBytes} name=${name}`,
      );
      return true;
    },

    async clear() {
      await previewCache.clear();
      // eslint-disable-next-line no-console
      console.log("[preview-cache] clear: wiped all entries");
    },
  };
}

let installed = false;

/**
 * Attach the inspector to `window.__previewCache` if it isn't already.
 * Safe to call multiple times; subsequent calls are a no-op.
 */
export function installPreviewCacheInspector(): void {
  if (typeof window === "undefined") return;
  if (installed) return;
  installed = true;
  const inspector = createPreviewCacheInspector();
  (window as unknown as { __previewCache: PreviewCacheInspector }).__previewCache =
    inspector;
  // eslint-disable-next-line no-console
  console.log(
    "[preview-cache] inspector installed. Try: await __previewCache.list()",
  );
}