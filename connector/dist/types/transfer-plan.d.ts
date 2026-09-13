/**
 * connector/src/types/transfer-plan.ts
 *
 * TransferPlan — the conceptual center between ExportSnapshot and all
 * destination writers. Every object in the snapshot gets exactly one decision;
 * the writers consume TransferPlan, not the raw snapshot.
 */
export type Destination = "premiere" | "resolve";
export type Transfer = "NATIVE" | "TRANSLATE" | "BAKE" | "MANUAL";
export type BakeType = "CLIP_BAKE" | "TRANSITION_BAKE" | "OVERLAY_BAKE" | "FULL_COMPOSITE_BAKE";
export type Confidence = "deterministic" | "approximate";
export interface TransferDecision {
    objectId: string;
    /** For clip objects: the clip id. For transitions: the transition id. */
    objectKind: "clip" | "transition" | "marker";
    transfer: Transfer;
    /** Only for BAKE. */
    bakeType?: BakeType;
    /** Machine-readable reason for debugging/manifest. */
    reason: string;
    /** Human-readable detail for the export summary. */
    detail: string;
    confidence: Confidence;
    target: Destination;
    /** Present when transfer === BAKE. */
    bakeGroupId?: string;
}
export interface BakeGroup {
    id: string;
    bakeType: BakeType;
    /** Clip ids that must be rendered together (overlap-merged). */
    clipIds: string[];
    /** Transition ids that belong to this group (TRANSITION_BAKE only). */
    transitionIds: string[];
    /** Timeline window [from, to) in milliseconds. */
    windowMs: [number, number];
    /** Handles in frames to extend the render (24 default). */
    handles: number;
    /** Whether the render needs an alpha channel. */
    alpha: boolean;
    /** Collected reasons (deduplicated). */
    reasons: string[];
}
export type TextRepresentationKind = "srt" | "baked" | "both";
export interface TextPlan {
    clipId: string;
    clipType: "caption" | "text" | "motion-graphic";
    representation: TextRepresentationKind;
    reason: string;
}
export interface TransferWarning {
    code: string;
    objectId?: string;
    message: string;
    severity: "info" | "warning" | "error";
}
export interface TransferPlan {
    destination: Destination;
    fps: number;
    width: number;
    height: number;
    durationMs: number;
    totalFrames: number;
    /** Every object decision — coverage invariant: one per snapshot object. */
    objects: TransferDecision[];
    /** Native + translate ids — convenience views. */
    nativeIds: string[];
    translatedIds: string[];
    bakedIds: string[];
    manualIds: string[];
    /** Bake groups (overlap-merged). */
    bakeGroups: BakeGroup[];
    /** Text/caption dual-representation decisions. */
    textPlans: TextPlan[];
    warnings: TransferWarning[];
    /** Summary counters (for UX). */
    summary: {
        total: number;
        native: number;
        translate: number;
        baked: number;
        manual: number;
    };
}
