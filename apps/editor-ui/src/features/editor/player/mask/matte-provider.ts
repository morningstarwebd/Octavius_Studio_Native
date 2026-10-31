/**
 * Preview matte provider — the browser counterpart of
 * `mask-intel::MatteFrameProvider`, with first-class lifecycle:
 *
 *  - keys are `setId:version:frame+maskSemantics`, so a new set version or a
 *    changed invert/opacity/subtract re-renders instead of reusing a frame;
 *  - identical in-flight requests are deduped (N effects, one decode);
 *  - results started before a provider/project invalidation are returned as
 *    `stale` and must be ignored by the caller;
 *  - the cache is byte-budgeted LRU, and `invalidate`/`invalidateAll` drop
 *    entries so no obsolete frame can resurface after a project switch.
 *
 * The adapter is injectable: production uses IndexedDB + Canvas2D
 * (`browser-matte-adapter.ts`), tests use an in-memory double.
 */

import { matteLuminanceRgba, type MatteSemantics } from "./matte-luminance";
import { matteFrameIndex } from "./matte-time";

export type MatteStatus =
  | "ready"
  /** Emitted by the hook while a first resolve is pending; never by the provider. */
  | "loading"
  | "missing-set"
  | "missing-frame"
  | "version-mismatch"
  | "invalid"
  | "provider-error"
  | "stale";

export interface MatteMetaInfo {
  fps: number;
  totalFrames: number;
  analysisWidth: number;
  analysisHeight: number;
  version: number;
}

export interface MatteMetaResult {
  meta: MatteMetaInfo | null;
  status: "ready" | "missing-set" | "version-mismatch";
}

export interface MatteAdapter {
  loadMeta(setId: string, version: number | null): Promise<MatteMetaResult>;
  /** Raw single-channel alpha for one frame; `null` when the frame is absent. */
  loadAlpha(setId: string, version: number, frameIndex: number): Promise<Uint8Array | null>;
  /** Embed the luminance RGBA as a self-contained data URL. */
  toDataUrl(rgba: Uint8ClampedArray, width: number, height: number): string;
}

export interface MatteRequest extends MatteSemantics {
  setId: string;
  /** `null` = use the set's current version (the metadata carries it). */
  version: number | null;
  timeSec: number;
  missing: "fail" | "transparent" | "opaque";
  matteWidth?: number;
  matteHeight?: number;
  matteFormat?: "r8" | "r16f";
}

export interface MatteResolution {
  key: string;
  status: MatteStatus;
  /** Mask-frame coverage to paint while not ready (0 transparent, 1 opaque). */
  coverage: number;
  url?: string;
  width?: number;
  height?: number;
  /** Provider generation; a result from an older epoch is stale. */
  epoch: number;
}

interface CacheEntry {
  res: MatteResolution;
  bytes: number;
}

const DEFAULT_BUDGET = 32 * 1024 * 1024;

function missingCoverage(request: MatteRequest): number {
  return request.missing === "opaque" ? 1 : 0;
}

function semanticKey(request: MatteRequest): string {
  const opacity = Math.round(Math.min(1, Math.max(0, request.opacity)) * 1000) / 1000;
  return [
    request.setId,
    `v${request.version ?? "latest"}`,
    request.alpha,
    request.inverted ? "inv" : "norm",
    opacity.toFixed(3),
    request.subtract ? "sub" : "plain",
  ].join(":");
}

function emptyResolution(key: string, status: MatteStatus, coverage: number, epoch: number): MatteResolution {
  return { key, status, coverage, epoch };
}

/**
 * Identity of a render request, including the mask that owns it. The preview
 * hook compares this string to decide whether a resolved frame still belongs
 * to the current playhead/properties; a changed time, version or semantics
 * forces the loading placeholder instead of a stale frame.
 */
export function matteRequestSignature(maskId: string, req: MatteRequest): string {
  return [
    maskId,
    req.setId,
    req.version ?? "latest",
    req.timeSec.toFixed(6),
    req.alpha,
    req.inverted ? 1 : 0,
    req.opacity.toFixed(3),
    req.subtract ? 1 : 0,
    req.missing,
    req.matteWidth ?? "",
    req.matteHeight ?? "",
    req.matteFormat ?? "",
  ].join("~");
}

export class PreviewMatteProvider {
  private readonly adapter: MatteAdapter;
  private readonly budget: number;
  private cache = new Map<string, CacheEntry>();
  private inflight = new Map<string, Promise<MatteResolution>>();
  private metas = new Map<string, MatteMetaInfo>();
  private cacheBytes = 0;
  private generation = 0;

  constructor(adapter: MatteAdapter, opts: { budgetBytes?: number } = {}) {
    this.adapter = adapter;
    this.budget = Math.max(1, opts.budgetBytes ?? DEFAULT_BUDGET);
  }

  get epoch(): number {
    return this.generation;
  }

  stats(): { cached: number; inflight: number; bytes: number; epoch: number } {
    return {
      cached: this.cache.size,
      inflight: this.inflight.size,
      bytes: this.cacheBytes,
      epoch: this.generation,
    };
  }

  /**
   * Synchronous cache lookup for the first paint after a seek. Returns only a
   * frame already decoded for this exact key — never a neighbouring frame.
   */
  peek(request: MatteRequest): MatteResolution | null {
    if (request.matteFormat === "r16f") return null;
    const meta = this.metas.get(`${request.setId}:v${request.version ?? "latest"}`);
    if (!meta) return null;
    if (
      (request.matteWidth !== undefined && request.matteWidth !== meta.analysisWidth) ||
      (request.matteHeight !== undefined && request.matteHeight !== meta.analysisHeight)
    ) {
      return null;
    }
    const frame = matteFrameIndex(request.timeSec, meta.fps, meta.totalFrames);
    return this.cache.get(`${semanticKey(request)}:s${meta.version}:f${frame}`)?.res ?? null;
  }

  async resolve(request: MatteRequest): Promise<MatteResolution> {    const epoch = this.generation;
    const baseKey = semanticKey(request);
    if (request.matteFormat === "r16f") {
      return emptyResolution(baseKey, "invalid", missingCoverage(request), epoch);
    }

    let meta: MatteMetaInfo | null;
    let metaStatus: "ready" | "missing-set" | "version-mismatch" = "ready";
    try {
      const found = await this.metaFor(request.setId, request.version);
      meta = found.meta;
      metaStatus = found.status;
    } catch {
      return emptyResolution(baseKey, "provider-error", missingCoverage(request), epoch);
    }
    if (epoch !== this.generation) {
      return emptyResolution(baseKey, "stale", missingCoverage(request), epoch);
    }
    if (!meta) {
      return emptyResolution(baseKey, metaStatus, missingCoverage(request), epoch);
    }
    if (
      (request.matteWidth !== undefined && request.matteWidth !== meta.analysisWidth) ||
      (request.matteHeight !== undefined && request.matteHeight !== meta.analysisHeight)
    ) {
      // The native contract never rescales a mismatched matte.
      return emptyResolution(baseKey, "invalid", missingCoverage(request), epoch);
    }

    const frame = matteFrameIndex(request.timeSec, meta.fps, meta.totalFrames);
    const key = `${baseKey}:s${meta.version}:f${frame}`;
    const cached = this.cache.get(key);
    if (cached) {
      this.touch(key);
      return cached.res;
    }
    const pending = this.inflight.get(key);
    if (pending) return pending;

    const job = this.load(request, key, frame, meta, epoch);
    this.inflight.set(key, job);
    try {
      return await job;
    } finally {
      if (this.inflight.get(key) === job) this.inflight.delete(key);
    }
  }

  private async metaFor(
    setId: string,
    version: number | null,
  ): Promise<{ meta: MatteMetaInfo | null; status: "ready" | "missing-set" | "version-mismatch" }> {
    const key = `${setId}:v${version ?? "latest"}`;
    const cached = this.metas.get(key);
    if (cached) return { meta: cached, status: "ready" };
    const result = await this.adapter.loadMeta(setId, version);
    if (result.status !== "ready" || !result.meta) {
      return { meta: null, status: result.status };
    }
    this.metas.set(key, result.meta);
    return { meta: result.meta, status: "ready" };
  }

  private async load(
    request: MatteRequest,
    key: string,
    frame: number,
    meta: MatteMetaInfo,
    epoch: number,
  ): Promise<MatteResolution> {
    let alpha: Uint8Array | null;
    try {
      alpha = await this.adapter.loadAlpha(request.setId, meta.version, frame);
    } catch {
      alpha = null;
      if (epoch === this.generation) {
        return emptyResolution(key, "provider-error", missingCoverage(request), epoch);
      }
    }
    if (epoch !== this.generation) {
      return emptyResolution(key, "stale", missingCoverage(request), epoch);
    }
    if (!alpha) {
      return emptyResolution(key, "missing-frame", missingCoverage(request), epoch);
    }
    const expected = meta.analysisWidth * meta.analysisHeight;
    if (alpha.length !== expected) {
      return emptyResolution(key, "invalid", missingCoverage(request), epoch);
    }
    const rgba = matteLuminanceRgba(alpha, request);
    const url = this.adapter.toDataUrl(rgba, meta.analysisWidth, meta.analysisHeight);
    const res: MatteResolution = {
      key,
      status: "ready",
      coverage: 1,
      url,
      width: meta.analysisWidth,
      height: meta.analysisHeight,
      epoch,
    };
    this.put(key, res, url.length);
    return res;
  }

  private put(key: string, res: MatteResolution, bytes: number): void {
    const existing = this.cache.get(key);
    if (existing) this.cacheBytes -= existing.bytes;
    this.cache.set(key, { res, bytes });
    this.cacheBytes += bytes;
    while (this.cacheBytes > this.budget && this.cache.size > 1) {
      const oldest = this.cache.keys().next().value as string | undefined;
      if (oldest === undefined) break;
      const entry = this.cache.get(oldest)!;
      this.cacheBytes -= entry.bytes;
      this.cache.delete(oldest);
    }
  }

  private touch(key: string): void {
    const entry = this.cache.get(key);
    if (!entry) return;
    this.cache.delete(key);
    this.cache.set(key, entry);
  }

  /** Drop one set (optionally one version) across every mask semantics key. */
  invalidate(setId: string, version?: number): void {
    const prefix = version === undefined ? `${setId}:v` : `${setId}:v${version}:`;
    for (const key of Array.from(this.cache.keys())) {
      if (key.startsWith(prefix)) {
        this.cacheBytes -= this.cache.get(key)!.bytes;
        this.cache.delete(key);
      }
    }
    for (const key of Array.from(this.inflight.keys())) {
      if (key.startsWith(prefix)) this.inflight.delete(key);
    }
    for (const key of Array.from(this.metas.keys())) {
      const match = version === undefined ? key.startsWith(`${setId}:v`) : key === `${setId}:v${version}`;
      if (match) this.metas.delete(key);
    }
  }

  /** Project switch: everything in flight belongs to the previous document. */
  invalidateAll(): void {
    this.generation += 1;
    this.cache.clear();
    this.cacheBytes = 0;
    this.inflight.clear();
    this.metas.clear();
  }

  dispose(): void {
    this.invalidateAll();
  }
}
