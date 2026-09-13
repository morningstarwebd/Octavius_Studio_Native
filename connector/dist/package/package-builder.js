/**
 * connector/src/package/package-builder.ts
 *
 * Pure function: snapshot + TransferPlan → in-memory package file map.
 * The caller (video-editor or native runtime) is responsible for writing the
 * map to disk / zipping it. This keeps the connector free of Node/browser I/O.
 */
import { buildManifest } from "../writers/manifest-writer.js";
import { buildSrt } from "../writers/srt-writer.js";
import { buildXmeml } from "../writers/xmeml-writer.js";
export function buildPackage(snapshot, plan, opts = {}) {
    const xmeml = buildXmeml(snapshot, plan, { mediaDir: opts.mediaDir, bakedDir: opts.bakedDir });
    const srt = buildSrt(snapshot);
    const manifest = buildManifest(snapshot, plan, {
        connectorVersion: opts.connectorVersion,
        runtimeVersion: opts.runtimeVersion,
        protocolVersion: opts.protocolVersion,
    });
    const files = [
        { path: "project.xml", content: xmeml, mimeType: "application/xml" },
        { path: "manifest.json", content: JSON.stringify(manifest, null, 2), mimeType: "application/json" },
    ];
    if (srt.trim().length > 0) {
        files.push({ path: "captions.srt", content: srt, mimeType: "application/x-subrip" });
    }
    // Placeholder entries for media and baked files — the runtime / browser will
    // populate these with real bytes keyed by packagePath / file.
    // We emit the manifest's media/baked entries so the packager knows what to fetch.
    // No actual bytes are embedded here.
    const summaryLines = [
        `${manifest.summary.total} clips analyzed`,
        `${manifest.summary.native} native`,
        `${manifest.summary.translate} translated`,
        `${manifest.summary.baked} baked`,
        `${manifest.summary.manual} manual`,
    ];
    if (plan.textPlans.length > 0) {
        summaryLines.push(`${plan.textPlans.length} text/caption objects`);
    }
    if (plan.bakeGroups.length > 0) {
        for (const g of plan.bakeGroups) {
            summaryLines.push(`Bake ${g.id}: ${g.clipIds.length} clip(s), ${g.bakeType}, ${g.reasons.join(", ")}`);
        }
    }
    if (plan.warnings.length > 0) {
        summaryLines.push(`${plan.warnings.length} warning(s)`);
    }
    const safeName = (snapshot.name || "project").replace(/[^a-zA-Z0-9._-]/g, "_").slice(0, 40) || "project";
    const rootName = `${safeName}_${snapshot.id.slice(0, 6)}_${new Date().toISOString().slice(0, 10)}`;
    return { files, manifest, xmeml, srt, summaryLines, rootName };
}
