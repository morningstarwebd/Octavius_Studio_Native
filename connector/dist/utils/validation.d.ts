import type { ExportSnapshot } from "../types/snapshot.js";
import type { TransferPlan } from "../types/transfer-plan.js";
/** Assert that every snapshot object has exactly one TransferDecision. */
export declare function assertPlanCoverage(snapshot: ExportSnapshot, plan: TransferPlan): void;
