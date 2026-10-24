import { encodeTransitionParams } from "../../transitions/params";
import { getTransitionDef } from "../../data/video-transitions";
import { dbg, dbgThrottled } from "../../utils/debug-logger";
import {
  isTransitionDebugEnabled,
  transitionDebug,
  captureResourceSnapshot,
  logResourceSnapshot,
  transitionPerfStats,
  FrameBudgetDetector,
  type FrameTiming,
} from "../../render/transition-debug";
import { handoffTelemetry } from "./../handoff-telemetry";
import { logBoundaryWindow, printDiagnosticSummary, type DiagnosticsTracker } from "./diagnostics";
import { handleBoundaryHold } from "./boundary-hold";
import { resolveSources } from "./source-resolver";
import type { TransitionEngine } from "../../render/transition-engine";
import type { SourceBaker } from "./source-baker";

export interface RenderPipelineContext {
  engine: TransitionEngine;
  canvas: HTMLCanvasElement;
  at: any;
  size: { width: number; height: number };
  timeMs: number;
  fps: number;
  rendererPath: string;
  holdAtEnd?: boolean;
  onBoundaryFrameReady?: () => void;
  onFirstFrame?: () => void;
  clearCanvas: () => void;
  sourceBaker: SourceBaker;
  diagnostics: DiagnosticsTracker;
  computeSourceTime: (clip: any, timeMs: number) => number;
  // State refs
  hasRenderedRef: { current: boolean };
  firstFrameFiredRef: { current: boolean };
  texARenderedRef: { current: boolean };
  texBRenderedRef: { current: boolean };
  firstValidCompositeRef: { current: boolean };
  firstSourceResolvedRef: { current: boolean };
  boundaryFiredRef: { current: boolean };
  holdStartRef: { current: number };
  boundaryWindowEntryCountRef: { current: number };
  cachedDomARef: { current: { id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null };
  cachedDomBRef: { current: { id: string; el: HTMLVideoElement | HTMLCanvasElement | HTMLImageElement | null } | null };
  blackCanvasBRef: { current: HTMLCanvasElement | null };
  offscreenVideoARef: { current: HTMLVideoElement | null };
  offscreenVideoBRef: { current: HTMLVideoElement | null };
  videosReadyRef: { current: boolean };
  textureSmRef: { current: any };
  prevOutgoingTimeRef: { current: number };
  prevIncomingTimeRef: { current: number };
  prevTimelineTimeRef: { current: number };
  outStallCountRef: { current: number };
  inStallCountRef: { current: number };
  outCacheHitCountRef: { current: number };
  inCacheHitCountRef: { current: number };
}

export function executeRenderPipeline(ctx: RenderPipelineContext): void {
  const {
    engine,
    canvas,
    at,
    size,
    timeMs,
    fps,
    rendererPath,
    holdAtEnd = false,
    onBoundaryFrameReady,
    onFirstFrame,
    clearCanvas,
    sourceBaker,
    diagnostics,
    computeSourceTime,
    hasRenderedRef,
    firstFrameFiredRef,
    texARenderedRef,
    texBRenderedRef,
    firstValidCompositeRef,
    firstSourceResolvedRef,
    boundaryFiredRef,
    holdStartRef,
    boundaryWindowEntryCountRef,
    cachedDomARef,
    cachedDomBRef,
    blackCanvasBRef,
    offscreenVideoARef,
    offscreenVideoBRef,
    videosReadyRef,
    textureSmRef,
    prevOutgoingTimeRef,
    prevIncomingTimeRef,
    prevTimelineTimeRef,
    outStallCountRef,
    inStallCountRef,
    outCacheHitCountRef,
    inCacheHitCountRef,
  } = ctx;

  const gl = engine.getGL();
  const TIMING = isTransitionDebugEnabled();
  const frameStart = TIMING ? performance.now() : 0;
  const overlapStart = at.overlap.presentationWindow.start;
  const overlapEnd = at.overlap.presentationWindow.end;
  const GRACE_MS = 100;
  const outsideWindow = timeMs < overlapStart || timeMs > overlapEnd + GRACE_MS;
  const sourcesReady = videosReadyRef.current;
  handoffTelemetry.sourcesReady = sourcesReady;

  const logBoundary = (reason: string) => {
    logBoundaryWindow(
      reason,
      at.transition.id,
      timeMs,
      overlapEnd,
      sourcesReady,
      hasRenderedRef.current,
      boundaryWindowEntryCountRef
    );
  };

  if (!gl) {
    logBoundary("no-gl");
    handoffTelemetry.lastRenderResult = "NO_GL";
    return;
  }

  // Pre-resolve DOM B for boundary hold and telemetry
  const resolved = resolveSources({
    at,
    timeMs,
    fps,
    cachedDomARef,
    cachedDomBRef,
    blackCanvasBRef,
    offscreenVideoARef,
    offscreenVideoBRef,
    textureSmRef,
    firstSourceResolvedRef,
    size,
    computeSourceTime,
    diagnostics,
    prevOutgoingTimeRef,
    prevIncomingTimeRef,
    prevTimelineTimeRef,
    outStallCountRef,
    inStallCountRef,
    outCacheHitCountRef,
    inCacheHitCountRef,
  });

  const { elementA, elementB, outSourceType, inSourceType, domB } = resolved;

  // Live DOM readiness check
  const aOk = !at.outgoing ? true : elementA instanceof HTMLVideoElement ? elementA.readyState >= 2 : !!elementA;
  const bOk = !at.incoming ? true : elementB instanceof HTMLVideoElement ? elementB.readyState >= 2 : !!elementB;
  if (aOk && bOk) videosReadyRef.current = true;

  if (at.incoming) {
    const _domBCur = domB instanceof HTMLVideoElement ? domB.currentTime * 1000 : null;
    handoffTelemetry.domBCurrentTimeMs = _domBCur;
  }

  const boundaryHeld = handleBoundaryHold({
    at,
    timeMs,
    overlapEnd,
    fps,
    holdAtEnd,
    holdStartRef,
    boundaryFiredRef,
    hasRenderedRef,
    onBoundaryFrameReady,
    domB,
    elementA,
    elementB,
    size,
    sourceBaker,
    engine,
  });

  if (boundaryHeld) return;

  if (outsideWindow && sourcesReady) {
    logBoundary("exit");
    if (hasRenderedRef.current) {
      dbg("webgl", `Compositor: EXITING overlap - clearing canvas`, {
        timeMs: timeMs.toFixed(1),
        overlapEnd: overlapEnd.toFixed(1),
      });
      transitionDebug.endTransition(at.transition.id);
      logResourceSnapshot(captureResourceSnapshot("transition-end"));

      if (TIMING) {
        const budget = new FrameBudgetDetector({ fps, multiplier: 2.0 });
        const overBudgetCount =
          transitionPerfStats.getStats().resolveInSeek?.values.filter((v) => v > budget.budgetMs).length ?? 0;
        transitionPerfStats.printSummary(overBudgetCount, fps);
        transitionPerfStats.reset();

        printDiagnosticSummary(
          at.transition.id,
          at.transition.outgoingClipId,
          at.transition.incomingClipId ?? "unknown",
          diagnostics.diagnosticFrameCount,
          diagnostics.outgoingStats,
          diagnostics.incomingStats,
          diagnostics.outCacheHitCount,
          diagnostics.inCacheHitCount,
          diagnostics.rendererSwitches,
          diagnostics.rendererSwitchFrame,
          diagnostics.rendererSwitchTime,
          rendererPath,
          diagnostics.maxDrift
        );
      }

      diagnostics.reset();
      clearCanvas();
      hasRenderedRef.current = false;
      firstFrameFiredRef.current = false;
      texARenderedRef.current = false;
      texBRenderedRef.current = false;
      firstValidCompositeRef.current = false;
      firstSourceResolvedRef.current = false;
    }
    return;
  }

  if (timeMs > overlapEnd || !sourcesReady) {
    logBoundary("grace-hold");
    handoffTelemetry.lastRenderResult = "GRACE_HOLD";
    return;
  }

  if (!videosReadyRef.current) {
    logBoundary("videos-not-ready");
    handoffTelemetry.lastRenderResult = "NO_SOURCE";
    return;
  }

  if (!hasRenderedRef.current) {
    hasRenderedRef.current = true;
    console.log("[Transition:DEBUG] RENDER", {
      transitionId: at.transition.id,
      kind: at.transition.kind,
      timeMs: Number(timeMs.toFixed(1)),
      hasIncoming: !!at.incoming,
    });
    prevOutgoingTimeRef.current = -1;
    prevIncomingTimeRef.current = -1;
    prevTimelineTimeRef.current = -1;
  }

  if (!elementA || !elementB) {
    logBoundary("no-element");
    handoffTelemetry.lastRenderResult = "NO_ELEMENT";
    dbgThrottled("webgl", `Compositor: waiting for source elements`, {
      hasA: !!elementA,
      hasB: !!elementB,
      offscreenAReady: offscreenVideoARef.current?.readyState ?? -1,
      offscreenBReady: offscreenVideoBRef.current?.readyState ?? -1,
    });
    return;
  }

  const bakedA = sourceBaker.bakeSourceFrame(elementA, at.transition.outgoingClipId, size.width, size.height, true);
  const bakedB = sourceBaker.bakeSourceFrame(elementB, at.incoming?.id ?? "", size.width, size.height, false);

  const texA = engine.uploadToSlot("A", bakedA);
  const texB = engine.uploadToSlot("B", bakedB);

  if (!texA || !texB) {
    logBoundary("texture-fail");
    handoffTelemetry.lastRenderResult = "TEXTURE_FAIL";
    return;
  }

  const renderSize = { width: size.width, height: size.height, frameRate: fps };
  const rw = at.overlap.renderWindow;
  if (rw.status === "unrenderable") {
    logBoundary("unrenderable");
    handoffTelemetry.lastRenderResult = "UNRENDERABLE";
    return;
  }

  let progress: number;
  if (timeMs > overlapEnd && holdAtEnd && at.incoming) {
    progress = 1;
  } else {
    progress = Math.max(0, Math.min(1, (timeMs - rw.start) / rw.duration));
  }

  const outputTex = engine.execute(
    at.transition.kind,
    texA,
    texB,
    progress,
    renderSize,
    at.transition.easing ?? "linear",
    encodeTransitionParams(getTransitionDef(at.transition.kind), at.transition.params),
    undefined
  );

  if (!outputTex) {
    handoffTelemetry.lastRenderResult = "NO_OUTPUT";
  } else {
    engine.blitToCanvas(outputTex, renderSize);
    const sm = textureSmRef.current;
    if (sm) {
      if (outSourceType === "OFFSCREEN" || outSourceType === "DOM") sm.onRendered("outgoing");
      if (inSourceType === "OFFSCREEN" || inSourceType === "BLACK" || inSourceType === "DOM") sm.onRendered("incoming");

      if (sm.outgoing.renderCount >= 1 && !texARenderedRef.current) {
        texARenderedRef.current = true;
        dbg("webgl", "TEXTURE_A_FIRST_RENDER", { timeMs: timeMs.toFixed(1), outSourceType });
      }
      if (sm.incoming.renderCount >= 1 && !texBRenderedRef.current) {
        texBRenderedRef.current = true;
        dbg("webgl", "TEXTURE_B_FIRST_RENDER", { timeMs: timeMs.toFixed(1), inSourceType });
      }
      if (sm.hasRenderedFirstFrame && !firstValidCompositeRef.current) {
        firstValidCompositeRef.current = true;
        dbg("webgl", "FIRST_VALID_COMPOSITE", {
          timeMs: timeMs.toFixed(1),
          outSourceType,
          inSourceType,
          outRenderCount: sm.outgoing.renderCount,
          inRenderCount: sm.incoming.renderCount,
        });
      }
      handoffTelemetry.lastRenderResult = "FRAME_RENDERED";

      if (!firstFrameFiredRef.current && sm.hasRenderedFirstFrame) {
        firstFrameFiredRef.current = true;
        dbg("webgl", `Compositor: onFirstFrame (both slots rendered)`, {
          outgoing: sm.outgoing.state,
          incoming: sm.incoming.state,
          timeMs: timeMs.toFixed(1),
        });
        onFirstFrame?.();
      }
    }
  }

  if (TIMING) {
    const frameTime = performance.now() - frameStart;
    const budget = new FrameBudgetDetector({ fps, multiplier: 2.0 });
    const isOverBudget = frameTime > budget.budgetMs;
    const frameTiming: FrameTiming = {
      resolveOutFind: 0,
      resolveOutSeek: 0,
      resolveInFind: 0,
      resolveInSeek: 0,
      bakeOut: 0,
      bakeIn: 0,
      uploadOut: 0,
      uploadIn: 0,
      shader: 0,
      blit: 0,
      total: frameTime,
      progress,
      frameNumber: diagnostics.diagnosticFrameCount,
      outgoingReadyState: elementA instanceof HTMLVideoElement ? elementA.readyState : -1,
      incomingReadyState: elementB instanceof HTMLVideoElement ? elementB.readyState : -1,
      incomingDrift: 0,
      incomingFrameUsable: true,
    };
    transitionPerfStats.recordFrame(frameTiming);

    if (isOverBudget) {
      console.log(`[Transition] Frame OVER BUDGET: ${frameTime.toFixed(1)}ms (progress: ${progress.toFixed(2)})`);
    }
  }
}
