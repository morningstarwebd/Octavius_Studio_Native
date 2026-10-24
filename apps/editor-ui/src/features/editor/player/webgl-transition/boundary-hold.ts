import { computeIncomingSourceTimeAt, frameMs, sourceTimesWithinOneFrame } from "../../engine/transition-context";
import { encodeTransitionParams } from "../../transitions/params";
import { getTransitionDef } from "../../data/video-transitions";
import { handoffTelemetry } from "./../handoff-telemetry";
import { dbg, dbgThrottled } from "../../utils/debug-logger";
import { isTransitionDebugEnabled } from "../../render/transition-debug";
import type { TransitionEngine } from "../../render/transition-engine";
import type { SourceBaker } from "./source-baker";

interface BoundaryHoldContext {
  at: any;
  timeMs: number;
  overlapEnd: number;
  fps: number;
  holdAtEnd: boolean;
  holdStartRef: { current: number };
  boundaryFiredRef: { current: boolean };
  hasRenderedRef: { current: boolean };
  onBoundaryFrameReady?: () => void;
  domB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null;
  elementA: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null;
  elementB: HTMLCanvasElement | HTMLVideoElement | HTMLImageElement | null;
  size: { width: number; height: number };
  sourceBaker: SourceBaker;
  engine: TransitionEngine;
}

export function handleBoundaryHold(ctx: BoundaryHoldContext): boolean {
  const {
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
  } = ctx;

  if (!hasRenderedRef.current || timeMs <= overlapEnd || !holdAtEnd || !at.incoming) {
    return false;
  }

  if (holdStartRef.current < 0) holdStartRef.current = timeMs;
  const holdElapsedMs = timeMs - holdStartRef.current;
  const boundarySourceMs = computeIncomingSourceTimeAt(at.incoming, at.overlap, overlapEnd);

  let domBReady = false;
  if (domB instanceof HTMLVideoElement) {
    const domBTimeMs = domB.currentTime * 1000;
    domBReady =
      !domB.seeking &&
      domB.readyState >= 2 &&
      sourceTimesWithinOneFrame(domBTimeMs, boundarySourceMs, fps);
  } else if (domB) {
    domBReady = true;
  }

  handoffTelemetry.domBReady = domBReady;

  if (domBReady && !boundaryFiredRef.current) {
    const webglBSourceMs = computeIncomingSourceTimeAt(at.incoming, at.overlap, timeMs);
    const domBSourceMs = domB instanceof HTMLVideoElement ? domB.currentTime * 1000 : null;
    dbg("webgl", `[Transition:HandoffMeasure] ${at.transition.id}`, {
      boundarySourceMs: boundarySourceMs.toFixed(2),
      webglBSourceMs: webglBSourceMs.toFixed(2),
      domBSourceMs: domBSourceMs != null ? domBSourceMs.toFixed(2) : "n/a",
      deltaWebglBoundary: (webglBSourceMs - boundarySourceMs).toFixed(2),
      deltaDomBoundary: domBSourceMs != null ? (domBSourceMs - boundarySourceMs).toFixed(2) : "n/a",
      deltaWebglDom: domBSourceMs != null ? (webglBSourceMs - domBSourceMs).toFixed(2) : "n/a",
      holdElapsedMs: holdElapsedMs.toFixed(1),
    });

    boundaryFiredRef.current = true;
    handoffTelemetry.boundaryFired = true;
    if (isTransitionDebugEnabled()) {
      console.log("[Transition:DEBUG] BOUNDARY_FIRED", {
        transitionId: at.transition.id,
        boundarySourceMs: Number(boundarySourceMs.toFixed(1)),
        holdElapsedMs: Number(holdElapsedMs.toFixed(1)),
        domBReady,
      });
    }
    dbg("webgl", `Compositor: BOUNDARY READY - DOM B matches authoritative frame`, {
      boundarySourceMs: boundarySourceMs.toFixed(1),
      holdElapsedMs: holdElapsedMs.toFixed(1),
    });
    onBoundaryFrameReady?.();

    holdStartRef.current = -1;
    return true;
  }

  const domBErr = domB instanceof HTMLVideoElement && domB.error ? domB.error.code : null;
  dbgThrottled("webgl", "BoundaryHold pending - B not ready", {
    transitionId: at.transition.id,
    hasDomB: !!domB,
    domBIsVideo: domB instanceof HTMLVideoElement,
    domBReady,
    domBTimeMs: domB instanceof HTMLVideoElement ? (domB.currentTime * 1000).toFixed(1) : "n/a",
    domBReadyState: domB instanceof HTMLVideoElement ? domB.readyState : "n/a",
    domBError: domBErr,
    boundarySourceMs: boundarySourceMs.toFixed(1),
    holdElapsedMs: holdElapsedMs.toFixed(1),
  });

  if (at.overlap.renderWindow.status !== "unrenderable" && elementA && elementB) {
    const bakeA = sourceBaker.bakeSourceFrame(elementA, at.transition.outgoingClipId, size.width, size.height, true);
    const bakeB = sourceBaker.bakeSourceFrame(elementB, at.incoming?.id ?? "", size.width, size.height, false);
    const texA = engine.uploadToSlot("A", bakeA);
    const texB = engine.uploadToSlot("B", bakeB);
    if (texA && texB) {
      const renderSize = { width: size.width, height: size.height, frameRate: fps };
      const holdOutputTex = engine.execute(
        at.transition.kind,
        texA,
        texB,
        1.0,
        renderSize,
        at.transition.easing ?? "linear",
        encodeTransitionParams(getTransitionDef(at.transition.kind), at.transition.params)
      );
      if (holdOutputTex) engine.blitToCanvas(holdOutputTex, renderSize);
    }
  }

  if (holdElapsedMs > 3000) {
    if (!boundaryFiredRef.current) {
      console.warn(
        `[Transition:BOUNDARY-STALL] ${at.transition.id}`,
        `DOM B not synchronized after 3s - keeping valid B frame frozen.`,
        `boundarySourceMs=${boundarySourceMs.toFixed(1)}`,
        `holdElapsedMs=${holdElapsedMs.toFixed(1)}`
      );
    }
    return true;
  }

  return true;
}
