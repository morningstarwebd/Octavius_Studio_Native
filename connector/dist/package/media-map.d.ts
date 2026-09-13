/**
 * connector/src/package/media-map.ts
 *
 * Sole source of truth for media packaging paths.
 * Every file is always `media/<hash8>_<sanitized basename>` — SHA-256 is
 * the canonical identity; packagePath is the physical representation.
 */
import type { ExportSnapshot } from "../types/snapshot.js";
export interface MediaMapEntry {
    mediaId: string;
    filename: string;
    packagePath: string;
    probe?: Record<string, unknown>;
    clipIds: string[];
}
export interface MediaMap {
    byMediaId: Map<string, MediaMapEntry>;
    byClipId: Map<string, MediaMapEntry>;
    list: MediaMapEntry[];
}
export declare function buildMediaMap(snapshot: ExportSnapshot): MediaMap;
