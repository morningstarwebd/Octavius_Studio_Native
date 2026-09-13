/**
 * connector/src/index.ts
 *
 * Public API — the standalone connector link interface.
 *
 * Usage (browser):
 *   import { classify, buildPackage, assertPlanCoverage } from "@octavius/connector";
 *   const plan = classify(snapshot, { destination: "premiere" });
 *   const pkg = buildPackage(snapshot, plan);
 *
 * The caller (video-editor or native runtime) provides the ExportSnapshot.
 * The connector never imports from video-editor — it is fully standalone.
 */
export { MANIFEST_SCHEMA } from "./types/manifest.js";
// Classifier
export { classify } from "./classifier/classifier.js";
export { buildBakeGroups } from "./classifier/bake-groups.js";
// Writers
export { buildXmeml } from "./writers/xmeml-writer.js";
export { buildSrt } from "./writers/srt-writer.js";
export { buildManifest } from "./writers/manifest-writer.js";
// Package
export { buildPackage } from "./package/package-builder.js";
export { buildMediaMap } from "./package/media-map.js";
export { buildPrunedSnapshot, validateBakeIsolation } from "./package/bake-helpers.js";
// Utils
export { msToFrames, framesToMs, formatSrtTime, isNtscFps, xmemlTimebase } from "./utils/time.js";
export { escapeXml, tag, selfTag } from "./utils/xml.js";
export { assertPlanCoverage } from "./utils/validation.js";
export { sanitizeFilename, hashPrefix, mediaPackagePath, bakedPackagePath, packageRootName } from "./package/media-naming.js";
