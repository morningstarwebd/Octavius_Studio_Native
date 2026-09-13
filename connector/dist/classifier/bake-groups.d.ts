/**
 * connector/src/classifier/bake-groups.ts
 *
 * Overlap-merge bake decisions into BakeGroups.
 */
import type { BakeGroup, BakeType } from "../types/transfer-plan.js";
export interface BakeCandidate {
    id: string;
    kind: "clip" | "transition";
    bakeType: BakeType;
    windowMs: [number, number];
    reasons: string[];
    alpha: boolean;
}
export declare function buildBakeGroups(candidates: BakeCandidate[], defaultHandles: number): BakeGroup[];
