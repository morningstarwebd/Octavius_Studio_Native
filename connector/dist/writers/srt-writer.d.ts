/**
 * connector/src/writers/srt-writer.ts
 *
 * SRT generation — ONLY from caption clips (subtitle group).
 * Text/motion-graphic clips are NOT included (they are baked visually).
 */
import type { ExportSnapshot } from "../types/snapshot.js";
export interface SrtOptions {
    /** If true, include word-level cue splitting (each caption word as cue) — not used in V1. */
    wordLevel?: boolean;
}
export declare function buildSrt(snapshot: ExportSnapshot, _opts?: SrtOptions): string;
