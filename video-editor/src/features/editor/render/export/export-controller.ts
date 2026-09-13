/**
 * render/export/export-controller.ts — Export pipeline orchestrator
 *
 * Orchestrates: snapshot -> compile -> validate -> evaluate -> render -> encode -> mux -> download.
 * Uses the unified pipeline for preview/export parity.
 */

import type { ExportProgress, ExportResult } from "./types";
import { createExportSnapshot } from "./snapshot";
import { renderExportFrames, loadFontsForExport, PngFrameEncoder } from "./frame-renderer";
import { renderAudio, renderAudioFromNodes } from "./audio-renderer";
import { muxToMp4 } from "./mp4-muxer";
import { ExportProgressTracker } from "./progress";
import { assertAllConsumed, printSummary, resetTrace } from "../shared/export-tracer";
import { SnapshotEvaluationInput } from "../shared/evaluation-input";
import { evaluateSceneAtTime } from "../shared/preview-evaluation";
import { assertAllCapabilitiesSupported } from "../shared/capability-registry";
import { validateSnapshot } from "../shared/snapshot-validator";
import { compileScene } from "../shared/compile-scene";
import { validateScene } from "../shared/validate-scene";
import { ExportAssetProvider } from "../shared/asset-provider";
import type { AssetRequest } from "../shared/render-context";
import type { EvaluatedScene } from "../shared/evaluated-scene";
import type { AudioNode as SceneAudioNode } from "../shared/scene-ir";
import { CanvasRenderer } from "../shared/renderers/canvas-renderer";
import { buildRenderInstructions } from "../shared/render-instruction-builder";
import type { RenderInstruction } from "../shared/render-instruction";
import { createRenderStatistics, logRenderStatistics } from "../shared/render-statistics";
import { isDebugEnabled } from "../shared/debug-config";
import {
  checkpointSnapshot,
  checkpointCompilation,
  checkpointPipelineGraph,
  checkpointEvaluation,
  checkpointEvaluationSummary,
  checkpointRendererReceipt,
  checkpointCanvasDraw,
  checkpointEncoder,
  checkpointLedger,
  checkpointIntegritySummary,
  resetInstrumentor,
  isInstrumentationEnabled,
} from "../shared/pipeline-instrumentor";

// Feature flag for new pipeline
const USE_NEW_PIPELINE = true;

export async function exportProjectToMp4(
  onProgress?: (progress: ExportProgress) => void,
  signal?: AbortSignal,
): Promise<ExportResult> {
  if (isInstrumentationEnabled()) resetInstrumentor();
  console.log("[ExportController] Starting export pipeline");
  const tracker = new ExportProgressTracker(0);

  // 1. Serialize — snapshot is frozen, immutable from this point
  tracker.setStage("preparing");
  onProgress?.(tracker.getProgress());
  console.log("[ExportController] Creating snapshot...");
  const snapshot = createExportSnapshot();
  tracker.totalFrames = snapshot.totalFrames;
  console.log(`[ExportController] Snapshot created: ${snapshot.totalFrames} frames, ${snapshot.durationMs}ms`);

  // Pipeline Instrumentation: Phase 1 — Snapshot
  checkpointSnapshot(snapshot);

  // 2. Validate snapshot
  const validation = validateSnapshot(snapshot);
  if (!validation.valid) {
    const errors = validation.structural.map((e) => e.message).join(", ");
    throw new Error(`Invalid snapshot: ${errors}`);
  }

  if (USE_NEW_PIPELINE) {
    return exportWithNewPipeline(snapshot, tracker, onProgress, signal);
  } else {
    return exportWithLegacyPipeline(snapshot, tracker, onProgress, signal);
  }
}

// ─── New Pipeline ─────────────────────────────────────────────────────────

async function exportWithNewPipeline(
  snapshot: ReturnType<typeof createExportSnapshot>,
  tracker: ExportProgressTracker,
  onProgress?: (progress: ExportProgress) => void,
  signal?: AbortSignal,
): Promise<ExportResult> {
  console.log("[ExportController] Using new unified pipeline");

  const stats = createRenderStatistics();

  // 3. Create EvaluationInput
  const input = new SnapshotEvaluationInput(snapshot);

  // 4. Compile Scene IR
  tracker.setStage("preparing");
  tracker.setDetail("Compiling scene...");
  onProgress?.(tracker.getProgress());
  console.log("[ExportController] Compiling scene...");
  const scene = compileScene(input);

  // Pipeline Instrumentation: Phase 2 — Compilation
  checkpointCompilation(scene);

  // 4a. Log SceneIR contents
  const counts = { video: 0, audio: 0, caption: 0, transition: 0, effect: 0 };
  for (const node of scene.nodes) counts[node.kind]++;
  console.log("[SceneIR] Compiled:", counts);
  console.log("[SceneIR] Duration:", scene.durationMs, "ms");
  console.log("[SceneIR] nodeIndex size:", scene.nodeIndex.size);
  console.log("[SceneIR] effectIndex entries:", scene.effectIndex.size);

  // Per-node identity logging (debug mode)
  if (isDebugEnabled()) {
    for (const node of scene.nodes) {
      if (node.kind === "video") {
        console.log(
          `[SceneIR] Video: id=${node.id} src=${node.src?.substring(0, 60)} ` +
          `display=[${node.displayFrom}-${node.displayTo}] trim=[${node.trimFrom}-${node.trimTo}]`,
        );
      } else if (node.kind === "caption") {
        console.log(
          `[SceneIR] Caption: id=${node.id} words=${node.words.length} ` +
          `display=[${node.displayFrom}-${node.displayTo}]`,
        );
      } else if (node.kind === "effect") {
        console.log(
          `[SceneIR] Effect: id=${node.id} kind=${node.effectKind} ` +
          `parentClipId=${node.parentClipId} params=`,
          node.params,
        );
      } else if (node.kind === "audio") {
        console.log(
          `[SceneIR] Audio: id=${node.id} src=${node.src?.substring(0, 60)} ` +
          `startMs=${node.startMs}`,
        );
      } else if (node.kind === "transition") {
        console.log(
          `[SceneIR] Transition: id=${node.id} outgoing=${node.outgoingClipId} ` +
          `incoming=${node.incomingClipId} duration=${node.durationMs}ms`,
        );
      }
    }
  }

  if (
    counts.video === 0 &&
    snapshot.clips.some((c) => c.type === "video")
  ) {
    console.warn(
      "[SceneIR] WARNING: Expected video nodes but got 0. compileScene may be incomplete.",
    );
  }

  // 5. Validate Scene IR
  const sceneValidation = validateScene(scene);
  if (!sceneValidation.valid) {
    const errors = sceneValidation.errors.map((e) => e.message).join(", ");
    throw new Error(`Invalid scene: ${errors}`);
  }
  if (sceneValidation.warnings.length > 0) {
    for (const warning of sceneValidation.warnings) {
      console.warn(`[ExportController] Scene warning: ${warning.message}`);
    }
  }

  // Pipeline Instrumentation: Phase 3 — Pipeline Graph
  checkpointPipelineGraph(scene);

  // 6. Create AssetProvider and preload assets
  tracker.setStage("loading-fonts");
  tracker.setDetail("Loading assets...");
  onProgress?.(tracker.getProgress());
  console.log("[ExportController] Loading assets...");
  const assetProvider = new ExportAssetProvider();

  // Load fonts
  await loadFontsForExport(snapshot.fonts);

  // 6a. Preload media from SceneIR (deduplicated)
  const assetRequests: AssetRequest[] = [];
  const seenSrcs = new Set<string>();
  for (const node of scene.nodes) {
    if (node.kind === "video" && node.src && !seenSrcs.has(node.src)) {
      seenSrcs.add(node.src);
      assetRequests.push({ type: "video", src: node.src });
    }
    if (node.kind === "audio" && node.src && !seenSrcs.has(node.src)) {
      seenSrcs.add(node.src);
      assetRequests.push({ type: "audio", src: node.src });
    }
  }
  console.log(
    `[ExportController] Preloading ${assetRequests.length} unique assets...`,
  );
  await assetProvider.preload(assetRequests);

  // 6b. Create compositor registry (once, before frame loop)
  // NOTE: Transition compositing now owned by preview-evaluation.ts (resolvedRenderStyle).
  // CompositorRegistry retained for potential future use only.

  // 7. Create renderer
  const renderer = new CanvasRenderer();
  await renderer.initialize(snapshot.width, snapshot.height);

  // 8. Render frames
  tracker.setStage("rendering-frames");
  tracker.setDetail("Rendering frames...");
  onProgress?.(tracker.getProgress());
  console.log("[ExportController] Starting frame rendering...");
  const encoder = new PngFrameEncoder();
  await encoder.init(snapshot.width, snapshot.height, snapshot.fps);

  const { startFrame, endFrame, fps } = snapshot;
  const totalFrames = endFrame - startFrame;

  for (let frame = startFrame; frame <= endFrame; frame++) {
    if (signal?.aborted)
      throw new DOMException("Aborted", "AbortError");

    const frameStart = performance.now();
    const timeMs = (frame / fps) * 1000;

    // Evaluate — canonical evaluator (same as preview)
    const evalStart = performance.now();
    const evaluatedScene = evaluateSceneAtTime(input, timeMs);
    stats.totalEvaluateMs += performance.now() - evalStart;

    // Pipeline Instrumentation: Phase 4 — Evaluation (sample 5 frames)
    if (isInstrumentationEnabled()) {
      const frameIdx = frame - startFrame;
      const sampleFrames = [
        startFrame,
        Math.floor(startFrame + totalFrames * 0.25),
        Math.floor(startFrame + totalFrames * 0.5),
        Math.floor(startFrame + totalFrames * 0.75),
        endFrame,
      ];
      if (sampleFrames.includes(frame)) {
        checkpointEvaluation(frame, evaluatedScene.clips.map((c) => c.clipId), scene);
      }
    }

    // Conditional assertion: fail fast when pipeline is clearly broken
    const isInsideProjectDuration = timeMs >= 0 && timeMs < scene.durationMs;
    const hasExpectedNodes = scene.nodes.some(
      (n) => n.kind === "video" || n.kind === "caption",
    );
    if (isInsideProjectDuration && hasExpectedNodes && evaluatedScene.clips.length === 0) {
      throw new Error(
        `[ExportController] Frame ${frame} @ ${timeMs.toFixed(1)}ms: ` +
        `zero active clips but SceneIR has ${scene.nodes.length} nodes. ` +
        `Pipeline is not compositing.`,
      );
    }

    // Resolve media for visible video clips
    const resolveStart = performance.now();
    const media = await resolveMediaForFrame(evaluatedScene, scene, assetProvider, timeMs);
    stats.totalResolveMs += performance.now() - resolveStart;
    stats.videoFramesDecoded += media.length;

    // Build render instructions (pure function)
    const instructions = buildRenderInstructions(evaluatedScene, media);

    // Render
    const renderStart = performance.now();
    renderer.renderFromInstructions(instructions, evaluatedScene);
    stats.totalRenderMs += performance.now() - renderStart;

    // Pipeline Instrumentation: Phase 5 & 6 — Renderer Receipt + Canvas Draw (sample first frame only)
    if (isInstrumentationEnabled()) {
      const frameIdx = frame - startFrame;
      if (frameIdx === 0) {
        const receivedIds = evaluatedScene.clips.map((c) => c.clipId);
        checkpointRendererReceipt(receivedIds);
        checkpointCanvasDraw(renderer.getLastDrawOperations());
      }
    }

    // Encode
    const encodeStart = performance.now();
    await encoder.encodeFrame(renderer.getCanvas()!);
    stats.totalEncodeMs += performance.now() - encodeStart;

    const totalTime = performance.now() - frameStart;
    stats.framesRendered++;
    stats.peakFrameTimeMs = Math.max(stats.peakFrameTimeMs, totalTime);

    const frameIdx = frame - startFrame;
    if (
      frameIdx % 30 === 0 ||
      frameIdx === totalFrames - 1 ||
      frameIdx < 3
    ) {
      const evalMs = performance.now() - evalStart;
      const resolveMs = performance.now() - resolveStart;
      const renderMs = performance.now() - renderStart;
      const encodeMs = performance.now() - encodeStart;
      console.log(
        `[ExportController] Frame ${frameIdx + 1}/${totalFrames} ` +
          `Total:${totalTime.toFixed(1)}ms ` +
          `eval=${evalMs.toFixed(1)}ms resolve=${resolveMs.toFixed(1)}ms ` +
          `render=${renderMs.toFixed(1)}ms encode=${encodeMs.toFixed(1)}ms`,
      );
      // Per-frame clip identity (debug mode)
      if (isDebugEnabled()) {
        console.log(
          `[ExportController] Frame ${frameIdx + 1}: ` +
          `evaluatedClips=${evaluatedScene.clips.length} ` +
          `mediaResolved=${media.length} ` +
          `sceneNodes=${scene.nodes.length}`,
        );
        for (const clip of evaluatedScene.clips) {
          console.log(
            `[ExportController]   active: kind=${clip.type} clipId=${clip.clipId} ` +
            `opacity=${clip.compositing.opacity.toFixed(2)} transitionOpacity=${clip.transitionOpacity.toFixed(2)}`,
          );
        }
      }
    }

    tracker.setDetail(
      `Rendering frame ${frameIdx + 1} of ${totalFrames}`,
    );
    onProgress?.(tracker.updateFrame(frameIdx));
  }

  if (signal?.aborted)
    throw new DOMException("Aborted", "AbortError");

  // Pipeline Instrumentation: Phase 4.5 — Evaluation Summary
  if (isInstrumentationEnabled()) {
    checkpointEvaluationSummary();
  }

  const encodedFrames = await encoder.finalize();

  // Pipeline Instrumentation: Phase 7 — Encoder
  if (isInstrumentationEnabled()) {
    checkpointEncoder(totalFrames, startFrame, endFrame);
  }

  // 9. Render audio from SceneIR AudioNodes
  tracker.setStage("rendering-audio");
  tracker.setDetail("Mixing audio...");
  onProgress?.(tracker.getProgress());
  const audioNodes = scene.nodes.filter(
    (n): n is SceneAudioNode => n.kind === "audio",
  );
  const audioBlob = await renderAudioFromNodes(
    audioNodes,
    assetProvider,
    snapshot.durationMs,
  );

  // 10. Mux MP4
  tracker.setStage("muxing-mp4");
  tracker.setDetail("Encoding MP4...");
  onProgress?.(tracker.getProgress());
  const mp4Blob = await muxToMp4({
    frames: encodedFrames,
    audio: audioBlob,
    fps: snapshot.fps,
    width: snapshot.width,
    height: snapshot.height,
    onProgress: (p) => {
      tracker.setDetail(`Muxing: ${Math.round(p * 100)}%`);
      onProgress?.(tracker.getProgress());
    },
  });

  // 11. Verify blob
  if (mp4Blob.size === 0) {
    throw new Error(
      "Export produced an empty MP4 file. The export may have failed silently.",
    );
  }

  const mp4ArrayBuffer = await mp4Blob.arrayBuffer();
  const mp4Uint8 = new Uint8Array(mp4ArrayBuffer);
  if (mp4Uint8.byteLength >= 8) {
    const ftyp = String.fromCharCode(
      mp4Uint8[4],
      mp4Uint8[5],
      mp4Uint8[6],
      mp4Uint8[7],
    );
    if (ftyp !== "ftyp") {
      throw new Error(
        `MP4 validation failed: expected "ftyp" header but found "${ftyp}".`,
      );
    }
  }
  if (mp4Uint8.byteLength < 1024) {
    throw new Error(
      `MP4 validation failed: file is suspiciously small (${mp4Uint8.byteLength} bytes).`,
    );
  }

  // 12. Done
  const url = URL.createObjectURL(mp4Blob);
  tracker.setStage("done");
  onProgress?.({ ...tracker.getProgress(), progress: 1 });

  // Log statistics
  stats.averageFrameTimeMs =
    stats.framesRendered > 0
      ? (stats.totalRenderMs +
          stats.totalEncodeMs +
          stats.totalEvaluateMs +
          stats.totalResolveMs) /
        stats.framesRendered
      : 0;
  logRenderStatistics(stats);

  // Cleanup
  assetProvider.dispose();
  renderer.dispose();
  printSummary();
  resetTrace();

  // Pipeline Instrumentation: Phase 8 — Ledger + Integrity Summary
  if (isInstrumentationEnabled()) {
    checkpointLedger();
    checkpointIntegritySummary();
  }

  return {
    blob: mp4Blob,
    url,
    filename: `${snapshot.name || "exported-video"}.mp4`,
    durationMs: snapshot.durationMs,
    width: snapshot.width,
    height: snapshot.height,
  };
}

// ─── Media Resolution ──────────────────────────────────────────────────────

interface MediaFrame {
  readonly nodeId: string;
  readonly image: CanvasImageSource;
  readonly timestampMs: number;
}

/**
 * Resolve media for all visible video clips at the given time.
 *
 * Iterates the evaluated scene's active clips (not SceneIR nodes).
 * Computes local media time: project time minus clip display offset plus trim.
 */
async function resolveMediaForFrame(
  scene: EvaluatedScene,
  sceneIR: import("../shared/scene-ir").SceneIR,
  assetProvider: ExportAssetProvider,
  timeMs: number,
): Promise<readonly MediaFrame[]> {
  const mediaFrames: MediaFrame[] = [];

  for (const clip of scene.clips) {
    if (clip.type !== "video") continue;

    const node = sceneIR.nodeIndex.get(clip.clipId);
    if (!node || node.kind !== "video") continue;

    const handle = await assetProvider.getVideoDecoder(node.src);
    if (!handle) continue;

    // Seek to local media time: project time minus clip display offset plus trim
    const localMediaTimeMs = timeMs - node.displayFrom + node.trimFrom;
    const image = await handle.seek(localMediaTimeMs);
    if (image) {
      mediaFrames.push({ nodeId: node.id, image, timestampMs: timeMs });
    }
  }

  return mediaFrames;
}

// ─── Legacy Pipeline (preserved for bisection) ────────────────────────────

async function exportWithLegacyPipeline(
  snapshot: ReturnType<typeof createExportSnapshot>,
  tracker: ExportProgressTracker,
  onProgress?: (progress: ExportProgress) => void,
  signal?: AbortSignal,
): Promise<ExportResult> {
  console.log("[ExportController] Using legacy pipeline");

  // 3. Create EvaluationInput and check capabilities
  const input = new SnapshotEvaluationInput(snapshot);
  const testScene = evaluateSceneAtTime(input, snapshot.startFrame / snapshot.fps * 1000);
  assertAllCapabilitiesSupported(testScene);
  console.log(`[ExportController] Capability check passed: ${testScene.clips.length} clips`);

  // 4. Load fonts — into document.fonts (shared, non-destructive)
  tracker.setStage("loading-fonts");
  tracker.setDetail("Loading fonts...");
  onProgress?.(tracker.getProgress());
  console.log("[ExportController] Loading fonts...");
  await loadFontsForExport(snapshot.fonts);
  console.log("[ExportController] Fonts loaded");

  // 5. Render frames via FrameEncoder (v1: PNG, future: WebCodecs)
  tracker.setStage("rendering-frames");
  tracker.setDetail("Rendering frames...");
  onProgress?.(tracker.getProgress());
  console.log("[ExportController] Starting frame rendering...");
  const encoder = new PngFrameEncoder();

  await renderExportFrames(
    snapshot,
    encoder,
    (frame) => {
      tracker.setDetail(`Rendering frame ${frame + 1} of ${snapshot.totalFrames}`);
      onProgress?.(tracker.updateFrame(frame));
    },
    signal
  );

  if (signal?.aborted) throw new DOMException("Aborted", "AbortError");

  const encodedFrames = await encoder.finalize();

  // Passive tracer — assert all features were consumed
  assertAllConsumed();

  // 6. Render audio — uses OfflineAudioContext, fully offline
  tracker.setStage("rendering-audio");
  tracker.setDetail("Mixing audio...");
  onProgress?.(tracker.getProgress());
  const audioBlob = await renderAudio(snapshot);

  // 7. Mux MP4 — combine encoded frames + audio via FFmpeg.wasm
  tracker.setStage("muxing-mp4");
  tracker.setDetail("Encoding MP4...");
  onProgress?.(tracker.getProgress());
  const mp4Blob = await muxToMp4({
    frames: encodedFrames,
    audio: audioBlob,
    fps: snapshot.fps,
    width: snapshot.width,
    height: snapshot.height,
    onProgress: (p) => {
      tracker.setDetail(`Muxing: ${Math.round(p * 100)}%`);
      onProgress?.(tracker.getProgress());
    },
  });

  // 8. Verify blob before download
  if (mp4Blob.size === 0) {
    throw new Error("Export produced an empty MP4 file. The export may have failed silently.");
  }

  // 8a. Validate MP4 header (ftyp box at offset 4-7 should be "ftyp")
  const mp4ArrayBuffer = await mp4Blob.arrayBuffer();
  const mp4Uint8 = new Uint8Array(mp4ArrayBuffer);
  if (mp4Uint8.byteLength >= 8) {
    const ftyp = String.fromCharCode(mp4Uint8[4], mp4Uint8[5], mp4Uint8[6], mp4Uint8[7]);
    if (ftyp !== "ftyp") {
      throw new Error(`MP4 validation failed: expected "ftyp" header but found "${ftyp}". The output file is corrupted.`);
    }
  }
  if (mp4Uint8.byteLength < 1024) {
    throw new Error(`MP4 validation failed: file is suspiciously small (${mp4Uint8.byteLength} bytes).`);
  }

  // 9. Done — re-create blob from validated buffer
  const url = URL.createObjectURL(mp4Blob);
  tracker.setStage("done");
  onProgress?.({ ...tracker.getProgress(), progress: 1 });

  // Passive tracer — print summary at end of export
  printSummary();
  resetTrace();

  return {
    blob: mp4Blob,
    url,
    filename: `${snapshot.name || "exported-video"}.mp4`,
    durationMs: snapshot.durationMs,
    width: snapshot.width,
    height: snapshot.height,
  };
}
