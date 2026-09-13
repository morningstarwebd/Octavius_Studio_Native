// MediaPipe segmentation engine — implements the timestamp-driven SegmentationEngine contract.
//
// Mode/delegate are RESOLVED UPSTREAM by the compat probe (engine/compat.ts) so the panel and
// worker never branch on MediaPipe specifics. The engine itself only knows: build a segmenter,
// and for each frame return a matte. VIDEO mode enforces strictly monotonically increasing
// timestamps (required by MediaPipe); a fresh engine instance is created per chunk so each chunk
// run stays monotonic on its own.

import {
  FilesetResolver,
  ImageSegmenter,
  type ImageSegmenterResult,
} from "@mediapipe/tasks-vision";
import type {
  EngineFrameInput,
  EngineInitResult,
  EngineMatte,
  EngineMode,
  RotoscopeEngineConfig,
  SegmentationDelegate,
  SegmentationEngine,
} from "../types";

export interface ResolvedBackend {
  mode: EngineMode;
  delegate: SegmentationDelegate;
}

export class MediaPipeSegmentationEngine implements SegmentationEngine {
  readonly mode: EngineMode;
  private delegate: SegmentationDelegate;
  private config: RotoscopeEngineConfig;
  private segmenter: ImageSegmenter | null = null;
  private lastTs = Number.NEGATIVE_INFINITY;

  constructor(config: RotoscopeEngineConfig, resolved: ResolvedBackend) {
    this.config = config;
    this.mode = resolved.mode;
    this.delegate = resolved.delegate;
  }

  async initialize(): Promise<EngineInitResult> {
    try {
      const fileset = await FilesetResolver.forVisionTasks(this.config.wasmBaseUrl);
      this.segmenter = await ImageSegmenter.createFromOptions(fileset, {
        baseOptions: { modelAssetPath: this.config.selfieModelUrl, delegate: this.delegate === "gpu" ? "GPU" : "CPU" },
        runningMode: this.mode === "video" ? "VIDEO" : "IMAGE",
        outputCategoryMask: true,
        outputConfidenceMasks: true,
      });
      return { available: true, mode: this.mode, delegate: this.delegate };
    } catch (err) {
      return {
        available: false,
        mode: null,
        delegate: null,
        reason: `Failed to build segmenter (${(err as Error).message})`,
      };
    }
  }

  async processFrame(input: EngineFrameInput): Promise<EngineMatte> {
    if (!this.segmenter) throw new Error("Engine not initialized");
    if (this.mode === "video") {
      if (!(input.timestampMs > this.lastTs)) {
        throw new Error(
          `Non-monotonic timestamp ${input.timestampMs} (last ${this.lastTs}). ` +
            `Each chunk must use a fresh engine instance.`,
        );
      }
      this.lastTs = input.timestampMs;
      const result = await runVideo(this.segmenter, input.frame, input.timestampMs);
      return toMatte(result);
    }
    const result = await this.segmenter.segment(input.frame);
    return toMatte(result);
  }

  dispose(): void {
    this.segmenter?.close();
    this.segmenter = null;
  }
}

async function runVideo(
  seg: ImageSegmenter,
  frame: EngineFrameInput["frame"],
  ts: number,
): Promise<ImageSegmenterResult> {
  return new Promise((resolve, reject) => {
    let settled = false;
    const finish = (r: ImageSegmenterResult | null | undefined) => {
      if (settled) return;
      settled = true;
      if (r) resolve(r);
      else reject(new Error("segmentForVideo returned no result"));
    };
    try {
      const r = seg.segmentForVideo(frame, ts, (res) => finish(res));
      const sync = r as unknown as ImageSegmenterResult | null;
      if (sync) finish(sync);
    } catch (err) {
      reject(err as Error);
    }
  });
}

function toMatte(r: ImageSegmenterResult): EngineMatte {
  if (r.confidenceMasks && r.confidenceMasks.length > 0) {
    const m = r.confidenceMasks[0];
    const f = m.getAsFloat32Array();
    const w = m.width;
    const h = f.length / w;
    const out = new Uint8Array(f.length);
    for (let i = 0; i < f.length; i++) out[i] = Math.max(0, Math.min(255, Math.round(f[i] * 255)));
    return { alpha: out, width: w, height: h };
  }
  const m = r.categoryMask;
  if (!m) throw new Error("Segmenter returned neither confidence nor category mask");
  const u = m.getAsUint8Array();
  const w = m.width;
  const h = u.length / w;
  const out = new Uint8Array(u.length);
  for (let i = 0; i < u.length; i++) out[i] = u[i] === 1 ? 255 : 0;
  return { alpha: out, width: w, height: h };
}
