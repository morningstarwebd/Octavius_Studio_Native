/**
 * connector/src/package/bake-helpers.ts
 *
 * Builds a pruned ExportSnapshot for a single BakeGroup.
 * Only clips/transitions that belong to the group survive; the
 * snapshot is trimmed to the bake window and, when alpha=true,
 * the background is forced to transparent so the renderer emits
 * RGBA with alpha preserved.
 *
 * This is the sole place where bake isolation happens — no second
 * renderer, just the same snapshot shape fed to the existing pipeline.
 */
import type { ExportSnapshot } from "../types/snapshot.js";
import type { BakeGroup } from "../types/transfer-plan.js";
export interface PrunedSnapshot extends ExportSnapshot {
    /** Original snapshot id for traceability */
    prunedFrom: string;
    bakeGroupId: string;
}
export declare function buildPrunedSnapshot(snapshot: ExportSnapshot, group: BakeGroup): PrunedSnapshot;
/**
 * Validate that a bake group does not accidentally flatten underlying media.
 * Returns a warning if the group contains a FULL_COMPOSITE_BAKE that
 * includes clips that could have stayed native. Callers can surface
 * this to the manifest warnings.
 */
export declare function validateBakeIsolation(snapshot: ExportSnapshot, group: BakeGroup): string | null;
