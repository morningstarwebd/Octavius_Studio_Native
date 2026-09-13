/**
 * connector/src/classifier/classifier.ts
 *
 * Pure function: ExportSnapshot → TransferPlan
 * Every object gets exactly one TransferDecision with a reasoned audit trail.
 */
import type { ExportSnapshot } from "../types/snapshot.js";
import type { Destination, TransferPlan } from "../types/transfer-plan.js";
export interface ClassifyOptions {
    destination: Destination;
    handles?: number;
}
export declare function classify(snapshot: ExportSnapshot, opts: ClassifyOptions): TransferPlan;
