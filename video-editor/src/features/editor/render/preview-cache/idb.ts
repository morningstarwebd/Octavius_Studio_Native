/**
 * preview-cache/idb.ts
 *
 * Tiny promise wrapper around IndexedDB. Two object stores:
 *  - `blobs`   (key: string)         -> Blob
 *  - `entries` (key: string)         -> PreviewCacheEntry
 *
 * The schema is created on first open and is versioned by the database
 * version. Future schema changes bump the version and migrate.
 *
 * We use raw `indexedDB` instead of `idb-keyval` because:
 *  - the existing `idb-keyval@6.2.2` install does not export `openDB`
 *    (only the simple key/value helpers).
 *  - we need two object stores with indexes, which keyval does not model.
 */

import {
  PREVIEW_CACHE_BLOBS_STORE,
  PREVIEW_CACHE_DB_NAME,
  PREVIEW_CACHE_ENTRIES_STORE,
  type PreviewCacheEntry,
} from "./types";

const DB_VERSION = 1;

let dbPromise: Promise<IDBDatabase> | null = null;

function openDb(): Promise<IDBDatabase> {
  if (dbPromise) return dbPromise;
  dbPromise = new Promise((resolve, reject) => {
    if (typeof indexedDB === "undefined") {
      reject(new Error("IndexedDB is not available"));
      return;
    }
    const req = indexedDB.open(PREVIEW_CACHE_DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(PREVIEW_CACHE_BLOBS_STORE)) {
        db.createObjectStore(PREVIEW_CACHE_BLOBS_STORE);
      }
      if (!db.objectStoreNames.contains(PREVIEW_CACHE_ENTRIES_STORE)) {
        const store = db.createObjectStore(PREVIEW_CACHE_ENTRIES_STORE, { keyPath: "id" });
        store.createIndex("kind", "kind", { unique: false });
        store.createIndex("clipId", "clipId", { unique: false });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error("Failed to open IndexedDB"));
    req.onblocked = () => reject(new Error("IndexedDB open blocked"));
  });
  return dbPromise;
}

function promisifyRequest<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

function promisifyTx(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error);
    tx.onabort = () => reject(tx.error ?? new Error("Transaction aborted"));
  });
}

export async function putBlob(key: string, blob: Blob): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_BLOBS_STORE, "readwrite");
  tx.objectStore(PREVIEW_CACHE_BLOBS_STORE).put(blob, key);
  await promisifyTx(tx);
}

export async function getBlob(key: string): Promise<Blob | null> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_BLOBS_STORE, "readonly");
  const result = await promisifyRequest(tx.objectStore(PREVIEW_CACHE_BLOBS_STORE).get(key));
  return (result as Blob | undefined) ?? null;
}

export async function deleteBlob(key: string): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_BLOBS_STORE, "readwrite");
  tx.objectStore(PREVIEW_CACHE_BLOBS_STORE).delete(key);
  await promisifyTx(tx);
}

export async function putEntry(entry: PreviewCacheEntry): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_ENTRIES_STORE, "readwrite");
  tx.objectStore(PREVIEW_CACHE_ENTRIES_STORE).put(entry);
  await promisifyTx(tx);
}

export async function getEntry(id: string): Promise<PreviewCacheEntry | null> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_ENTRIES_STORE, "readonly");
  const result = await promisifyRequest(tx.objectStore(PREVIEW_CACHE_ENTRIES_STORE).get(id));
  return (result as PreviewCacheEntry | undefined) ?? null;
}

export async function getAllEntries(): Promise<PreviewCacheEntry[]> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_ENTRIES_STORE, "readonly");
  const result = await promisifyRequest(tx.objectStore(PREVIEW_CACHE_ENTRIES_STORE).getAll());
  return (result as PreviewCacheEntry[]) ?? [];
}

export async function getEntriesByClipId(clipId: string): Promise<PreviewCacheEntry[]> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_ENTRIES_STORE, "readonly");
  const store = tx.objectStore(PREVIEW_CACHE_ENTRIES_STORE);
  const idx = store.index("clipId");
  const result = await promisifyRequest(idx.getAll(IDBKeyRange.only(clipId)));
  return (result as PreviewCacheEntry[]) ?? [];
}

export async function deleteEntry(id: string): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(PREVIEW_CACHE_ENTRIES_STORE, "readwrite");
  tx.objectStore(PREVIEW_CACHE_ENTRIES_STORE).delete(id);
  await promisifyTx(tx);
}

export async function clearAll(): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(
    [PREVIEW_CACHE_BLOBS_STORE, PREVIEW_CACHE_ENTRIES_STORE],
    "readwrite",
  );
  tx.objectStore(PREVIEW_CACHE_BLOBS_STORE).clear();
  tx.objectStore(PREVIEW_CACHE_ENTRIES_STORE).clear();
  await promisifyTx(tx);
}

export async function totalBytes(): Promise<number> {
  if (typeof navigator === "undefined" || !navigator.storage?.estimate) return 0;
  try {
    const est = await navigator.storage.estimate();
    return est.usage ?? 0;
  } catch {
    return 0;
  }
}
