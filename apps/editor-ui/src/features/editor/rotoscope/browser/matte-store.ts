// Chunked IndexedDB matte store — adapted from rotomask-web-main persistence (MIT) and the
// Octavius preview-cache IndexedDB pattern. Mats live at ANALYSIS resolution in chunk records,
// each with explicit transform metadata so the renderer can scale back to source. Includes
// storage-pressure guarding (NOT a RAM measure) and a persistence request.

import type { MatteChunkRecord, MatteFrameRecord, MatteSetMeta, RotoscopeCommand, FrameMatteStatus } from "./types";
import { planChunks } from "./chunk-scheduler";
import { getMaskCoverage, getMaskBBox } from "./mask-ops";
import {
  revisionChain,
  type MatteRevisionKind,
  type MatteRevisionRecord,
} from "./revision-chain";

const DB_NAME = "octavius-rotoscope";
// v2 adds the immutable revision stores. The v1 stores are untouched: the base
// generation stays exactly as written, and every later revision lives apart.
const DB_VERSION = 2;
const SETS = "sets";
const CHUNKS = "chunks";
const COMMANDS = "commands";
const REVISIONS = "revisions";
const REVISION_CHUNKS = "revisionChunks";

export class StoragePressureError extends Error {
  constructor() {
    super("IndexedDB storage pressure exceeded — cannot persist more matte chunks");
    this.name = "StoragePressureError";
  }
}

let dbPromise: Promise<IDBDatabase> | null = null;

function openDb(): Promise<IDBDatabase> {
  if (dbPromise) return dbPromise;
  dbPromise = new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(SETS)) db.createObjectStore(SETS, { keyPath: "setId" });
      if (!db.objectStoreNames.contains(CHUNKS)) db.createObjectStore(CHUNKS, { keyPath: ["setId", "chunkIndex"] });
      if (!db.objectStoreNames.contains(COMMANDS)) db.createObjectStore(COMMANDS, { keyPath: "setId" });
      if (!db.objectStoreNames.contains(REVISIONS)) db.createObjectStore(REVISIONS, { keyPath: ["setId", "version"] });
      if (!db.objectStoreNames.contains(REVISION_CHUNKS)) db.createObjectStore(REVISION_CHUNKS, { keyPath: ["setId", "version", "chunkIndex"] });
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
  return dbPromise;
}

function tx<T>(store: string, mode: IDBTransactionMode, fn: (s: IDBObjectStore) => IDBRequest): Promise<T> {
  return openDb().then(
    (db) =>
      new Promise<T>((resolve, reject) => {
        const t = db.transaction(store, mode);
        const req = fn(t.objectStore(store));
        req.onsuccess = () => resolve(req.result as T);
        req.onerror = () => reject(req.error);
      }),
  );
}

let lastEstimate: { usage: number; quota: number; at: number } | null = null;

export async function estimatePressure(): Promise<{ usage: number; quota: number; ratio: number }> {
  if (lastEstimate && Date.now() - lastEstimate.at < 5000) {
    return { usage: lastEstimate.usage, quota: lastEstimate.quota, ratio: lastEstimate.quota ? lastEstimate.usage / lastEstimate.quota : 0 };
  }
  const est = await navigator.storage.estimate();
  lastEstimate = { usage: est.usage ?? 0, quota: est.quota ?? 0, at: Date.now() };
  return { usage: est.usage ?? 0, quota: est.quota ?? 0, ratio: est.quota ? (est.usage ?? 0) / est.quota : 0 };
}

export async function requestPersistence(): Promise<boolean> {
  if (navigator.storage && "persist" in navigator.storage) {
    return (await navigator.storage.persist()) as boolean;
  }
  return false;
}

async function assertPressureOk(): Promise<void> {
  const p = await estimatePressure();
  if (p.quota > 0 && p.ratio > 0.9) throw new StoragePressureError();
}

/**
 * Create the set, or refresh its clock WITHOUT ever lowering the content head.
 * A re-run of auto-mask must not reset a set that already published revisions
 * back to v1 (that would make the head point at different pixels).
 */
export async function createSet(meta: MatteSetMeta): Promise<void> {
  const cur = await getSet(meta.setId);
  const next = cur
    ? {
        ...meta,
        version: Math.max(cur.version, meta.version),
        createdAt: cur.createdAt,
        updatedAt: Date.now(),
      }
    : meta;
  await tx(SETS, "readwrite", (s) => s.put(next));
}

export async function getSet(setId: string): Promise<MatteSetMeta | null> {
  return (await tx<MatteSetMeta | undefined>(SETS, "readonly", (s) => s.get(setId))) ?? null;
}

export async function updateSetMeta(setId: string, patch: Partial<MatteSetMeta>): Promise<void> {
  const cur = await getSet(setId);
  if (!cur) return;
  await tx(SETS, "readwrite", (s) => s.put({ ...cur, ...patch, updatedAt: Date.now() }));
}

export async function putChunk(rec: MatteChunkRecord): Promise<void> {
  await assertPressureOk();
  await tx(CHUNKS, "readwrite", (s) => s.put(rec));
}

export async function getChunk(setId: string, chunkIndex: number): Promise<MatteChunkRecord | null> {
  return (
    (await tx<MatteChunkRecord | undefined>(CHUNKS, "readonly", (s) =>
      s.get([setId, chunkIndex]),
    )) ?? null
  );
}

export async function getAllChunks(setId: string): Promise<MatteChunkRecord[]> {
  return tx<MatteChunkRecord[]>(CHUNKS, "readonly", (s) => s.getAll(IDBKeyRange.only(setId)));
}

export async function getFrameRecord(
  setId: string,
  chunkIndex: number,
  frameIndex: number,
): Promise<MatteFrameRecord | null> {
  const chunk = await getChunk(setId, chunkIndex);
  if (!chunk) return null;
  return chunk.frames.find((f) => f.frameIndex === frameIndex) ?? null;
}

/** Fetch a single frame's matte by frame index, scanning all chunks. Used by the preview UI. */
export async function getMatteFrameByIndex(
  setId: string,
  frameIndex: number,
): Promise<MatteFrameRecord | null> {
  const chunks = await getAllChunks(setId);
  for (const chunk of chunks) {
    if (frameIndex >= chunk.startFrame && frameIndex <= chunk.endFrame) {
      const rec = chunk.frames.find((f) => f.frameIndex === frameIndex);
      if (rec) return rec;
    }
  }
  return null;
}

export interface UpsertMatteFrameArgs {
  setId: string;
  version: number;
  frameIndex: number;
  alpha: Uint8Array;
  analysisWidth: number;
  analysisHeight: number;
  fps: number;
  totalFrames: number;
  status?: FrameMatteStatus;
}

/**
 * Write (or overwrite) a single frame's matte into its chunk. Used for both single-frame
 * auto-mask and brush-refine bake-back. The command log itself is NOT persisted (session only);
 * only the resolved alpha is written so the renderer/compositor read the refined cutout.
 */
export async function upsertMatteFrame(args: UpsertMatteFrameArgs): Promise<void> {
  const { setId, frameIndex, alpha, analysisWidth, analysisHeight, fps, totalFrames, status } = args;
  await assertPressureOk();
  // Base generation only. Once a set has published any revision, its v1 frames
  // are the immutable origin every revision chain walks back to — growing or
  // rewriting them would change what an existing revision resolves. New content
  // must go through `publishMatteRevision`.
  const meta = await getSet(setId);
  if (meta && meta.version > 1) {
    throw new Error(
      `matte set '${setId}' already published revision v${meta.version}; ` +
        "new content must publish a new revision",
    );
  }
  const plan = planChunks(totalFrames).find((c) => frameIndex >= c.startFrame && frameIndex <= c.endFrame);
  const chunkIndex = plan?.chunkIndex ?? planChunks(totalFrames).length - 1;
  const existing = await getChunk(setId, chunkIndex);
  const record: MatteFrameRecord = {
    frameIndex,
    timestampMs: (frameIndex / Math.max(1, fps)) * 1000,
    alpha,
    coverage: getMaskCoverage(alpha),
    bbox: getMaskBBox(alpha, analysisWidth, analysisHeight),
    iouPrev: null,
    status: status ?? (existing?.frames.find((f) => f.frameIndex === frameIndex)?.status ?? "ready"),
  };
  const chunk: MatteChunkRecord = existing
    ? { ...existing, frames: existing.frames.map((f) => (f.frameIndex === frameIndex ? record : f)) }
    : {
        setId,
        chunkIndex,
        startFrame: plan?.startFrame ?? frameIndex,
        endFrame: plan?.endFrame ?? frameIndex,
        overlapFrames: plan?.overlapFrames ?? 0,
        frames: [record],
      };
  // If a brand-new chunk and this frame wasn't present, append it.
  if (existing && !existing.frames.some((f) => f.frameIndex === frameIndex)) chunk.frames.push(record);
  await putChunk(chunk);
}

export async function saveCommands(setId: string, commands: RotoscopeCommand[]): Promise<void> {
  await tx(COMMANDS, "readwrite", (s) => s.put({ setId, commands }));
}

export async function getCommands(setId: string): Promise<RotoscopeCommand[]> {
  const rec = await tx<{ setId: string; commands: RotoscopeCommand[] } | undefined>(
    COMMANDS,
    "readonly",
    (s) => s.get(setId),
  );
  return rec?.commands ?? [];
}

// ---- Immutable content revisions -----------------------------------------
//
// The base generation (version 1) is the only data written into `chunks`.
// Every committed change after publication writes only the frames it changed
// into `revisionChunks`, then records a revision whose `baseVersion` names the
// revision it was derived from. `sets.version` is the monotonic head pointer:
// it moves forward on every publish and is never used as the clip's pointer.

export interface PublishMatteRevisionArgs {
	setId: string;
	/** Revision the edited frame was derived from (what the user saw). */
	baseVersion: number;
	frameIndex: number;
	alpha: Uint8Array;
	analysisWidth: number;
	analysisHeight: number;
	fps: number;
	totalFrames: number;
	status?: FrameMatteStatus;
	kind: MatteRevisionKind;
}

let publishQueue: Promise<unknown> = Promise.resolve();

/**
 * Publish one changed frame as a NEW revision and return its version.
 *
 * Serialized: two commits in the same tick must not both read the same head.
 * Frames are never rewritten — a repeated publish of the same content would
 * still get a fresh, identifiable version.
 */
export function publishMatteRevision(args: PublishMatteRevisionArgs): Promise<number> {
	const run = publishQueue.then(() => publishNow(args));
	publishQueue = run.catch(() => undefined);
	return run;
}

async function publishNow(args: PublishMatteRevisionArgs): Promise<number> {
	const {
		setId,
		baseVersion,
		frameIndex,
		alpha,
		analysisWidth,
		analysisHeight,
		fps,
		totalFrames,
		status,
		kind,
	} = args;
	await assertPressureOk();
	const meta = await getSet(setId);
	if (!meta) throw new Error(`matte set '${setId}' is missing from browser storage`);
	const version = Math.max(1, meta.version) + 1;
	const parent = Math.max(1, Math.min(baseVersion, version - 1));
	const chunkIndex = chunkIndexFor(totalFrames, frameIndex);
	const existing = await getRevisionChunk(setId, version, chunkIndex);
	const frame: MatteFrameRecord = {
		frameIndex,
		timestampMs: (frameIndex / Math.max(1, fps)) * 1000,
		alpha,
		coverage: getMaskCoverage(alpha),
		bbox: getMaskBBox(alpha, analysisWidth, analysisHeight),
		iouPrev: null,
		status: status ?? "edited",
	};
	const chunk: MatteChunkRecord = existing
		? {
				...existing,
				frames: existing.frames.some((f) => f.frameIndex === frameIndex)
					? existing.frames.map((f) => (f.frameIndex === frameIndex ? frame : f))
					: [...existing.frames, frame],
			}
		: {
				setId,
				chunkIndex,
				startFrame: chunkPlanFor(totalFrames, chunkIndex)?.startFrame ?? frameIndex,
				endFrame: chunkPlanFor(totalFrames, chunkIndex)?.endFrame ?? frameIndex,
				overlapFrames: 0,
				frames: [frame],
			};
	// Order matters: the frame and its revision record must exist before the
	// head pointer can name them. A crash in between leaves an unreferenced
	// version, never a head that resolves to nothing.
	await putRevisionChunk(setId, version, chunk);
	const revision: MatteRevisionRecord = {
		setId,
		version,
		baseVersion: parent,
		changedFrames: [...new Set([...(existing?.frames.map((f) => f.frameIndex) ?? []), frameIndex])],
		kind,
		createdAt: Date.now(),
	};
	await tx(REVISIONS, "readwrite", (s) => s.put(revision));
	await tx(SETS, "readwrite", (s) => s.put({ ...meta, version, updatedAt: Date.now() }));
	return version;
}

function chunkPlanFor(totalFrames: number, chunkIndex: number) {
	return planChunks(totalFrames).find((c) => c.chunkIndex === chunkIndex);
}

function chunkIndexFor(totalFrames: number, frameIndex: number): number {
	const plans = planChunks(totalFrames);
	for (const p of plans) {
		if (frameIndex >= p.startFrame && frameIndex <= p.endFrame) return p.chunkIndex;
	}
	return plans.length > 0 ? plans[plans.length - 1].chunkIndex : 0;
}

export async function getRevision(
	setId: string,
	version: number,
): Promise<MatteRevisionRecord | null> {
	return (
		(await tx<MatteRevisionRecord | undefined>(REVISIONS, "readonly", (s) =>
			s.get([setId, version]),
		)) ?? null
	);
}

/** True when `version` is 1 (the base generation) or a recorded revision. */
export async function revisionExists(setId: string, version: number): Promise<boolean> {
	if (!(version >= 1)) return false;
	if (version === 1) return true;
	return (await getRevision(setId, version)) !== null;
}

export async function putRevisionChunk(
	setId: string,
	version: number,
	rec: MatteChunkRecord,
): Promise<void> {
	await tx(REVISION_CHUNKS, "readwrite", (s) => s.put({ ...rec, setId, version }));
}

export async function getRevisionChunk(
	setId: string,
	version: number,
	chunkIndex: number,
): Promise<MatteChunkRecord | null> {
	return (
		(await tx<MatteChunkRecord | undefined>(REVISION_CHUNKS, "readonly", (s) =>
			s.get([setId, version, chunkIndex]),
		)) ?? null
	);
}

/**
 * Resolve the revisions to consult for `version`, newest first, ending at 1.
 * A missing record degrades to the base generation instead of throwing: the
 * native renderer must be able to state "this frame is missing", not die.
 */
export async function loadRevisionChain(
	setId: string,
	version: number,
): Promise<number[]> {
	const baseOf = new Map<number, number>();
	let v = Math.max(1, Math.floor(version));
	const seen = new Set<number>();
	while (v > 1 && !seen.has(v)) {
		seen.add(v);
		const rec = await getRevision(setId, v);
		if (!rec) break;
		baseOf.set(v, rec.baseVersion);
		if (!(rec.baseVersion >= 1 && rec.baseVersion < v)) break;
		v = rec.baseVersion;
	}
	return revisionChain(version, (x) => baseOf.get(x));
}

/**
 * The frame exactly as revision `version` renders it.
 *
 * Walks the revision chain and returns the newest layer that actually changed
 * this frame; unchanged frames keep resolving to the base generation.
 */
export async function getMatteFrameForRevision(
	setId: string,
	version: number,
	frameIndex: number,
): Promise<MatteFrameRecord | null> {
	const meta = await getSet(setId);
	if (!meta) return null;
	if (!(version >= 1) || version > meta.version) return null;
	const chain = await loadRevisionChain(setId, version);
	const chunkIndex = chunkIndexFor(meta.totalFrames, frameIndex);
	for (const v of chain) {
		const chunk =
			v === 1
				? await getChunk(setId, chunkIndex)
				: await getRevisionChunk(setId, v, chunkIndex);
		const rec = chunk?.frames.find((f) => f.frameIndex === frameIndex);
		if (rec) return rec;
	}
	return null;
}

/**
 * The chain's chunk records for one chunk index, newest first.
 *
 * The transfer path appends frame-by-frame and must not hold a whole set in
 * memory, so it merges one chunk at a time from this layer list.
 */
export async function getRevisionChunkLayers(
	setId: string,
	version: number,
	totalFrames: number,
	chunkIndex: number,
): Promise<MatteChunkRecord[]> {
	const chain = await loadRevisionChain(setId, version);
	const out: MatteChunkRecord[] = [];
	for (const v of chain) {
		const chunk =
			v === 1
				? await getChunk(setId, chunkIndex)
				: await getRevisionChunk(setId, v, chunkIndex);
		if (chunk) out.push(chunk);
	}
	return out;
}

export async function deleteSet(setId: string): Promise<void> {
  await tx(CHUNKS, "readwrite", (s) => s.delete(IDBKeyRange.only(setId)));
  await tx(COMMANDS, "readwrite", (s) => s.delete(setId));
  await tx(SETS, "readwrite", (s) => s.delete(setId));
}
