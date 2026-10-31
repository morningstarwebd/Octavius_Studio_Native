// Main-thread client for the rotoscope worker. Owns the worker lifecycle, pulls frames from the
// ClipFrameProvider in bounded batches (then transfers them), persists each completed chunk to the
// IndexedDB matte store, and surfaces first-class editor state to the caller. This is the bridge
// the panel consumes in Phase 2/3.

import type {
  MatteChunkRecord,
  MatteFrameRecord,
  RotoscopeEngineConfig,
  RotoscopeState,
  WorkerInbound,
  WorkerOutbound,
} from "./types";
import { planChunks, DEFAULT_CHUNK_OPTIONS, type ChunkOptions } from "./chunk-scheduler";
import { ClipFrameProvider } from "./frame-capture";
import {
  createSet,
  getSet,
  putChunk,
  requestPersistence,
  StoragePressureError,
} from "./matte-store";
import type { MatteSetMeta } from "./types";

export type FrameProvider = (frameIndex: number, fps: number) => Promise<ImageBitmap>;

export const DEFAULT_WASM = "https://cdn.jsdelivr.net/npm/@mediapipe/tasks-vision@0.10.18/wasm";
export const DEFAULT_MODEL =
	"https://storage.googleapis.com/mediapipe-models/image_segmenter/selfie_segmenter/float16/latest/selfie_segmenter.tflite";

export interface ProcessContext {
  setId: string;
  clipId: string;
  sourceHash: string;
  fps: number;
  totalFrames: number;
  sourceWidth: number;
  sourceHeight: number;
}

export interface ProcessCallbacks {
  onState?: (s: RotoscopeState) => void;
  onProgress?: (done: number, total: number) => void;
  onFrame?: (frameIndex: number) => void;
  onChunkPersisted?: (chunkIndex: number, flagged: number[]) => void;
  onUnavailable?: (reason: string) => void;
  onError?: (message: string) => void;
}

export class RotoscopeEngineClient {
  private worker: Worker | null = null;
  private provider: FrameProvider;
  private config: RotoscopeEngineConfig;
  private cancelled = false;
  private resolveRun: (() => void) | null = null;
  private rejectRun: ((e: unknown) => void) | null = null;

  // current chunk assembly state
  private plan: ReturnType<typeof planChunks> = [];
  private planPos = 0;
  private chunkBuffer = new Map<number, MatteFrameRecord>();
  private ctx: ProcessContext | null = null;
  private cb: ProcessCallbacks = {};

  constructor(config: Partial<RotoscopeEngineConfig>, provider: FrameProvider | ClipFrameProvider) {
    this.config = {
      analysisWidth: config.analysisWidth ?? 0,
      analysisHeight: config.analysisHeight ?? 0,
      selfieModelUrl: config.selfieModelUrl ?? DEFAULT_MODEL,
      wasmBaseUrl: config.wasmBaseUrl ?? DEFAULT_WASM,
    };
    this.provider =
      provider instanceof ClipFrameProvider
        ? (fi, fps) => provider.getFrame(fi, fps)
        : provider;
  }

  async init(sampleFrameIndex = 0, fps = 30): Promise<{ mode: string; delegate: string } | { unavailable: string }> {
    const sample = await this.provider(sampleFrameIndex, fps);
    this.worker = new Worker(new URL("./rotoscope.worker.ts", import.meta.url), { type: "module" });
    return new Promise((resolve) => {
      const onMsg = (ev: MessageEvent<WorkerOutbound>) => {
        const m = ev.data;
        if (m.type === "ready") {
          this.worker!.removeEventListener("message", onMsg);
          resolve({ mode: m.mode, delegate: m.delegate });
        } else if (m.type === "unavailable") {
          this.worker!.removeEventListener("message", onMsg);
          resolve({ unavailable: m.reason });
        }
      };
      this.worker!.addEventListener("message", onMsg);
      const init: WorkerInbound = { type: "init", config: this.config, sampleBitmap: sample };
      this.worker!.postMessage(init, [sample]);
    });
  }

  async processRange(ctx: ProcessContext, cb: ProcessCallbacks, opts: ChunkOptions = DEFAULT_CHUNK_OPTIONS): Promise<void> {
    this.ctx = ctx;
    this.cb = cb;
    this.cancelled = false;
    this.plan = planChunks(ctx.totalFrames, opts);
    this.planPos = 0;

    await requestPersistence();
    // A full re-run writes the BASE generation. Once a set has published
    // revisions those frames are immutable, so a re-run must be a new set
    // (or a new revision), never an overwrite of v1.
    const existing = await getSet(ctx.setId);
    if (existing && existing.version > 1) {
      throw new Error(
        `matte set '${ctx.setId}' already published revisions up to v${existing.version}; ` +
          `a full re-run would overwrite them`,
      );
    }
    const meta: MatteSetMeta = {
      setId: ctx.setId,
      clipId: ctx.clipId,
      sourceHash: ctx.sourceHash,
      version: 1,
      sourceWidth: ctx.sourceWidth,
      sourceHeight: ctx.sourceHeight,
      analysisWidth: this.config.analysisWidth,
      analysisHeight: this.config.analysisHeight,
      fps: ctx.fps,
      totalFrames: ctx.totalFrames,
      createdAt: Date.now(),
      updatedAt: Date.now(),
    };
    await createSet(meta);

    return new Promise<void>((resolve, reject) => {
      this.resolveRun = resolve;
      this.rejectRun = reject;
      this.worker!.addEventListener("message", this.onWorkerMessage);
      this.cb.onState?.(this.plan[0]?.interactive ? "analyzing" : "processing");
      this.postNextChunk();
    });
  }

  private onWorkerMessage = (ev: MessageEvent<WorkerOutbound>) => {
    const m = ev.data;
    switch (m.type) {
      case "needFrames":
        void this.supplyFrames(m.fromFrame, m.toFrame, ctx_fps(this.ctx!));
        break;
      case "frameDone": {
        this.chunkBuffer.set(m.frameIndex, {
          frameIndex: m.frameIndex,
          timestampMs: (m.frameIndex / Math.max(1e-3, ctx_fps(this.ctx!))) * 1000,
          alpha: new Uint8Array(m.alpha),
          coverage: m.coverage,
          bbox: m.bbox,
          iouPrev: m.iouPrev,
          status: m.iouPrev !== null && m.iouPrev < 0.85 ? "flagged" : "ready",
        });
        this.cb.onFrame?.(m.frameIndex);
        break;
      }
      case "progress":
        this.cb.onProgress?.(m.done, m.total);
        break;
      case "chunkDone":
        void this.persistChunk(m.chunkIndex, m.boundaryFlagged);
        break;
      case "unavailable":
        this.cb.onUnavailable?.(m.reason);
        this.finish();
        break;
      case "error":
        this.cb.onError?.(m.message);
        this.rejectRun?.(new Error(m.message));
        this.finish();
        break;
      case "cancelled":
        this.finish();
        break;
    }
  };

  private async supplyFrames(from: number, to: number, fps: number) {
    if (this.cancelled) return;
    const frames: Array<{ frameIndex: number; timestampMs: number; bitmap: ImageBitmap }> = [];
    for (let fi = from; fi <= to; fi++) {
      const bmp = await this.provider(fi, fps);
      frames.push({ frameIndex: fi, timestampMs: (fi / Math.max(1e-3, fps)) * 1000, bitmap: bmp });
    }
    const msg: WorkerInbound = { type: "frames", frames };
    this.worker!.postMessage(msg, frames.map((f) => f.bitmap));
  }

  private async persistChunk(chunkIndex: number, flagged: number[]) {
    const plan = this.plan[chunkIndex];
    if (!plan || !this.ctx) return;
    const records: MatteFrameRecord[] = [];
    for (let fi = plan.startFrame; fi <= plan.endFrame; fi++) {
      const rec = this.chunkBuffer.get(fi);
      if (rec) records.push(rec);
    }
    this.chunkBuffer.clear();
    const rec: MatteChunkRecord = {
      setId: this.ctx.setId,
      chunkIndex,
      startFrame: plan.startFrame,
      endFrame: plan.endFrame,
      overlapFrames: plan.overlapFrames,
      frames: records,
    };
    try {
      await putChunk(rec);
    } catch (err) {
      if (err instanceof StoragePressureError) {
        this.cb.onError?.(err.message);
        this.finish();
        return;
      }
      throw err;
    }
    for (const f of flagged) this.cb.onState?.("needs_refinement");
    this.cb.onChunkPersisted?.(chunkIndex, flagged);

    this.planPos++;
    if (this.planPos >= this.plan.length || this.cancelled) {
      this.cb.onState?.(this.cancelled ? "idle" : "ready");
      this.finish();
      return;
    }
    this.cb.onState?.(this.planPos <= 1 ? "partially_ready" : "processing");
    this.postNextChunk();
  }

  private postNextChunk() {
    const plan = this.plan[this.planPos];
    if (!plan) {
      this.finish();
      return;
    }
    const msg: WorkerInbound = {
      type: "chunk",
      chunkIndex: plan.chunkIndex,
      startFrame: plan.startFrame,
      endFrame: plan.endFrame,
      overlapFrames: plan.overlapFrames,
      totalFrames: this.ctx!.totalFrames,
    };
    this.worker!.postMessage(msg);
  }

  private finish() {
    this.worker?.removeEventListener("message", this.onWorkerMessage);
    const r = this.resolveRun;
    this.resolveRun = null;
    this.rejectRun = null;
    r?.();
  }

  cancel(): void {
    this.cancelled = true;
    this.worker?.postMessage({ type: "cancel" } as WorkerInbound);
  }

  dispose(): void {
    this.worker?.postMessage({ type: "dispose" } as WorkerInbound);
    this.worker?.terminate();
    this.worker = null;
  }
}

function ctx_fps(ctx: ProcessContext): number {
  return ctx.fps;
}
