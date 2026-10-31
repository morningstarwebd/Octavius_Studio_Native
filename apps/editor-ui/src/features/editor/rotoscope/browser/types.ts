// Browser-native rotoscope subsystem — public types and data model.
//
// Adapted from rotomask-web-main (MIT) with the architectural changes reviewed for
// Octavius Studio: timestamp-driven engine abstraction, analysis-resolution mattes with
// explicit transform metadata, chunked IndexedDB storage, and a first-class editor state
// model so the timeline can visualize rotoscope progress.

/** Normalized bounding box (0..1 on each axis). */
export interface BBox {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/**
 * Top-level editor state for a clip's rotoscope processing. The matte store is NOT the
 * only source of truth — the editor surface and timeline read this to render progress.
 */
export type RotoscopeState =
  | "idle"
  | "analyzing" // first interactive chunk running
  | "partially_ready" // interactive chunk done, background chunks pending
  | "processing" // background chunks running
  | "ready" // entire required range processed
  | "needs_refinement" // anomalies flagged, awaiting user
  | "error";

/** Per-frame matte lifecycle state. */
export type FrameMatteStatus =
  | "unprocessed"
  | "processing"
  | "ready"
  | "edited" // user commands applied on top of AI base
  | "flagged" // temporal anomaly detected
  | "failed";

/**
 * Persistent matte set descriptor. Stored as the IndexedDB "sets" record.
 * The matte itself lives at ANALYSIS resolution; transform metadata maps it back to source.
 */
export interface MatteSetMeta {
  setId: string; // === clipId for the active set
  clipId: string;
  sourceHash: string; // identity of the source media (e.g. file hash / src + mtime)
  /** Content revision head: every committed change publishes version+1. */
  version: number;
  sourceWidth: number;
  sourceHeight: number;
  analysisWidth: number;
  analysisHeight: number;
  fps: number; // effective fps of the source
  totalFrames: number;
  createdAt: number;
  updatedAt: number;
}

/** One chunk's persisted frames. */
export interface MatteChunkRecord {
  setId: string;
  chunkIndex: number;
  startFrame: number; // inclusive
  endFrame: number; // inclusive
  overlapFrames: number;
  frames: MatteFrameRecord[];
}

/** A single frame's matte + diagnostics. */
export interface MatteFrameRecord {
  frameIndex: number;
  timestampMs: number;
  alpha: Uint8Array; // length === analysisWidth * analysisHeight (0 or 255, person=255)
  coverage: number; // 0..1 foreground fraction
  bbox: BBox | null;
  iouPrev: number | null; // IoU vs previous frame's matte (stability diagnostic)
  status: FrameMatteStatus;
}

// ---- Engine abstraction ---------------------------------------------------

export type SegmentationDelegate = "gpu" | "cpu";
export type EngineMode = "video" | "image";

/**
 * Anything MediaPipe (and future models) can consume as a frame. The engine owns
 * frame/timestamp semantics; the panel never assumes a specific backend.
 */
export type FrameSource =
  | ImageBitmap
  | HTMLCanvasElement
  | OffscreenCanvas
  | HTMLVideoElement;

export interface EngineFrameInput {
  frame: FrameSource;
  timestampMs: number;
}

export interface EngineMatte {
  alpha: Uint8Array;
  width: number;
  height: number;
}

export interface EngineInitResult {
  available: boolean;
  mode: EngineMode | null;
  delegate: SegmentationDelegate | null;
  reason?: string;
}

/**
 * The contract every segmentation backend implements. `processFrame` is timestamp driven
 * so VIDEO mode, IMAGE mode, WebCodecs, and future models are all interchangeable upstream.
 */
export interface SegmentationEngine {
  readonly mode: EngineMode;
  initialize(): Promise<EngineInitResult>;
  processFrame(input: EngineFrameInput): Promise<EngineMatte>;
  dispose(): void;
}

// ---- Commands (deterministic, replayable) --------------------------------

export type CommandKind = "brushStroke" | "grow" | "shrink" | "smooth" | "feather";

/**
 * Scope of a command across frames. Replaying the command log onto the AI base matte must
 * always reconstruct the final matte — so every command is explicit and deterministic.
 */
export type FrameScope =
  | { kind: "current"; frameIndex: number }
  | { kind: "next"; frameIndex: number; count: number }
  | { kind: "segment"; startFrame: number; endFrame: number };

export interface BrushStrokeCommand {
  id: string;
  kind: "brushStroke";
  scope: FrameScope;
  type: "add" | "erase";
  brushSize: number; // analysis-resolution px
  opacity: number; // 0..1
  feather: number; // edge softness px
  points: Array<[number, number]>; // normalized 0..1 coords
  createdAt: number;
}

export interface MorphCommand {
  id: string;
  kind: "grow" | "shrink" | "smooth" | "feather";
  scope: FrameScope;
  radius: number; // morph radius in analysis px (feather uses it as softness)
  createdAt: number;
}

export type RotoscopeCommand = BrushStrokeCommand | MorphCommand;

// ---- Chunk scheduling -----------------------------------------------------

export interface ChunkPlan {
  chunkIndex: number;
  startFrame: number; // inclusive
  endFrame: number; // inclusive
  overlapFrames: number;
  interactive: boolean; // first chunk only — fast feedback window
}

// ---- Worker protocol ------------------------------------------------------

export interface RotoscopeEngineConfig {
  analysisWidth: number;
  analysisHeight: number;
  selfieModelUrl: string;
  wasmBaseUrl: string;
}

export type WorkerInbound =
  | { type: "init"; config: RotoscopeEngineConfig; sampleBitmap: ImageBitmap }
  | {
      type: "chunk";
      chunkIndex: number;
      startFrame: number;
      endFrame: number;
      overlapFrames: number;
      totalFrames: number;
    }
  | { type: "frames"; frames: Array<{ frameIndex: number; timestampMs: number; bitmap: ImageBitmap }> }
  | { type: "cancel" }
  | { type: "dispose" };

export type WorkerOutbound =
  | { type: "ready"; mode: EngineMode; delegate: SegmentationDelegate }
  | { type: "unavailable"; reason: string }
  | { type: "needFrames"; fromFrame: number; toFrame: number; maxInFlight: number }
  | { type: "frameDone"; frameIndex: number; alpha: ArrayBuffer; width: number; height: number; coverage: number; bbox: BBox | null; iouPrev: number | null }
  | { type: "chunkDone"; chunkIndex: number; boundaryFlagged: number[] }
  | { type: "progress"; done: number; total: number }
  | { type: "error"; message: string }
  | { type: "cancelled" };

export const ROTOSCOPE_MATTE_VERSION = 1;
