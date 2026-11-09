// Split module entry point (mechanical restructure — public API unchanged).
﻿/**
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
export type {
	OPFSStorageHandle,
	MemoryPressureConfig,
	MemoryPressureState,
} from "./part_01";
export { opfsStorage } from "./part_02";
