// Chunk scheduling — adapted from rotomask-web-main batching (MIT) with the reviewed changes:
// three tiers (interactive -> background segments), 5-frame overlaps for boundary validation,
// and an adaptive yield so the worker stays responsive. Frame acquisition/buffering is pulled
// by the worker (bounded window), so this module focuses on PLANS and CHUNK EXECUTION.

import type {
  ChunkPlan,
  EngineFrameInput,
  EngineMatte,
  MatteFrameRecord,
  SegmentationEngine,
} from "./types";
import { computeCoverage, computeBBox } from "./metrics";
import { evaluateFrame } from "./engine/temporal";

export interface ChunkOptions {
  interactiveFrames: number; // fast feedback window (default 30)
  segmentFrames: number; // background chunk size (default 90)
  overlapFrames: number; // boundary validation overlap (default 5)
}

export const DEFAULT_CHUNK_OPTIONS: ChunkOptions = {
  interactiveFrames: 30,
  segmentFrames: 90,
  overlapFrames: 5,
};

/** Build the ordered chunk plan. First chunk = interactive; rest = background segments with overlap. */
export function planChunks(totalFrames: number, opts: ChunkOptions = DEFAULT_CHUNK_OPTIONS): ChunkPlan[] {
  const plans: ChunkPlan[] = [];
  if (totalFrames <= 0) return plans;

  const interactiveEnd = Math.min(opts.interactiveFrames, totalFrames) - 1;
  plans.push({
    chunkIndex: 0,
    startFrame: 0,
    endFrame: interactiveEnd,
    overlapFrames: 0,
    interactive: true,
  });

  if (interactiveEnd >= totalFrames - 1) return plans;

  let start = interactiveEnd + 1;
  let chunkIndex = 1;
  while (start < totalFrames) {
    const end = Math.min(start + opts.segmentFrames - 1, totalFrames - 1);
    const isLast = end >= totalFrames - 1;
    plans.push({
      chunkIndex,
      startFrame: start,
      endFrame: end,
      overlapFrames: isLast ? 0 : opts.overlapFrames,
      interactive: false,
    });
    if (isLast) break;
    start = end - opts.overlapFrames + 1;
    if (start <= end - opts.segmentFrames + 1) start = end + 1; // safety against stall
    chunkIndex++;
  }
  return plans;
}

const YIELD_EVERY = 8;

export interface ChunkExecutionResult {
  records: MatteFrameRecord[];
  /** Last `overlap` records, exposed so the worker can validate against the next chunk's head. */
  tail: MatteFrameRecord[];
}

export async function executeChunk(
  engine: SegmentationEngine,
  plan: ChunkPlan,
  frames: Array<{ frameIndex: number; input: EngineFrameInput }>,
  analysisWidth: number,
  analysisHeight: number,
  prevTail: MatteFrameRecord[] | null,
  onProgress?: (done: number, total: number) => void,
): Promise<ChunkExecutionResult> {
  const records: MatteFrameRecord[] = [];
  let prevFinal: Uint8Array | null = prevTail ? prevTail[prevTail.length - 1].alpha : null;

  for (let i = 0; i < frames.length; i++) {
    const { frameIndex, input } = frames[i];
    const matte: EngineMatte = await engine.processFrame(input);
    const ev = evaluateFrame(prevFinal, matte.alpha);
    const record: MatteFrameRecord = {
      frameIndex,
      timestampMs: input.timestampMs,
      alpha: matte.alpha,
      coverage: computeCoverage(matte.alpha),
      bbox: computeBBox(matte.alpha, analysisWidth, analysisHeight),
      iouPrev: ev.iouPrev,
      status: ev.stable ? "ready" : "flagged",
    };
    records.push(record);
    prevFinal = matte.alpha;
    if (i % YIELD_EVERY === YIELD_EVERY - 1) await macrotask();
    onProgress?.(i + 1, frames.length);
  }

  const tail = plan.overlapFrames > 0 ? records.slice(-plan.overlapFrames) : [];
  return { records, tail };
}

function macrotask(): Promise<void> {
  return new Promise((r) => setTimeout(r, 0));
}
