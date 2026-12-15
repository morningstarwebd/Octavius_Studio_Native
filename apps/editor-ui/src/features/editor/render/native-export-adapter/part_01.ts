// Part 1 of the split module (mechanical; logic unchanged).
import { convertSnapshot } from "./part_02";
import type { ExportSnapshot } from "../export/types";


export const SCHEMA_VERSION = 1;
export const CONNECT_TIMEOUT_MS = 2000;
export const HANDSHAKE_TIMEOUT_MS = 5000;

// ─── Port configuration ─────────────────────────────────────────────────────

export function getRuntimePort(): number {
  const params = new URLSearchParams(window.location.search);
  const port = params.get("runtime_port");
  if (port) {
    const parsed = parseInt(port, 10);
    if (!isNaN(parsed) && parsed > 0 && parsed <= 65535) return parsed;
  }
  return 9876;
}

export function getRuntimeWsUrl(): string {
  return `ws://127.0.0.1:${getRuntimePort()}`;
}

export function getRuntimeHttpUrl(): string {
  return `http://127.0.0.1:${getRuntimePort() + 1}`;
}

// ─── Asset upload + SHA-256 caching ──────────────────────────────────────────

/** Maps blob URL → runtime://sha256:{hash} (session-scoped cache) */
export const assetCache = new Map<string, string>();

/**
 * Build identity label of the runtime serving the current export
 * (e.g. "Runtime v0.1.0 build a1b2c3d compiled 2026-08-31 04:53 UTC").
 * Read by the export progress modal so a stale binary is visible in the UI.
 */
export let runtimeBuildLabel = "";
export function getRuntimeBuildLabel(): string {
  return runtimeBuildLabel;
}
export function setRuntimeBuildLabel(label: string): void {
  runtimeBuildLabel = label;
}

export async function computeFileHash(data: ArrayBuffer): Promise<string> {
  const hashBuffer = await crypto.subtle.digest("SHA-256", data);
  const hashArray = new Uint8Array(hashBuffer);
  return Array.from(hashArray)
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}

/**
 * Verify that a runtime:// URI still has a staged asset on the runtime.
 * Returns true if the asset exists, false otherwise.
 */
export async function checkAssetExists(runtimeUri: string): Promise<boolean> {
  // Extract hash from runtime://sha256:{hash}
  const match = runtimeUri.match(/^runtime:\/\/sha256:([a-f0-9]+)$/);
  if (!match) {
    console.warn(`[CACHE] Cannot parse runtime URI: ${runtimeUri}`);
    return false;
  }
  const hash = match[1];

  const httpUrl = getRuntimeHttpUrl();
  try {
    const resp = await fetch(`${httpUrl}/check-asset`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ hash }),
    });
    if (!resp.ok) {
      console.warn(`[CACHE] /check-asset returned ${resp.status} for ${hash.slice(0, 12)}`);
      return false;
    }
    const data = await resp.json();
    return data.exists === true;
  } catch (e) {
    console.warn(`[CACHE] /check-asset failed: ${e instanceof Error ? e.message : e}`);
    return false;
  }
}

export async function uploadAsset(
  blobUrl: string,
  onProgress?: (msg: string) => void,
): Promise<string> {
  // Check cache with verification (self-healing)
  const cached = assetCache.get(blobUrl);
  if (cached) {
    console.log(`[CACHE] lookup blob=${blobUrl.slice(0, 50)} hit=${cached.slice(0, 30)}`);
    console.log(`[CACHE] verifying runtime=${cached.slice(0, 30)}`);
    const exists = await checkAssetExists(cached);
    if (exists) {
      console.log(`[CACHE] runtime exists — returning cached URI`);
      return cached;
    }
    console.log(`[CACHE] runtime missing — deleting stale mapping`);
    assetCache.delete(blobUrl);
  } else {
    console.log(`[CACHE] lookup blob=${blobUrl.slice(0, 50)} miss`);
  }

  // Fetch blob from browser memory
  onProgress?.(`Uploading asset...`);
  let response: Response;
  try {
    response = await fetch(blobUrl);
  } catch (e) {
    throw new Error(`Failed to fetch blob URL ${blobUrl.slice(0, 50)}: ${e instanceof Error ? e.message : e}`);
  }
  let blob: Blob;
  try {
    blob = await response.blob();
  } catch (e) {
    throw new Error(`Failed to decode blob from ${blobUrl.slice(0, 50)}: ${e instanceof Error ? e.message : e}`);
  }
  let arrayBuffer: ArrayBuffer;
  try {
    arrayBuffer = await blob.arrayBuffer();
  } catch (e) {
    throw new Error(`Failed to read array buffer: ${e instanceof Error ? e.message : e}`);
  }

  // Compute SHA-256
  const hash = await computeFileHash(arrayBuffer);

  // Check with runtime if already exists
  const httpUrl = getRuntimeHttpUrl();
  try {
    const checkResp = await fetch(`${httpUrl}/check-asset`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ hash }),
    });
    if (!checkResp.ok) {
      console.warn(`[UPLOAD] /check-asset returned ${checkResp.status} — proceeding with upload`);
    } else {
      const checkData = await checkResp.json();
      if (checkData.exists && checkData.runtime_id) {
        assetCache.set(blobUrl, checkData.runtime_id);
        return checkData.runtime_id;
      }
    }
  } catch (e) {
    console.warn(`[UPLOAD] /check-asset failed (${e instanceof Error ? e.message : e}) — proceeding with upload`);
  }

  // Upload to runtime
  const formData = new FormData();
  const file = new File([arrayBuffer], hash, { type: blob.type || "application/octet-stream" });
  formData.append("file", file);

  const startTime = performance.now();
  const hashShort = hash.slice(0, 12);
  console.log(`[UPLOAD][${hashShort}] Starting POST /import (${file.size} bytes)`);
  let importResp: Response;
  try {
    importResp = await fetch(`${httpUrl}/import`, {
      method: "POST",
      body: formData,
    });
    const duration = performance.now() - startTime;
    if (!importResp.ok) {
      // Log response body for non-2xx responses
      let bodyText = "(unavailable)";
      try {
        bodyText = await importResp.text();
      } catch { /* ignore */ }
      console.error(
        `[UPLOAD][${hashShort}] Response: HTTP ${importResp.status} (${duration.toFixed(0)}ms) — body: ${bodyText.slice(0, 500)}`,
      );
      throw new Error(`Asset import failed: HTTP ${importResp.status} — ${bodyText.slice(0, 200)}`);
    }
    console.log(`[UPLOAD][${hashShort}] Response: HTTP ${importResp.status} (${duration.toFixed(0)}ms)`);
  } catch (e) {
    const duration = performance.now() - startTime;
    console.error(`[UPLOAD][${hashShort}] Fetch rejected after ${duration.toFixed(0)}ms — ${e instanceof Error ? e.message : e}`);
    throw new Error(`Failed to POST /import to ${httpUrl}: ${e instanceof Error ? e.message : e}`);
  }

  let importData: any;
  try {
    importData = await importResp.json();
  } catch (e) {
    throw new Error(`Failed to parse /import response: ${e instanceof Error ? e.message : e}`);
  }

  const runtimeId: string = importData.runtime_id;
  assetCache.set(blobUrl, runtimeId);
  return runtimeId;
}

/**
 * Collect all blob: URLs from a clip and its merged children (recursive).
 */
/**
 * A clip source the webview can fetch and stage to the runtime.
 *
 * Native-only import writes asset-protocol URLs (`http://asset.localhost/…`,
 * the retired `asset://…` spellings) into `details.src`; the legacy `blob:`
 * rows they replaced are still collected so old snapshots keep exporting.
 */
export function isStagableSource(src: string): boolean {
  if (src.startsWith("blob:")) return true;
  if (src.startsWith("http://asset.localhost/")) return true;
  if (src.startsWith("https://asset.localhost/")) return true;
  if (src.startsWith("asset://")) return true;
  return false;
}

export function collectBlobUrls(clip: ConvertibleClip, set: Set<string>): void {
  const src = clip.details?.src;
  if (typeof src === "string" && isStagableSource(src)) {
    set.add(src);
  }
  if (clip.mergedClipData) {
    for (const child of clip.mergedClipData) {
      collectBlobUrls(child, set);
    }
  }
}

/**
 * Walk snapshot clips, find webview-fetchable sources in details.src
 * (`blob:` legacy rows and native asset-protocol URLs alike),
 * upload each to the runtime, and return a mapping.
 */
export async function uploadAllAssets(
  snapshot: ExportSnapshot,
  onProgress?: (msg: string) => void,
): Promise<Map<string, string>> {
  const blobUrls = new Set<string>();

  for (const clip of snapshot.clips) {
    collectBlobUrls(clip as ConvertibleClip, blobUrls);
  }

  if (blobUrls.size === 0) return new Map();

  const mapping = new Map<string, string>();
  let i = 0;
  for (const url of blobUrls) {
    i++;
    onProgress?.(`Uploading asset ${i}/${blobUrls.size}...`);
    const runtimeId = await uploadAsset(url, onProgress);
    mapping.set(url, runtimeId);
  }
  return mapping;
}

/**
 * Recursively replace blob: URLs with runtime:// IDs in a converted clip tree.
 */
export function replaceClipBlobUrls(clip: Record<string, unknown>, mapping: Map<string, string>): void {
  const details = clip.details as Record<string, unknown> | undefined;
  if (details?.src && typeof details.src === "string" && mapping.has(details.src)) {
    details.src = mapping.get(details.src);
  }
  const merged = clip.merged_clip_data as Record<string, unknown>[] | null | undefined;
  if (merged) {
    for (const child of merged) {
      replaceClipBlobUrls(child, mapping);
    }
  }
}

/**
 * Deep-clone snapshot and replace all blob: URLs in clip details with runtime:// IDs.
 */
export function replaceBlobUrls(snapshot: ExportSnapshot, mapping: Map<string, string>): unknown {
  const converted = convertSnapshot(snapshot) as Record<string, unknown>;

  const clips = converted.clips as Record<string, unknown>[];
  for (const clip of clips) {
    replaceClipBlobUrls(clip, mapping);
  }

  return converted;
}

// ─── Protocol types (snake_case for Rust) ────────────────────────────────────

export interface HelloMsg {
  type: "hello";
}

export interface HelloOkMsg {
  type: "hello_ok";
  session_id: string;
  instance_id: string;
  runtime_version: string;
  protocol_version: string;
  capabilities: string[];
  supported_schemas: number[];
  status: string | { state: "degraded"; reason: string } | { state: "unavailable"; reason: string };
  /** Build identity (git short hash) of the serving binary — staleness detector. */
  build_id?: string;
  /** Unix epoch seconds when the serving binary was compiled. */
  build_timestamp?: number;
}

export interface HelloFailedMsg {
  type: "hello_failed";
  reason: string;
  message: string;
  required_update: boolean;
}

export interface ExportSubmitMsg {
  type: "export_submit";
  job_id: string;
  schema_version: number;
  project_snapshot: unknown;
  export_settings: {
    width: number;
    height: number;
    fps: number;
    fps_num?: number;
    fps_den?: number;
    codec: string;
    container: string;
    quality: string;
    color_range: string;
  };
  output_path: string;
  diagnostic?: boolean;
}

export interface ExportProgressMsg {
  type: "export_progress";
  job_id: string;
  state: string;
  percent: number;
  frame_index: number;
  total_frames: number;
  message: string;
}

export interface ExportCompletedMsg {
  type: "export_completed";
  job_id: string;
  output_path: string;
  download_url: string;
  duration_ms: number;
}

export interface ExportFailedMsg {
  type: "export_failed";
  job_id: string;
  error_code: string;
  message: string;
  recoverable: boolean;
}

export type ServerMessage =
  | HelloOkMsg
  | HelloFailedMsg
  | { type: "export_accepted"; job_id: string; status: string }
  | { type: "export_rejected"; job_id: string; reason: string; message: string; recoverable: boolean }
  | ExportProgressMsg
  | ExportCompletedMsg
  | ExportFailedMsg
  | { type: "export_log"; job_id: string; timestamp: string; frame: number | null; stage: string; level: string; message: string };

// ─── Snapshot conversion (camelCase → snake_case) ───────────────────────────

export interface ConvertibleClip {
  id: string;
  type: string;
  trackId: string;
  name: string;
  display: { from: number; to: number };
  trim: { from: number; to: number };
  transform: {
    x: number; y: number; scaleX: number; scaleY: number;
    rotate: number; opacity: number; flipX: boolean; flipY: boolean;
    anchorX: number; anchorY: number;
  };
  details: Record<string, unknown>;
  appliedEffects: unknown[];
  keyframeIds: string[];
  sourceFps?: number | null;
  sourceDuration?: number | null;
  isMerged?: boolean | null;
  mergedClipData?: ConvertibleClip[] | null;
}

export function convertClip(c: ConvertibleClip, canvasWidth?: number, canvasHeight?: number): Record<string, unknown> {
  // v4 transform contract: transform.x/y is the media box TOP-LEFT on the
  // canvas (0,0 = full-canvas fill at top-left). The browser/editor already
  // stores top-left coordinates, so pass them through unchanged — do NOT add
  // the canvas center offset (that previously shifted media by +halfW/+halfH).
  //
  // Text/Caption Render Contract (Phase 1 — snapshot completeness): a boxed
  // text/caption clip MUST carry explicit `boxPaddingX`/`boxPaddingY` in the
  // snapshot so native never has to infer/guess padding. The editor only writes
  // these keys when the user edits padding; for clips where the box color was
  // set but padding left at its Preview default, the keys are absent and native
  // previously collapsed padding to 0 (a real parity gap). Guarantee the middle
  // column of the contract here by filling the documented Preview defaults
  // (16/8) only when a box is enabled and the keys are missing. Native always
  // reads the explicit field — no native-side defaulting.
  const sourceDetails = (c.details as Record<string, unknown> | undefined) ?? {};
  const isTextLike = c.type === "text" || c.type === "caption";
  const boxOn =
    sourceDetails.boxBackgroundEnabled === true ||
    (typeof sourceDetails.boxColor === "string" &&
      sourceDetails.boxColor.trim() !== "" &&
      sourceDetails.boxColor.trim() !== "transparent");
  const details: Record<string, unknown> = { ...sourceDetails };
  if (isTextLike && boxOn) {
    if (details.boxPaddingX === undefined || details.boxPaddingX === null) details.boxPaddingX = 16;
    if (details.boxPaddingY === undefined || details.boxPaddingY === null) details.boxPaddingY = 8;
  }
  // Text/Caption Render Contract: font identity is truthful. When a user picks
  // an italic face (fontFamily="AnonymousPro-Italic") the editor stores the
  // family without an explicit fontStyle; Preview renders the italic file.
  // For new snapshots make the snapshot truthful — infer missing weight/style
  // from the PostScript/family face identity when that identity encodes it,
  // otherwise fall back to Preview's defaults (400/normal). Explicit values
  // always win. Legacy snapshots with injected "normal" are recovered
  // Rust-side via face-identity inference — this adapter only prevents new
  // snapshots from losing information.
  // Shared contract: suffix list mirrors Rust canonical_family_key — keep in sync
  // (verified by font-identity-fixtures.json).
  const inferStyleFromFace = (): string | null => {
    const ps = (sourceDetails.postScriptName as string) || (sourceDetails.fontPostScriptName as string) || "";
    const fam = (sourceDetails.fontFamily as string) || "";
    const combined = `${ps} ${fam}`.toLowerCase();
    if (combined.includes("italic") || combined.includes("oblique")) return "italic";
    return null;
  };
  const inferWeightFromFace = (): number | null => {
    const ps = (sourceDetails.postScriptName as string) || (sourceDetails.fontPostScriptName as string) || "";
    const fam = (sourceDetails.fontFamily as string) || "";
    const combined = `${ps} ${fam}`.toLowerCase();
    if (combined.includes("thin")) return 100;
    if (combined.includes("extralight") || combined.includes("ultralight")) return 200;
    if (combined.includes("light")) return 300;
    if (combined.includes("medium")) return 500;
    if (combined.includes("semibold") || combined.includes("demibold")) return 600;
    if (combined.includes("bold")) return 700;
    if (combined.includes("extrabold") || combined.includes("ultrabold")) return 800;
    if (combined.includes("black") || combined.includes("heavy")) return 900;
    return null;
  };
  if (isTextLike) {
    if (details.fontWeight === undefined || details.fontWeight === null || details.fontWeight === "") {
      details.fontWeight = inferWeightFromFace() ?? 400;
    }
    if (details.fontStyle === undefined || details.fontStyle === null || details.fontStyle === "") {
      details.fontStyle = inferStyleFromFace() ?? "normal";
    }
  }
  return {
    id: c.id,
    type: c.type,
    track_id: c.trackId ?? "",
    name: c.name ?? "",
    display: c.display ?? { from: 0, to: 0 },
    trim: c.trim ?? { from: 0, to: 0 },
    transform: {
      x: c.transform?.x ?? 0,
      y: c.transform?.y ?? 0,
      scale_x: c.transform?.scaleX ?? 1,
      scale_y: c.transform?.scaleY ?? 1,
      rotate: c.transform?.rotate ?? 0,
      opacity: c.transform?.opacity ?? 1,
      flip_x: c.transform?.flipX ?? false,
      flip_y: c.transform?.flipY ?? false,
      anchor_x: c.transform?.anchorX ?? 0.5,
      anchor_y: c.transform?.anchorY ?? 0.5,
    },
    details,
    applied_effects: c.appliedEffects ?? [],
    keyframe_ids: c.keyframeIds ?? [],
    source_fps: c.sourceFps ?? null,
    source_duration: c.sourceDuration ?? null,
    is_merged: c.isMerged ?? null,
    merged_clip_data: c.mergedClipData?.map((child) => convertClip(child, canvasWidth, canvasHeight)) ?? null,
  };
}
