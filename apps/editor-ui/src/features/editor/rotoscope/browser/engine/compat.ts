// MediaPipe compatibility probe — run this FIRST (inside the worker) before committing to a mode.
//
// Per the architecture review, do not assume the installed version (@mediapipe/tasks-vision@0.10.18)
// behaves exactly like docs. We probe: VIDEO mode exists, GPU delegate works, CPU delegate works,
// timestamps are accepted, output dims are correct, and segmentation actually runs. If VIDEO mode
// fails we fall back to IMAGE mode + a separate temporal-stabilization layer (see temporal.ts),
// and the rest of Octavius never learns which path was taken.

import {
  FilesetResolver,
  ImageSegmenter,
  type ImageSegmenterResult,
} from "@mediapipe/tasks-vision";
import type { EngineFrameInput, EngineMode, FrameSource, SegmentationDelegate } from "../types";

export interface CompatReport {
  videoModeSupported: boolean;
  gpuDelegate: boolean;
  cpuDelegate: boolean;
  outputWidth: number;
  outputHeight: number;
  dimensionsCorrect: boolean;
  sampleSegmentMs: number;
  reason?: string;
}

async function makeSegmenter(
  wasmBaseUrl: string,
  modelUrl: string,
  delegate: SegmentationDelegate,
  mode: EngineMode,
): Promise<ImageSegmenter | null> {
  try {
    const fileset = await FilesetResolver.forVisionTasks(wasmBaseUrl);
    return await ImageSegmenter.createFromOptions(fileset, {
      baseOptions: { modelAssetPath: modelUrl, delegate: delegate === "gpu" ? "GPU" : "CPU" },
      runningMode: mode === "video" ? "VIDEO" : "IMAGE",
      outputCategoryMask: true,
      outputConfidenceMasks: true,
    });
  } catch {
    return null;
  }
}

/** Call segmentForVideo, accepting BOTH the callback form and the (older) sync-return form. */
async function runVideoSegment(
  seg: ImageSegmenter,
  frame: FrameSource,
  ts: number,
): Promise<ImageSegmenterResult | null> {
  return new Promise((resolve) => {
    let settled = false;
    const finish = (r: ImageSegmenterResult | null | undefined) => {
      if (settled) return;
      settled = true;
      resolve(r ?? null);
    };
    try {
      const r = seg.segmentForVideo(frame, ts, (res) => finish(res));
      const sync = r as unknown as ImageSegmenterResult | null;
      if (sync) finish(sync);
    } catch {
      finish(null);
    }
  });
}

export async function runCompatCheck(
  sample: FrameSource,
  opts: { wasmBaseUrl: string; selfieModelUrl: string },
): Promise<CompatReport> {
  const base: CompatReport = {
    videoModeSupported: false,
    gpuDelegate: false,
    cpuDelegate: false,
    outputWidth: 0,
    outputHeight: 0,
    dimensionsCorrect: false,
    sampleSegmentMs: 0,
  };

  // --- GPU / VIDEO ---
  let seg = await makeSegmenter(opts.wasmBaseUrl, opts.selfieModelUrl, "gpu", "video");
  if (seg) {
    base.gpuDelegate = true;
    try {
      const t0 = performance.now();
      const r0 = await runVideoSegment(seg, sample, 0);
      await runVideoSegment(seg, sample, 33);
      await runVideoSegment(seg, sample, 66);
      base.sampleSegmentMs = performance.now() - t0;
      if (r0) {
        base.videoModeSupported = true;
        const dims = maskDims(r0);
        base.outputWidth = dims.w;
        base.outputHeight = dims.h;
        base.dimensionsCorrect = dims.w > 0 && dims.h > 0;
      }
    } catch (err) {
      base.reason = `VIDEO/GPU probe failed: ${(err as Error).message}`;
    }
    seg.close();
  }

  if (base.videoModeSupported) return base;

  // --- CPU / VIDEO ---
  seg = await makeSegmenter(opts.wasmBaseUrl, opts.selfieModelUrl, "cpu", "video");
  if (seg) {
    base.cpuDelegate = true;
    try {
      const r0 = await runVideoSegment(seg, sample, 0);
      await runVideoSegment(seg, sample, 33);
      if (r0) {
        base.videoModeSupported = true;
        const dims = maskDims(r0);
        base.outputWidth = dims.w;
        base.outputHeight = dims.h;
        base.dimensionsCorrect = dims.w > 0 && dims.h > 0;
      }
    } catch {
      /* fall through to IMAGE */
    }
    seg.close();
  }
  if (base.videoModeSupported) {
    base.reason = "VIDEO mode works on CPU only (GPU delegate unavailable in this worker)";
    return base;
  }

  // --- IMAGE mode fallback probe ---
  seg = await makeSegmenter(opts.wasmBaseUrl, opts.selfieModelUrl, "cpu", "image");
  if (seg) {
    base.cpuDelegate = true;
    try {
      const r0 = await seg.segment(sample);
      if (r0) {
        const dims = maskDims(r0);
        base.outputWidth = dims.w;
        base.outputHeight = dims.h;
        base.dimensionsCorrect = dims.w > 0 && dims.h > 0;
        base.reason = "VIDEO mode unsupported in this build; IMAGE mode fallback available";
      }
    } catch (err) {
      base.reason = `IMAGE fallback probe failed: ${(err as Error).message}`;
    }
    seg.close();
  }
  return base;
}

function maskDims(r: ImageSegmenterResult): { w: number; h: number } {
  if (r.categoryMask) {
    const buf = r.categoryMask.getAsUint8Array();
    return { w: r.categoryMask.width, h: buf.length / Math.max(1, r.categoryMask.width) };
  }
  if (r.confidenceMasks && r.confidenceMasks.length > 0) {
    const buf = r.confidenceMasks[0].getAsFloat32Array();
    return { w: r.confidenceMasks[0].width, h: buf.length / Math.max(1, r.confidenceMasks[0].width) };
  }
  return { w: 0, h: 0 };
}

export type { EngineFrameInput };
