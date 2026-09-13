/**
 * connector/src/writers/xmeml-writer.ts
 *
 * FCP7 XML (xmeml) v5 writer — the single interchange file that imports into
 * BOTH Premiere Pro and DaVinci Resolve.
 *
 * Consumes TransferPlan (not raw snapshot) so baked vs native vs translated
 * decisions are already resolved. In V1, baked clips are emitted as normal
 * clipitems whose file points at baked/R-XXX.mov.
 */
import type { ExportSnapshot } from "../types/snapshot.js";
import type { TransferPlan } from "../types/transfer-plan.js";
export interface XmemlOptions {
    /** Directory name that will hold the package's media folder (for pathurl). */
    mediaDir?: string;
    bakedDir?: string;
}
export declare function buildXmeml(snapshot: ExportSnapshot, plan: TransferPlan, opts?: XmemlOptions): string;
