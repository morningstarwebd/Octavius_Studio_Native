"use client";

/**
 * editor/interchange/adapter.ts
 *
 * Thin adapter — bridges editor snapshot → standalone connector.
 * Keeps the connector (root/connector) authoritative; this file only
 * wires it into the editor's download/zip flow.
 *
 * M2: two-path flow — runtime package (media included) preferred,
 * client-side zip (XML+SRT+manifest) fallback when runtime absent.
 */

import { createExportSnapshot } from "../render/export/snapshot";
import type { ExportSnapshot as EditorSnapshot } from "../render/export/types";

type ConnectorModule = typeof import("@octavius/connector");

async function loadConnector(): Promise<ConnectorModule> {
  return await import("@octavius/connector");
}

export interface ConnectorExportOptions {
  destination: "premiere" | "resolve";
  handles?: number;
}

export interface ConnectorExportResult {
  xmeml: string;
  srt: string;
  manifestJson: string;
  summaryLines: string[];
  rootName: string;
  zipBlob: Blob;
  zipFilename: string;
  /** When package was built by native runtime, the direct download URL. */
  downloadUrl?: string;
  /** How the package was built. */
  mode: "runtime" | "client";
}

async function buildClientZip(
  pkg: import("@octavius/connector").ConnectorPackage,
  destination: string,
): Promise<{ blob: Blob; filename: string }> {
  const JSZip = (await import("jszip")).default;
  const zip = new JSZip();
  const root = pkg.rootName;
  for (const f of pkg.files) {
    const content = typeof f.content === "string" ? f.content : new TextDecoder().decode(f.content as Uint8Array);
    zip.file(`${root}/${f.path}`, content);
  }
  zip.file(
    `${root}/README.txt`,
    [
      `Octavius Connector Package — ${destination === "premiere" ? "Premiere Pro" : "DaVinci Resolve"}`,
      `Generated: ${new Date().toISOString()}`,
      `Timeline: ${pkg.manifest.timeline.name} (${pkg.manifest.timeline.fps} fps, ${pkg.manifest.timeline.width}x${pkg.manifest.timeline.height})`,
      ``,
      `To import:`,
      `  Premiere Pro: File → Import → select project.xml → relink media to the media/ folder`,
      `  Resolve:      File → Import AAF/EDL/XML → select project.xml → set media search to media/`,
      ``,
      ...pkg.summaryLines.map((l) => `  ${l}`),
      ``,
      `For rendered text/effects, the baked/ folder will contain ProRes 4444 alpha MOVs`,
      `once the native runtime bake (M3) is complete. Until then, baked items are`,
      `flagged in manifest.json and require manual attention in the NLE.`,
    ].join("\n"),
  );
  const blob = await zip.generateAsync({ type: "blob", compression: "DEFLATE" });
  return { blob, filename: `${root}.zip` };
}

export async function runConnectorExport(
  opts: ConnectorExportOptions,
): Promise<ConnectorExportResult> {
  const editorSnapshot = createExportSnapshot() as unknown as EditorSnapshot;
  let snapshotForConnector = editorSnapshot as unknown as import("@octavius/connector").ExportSnapshot;

  const connector = await loadConnector();

  // ── Try to stage assets via native runtime (M2) ─────────────────
  let staged: import("./runtime-client").StageResult | null = null;
  let runtimeAvailable = false;
  try {
    const { isPackageRuntimeAvailable } = await import("./runtime-client");
    runtimeAvailable = await isPackageRuntimeAvailable();
  } catch {
    runtimeAvailable = false;
  }

  if (runtimeAvailable) {
    try {
      const { stageConnectorAssets } = await import("./runtime-client");
      staged = await stageConnectorAssets(snapshotForConnector as unknown as unknown, (msg) => {
        console.log(`[connector] ${msg}`);
      });
      // Enriched snapshot has blob: → runtime://sha256: so mediaMap finds hashes
      snapshotForConnector = staged.enrichedSnapshot as unknown as import("@octavius/connector").ExportSnapshot;
    } catch (e) {
      console.warn("[connector] stage failed, falling back to client zip", e);
      staged = null;
    }
  }

  const plan = connector.classify(snapshotForConnector, {
    destination: opts.destination,
    handles: opts.handles,
  });

  // ── M3: bake groups → pruned snapshots → bake jobs (isolated renders) ─
  // Each group is rendered in isolation over transparent background — no flattening
  // of V1 underlying media unless FULL_COMPOSITE_BAKE genuinely required.
  if (runtimeAvailable && plan.bakeGroups.length > 0) {
    try {
      const { submitBakeJob } = await import("./runtime-client");
      for (const group of plan.bakeGroups) {
        const pruned = connector.buildPrunedSnapshot(
          snapshotForConnector as unknown as import("@octavius/connector").ExportSnapshot,
          group as unknown as import("@octavius/connector").BakeGroup,
        ) as unknown as Record<string, unknown>;
        const bakeJobId = (globalThis.crypto as Crypto)?.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
        const prunedWidth = (pruned["width"] as number) ?? snapshotForConnector.width;
        const prunedHeight = (pruned["height"] as number) ?? snapshotForConnector.height;
        const prunedFps = (pruned["fps"] as number) ?? snapshotForConnector.fps;
        const bakeSubmit = {
          type: "connector_bake_submit" as const,
          job_id: bakeJobId,
          schema_version: 1,
          snapshot: pruned,
          bake_settings: {
            bake_id: group.id,
            width: prunedWidth,
            height: prunedHeight,
            fps: prunedFps,
            window_ms: group.windowMs as [number, number],
            handles: group.handles,
            alpha: group.alpha,
            codec: "prores4444" as const,
          },
        };
        console.log(`[connector] submitting bake ${group.id} (${group.bakeType}) window=${group.windowMs} alpha=${group.alpha}`);
        const res = await submitBakeJob(bakeSubmit as unknown as Parameters<typeof submitBakeJob>[0], (msg) => console.log(`[connector] ${msg}`));
        console.log(`[connector] bake ${group.id} completed → ${res.downloadUrl}`);
      }
    } catch (e) {
      console.warn("[connector] bake jobs failed — package will be built without baked visuals (manifest will indicate missing)", e);
    }
  }

  const pkg = connector.buildPackage(snapshotForConnector, plan);

  // ── Try runtime package job (media + baked included) ───────────
  if (runtimeAvailable && staged) {
    try {
      const { submitPackageJob } = await import("./runtime-client");
      const jobId = (globalThis.crypto as Crypto)?.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
      const submit = {
        type: "connector_package_submit" as const,
        job_id: jobId,
        schema_version: 1,
        manifest: pkg.manifest as unknown as Record<string, unknown>,
        xmeml: pkg.xmeml,
        srt: pkg.srt,
        asset_ids: staged.assetIds,
        package_name: pkg.rootName,
      };
      const res = await submitPackageJob(submit as unknown as Parameters<typeof submitPackageJob>[0], (msg) => console.log(`[connector] ${msg}`));
      const resp = await fetch(res.downloadUrl);
      if (!resp.ok) throw new Error(`Failed to fetch package: ${resp.status} ${resp.statusText}`);
      const zipBlob = await resp.blob();
      return {
        xmeml: pkg.xmeml,
        srt: pkg.srt,
        manifestJson: JSON.stringify(pkg.manifest, null, 2),
        summaryLines: pkg.summaryLines,
        rootName: pkg.rootName,
        zipBlob,
        zipFilename: `${pkg.rootName}.zip`,
        downloadUrl: res.downloadUrl,
        mode: "runtime",
      };
    } catch (e) {
      console.warn("[connector] runtime package failed, falling back to client zip", e);
    }
  }

  // ── Fallback: client-side zip (XML+SRT+manifest only) ───────────
  const { blob, filename } = await buildClientZip(pkg, opts.destination);
  return {
    xmeml: pkg.xmeml,
    srt: pkg.srt,
    manifestJson: JSON.stringify(pkg.manifest, null, 2),
    summaryLines: pkg.summaryLines,
    rootName: pkg.rootName,
    zipBlob: blob,
    zipFilename: filename,
    mode: "client",
  };
}

export async function downloadConnectorPackage(result: ConnectorExportResult): Promise<void> {
  // If we have a direct downloadUrl from runtime, prefer it (avoids re-creating object URL for large zip)
  if (result.downloadUrl) {
    const a = document.createElement("a");
    a.href = result.downloadUrl;
    a.download = result.zipFilename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    return;
  }
  const url = URL.createObjectURL(result.zipBlob);
  const a = document.createElement("a");
  a.href = url;
  a.download = result.zipFilename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60_000);
}

export async function buildConnectorDiagnostics(): Promise<{
  planSummary: string[];
  xmemlPreview: string;
  srtPreview: string;
}> {
  const editorSnapshot = createExportSnapshot() as unknown as EditorSnapshot;
  const snapshotForConnector = editorSnapshot as unknown as import("@octavius/connector").ExportSnapshot;
  const connector = await loadConnector();
  const plan = connector.classify(snapshotForConnector, { destination: "premiere" });
  const pkg = connector.buildPackage(snapshotForConnector, plan);
  return {
    planSummary: pkg.summaryLines,
    xmemlPreview: pkg.xmeml.slice(0, 4000),
    srtPreview: pkg.srt.slice(0, 2000),
  };
}
