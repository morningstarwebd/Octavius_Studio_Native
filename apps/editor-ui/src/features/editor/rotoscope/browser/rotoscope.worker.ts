// Rotoscope Web Worker — owns the segmentation engine and runs chunk processing off the main
// thread. Frame acquisition stays on the main thread (Phase 1: <video> seek -> ImageBitmap), and
// frames are PULLED in bounded batches (transferred, then closed) so runtime memory stays bounded
// per the review (storage pressure != RAM). A fresh engine instance is created per chunk so VIDEO
// mode timestamps stay monotonic within each run.

import type {
  EngineFrameInput,
  EngineMode,
  RotoscopeEngineConfig,
  SegmentationDelegate,
  WorkerInbound,
  WorkerOutbound,
} from "./types";
import { runCompatCheck, type CompatReport } from "./engine/compat";
import { MediaPipeSegmentationEngine, type ResolvedBackend } from "./engine/mediapipe-engine";
import { executeChunk, type ChunkExecutionResult } from "./chunk-scheduler";

const ctx = self as unknown as {
  postMessage(message: WorkerOutbound, transfer?: Transferable[]): void;
};

let config: RotoscopeEngineConfig | null = null;
let engine: MediaPipeSegmentationEngine | null = null;
let backend: ResolvedBackend | null = null;
let cancelled = false;

interface ActiveChunk {
  chunkIndex: number;
  startFrame: number;
  endFrame: number;
  overlapFrames: number;
  totalFrames: number;
  nextFrame: number; // next frame index to request
  buffered: Array<{ frameIndex: number; input: EngineFrameInput }>;
}
let active: ActiveChunk | null = null;
let prevTail: import("./types").MatteFrameRecord[] | null = null;

function post(msg: WorkerOutbound, transfer: Transferable[] = []) {
  ctx.postMessage(msg, transfer);
}

self.onmessage = async (ev: MessageEvent<WorkerInbound>) => {
  const msg = ev.data;
  switch (msg.type) {
    case "init":
      await onInit(msg.config, msg.sampleBitmap);
      break;
    case "chunk":
      startChunk(msg);
      break;
    case "frames":
      onFrames(msg.frames);
      break;
    case "cancel":
      cancelled = true;
      break;
    case "dispose":
      engine?.dispose();
      engine = null;
      break;
  }
};

async function onInit(cfg: RotoscopeEngineConfig, sample: ImageBitmap) {
  config = cfg;
  if (!sample) {
    post({ type: "unavailable", reason: "No sample frame provided for compat probe" });
    return;
  }
  let report: CompatReport;
  try {
    report = await runCompatCheck(sample, { wasmBaseUrl: cfg.wasmBaseUrl, selfieModelUrl: cfg.selfieModelUrl });
  } finally {
    sample.close();
  }
  if (!report.dimensionsCorrect) {
    post({ type: "unavailable", reason: report.reason ?? "Segmenter produced no output" });
    return;
  }
  const mode: EngineMode = report.videoModeSupported ? "video" : "image";
  const delegate: SegmentationDelegate = report.gpuDelegate ? "gpu" : "cpu";
  backend = { mode, delegate };
  engine = new MediaPipeSegmentationEngine(cfg, backend);
  const init = await engine.initialize();
  if (!init.available) {
    post({ type: "unavailable", reason: init.reason ?? "Engine init failed" });
    return;
  }
  post({ type: "ready", mode, delegate });
}

function startChunk(msg: Extract<WorkerInbound, { type: "chunk" }>) {
  if (!engine || cancelled) return;
  active = {
    chunkIndex: msg.chunkIndex,
    startFrame: msg.startFrame,
    endFrame: msg.endFrame,
    overlapFrames: msg.overlapFrames,
    totalFrames: msg.totalFrames,
    nextFrame: msg.startFrame,
    buffered: [],
  };
  requestBatch();
}

function requestBatch() {
  if (!active || cancelled) return;
  const maxInFlight = 4;
  if (active.nextFrame > active.endFrame) {
    runActiveChunk();
    return;
  }
  post({
    type: "needFrames",
    fromFrame: active.nextFrame,
    toFrame: Math.min(active.nextFrame + maxInFlight - 1, active.endFrame),
    maxInFlight,
  });
  active.nextFrame += maxInFlight;
}

function onFrames(frames: Array<{ frameIndex: number; timestampMs: number; bitmap: ImageBitmap }>) {
  if (!active) return;
  for (const f of frames) {
    active.buffered.push({
      frameIndex: f.frameIndex,
      input: { frame: f.bitmap, timestampMs: f.timestampMs },
    });
  }
  requestBatch();
}

async function runActiveChunk() {
  if (!active || !engine || !config) return;
  let result: ChunkExecutionResult;
  try {
    result = await executeChunk(
      engine,
      {
        chunkIndex: active.chunkIndex,
        startFrame: active.startFrame,
        endFrame: active.endFrame,
        overlapFrames: active.overlapFrames,
        interactive: active.chunkIndex === 0,
      },
      active.buffered,
      config.analysisWidth,
      config.analysisHeight,
      prevTail,
      (done, total) => post({ type: "progress", done, total }),
    );
  } catch (err) {
    post({ type: "error", message: (err as Error).message });
    return;
  }

  // Stream each frame's matte back (transfer alpha buffers). Main thread persists the chunk.
  for (const rec of result.records) {
    const buf = rec.alpha.buffer as ArrayBuffer;
    post(
      {
        type: "frameDone",
        frameIndex: rec.frameIndex,
        alpha: buf,
        width: config.analysisWidth,
        height: config.analysisHeight,
        coverage: rec.coverage,
        bbox: rec.bbox,
        iouPrev: rec.iouPrev,
      },
      [buf],
    );
  }

  // Boundary / stability flagging. Per-frame temporal evaluation inside executeChunk already
  // marks unstable frames (including chunk-boundary overlaps vs prevTail); surface those as
  // flagged. We flag, never blend (see engine/temporal.ts).
  const boundaryFlagged: number[] = result.records
    .filter((r) => r.status === "flagged")
    .map((r) => r.frameIndex);
  prevTail = result.tail.length > 0 ? result.tail : null;

  post({ type: "chunkDone", chunkIndex: active.chunkIndex, boundaryFlagged });
  active = null;

  if (cancelled) post({ type: "cancelled" });
}
