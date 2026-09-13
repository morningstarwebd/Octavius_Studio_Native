/**
 * connector/src/types/manifest.ts
 *
 * Authoritative manifest schema — the glue between original media,
 * destination representations, and future round-trip reconciliation.
 */

import type { BakeType, Destination, Transfer } from "./transfer-plan.js";

export const MANIFEST_SCHEMA = "connector.manifest/1" as const;

export interface ManifestConnectorBlock {
  schema: typeof MANIFEST_SCHEMA;
  generatedAt: string; // ISO 8601
  generatedBy: string; // "octavius-connector@0.1.0"
  runtimeVersion?: string;
  protocolVersion?: string;
  snapshotId: string;
  snapshotVersion: number;
}

export interface ManifestMediaEntry {
  mediaId: string; // sha256:...
  filename: string; // original basename
  packagePath: string; // media/<hash8>_<filename>
  durationMs?: number;
  fps?: number;
  width?: number;
  height?: number;
  probe?: Record<string, unknown>;
}

export interface ManifestBakeEntry {
  bakeId: string; // R-001
  bakeType: BakeType;
  clipIds: string[];
  transitionIds: string[];
  windowMs: [number, number];
  handles: number;
  alpha: boolean;
  file: string; // baked/R-001.mov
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
  srtFile?: string; // captions.srt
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
  warnings: { code: string; objectId?: string; message: string; severity: string }[];
  summary: {
    total: number;
    native: number;
    translate: number;
    baked: number;
    manual: number;
  };
  /** Reserved slots for future import reconciliation — never read in V1. */
  imports: Record<string, never>;
  exports: Record<Destination, { generatedAt: string }>;
}
