/**
 * connector/src/writers/manifest-writer.ts
 *
 * Builds the authoritative ConnectorManifest from snapshot + TransferPlan.
 */

import type { ExportSnapshot } from "../types/snapshot.js";
import type { TransferPlan } from "../types/transfer-plan.js";
import type { ConnectorManifest, ManifestMediaEntry, ManifestBakeEntry } from "../types/manifest.js";
import { MANIFEST_SCHEMA } from "../types/manifest.js";
import { buildMediaMap } from "../package/media-map.js";

export interface ManifestOptions {
  connectorVersion?: string;
  runtimeVersion?: string;
  protocolVersion?: string;
}

const CONNECTOR_VERSION = "0.1.0";

export function buildManifest(
  snapshot: ExportSnapshot,
  plan: TransferPlan,
  opts: ManifestOptions = {},
): ConnectorManifest {
  const now = new Date().toISOString();
  const clipById = new Map(snapshot.clips.map((c) => [c.id, c] as const));

  // ── Media entries — single source of truth (always hash-prefixed) ──
  const mediaMap = buildMediaMap(snapshot);
  // Enrich with durationMs/fps from a representative clip per mediaId
  const clipByMedia = new Map<string, ExportSnapshot["clips"][number]>();
  for (const clip of snapshot.clips) {
    const entry = mediaMap.byClipId.get(clip.id);
    if (entry && !clipByMedia.has(entry.mediaId)) clipByMedia.set(entry.mediaId, clip);
  }
  const manifestMedia: ManifestMediaEntry[] = mediaMap.list.map((e) => {
    const rep = clipByMedia.get(e.mediaId);
    return {
      mediaId: e.mediaId,
      filename: e.filename,
      packagePath: e.packagePath,
      durationMs: rep?.sourceDuration ? rep.sourceDuration * 1000 : undefined,
      fps: rep?.sourceFps,
      probe: e.probe,
    };
  });

  // Also map baked file package paths
  const bakes: ManifestBakeEntry[] = plan.bakeGroups.map((g) => ({
    bakeId: g.id,
    bakeType: g.bakeType,
    clipIds: g.clipIds,
    transitionIds: g.transitionIds,
    windowMs: g.windowMs,
    handles: g.handles,
    alpha: g.alpha,
    file: `baked/${g.id}.mov`,
    reasons: g.reasons,
  }));

  // ── Objects ──────────────────────────────────────────────────────
  const objects = plan.objects.map((d) => {
    const mediaEntry = mediaMap.byClipId.get(d.objectId);
    return {
      canonicalId: d.objectId,
      kind: d.objectKind,
      transfer: d.transfer,
      bakeType: d.bakeType,
      reason: d.reason,
      detail: d.detail,
      target: d.target,
      mediaId: mediaEntry?.mediaId,
      bakeId: d.bakeGroupId,
    } as ConnectorManifest["objects"][number];
  });

  // ── Text ─────────────────────────────────────────────────────────
  const text = plan.textPlans.map((t) => ({
    clipId: t.clipId,
    clipType: t.clipType,
    representation: t.representation,
    srtFile: t.representation === "srt" || t.representation === "both" ? "captions.srt" : undefined,
    bakeId: t.representation === "baked" || t.representation === "both" ? plan.objects.find((d) => d.objectId === t.clipId)?.bakeGroupId : undefined,
  }));

  return {
    connector: {
      schema: MANIFEST_SCHEMA,
      generatedAt: now,
      generatedBy: `octavius-connector@${opts.connectorVersion ?? CONNECTOR_VERSION}`,
      runtimeVersion: opts.runtimeVersion,
      protocolVersion: opts.protocolVersion,
      snapshotId: snapshot.id,
      snapshotVersion: snapshot.version,
    },
    timeline: {
      projectId: snapshot.id,
      name: snapshot.name,
      fps: snapshot.fps,
      width: snapshot.width,
      height: snapshot.height,
      durationMs: snapshot.durationMs,
      totalFrames: snapshot.totalFrames,
    },
    media: manifestMedia,
    bakes,
    objects,
    text,
    warnings: plan.warnings.map((w) => ({ code: w.code, objectId: w.objectId, message: w.message, severity: w.severity })),
    summary: plan.summary,
    imports: {} as Record<string, never>,
    exports: {
      premiere: { generatedAt: now },
      resolve: { generatedAt: now },
    } as ConnectorManifest["exports"],
  };
}
