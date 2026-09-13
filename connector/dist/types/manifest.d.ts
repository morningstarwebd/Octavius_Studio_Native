/**
 * connector/src/types/manifest.ts
 *
 * Authoritative manifest schema — the glue between original media,
 * destination representations, and future round-trip reconciliation.
 */
import type { BakeType, Destination, Transfer } from "./transfer-plan.js";
export declare const MANIFEST_SCHEMA: "connector.manifest/1";
export interface ManifestConnectorBlock {
    schema: typeof MANIFEST_SCHEMA;
    generatedAt: string;
    generatedBy: string;
    runtimeVersion?: string;
    protocolVersion?: string;
    snapshotId: string;
    snapshotVersion: number;
}
export interface ManifestMediaEntry {
    mediaId: string;
    filename: string;
    packagePath: string;
    durationMs?: number;
    fps?: number;
    width?: number;
    height?: number;
    probe?: Record<string, unknown>;
}
export interface ManifestBakeEntry {
    bakeId: string;
    bakeType: BakeType;
    clipIds: string[];
    transitionIds: string[];
    windowMs: [number, number];
    handles: number;
    alpha: boolean;
    file: string;
    reasons: string[];
}
export interface ManifestObjectEntry {
    canonicalId: string;
    kind: "clip" | "transition";
    transfer: Transfer;
    bakeType?: BakeType;
    reason: string;
    detail: string;
    target: Destination;
    mediaId?: string;
    bakeId?: string;
}
export interface ManifestTextEntry {
    clipId: string;
    clipType: string;
    representation: "srt" | "baked" | "both";
    srtFile?: string;
    bakeId?: string;
}
export interface ConnectorManifest {
    connector: ManifestConnectorBlock;
    timeline: {
        projectId: string;
        name: string;
        fps: number;
        width: number;
        height: number;
        durationMs: number;
        totalFrames: number;
    };
    media: ManifestMediaEntry[];
    bakes: ManifestBakeEntry[];
    objects: ManifestObjectEntry[];
    text: ManifestTextEntry[];
    warnings: {
        code: string;
        objectId?: string;
        message: string;
        severity: string;
    }[];
    summary: {
        total: number;
        native: number;
        translate: number;
        baked: number;
        manual: number;
    };
    /** Reserved slots for future import reconciliation — never read in V1. */
    imports: Record<string, never>;
    exports: Record<Destination, {
        generatedAt: string;
    }>;
}
