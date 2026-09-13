/**
 * connector/src/package/package-builder.ts
 *
 * Pure function: snapshot + TransferPlan → in-memory package file map.
 * The caller (video-editor or native runtime) is responsible for writing the
 * map to disk / zipping it. This keeps the connector free of Node/browser I/O.
 */
import type { ExportSnapshot } from "../types/snapshot.js";
import type { TransferPlan } from "../types/transfer-plan.js";
import type { ConnectorManifest } from "../types/manifest.js";
export interface PackageFile {
    path: string;
    content: string | Uint8Array;
    mimeType: string;
}
export interface PackageOptions {
    connectorVersion?: string;
    runtimeVersion?: string;
    protocolVersion?: string;
    mediaDir?: string;
    bakedDir?: string;
}
export interface ConnectorPackage {
    /** Top-level files: project.xml, captions.srt, manifest.json */
    files: PackageFile[];
    manifest: ConnectorManifest;
    xmeml: string;
    srt: string;
    /** Human-readable export summary lines (for progress UI). */
    summaryLines: string[];
    /** Stable root folder name for the zip. */
    rootName: string;
}
export declare function buildPackage(snapshot: ExportSnapshot, plan: TransferPlan, opts?: PackageOptions): ConnectorPackage;
