import { getMatteFrameForRevision, getSet, revisionExists } from "../browser/matte-store";
import { planChunks } from "../browser/chunk-scheduler";
import type { MatteSetMeta } from "../browser/types";

export interface MatteBitmapResult {
  bitmap: ImageBitmap | null;
  absent: boolean;
  status: "ready" | "missing-set" | "missing-frame" | "version-mismatch";
}

export interface MatteMeta {
  fps: number;
  totalFrames: number;
  analysisWidth: number;
  analysisHeight: number;
  version: number;
}

const MEM_BUDGET = 64 * 1024 * 1024;

const metaBySet = new Map<string, MatteSetMeta>();
const bitmapCache = new Map<string, { bitmap: ImageBitmap; bytes: number }>();
let cacheBytes = 0;
let warnedAbsent = new Set<string>();

function touch(key: string): void {
  const v = bitmapCache.get(key);
  if (v) {
    bitmapCache.delete(key);
    bitmapCache.set(key, v);
  }
}

function cachePut(key: string, bitmap: ImageBitmap): void {
  const bytes = (bitmap.width || 1) * (bitmap.height || 1) * 4;
  bitmapCache.delete(key);
  bitmapCache.set(key, { bitmap, bytes });
  cacheBytes += bytes;
  while (cacheBytes > MEM_BUDGET && bitmapCache.size > 1) {
    const oldest = bitmapCache.keys().next().value as string | undefined;
    if (oldest === undefined) break;
    const old = bitmapCache.get(oldest)!;
    cacheBytes -= old.bytes;
    old.bitmap.close?.();
    bitmapCache.delete(oldest);
  }
}

export function invalidateMatteVersion(setId: string, version: number): void {
  const prefix = `${setId}:v${version}:`;
  for (const key of Array.from(bitmapCache.keys())) {
    if (key.startsWith(prefix)) {
      const e = bitmapCache.get(key)!;
      cacheBytes -= e.bytes;
      e.bitmap.close?.();
      bitmapCache.delete(key);
    }
  }
  metaBySet.delete(setId);
}

/** Versions already proven to exist (immutable, so a proof never goes stale). */
const verifiedVersions = new Map<string, Set<number>>();

export async function loadMeta(
  setId: string,
  version: number,
): Promise<MatteMeta | null> {
  if (!(version >= 1)) return null;
  const cached = metaBySet.get(setId);
  // The set's clock (fps/frames/dims) is revision-independent; a head at or
  // beyond the requested revision serves any of them.
  if (cached && cached.version >= version) {
    if (version === 1 || verifiedVersions.get(setId)?.has(version)) return cached;
  }
  const meta = await getSet(setId);
  if (!meta) {
    metaBySet.delete(setId);
    verifiedVersions.delete(setId);
    return null;
  }
  if (version > meta.version) {
    metaBySet.delete(setId);
    return null;
  }
  // A clip may name an older revision than the head (after undo, or while an
  // export holds an older pointer). It must be a revision that was actually
  // published, or the frame would silently fall back to different pixels.
  let verified = verifiedVersions.get(setId);
  if (!verified) {
    verified = new Set([1]);
    verifiedVersions.set(setId, verified);
  }
  if (!verified.has(version)) {
    if (!(await revisionExists(setId, version))) return null;
    verified.add(version);
  }
  metaBySet.set(setId, meta);
  return meta;
}

export function resolveChunkIndex(totalFrames: number, frameIndex: number): number {
  const plans = planChunks(totalFrames);
  for (const p of plans) {
    if (frameIndex >= p.startFrame && frameIndex <= p.endFrame) return p.chunkIndex;
  }
  return plans.length - 1;
}

export function resolveMatteFrameIndex(
  currentTimeSec: number,
  fps: number,
  totalFrames: number,
): number {
  const raw = Math.round(currentTimeSec * fps);
  return Math.max(0, Math.min(totalFrames - 1, raw));
}

async function decodeFrame(
  setId: string,
  version: number,
  frameIndex: number,
  meta: MatteMeta,
): Promise<ImageBitmap | null> {
  const key = `${setId}:v${version}:${frameIndex}`;
  const hit = bitmapCache.get(key);
  if (hit) {
    touch(key);
    return hit.bitmap;
  }
  const rec = await getMatteFrameForRevision(setId, version, frameIndex);
  if (!rec) return null;
  if (rec.status !== "ready" && rec.status !== "edited") return null;
  const { analysisWidth: aw, analysisHeight: ah } = meta;
  if (!rec.alpha || rec.alpha.length !== aw * ah) return null;
  const img = new ImageData(aw, ah);
  const d = img.data;
  for (let i = 0; i < rec.alpha.length; i++) {
    d[i * 4 + 3] = rec.alpha[i];
  }
  const bitmap = await createImageBitmap(img);
  cachePut(key, bitmap);
  return bitmap;
}

export async function resolveMatteBitmap(
  setId: string,
  version: number,
  frameIndex: number,
): Promise<MatteBitmapResult> {
  const meta = await loadMeta(setId, version);
  if (!meta) {
    if (!warnedAbsent.has(setId)) {
      warnedAbsent.add(setId);
      console.warn(
        `[rotoscope] matte set "${setId}" (v${version}) not found in IndexedDB — rendering subject clip opaque.`,
      );
    }
    return { bitmap: null, absent: true, status: "missing-set" };
  }
  const bitmap = await decodeFrame(setId, version, frameIndex, meta);
  if (!bitmap) {
    return { bitmap: null, absent: false, status: "missing-frame" };
  }
  return { bitmap, absent: false, status: "ready" };
}
