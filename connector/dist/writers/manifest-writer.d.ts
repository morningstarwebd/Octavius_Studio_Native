/**
 * connector/src/writers/manifest-writer.ts
 *
 * Builds the authoritative ConnectorManifest from snapshot + TransferPlan.
 */
import type { ExportSnapshot } from "../types/snapshot.js";
import type { TransferPlan } from "../types/transfer-plan.js";
import type { ConnectorManifest } from "../types/manifest.js";
export interface ManifestOptions {
    connectorVersion?: string;
    runtimeVersion?: string;
    protocolVersion?: string;
}
export declare function buildManifest(snapshot: ExportSnapshot, plan: TransferPlan, opts?: ManifestOptions): ConnectorManifest;
